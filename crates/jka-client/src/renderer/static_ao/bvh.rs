//! Static ao bvh.
use crate::renderer::{
    thread, Arc, BTreeMap, StaticAoRenderTriangle,
    StaticAoTexelSample, StaticAoTraceTriangle, StaticAoWorldSource, Vec2, Vec3,
    STATIC_AO_BVH_LEAF_TRIANGLES, STATIC_AO_LIGHTMAP_BIAS, STATIC_AO_RADIUS,
    STATIC_AO_VERTEX_BIAS,
};

#[derive(Clone, Copy)]
pub(in crate::renderer) struct StaticAoBvhNode {
    pub(in crate::renderer) minimum: [f32; 3],
    pub(in crate::renderer) maximum: [f32; 3],
    pub(in crate::renderer) left: u32,
    pub(in crate::renderer) right: u32,
    pub(in crate::renderer) start: u32,
    pub(in crate::renderer) count: u32,
}

pub(in crate::renderer) struct StaticAoBvh {
    pub(in crate::renderer) triangles: Vec<StaticAoTraceTriangle>,
    pub(in crate::renderer) indices: Vec<u32>,
    pub(in crate::renderer) nodes: Vec<StaticAoBvhNode>,
    /// Optional per-triangle oriented normals (AO and cached relighting).
    pub(in crate::renderer) facing: Vec<Vec3>,
    relight_patches: Vec<u32>,
}

pub(in crate::renderer) fn cross2(a: Vec2, b: Vec2) -> f32 {
    a.x * b.y - a.y * b.x
}

// Both consumers use exactly the same texel centers, coverage tolerance and
// triangle order, but keep their own acceptance/overwrite policy.
#[inline]
fn visit_lightmap_coverage(
    triangles: &[crate::renderer::StaticAoLightmapTriangle],
    lightmap_sizes: &[[u32; 2]],
    scale: u32,
    mut visit: impl FnMut(&crate::renderer::StaticAoLightmapTriangle, usize, [f32; 3]),
) {
    for triangle in triangles.iter() {
        let Some(&[base_width, base_height]) = lightmap_sizes.get(triangle.texture) else {
            continue;
        };
        let width = base_width.saturating_mul(scale);
        let height = base_height.saturating_mul(scale);
        if width == 0 || height == 0 {
            continue;
        }
        let size = Vec2::new(width as f32, height as f32);
        let p = triangle
            .uvs
            .map(|uv| Vec2::from_array(uv) * size - Vec2::splat(0.5));
        let denominator = cross2(p[1] - p[0], p[2] - p[0]);
        if denominator.abs() < 1.0e-8 {
            continue;
        }
        let min = p[0].min(p[1]).min(p[2]).floor();
        let max = p[0].max(p[1]).max(p[2]).ceil();
        let min_x = min.x.max(0.0) as u32;
        let min_y = min.y.max(0.0) as u32;
        let max_x = max.x.min(width.saturating_sub(1) as f32) as u32;
        let max_y = max.y.min(height.saturating_sub(1) as f32) as u32;

        for y in min_y..=max_y {
            for x in min_x..=max_x {
                let q = Vec2::new(x as f32, y as f32);
                let w1 = cross2(q - p[0], p[2] - p[0]) / denominator;
                let w2 = cross2(p[1] - p[0], q - p[0]) / denominator;
                let w0 = 1.0 - w1 - w2;
                if w0 < -0.001 || w1 < -0.001 || w2 < -0.001 {
                    continue;
                }
                let index = y as usize * width as usize + x as usize;
                visit(triangle, index, [w0, w1, w2]);
            }
        }
    }
}

pub(in crate::renderer) fn rasterize_lightmap_texels(
    triangles: &[crate::renderer::StaticAoLightmapTriangle],
    lightmap_sizes: &[[u32; 2]],
    scale: u32,
) -> Vec<Vec<Option<StaticAoTexelSample>>> {
    let scale = scale.max(1);
    let mut texels = lightmap_sizes
        .iter()
        .map(|&[width, height]| {
            let width = width.saturating_mul(scale);
            let height = height.saturating_mul(scale);
            vec![None; width as usize * height as usize]
        })
        .collect::<Vec<_>>();

    visit_lightmap_coverage(triangles, lightmap_sizes, scale, |triangle, index, [w0, w1, w2]| {
        let position = Vec3::from_array(triangle.positions[0]) * w0
            + Vec3::from_array(triangle.positions[1]) * w1
            + Vec3::from_array(triangle.positions[2]) * w2;
        let normal = (Vec3::from_array(triangle.normals[0]) * w0
            + Vec3::from_array(triangle.normals[1]) * w1
            + Vec3::from_array(triangle.normals[2]) * w2)
            .normalize_or_zero();
        if normal.length_squared() < 0.5 {
            return;
        }
        if texels[triangle.texture][index].is_none() {
            texels[triangle.texture][index] = Some(StaticAoTexelSample {
                patch_group: triangle.patch_group,
                position: position.to_array(),
                normal: normal.to_array(),
            });
        }
    });
    texels
}

