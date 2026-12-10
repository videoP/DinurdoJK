//! Lighting.
use crate::scene::{
    materials, render_position, AssetSearchPath, BTreeSet, Bsp, ClassicEntityLightGrid,
    ClassicLightGridCell, CullMode, DirectionalSun, DrawBatch, DrawClass, DynamicLight,
    DynamicLightFalloff, GpuVertex, StaticLightGrid, SurfaceMaterial, Vec3, VoxelProbeGi,
    MAX_REALTIME_SURFACE_LIGHTS, MAX_SURFACE_LIGHT_SUBDIVISION_DEPTH,
    MAX_VOXEL_GI_SURFACE_LIGHTS, VOXEL_GI_MAX_AXIS,
    VOXEL_GI_MAX_RADIANCE, VOXEL_GI_MIN_CELL_SIZE, VOXEL_GI_PROPAGATION,
    VOXEL_GI_PROPAGATION_STEPS,
};
use crate::scene::{parse_light_triplet, parse_map_f32, SourceMapLighting};


/// Relative shadow strength of a world-flare lamp versus an authored lamp of
/// the same radius (1.0 = authored). Tune this one constant: lower = fainter
/// flare shadows, higher = darker. 0.02 is very subtle, 0.08 clearly visible, 0.3 strong.
pub(in crate::scene) const FLARE_SHADOW_STRENGTH: f32 = 0.3;

/// Keep BSP MST_FLARE candidates independent of authored, shader and EFX
/// emitters until the complete catalog is available. The renderer's shared
/// 32-unit fixture grouping combines their *shadow selection*, not the baked
/// irradiance or independently switchable source properties.
///
/// A flare is an omnidirectional point lamp at its authored origin. Its normal
/// is NOT a trustworthy emitter direction: q3map2 gives every `light` entity
/// flare the default -Z (or the spotlight target direction), and only
/// shader-flare surfaces carry a real surface normal (already offset 2 units).
/// `clear_origin` moves an origin that sits inside solid world geometry out
/// to the nearest open space (see `flare_lamp_origin`); the static cubemap
/// draws both sides of every triangle, so a lamp embedded in its fixture sees
/// that fixture at every direction and its static visibility is zero
/// everywhere. Returns (lamps added, lamps relocated).
pub(in crate::scene) fn append_world_flare_shadow_sources(
    static_bake_lights: &mut Vec<DynamicLight>,
    flares: &[crate::scene::WorldFlare],
    clear_origin: impl Fn([f32; 3]) -> [f32; 3],
) -> (usize, usize) {
    let mut inferred = 0;
    let mut relocated = 0;
    for flare in flares {
        if !flare.origin.iter().chain(flare.color.iter()).all(|v| v.is_finite())
            || !flare.radius.is_finite() || flare.color.iter().all(|c| *c <= 0.0)
        {
            continue;
        }
        let origin = clear_origin(flare.origin);
        if origin != flare.origin { relocated += 1; }
        let center = Vec3::from_array(render_position(origin));
        // The BSP flare size is a sprite hint, not a physical falloff radius.
        let radius = (flare.radius * 8.0).clamp(192.0, 512.0);
        let max_color = flare.color.iter().copied().fold(0.0_f32, f32::max);
        let color = flare.color.map(|c| (c.max(0.0) / max_color).clamp(0.0, 1.0));
        // Receiver-side shadow strength uses the same energy convention as an
        // authored unit-intensity point/area lamp (intensity * radius^2 * 0.35,
        // see `shape.y` in upload_light_buffer). The previous constant 1000
        // was ~56x weaker at r=400: the moving-caster correction removed only
        // ~1-2% of the lightmap, so selected and correctly rendered flare
        // shadows were visually absent.
        // FLARE_SHADOW_STRENGTH then scales that down: at 1.0 the correction
        // saturates the receiver's 52% cap out to ~225 units (too dark for a
        // decorative lamp); 0.3 gives a strong shadow (r=400 -> power ~16800,
        // several times a typical glow fixture) and keeps flares from
        // outranking glow lamps for slots.
        let intensity = 1.0_f32;
        let shadow_power = intensity * radius * radius * 0.35 * FLARE_SHADOW_STRENGTH;
        static_bake_lights.push(DynamicLight {
            position: center.to_array(), color, radius, intensity,
            shadow_power, falloff: DynamicLightFalloff::Smooth,
            surface_lighting: true, emitter_normal: [0.0; 3],
            emitter_two_sided: false, angle_attenuation: false,
            angle_scale: 0.0, extra_distance: 0.0,
            shader_promotion_mask: crate::scene::WORLD_FLARE_SHADOW_SOURCE,
        });
        inferred += 1;
    }
    (inferred, relocated)
}

/// True when `p` (JKA space) lies inside a solid brush of the world model.
pub(in crate::scene) fn point_in_world_solid(bsp: &Bsp, p: [f32; 3]) -> bool {
    const CONTENTS_SOLID: u32 = 0x0000_0001;
    let Some(world) = bsp.models.first() else { return false; };
    world.brushes.clone().any(|index| {
        let Some(brush) = bsp.brushes.get(index) else { return false; };
        if brush.sides.is_empty()
            || bsp.shaders.get(brush.shader).is_none_or(|s| s.contents & CONTENTS_SOLID == 0)
        {
            return false;
        }
        brush.sides.clone().all(|side| {
            bsp.brush_sides.get(side).and_then(|s| bsp.planes.get(s.plane)).is_some_and(|plane| {
                plane.normal[0] * p[0] + plane.normal[1] * p[1] + plane.normal[2] * p[2]
                    - plane.distance <= 0.0
            })
        })
    })
}

/// Cubemap origin for a world flare. Open-space origins are returned
/// unchanged. Inside a solid brush, the nearest axial exit within 64 units
/// (plus a 2 unit margin) is used; with no exit the authored origin is kept.
pub(in crate::scene) fn flare_lamp_origin(bsp: &Bsp, origin: [f32; 3]) -> [f32; 3] {
    if !point_in_world_solid(bsp, origin) {
        return origin;
    }
    let mut best: Option<(f32, [f32; 3])> = None;
    for axis in 0..3 {
        for sign in [-1.0_f32, 1.0] {
            let mut distance = 2.0_f32;
            while distance <= 64.0 && best.is_none_or(|(d, _)| distance < d) {
                let mut candidate = origin;
                candidate[axis] += sign * distance;
                if !point_in_world_solid(bsp, candidate) {
                    candidate[axis] += sign * 2.0;
                    best = Some((distance, candidate));
                    break;
                }
                distance += 2.0;
            }
        }
    }
    best.map_or(origin, |(_, p)| p)
}

#[cfg(test)]
mod world_flare_shadow_tests {
    use super::*;
    use crate::scene::WorldFlare;

    fn flare(origin: [f32; 3]) -> WorldFlare {
        WorldFlare {
            shader_clamp_time: None, origin, normal: [0.0, 0.0, 1.0],
            color: [1.0, 0.4, 0.2], shader_index: 0,
            fog: [0.0; 4], fog_is_global: false, radius: 30.0,
            alpha_portal_stages: Vec::new(), stages: Vec::new(), clusters: Vec::new(),
        }
    }

