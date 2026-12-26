//! BSP fog volumes and material rules shared by scene preparation and rendering.
use crate::materials::{BlendFactor, BlendFunc, MaterialStage, StageTexture};
use bytemuck::{Pod, Zeroable};
use jka_assets::{bsp::Bsp, shader::Shader};
use std::collections::BTreeMap;

// BSP fog brushes are authored local volumes, not an alternative global fog.
// Keep a small fixed array in the existing fog uniforms: no extra draw, texture,
// or bind group, and zero overhead in fog-off/minimal pipeline variants.
pub const MAX_LOCAL_FOG_VOLUMES: usize = 16;

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct LocalFogVolume {
    pub mins: [f32; 4], // render-space AABB (OpenJK's first six axial brush sides)
    pub maxs: [f32; 4],
    pub color_depth: [f32; 4], // linear RGB, mapper's depthForOpaque
}

/// TaystJK rd-vanilla/tr_bsp.cpp:1784-1797. The visible side can be
/// non-axial. Keep its inward plane in render coordinates so dot(n,p)+w
/// is positive inside. A missing plane yields zero (always inside).
pub fn bsp_fog_plane(bsp: &Bsp, fog_num: i32) -> [f32; 4] {
    let plane = (|| {
        let fog = bsp.fogs.get(usize::try_from(fog_num).ok()?)?;
        let brush = bsp.brushes.get(usize::try_from(fog.brush_num).ok()?)?;
        let side = brush.sides.clone().nth(usize::try_from(fog.visible_side).ok()?)?;
        bsp.planes.get(bsp.brush_sides.get(side)?.plane)
    })();
    let Some(plane) = plane else { return [0.0; 4]; };
    let [x, y, z] = jka_render_core::coordinates::render_position(plane.normal);
    [-x, -y, -z, plane.distance]
}

/// Extract BSP local brush fog as OpenJK R_LoadFogs does: the fog record names
/// a brush, whose first six axial planes define its bounds. Global fog has
/// brushNum == -1 and is handled separately. Invalid/unbounded brushes cannot
/// safely participate in volumetric fog.
pub fn bsp_local_fog_volumes(
    bsp: &Bsp,
    library: &BTreeMap<String, Shader>,
) -> Vec<LocalFogVolume> {
    let mut result = Vec::new();
    for (index, fog) in bsp.fogs.iter().enumerate() {
        if fog.brush_num < 0 { continue; }
        let Some(brush) = usize::try_from(fog.brush_num).ok()
            .and_then(|id| bsp.brushes.get(id)) else { continue; };
        // All six axial sides are mandatory in the OpenJK fog-brush format.
        if brush.sides.len() < 6 { continue; }
        let mut mins = [f32::NEG_INFINITY; 3];
        let mut maxs = [f32::INFINITY; 3];
        for side in &bsp.brush_sides[brush.sides.start..brush.sides.start + 6] {
            let plane = &bsp.planes[side.plane];
            let Some(axis) = (0..3).find(|&axis| {
                plane.normal[axis].abs() > 0.999
                    && (0..3).all(|other| other == axis || plane.normal[other].abs() < 0.001)
            }) else { continue; };
            if plane.normal[axis] > 0.0 {
                maxs[axis] = maxs[axis].min(plane.distance / plane.normal[axis]);
            } else {
                mins[axis] = mins[axis].max(plane.distance / plane.normal[axis]);
            }
        }
        if !(0..3).all(|axis| mins[axis].is_finite() && maxs[axis].is_finite()
            && mins[axis] < maxs[axis]) { continue; }
        let raw = bsp_fog_params(bsp, library, index as i32);
        if !raw.iter().all(|x| x.is_finite()) || raw[3] <= 0.001 { continue; }
        let a = jka_render_core::coordinates::render_position(mins);
        let b = jka_render_core::coordinates::render_position(maxs);
        let linear = legacy_authored_fog_color([raw[0], raw[1], raw[2]]);
        // R_LoadFogs `fog->surface`: the visible side's plane. Entities use it
        // for RB_CalcFogTexCoords' T axis. `mins.w` = signed render axis + 1
        // (0 = no surface) of the outward plane normal, `maxs.w` = plane
        // distance in render space; depth into the fog = distance - n.p.
        // Both are unused by the BSP and froxel readers, which take `.xyz`.
        let [nx, ny, nz, distance] = bsp_fog_plane(bsp, index as i32);
        let outward = [-nx, -ny, -nz];
        let (plane_code, plane_distance) = (0..3)
            .find(|&axis| outward[axis].abs() == 1.0)
            .map(|axis| (outward[axis] * (axis as f32 + 1.0), distance))
            .unwrap_or((0.0, 0.0));
        result.push(LocalFogVolume {
            mins: [a[0].min(b[0]), a[1].min(b[1]), a[2].min(b[2]), plane_code],
            maxs: [a[0].max(b[0]), a[1].max(b[1]), a[2].max(b[2]), plane_distance],
            color_depth: [linear[0], linear[1], linear[2], raw[3]],
        });
    }
    result
}


