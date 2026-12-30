//! Reflections planar.
use crate::renderer::{
    aabb_behind_plane, aabb_intersects_clip_frustum, batch_area_visible, DrawClass, effective_area_mask, scene, Camera, CullMode,
    GpuVertex, Mat4, PlanarReflectionMode, PlanarReflectionResources, PlanarReflectionUniform,
    PlanarReflectionView, PlanarReflector, PlanarReflectorKind, PvsMode, ReflectionQuality,
    Renderer, Vec2, Vec3, Vec4, WorldGpu, depth_format, PLANAR_AUTHORED_SCALE_DIVISOR,
    PLANAR_ENVIRONMENT_SCALE_DIVISOR, PLANAR_REFLECTION_HYSTERESIS, PLANAR_REFLECTION_SLOTS,
};

use crate::renderer::world::types::LakeReflectionPvs;

#[path = "planar_target.rs"]
pub mod target;
pub(in crate::renderer) use target::COLOR_FORMAT as PLANAR_COLOR_FORMAT;

/// The settings that decide whether a map's reflectors get reflected views. The
/// upload asks before the world is installed, so that it compiles the shaders the
/// map will draw with.
#[derive(Clone, Copy)]
pub(in crate::renderer) struct PlanarPolicy {
    budget: usize,
    mode: PlanarReflectionMode,
    ocean_enabled: bool,
    lake_planar: Option<bool>,
}

impl PlanarPolicy {
    pub(in crate::renderer) fn active(&self, reflectors: &[PlanarReflector]) -> bool {
        self.budget > 0 && reflectors.iter().any(|reflector| {
            let enabled = planar_reflector_enabled(self.mode, reflector.kind);
            if reflector.kind == PlanarReflectorKind::Ocean {
                self.ocean_enabled && self.lake_planar.unwrap_or(enabled)
            } else {
                enabled
            }
        })
    }
}

impl Renderer {
    /// Whether the promoted Source or Tidewater water shows a planar capture; None: another water,
    /// which follows the global planar mode.
    pub(in crate::renderer) fn water_planar(&self) -> Option<bool> {
        let settings = &self.ocean_settings;
        matches!(settings.backend, 3 | 4).then(|| {
            self.ocean_enabled
                && settings.reflections.on()
                && settings.reflections.mode == crate::ocean::WaterReflections::PLANAR
                // The slush hides the water's reflections.
                && (settings.backend == 3 || settings.tidewater.frozen <= 0.0)
        })
    }

    pub(in crate::renderer) fn planar_policy(&self) -> PlanarPolicy {
        let lake_planar = self.water_planar();
        PlanarPolicy {
            budget: self.reflection_quality.planar_slot_budget()
                .max(usize::from(lake_planar == Some(true)))
                .min(PLANAR_REFLECTION_SLOTS),
            mode: self.planar_reflection_mode,
            ocean_enabled: self.ocean_enabled,
            lake_planar,
        }
    }

    pub(in crate::renderer) fn rebuild_planar_reflection_resources(&mut self) {
        if crate::renderer::device_lost() {
            return;
        }
        let lake_planar = self.water_planar();
        for flare_view in &mut self.world_flares_planar {
            flare_view.invalidate_depth_binding();
        }
        let policy = self.planar_policy();
        let planar_budget = policy.budget;
        let active = self.world.as_ref().is_some_and(|world| policy.active(&world.planar_reflectors));
        // Promoted tcGen-environment surfaces are intentionally broad/rough
        // reflections, so an environment-only pool can be rendered at quarter
        // resolution. If a real authored mirror is active, keep the pool at
        // full scene resolution to match JKA/TaystJK portal rendering.
        let has_authored = self.world.as_ref().is_some_and(|world| {
            world.planar_reflectors.iter().any(|reflector| {
                reflector.kind == PlanarReflectorKind::Authored
                    && planar_reflector_enabled(self.planar_reflection_mode, reflector.kind)
            })
        });
        let scale_divisor = if has_authored {
            // A JKA-authored portal is a real mirror, so do not demote it to the
            // quarter-resolution environment-promotion pool at Legacy/Low/Medium.
            PLANAR_AUTHORED_SCALE_DIVISOR
        } else {
            match self.reflection_quality {
                _ if lake_planar == Some(true) => self.ocean_settings.reflections.divisor(),
                ReflectionQuality::Ultra => PLANAR_AUTHORED_SCALE_DIVISOR,
                _ => PLANAR_ENVIRONMENT_SCALE_DIVISOR,
            }
        };
        let (width, height) = if active {
            (
                self.targets.render_size.0.div_ceil(scale_divisor),
                self.targets.render_size.1.div_ceil(scale_divisor),
            )
        } else {
            (1, 1)
        };
        self.planar_reflection = match create_planar_reflection_resources(
            &self.device,
            &self.planar_reflection_layout,
            width,
            height,
            active,
        ) {
            Ok(resources) => resources,
            Err(_) if crate::renderer::device_lost() => return,
            Err(error) => panic!("{error}"),
        };
        self.planar_slot_history = [None; PLANAR_REFLECTION_SLOTS];
        self.last_planar_debug_selection = None;
        if active {
            let (authored, environment, ocean) = self.world.as_ref().map_or((0, 0, 0), |world| {
                world
                    .planar_reflectors
                    .iter()
                    .fold((0, 0, 0), |counts, reflector| match reflector.kind {
                        PlanarReflectorKind::Authored => (counts.0 + 1, counts.1, counts.2),
                        PlanarReflectorKind::Environment => (counts.0, counts.1 + 1, counts.2),
                        PlanarReflectorKind::Ocean => (counts.0, counts.1, counts.2 + 1),
                    })
            });
            rverbose!(
                1,
                "Planar reflections: {}x{} reflected view, {} slots, mode={} (authored={}, promoted environment={}, ocean={})",
                width,
                height,
                planar_budget,
                self.planar_reflection_mode.label(),
                authored,
                environment,
                ocean
            );
        }
    }
}

pub(in crate::renderer) fn planar_reflector_enabled(
    mode: PlanarReflectionMode,
    kind: PlanarReflectorKind,
) -> bool {
    match mode {
        PlanarReflectionMode::Off => false,
        PlanarReflectionMode::Authored => kind == PlanarReflectorKind::Authored,
        PlanarReflectionMode::Environment => true,
    }
}