    #[test]
    fn flares_are_not_mutated_into_the_authored_irradiance_catalog() {
        let authored = DynamicLight {
            position: render_position([0.0, 0.0, 8.0]),
            color: [1.0; 3], radius: 384.0, intensity: 0.5, shadow_power: 500.0,
            falloff: DynamicLightFalloff::Smooth, surface_lighting: true,
            emitter_normal: [0.0, 1.0, 0.0], emitter_two_sided: false,
            angle_attenuation: true, angle_scale: 0.0, extra_distance: 0.0,
            shader_promotion_mask: 0,
        };
        let mut catalog = vec![authored];
        assert_eq!(append_world_flare_shadow_sources(
            &mut catalog, &[flare([0.0; 3]), flare([2.0, 0.0, 0.0])], |o| o
        ), (2, 0));
        assert_eq!(catalog.len(), 3);
        assert_eq!(catalog[0], authored);
        for candidate in &catalog[1..] {
            // Omnidirectional: the BSP flare normal must not become an emitter.
            assert_eq!(candidate.emitter_normal, [0.0; 3]);
            assert_eq!(candidate.shader_promotion_mask, crate::scene::WORLD_FLARE_SHADOW_SOURCE);
            assert_eq!(candidate.radius, 240.0);
            // Same strength convention as an authored lamp of equal radius.
            assert_eq!(candidate.shadow_power, 240.0 * 240.0 * 0.35 * FLARE_SHADOW_STRENGTH);
        }
    }
}

pub(in crate::scene) fn decode_lightgrid_direction(lat_long: [u8; 2]) -> [f32; 3] {
    // OpenJK/Q3 stores longitude first and latitude second. The original
    // renderer indexes its 1024-entry trig table with byte * 4, which is
    // exactly byte * 2*pi/256 in radians.
    let longitude = f32::from(lat_long[0]) * std::f32::consts::TAU / 256.0;
    let latitude = f32::from(lat_long[1]) * std::f32::consts::TAU / 256.0;
    let sin_longitude = longitude.sin();
    let jka = [
        latitude.cos() * sin_longitude,
        latitude.sin() * sin_longitude,
        longitude.cos(),
    ];
    // JKA -> renderer coordinates: [x, z, -y].
    let render = [jka[0], jka[2], -jka[1]];
    let length = (render[0] * render[0] + render[1] * render[1] + render[2] * render[2])
        .sqrt()
        .max(1e-6);
    [render[0] / length, render[1] / length, render[2] / length]
}

pub(in crate::scene) use jka_render_core::light::light_luminance;