#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FogColorOverride {
    None,
    Black,
    White,
    /// Separate black-only fog modulation for authored glow replay. The glow
    /// buffer is composited after world fog, so it must carry transmittance.
    GlowReplayBlack,
}

/// A surface made exclusively of additive stages contributes emitted light
/// without replacing the already-fogged background. Fog must attenuate each
/// contribution toward black; a fog-colour geometry redraw would fog the
/// underlying framebuffer a second time.
pub fn legacy_additive_blend(blend: Option<BlendFunc>) -> bool {
    matches!(blend, Some(BlendFunc {
        src: BlendFactor::One | BlendFactor::SrcAlpha | BlendFactor::OneMinusSrcAlpha,
        dst: BlendFactor::One,
    }))
}

pub fn material_legacy_additive_only(stages: &[MaterialStage]) -> bool {
    !stages.is_empty() && stages.iter().all(|stage| !stage.depth_write && legacy_additive_blend(stage.blend))
}

pub fn stage_fog_color_override(
    stage: &MaterialStage,
    first: bool,
) -> FogColorOverride {
    // OpenJK changes the GL fog color for individual multipass stages so that
    // fogging does not destroy the blend equation. In particular, a lightmap
    // multiply stage fogs toward white rather than toward the map fog color.
    match stage.blend {
        Some(BlendFunc {
            src: BlendFactor::One | BlendFactor::SrcAlpha | BlendFactor::OneMinusSrcAlpha,
            dst: BlendFactor::One,
        }) => FogColorOverride::Black,
        Some(BlendFunc {
            src: BlendFactor::Zero,
            dst: BlendFactor::Zero,
        })
        | Some(BlendFunc {
            src: BlendFactor::One,
            dst: BlendFactor::Zero,
        }) => FogColorOverride::White,
        None if !first => FogColorOverride::White,
        Some(BlendFunc {
            src: BlendFactor::DstColor,
            dst: BlendFactor::Zero,
        }) if matches!(stage.texture, StageTexture::Lightmap) => FogColorOverride::White,
        Some(BlendFunc {
            src: BlendFactor::DstColor,
            dst: BlendFactor::Zero,
        })
        | Some(BlendFunc {
            src: BlendFactor::One,
            dst: BlendFactor::OneMinusSrcColor,
        }) => FogColorOverride::Black,
        _ => FogColorOverride::None,
    }
}

pub fn bsp_fog_params(
    bsp: &Bsp,
    library: &BTreeMap<String, Shader>,
    fog_num: i32,
) -> [f32; 4] {
    let Some(fog) = fog_num
        .try_into()
        .ok()
        .and_then(|index: usize| bsp.fogs.get(index))
    else {
        return [0.0; 4];
    };
    let name = String::from_utf8_lossy(&fog.shader).to_ascii_lowercase();
    let Some(parameters) = library.get(&name).and_then(|shader| shader.fogparms) else {
        return [0.0; 4];
    };
    [
        parameters.color[0],
        parameters.color[1],
        parameters.color[2],
        parameters.depth_for_opaque,
    ]
}

pub fn bsp_global_fog_num(bsp: &Bsp) -> Option<i32> {
    bsp.fogs
        .iter()
        .enumerate()
        .rev()
        .find(|(_, fog)| fog.brush_num == -1)
        .and_then(|(index, _)| i32::try_from(index).ok())
}

pub fn bsp_global_fog_params(
    bsp: &Bsp,
    library: &BTreeMap<String, Shader>,
) -> Option<[f32; 4]> {
    // OpenJK marks a compiled-map global fog with fog.brushNum == -1. If a
    // malformed BSP contains more than one, its load loop leaves the last one
    // as world.globalFog, so mirror that behavior by searching from the end.
    let fog = bsp.fogs.iter().rev().find(|fog| fog.brush_num == -1)?;
    let name = String::from_utf8_lossy(&fog.shader).to_ascii_lowercase();
    let parameters = library.get(&name)?.fogparms?;
    let depth = parameters.depth_for_opaque;
    if !depth.is_finite() || depth <= 0.001 || !parameters.color.iter().all(|v| v.is_finite()) {
        return None;
    }
    Some([
        parameters.color[0],
        parameters.color[1],
        parameters.color[2],
        depth,
    ])
}

fn legacy_srgb_channel_to_linear(value: f32) -> f32 {
    let c = value.clamp(0.0, 1.0);
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

pub fn legacy_authored_fog_color(color: [f32; 3]) -> [f32; 3] {
    [
        legacy_srgb_channel_to_linear(color[0]),
        legacy_srgb_channel_to_linear(color[1]),
        legacy_srgb_channel_to_linear(color[2]),
    ]
}