pub(in crate::renderer) fn collect_planar_reflectors<B: crate::renderer::world::types::WorldStage>(
    batches: &[B],
    vertices: &[GpuVertex],
) -> Vec<PlanarReflector> {
    let mut seen_ranges = std::collections::BTreeSet::new();
    let mut reflectors = Vec::new();
    for (batch_index, batch) in batches.iter().enumerate() {
        let source = batch.source();
        let kind = if batch.ocean_pool().is_some() {
            PlanarReflectorKind::Ocean
        } else if source.planar_reflection {
            PlanarReflectorKind::Authored
        } else if source.planar_environment_candidate {
            PlanarReflectorKind::Environment
        } else {
            continue;
        };
        if !seen_ranges.insert((source.vertices.start, source.vertices.end)) {
            continue;
        }
        let normal = Vec3::new(
            source.planar_plane[0],
            source.planar_plane[1],
            source.planar_plane[2],
        );
        if normal.length_squared() <= 0.5 {
            continue;
        }
        let start = source.vertices.start as usize;
        let end = source.vertices.end as usize;
        let Some(slice) = vertices.get(start..end) else {
            continue;
        };
        let area = slice
            .chunks_exact(3)
            .map(|triangle| {
                let a = Vec3::from_array(triangle[0].position);
                let b = Vec3::from_array(triangle[1].position);
                let c = Vec3::from_array(triangle[2].position);
                0.5 * (b - a).cross(c - a).length()
            })
            .sum::<f32>();
        if !area.is_finite() || area <= 0.01 {
            continue;
        }
        let (bounds_min, bounds_max) = batch.bounds();
        let centre = [
            (bounds_min[0] + bounds_max[0]) * 0.5,
            (bounds_min[1] + bounds_max[1]) * 0.5,
            (bounds_min[2] + bounds_max[2]) * 0.5,
        ];
        reflectors.push(PlanarReflector {
            kind,
            plane: source.planar_plane,
            // Authored JKA mirrors use misc_portal_surface exactly. Promoted
            // environment surfaces have no portal entity, so retain their
            // surface centre and nudge it to the camera side at selection time.
            portal_camera: if kind == PlanarReflectorKind::Authored { source.portal_camera } else { None },
            pvs_origin: if kind == PlanarReflectorKind::Authored {
                source.planar_pvs_origin
            } else {
                centre
            },
            cull: if kind == PlanarReflectorKind::Ocean {
                CullMode::None
            } else {
                source.pipeline.cull
            },
            bounds_min,
            bounds_max,
            area,
            coarse_batch_index: batch_index,
        });
    }
    reflectors
}

pub(in crate::renderer) fn reflect_point_across_plane(point: Vec3, plane: [f32; 4]) -> Vec3 {
    let normal = Vec3::new(plane[0], plane[1], plane[2]);
    point - normal * (2.0 * (normal.dot(point) + plane[3]))
}

pub(in crate::renderer) fn reflection_matrix(plane: [f32; 4]) -> Mat4 {
    let normal = Vec3::new(plane[0], plane[1], plane[2]);
    let nx = normal.x;
    let ny = normal.y;
    let nz = normal.z;
    let d = plane[3];
    Mat4::from_cols(
        glam::Vec4::new(1.0 - 2.0 * nx * nx, -2.0 * nx * ny, -2.0 * nx * nz, 0.0),
        glam::Vec4::new(-2.0 * ny * nx, 1.0 - 2.0 * ny * ny, -2.0 * ny * nz, 0.0),
        glam::Vec4::new(-2.0 * nz * nx, -2.0 * nz * ny, 1.0 - 2.0 * nz * nz, 0.0),
        glam::Vec4::new(-2.0 * d * nx, -2.0 * d * ny, -2.0 * d * nz, 1.0),
    )
}

pub(in crate::renderer) fn push_unique_planar_point(
    points: &mut [Vec3; 6],
    point_count: &mut usize,
    point: Vec3,
    epsilon_squared: f32,
) {
    if !point.is_finite()
        || points[..*point_count]
            .iter()
            .any(|existing| existing.distance_squared(point) <= epsilon_squared)
        || *point_count >= points.len()
    {
        return;
    }
    points[*point_count] = point;
    *point_count += 1;
}

pub(in crate::renderer) fn planar_aabb_intersection_polygon(
    bounds_min: [f32; 3],
    bounds_max: [f32; 3],
    plane: [f32; 4],
) -> Option<([Vec3; 6], usize)> {
    let normal = Vec3::new(plane[0], plane[1], plane[2]);
    if !normal.is_finite() || normal.length_squared() <= 1e-8 {
        return None;
    }

    let corners = [
        Vec3::new(bounds_min[0], bounds_min[1], bounds_min[2]),
        Vec3::new(bounds_max[0], bounds_min[1], bounds_min[2]),
        Vec3::new(bounds_min[0], bounds_max[1], bounds_min[2]),
        Vec3::new(bounds_max[0], bounds_max[1], bounds_min[2]),
        Vec3::new(bounds_min[0], bounds_min[1], bounds_max[2]),
        Vec3::new(bounds_max[0], bounds_min[1], bounds_max[2]),
        Vec3::new(bounds_min[0], bounds_max[1], bounds_max[2]),
        Vec3::new(bounds_max[0], bounds_max[1], bounds_max[2]),
    ];
    const EDGES: [(usize, usize); 12] = [
        (0, 1),
        (0, 2),
        (0, 4),
        (1, 3),
        (1, 5),
        (2, 3),
        (2, 6),
        (3, 7),
        (4, 5),
        (4, 6),
        (5, 7),
        (6, 7),
    ];

    let plane_distance = |point: Vec3| normal.dot(point) + plane[3];
    let distance_epsilon = normal.length().max(1.0) * 1e-4;
    let point_epsilon_squared = 1e-4_f32;
    let mut points = [Vec3::ZERO; 6];
    let mut point_count = 0usize;

    for (a_index, b_index) in EDGES {
        let a = corners[a_index];
        let b = corners[b_index];
        let a_distance = plane_distance(a);
        let b_distance = plane_distance(b);
        let a_on_plane = a_distance.abs() <= distance_epsilon;
        let b_on_plane = b_distance.abs() <= distance_epsilon;

        if a_on_plane {
            push_unique_planar_point(&mut points, &mut point_count, a, point_epsilon_squared);
        }
        if b_on_plane {
            push_unique_planar_point(&mut points, &mut point_count, b, point_epsilon_squared);
        }
        if !a_on_plane && !b_on_plane && (a_distance < 0.0) != (b_distance < 0.0) {
            let denominator = a_distance - b_distance;
            if denominator.abs() > f32::EPSILON {
                let t = (a_distance / denominator).clamp(0.0, 1.0);
                push_unique_planar_point(
                    &mut points,
                    &mut point_count,
                    a.lerp(b, t),
                    point_epsilon_squared,
                );
            }
        }
    }

    if point_count < 3 {
        return None;
    }

    // The edge intersections are not emitted in winding order. Sort them around
    // the plane centroid so homogeneous Sutherland-Hodgman clipping below sees
    // the actual convex planar polygon rather than a self-intersecting loop.
    let centroid = points[..point_count].iter().copied().sum::<Vec3>() / point_count as f32;
    let unit_normal = normal.normalize();
    let helper_axis = if unit_normal.x.abs() < 0.9 {
        Vec3::X
    } else {
        Vec3::Y
    };
    let tangent = unit_normal.cross(helper_axis).normalize_or_zero();
    let bitangent = unit_normal.cross(tangent).normalize_or_zero();
    if tangent.length_squared() <= 0.5 || bitangent.length_squared() <= 0.5 {
        return None;
    }
    points[..point_count].sort_unstable_by(|a, b| {
        let a_delta = *a - centroid;
        let b_delta = *b - centroid;
        let a_angle = a_delta.dot(bitangent).atan2(a_delta.dot(tangent));
        let b_angle = b_delta.dot(bitangent).atan2(b_delta.dot(tangent));
        a_angle.total_cmp(&b_angle)
    });
    Some((points, point_count))
}

