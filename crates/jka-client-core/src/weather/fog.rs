use crate::{
    materials::{BlendFactor, BlendFunc, MaterialStage, StageTexture},
    ui::FogMode,
};
use bytemuck::{Pod, Zeroable};
use glam::Mat4;
use jka_assets::{bsp::Bsp, shader::Shader};
use std::collections::BTreeMap;
use wgpu::util::DeviceExt;

pub const VOLUMETRIC_FOG_BASE_DENSITY: f32 = 0.00032;
pub const VOLUMETRIC_FOG_DEFAULT_COLOR: [f32; 3] = [0.16, 0.205, 0.265];
/// `r_snowFog` / `r_sandFog` 1 as an `r_fogStrength`, at 100% flakes.
const SNOW_FOG_STRENGTH: f32 = 0.375;
/// Top of both settings.
pub const SNOW_FOG_MAX: f32 = 4.0;
/// Legacy fog on a map without authored fog, linear RGB.
const MANUAL_FOG_COLOR: [f32; 3] = [0.55, 0.62, 0.70];
pub const FROXEL_X: u32 = 80;
pub const FROXEL_Y: u32 = 45;
pub const FROXEL_Z: u32 = 48;
/// The depth slices plus one layer holding the whole ray, for sky pixels.
const FROXEL_COUNT: u64 = (FROXEL_X as u64) * (FROXEL_Y as u64) * (FROXEL_Z as u64 + 1);
const SHADOW_CASCADES: usize = 4;
const SHADOW_MAP_SIZE: u32 = 2048;
const SHADOW_SPLITS: [f32; SHADOW_CASCADES] = [1024.0, 4096.0, 16384.0, 0.0];
const FALLBACK_SUN_DIRECTION: [f32; 3] = [-0.38, -0.84, -0.39];
const FALLBACK_SUN_COLOR: [f32; 3] = [0.57735026, 0.57735026, 0.57735026];
const FALLBACK_SUN_INTENSITY: f32 = 250.0;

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
fn legacy_additive_blend(blend: Option<BlendFunc>) -> bool {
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

fn uniform_entry(binding: u32, visibility: wgpu::ShaderStages) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

use crate::gpu_bindings::storage_buffer_entry;

fn unfilterable_texture_entry_compute(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::COMPUTE,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: false },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

fn filterable_texture_entry_compute(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::COMPUTE,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

fn filtering_sampler_entry_compute(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::COMPUTE,
        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
        count: None,
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct FroxelUniform {
    pub inv_view_proj: [[f32; 4]; 4],
    pub camera_pos_time: [f32; 4],
    pub sun_direction_enabled: [f32; 4],
    pub sun_color_intensity: [f32; 4],
    pub fog_params: [f32; 4],
    pub fog_color_anisotropy: [f32; 4],
    // x: rain enabled, y: intensity, z: haze strength.
    pub rain_params: [f32; 4],
    // min render X/Z, inverse weather-heightfield extent X/Z.
    pub rain_occlusion: [f32; 4],
    // x/y: prevailing atmospheric velocity X/Z in JKA units/second;
    // z: `Renderer::precipitation_air_light`; w: 1 for snow fog, lit like authored map fog.
    pub rain_wind: [f32; 4],
    pub shadow_view_proj: [[[f32; 4]; 4]; SHADOW_CASCADES],
    pub split_depths: [f32; 4],
    pub shadow_params: [f32; 4],
    pub grid: [u32; 4],
    pub local_fog_count: [u32; 4],
    pub local_fogs: [LocalFogVolume; MAX_LOCAL_FOG_VOLUMES],
    // `OpenSkyVolume` that keeps snow fog outdoors: corner, cell side (0 = fog
    // everywhere); inverse size. Last, so the volume shaders that share this
    // buffer can leave them out.
    pub sky_min: [f32; 4],
    pub sky_inv_size: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct SurfaceFogUniform {
    color_depth: [f32; 4],
    // x: this surface uses the BSP global fog; y: OpenJK stage fog-color
    // override (0 none, 1 black, 2 white); z: 1 local fog in the opaque draw,
    // 3 pure-additive material; w: this surface can be identified by the depth/policy
    // buffer for display-space Legacy 1 global fog.
    flags: [f32; 4],
    plane: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct LegacyFogControl {
    // x: enabled. y: 0 means authored MAP at 1.0x; on maps with fog, a
    // non-zero value is a multiplier of that authored curve. z says the map
    // has authored fog at all. Without map fog, y remains the manual strength.
    values: [f32; 4],
    // x: volume count. yzw: linear RGB float bits of the no-map-fog colour.
    local_fog_count: [u32; 4],
    local_fogs: [LocalFogVolume; MAX_LOCAL_FOG_VOLUMES],
}

#[derive(Clone, Copy, Debug)]
struct MapFogSummary {
    color: [f32; 3],
    depth_for_opaque: f32,
}

pub struct FroxelResources {
    pub buffer: wgpu::Buffer,
    pub uniform_buffer: wgpu::Buffer,
    pub layout: wgpu::BindGroupLayout,
    pub pipeline: wgpu::ComputePipeline,
    /// Bound until a map has its `OpenSkyVolume`; never read.
    pub no_open_sky: wgpu::TextureView,
    pub open_sky_sampler: wgpu::Sampler,
}

pub struct FogSystem {
    pub mode: FogMode,
    pub strength: f32,
    /// `r_fogColor` while it replaces the map's fog colours, display-space like
    /// authored `fogparms`. Distances stay the map's.
    pub custom_color: Option<[f32; 3]>,
    /// Linear colour of the volumetric fog that replaces all map fog in snow
    /// (`r_snowFog`) or sand (`r_sandFog`) weather. Set through `set_snow_fog`.
    pub snow_fog: Option<[f32; 3]>,
    /// The `custom_color` the per-surface fog uniforms were last written with.
    pub surface_custom_color: Option<[f32; 3]>,
    pub resources: FroxelResources,
    legacy_control_buffer: wgpu::Buffer,
    map_fog: Option<MapFogSummary>,
    global_fog: Option<MapFogSummary>,
    local_fogs: [LocalFogVolume; MAX_LOCAL_FOG_VOLUMES],
    local_fog_count: usize,
}

impl FogSystem {
    pub fn new(device: &wgpu::Device) -> Self {
        let legacy_control_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("JKA legacy fog control uniform"),
            contents: bytemuck::bytes_of(&LegacyFogControl {
                values: [0.0; 4], local_fog_count: [0; 4],
                local_fogs: [LocalFogVolume::zeroed(); MAX_LOCAL_FOG_VOLUMES],
            }),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        Self {
            mode: FogMode::Off,
            strength: 0.0,
            custom_color: None,
            snow_fog: None,
            surface_custom_color: None,
            resources: create_froxel_resources(device),
            legacy_control_buffer,
            map_fog: None,
            global_fog: None,
            local_fogs: [LocalFogVolume::zeroed(); MAX_LOCAL_FOG_VOLUMES],
            local_fog_count: 0,
        }
    }

    pub fn install_map<I>(&mut self, global_fog: Option<[f32; 4]>, local_fogs: &[LocalFogVolume], batches: I)
    where
        I: IntoIterator<Item = ([f32; 4], u64)>,
    {
        // The map upload writes authored surface colours.
        self.surface_custom_color = None;
        self.local_fogs.fill(LocalFogVolume::zeroed());
        self.local_fog_count = local_fogs.len().min(MAX_LOCAL_FOG_VOLUMES);
        self.local_fogs[..self.local_fog_count]
            .copy_from_slice(&local_fogs[..self.local_fog_count]);
        if local_fogs.len() > MAX_LOCAL_FOG_VOLUMES {
            rverbose!(1, "BSP local fog: {} volumes, only first {} fit GPU fog uniforms",
                local_fogs.len(), MAX_LOCAL_FOG_VOLUMES);
        }
        rverbose!(1, "BSP fog volumes: {} local brush(es), global={}",
            self.local_fog_count, global_fog.is_some());
        self.global_fog = global_fog.and_then(map_fog_summary);
        // Prefer the compiled global-fog parameters for the MAP control. Surface
        // participation remains driven by each BSP dsurface fog assignment.
        // Fall back to the dominant local fog only when there is no global fog.
        self.map_fog = self.global_fog.or_else(|| summarize_map_fog(batches));

        if let Some(fog) = self.map_fog {
            rverbose!(
                1,
                "Map fog: rgb=({:.3}, {:.3}, {:.3}) depth={:.1}; MAP baseline=1.00x{}",
                fog.color[0],
                fog.color[1],
                fog.color[2],
                fog.depth_for_opaque,
                if self.global_fog.is_some() {
                    " (BSP global fog)"
                } else {
                    ""
                },
            );
        } else {
            rverbose!(1, "Map fog: none; MAP/DEFAULT fog remains inactive");
        }
    }

    /// Replaces the fog settings with the snow fog at `amount` (`r_snowFog`). Its
    /// thickness follows the cube root of the flake density, whose range goes up to 50.
    pub fn set_snow_fog(&mut self, color: [f32; 3], amount: f32, flake_density: f32) {
        self.snow_fog = Some(color);
        self.mode = FogMode::Volumetric;
        self.strength = SNOW_FOG_STRENGTH * amount * flake_density.max(0.0).cbrt();
        self.custom_color = None;
    }

    /// An authored fog's display-space colour + depth with `custom_color` applied.
    /// Zero depth means the surface has no fog.
    pub fn surface_color(&self, fog: [f32; 4]) -> [f32; 4] {
        match self.custom_color {
            Some([r, g, b]) if fog[3] > 0.0 => [r, g, b, fog[3]],
            _ => fog,
        }
    }

    /// `custom_color` in linear RGB, else `default`.
    fn custom_linear_or(&self, default: [f32; 3]) -> [f32; 3] {
        self.custom_color.map_or(default, legacy_authored_fog_color)
    }

    pub fn local_fogs(&self) -> [LocalFogVolume; MAX_LOCAL_FOG_VOLUMES] {
        let mut fogs = self.local_fogs;
        for fog in &mut fogs[..self.local_fog_count] {
            let [r, g, b, depth] = fog.color_depth;
            let [r, g, b] = self.custom_linear_or([r, g, b]);
            fog.color_depth = [r, g, b, depth];
        }
        fogs
    }

    pub fn local_fog_count(&self) -> usize {
        if self.snow_fog.is_some() { 0 } else { self.local_fog_count }
    }

    pub fn legacy_control_buffer(&self) -> &wgpu::Buffer {
        &self.legacy_control_buffer
    }

    pub fn legacy_effective(&self) -> bool {
        self.mode.is_legacy() && (self.strength > 0.001 || self.map_fog.is_some() || self.local_fog_count > 0)
    }

    pub fn legacy_drawfog_value(&self) -> u8 {
        if self.legacy_effective() {
            self.mode.drawfog_value()
        } else {
            0
        }
    }

    /// Optional high-precision path for Legacy 2: float scene target plus a
    /// dithered presentation pass. It costs ~20% FPS (16F bandwidth + an extra
    /// fullscreen pass), so it is off by default; the fog pass dithers its blend
    /// alpha in the shader instead (`legacy_fog_dither_alpha`). Flip to compare.
    const LEGACY2_FLOAT_SCENE_TARGET: bool = false;

    /// Whether Legacy 2 needs the float scene target and dithered presentation
    /// pass, only while its fog is actually applied (the same condition as
    /// `legacy_effective()`). The scene format depends on this, so map load and
    /// unload request a scene rebuild when it flips.
    pub fn legacy2_precision_active(&self) -> bool {
        Self::LEGACY2_FLOAT_SCENE_TARGET
            && self.mode == FogMode::LegacyDrawFog2
            && self.legacy_effective()
    }

    pub fn legacy_uses_separate_pass(
        &self,
        fog_is_global: bool,
        blend_local_fog_in_stage: bool,
        global_post_eligible: bool,
        additive_only: bool,
    ) -> bool {
        // Single opaque replacements blend fog at color output. Pure additive
        // materials attenuate their own contribution in the fragment program.
        if additive_only || blend_local_fog_in_stage { return false; }
        // Depth-writing global-fog surfaces are fogged by the fullscreen
        // legacy global fog pass (see `legacy_global_fog_params`) in both
        // Legacy modes. Local brush fog and transparent-only global surfaces
        // cannot be represented by that frontmost depth, so keep their
        // post-material geometry pass.
        let geometry = !fog_is_global || !global_post_eligible;
        match self.legacy_drawfog_value() {
            1 => geometry,
            // Legacy 2 without authored fog is the manual in-stage fog.
            2 => self.map_fog.is_some() && geometry,
            _ => false,
        }
    }

    /// BSP global fog (brushNum -1) for the fullscreen legacy fog pass drawn
    /// inside the scene pass after every world stage and depth-writing entity,
    /// before non-depth-writing entity FX. OpenJK fogs only shaders with a fog
    /// pass (sort <= SS_SEE_THROUGH), so saber blades and other blended entity
    /// effects must stay unfogged; a final-post composite fogged them by the
    /// depth of the wall behind them. Returns (display-space color,
    /// depthForOpaque, strength scale, GL_EXP2 curve for r_drawfog 2).
    pub fn legacy_global_fog_params(&self) -> Option<([f32; 3], f32, f32, bool)> {
        if !self.mode.is_legacy() || !self.legacy_effective() {
            return None;
        }
        let fog = self.global_fog?;
        Some((
            self.custom_color.unwrap_or(fog.color),
            fog.depth_for_opaque,
            authored_fog_strength_scale(self.strength),
            self.mode == FogMode::LegacyDrawFog2,
        ))
    }

    /// The map has compiled BSP global fog. OpenJK then always clears the
    /// colour buffer to the fog colour (RB_DrawBuffer), so pixels beyond the
    /// distanceCull far plane show fog instead of stale contents.
    pub fn has_global_fog(&self) -> bool {
        self.global_fog.is_some() && self.snow_fog.is_none()
    }

    /// Manual Legacy fog for geometry that is not a BSP material stage.
    /// Procedural grass supplements this with its source surface's local fog slot.
    /// Returned as (linear RGB + depthForOpaque, [mode, scale, 0, 0]) with
    /// mode 2 = manual. Mirrors bsp.wgsl legacy_fog_color_amount so this
    /// geometry and BSP at the same depth match.
    ///
    /// Authored fog returns None in both Legacy modes: global fog is applied by
    /// the fullscreen pass from the scene depth (entities are in it; grass
    /// takes its ground's). Entities inside a local brush are fogged by
    /// `legacy_entity_local_fog` (TaystJK R_ComputeFogNum / R_GComputeFogNum).
    pub fn legacy_self_fog(&self) -> Option<([f32; 4], [f32; 4])> {
        if self.legacy_drawfog_value() == 0
            || self.map_fog.is_some()
            || self.local_fog_count > 0
        {
            return None;
        }
        // No authored fog: the strength slider is the manual Legacy fog, the
        // same neutral colour and 1024-unit curve BSP uses in both Legacy modes.
        let [r, g, b] = self.custom_linear_or(MANUAL_FOG_COLOR);
        Some(([r, g, b, 1024.0], [2.0, self.strength, 0.0, 0.0]))
    }

    /// TaystJK `R_ComputeFogNum` / `R_GComputeFogNum`: entities inside a local
    /// brush fog are fogged by it (RB_FogPass over the entity's surfaces).
    /// Returns (strength scale, volume count, volumes as three vec4 each).
    /// BSP global fog keeps using the fullscreen pass, so a map with one
    /// leaves entity fog to that pass.
    pub fn legacy_entity_local_fog(&self) -> Option<(f32, usize, [[f32; 4]; MAX_LOCAL_FOG_VOLUMES * 3])> {
        if self.legacy_drawfog_value() == 0 || self.global_fog.is_some() || self.local_fog_count == 0 {
            return None;
        }
        let mut packed = [[0.0f32; 4]; MAX_LOCAL_FOG_VOLUMES * 3];
        for (index, volume) in self.local_fogs()[..self.local_fog_count].iter().enumerate() {
            packed[index * 3] = volume.mins;
            packed[index * 3 + 1] = volume.maxs;
            packed[index * 3 + 2] = volume.color_depth;
        }
        Some((authored_fog_strength_scale(self.strength), self.local_fog_count, packed))
    }

    /// Strength multiplier used by local BSP fog redraws. A zero UI value is
    /// the authored MAP baseline, i.e. 1.0x, not "disabled".
    pub fn legacy_local_fog_scale(&self) -> f32 {
        authored_fog_strength_scale(self.strength)
    }

    pub fn legacy_global_fog_active(&self) -> bool {
        self.legacy_global_fog_params().is_some()
    }

    pub fn volumetric_effective(&self) -> bool {
        self.mode == FogMode::Volumetric
            && (self.strength > 0.001
                || (self.snow_fog.is_none() && (self.map_fog.is_some() || self.local_fog_count > 0)))
    }

    pub fn volumetric_density_color(&self) -> (f32, [f32; 3], f32, f32) {
        // Rain can run the shared froxel pass even when the user's ordinary fog
        // mode is OFF/LEGACY. In that case the base fog contribution must stay
        // zero so rain does not accidentally promote authored map fog.
        if self.mode != FogMode::Volumetric {
            return (0.0, VOLUMETRIC_FOG_DEFAULT_COLOR, 0.00032, 0.0);
        }
        if let Some(color) = self.snow_fog {
            return (VOLUMETRIC_FOG_BASE_DENSITY * self.strength, color, 0.00032, 0.0);
        }
        if let Some(map_fog) = self.global_fog {
            return (
                // Only genuine BSP global fog uses the fullscreen EXP2 law.
                // Local brushes are clipped independently per froxel below.
                // For authored fog this field is a scale, not a Beer-Lambert
                // density. MAP (the zero sentinel) and an explicit 1.0x must
                // produce exactly the same curve and color.
                authored_fog_strength_scale(self.strength),
                self.custom_linear_or(legacy_authored_fog_color(map_fog.color)),
                // Slot y is unused by global MAP EXP2, but carries the local
                // brush strength when a map has both global and local fog.
                authored_fog_strength_scale(self.strength),
                map_fog.depth_for_opaque,
            );
        }
        if self.map_fog.is_some() || self.local_fog_count > 0 {
            // Local brush fog must never become a global fullscreen density.
            return (0.0, VOLUMETRIC_FOG_DEFAULT_COLOR, authored_fog_strength_scale(self.strength), 0.0);
        }
        if self.strength > 0.001 {
            return (
                VOLUMETRIC_FOG_BASE_DENSITY * self.strength,
                self.custom_linear_or(VOLUMETRIC_FOG_DEFAULT_COLOR),
                0.00032,
                0.0,
            );
        }
        (0.0, VOLUMETRIC_FOG_DEFAULT_COLOR, 0.00032, 0.0)
    }

    pub fn write_legacy_control(&self, queue: &wgpu::Queue) {
        let [r, g, b] = self.custom_linear_or(MANUAL_FOG_COLOR).map(f32::to_bits);
        let fog_control = LegacyFogControl {
            local_fog_count: [self.local_fog_count as u32, r, g, b],
            local_fogs: self.local_fogs(),
            values: [
                if self.legacy_effective() { 1.0 } else { 0.0 },
                self.strength,
                if self.map_fog.is_some() || self.local_fog_count > 0 { 1.0 } else { 0.0 },
                f32::from(self.legacy_drawfog_value()),
            ],
        };
        queue.write_buffer(
            &self.legacy_control_buffer,
            0,
            bytemuck::bytes_of(&fog_control),
        );
    }

    pub fn clear_color(&self) -> wgpu::Color {
        // Only brushNum=-1 is global fog (OpenJK). A local-only brush must not
        // repaint every unoccupied pixel with its color: doing so makes vast
        // opaque rectangles at sky/distance-cull boundaries.
        let fog = self.global_fog;
        if let Some(fog) = fog {
            if let Some(color) = self.snow_fog {
                let [r, g, b] = color.map(f64::from);
                return wgpu::Color { r, g, b, a: 1.0 };
            }
            let authored = self.custom_color.unwrap_or(fog.color);
            let color = if self.mode.is_legacy() || self.mode == FogMode::Volumetric {
                // BSP fog colors are authored in the legacy display-space
                // convention. Volumetric MAP fog lives in the linear/HDR
                // renderer, so it needs the same decode as the legacy paths.
                legacy_authored_fog_color(authored)
            } else {
                authored
            };
            return wgpu::Color {
                r: f64::from(color[0]),
                g: f64::from(color[1]),
                b: f64::from(color[2]),
                a: 1.0,
            };
        }
        wgpu::Color {
            r: 0.12,
            g: 0.18,
            b: 0.25,
            a: 1.0,
        }
    }
}

/// The per-surface fog uniform. Callers pack these into a shared buffer.
pub fn surface_fog_uniform(
    color_depth: [f32; 4],
    plane: [f32; 4],
    is_global: bool,
    color_override: FogColorOverride,
    blend_local_fog_in_stage: bool,
    global_post_eligible: bool,
    additive_only: bool,
) -> SurfaceFogUniform {
    SurfaceFogUniform {
        // Keep the BSP surface's actual fog assignment. OpenJK's
        // main-world loader does not replace every fogNum=-1 surface with
        // globalFog; it uses the compiled dsurface fog index.
        color_depth,
        plane,
        flags: [
            if is_global { 1.0 } else { 0.0 },
            match color_override {
                FogColorOverride::None => 0.0,
                FogColorOverride::Black => 1.0,
                FogColorOverride::White => 2.0,
                // Negative is reserved for the glow-source replay. Unlike the
                // scene stage, it must be attenuated even in Legacy 1.
                FogColorOverride::GlowReplayBlack => -1.0,
            },
            if additive_only { 3.0 } else if blend_local_fog_in_stage { 1.0 } else { 0.0 },
            if global_post_eligible { 1.0 } else { 0.0 },
        ],
    }
}

fn legacy_srgb_channel_to_linear(value: f32) -> f32 {
    let c = value.clamp(0.0, 1.0);
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn legacy_authored_fog_color(color: [f32; 3]) -> [f32; 3] {
    [
        legacy_srgb_channel_to_linear(color[0]),
        legacy_srgb_channel_to_linear(color[1]),
        legacy_srgb_channel_to_linear(color[2]),
    ]
}

fn map_fog_summary(values: [f32; 4]) -> Option<MapFogSummary> {
    if !values.iter().all(|value| value.is_finite()) || values[3] <= 0.001 {
        return None;
    }
    Some(MapFogSummary {
        color: [values[0], values[1], values[2]],
        depth_for_opaque: values[3],
    })
}

fn summarize_map_fog<I>(batches: I) -> Option<MapFogSummary>
where
    I: IntoIterator<Item = ([f32; 4], u64)>,
{
    // A BSP can reference more than one fog definition. Volumetric fog is a
    // single global froxel volume, so use the dominant authored fog signature
    // rather than blending unrelated colors/depths together. Weight by the
    // amount of submitted triangle-list geometry using each exact fog tuple.
    let mut weights = BTreeMap::<[u32; 4], u64>::new();
    for (fog, vertex_count) in batches {
        if !fog.iter().all(|value| value.is_finite()) || fog[3] <= 0.001 {
            continue;
        }
        let key = [
            fog[0].to_bits(),
            fog[1].to_bits(),
            fog[2].to_bits(),
            fog[3].to_bits(),
        ];
        *weights.entry(key).or_default() += vertex_count.max(1);
    }

    weights
        .into_iter()
        .max_by_key(|(_, weight)| *weight)
        .map(|(fog, _)| MapFogSummary {
            color: [
                f32::from_bits(fog[0]),
                f32::from_bits(fog[1]),
                f32::from_bits(fog[2]),
            ],
            depth_for_opaque: f32::from_bits(fog[3]),
        })
}

fn authored_fog_strength_scale(setting: f32) -> f32 {
    // Zero is the UI/config sentinel for unmodified MAP fog. Once the user
    // moves the slider, the value is a true multiplier of the authored curve,
    // so 1.0x is intentionally identical to MAP.
    if setting > 0.001 {
        setting
    } else {
        1.0
    }
}

fn create_froxel_resources(device: &wgpu::Device) -> FroxelResources {
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("JKA froxel volumetric fog layout"),
        entries: &[
            uniform_entry(0, wgpu::ShaderStages::COMPUTE),
            storage_buffer_entry(1, false, wgpu::ShaderStages::COMPUTE),
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Depth,
                    view_dimension: wgpu::TextureViewDimension::D2Array,
                    multisampled: false,
                },
                count: None,
            },
            storage_buffer_entry(3, true, wgpu::ShaderStages::COMPUTE),
            storage_buffer_entry(4, true, wgpu::ShaderStages::COMPUTE),
            uniform_entry(5, wgpu::ShaderStages::COMPUTE),
            wgpu::BindGroupLayoutEntry {
                binding: 6,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Depth,
                    view_dimension: wgpu::TextureViewDimension::CubeArray,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 7,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
                count: None,
            },
            // Rain atmosphere reuses the same map-wide roof-height texture and
            // canonical GodotGrass wind field as precipitation.
            unfilterable_texture_entry_compute(8),
            filterable_texture_entry_compute(9),
            filtering_sampler_entry_compute(10),
            wgpu::BindGroupLayoutEntry {
                binding: 11,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Depth,
                    view_dimension: wgpu::TextureViewDimension::D2Array,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 12,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D3,
                    multisampled: false,
                },
                count: None,
            },
            filtering_sampler_entry_compute(13),
        ],
    });
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("JKA froxel volumetric fog shader"),
        source: wgpu::ShaderSource::Wgsl(include_str!(concat!(env!("OUT_DIR"), "/djk_shaders/froxel_fog.wgsl")).into()),
    });
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("JKA froxel volumetric fog pipeline layout"),
        bind_group_layouts: &[Some(&layout)],
        immediate_size: 0,
    });
    let pipeline = crate::renderer::screen_slang::compute(device, crate::renderer::screen_slang::ComputeShader::FroxelFog, &wgpu::ComputePipelineDescriptor {
        label: Some("JKA froxel volumetric fog pipeline"),
        layout: Some(&pipeline_layout),
        module: &shader,
        entry_point: Some("cs_main"),
        compilation_options: Default::default(),
        cache: crate::pipeline_cache::get().as_ref(),
    });
    let uniform_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("JKA froxel volumetric fog uniform"),
        contents: bytemuck::bytes_of(&FroxelUniform {
            inv_view_proj: Mat4::IDENTITY.to_cols_array_2d(),
            camera_pos_time: [0.0; 4],
            sun_direction_enabled: [
                FALLBACK_SUN_DIRECTION[0],
                FALLBACK_SUN_DIRECTION[1],
                FALLBACK_SUN_DIRECTION[2],
                1.0,
            ],
            sun_color_intensity: [
                FALLBACK_SUN_COLOR[0],
                FALLBACK_SUN_COLOR[1],
                FALLBACK_SUN_COLOR[2],
                FALLBACK_SUN_INTENSITY,
            ],
            fog_params: [VOLUMETRIC_FOG_BASE_DENSITY, 0.00032, 768.0, 0.0],
            fog_color_anisotropy: [0.16, 0.205, 0.265, 0.35],
            rain_params: [0.0; 4],
            rain_occlusion: [0.0; 4],
            rain_wind: [0.0; 4],
            shadow_view_proj: [Mat4::IDENTITY.to_cols_array_2d(); SHADOW_CASCADES],
            split_depths: SHADOW_SPLITS,
            shadow_params: [SHADOW_MAP_SIZE as f32, 0.0006, 0.0, 0.0],
            grid: [FROXEL_X, FROXEL_Y, FROXEL_Z, 0],
            local_fog_count: [0; 4],
            local_fogs: [LocalFogVolume::zeroed(); MAX_LOCAL_FOG_VOLUMES],
            sky_min: [0.0; 4],
            sky_inv_size: [0.0; 4],
        }),
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
    });
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("JKA integrated froxel fog volume"),
        size: FROXEL_COUNT * std::mem::size_of::<[f32; 4]>() as u64,
        usage: wgpu::BufferUsages::STORAGE,
        mapped_at_creation: false,
    });
    let no_open_sky = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("JKA fog without an open sky volume"),
        size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D3,
        format: wgpu::TextureFormat::R8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    }).create_view(&wgpu::TextureViewDescriptor::default());
    let open_sky_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("JKA fog open sky volume"),
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::MipmapFilterMode::Linear,
        ..Default::default()
    });
    FroxelResources {
        buffer,
        uniform_buffer,
        layout,
        pipeline,
        no_open_sky,
        open_sky_sampler,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn authored_map_fog_zero_sentinel_and_one_x_match() {
        assert!((authored_fog_strength_scale(0.0) - 1.0).abs() < 1e-6);
        assert!((authored_fog_strength_scale(1.0) - 1.0).abs() < 1e-6);
        assert!((authored_fog_strength_scale(0.5) - 0.5).abs() < 1e-6);
        assert!((authored_fog_strength_scale(2.0) - 2.0).abs() < 1e-6);
    }

    #[test]
    fn legacy_additive_and_glow_fog_policy() {
        let add = BlendFunc { src: BlendFactor::One, dst: BlendFactor::One };
        let alpha_add = BlendFunc { src: BlendFactor::SrcAlpha, dst: BlendFactor::One };
        let normal = BlendFunc { src: BlendFactor::SrcAlpha, dst: BlendFactor::OneMinusSrcAlpha };
        assert!(legacy_additive_blend(Some(add)));
        assert!(legacy_additive_blend(Some(alpha_add)));
        assert!(!legacy_additive_blend(Some(normal)));
        assert!(!legacy_additive_blend(None));
        let first = MaterialStage {
            texture: StageTexture::White,
            animation: None,
            enhancements: crate::materials::StageEnhancements::default(),
            blend: Some(add),
            alpha_cutoff: 0.0,
            opacity: 1.0,
            color: [1.0; 3],
            rgb_gen: jka_assets::shader::RgbGen::Identity,
            alpha_gen: jka_assets::shader::AlphaGen::Identity,
            tc_gen: jka_assets::shader::TcGen::Base,
            tc_mods: Vec::new(),
            depth_write: false,
            depth_equal: false,
            depth_test_disabled: false,
            glow: true,
        };
        let second = MaterialStage { blend: Some(alpha_add), ..first.clone() };
        assert!(material_legacy_additive_only(&[first.clone(), second]));
        assert!(!material_legacy_additive_only(&[first.clone(), MaterialStage {
            blend: Some(normal), ..first.clone()
        }]));
        assert!(!material_legacy_additive_only(&[MaterialStage {
            depth_write: true, ..first
        }]));
        let glow = surface_fog_uniform([0.27, 0.15, 0.10, 1000.0], [0.0; 4], false,
            FogColorOverride::GlowReplayBlack, true, false, true);
        assert_eq!(glow.flags[1], -1.0);
        assert!(glow.flags[2] > 1.5);
    }

}