pub(in crate::scene) fn smoothstep_range(edge0: f32, edge1: f32, value: f32) -> f32 {
    let t = ((value - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub(in crate::scene) fn encode_unit_channel(value: f32) -> u8 {
    ((value.clamp(0.0, 1.0) * 255.0) + 0.5) as u8
}

pub(in crate::scene) fn prepare_static_light_grid(
    bsp: &Bsp,
    assets: &mut AssetSearchPath,
    map_name: &str,
    warnings: &mut Vec<String>,
    map_overbright_bits: u8,
    output_overbright_bits: u8,
) -> Result<Option<StaticLightGrid>, String> {
    let Some(grid) = bsp.light_grid.as_ref() else {
        return Ok(None);
    };
    let cell_count = grid.cell_count();
    if cell_count == 0 {
        return Ok(None);
    }

    // Rend2/q3map2 may ship an expanded HDR lightgrid alongside the BSP.
    // It contains six little-endian f32 values per grid point: ambient RGB,
    // directed RGB. We only need scale-independent directionality/chromaticity
    // here because the BSP lightmap still provides the baked irradiance scale.
    let raw_path = format!("maps/{map_name}/lightgrid.raw");
    let external = assets
        .read(&raw_path, cell_count.saturating_mul(24).saturating_add(1))
        .map_err(|error| error.to_string())?;
    let external_values = if let Some(asset) = external {
        if asset.bytes.len() == cell_count * 24 {
            let values = asset
                .bytes
                .chunks_exact(4)
                .map(|bytes| f32::from_le_bytes(bytes.try_into().unwrap()))
                .collect::<Vec<_>>();
            warnings.push(format!(
                "{map_name}: using Rend2 HDR lightgrid {} ({} grid points)",
                raw_path, cell_count
            ));
            Some(values)
        } else {
            warnings.push(format!(
                "{map_name}: ignored {} because it is {} bytes; expected {}",
                raw_path,
                asset.bytes.len(),
                cell_count * 24
            ));
            None
        }
    } else {
        None
    };

    let mut direction_rgba = Vec::with_capacity(cell_count * 4);
    let mut lighting_rgba = Vec::with_capacity(cell_count * 4);
    let mut classic_cells = Vec::with_capacity(cell_count);
    // Keep the six ambient-cube irradiances in float until every probe has been
    // seen, then choose one map-wide scale so HDR lightgrid.raw values are not
    // clipped by the RGBA8 volume texture. Face order: +X,-X,+Y,-Y,+Z,-Z.
    let mut ambient_cube_faces = vec![[[0.0_f32; 3]; 6]; cell_count];
    let mut ambient_cube_peak = 255.0_f32;
    for cell in 0..cell_count {
        let sample = grid.sample_for_cell(cell);
        let style = sample.and_then(|sample| sample.styles.iter().position(|style| *style < 254));
        let valid = sample.is_some() && style.is_some();
        let direction = sample
            .map(|sample| decode_lightgrid_direction(sample.lat_long))
            .unwrap_or([0.0, 1.0, 0.0]);

        let (ambient, directed) = if let Some(values) = external_values.as_ref() {
            let base = cell * 6;
            let clean = |value: f32| {
                if value.is_finite() {
                    value.max(0.0)
                } else {
                    0.0
                }
            };
            (
                [
                    clean(values[base]),
                    clean(values[base + 1]),
                    clean(values[base + 2]),
                ],
                [
                    clean(values[base + 3]),
                    clean(values[base + 4]),
                    clean(values[base + 5]),
                ],
            )
        } else if let (Some(sample), Some(style)) = (sample, style) {
            (
                sample.ambient_light[style].map(f32::from),
                sample.direct_light[style].map(f32::from),
            )
        } else {
            ([0.0; 3], [0.0; 3])
        };

        // Keep a second absolute-light representation for dynamic entities.
        // OpenJK's entity path consumes every active style slot (styleColors
        // initialize to white), whereas the scale-free PBR representation above
        // only needs one representative chroma/direction sample.
        let classic_valid = sample.is_some_and(|sample| sample.styles[0] != 255);
        let (classic_ambient, classic_directed) = if classic_valid {
            if let Some(values) = external_values.as_ref() {
                // Rend2 loads lightgrid.raw as radiance / PI, then converts back
                // to the renderer's 0..255 light units during entity sampling.
                let base = cell * 6;
                let convert = |value: f32| {
                    if value.is_finite() {
                        value.max(0.0) * (255.0 / std::f32::consts::PI)
                    } else {
                        0.0
                    }
                };
                (
                    [
                        convert(values[base]),
                        convert(values[base + 1]),
                        convert(values[base + 2]),
                    ],
                    [
                        convert(values[base + 3]),
                        convert(values[base + 4]),
                        convert(values[base + 5]),
                    ],
                )
            } else if let Some(sample) = sample {
                let mut classic_ambient = [0.0_f32; 3];
                let mut classic_directed = [0.0_f32; 3];
                for style_index in 0..sample.styles.len() {
                    if sample.styles[style_index] == 255 {
                        break;
                    }
                    for channel in 0..3 {
                        classic_ambient[channel] +=
                            f32::from(sample.ambient_light[style_index][channel]);
                        classic_directed[channel] +=
                            f32::from(sample.direct_light[style_index][channel]);
                    }
                }
                (classic_ambient, classic_directed)
            } else {
                ([0.0; 3], [0.0; 3])
            }
        } else {
            ([0.0; 3], [0.0; 3])
        };
        let convert_classic = |rgb: [f32; 3]| {
            if map_overbright_bits == output_overbright_bits { return rgb; }
            let shifted = super::overbright_rgb(rgb.map(|x| x.clamp(0.0, 255.0) as u8),
                map_overbright_bits, output_overbright_bits);
            shifted.map(f32::from)
        };
        classic_cells.push(ClassicLightGridCell {
            ambient: convert_classic(classic_ambient),
            directed: convert_classic(classic_directed),
            direction,
            sun_weight: 0.0,
            valid: classic_valid,
        });

        let (ambient, directed) = if map_overbright_bits == output_overbright_bits {
            (ambient, directed)
        } else {
            let shift = |rgb: [f32; 3]| {
                let converted = super::overbright_rgb(rgb.map(|v| v.clamp(0.0, 255.0) as u8),
                    map_overbright_bits, output_overbright_bits);
                converted.map(f32::from)
            };
            (shift(ambient), shift(directed))
        };
        // Faces are the renderer's world axes (+X -X +Y -Y +Z -Z, Y up), as
        // Bevy's world-aligned ambient cubes: bsp.wgsl and the model shaders
        // index them with the renderer-space normal. Expressed here in JKA
        // space (renderer [x, y, z] = JKA [x, z, -y]) to dot with `direction`.
        let axes = [
            [1.0_f32, 0.0, 0.0],
            [-1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0],
            [0.0, 0.0, -1.0],
            [0.0, -1.0, 0.0],
            [0.0, 1.0, 0.0],
        ];
        for (face_index, axis) in axes.into_iter().enumerate() {
            let ndotl =
                (axis[0] * direction[0] + axis[1] * direction[1] + axis[2] * direction[2]).max(0.0);
            let irradiance = [
                ambient[0] + directed[0] * ndotl,
                ambient[1] + directed[1] * ndotl,
                ambient[2] + directed[2] * ndotl,
            ];
            ambient_cube_peak =
                ambient_cube_peak.max(irradiance.into_iter().fold(0.0_f32, f32::max));
            ambient_cube_faces[cell][face_index] = irradiance;
        }

        let ambient_luma = light_luminance(ambient);
        let directed_luma = light_luminance(directed);
        let directional_fraction = if valid && ambient_luma + directed_luma > 1e-6 {
            directed_luma / (ambient_luma + directed_luma)
        } else {
            0.0
        };
        let direct_max = directed.into_iter().fold(0.0_f32, f32::max);
        let chroma = if direct_max > 1e-6 {
            directed.map(|value| value / direct_max)
        } else {
            [1.0; 3]
        };

        direction_rgba.extend_from_slice(&[
            encode_unit_channel(direction[0] * 0.5 + 0.5),
            encode_unit_channel(direction[1] * 0.5 + 0.5),
            encode_unit_channel(direction[2] * 0.5 + 0.5),
            encode_unit_channel(directional_fraction),
        ]);
        lighting_rgba.extend_from_slice(&[
            encode_unit_channel(chroma[0]),
            encode_unit_channel(chroma[1]),
            encode_unit_channel(chroma[2]),
            if valid { 255 } else { 0 },
        ]);
    }

    let bx = grid.bounds[0] as usize;
    let by = grid.bounds[1] as usize;
    let bz = grid.bounds[2] as usize;
    let atlas_height = by * 2;
    let atlas_depth = bz * 3;
    let mut irradiance_volume_rgba = vec![0_u8; bx * atlas_height * atlas_depth * 4];
    let encode_irradiance = |value: f32| -> u8 {
        ((value.max(0.0) / ambient_cube_peak).clamp(0.0, 1.0) * 255.0 + 0.5) as u8
    };
    for z in 0..bz {
        for y in 0..by {
            for x in 0..bx {
                let cell = x + bx * (y + by * z);
                for axis in 0..3 {
                    for negative in 0..2 {
                        let face = axis * 2 + negative;
                        let atlas_y = y + negative * by;
                        let atlas_z = z + axis * bz;
                        let dst = 4 * (x + bx * (atlas_y + atlas_height * atlas_z));
                        let rgb = ambient_cube_faces[cell][face];
                        irradiance_volume_rgba[dst] = encode_irradiance(rgb[0]);
                        irradiance_volume_rgba[dst + 1] = encode_irradiance(rgb[1]);
                        irradiance_volume_rgba[dst + 2] = encode_irradiance(rgb[2]);
                        irradiance_volume_rgba[dst + 3] = 0;
                    }
                }
            }
        }
    }
    let irradiance_intensity = ambient_cube_peak / 255.0;

    warnings.push(format!(
        "{map_name}: Bevy irradiance volume {}x{}x{} ambient-cube atlas generated from the BSP lightgrid",
        bx, atlas_height, atlas_depth
    ));
    warnings.push(format!(
        "{map_name}: static lightgrid {}x{}x{} available for PBR directional baked lighting and classic entity lighting{}",
        grid.bounds[0],
        grid.bounds[1],
        grid.bounds[2],
        if external_values.is_some() {
            " (HDR companion)"
        } else {
            ""
        }
    ));

    Ok(Some(StaticLightGrid {
        // Preserve JKA X/Y/Z indexing in the 3D texture; the shader converts
        // render-space positions back to JKA coordinates before sampling.
        origin: grid.origin,
        size: grid.size,
        bounds: [
            grid.bounds[0] as u32,
            grid.bounds[1] as u32,
            grid.bounds[2] as u32,
        ],
        direction_rgba,
        lighting_rgba,
        irradiance_volume_rgba,
        irradiance_intensity,
        external_hdr: external_values.is_some(),
        classic_entity_grid: ClassicEntityLightGrid {
            origin: grid.origin,
            size: grid.size,
            bounds: [
                grid.bounds[0] as u32,
                grid.bounds[1] as u32,
                grid.bounds[2] as u32,
            ],
            external_hdr: external_values.is_some(),
            identity_light: if output_overbright_bits > 0 { 0.5 } else { 1.0 },
            cells: classic_cells,
            map_toward_sun: None,
            relit: None,
        },
    }))
}

#[derive(Debug, Clone)]
pub(in crate::scene) struct SurfaceLightCandidate {
    pub(in crate::scene) light: DynamicLight,
    pub(in crate::scene) weight: f32,
    /// Merged fixtures only: q3map2-style axial pieces, `[x, y, z, area
    /// fraction]` in render space (already nudged off the emitter like the
    /// fixture position). Empty when the fixture is a single piece.
    pub(in crate::scene) pieces: Vec<[f32; 4]>,
    /// Merged fixtures only: the fitted emitter rectangle.
    pub(in crate::scene) quad: Option<crate::scene::LampQuad>,
}

/// Per-fixture emitter shapes keyed by the fixture lamp's position bits.
pub type StaticLampPieces = Vec<([u32; 3], crate::scene::LampShape)>;

#[derive(Debug, Clone, Copy, Default)]
pub(in crate::scene) struct SurfaceLightBuildStats {
    pub(in crate::scene) authored_candidates: usize,
    pub(in crate::scene) authored_selected: usize,
    pub(in crate::scene) promoted_candidates: usize,
    pub(in crate::scene) promoted_selected: usize,
}

pub(in crate::scene) fn surface_light_luminance(color: [f32; 3]) -> f32 {
    color[0] * 0.2126 + color[1] * 0.7152 + color[2] * 0.0722
}

fn append_emitting_triangle(
    candidates: &mut Vec<SurfaceLightCandidate>,
    positions: [Vec3; 3],
    normal: Vec3,
    value: f32,
    color: [f32; 3],
    subdivide: f32,
    two_sided: bool,
    shader_promotion_mask: u32,
) {
    if !value.is_finite() || value <= 0.0 {
        return;
    }

    // q3map2 subdivides emitting draw surfaces before creating its area lights.
    // Use the same geometry treatment for shader-promoted emitters so a large
    // glowing face is represented by local samples rather than one giant point.
    let max_edge = subdivide.max(16.0);
    let max_edge_sq = max_edge * max_edge;
    let mut pending = vec![(positions, 0_u8)];
    while let Some((triangle, depth)) = pending.pop() {
        let edge_sq = [
            triangle[0].distance_squared(triangle[1]),
            triangle[1].distance_squared(triangle[2]),
            triangle[2].distance_squared(triangle[0]),
        ];
        let (longest, longest_sq) = edge_sq
            .into_iter()
            .enumerate()
            .max_by(|(_, a), (_, b)| a.total_cmp(b))
            .unwrap_or((0, 0.0));
        if longest_sq > max_edge_sq && depth < MAX_SURFACE_LIGHT_SUBDIVISION_DEPTH {
            let (a, b, c) = match longest {
                0 => (triangle[0], triangle[1], triangle[2]),
                1 => (triangle[1], triangle[2], triangle[0]),
                _ => (triangle[2], triangle[0], triangle[1]),
            };
            let midpoint = (a + b) * 0.5;
            pending.push(([a, midpoint, c], depth + 1));
            pending.push(([midpoint, b, c], depth + 1));
            continue;
        }

        let area = 0.5
            * (triangle[1] - triangle[0])
                .cross(triangle[2] - triangle[0])
                .length();
        if !area.is_finite() || area <= 0.01 {
            continue;
        }
        let emitter_normal = normal.normalize_or_zero();
        if emitter_normal.length_squared() <= 1e-6 {
            continue;
        }

        let centroid = (triangle[0] + triangle[1] + triangle[2]) / 3.0;
        let area_scale = (area / (max_edge * max_edge)).clamp(0.0, 1.0);
        let intensity = ((value / 300.0) * area_scale).clamp(0.0, 8.0);
        if intensity <= 1e-5 {
            continue;
        }
        let radius = value.max(max_edge * 2.0).clamp(64.0, 4096.0);
        let luminance = surface_light_luminance(color).max(0.0);
        candidates.push(SurfaceLightCandidate {
            light: DynamicLight {
                position: (centroid + emitter_normal * 8.0).to_array(),
                color,
                radius,
                intensity,
                shadow_power: 0.0,
                falloff: DynamicLightFalloff::Smooth,
                surface_lighting: true,
                emitter_normal: emitter_normal.to_array(),
                emitter_two_sided: two_sided,
                angle_attenuation: true,
                angle_scale: 0.0,
                extra_distance: 0.0,
                shader_promotion_mask,
            },
            weight: area * luminance * value,
            pieces: Vec::new(),
            quad: None,
        });
    }
}

pub(in crate::scene) fn append_surface_light_triangle(
    candidates: &mut Vec<SurfaceLightCandidate>,
    positions: [Vec3; 3],
    normal: Vec3,
    authored: materials::SurfaceLight,
    two_sided: bool,
) {
    append_emitting_triangle(
        candidates,
        positions,
        normal,
        authored.value,
        authored.color,
        authored.subdivide,
        two_sided,
        0,
    );
}

pub(in crate::scene) fn bsp_surface_lights(
    mesh: &jka_assets::bsp::Mesh,
    materials: &[SurfaceMaterial],
) -> (Vec<DynamicLight>, Vec<DynamicLight>, SurfaceLightBuildStats, Vec<DynamicLight>, StaticLampPieces) {
    let mut authored_candidates = Vec::new();
    let mut promoted_candidates = Vec::new();
    let mut static_promoted_candidates = Vec::new();
    let mut static_authored_candidates = Vec::new();
    for batch in &mesh.batches {
        let Some(material) = materials.get(batch.shader) else {
            continue;
        };
        // A sky shader's q3map_surfacelight (e.g. ffa3 h_tatsky 145) is the
        // compiler's sky fill: q3map2 already baked it into the original
        // lightmap from the sky faces. Re-emitting it as a fixture would add a
        // huge point light at the sky centroid and fill the runtime pool.
        let surface_light = material.surface_light.filter(|_| !material.sky);
        if surface_light.is_none() && material.shader_light.is_none() { continue; }
        let two_sided = material.cull == CullMode::None;
        // A lamp is a connected fixture patch, not one cubemap per subdivided
        // triangle. Keep the original samples for the opt-in runtime/GI paths.
        let mut patches = Vec::new();
        for triangle in mesh.indices[batch.indices.clone()].as_chunks::<3>().0 {
            let vertices = (*triangle).map(|index| &mesh.vertices[index as usize]);
            let positions =
                vertices.map(|vertex| Vec3::from_array(render_position(vertex.position)));
            let normal = vertices
                .map(|vertex| Vec3::from_array(render_position(vertex.normal)))
                .into_iter()
                .sum::<Vec3>()
                .normalize_or_zero();
            patches.push((positions, normal));
            if let Some(authored) = surface_light {
                append_surface_light_triangle(
                    &mut authored_candidates,
                    positions,
                    normal,
                    authored,
                    two_sided,
                );
            }
            if let Some(promoted) = material.shader_light {
                let overlap = if surface_light.is_some() {
                    materials::SHADER_LIGHT_AUTHORED_OVERLAP
                } else {
                    0
                };
                // One emitter per evidence part: each toggle adds only its
                // own stages' light, and enabled parts sum. Time-independent
                // parts are lit by their per-fixture lamp (bake list, below,
                // uncapped); this capped runtime pool keeps only flickering
                // parts, which have no fixture lamp.
                for part in promoted.parts.iter().flatten().filter(|part| part.bake_value <= 0.0) {
                    append_emitting_triangle(
                        &mut promoted_candidates,
                        positions,
                        normal,
                        part.value,
                        part.color,
                        promoted.subdivide,
                        two_sided,
                        part.reasons | overlap,
                    );
                }
            }
        }
        if let Some(authored) = surface_light {
            append_emitting_patches(&mut static_authored_candidates, &patches,
                authored.value, authored.color, authored.subdivide, two_sided, 0);
        }
        if let Some(promoted) = material.shader_light.filter(|p| p.bake_reasons != 0) {
            let overlap = if surface_light.is_some() { materials::SHADER_LIGHT_AUTHORED_OVERLAP } else { 0 };
            // Time-independent stages only, one static lamp per evidence part.
            for part in promoted.parts.iter().flatten().filter(|part| part.bake_value > 0.0) {
                append_emitting_patches(&mut static_promoted_candidates, &patches,
                    part.bake_value, part.bake_color, promoted.subdivide, two_sided, part.reasons | overlap);
            }
        }
    }

    let mut stats = SurfaceLightBuildStats {
        authored_candidates: authored_candidates.len(),
        promoted_candidates: promoted_candidates.len(),
        ..Default::default()
    };
    authored_candidates.sort_by(|a, b| b.weight.total_cmp(&a.weight));
    promoted_candidates.sort_by(|a, b| b.weight.total_cmp(&a.weight));
    static_promoted_candidates.sort_by(|a,b|b.weight.total_cmp(&a.weight));

    // Preserve independent real-time pools so authored q3map emitters and
    // shader-promoted emitters remain live A/B testable. Do not carry the old
    // 128-sample budget into the clustered hot path, though: every active sample
    // participates in cluster construction and may be evaluated by visible
    // fragments. Sixteen per provenance bounds that cost without making either
    // source disappear merely because the other source filled the map-load pool.
    //
    // Probe GI is different: it is built once at map load, and shader-promoted
    // emitters are intentionally excluded from that immutable volume elsewhere.
    // Retain the strongest 128 authored q3map samples for the GI bake so this
    // optimization does not reduce indirect emissive spill.
    let gi_authored_lights = authored_candidates
        .iter()
        .take(MAX_VOXEL_GI_SURFACE_LIGHTS)
        .map(|candidate| candidate.light)
        .collect::<Vec<_>>();
    let mut bake_candidates:Vec<_>=static_authored_candidates.into_iter()
        .chain(static_promoted_candidates).collect();
    bake_candidates.sort_by(|a,b|b.weight.total_cmp(&a.weight));
    let lamp_pieces: StaticLampPieces = bake_candidates.iter()
        .filter(|candidate| candidate.pieces.len() > 1 || candidate.quad.is_some())
        .map(|candidate| (candidate.light.position.map(f32::to_bits), crate::scene::LampShape {
            pieces: candidate.pieces.clone(),
            quad: candidate.quad,
        }))
        .collect();
    let static_bake_lights=bake_candidates.into_iter().map(|candidate|candidate.light).collect();
    authored_candidates.truncate(MAX_REALTIME_SURFACE_LIGHTS);
    promoted_candidates.truncate(MAX_REALTIME_SURFACE_LIGHTS);
    stats.authored_selected = authored_candidates.len();
    stats.promoted_selected = promoted_candidates.len();

    let mut lights = Vec::with_capacity(stats.authored_selected + stats.promoted_selected);
    lights.extend(authored_candidates.into_iter().map(|candidate| candidate.light));
    lights.extend(promoted_candidates.into_iter().map(|candidate| candidate.light));
    (lights, gi_authored_lights, stats, static_bake_lights, lamp_pieces)
}

/// Merge triangles sharing an edge and emitting in the same direction. A
/// fixture's energy and centroid are independent of BSP triangle subdivision.
fn append_emitting_patches(
    candidates: &mut Vec<SurfaceLightCandidate>,
    triangles: &[([Vec3; 3], Vec3)],
    value: f32, color: [f32; 3], subdivide: f32, two_sided: bool, mask: u32,
) {
    use std::collections::HashMap;
    fn root(parents: &mut [usize], mut i: usize) -> usize {
        while parents[i] != i { parents[i] = parents[parents[i]]; i = parents[i]; }
        i
    }
    let mut parents: Vec<_> = (0..triangles.len()).collect();
    let mut edges = HashMap::<([i32;3],[i32;3]), Vec<usize>>::new();
    for (i, (p, n)) in triangles.iter().enumerate() {
        let keys = p.map(|p| p.to_array().map(|v| (v * 16.0).round() as i32));
        for (a,b) in [(0,1),(1,2),(2,0)] {
            let edge = if keys[a] < keys[b] { (keys[a],keys[b]) } else { (keys[b],keys[a]) };
            for &j in edges.entry(edge).or_default().iter() {
                if n.dot(triangles[j].1) > 0.0 {
                    let a = root(&mut parents,i); let b = root(&mut parents,j); parents[a] = b;
                }
            }
            edges.get_mut(&edge).unwrap().push(i);
        }
    }
    let mut groups = std::collections::BTreeMap::<usize,(Vec3,Vec3,f32,Vec<usize>)>::new();
    for (i,(p,n)) in triangles.iter().enumerate() {
        let area = (p[1]-p[0]).cross(p[2]-p[0]).length()*0.5;
        if !area.is_finite() || area <= 0.01 { continue; }
        let group = groups.entry(root(&mut parents,i)).or_insert((Vec3::ZERO,Vec3::ZERO,0.0,Vec::new()));
        group.0 += (p[0]+p[1]+p[2])*(area/3.0); group.1 += *n*area; group.2 += area; group.3.push(i);
    }
    for (_, (centroid,normal,area,members)) in groups {
        let normal = normal.normalize_or_zero();
        let pieces = fixture_pieces(triangles, &members, area, subdivide, normal);
        let quad = fixture_quad(triangles, &members, centroid / area, normal);
        // q3map2 RadSubdivideDiffuseLight: photons = value * area * areaScale.
        // Subdivision only splits that total across pieces; one fixture keeps it.
        let photons = value * area * Q3MAP_AREA_SCALE;
        let intensity = photons / 255.0;
        if normal.length_squared() < 1e-6 || !intensity.is_finite() || intensity <= 1e-5 { continue; }
        candidates.push(SurfaceLightCandidate {
            light: DynamicLight {
                position: (centroid/area + normal*8.0).to_array(), color,
                radius: q3map_area_envelope(photons), intensity,
                shadow_power: (value/300.0)*area*surface_light_luminance(color).max(0.0)*1.5,
                falloff: DynamicLightFalloff::InverseSquare, surface_lighting: true,
                emitter_normal: normal.to_array(), emitter_two_sided: two_sided,
                angle_attenuation:true,angle_scale:0.0,
                // The fixture is one point instead of q3map2's subdivided
                // pieces. Spreading by its disc radius keeps a lamp's own wall
                // from taking the whole fixture's energy at 16 units.
                extra_distance:(area/std::f32::consts::PI).sqrt(),
                shader_promotion_mask:mask,
            }, weight:area*surface_light_luminance(color).max(0.0)*value,
            pieces, quad,
        });
    }
}

/// Largest number of pieces a fixture is shaded with in real time.
const MAX_FIXTURE_PIECES: usize = 12;

/// q3map2 RadSubdivideDiffuseLight splits an emitting winding on axial planes
/// until its bounds fit `subdivide`, and makes each piece its own area light
/// (photons = value * piece area * areaScale) at the piece's bounds centre.
/// q3map2 then integrates each piece's polygon (PointToPolygonFormFactor);
/// the runtime evaluates points, so pieces must be much smaller than
/// q3map2's default 999 for a strip or panel to light as a strip or panel
/// rather than one blob. The piece size is the shader's
/// `q3map_lightSubdivide` capped at 128, widened only to bound the count.
fn fixture_pieces(
    triangles: &[([Vec3; 3], Vec3)], members: &[usize], area: f32, subdivide: f32, normal: Vec3,
) -> Vec<[f32; 4]> {
    if members.is_empty() || !(area > 0.0) { return Vec::new(); }
    let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    for &i in members { for p in triangles[i].0 { lo = lo.min(p); hi = hi.max(p); } }
    let extent = (hi - lo).max_element();
    let mut size = subdivide.clamp(32.0, 128.0).max((area / 8.0).sqrt());
    if extent <= size { return Vec::new(); }
    loop {
        // Fine fragments (longest-edge bisection, as for runtime samples),
        // binned into axial cells of `size`: the same partition q3map2's
        // recursive bounds-midpoint split produces for a regular fixture.
        let limit = (size * 0.5).max(8.0);
        let mut cells = std::collections::BTreeMap::<[i32; 3], (Vec3, f32)>::new();
        for &i in members {
            let mut pending = vec![(triangles[i].0, 0_u8)];
            while let Some((t, depth)) = pending.pop() {
                let e = [t[0].distance(t[1]), t[1].distance(t[2]), t[2].distance(t[0])];
                let longest = if e[0] >= e[1] && e[0] >= e[2] { 0 } else if e[1] >= e[2] { 1 } else { 2 };
                if e[longest] > limit && depth < 12 {
                    let (a, b, c) = match longest { 0 => (t[0], t[1], t[2]), 1 => (t[1], t[2], t[0]), _ => (t[2], t[0], t[1]) };
                    let m = (a + b) * 0.5;
                    pending.push(([a, m, c], depth + 1));
                    pending.push(([m, b, c], depth + 1));
                    continue;
                }
                let piece_area = (t[1] - t[0]).cross(t[2] - t[0]).length() * 0.5;
                if !(piece_area > 0.0) { continue; }
                let centre = (t[0] + t[1] + t[2]) / 3.0;
                let key = ((centre - lo) / size).floor().as_ivec3().to_array();
                let cell = cells.entry(key).or_insert((Vec3::ZERO, 0.0));
                cell.0 += centre * piece_area;
                cell.1 += piece_area;
            }
        }
        if cells.len() <= MAX_FIXTURE_PIECES {
            let total: f32 = cells.values().map(|c| c.1).sum();
            if cells.len() <= 1 || !(total > 0.0) { return Vec::new(); }
            return cells.values().map(|(sum, a)| {
                let p = *sum / *a + normal * 8.0;
                [p.x, p.y, p.z, *a / total]
            }).collect();
        }
        size *= 1.5;
    }
}

/// Minimum-area rectangle around a fixture's vertices on its plane (0.5
/// degree search over a quarter turn). The direct light integrates this
/// polygon exactly, at the fixture's q3map2 radiance spread over its area.
fn fixture_quad(
    triangles: &[([Vec3; 3], Vec3)], members: &[usize], origin: Vec3, normal: Vec3,
) -> Option<crate::scene::LampQuad> {
    if members.is_empty() || normal.length_squared() < 0.5 || !origin.is_finite() { return None; }
    let (b1, b2) = quad_basis(normal);
    let points: Vec<[f32; 2]> = members.iter()
        .flat_map(|&i| triangles[i].0)
        .map(|p| { let d = p - origin; [d.dot(b1), d.dot(b2)] })
        .collect();
    let mut best: Option<(f32, f32, [f32; 4])> = None;
    for step in 0..180 {
        let angle = (step as f32 * 0.5).to_radians();
        let (s, c) = angle.sin_cos();
        let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
        for p in &points {
            let x = p[0] * c + p[1] * s;
            let y = -p[0] * s + p[1] * c;
            lo = [lo[0].min(x), lo[1].min(y)];
            hi = [hi[0].max(x), hi[1].max(y)];
        }
        let area = (hi[0] - lo[0]) * (hi[1] - lo[1]);
        if area.is_finite() && best.is_none_or(|(a, _, _)| area < a) {
            best = Some((area, angle, [lo[0], lo[1], hi[0], hi[1]]));
        }
    }
    let (_, angle, [x0, y0, x1, y1]) = best?;
    let (s, c) = angle.sin_cos();
    let tx = b1 * c + b2 * s;
    let ty = normal.cross(tx);
    let center = origin + tx * ((x0 + x1) * 0.5) + ty * ((y0 + y1) * 0.5);
    Some(crate::scene::LampQuad {
        center: center.to_array(),
        axis_x: (tx * ((x1 - x0) * 0.5).max(1.0)).to_array(),
        half_y: ((y1 - y0) * 0.5).max(1.0),
    })
}

/// Duff et al. 2017 orthonormal basis; light_interface.wgsl
/// quad_light_basis_x/y must match.
pub fn quad_basis(n: Vec3) -> (Vec3, Vec3) {
    let s = if n.z >= 0.0 { 1.0 } else { -1.0 };
    let a = -1.0 / (s + n.z);
    let b = n.x * n.y * a;
    (Vec3::new(1.0 + s * n.x * n.x * a, s * b, -s * n.x), Vec3::new(b, s + n.y * n.y * a, -n.y))
}

/// q3map2 `areaScale` default (q3map2.h).
const Q3MAP_AREA_SCALE: f32 = 0.25;

/// q3map2 -fast area-light envelope: the distance at which `photons / d^2`
/// falls to `falloffTolerance` (1 photon). Beyond it q3map2 adds nothing.
fn q3map_area_envelope(photons: f32) -> f32 {
    photons.max(0.0).sqrt().clamp(64.0, 16384.0)
}

#[cfg(test)]
mod static_lamp_tests {
    use super::*;

    #[test]
    fn connected_lamp_is_one_source_and_separate_fixtures_stay_separate() {
        let n=Vec3::Y;
        let a=Vec3::ZERO; let b=Vec3::X*64.0; let c=Vec3::Z*32.0; let d=b+c;
        let triangles=vec![([a,b,c],n),([b,d,c],n),([a+Vec3::X*256.0,b+Vec3::X*256.0,c+Vec3::X*256.0],n)];
        let mut lamps=Vec::new();
        append_emitting_patches(&mut lamps,&triangles,300.0,[1.0;3],999.0,false,materials::SHADER_LIGHT_GLOW);
        assert_eq!(lamps.len(),2);
        // q3map2 photons = value * area * 0.25, stored as photons / 255.
        assert!((lamps[0].light.intensity-300.0*2048.0*0.25/255.0).abs()<1e-3);
        assert_eq!(lamps[0].light.falloff,DynamicLightFalloff::InverseSquare);
        assert_eq!(lamps[0].light.position,[32.0,8.0,16.0]);
    }

    #[test]
    #[ignore = "requires the existing retail assets; run explicitly for the reported lamp location"]
    fn retail_ffa3_baked_glow_fixture_catalog() {
        let root=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/release/base");
        let map=crate::scene::prepare(&root,None,"mp/ffa3").unwrap();
        let eye=Vec3::from_array(render_position([1860.0,1949.0,34.0]));
        let lamps:Vec<_>=map.static_bake_lights.iter().filter(|l|
            l.shader_promotion_mask & materials::SHADER_LIGHT_GLOW != 0).collect();
        println!("FFA3: {} static fixtures, {} glow fixtures",map.static_bake_lights.len(),lamps.len());
        assert!(lamps.len()<=253,"glow catalog must fit the device's retained bake layers");
        let nearby:Vec<_>=lamps.iter().enumerate().filter(|(_,l)|Vec3::from_array(l.position).distance(eye)<280.0).collect();
        for (i,l) in &nearby { println!("Nearby glow layer {i}: JKA {:?}, intensity {}, radius {}",crate::scene::jka_position(l.position),l.intensity,l.radius); }
        assert!(nearby.len()>=2,"both wall fixtures at the reported location must survive selection");
    }
}

pub(in crate::scene) fn voxel_gi_index(x: u32, y: u32, z: u32, bounds: [u32; 3]) -> usize {
    (z as usize * bounds[1] as usize + y as usize) * bounds[0] as usize + x as usize
}

pub(in crate::scene) fn voxel_gi_coords_for_position(
    position: Vec3,
    minimum: Vec3,
    cell_size: f32,
    bounds: [u32; 3],
) -> Option<[u32; 3]> {
    let relative = (position - minimum) / cell_size;
    if relative.min_element() < 0.0 {
        return None;
    }
    let coords = [
        relative.x.floor() as u32,
        relative.y.floor() as u32,
        relative.z.floor() as u32,
    ];
    (coords[0] < bounds[0] && coords[1] < bounds[1] && coords[2] < bounds[2]).then_some(coords)
}

pub(in crate::scene) fn voxel_gi_nearest_free(
    position: Vec3,
    minimum: Vec3,
    cell_size: f32,
    bounds: [u32; 3],
    occupied: &[bool],
) -> Option<usize> {
    let base = voxel_gi_coords_for_position(position, minimum, cell_size, bounds)?;
    let mut best = None::<(usize, f32)>;
    for radius in 0_i32..=3 {
        for dz in -radius..=radius {
            for dy in -radius..=radius {
                for dx in -radius..=radius {
                    if dx.abs().max(dy.abs()).max(dz.abs()) != radius {
                        continue;
                    }
                    let x = base[0] as i32 + dx;
                    let y = base[1] as i32 + dy;
                    let z = base[2] as i32 + dz;
                    if x < 0
                        || y < 0
                        || z < 0
                        || x >= bounds[0] as i32
                        || y >= bounds[1] as i32
                        || z >= bounds[2] as i32
                    {
                        continue;
                    }
                    let index = voxel_gi_index(x as u32, y as u32, z as u32, bounds);
                    if occupied[index] {
                        continue;
                    }
                    let center = minimum
                        + Vec3::new(x as f32 + 0.5, y as f32 + 0.5, z as f32 + 0.5) * cell_size;
                    let distance = center.distance_squared(position);
                    if best.is_none_or(|(_, best_distance)| distance < best_distance) {
                        best = Some((index, distance));
                    }
                }
            }
        }
        if best.is_some() {
            break;
        }
    }
    best.map(|(index, _)| index)
}

pub(in crate::scene) fn voxel_gi_add_source(target: &mut [Vec3], index: usize, energy: Vec3) {
    if let Some(value) = target.get_mut(index) {
        *value = (*value + energy).min(Vec3::splat(VOXEL_GI_MAX_RADIANCE));
    }
}

pub(in crate::scene) fn voxel_gi_add_source_max(target: &mut [Vec3], index: usize, energy: Vec3) {
    if let Some(value) = target.get_mut(index) {
        *value = (*value).max(energy).min(Vec3::splat(VOXEL_GI_MAX_RADIANCE));
    }
}

pub(in crate::scene) fn voxel_gi_ray_reaches_outside(
    start: Vec3,
    direction: Vec3,
    minimum: Vec3,
    cell_size: f32,
    bounds: [u32; 3],
    occupied: &[bool],
) -> bool {
    let direction = direction.normalize_or_zero();
    if direction.length_squared() <= 1e-6 {
        return false;
    }
    let mut position = start;
    let step = cell_size * 0.55;
    let max_steps = ((bounds[0] + bounds[1] + bounds[2]) * 4).max(16);
    let mut previous = None;
    for _ in 0..max_steps {
        position += direction * step;
        let Some([x, y, z]) = voxel_gi_coords_for_position(position, minimum, cell_size, bounds)
        else {
            return true;
        };
        let index = voxel_gi_index(x, y, z, bounds);
        if previous == Some(index) {
            continue;
        }
        previous = Some(index);
        if occupied[index] {
            return false;
        }
    }
    false
}

pub(in crate::scene) fn voxel_gi_propagate(
    source: &[Vec3],
    occupied: &[bool],
    bounds: [u32; 3],
) -> Vec<Vec3> {
    let mut current = source.to_vec();
    let mut next = vec![Vec3::ZERO; source.len()];
    for _ in 0..VOXEL_GI_PROPAGATION_STEPS {
        next.copy_from_slice(source);
        for z in 0..bounds[2] {
            for y in 0..bounds[1] {
                for x in 0..bounds[0] {
                    let index = voxel_gi_index(x, y, z, bounds);
                    if occupied[index] {
                        next[index] = Vec3::ZERO;
                        continue;
                    }
                    let mut neighbours = Vec3::ZERO;
                    if x > 0 {
                        neighbours += current[voxel_gi_index(x - 1, y, z, bounds)];
                    }
                    if x + 1 < bounds[0] {
                        neighbours += current[voxel_gi_index(x + 1, y, z, bounds)];
                    }
                    if y > 0 {
                        neighbours += current[voxel_gi_index(x, y - 1, z, bounds)];
                    }
                    if y + 1 < bounds[1] {
                        neighbours += current[voxel_gi_index(x, y + 1, z, bounds)];
                    }
                    if z > 0 {
                        neighbours += current[voxel_gi_index(x, y, z - 1, bounds)];
                    }
                    if z + 1 < bounds[2] {
                        neighbours += current[voxel_gi_index(x, y, z + 1, bounds)];
                    }
                    next[index] = (source[index] + neighbours * (VOXEL_GI_PROPAGATION / 6.0))
                        .min(Vec3::splat(VOXEL_GI_MAX_RADIANCE));
                }
            }
        }
        std::mem::swap(&mut current, &mut next);
    }
    current
        .into_iter()
        .zip(source)
        .zip(occupied)
        .map(|((field, source), occupied)| {
            if *occupied {
                Vec3::ZERO
            } else {
                (field - *source * 0.75).max(Vec3::ZERO)
            }
        })
        .collect()
}

pub(in crate::scene) fn build_voxel_probe_gi(
    vertices: &[GpuVertex],
    batches: &[DrawBatch],
    lights: &[DynamicLight],
    sun: Option<DirectionalSun>,
) -> Option<VoxelProbeGi> {
    if vertices.is_empty() || (lights.is_empty() && sun.is_none()) {
        return None;
    }

    let mut ranges = BTreeSet::<(u32, u32)>::new();
    for batch in batches {
        if !matches!(batch.pipeline.class, DrawClass::Opaque | DrawClass::Mask) {
            continue;
        }
        ranges.insert((batch.vertices.start, batch.vertices.end));
    }
    if ranges.is_empty() {
        return None;
    }

    let mut world_min = Vec3::splat(f32::INFINITY);
    let mut world_max = Vec3::splat(f32::NEG_INFINITY);
    for &(start, end) in &ranges {
        for vertex in &vertices[start as usize..(end as usize).min(vertices.len())] {
            let position = Vec3::from_array(vertex.position);
            if position.is_finite() {
                world_min = world_min.min(position);
                world_max = world_max.max(position);
            }
        }
    }
    if !world_min.is_finite() || !world_max.is_finite() {
        return None;
    }

    let extent = (world_max - world_min).max(Vec3::splat(1.0));
    let longest = extent.max_element();
    let cell_size = (longest / (VOXEL_GI_MAX_AXIS as f32 - 4.0)).max(VOXEL_GI_MIN_CELL_SIZE);
    let minimum = world_min - Vec3::splat(cell_size * 1.5);
    let maximum = world_max + Vec3::splat(cell_size * 1.5);
    let padded_extent = maximum - minimum;
    let bounds = [
        ((padded_extent.x / cell_size).ceil() as u32).clamp(4, VOXEL_GI_MAX_AXIS),
        ((padded_extent.y / cell_size).ceil() as u32).clamp(4, VOXEL_GI_MAX_AXIS),
        ((padded_extent.z / cell_size).ceil() as u32).clamp(4, VOXEL_GI_MAX_AXIS),
    ];
    let cell_count = bounds[0] as usize * bounds[1] as usize * bounds[2] as usize;
    let mut occupied = vec![false; cell_count];
    let mut surface_normals = vec![Vec3::ZERO; cell_count];

    // Conservative surface voxelization. Sampling at <= half-cell spacing keeps
    // thin BSP walls continuous without the large overfill caused by rasterizing
    // each triangle's full voxel AABB.
    for &(start, end) in &ranges {
        let slice = &vertices[start as usize..(end as usize).min(vertices.len())];
        for triangle in slice.chunks_exact(3) {
            let p0 = Vec3::from_array(triangle[0].position);
            let p1 = Vec3::from_array(triangle[1].position);
            let p2 = Vec3::from_array(triangle[2].position);
            if !(p0.is_finite() && p1.is_finite() && p2.is_finite()) {
                continue;
            }
            let triangle_normal = triangle
                .iter()
                .map(|vertex| Vec3::from_array(vertex.normal))
                .sum::<Vec3>()
                .normalize_or_zero();
            let longest_edge = p0.distance(p1).max(p1.distance(p2)).max(p2.distance(p0));
            let steps = ((longest_edge / (cell_size * 0.48)).ceil() as usize).clamp(1, 128);
            for i in 0..=steps {
                for j in 0..=(steps - i) {
                    let a = i as f32 / steps as f32;
                    let b = j as f32 / steps as f32;
                    let c = 1.0 - a - b;
                    let point = p0 * c + p1 * a + p2 * b;
                    if let Some([x, y, z]) =
                        voxel_gi_coords_for_position(point, minimum, cell_size, bounds)
                    {
                        let index = voxel_gi_index(x, y, z, bounds);
                        occupied[index] = true;
                        surface_normals[index] += triangle_normal;
                    }
                }
            }
            let centroid = (p0 + p1 + p2) / 3.0;
            if let Some([x, y, z]) =
                voxel_gi_coords_for_position(centroid, minimum, cell_size, bounds)
            {
                let index = voxel_gi_index(x, y, z, bounds);
                occupied[index] = true;
                surface_normals[index] += triangle_normal;
            }
        }
    }

    let occupied_voxels = occupied.iter().filter(|occupied| **occupied).count();
    let mut point_source = vec![Vec3::ZERO; cell_count];
    let mut area_source = vec![Vec3::ZERO; cell_count];
    let mut deposited = 0_usize;

    // Treat direct sun on exposed world surfaces as the first bounce source.
    // The coarse voxel ray is intentionally map-load work; runtime shading only
    // pays for the resulting filtered probe sample.
    if let Some(sun) = sun.filter(|sun| sun.intensity.is_finite() && sun.intensity > 0.0) {
        let to_sun = -Vec3::from_array(sun.direction).normalize_or_zero();
        let sun_color = Vec3::from_array(sun.color).max(Vec3::ZERO);
        let sun_energy = sun_color * (sun.intensity / 300.0).clamp(0.05, 4.0) * 0.55;
        for z in 0..bounds[2] {
            for y in 0..bounds[1] {
                for x in 0..bounds[0] {
                    let surface_index = voxel_gi_index(x, y, z, bounds);
                    if !occupied[surface_index] {
                        continue;
                    }
                    let normal = surface_normals[surface_index].normalize_or_zero();
                    let facing = normal.dot(to_sun).max(0.0);
                    if facing <= 0.05 {
                        continue;
                    }
                    let surface_center = minimum
                        + Vec3::new(x as f32 + 0.5, y as f32 + 0.5, z as f32 + 0.5) * cell_size;
                    let source_position = surface_center + normal * cell_size * 0.72;
                    let Some(source_index) = voxel_gi_nearest_free(
                        source_position,
                        minimum,
                        cell_size,
                        bounds,
                        &occupied,
                    ) else {
                        continue;
                    };
                    let source_center = {
                        let sx = source_index % bounds[0] as usize;
                        let sy = (source_index / bounds[0] as usize) % bounds[1] as usize;
                        let sz = source_index / (bounds[0] as usize * bounds[1] as usize);
                        minimum
                            + Vec3::new(sx as f32 + 0.5, sy as f32 + 0.5, sz as f32 + 0.5)
                                * cell_size
                    };
                    if !voxel_gi_ray_reaches_outside(
                        source_center,
                        to_sun,
                        minimum,
                        cell_size,
                        bounds,
                        &occupied,
                    ) {
                        continue;
                    }
                    voxel_gi_add_source_max(&mut point_source, source_index, sun_energy * facing);
                    deposited += 1;
                }
            }
        }
    }

    for light in lights {
        if !light.intensity.is_finite() || light.intensity <= 0.0 {
            continue;
        }
        let normal = Vec3::from_array(light.emitter_normal).normalize_or_zero();
        let is_area = normal.length_squared() > 1e-6;
        let radius_scale = (light.radius.max(64.0) / 512.0).sqrt().clamp(0.45, 1.75);
        // Source-map q3map lights store compiler photons/255 in `intensity` so
        // direct rendering can match baked luxels. Probe-GI authoring historically
        // expects the engine's ~light/300 scale; convert only those compiler lights
        // back so enabling source-map preview cannot saturate the GI volume.
        let gi_intensity = if light.falloff == DynamicLightFalloff::Smooth {
            light.intensity
        } else {
            light.intensity * Q3MAP_LIGHTMAP_BYTE_SCALE / (Q3MAP_POINT_SCALE * 300.0)
        };
        let energy = Vec3::from_array(light.color).max(Vec3::ZERO)
            * gi_intensity
            * radius_scale
            * if is_area { 0.65 } else { 0.5 };
        if energy.max_element() <= 1e-5 {
            continue;
        }

        let position = Vec3::from_array(light.position);
        let mut positions = Vec::with_capacity(2);
        if is_area {
            positions.push(position + normal * cell_size * 0.65);
            if light.emitter_two_sided {
                positions.push(position - normal * cell_size * 0.65);
            }
        } else {
            positions.push(position);
        }
        for source_position in positions {
            let Some(index) =
                voxel_gi_nearest_free(source_position, minimum, cell_size, bounds, &occupied)
            else {
                continue;
            };
            if is_area {
                voxel_gi_add_source(&mut area_source, index, energy);
            } else {
                voxel_gi_add_source(&mut point_source, index, energy);
            }
            deposited += 1;
        }
    }
    if deposited == 0 {
        return None;
    }

    let point_field = voxel_gi_propagate(&point_source, &occupied, bounds);
    let area_field = voxel_gi_propagate(&area_source, &occupied, bounds);
    let to_rgba = |field: Vec<Vec3>| {
        field
            .into_iter()
            .zip(&occupied)
            .map(|(value, occupied)| {
                let encode = |channel: f32| {
                    ((channel.clamp(0.0, VOXEL_GI_MAX_RADIANCE) / VOXEL_GI_MAX_RADIANCE * 255.0)
                        + 0.5) as u8
                };
                [
                    encode(value.x),
                    encode(value.y),
                    encode(value.z),
                    if *occupied { 0 } else { 255 },
                ]
            })
            .collect::<Vec<_>>()
    };

    Some(VoxelProbeGi {
        origin: (minimum + Vec3::splat(cell_size * 0.5)).to_array(),
        cell_size,
        bounds,
        point_rgba: to_rgba(point_field),
        area_rgba: to_rgba(area_field),
        occupied_voxels,
    })
}

pub(in crate::scene) const STATIC_BSP_AO_CACHE_VERSION: u32 = 16;

// NetRadiant Custom q3map2 defaults for the Quake3/JKA lighting model. Keep
// these next to source-map parsing: runtime/FX dlights intentionally retain the
// engine's existing response and do not use compiler-space photon units.
pub(in crate::scene) const Q3MAP_POINT_SCALE: f32 = 7500.0;

pub(in crate::scene) const Q3MAP_LINEAR_SCALE: f32 = 1.0 / 8000.0;

pub(in crate::scene) const Q3MAP_FALLOFF_TOLERANCE: f32 = 1.0;

pub(in crate::scene) const Q3MAP_LIGHTMAP_BYTE_SCALE: f32 = 255.0;

pub(in crate::scene) fn q3map_color_normalize(color: Vec3) -> Vec3 {
    let max_component = color.max_element();
    if max_component > 0.0 {
        color / max_component
    } else {
        Vec3::ONE
    }
}

pub(in crate::scene) fn map_world_lighting(
    world: &jka_assets::map::MapEntity,
) -> SourceMapLighting {
    // NetRadiant Custom LightWorld(): worldspawn `_color` tints both `_ambient`
    // and `_minlight`. Missing/zero color becomes white. The active JA profile
    // reports `_color colorspace: linear`, so source-map preview keeps authored
    // components in that space instead of inventing an sRGB transform here.
    let color = world
        .properties
        .get("_color")
        .and_then(|value| parse_light_triplet(value))
        .map(Vec3::from_array)
        .filter(|value| value.length_squared() > 0.0)
        .unwrap_or(Vec3::ONE);
    let ambient = parse_map_f32(world, "_ambient")
        .or_else(|| parse_map_f32(world, "ambient"))
        .unwrap_or(0.0);
    let minlight = parse_map_f32(world, "_minlight").unwrap_or(0.0);
    SourceMapLighting {
        ambient: (color * (ambient / Q3MAP_LIGHTMAP_BYTE_SCALE)).to_array(),
        minlight: (color * (minlight / Q3MAP_LIGHTMAP_BYTE_SCALE)).to_array(),
    }
}