pub(in crate::renderer) fn planar_clip_distance(point: Vec4, plane_index: usize) -> f32 {
    match plane_index {
        // Keep a small positive w before the perspective divide. This plane is
        // intentionally first so polygons that straddle the eye are clipped
        // rather than losing whichever distant AABB corners happen to be behind.
        0 => point.w - 1e-4,
        1 => point.x + point.w,
        2 => point.w - point.x,
        3 => point.y + point.w,
        4 => point.w - point.y,
        // glam's *_rh projection helpers use wgpu/D3D z in [0, w], including
        // our reversed-Z camera projection.
        5 => point.z,
        6 => point.w - point.z,
        _ => unreachable!(),
    }
}

pub(in crate::renderer) fn clip_planar_polygon_to_viewport(
    world_points: [Vec3; 6],
    world_point_count: usize,
    view_proj: Mat4,
) -> Option<([Vec4; 16], usize)> {
    // A convex N-gon can gain at most one vertex per clipping plane. A plane/AABB
    // intersection starts with at most six vertices, so 16 is comfortably above
    // the 13 vertices possible after the seven homogeneous clip planes.
    let mut current = [Vec4::ZERO; 16];
    let mut current_count = world_point_count.min(6);
    for (index, point) in world_points[..current_count].iter().enumerate() {
        current[index] = view_proj * point.extend(1.0);
    }

    for plane_index in 0..7 {
        if current_count < 3 {
            return None;
        }
        let mut next = [Vec4::ZERO; 16];
        let mut next_count = 0usize;
        let mut previous = current[current_count - 1];
        let mut previous_distance = planar_clip_distance(previous, plane_index);
        let mut previous_inside = previous_distance >= 0.0;

        for current_point in current[..current_count].iter().copied() {
            let current_distance = planar_clip_distance(current_point, plane_index);
            let current_inside = current_distance >= 0.0;
            if current_inside != previous_inside {
                let denominator = previous_distance - current_distance;
                if denominator.abs() > f32::EPSILON && next_count < next.len() {
                    let t = (previous_distance / denominator).clamp(0.0, 1.0);
                    next[next_count] = previous.lerp(current_point, t);
                    next_count += 1;
                }
            }
            if current_inside && next_count < next.len() {
                next[next_count] = current_point;
                next_count += 1;
            }
            previous = current_point;
            previous_distance = current_distance;
            previous_inside = current_inside;
        }

        current = next;
        current_count = next_count;
    }

    (current_count >= 3).then_some((current, current_count))
}

#[cfg(test)]
pub(in crate::renderer) fn projected_planar_importance(
    bounds_min: [f32; 3],
    bounds_max: [f32; 3],
    plane: [f32; 4],
    view_proj: Mat4,
) -> Option<(bool, f32)> {
    projected_planar_ndc_rect(bounds_min, bounds_max, plane, view_proj)
        .map(|(ndc_min, ndc_max)| planar_importance_from_ndc_rect(ndc_min, ndc_max))
}

/// Viewport-clipped NDC bounds of the reflector's plane polygon.
pub(in crate::renderer) fn projected_planar_ndc_rect(
    bounds_min: [f32; 3],
    bounds_max: [f32; 3],
    plane: [f32; 4],
    view_proj: Mat4,
) -> Option<(Vec2, Vec2)> {
    // AABB-corner projection is not sufficient for large floors/lakes: when the
    // camera is over the middle of the plane, every distant corner can be behind
    // the eye or off-screen even though the reflector fills the viewport. Build
    // the bounded plane polygon, clip it against the homogeneous view frustum,
    // then rank the portion that is actually visible.
    let (world_points, world_point_count) =
        planar_aabb_intersection_polygon(bounds_min, bounds_max, plane)?;
    let (visible_points, visible_point_count) =
        clip_planar_polygon_to_viewport(world_points, world_point_count, view_proj)?;

    let mut ndc_min = Vec2::splat(f32::INFINITY);
    let mut ndc_max = Vec2::splat(f32::NEG_INFINITY);
    for clip in visible_points[..visible_point_count].iter().copied() {
        if !clip.is_finite() || clip.w <= 1e-4 {
            continue;
        }
        let ndc = clip.truncate().truncate() / clip.w;
        if !ndc.is_finite() {
            continue;
        }
        ndc_min = ndc_min.min(ndc);
        ndc_max = ndc_max.max(ndc);
    }
    if !ndc_min.is_finite() || !ndc_max.is_finite() {
        return None;
    }

    ndc_min = ndc_min.max(Vec2::splat(-1.0));
    ndc_max = ndc_max.min(Vec2::splat(1.0));
    let extent = (ndc_max - ndc_min).max(Vec2::ZERO);
    if extent.x <= 0.0 || extent.y <= 0.0 {
        return None;
    }
    Some((ndc_min, ndc_max))
}