/// Lightmap samples and chart owners with a gutter band. Covered luxels are
/// exactly `rasterize_lightmap_texels`/`rasterize_lightmap_owners` (first
/// triangle wins). An uncovered luxel within `reach` luxels of a triangle in
/// UV space takes the NEAREST triangle's owner (`triangle.owner`) and a sample
/// at the closest point on it, i.e. clamp-to-edge for that chart. q3map2
/// atlases have no gutters, so bilinear sampling at a chart edge reads one
/// luxel past it; this keeps that luxel lit by the chart that reads it rather
/// than by an arbitrary neighbouring island elsewhere in the map.
pub(in crate::renderer) fn rasterize_lightmap_band(
    triangles: &[crate::renderer::StaticAoLightmapTriangle],
    lightmap_sizes: &[[u32; 2]],
    reach: f32,
) -> (Vec<Vec<Option<StaticAoTexelSample>>>, Vec<Vec<u32>>) {
    let mut samples = rasterize_lightmap_texels(triangles, lightmap_sizes, 1);
    let mut owners = rasterize_lightmap_owners(triangles, lightmap_sizes, 1);
    let mut best: Vec<Vec<f32>> = lightmap_sizes
        .iter()
        .map(|&[w, h]| vec![f32::INFINITY; w as usize * h as usize])
        .collect();
    let mut band: Vec<Vec<Option<StaticAoTexelSample>>> =
        samples.iter().map(|page| vec![None; page.len()]).collect();
    for triangle in triangles {
        let Some(&[width, height]) = lightmap_sizes.get(triangle.texture) else {
            continue;
        };
        if width == 0 || height == 0 || triangle.owner == 0 {
            continue;
        }
        let size = Vec2::new(width as f32, height as f32);
        let p = triangle.uvs.map(|uv| Vec2::from_array(uv) * size - Vec2::splat(0.5));
        if cross2(p[1] - p[0], p[2] - p[0]).abs() < 1.0e-8 {
            continue;
        }
        let min = (p[0].min(p[1]).min(p[2]) - Vec2::splat(reach)).floor().max(Vec2::ZERO);
        let max = (p[0].max(p[1]).max(p[2]) + Vec2::splat(reach))
            .ceil()
            .min(size - Vec2::ONE);
        if max.x < min.x || max.y < min.y {
            continue;
        }
        let page = triangle.texture;
        for y in min.y as u32..=max.y as u32 {
            for x in min.x as u32..=max.x as u32 {
                let index = y as usize * width as usize + x as usize;
                if samples[page][index].is_some() {
                    continue;
                }
                let q = Vec2::new(x as f32, y as f32);
                let (closest, bary) = closest_point_on_triangle_2d(q, p);
                let distance = closest.distance(q);
                if distance > reach || distance >= best[page][index] {
                    continue;
                }
                let position = Vec3::from_array(triangle.positions[0]) * bary[0]
                    + Vec3::from_array(triangle.positions[1]) * bary[1]
                    + Vec3::from_array(triangle.positions[2]) * bary[2];
                let normal = (Vec3::from_array(triangle.normals[0]) * bary[0]
                    + Vec3::from_array(triangle.normals[1]) * bary[1]
                    + Vec3::from_array(triangle.normals[2]) * bary[2])
                    .normalize_or_zero();
                if normal.length_squared() < 0.5 {
                    continue;
                }
                best[page][index] = distance;
                owners[page][index] = triangle.owner;
                band[page][index] = Some(StaticAoTexelSample {
                    patch_group: triangle.patch_group,
                    position: position.to_array(),
                    normal: normal.to_array(),
                });
            }
        }
    }
    for (page, extra) in samples.iter_mut().zip(band) {
        for (sample, extra) in page.iter_mut().zip(extra) {
            if sample.is_none() {
                *sample = extra;
            }
        }
    }
    (samples, owners)
}

/// Closest point on a 2D triangle and its barycentric weights (Ericson,
/// Real-Time Collision Detection 5.1.5).
fn closest_point_on_triangle_2d(q: Vec2, t: [Vec2; 3]) -> (Vec2, [f32; 3]) {
    let (a, b, c) = (t[0], t[1], t[2]);
    let ab = b - a;
    let ac = c - a;
    let ap = q - a;
    let d1 = ab.dot(ap);
    let d2 = ac.dot(ap);
    if d1 <= 0.0 && d2 <= 0.0 {
        return (a, [1.0, 0.0, 0.0]);
    }
    let bp = q - b;
    let d3 = ab.dot(bp);
    let d4 = ac.dot(bp);
    if d3 >= 0.0 && d4 <= d3 {
        return (b, [0.0, 1.0, 0.0]);
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let v = d1 / (d1 - d3);
        return (a + ab * v, [1.0 - v, v, 0.0]);
    }
    let cp = q - c;
    let d5 = ab.dot(cp);
    let d6 = ac.dot(cp);
    if d6 >= 0.0 && d5 <= d6 {
        return (c, [0.0, 0.0, 1.0]);
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let w = d2 / (d2 - d6);
        return (a + ac * w, [1.0 - w, 0.0, w]);
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        return (b + (c - b) * w, [0.0, 1.0 - w, w]);
    }
    let denom = 1.0 / (va + vb + vc);
    let v = vb * denom;
    let w = vc * denom;
    (a + ab * v + ac * w, [1.0 - v - w, v, w])
}