pub(in crate::renderer) fn planar_importance_from_ndc_rect(
    ndc_min: Vec2,
    ndc_max: Vec2,
) -> (bool, f32) {
    let extent = (ndc_max - ndc_min).max(Vec2::ZERO);
    // NDC spans two units per axis, so divide by four for a 0..1 viewport
    // coverage estimate. Prefer a reflector covering the crosshair/centre;
    // otherwise attenuate candidates toward the screen edge.
    let coverage = (extent.x * extent.y * 0.25).clamp(0.0, 1.0);
    let contains_centre =
        ndc_min.x <= 0.0 && ndc_max.x >= 0.0 && ndc_min.y <= 0.0 && ndc_max.y >= 0.0;
    let centre = (ndc_min + ndc_max) * 0.5;
    let centre_weight = 1.0 / (1.0 + centre.length_squared() * 3.0);
    (contains_centre, coverage * centre_weight)
}

/// Clip-space scale/offset that maps the NDC rectangle onto the full viewport,
/// so a frustum test against `narrow * view_proj` rejects anything outside it.
pub(in crate::renderer) fn ndc_rect_narrowing(ndc_min: Vec2, ndc_max: Vec2) -> Mat4 {
    // A small margin keeps edge pixels (and filtering) conservative.
    let ndc_min = (ndc_min - Vec2::splat(0.02)).max(Vec2::splat(-1.0));
    let ndc_max = (ndc_max + Vec2::splat(0.02)).min(Vec2::splat(1.0));
    let scale = Vec2::splat(2.0) / (ndc_max - ndc_min).max(Vec2::splat(1e-4));
    let centre = (ndc_min + ndc_max) * 0.5;
    Mat4::from_cols(
        glam::Vec4::new(scale.x, 0.0, 0.0, 0.0),
        glam::Vec4::new(0.0, scale.y, 0.0, 0.0),
        glam::Vec4::new(0.0, 0.0, 1.0, 0.0),
        glam::Vec4::new(-scale.x * centre.x, -scale.y * centre.y, 0.0, 1.0),
    )
}

/// Vertex budget shared by every slot's mask polygons in one frame.
pub(in crate::renderer) const PLANAR_MASK_MAX_VERTICES: usize = 4096;

/// Pixel scissor `[x, y, w, h]` for a reflected view's NDC rectangle, padded by
/// `margin_ndc` (at least the 0.02 culling margin of `ndc_rect_narrowing`).
pub(in crate::renderer) fn planar_mask_scissor(
    ndc_min: Vec2,
    ndc_max: Vec2,
    margin_ndc: Vec2,
    width: u32,
    height: u32,
) -> [u32; 4] {
    let margin = margin_ndc.max(Vec2::splat(0.02));
    let ndc_min = (ndc_min - margin).max(Vec2::splat(-1.0));
    let ndc_max = (ndc_max + margin).min(Vec2::splat(1.0));
    let size = Vec2::new(width as f32, height as f32);
    // NDC +y is up; pixel rows grow downward.
    let x0 = (((ndc_min.x * 0.5 + 0.5) * size.x).floor() as u32).min(width.saturating_sub(1));
    let x1 = (((ndc_max.x * 0.5 + 0.5) * size.x).ceil() as u32).clamp(x0 + 1, width.max(1));
    let y0 = (((0.5 - ndc_max.y * 0.5) * size.y).floor() as u32).min(height.saturating_sub(1));
    let y1 = (((0.5 - ndc_min.y * 0.5) * size.y).ceil() as u32).clamp(y0 + 1, height.max(1));
    [x0, y0, x1 - x0, y1 - y0]
}

/// Append the screen polygon (plane ∩ AABB, clipped to the view) of every
/// reflector on `plane` as NDC triangles, each grown outward by `margin_ndc`
/// so edge texels and the five-tap environment filter stay inside the mask.
/// Returns false, leaving `out` untouched, when the vertex budget runs out.
pub(in crate::renderer) fn append_planar_mask_triangles(
    reflectors: &[PlanarReflector],
    plane: [f32; 4],
    view_proj: Mat4,
    margin_ndc: Vec2,
    out: &mut Vec<[f32; 2]>,
) -> bool {
    let start = out.len();
    for reflector in reflectors {
        if !planar_planes_equivalent(reflector.plane, plane) {
            continue;
        }
        let Some((world_points, world_count)) =
            planar_aabb_intersection_polygon(reflector.bounds_min, reflector.bounds_max, plane)
        else {
            continue;
        };
        let Some((clip_points, clip_count)) =
            clip_planar_polygon_to_viewport(world_points, world_count, view_proj)
        else {
            continue;
        };
        let mut ndc = [Vec2::ZERO; 16];
        let mut count = 0usize;
        for clip in &clip_points[..clip_count] {
            let point = clip.truncate().truncate() / clip.w;
            if point.is_finite()
                && (count == 0 || ndc[count - 1].distance_squared(point) > 1e-10)
            {
                ndc[count] = point;
                count += 1;
            }
        }
        if count >= 2 && ndc[0].distance_squared(ndc[count - 1]) <= 1e-10 {
            count -= 1;
        }
        if count < 3 {
            continue;
        }
        let area2 = (0..count)
            .map(|i| ndc[i].perp_dot(ndc[(i + 1) % count]))
            .sum::<f32>();
        if area2.abs() <= 1e-12 {
            continue;
        }
        // Outward normal of edge a->b for either winding.
        let outward = |a: Vec2, b: Vec2| {
            let edge = b - a;
            let normal = if area2 > 0.0 { Vec2::new(edge.y, -edge.x) } else { Vec2::new(-edge.y, edge.x) };
            normal.normalize_or_zero()
        };
        let mut grown = [Vec2::ZERO; 16];
        for i in 0..count {
            let previous = ndc[(i + count - 1) % count];
            let next = ndc[(i + 1) % count];
            let n0 = outward(previous, ndc[i]);
            let n1 = outward(ndc[i], next);
            let miter = (n0 + n1).normalize_or_zero();
            // Clamp the miter on sharp corners instead of spiking.
            let scale = 1.0 / miter.dot(n0).max(0.5);
            grown[i] = ndc[i] + miter * scale * margin_ndc;
        }
        // `out` holds every slot's mask for the frame; the buffer fits the total.
        if out.len() + (count - 2) * 3 > PLANAR_MASK_MAX_VERTICES {
            out.truncate(start);
            return false;
        }
        for i in 1..count - 1 {
            out.extend([grown[0].to_array(), grown[i].to_array(), grown[i + 1].to_array()]);
        }
    }
    true
}