pub(in crate::renderer) fn rasterize_lightmap_owners(
    triangles: &[crate::renderer::StaticAoLightmapTriangle],
    lightmap_sizes: &[[u32; 2]],
    scale: u32,
) -> Vec<Vec<u32>> {
    let scale = scale.max(1);
    let mut owners = lightmap_sizes
        .iter()
        .map(|&[width, height]| {
            let width = width.saturating_mul(scale);
            let height = height.saturating_mul(scale);
            vec![0u32; width as usize * height as usize]
        })
        .collect::<Vec<_>>();

    visit_lightmap_coverage(triangles, lightmap_sizes, scale, |triangle, index, _| {
        if owners[triangle.texture][index] == 0 {
            owners[triangle.texture][index] = triangle.owner;
        }
    });
    owners
}

/// Edge-aware 3x3 box over traced visibility: averages only texels of the same
/// surface with a similar normal and on the same plane, so it softens the
/// 1/N ray-count steps without bleeding across creases or chart borders.
pub(in crate::renderer) fn smooth_static_ao_mask(
    mask: &mut [u8],
    texels: &[Option<crate::renderer::StaticAoTexelSample>],
    owners: &[u32],
    width: u32,
    height: u32,
) {
    let source = mask.to_vec();
    let (w, h) = (width as i32, height as i32);
    for y in 0..h {
        for x in 0..w {
            let index = (y * w + x) as usize;
            let Some(centre) = texels[index] else {
                continue;
            };
            let owner = owners[index];
            let normal = Vec3::from_array(centre.normal);
            let position = Vec3::from_array(centre.position);
            let mut total = 0u32;
            let mut count = 0u32;
            for ny in (y - 1).max(0)..=(y + 1).min(h - 1) {
                for nx in (x - 1).max(0)..=(x + 1).min(w - 1) {
                    let neighbor = (ny * w + nx) as usize;
                    let Some(sample) = texels[neighbor] else {
                        continue;
                    };
                    if owners[neighbor] != owner
                        || normal.dot(Vec3::from_array(sample.normal)) < 0.9
                        || normal.dot(Vec3::from_array(sample.position) - position).abs() > 1.0
                    {
                        continue;
                    }
                    total += u32::from(source[neighbor]);
                    count += 1;
                }
            }
            if count != 0 {
                mask[index] = ((total + count / 2) / count) as u8;
            }
        }
    }
}

pub(in crate::renderer) fn dilate_static_ao_mask(
    mask: &mut [u8],
    covered: &mut [u8],
    width: u32,
    height: u32,
    scale: u32,
) {
    // Preserve the atlas/page padding at the AO supersampling scale. Two native
    // texels of dilation becomes 2*scale high-resolution texels.
    for _ in 0..(2 * scale.max(1)) {
        let previous_mask = mask.to_vec();
        let previous_covered = covered.to_vec();
        let mut changed = false;
        for y in 0..height as i32 {
            for x in 0..width as i32 {
                let index = y as usize * width as usize + x as usize;
                if previous_covered[index] != 0 {
                    continue;
                }
                let mut total = 0u32;
                let mut count = 0u32;
                for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                    let nx = x + dx;
                    let ny = y + dy;
                    if nx < 0 || ny < 0 || nx >= width as i32 || ny >= height as i32 {
                        continue;
                    }
                    let neighbor = ny as usize * width as usize + nx as usize;
                    if previous_covered[neighbor] != 0 {
                        total += u32::from(previous_mask[neighbor]);
                        count += 1;
                    }
                }
                if count != 0 {
                    mask[index] = (total / count) as u8;
                    covered[index] = 1;
                    changed = true;
                }
            }
        }
        if !changed {
            break;
        }
    }
}

pub(in crate::renderer) fn static_ao_trace_triangle(
    triangle: StaticAoRenderTriangle,
) -> StaticAoTraceTriangle {
    let origin = Vec3::from_array(triangle.positions[0]);
    let b = Vec3::from_array(triangle.positions[1]);
    let c = Vec3::from_array(triangle.positions[2]);
    let edge1 = b - origin;
    let edge2 = c - origin;
    let minimum = origin.min(b).min(c);
    let maximum = origin.max(b).max(c);
    StaticAoTraceTriangle {
        origin,
        edge1,
        edge2,
        minimum,
        maximum,
        centroid: (origin + b + c) / 3.0,
    }
}

impl StaticAoBvh {
    pub(in crate::renderer) fn build(
        triangles: Arc<Vec<StaticAoRenderTriangle>>,
    ) -> Result<Self, String> {
        if triangles.is_empty() {
            return Err("map has no opaque render triangles for HQ AO".into());
        }
        // Convert once into the exact representation used by the hot ray loop.
        // This avoids rebuilding triangle edges / Vec3 values for every ray hit test.
        let triangles = triangles
            .iter()
            .copied()
            .map(static_ao_trace_triangle)
            .collect::<Vec<_>>();
        let mut indices = (0..triangles.len() as u32).collect::<Vec<_>>();
        let mut nodes = Vec::with_capacity(triangles.len().saturating_mul(2));
        Self::build_node(&triangles, &mut indices, &mut nodes, 0, triangles.len());
        Ok(Self {
            triangles,
            indices,
            nodes,
            facing: Vec::new(),
            relight_patches: Vec::new(),
        })
    }

    /// Attach `collect_static_ao_render_facing` normals (same triangle order),
    /// enabling the backface and coincident-twin tests of `trace_ao`.
    pub(in crate::renderer) fn with_facing(mut self, facing: &[[f32; 3]]) -> Self {
        if facing.len() == self.triangles.len() {
            self.facing = facing.iter().map(|n| Vec3::from_array(*n)).collect();
        }
        self
    }

    /// Only the cached relighting BVH attaches reverse-patch group tags. The
    /// ordinary AO and all unrelated visibility callers keep their old policy.
    pub(in crate::renderer) fn with_relight_patches(mut self, groups: Vec<u32>) -> Self {
        if groups.len() == self.triangles.len() {
            self.relight_patches = groups;
        }
        self
    }

    pub(in crate::renderer) fn relight_patch(&self, triangle: usize) -> u32 {
        self.relight_patches.get(triangle).copied().unwrap_or(0)
    }

    /// A local reversed-sheet hit, not a general backface-culling rule. Require
    /// both receiver and caster to belong to the same matched BSP patch pair;
    /// the hit itself must be nearby as well as near the receiver plane.
    pub(in crate::renderer) fn is_relight_twin(&self, surface: Vec3, normal: Vec3,
        group: u32, triangle: usize, bary: [f32; 3]) -> bool {
        const TWIN_DISTANCE: f32 = 8.0;
        if group == 0 || self.relight_patch(triangle) != (((group - 1) ^ 1) + 1) { return false; }
        let Some(&facing) = self.facing.get(triangle) else { return false; };
        let t = &self.triangles[triangle];
        if facing.dot(normal) >= -0.9
            || facing.dot(surface - t.origin).abs() >= TWIN_DISTANCE { return false; }
        let hit = t.origin + t.edge1 * bary[1] + t.edge2 * bary[2];
        hit.distance_squared(surface) < TWIN_DISTANCE * TWIN_DISTANCE
    }

    /// AO ray from a surface point (`surface`, `normal`). Skips the surface's
    /// own back-to-back twin: a triangle facing the opposite way within
    /// `STATIC_AO_TWIN_DISTANCE` of the point's plane, as in two-sided cloth
    /// built from two reversed patches whose tessellations differ by a few
    /// units. Returns the hit triangle's oriented normal (zero if unknown).
    pub(in crate::renderer) fn trace_ao(
        &self,
        surface: Vec3,
        normal: Vec3,
        start: Vec3,
        direction: Vec3,
        max_distance: f32,
    ) -> Option<Vec3> {
        const STATIC_AO_TWIN_DISTANCE: f32 = 8.0;
        self.trace_hit_filtered(start, direction, max_distance, |triangle, _| {
            let Some(&facing) = self.facing.get(triangle) else {
                return true;
            };
            !(facing.dot(normal) < -0.9
                && facing.dot(surface - self.triangles[triangle].origin).abs() < STATIC_AO_TWIN_DISTANCE)
        })
        .map(|(_, triangle, _)| self.facing.get(triangle).copied().unwrap_or(Vec3::ZERO))
    }

    pub(in crate::renderer) fn build_node(
        triangles: &[StaticAoTraceTriangle],
        indices: &mut [u32],
        nodes: &mut Vec<StaticAoBvhNode>,
        start: usize,
        end: usize,
    ) -> u32 {
        let mut minimum = Vec3::splat(f32::INFINITY);
        let mut maximum = Vec3::splat(f32::NEG_INFINITY);
        let mut centroid_min = Vec3::splat(f32::INFINITY);
        let mut centroid_max = Vec3::splat(f32::NEG_INFINITY);
        for &index in &indices[start..end] {
            let triangle = triangles[index as usize];
            minimum = minimum.min(triangle.minimum);
            maximum = maximum.max(triangle.maximum);
            centroid_min = centroid_min.min(triangle.centroid);
            centroid_max = centroid_max.max(triangle.centroid);
        }
        let node_index = nodes.len() as u32;
        nodes.push(StaticAoBvhNode {
            minimum: minimum.to_array(),
            maximum: maximum.to_array(),
            left: u32::MAX,
            right: u32::MAX,
            start: start as u32,
            count: (end - start) as u32,
        });
        if end - start <= STATIC_AO_BVH_LEAF_TRIANGLES {
            return node_index;
        }
        let extent = centroid_max - centroid_min;
        let axis = if extent.x >= extent.y && extent.x >= extent.z {
            0
        } else if extent.y >= extent.z {
            1
        } else {
            2
        };
        indices[start..end].sort_unstable_by(|&a, &b| {
            triangles[a as usize].centroid[axis].total_cmp(&triangles[b as usize].centroid[axis])
        });
        let middle = start + (end - start) / 2;
        let left = Self::build_node(triangles, indices, nodes, start, middle);
        let right = Self::build_node(triangles, indices, nodes, middle, end);
        nodes[node_index as usize].left = left;
        nodes[node_index as usize].right = right;
        nodes[node_index as usize].count = 0;
        node_index
    }