fn create_planar_mask_pipeline(
    device: &wgpu::Device,
    color_format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    let shader = crate::renderer::slang_source::no_module(device);
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("JKA planar reflection mask layout"),
        bind_group_layouts: &[],
        immediate_size: 0,
    });
    crate::renderer::screen_slang::render(device, crate::renderer::screen_slang::ScreenShader::PlanarMask, &wgpu::RenderPipelineDescriptor {
        label: Some("JKA planar reflection mask"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_main"),
            compilation_options: Default::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<[f32; 2]>() as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &wgpu::vertex_attr_array![0 => Float32x2],
            })],
        },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: Some(wgpu::DepthStencilState {
            format: depth_format(),
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::Always),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs_main"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: color_format,
                blend: None,
                write_mask: wgpu::ColorWrites::empty(),
            })],
        }),
        multiview_mask: None,
        cache: crate::pipeline_cache::get().as_ref(),
    })
}

pub(in crate::renderer) fn planar_planes_equivalent(a: [f32; 4], b: [f32; 4]) -> bool {
    let a_n = Vec3::new(a[0], a[1], a[2]);
    let b_n = Vec3::new(b[0], b[1], b[2]);
    if a_n.length_squared() <= 0.5 || b_n.length_squared() <= 0.5 {
        return false;
    }
    let alignment = a_n.normalize().dot(b_n.normalize());
    let plane_delta = if alignment >= 0.0 {
        (a[3] - b[3]).abs()
    } else {
        (a[3] + b[3]).abs()
    };
    alignment.abs() > 0.999 && plane_delta < 2.0
}

/// Rebuild the lake capture's visibility when the camera cluster or plane changes.
///
/// A lake is often several coplanar BSP faces, each spanning many clusters. The
/// PVS at one face's centre misses most of what the rest of the water reflects,
/// and which face ranks first changes as the camera moves. Every water cluster the
/// camera can see contributes instead, so the result depends on the camera cluster
/// only. `None` (no PVS, camera outside the tree, no visible water cluster) leaves
/// the caller on the single-cluster path.
pub(in crate::renderer) fn refresh_lake_reflection_pvs(world: &mut WorldGpu, plane: [f32; 4]) {
    let camera_cluster = world.last_cluster.flatten();
    if world.lake_reflection_pvs.as_ref().is_some_and(|cached| {
        Some(cached.camera_cluster) == camera_cluster && cached.plane == plane
    }) {
        return;
    }
    world.lake_reflection_pvs = None;
    let (Some(camera_cluster), Some(vis)) = (camera_cluster, world.visibility.as_ref()) else {
        return;
    };
    if world.full_batches.is_empty() {
        return;
    }
    // `plane` faces the camera: test the leaves just off the water on its side.
    let normal = Vec3::new(plane[0], plane[1], plane[2]).normalize_or_zero();
    let mut sources = Vec::new();
    for reflector in &world.planar_reflectors {
        if reflector.kind != PlanarReflectorKind::Ocean
            || !planar_planes_equivalent(reflector.plane, plane)
        {
            continue;
        }
        let low = Vec3::from_array(reflector.bounds_min) + normal * 0.25;
        let high = Vec3::from_array(reflector.bounds_max) + normal;
        let a = Vec3::from_array(scene::jka_position(low.min(high).to_array()));
        let b = Vec3::from_array(scene::jka_position(low.max(high).to_array()));
        let Some(leaves) = vis.box_leaves(a.min(b).to_array(), a.max(b).to_array()) else {
            return;
        };
        sources.extend(
            leaves
                .into_iter()
                .map(|(cluster, _)| cluster)
                .filter(|&cluster| vis.visible(Some(camera_cluster), &[cluster])),
        );
    }
    sources.sort_unstable();
    sources.dedup();
    if sources.is_empty() {
        return;
    }
    // Only the signature words that hold a source bit need testing.
    let mut words: Vec<(usize, u64)> = Vec::new();
    for &cluster in &sources {
        let (word, bit) = (cluster / 64, 1_u64 << (cluster % 64));
        match words.last_mut() {
            Some(last) if last.0 == word => last.1 |= bit,
            _ => words.push((word, bit)),
        }
    }
    let full_batches = world
        .full_batches
        .iter()
        .enumerate()
        .filter(|(_, batch)| {
            // The capture clips at the water plane; movers can cross it later.
            if !batch.is_inline_entity
                && batch.source.pipeline.class != DrawClass::Sky
                && aabb_behind_plane(batch.bounds_min, batch.bounds_max, plane)
            {
                return false;
            }
            let signature = &batch.source.pvs_signature;
            signature.is_empty()
                || words.iter().any(|&(word, bits)| {
                    signature.get(word).is_none_or(|value| *value & bits != 0)
                })
        })
        .map(|(index, _)| index)
        .collect();
    let clusters = vis.union_pvs(&sources);
    world.lake_reflection_pvs = Some(LakeReflectionPvs {
        camera_cluster,
        plane,
        full_batches,
        clusters,
    });
}

fn minimum_planar_screen_importance(
    kind: PlanarReflectorKind,
    lake_planar: Option<bool>,
    quality: ReflectionQuality,
) -> f32 {
    if (lake_planar == Some(true) && kind == PlanarReflectorKind::Ocean)
        || kind == PlanarReflectorKind::Authored
    {
        // These surfaces own their reflections. Dropping a small visible lake
        // abruptly substitutes sky for the reflected room as the eye recedes.
        // Visibility and the slot budget still bound the capture cost.
        0.0
    } else {
        match quality {
            ReflectionQuality::High => 0.015,
            ReflectionQuality::Ultra => 0.002,
            _ => 1.0,
        }
    }
}

#[test]
fn lake_planar_reflection_survives_receding_screen_coverage() {
    let projection = glam::camera::rh::proj::directx::perspective(
        60.0_f32.to_radians(), 1.0, 0.1, 1000.0,
    );
    let mut previous_importance = f32::INFINITY;
    for distance in [10.0, 30.0, 100.0, 300.0] {
        let (_, importance) = projected_planar_importance(
            [-1.0, -1.0, -distance], [1.0, 1.0, -distance],
            [0.0, 0.0, 1.0, distance], projection,
        ).expect("receding water remains visible");
        assert!(importance > 0.0 && importance < previous_importance);
        for quality in [ReflectionQuality::High, ReflectionQuality::Ultra] {
            assert!(importance >= minimum_planar_screen_importance(
                PlanarReflectorKind::Ocean, Some(true), quality,
            ), "visible lake lost its reflection at {distance}");
        }
        previous_importance = importance;
    }
    // The distant fixture crosses the old cutoff; other oceans retain it.
    assert!(previous_importance < minimum_planar_screen_importance(
        PlanarReflectorKind::Ocean, None, ReflectionQuality::High,
    ));
}

/// id Tech 3 PerpendicularVector, evaluated in JKA coordinates.
///
/// The smallest-component axis choice (including X/Y/Z tie order) is not
/// rotation-invariant. Our render axes are (JKA X, JKA Z, -JKA Y); choosing
/// the basis *after* that conversion rotates the portal frame by 90 degrees
/// for walls whose normal is along X. TaystJK chooses it in JKA space before
/// CG_Portal and R_GetPortalOrientations transform the view.
fn quake_perpendicular(n: Vec3) -> Vec3 {
    let jka = Vec3::new(n.x, -n.z, n.y);
    let basis = if jka.x.abs() <= jka.y.abs() && jka.x.abs() <= jka.z.abs() { Vec3::X }
        else if jka.y.abs() <= jka.z.abs() { Vec3::Y } else { Vec3::Z };
    let perpendicular = (basis - jka * jka.dot(basis)).normalize_or_zero();
    Vec3::new(perpendicular.x, perpendicular.z, -perpendicular.y)
}

#[test]
fn camera_portal_perpendicular_preserves_jka_axis_tie_order() {
    // A JKA X-facing wall uses JKA +Y as its second portal axis. In the
    // renderer that is -Z, not +Y. The old render-space basis caused the
    // reported 90-degree rotation on Castingcouch's wall portal.
    assert!((quake_perpendicular(Vec3::X) - Vec3::NEG_Z).length() < 1e-6);
    assert!((quake_perpendicular(Vec3::NEG_X) - Vec3::NEG_Z).length() < 1e-6);
    // A JKA Y-facing wall chooses +X in both coordinate systems.
    assert!((quake_perpendicular(Vec3::NEG_Z) - Vec3::X).length() < 1e-6);
}