    pub(in crate::renderer) fn ray_bounds_near(
        origin: Vec3,
        direction: Vec3,
        inverse_direction: Vec3,
        minimum: Vec3,
        maximum: Vec3,
        max_t: f32,
    ) -> Option<f32> {
        let mut near = 0.0f32;
        let mut far = max_t;
        for axis in 0..3 {
            if direction[axis].abs() < 1.0e-8 {
                if origin[axis] < minimum[axis] || origin[axis] > maximum[axis] {
                    return None;
                }
                continue;
            }
            let mut t0 = (minimum[axis] - origin[axis]) * inverse_direction[axis];
            let mut t1 = (maximum[axis] - origin[axis]) * inverse_direction[axis];
            if t0 > t1 {
                std::mem::swap(&mut t0, &mut t1);
            }
            near = near.max(t0);
            far = far.min(t1);
            if far < near {
                return None;
            }
        }
        (far >= 0.0 && near <= max_t).then_some(near.max(0.0))
    }

    #[inline]
    pub(in crate::renderer) fn ray_triangle_distance(
        origin: Vec3,
        direction: Vec3,
        triangle: StaticAoTraceTriangle,
    ) -> Option<f32> {
        Self::ray_triangle_hit(origin, direction, triangle).map(|hit| hit.0)
    }

    #[inline]
    fn ray_triangle_hit(
        origin: Vec3,
        direction: Vec3,
        triangle: StaticAoTraceTriangle,
    ) -> Option<(f32, [f32; 3])> {
        let p = direction.cross(triangle.edge2);
        let determinant = triangle.edge1.dot(p);
        if determinant.abs() < 1.0e-7 {
            return None;
        }
        let inverse = 1.0 / determinant;
        let t = origin - triangle.origin;
        let u = t.dot(p) * inverse;
        if !(0.0..=1.0).contains(&u) {
            return None;
        }
        let q = t.cross(triangle.edge1);
        let v = direction.dot(q) * inverse;
        if v < 0.0 || u + v > 1.0 {
            return None;
        }
        let distance = triangle.edge2.dot(q) * inverse;
        (distance > 0.001 && distance.is_finite()).then_some((distance, [1.0 - u - v, u, v]))
    }

    pub(in crate::renderer) fn trace(
        &self,
        origin: Vec3,
        direction: Vec3,
        max_distance: f32,
    ) -> Option<f32> {
        self.trace_filtered(origin, direction, max_distance, |_, _| true)
    }

    /// Rejected intersections do not hide more distant geometry. The callback
    /// can accumulate transmission through cutouts before accepting an opaque hit.
    pub(in crate::renderer) fn trace_filtered(
        &self,
        origin: Vec3,
        direction: Vec3,
        max_distance: f32,
        accept: impl FnMut(usize, [f32; 3]) -> bool,
    ) -> Option<f32> {
        self.trace_hit_filtered(origin, direction, max_distance, accept).map(|hit| hit.0)
    }

    /// Closest accepted hit, including source triangle and barycentrics for
    /// cold-path light transport. Callback visits are not distance ordered.
    pub(in crate::renderer) fn trace_hit_filtered(
        &self,
        origin: Vec3,
        direction: Vec3,
        max_distance: f32,
        mut accept: impl FnMut(usize, [f32; 3]) -> bool,
    ) -> Option<(f32, usize, [f32; 3])> {
        let inverse_direction = Vec3::new(
            if direction.x.abs() >= 1.0e-8 {
                1.0 / direction.x
            } else {
                f32::INFINITY
            },
            if direction.y.abs() >= 1.0e-8 {
                1.0 / direction.y
            } else {
                f32::INFINITY
            },
            if direction.z.abs() >= 1.0e-8 {
                1.0 / direction.z
            } else {
                f32::INFINITY
            },
        );
        let root = self.nodes[0];
        let root_near = Self::ray_bounds_near(
            origin,
            direction,
            inverse_direction,
            Vec3::from_array(root.minimum),
            Vec3::from_array(root.maximum),
            max_distance,
        )?;

        let mut closest = max_distance;
        let mut hit = None;
        // Near-first traversal lets a close hit tighten `closest` before we visit
        // the far branch, pruning a large amount of work in dense BSP scenes.
        let mut stack = [(0_u32, 0.0_f32); 64];
        let mut stack_len = 1usize;
        stack[0] = (0, root_near);
        while stack_len != 0 {
            stack_len -= 1;
            let (node_index, node_near) = stack[stack_len];
            if node_near > closest {
                continue;
            }
            let node = self.nodes[node_index as usize];
            if node.count != 0 {
                let start = node.start as usize;
                let end = start + node.count as usize;
                for &triangle_index in &self.indices[start..end] {
                    let triangle = self.triangles[triangle_index as usize];
                    if let Some((distance, barycentric)) = Self::ray_triangle_hit(origin, direction, triangle)
                    {
                        if distance < closest && accept(triangle_index as usize, barycentric) {
                            closest = distance;
                            hit = Some((distance, triangle_index as usize, barycentric));
                        }
                    }
                }
                continue;
            }

            let left = self.nodes[node.left as usize];
            let right = self.nodes[node.right as usize];
            let left_near = Self::ray_bounds_near(
                origin,
                direction,
                inverse_direction,
                Vec3::from_array(left.minimum),
                Vec3::from_array(left.maximum),
                closest,
            );
            let right_near = Self::ray_bounds_near(
                origin,
                direction,
                inverse_direction,
                Vec3::from_array(right.minimum),
                Vec3::from_array(right.maximum),
                closest,
            );
            if stack_len + 2 > stack.len() {
                break;
            }
            match (left_near, right_near) {
                (Some(left_t), Some(right_t)) if left_t <= right_t => {
                    stack[stack_len] = (node.right, right_t);
                    stack[stack_len + 1] = (node.left, left_t);
                    stack_len += 2;
                }
                (Some(left_t), Some(right_t)) => {
                    stack[stack_len] = (node.left, left_t);
                    stack[stack_len + 1] = (node.right, right_t);
                    stack_len += 2;
                }
                (Some(left_t), None) => {
                    stack[stack_len] = (node.left, left_t);
                    stack_len += 1;
                }
                (None, Some(right_t)) => {
                    stack[stack_len] = (node.right, right_t);
                    stack_len += 1;
                }
                (None, None) => {}
            }
        }
        hit
    }
}

/// Stratified directions uniform in solid angle over the hemisphere:
/// `[radial, z]` with z uniform in (0, 1). Uniform (not cosine) weighting is
/// what the live "uniformly weighted" GT-VBAO integrates.
pub(in crate::renderer) fn static_ao_sample_pattern(samples: u32) -> Vec<[f32; 2]> {
    let samples = samples.clamp(1, 128);
    (0..samples)
        .map(|sample| {
            let z = (sample as f32 + 0.5) / samples as f32;
            [(1.0 - z * z).max(0.0).sqrt(), z]
        })
        .collect()
}

pub(in crate::renderer) fn static_ao_hq_visibility(
    bvh: &StaticAoBvh,
    render_position: [f32; 3],
    render_normal: [f32; 3],
    sample_pattern: &[[f32; 2]],
    range_scale: f32,
) -> u8 {
    let position = Vec3::from_array(render_position);
    let normal = Vec3::from_array(render_normal).normalize_or_zero();
    if normal.length_squared() < 0.5 || sample_pattern.is_empty() {
        return 255;
    }
    let helper = if normal.z.abs() < 0.9 {
        Vec3::Z
    } else {
        Vec3::Y
    };
    let tangent = normal.cross(helper).normalize_or_zero();
    let bitangent = normal.cross(tangent).normalize_or_zero();
    let start = position + normal * STATIC_AO_LIGHTMAP_BIAS;
    const GOLDEN_COS: f32 = -0.737_368_8;
    const GOLDEN_SIN: f32 = 0.675_490_4;
    // One ray set for every texel (no per-texel rotation): the field is then
    // smooth, so adaptive refinement interpolates it, instead of per-texel
    // noise that 8-32 binary rays cannot average out.
    let (mut sin_phi, mut cos_phi) = (0.0f32, 1.0f32);
    // Same quantity as the live GT-VBAO: occluded fraction of the hemisphere's
    // solid angle within the radius (binary, no distance falloff). The live
    // pass estimates it from the depth buffer; here it is traced exactly.
    let radius = STATIC_AO_RADIUS * range_scale;
    let mut hits = 0u32;
    for &[radial, z] in sample_pattern {
        let direction = tangent * (radial * cos_phi) + bitangent * (radial * sin_phi) + normal * z;
        let next_cos = cos_phi * GOLDEN_COS - sin_phi * GOLDEN_SIN;
        let next_sin = sin_phi * GOLDEN_COS + cos_phi * GOLDEN_SIN;
        cos_phi = next_cos;
        sin_phi = next_sin;
        if bvh.trace_ao(position, normal, start, direction, radius).is_some() {
            hits += 1;
        }
    }
    let visibility = 1.0 - hits as f32 / sample_pattern.len() as f32;
    (visibility * 255.0 + 0.5) as u8
}