pub(in crate::renderer) fn select_planar_reflection_views(
    world: &WorldGpu,
    camera: &Camera,
    main_view_proj: Mat4,
    pvs_mode: PvsMode,
    area_mask: Option<&[u8; 32]>,
    planar_mode: PlanarReflectionMode,
    reflection_quality: ReflectionQuality,
    ocean_enabled: bool,
    lake_planar: Option<bool>,
    // Source and Tidewater water reflects from below as well.
    underside: bool,
    previous_planes: &[Option<[f32; 4]>; PLANAR_REFLECTION_SLOTS],
    time_seconds: f32,
) -> [Option<PlanarReflectionView>; PLANAR_REFLECTION_SLOTS] {
    let planar_budget = reflection_quality
        .planar_slot_budget()
        .max(usize::from(lake_planar == Some(true)))
        .min(PLANAR_REFLECTION_SLOTS);
    if planar_budget == 0 {
        return [None; PLANAR_REFLECTION_SLOTS];
    }
    let active_coarse = if pvs_mode == PvsMode::Off {
        &world.coarse_all_batches
    } else if let Some(cluster) = world.last_cluster.flatten() {
        world
            .coarse_visible_batches_by_cluster
            .get(cluster)
            .unwrap_or(&world.coarse_all_batches)
    } else {
        &world.coarse_all_batches
    };
    let effective_area_mask = effective_area_mask(world, pvs_mode, area_mask);

    // priority, crosshair coverage, screen score, representative reflector,
    // oriented plane, union NDC rectangle of its visible coplanar pieces
    let mut candidates: Vec<(u8, bool, f32, PlanarReflector, [f32; 4], (Vec2, Vec2))> = Vec::new();
    for reflector in &world.planar_reflectors {
        if (reflector.kind == PlanarReflectorKind::Ocean && !ocean_enabled)
            || !(if reflector.kind == PlanarReflectorKind::Ocean {
                lake_planar.unwrap_or_else(|| planar_reflector_enabled(planar_mode, reflector.kind))
            } else {
                planar_reflector_enabled(planar_mode, reflector.kind)
            })
            || !active_coarse.contains(&reflector.coarse_batch_index)
            || world
                .coarse_batches
                .get(reflector.coarse_batch_index)
                .is_some_and(|batch| !batch_area_visible(batch, effective_area_mask))
            || !aabb_intersects_clip_frustum(
                reflector.bounds_min,
                reflector.bounds_max,
                main_view_proj,
            )
        {
            continue;
        }
        let mut plane = reflector.plane;
        let mut normal = Vec3::new(plane[0], plane[1], plane[2]);
        let signed_distance = normal.dot(camera.position) + plane[3];
        if signed_distance.abs() < 0.25
            || !underside && lake_planar == Some(true) && reflector.kind == PlanarReflectorKind::Ocean && signed_distance < 0.0
            || matches!(reflector.cull, CullMode::Back) && signed_distance <= 0.0
            || matches!(reflector.cull, CullMode::Front) && signed_distance >= 0.0
        {
            continue;
        }
        if signed_distance < 0.0 {
            normal = -normal;
            plane = [-plane[0], -plane[1], -plane[2], -plane[3]];
        }
        let Some(ndc_rect) = projected_planar_ndc_rect(
            reflector.bounds_min,
            reflector.bounds_max,
            plane,
            main_view_proj,
        ) else {
            continue;
        };
        let (contains_centre, screen_importance) =
            planar_importance_from_ndc_rect(ndc_rect.0, ndc_rect.1);
        let minimum_screen_importance = minimum_planar_screen_importance(
            reflector.kind, lake_planar, reflection_quality,
        );
        if screen_importance < minimum_screen_importance {
            continue;
        }
        let distance = (normal.dot(camera.position) + plane[3]).abs();
        // Explicit reflection owners must not lose the small planar budget to
        // opportunistic tcGen-environment promotion. In particular, a promoted
        // ocean is a real reflection consumer; if a generic environment plane
        // steals the only slot, ocean_environment() abruptly falls back to the
        // map sky as the camera moves. Keep JKA-authored mirrors highest, oceans
        // next, and generic environment candidates last.
        let priority = match reflector.kind {
            PlanarReflectorKind::Ocean if lake_planar == Some(true) => 3,
            PlanarReflectorKind::Authored => 2,
            PlanarReflectorKind::Ocean => 1,
            PlanarReflectorKind::Environment => 0,
        };
        let roughness_weight = world
            .coarse_batches
            .get(reflector.coarse_batch_index)
            .map_or(1.0, |batch| {
                (1.15 - batch.source.reflection_roughness_hint).clamp(0.15, 1.15)
            });
        // Screen importance ranks reflectors *within* the semantic priority
        // tier. This keeps selection responsive between multiple oceans/mirrors
        // without allowing generic tcGen-environment candidates to make an
        // explicit ocean's reflection source flicker between planar and sky.
        let authored_weight = if reflector.kind == PlanarReflectorKind::Authored {
            1.75
        } else {
            1.0
        };
        let centre_weight = if contains_centre { 1.20 } else { 1.0 };
        let tie_break = reflector.area / (distance * distance + 4096.0);
        let score = screen_importance * roughness_weight * authored_weight * centre_weight
            + tie_break * 1e-6;
        let candidate = (
            priority,
            contains_centre,
            score,
            *reflector,
            plane,
            ndc_rect,
        );

        // Coplanar pieces share one reflected camera/texture layer. Keep the
        // strongest representative for PVS selection, but do not spend another
        // reflection slot on the same geometric plane.
        if let Some(existing) = candidates
            .iter_mut()
            .find(|existing| planar_planes_equivalent(existing.4, plane) && existing.3.portal_camera == reflector.portal_camera)
        {
            let candidate_is_better = score > existing.2;
            let union = (existing.5 .0.min(ndc_rect.0), existing.5 .1.max(ndc_rect.1));
            if candidate_is_better {
                *existing = candidate;
            }
            existing.5 = union;
        } else {
            candidates.push(candidate);
        }
    }

    candidates.sort_by(|a, b| {
        let a_sticky = previous_planes
            .iter()
            .flatten()
            .any(|plane| planar_planes_equivalent(*plane, a.4));
        let b_sticky = previous_planes
            .iter()
            .flatten()
            .any(|plane| planar_planes_equivalent(*plane, b.4));
        let a_score = a.2
            * if a_sticky {
                PLANAR_REFLECTION_HYSTERESIS
            } else {
                1.0
            };
        let b_score = b.2
            * if b_sticky {
                PLANAR_REFLECTION_HYSTERESIS
            } else {
                1.0
            };
        b.0.cmp(&a.0)
            .then_with(|| b_score.total_cmp(&a_score))
            .then_with(|| b.1.cmp(&a.1))
    });
    if lake_planar == Some(true) {
        // The lake owns one capture regardless of global quality. Keep its slot
        // ahead of global mirrors and avoid increasing lake cost at Ultra.
        let mut have_lake = false;
        candidates.retain(|candidate| {
            if candidate.3.kind != PlanarReflectorKind::Ocean {
                return true;
            }
            let keep = !have_lake;
            have_lake = true;
            keep
        });
    }
    candidates.truncate(planar_budget);

    // Preserve the relative order of surviving planes so a plane normally keeps
    // the same texture-array layer. Compact to the front when one disappears,
    // then append newly-important planes. This avoids A/B slot thrash while
    // still allowing genuinely better reflectors to enter the four-view budget.
    let mut ordered = Vec::with_capacity(candidates.len());
    let mut used = vec![false; candidates.len()];
    for previous in previous_planes.iter().flatten() {
        if let Some((index, candidate)) =
            candidates.iter().enumerate().find(|(index, candidate)| {
                !used[*index] && planar_planes_equivalent(*previous, candidate.4)
            })
        {
            used[index] = true;
            ordered.push(*candidate);
        }
    }
    for (index, candidate) in candidates.iter().enumerate() {
        if !used[index] {
            ordered.push(*candidate);
        }
    }

    let mut views = [None; PLANAR_REFLECTION_SLOTS];
    for (slot, (_, _, _, reflector, plane, ndc_rect)) in ordered.into_iter().enumerate() {
        let plane_normal = Vec3::new(plane[0], plane[1], plane[2]).normalize_or_zero();
        // TaystJK R_GetPortalOrientations/R_MirrorPoint/R_MirrorVector:
        // A targeted portal maps the viewer's pose through the source plane
        // into a remote camera frame. Unlike a mirror the transform has a
        // positive determinant, so normal front-face winding must be used.
        let (reflected_position, reflected_forward, reflected_view_proj, clip_plane) =
            if let Some(remote) = reflector.portal_camera {
                let source_normal = plane_normal;
                let source_y = quake_perpendicular(source_normal);
                let source_axes = glam::Mat3::from_cols(source_normal, source_y,
                    source_normal.cross(source_y));
                let remote_forward = Vec3::from_array(remote.camera_forward).normalize_or_zero();
                let remote_y = quake_perpendicular(remote_forward);
                // CG_Portal negates axis[1]; R_GetPortalOrientations negates
                // camera axes [0,1]. Net: (-forward, +perp, -cross).
                let camera_x = -remote_forward;
                let angle = if remote.swing {
                    if remote.rotation_speed != 0.0 {
                        time_seconds * remote.rotation_speed
                    } else {
                        remote.roll_degrees + (time_seconds * 3.0).sin() * 4.0
                    }
                } else { remote.roll_degrees };
                let spin = glam::Quat::from_axis_angle(camera_x, angle.to_radians());
                let camera_y = spin * remote_y;
                let camera_axes = glam::Mat3::from_cols(camera_x, camera_y,
                    camera_x.cross(camera_y));
                let source_origin = Vec3::from_array(remote.surface_origin);
                let surface_origin = source_origin
                    - source_normal * (source_normal.dot(source_origin) + plane[3]);
                let remote_origin = Vec3::from_array(remote.camera_origin);
                let remote_from_surface = camera_axes * source_axes.transpose();
                let remote_position = remote_origin
                    + remote_from_surface * (camera.position - surface_origin);
                let remote_forward_view = (remote_from_surface * camera.forward()).normalize_or_zero();
                let surface_from_remote = Mat4::from_translation(surface_origin)
                    * Mat4::from_mat3(source_axes * camera_axes.transpose())
                    * Mat4::from_translation(-remote_origin);
                (remote_position, remote_forward_view,
                    main_view_proj * surface_from_remote,
                    [remote_forward.x, remote_forward.y, remote_forward.z,
                        -remote_forward.dot(remote_origin)])
            } else {
                let reflected_position = reflect_point_across_plane(camera.position, plane);
                let reflected_forward = (camera.forward()
                    - 2.0 * plane_normal * camera.forward().dot(plane_normal))
                    .normalize_or_zero();
                (reflected_position, reflected_forward, main_view_proj * reflection_matrix(plane), plane)
            };
        let pvs_origin = if reflector.kind == PlanarReflectorKind::Authored {
            Vec3::from_array(reflector.pvs_origin)
        } else {
            Vec3::from_array(reflector.pvs_origin) + plane_normal
        };
        let cluster = world
            .visibility
            .as_ref()
            .and_then(|vis| vis.cluster_at(scene::jka_position(pvs_origin.to_array())));
        views[slot] = Some(PlanarReflectionView {
            kind: reflector.kind,
            plane,
            view_proj: reflected_view_proj,
            camera_position: reflected_position,
            camera_forward: reflected_forward,
            camera_portal: reflector.portal_camera.is_some(),
            clip_plane,
            cluster,
            coarse_batch_index: reflector.coarse_batch_index,
            cull_view_proj: ndc_rect_narrowing(ndc_rect.0, ndc_rect.1) * reflected_view_proj,
            ndc_rect,
        });
    }
    views
}