/// Visibility of one surface point for the vertex-lit path (same quantity as
/// `static_ao_hq_visibility`), or `None` when the point lies inside another
/// solid: many rays then meet triangles from behind (against their shading
/// orientation), e.g. where separate misc_model pieces interpenetrate.
fn static_ao_point_visibility(
    bvh: &StaticAoBvh,
    position: Vec3,
    normal: Vec3,
    sample_pattern: &[[f32; 2]],
    radius: f32,
) -> Option<f32> {
    if normal.length_squared() < 0.5 || sample_pattern.is_empty() {
        return Some(1.0);
    }
    let helper = if normal.z.abs() < 0.9 { Vec3::Z } else { Vec3::Y };
    let tangent = normal.cross(helper).normalize_or_zero();
    let bitangent = normal.cross(tangent).normalize_or_zero();
    let start = position + normal * STATIC_AO_VERTEX_BIAS;
    const GOLDEN_COS: f32 = -0.737_368_8;
    const GOLDEN_SIN: f32 = 0.675_490_4;
    let (mut sin_phi, mut cos_phi) = (0.0f32, 1.0f32);
    let (mut hits, mut back) = (0u32, 0u32);
    for &[radial, z] in sample_pattern {
        let direction = tangent * (radial * cos_phi) + bitangent * (radial * sin_phi) + normal * z;
        let next_cos = cos_phi * GOLDEN_COS - sin_phi * GOLDEN_SIN;
        let next_sin = sin_phi * GOLDEN_COS + cos_phi * GOLDEN_SIN;
        cos_phi = next_cos;
        sin_phi = next_sin;
        if let Some(facing) = bvh.trace_ao(position, normal, start, direction, radius) {
            hits += 1;
            if direction.dot(facing) > 0.0 {
                back += 1;
            }
        }
    }
    let count = sample_pattern.len() as u32;
    (back * 4 <= count).then(|| 1.0 - hits as f32 / count as f32)
}

/// Area-averaged AO of one vertex: the mean over the part of each adjacent
/// triangle the vertex represents. A single trace at the vertex would let one
/// crease vertex darken a whole long model triangle by interpolation.
fn static_ao_vertex_region_visibility(
    bvh: &StaticAoBvh,
    source: &StaticAoWorldSource,
    triangles: &[(u32, u8)],
    sample_pattern: &[[f32; 2]],
    radius: f32,
) -> u8 {
    let (mut total, mut weight) = (0.0f32, 0.0f32);
    for &(base, corner) in triangles {
        let Some(vertices) = source.vertices.get(base as usize..base as usize + 3) else {
            continue;
        };
        let p = [0, 1, 2].map(|i| Vec3::from_array(vertices[i].position));
        let n = [0, 1, 2].map(|i| Vec3::from_array(vertices[i].normal));
        let area = 0.5 * (p[1] - p[0]).cross(p[2] - p[0]).length();
        if area < 1.0e-3 {
            continue;
        }
        // Two points between the vertex and the triangle centroid.
        for own in [0.85f32, 0.55] {
            let mut b = [(1.0 - own) * 0.5; 3];
            b[corner as usize] = own;
            let position = p[0] * b[0] + p[1] * b[1] + p[2] * b[2];
            let normal = (n[0] * b[0] + n[1] * b[1] + n[2] * b[2]).normalize_or_zero();
            if let Some(visibility) =
                static_ao_point_visibility(bvh, position, normal, sample_pattern, radius)
            {
                total += visibility * area;
                weight += area;
            }
        }
    }
    let visibility = if weight > 0.0 { total / weight } else { 1.0 };
    (visibility.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
}

pub(in crate::renderer) fn static_ao_worker_count() -> usize {
    let logical_workers = thread::available_parallelism().map_or(4, |count| count.get());
    // The bake is asynchronous and cacheable. Use most of the CPU, but leave one
    // logical core for the render/game threads so enabling BAKED remains responsive.
    logical_workers.saturating_sub(1).clamp(1, 16)
}

pub(in crate::renderer) fn bake_static_structural_vertex_ao(
    source: &StaticAoWorldSource,
    bvh: Arc<StaticAoBvh>,
    sample_pattern: Arc<Vec<[f32; 2]>>,
    range_scale: f32,
    workers: usize,
) -> Vec<u8> {
    let mut values = vec![255u8; source.vertices.len()];
    // Vertex AO is only for true LIGHTMAP_BY_VERTEX/static-model receivers.
    // Lightmapped BSP is handled exclusively in lightmap space.
    // Unique (position, normal) -> every adjacent triangle (base, corner).
    let mut unique_lookup = BTreeMap::<[u32; 6], usize>::new();
    let mut unique_triangles = Vec::<Vec<(u32, u8)>>::new();
    let mut vertex_to_unique = vec![usize::MAX; source.vertices.len()];
    for (index, vertex) in source.vertices.iter().enumerate() {
        let corner = source.vertex_ao_receivers.get(index).copied().unwrap_or(0);
        if corner == 0 {
            continue;
        }
        let corner = corner - 1;
        let key = [
            vertex.position[0].to_bits(),
            vertex.position[1].to_bits(),
            vertex.position[2].to_bits(),
            vertex.normal[0].to_bits(),
            vertex.normal[1].to_bits(),
            vertex.normal[2].to_bits(),
        ];
        let unique_index = *unique_lookup.entry(key).or_insert_with(|| {
            unique_triangles.push(Vec::new());
            unique_triangles.len() - 1
        });
        unique_triangles[unique_index].push(((index - usize::from(corner)) as u32, corner));
        vertex_to_unique[index] = unique_index;
    }

    let radius = STATIC_AO_RADIUS * range_scale;
    let mut unique_values = vec![255u8; unique_triangles.len()];
    let chunk_size = unique_values.len().div_ceil(workers).max(1);
    thread::scope(|scope| {
        for (value_chunk, triangle_chunk) in unique_values
            .chunks_mut(chunk_size)
            .zip(unique_triangles.chunks(chunk_size))
        {
            let bvh = Arc::clone(&bvh);
            let sample_pattern = Arc::clone(&sample_pattern);
            std::thread::Builder::new().name("jka-static-ao-vertex".into()).spawn_scoped(scope, move || {
                for (visibility, triangles) in value_chunk.iter_mut().zip(triangle_chunk.iter()) {
                    *visibility = static_ao_vertex_region_visibility(
                        &bvh,
                        source,
                        triangles,
                        &sample_pattern,
                        radius,
                    );
                }
            }).expect("spawn named worker");
        }
    });

    for (index, &unique_index) in vertex_to_unique.iter().enumerate() {
        if unique_index != usize::MAX {
            values[index] = unique_values[unique_index];
        }
    }
    rverbose!(
        1,
        "Static BSP AO worker: vertex-lit AO baked {} receiver vertices / {} unique x {} rays ({} threads)",
        vertex_to_unique.iter().filter(|&&index| index != usize::MAX).count(),
        unique_triangles.len(),
        sample_pattern.len(),
        workers
    );
    values
}

#[cfg(test)]
mod lightmap_coverage_tests {
    use super::*;
    use crate::renderer::StaticAoLightmapTriangle;

    #[test]
    fn relight_reverse_patch_skips_only_its_local_twin() {
        let triangle = |y| StaticAoRenderTriangle { positions: [[-4.0,y,-4.0], [4.0,y,-4.0], [0.0,y,4.0]] };
        let bvh = StaticAoBvh::build(Arc::new(vec![triangle(1.0), triangle(2.0), triangle(10.0)]))
            .unwrap().with_facing(&[[-0.0,-1.0,0.0]; 3]).with_relight_patches(vec![2, 0, 2]);
        let surface = Vec3::ZERO;
        let start = Vec3::Y * 0.5;
        let bary = [0.25, 0.25, 0.5];
        assert!(bvh.is_relight_twin(surface, Vec3::Y, 1, 0, bary));
        assert!(!bvh.is_relight_twin(surface, Vec3::Y, 0, 0, bary));
        assert!(!bvh.is_relight_twin(surface, Vec3::Y, 2, 0, bary));
        assert!(!bvh.is_relight_twin(surface, Vec3::Y, 1, 1, bary));
        assert!(!bvh.is_relight_twin(surface, Vec3::Y, 1, 2, bary));
        let hit = bvh.trace_filtered(start, Vec3::Y, 20.0, |i, b| !bvh.is_relight_twin(surface, Vec3::Y, 1, i, b));
        assert_eq!(hit, Some(1.5), "nearby real brush still casts a shadow");
    }

    #[test]
    fn coverage_preserves_first_owner_and_first_valid_sample() {
        let triangle = |owner, normal, z| StaticAoLightmapTriangle {
            material: 0,
            texture: 0,
            owner,
            patch_group: 0,
            positions: [[0.0, 0.0, z], [2.0, 0.0, z], [0.0, 2.0, z]],
            normals: [normal; 3],
            uvs: [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]],
        };
        let triangles = [
            triangle(7, [0.0; 3], 1.0),
            triangle(9, [0.0, 0.0, 1.0], 2.0),
            triangle(11, [0.0, 0.0, 1.0], 3.0),
        ];
        let owners = rasterize_lightmap_owners(&triangles, &[[2, 2]], 0);
        let samples = rasterize_lightmap_texels(&triangles, &[[2, 2]], 0);
        // Three centers lie on/inside this triangle; the fourth lies outside.
        assert_eq!(owners[0], [7, 7, 7, 0]);
        for sample in &samples[0][..3] {
            let sample = sample.as_ref().expect("later valid normal supplies the sample");
            assert_eq!(sample.position[2], 2.0);
            assert_eq!(sample.normal, [0.0, 0.0, 1.0]);
        }
        assert!(samples[0][3].is_none());
    }
}