fn create_planar_uniform_buffer(
    device: &wgpu::Device,
    label: &str,
    uniform: &PlanarReflectionUniform,
    usage: wgpu::BufferUsages,
) -> Result<wgpu::Buffer, String> {
    let contents = bytemuck::bytes_of(uniform);
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: contents.len() as wgpu::BufferAddress,
        usage,
        mapped_at_creation: true,
    });
    // The device can be lost during the allocation itself.
    buffer
        .get_mapped_range_mut(..)
        .map_err(|error| format!("Could not initialize {label}: {error}"))?
        .copy_from_slice(contents);
    buffer.unmap();
    Ok(buffer)
}

pub(in crate::renderer) fn create_planar_reflection_resources(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    width: u32,
    height: u32,
    active: bool,
) -> Result<PlanarReflectionResources, String> {
    let color_format = PLANAR_COLOR_FORMAT;
    let width = width.max(1);
    let height = height.max(1);
    let color = target::color_texture(device, width, height, PLANAR_REFLECTION_SLOTS as u32);
    let color_array_view = color.create_view(&wgpu::TextureViewDescriptor {
        label: Some("JKA planar reflection color array view"),
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        base_array_layer: 0,
        array_layer_count: Some(PLANAR_REFLECTION_SLOTS as u32),
        ..Default::default()
    });
    let color_views = (0..PLANAR_REFLECTION_SLOTS)
        .map(|slot| {
            color.create_view(&wgpu::TextureViewDescriptor {
                label: Some("JKA planar reflection color layer"),
                dimension: Some(wgpu::TextureViewDimension::D2),
                base_array_layer: slot as u32,
                array_layer_count: Some(1),
                ..Default::default()
            })
        })
        .collect();
    let fallback_color = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("JKA planar reflection fallback array"),
        size: wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: PLANAR_REFLECTION_SLOTS as u32,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: color_format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    let fallback_view = fallback_color.create_view(&wgpu::TextureViewDescriptor {
        label: Some("JKA planar reflection fallback array view"),
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        base_array_layer: 0,
        array_layer_count: Some(PLANAR_REFLECTION_SLOTS as u32),
        ..Default::default()
    });
    let depth = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("JKA planar reflection depth"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: depth_format(),
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    let depth_view = depth.create_view(&wgpu::TextureViewDescriptor::default());
    let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("JKA planar reflection sampler"),
        address_mode_u: wgpu::AddressMode::ClampToEdge,
        address_mode_v: wgpu::AddressMode::ClampToEdge,
        address_mode_w: wgpu::AddressMode::ClampToEdge,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::MipmapFilterMode::Nearest,
        ..Default::default()
    });
    let uniform = PlanarReflectionUniform {
        planes: [[0.0; 4]; PLANAR_REFLECTION_SLOTS],
        viewport: [
            width as f32,
            height as f32,
            if active { 1.0 } else { 0.0 },
            0.0,
        ],
        debug: [0.0; 4],
    };
    let uniform_buffer = create_planar_uniform_buffer(
        device,
        "JKA planar reflection uniform",
        &uniform,
        wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
    )?;
    let reflection_pass_uniform = PlanarReflectionUniform {
        planes: [[0.0; 4]; PLANAR_REFLECTION_SLOTS],
        viewport: [width as f32, height as f32, 0.0, 0.0],
        debug: [0.0; 4],
    };
    let reflection_pass_uniform_buffer = create_planar_uniform_buffer(
        device,
        "JKA planar reflection recursion-disabled uniform",
        &reflection_pass_uniform,
        wgpu::BufferUsages::UNIFORM,
    )?;
    let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("JKA planar reflection bind group"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&color_array_view),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(&sampler),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: uniform_buffer.as_entire_binding(),
            },
        ],
    });
    let reflection_pass_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("JKA planar reflection recursion-safe bind group"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&fallback_view),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(&sampler),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: reflection_pass_uniform_buffer.as_entire_binding(),
            },
        ],
    });
    let mask_pipeline = active.then(|| create_planar_mask_pipeline(device, color_format));
    let mask_vertex_buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("JKA planar reflection mask vertices"),
        size: if active {
            (PLANAR_MASK_MAX_VERTICES * std::mem::size_of::<[f32; 2]>()) as u64
        } else {
            std::mem::size_of::<[f32; 2]>() as u64
        },
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    Ok(PlanarReflectionResources {
        _color: color,
        color_views,
        _color_array_view: color_array_view,
        _fallback_color: fallback_color,
        _depth: depth,
        depth_view,
        _sampler: sampler,
        uniform_buffer,
        _reflection_pass_uniform_buffer: reflection_pass_uniform_buffer,
        bind_group,
        reflection_pass_bind_group,
        mask_pipeline,
        mask_vertex_buffer,
        _width: width,
        _height: height,
        active,
    })
}
