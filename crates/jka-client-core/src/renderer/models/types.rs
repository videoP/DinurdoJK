//! Models types.
use crate::renderer::{
    scene, Arc, DynamicModelAlphaMode, DynamicModelVertex, DynamicWireframeClass,
    EntityAmbientLightingMode, FxGpuSpriteInstance, Ghoul2BatchMode, Ghoul2GpuBone, GpuImage, Hash,
    HashMap, Pod, SourceMaterialParams, TextureData, Vec3, Zeroable,
};

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub(in crate::renderer) struct Ghoul2GpuDrawUniform {
    // xyz: model axis, w: stable foliage variation tag (also for rigid MD3 instances).
    pub(in crate::renderer) axis0: [f32; 4],
    pub(in crate::renderer) axis1: [f32; 4],
    // w: SkinGore's reflection-probe binding holds a captured map probe.
    pub(in crate::renderer) axis2: [f32; 4],
    pub(in crate::renderer) origin: [f32; 4],
    pub(in crate::renderer) color: [f32; 4],
    pub(in crate::renderer) params: [u32; 4],
    pub(in crate::renderer) classic_ambient: [f32; 4],
    pub(in crate::renderer) classic_directed: [f32; 4],
    pub(in crate::renderer) classic_direction: [f32; 4],
    // Runtime sun as a second directional light (entity sun lighting). Zero
    // radiance when the feature is off, which adds nothing in the shaders.
    pub(in crate::renderer) classic_sun_directed: [f32; 4],
    pub(in crate::renderer) classic_sun_direction: [f32; 4],
    /// Per-draw texture-coordinate transform `uv * xy + zw` (shader tcMod
    /// scale/scroll); identity is [1, 1, 0, 0].
    pub(in crate::renderer) uv_xform: [f32; 4],
    pub(in crate::renderer) uv_cross: [f32; 4],
    /// xyz = light point, w = 1 when `alphaGen lightingSpecular` applies.
    pub(in crate::renderer) spec_light: [f32; 4],
    pub(in crate::renderer) spec_viewer: [f32; 4],
    pub(in crate::renderer) jiggle0: [f32; 4],
    pub(in crate::renderer) jiggle1: [f32; 4],
    pub(in crate::renderer) jiggle2: [f32; 4],
    pub(in crate::renderer) jiggle3: [f32; 4],
    pub(in crate::renderer) jiggle4: [f32; 4],
    /// Source 1 `$phong`: boost, exponent, `$rimlightboost`, `$rimlightexponent`.
    /// A zero boost switches that term off. Read only by the
    /// `ENABLE_SOURCE_MATERIAL` fragment variants.
    pub(in crate::renderer) source_phong: [f32; 4],
    /// xyz: `$phongfresnelranges`, packed `((mid-min)*2, mid, (max-mid)*2)`.
    /// w: bit 0 = `$halflambert`.
    pub(in crate::renderer) source_fresnel: [f32; 4],
    /// Per-player water immersion (8 body-relative bands; independent of rain).
    pub(in crate::renderer) water_bands0: [f32; 4],
    pub(in crate::renderer) water_bands1: [f32; 4],
    /// x: first sampled height in renderer Y-up; w: profile present.
    pub(in crate::renderer) water_base: [f32; 4],
    /// `deformVertexes` steps for this frame (`VertexDeforms::gpu_ops_at`), see `skin_deform.slang`.
    pub(in crate::renderer) deform_ops: [[f32; 4]; 2 * jka_assets::shader::VertexDeforms::MAX],
}

/// `SkinDraw::source_phong` for one surface: `$phongboost`, `$phongexponent`,
/// `$rimlightboost`, `$rimlightexponent`. All zero without a Source material,
/// which is also what a zero boost means to the shader: term off.
pub(in crate::renderer) fn source_phong(material: Option<&SourceMaterialParams>) -> [f32; 4] {
    material.map_or([0.0; 4], |material| {
        if let Some(pbr) = &material.pbr {
            // Fixed roughness or -1, then the non-metal reflectance.
            let f0 = pbr.specular_reflectance.unwrap_or([0.04; 3]);
            return [pbr.roughness.unwrap_or(-1.0), f0[0], f0[1], f0[2]];
        }
        [
            material.phong_boost,
            material.phong_exponent,
            material.rimlight_boost,
            material.rimlight_exponent,
        ]
    })
}

/// `SkinDraw::source_fresnel`: packed `$phongfresnelranges` plus the
/// `$halflambert` (1), `volume_bump` (2) and `metal_rough` (4) flags in w. A `pbr`
/// material has its normal scale in xy, and adds 8 and, for `specular_alpha`, 16.
pub(in crate::renderer) fn source_fresnel(material: Option<&SourceMaterialParams>) -> [f32; 4] {
    material.map_or([0.0; 4], |material| {
        if let Some(pbr) = &material.pbr {
            return [pbr.normal_scale[0], pbr.normal_scale[1], 0.0, if pbr.specular_alpha { 28.0 } else { 12.0 }];
        }
        [
            material.phong_fresnel[0],
            material.phong_fresnel[1],
            material.phong_fresnel[2],
            f32::from(u8::from(material.half_lambert) | u8::from(material.volume_bump) << 1
                | u8::from(material.metal_rough) << 2),
        ]
    })
}

/// Everything needed to swap the baked map sun in a lightgrid sample for the
/// runtime sun. Its inputs key the cached entity-grid update.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::renderer) struct EntitySunRelight {
    /// Unit direction toward the sun baked into the lightgrid.
    pub(in crate::renderer) map_toward_sun: [f32; 3],
    /// Unit direction toward the runtime sun.
    pub(in crate::renderer) toward_sun: [f32; 3],
    /// Runtime sun radiance / baked map sun radiance, per channel.
    pub(in crate::renderer) gain: [f32; 3],
}

pub(in crate::renderer) fn sample_entity_classic_light(
    grid: &scene::ClassicEntityLightGrid,
    origin: [f32; 3],
    relight: Option<EntitySunRelight>,
) -> Option<scene::ClassicEntityLight> {
    let (mut light, sides) = sample_entity_map_light(grid, origin, relight)?;
    add_relit_lamps(grid, &mut light, sides);
    Some(light)
}

/// The map's light at `origin` and, on a relit map, what the probes there traced: it already has the relit sky, not
/// yet the lamps, which weather light leaves alone.
fn sample_entity_map_light(
    grid: &scene::ClassicEntityLightGrid,
    origin: [f32; 3],
    relight: Option<EntitySunRelight>,
) -> Option<(scene::ClassicEntityLight, Option<scene::RelitSides>)> {
    let mut light = grid.sample_classic_entity_light(origin)?;
    if let Some(relight) = relight.filter(|_| !grid.sun_relight_cached()) {
        light.relight_sun(relight.map_toward_sun, relight.toward_sun, relight.gain);
    }
    let relit = grid.model_relight.as_ref();
    if let Some(relit) = relit { relit.retain(&mut light); }
    if let Some(sky) = grid.sky_gain {
        light.apply_sky_gain(sky.ambient, sky.sun, (!sky.isolate).then_some(1.0));
    }
    let sides = relit.map(|relit| grid.relit_sides(relit, origin));
    if let (Some(relit), Some(sides)) = (relit, &sides) { relit.add_sky(&mut light, sides); }
    Some((light, sides))
}

fn add_relit_lamps(grid: &scene::ClassicEntityLightGrid, light: &mut scene::ClassicEntityLight, sides: Option<scene::RelitSides>) {
    if let (Some(relit), Some(sides)) = (grid.model_relight.as_ref(), sides) { relit.add_lamps(light, &sides); }
}

/// One runtime dynamic light as classic entity lighting consumes it: the
/// `dlight_t` that R_SetupEntityLighting walks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::renderer) struct EntityDlight {
    /// Renderer coordinates.
    pub(in crate::renderer) position: Vec3,
    /// `dl->color`, already scaled by the light's intensity and the Dynamic
    /// Light Brightness setting.
    pub(in crate::renderer) color: Vec3,
    pub(in crate::renderer) radius: f32,
    pub(in crate::renderer) radial_exponent: Option<f32>,
    /// Runtime spot cone (renderer-space direction). The fold weighs the light by the
    /// cone at the lighting origin, so a beam that misses the model adds nothing.
    pub(in crate::renderer) spot: Option<crate::fx::system::FxSpotLight>,
}

/// MAX_DLIGHTS (tr_types.h); the Legacy BSP dlight masks share the cap.
pub(in crate::renderer) const MAX_ENTITY_DLIGHTS: usize = 32;
// tr_light.cpp: light added at the edge of a dlight's influence, and the
// shortest range ever used, so a light inside the model cannot blow up.
const DLIGHT_AT_RADIUS: f32 = 16.0;
const DLIGHT_MINIMUM_RADIUS: f32 = 16.0;

/// The dlight loop of TaystJK's R_SetupEntityLighting: each dlight adds
/// `16 r^2 / d^2` of its colour to the directed light and pulls the light
/// direction toward itself by the same weight. There is no radius cutoff.
/// `origin` is the lighting origin in renderer coordinates.
pub(in crate::renderer) fn add_entity_dlights(
    light: &mut scene::ClassicEntityLight,
    origin: Vec3,
    dlights: &[EntityDlight],
) {
    if dlights.is_empty() {
        return;
    }
    let mut directed = Vec3::from_array(light.directed);
    let mut direction = Vec3::from_array(light.direction) * directed.length();
    for dlight in dlights {
        let delta = dlight.position - origin;
        let distance = delta.length();
        let toward = if distance > 0.0 {
            delta / distance
        } else {
            Vec3::ZERO
        };
        let cone = dlight.spot.map_or(1.0, |spot| {
            let direction = Vec3::from_array(spot.direction).normalize_or_zero();
            let inner = spot.inner_cone_cos.clamp(-1.0, 1.0);
            let outer = spot.outer_cone_cos.clamp(-1.0, inner);
            let cosine = direction.dot(-toward);
            if !(inner - outer > 1.0e-5) { return if cosine >= inner { 1.0 } else { 0.0 }; }
            let t = ((cosine - outer) / (inner - outer)).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        });
        if cone <= 0.0 { continue; }
        let weight = cone * if let Some(exponent) = dlight.radial_exponent {
            let ratio = distance / dlight.radius.max(1.0);
            (1.0 - ratio * ratio).max(0.0).powf(exponent) * 255.0
        } else {
            let distance = distance.max(DLIGHT_MINIMUM_RADIUS);
            DLIGHT_AT_RADIUS * dlight.radius * dlight.radius / (distance * distance)
        };
        directed += dlight.color * weight;
        direction += toward * weight;
    }
    light.directed = directed.to_array();
    light.direction = direction.normalize_or_zero().to_array();
}

/// Everything in an entity's classic light except the runtime dynamic lights.
/// `origin` is the JKA-space lighting origin, as `sample_entity_classic_light` takes it.
pub(in crate::renderer) fn sample_entity_base_light(
    grid: &scene::ClassicEntityLightGrid,
    origin: [f32; 3],
    relight: Option<EntitySunRelight>,
    weather_light: Option<&EntityWeatherLight>,
    map_grade: Option<&EntityMapGrade>,
) -> Option<scene::ClassicEntityLight> {
    let (mut light, sides) = sample_entity_map_light(grid, origin, relight)?;
    // Baked light only, like the BSP lightmap; dynamic lights keep their color.
    if let Some(weather_light) = weather_light {
        light.apply_weather_light(weather_light.hue, weather_light.share(scene::render_position(origin)), weather_light.map_sun_cut);
    }
    add_relit_lamps(grid, &mut light, sides);
    if let Some(map_grade) = map_grade {
        map_grade.apply(&mut light, grid.daylight(origin));
    }
    Some(light)
}

/// Classic entity lighting for one prepare pass, memoized on the lighting
/// origin. Every surface of a multi-part model shares that origin
/// (RF_LIGHTING_ORIGIN), so a player's head, torso, legs and weapon cost one
/// lightgrid sample and one dlight loop instead of one per surface.
#[derive(Default)]
pub(in crate::renderer) struct EntityLightMemo {
    last: Option<([u32; 3], Option<scene::ClassicEntityLight>)>,
    /// `r_snowWeatherLight`; fixed for one prepare pass.
    weather_light: Option<EntityWeatherLight>,
    map_grade: Option<EntityMapGrade>,
}

/// `r_ponlaiMapGrade` for classic entity light (map_grade.rs).
#[derive(Clone, Copy, PartialEq)]
pub(in crate::renderer) struct EntityMapGrade {
    pub(in crate::renderer) grade: blue_water_gpu::water_grade::Values,
    /// `classic_light_linear`: the light is linear, not display bytes.
    pub(in crate::renderer) linear: bool,
}

impl EntityMapGrade {
    fn apply(&self, light: &mut scene::ClassicEntityLight, daylight: f32) {
        crate::renderer::environment::ponlai::map_grade::entity(&self.grade, self.linear, daylight, light);
    }
}

/// `r_snowWeatherLight` for classic (lightgrid) entity light.
#[derive(Clone)]
pub(in crate::renderer) struct EntityWeatherLight {
    /// Luminance-normalized sky hue.
    pub(in crate::renderer) hue: [f32; 3],
    /// `r_snowSkyContribution` 0..1.
    pub(in crate::renderer) contribution: f32,
    /// The part of the map's sun the weather takes; None with relighting, whose sun arrives dimmed.
    pub(in crate::renderer) map_sun_cut: Option<f32>,
    /// Weather cover: a model has no lightmap page to read its sky share from.
    pub(in crate::renderer) field: Option<std::sync::Arc<crate::weather::CpuField>>,
}

impl EntityWeatherLight {
    /// Weather light share of a model at `position` (render space).
    pub(in crate::renderer) fn share(&self, position: [f32; 3]) -> f32 {
        let open = self.field.as_ref().map_or(1.0, |field| field.surface_exposure(position));
        1.0 + (open.clamp(0.0, 1.0) - 1.0) * self.contribution
    }
}

impl PartialEq for EntityWeatherLight {
    fn eq(&self, other: &Self) -> bool {
        self.hue == other.hue && self.contribution == other.contribution && self.map_sun_cut == other.map_sun_cut
            && match (&self.field, &other.field) {
                (Some(a), Some(b)) => std::sync::Arc::ptr_eq(a, b),
                (None, None) => true,
                _ => false,
            }
    }
}

impl EntityLightMemo {
    pub(in crate::renderer) fn new(weather_light: Option<EntityWeatherLight>, map_grade: Option<EntityMapGrade>) -> Self {
        Self { last: None, weather_light, map_grade }
    }

    /// `origin` is the JKA-space lighting origin, as `sample_entity_classic_light` takes it.
    pub(in crate::renderer) fn light(
        &mut self,
        grid: &scene::ClassicEntityLightGrid,
        origin: [f32; 3],
        relight: Option<EntitySunRelight>,
        dlights: &[EntityDlight],
    ) -> Option<scene::ClassicEntityLight> {
        let key = origin.map(f32::to_bits);
        if let Some((last_key, light)) = self.last {
            if last_key == key {
                return light;
            }
        }
        let mut light = sample_entity_base_light(grid, origin, relight, self.weather_light.as_ref(), self.map_grade.as_ref());
        if let Some(light) = light.as_mut() {
            add_entity_dlights(
                light,
                Vec3::from_array(scene::render_position(origin)),
                dlights,
            );
        }
        self.last = Some((key, light));
        light
    }
}

/// Classic vertex lighting for one normal: ambient + the (remaining) baked
/// directed light + the optional runtime sun, in 0..255 light units.
pub(in crate::renderer) fn classic_vertex_illumination(
    light: &scene::ClassicEntityLight,
    normal: Vec3,
) -> [f32; 3] {
    let incoming = normal.dot(Vec3::from_array(light.direction)).max(0.0);
    let sun_incoming = normal.dot(Vec3::from_array(light.sun_direction)).max(0.0);
    std::array::from_fn(|channel| {
        (light.ambient[channel]
            + incoming * light.directed[channel]
            + sun_incoming * light.sun_directed[channel])
            .clamp(0.0, 255.0)
            / 255.0
    })
}

/// Light one CPU vertex. rd-vanilla multiplies the RB_CalcDiffuseColor bytes by
/// the texture bytes, which only the pixel shader can do: `byte_modulate` light
/// is stored negative and model_light_color.slang takes the product. Tagged
/// alphas (<= -3: cloak, disintegration) use rgb for other data.
pub(in crate::renderer) fn apply_classic_light(
    color: &mut [f32; 4],
    light: &scene::ClassicEntityLight,
    normal: Vec3,
) {
    let sign = if light.byte_modulate && color[3] > -3.0 { -1.0 } else { 1.0 };
    let illumination = classic_vertex_illumination(light, normal);
    for channel in 0..3 {
        color[channel] *= sign * illumination[channel];
    }
}

/// `skin_draws.params` light bits: 1 = classic light present, 2 = byte_modulate.
pub(in crate::renderer) fn classic_light_bits(light: Option<&scene::ClassicEntityLight>) -> u32 {
    light.map_or(0, |light| 1 | (u32::from(light.byte_modulate) << 1))
}

pub(in crate::renderer) struct Ghoul2GpuMesh {
    pub(in crate::renderer) bind_radius: f32,
    pub(in crate::renderer) vertex_buffer: wgpu::Buffer,
    pub(in crate::renderer) index_buffer: wgpu::Buffer,
    pub(in crate::renderer) index_count: u32,
    pub(in crate::renderer) batch_keys: super::prepare::BatchKeyCache,
    /// `ghoul2_prepare_serial` of the last prepare that drew this mesh.
    pub(in crate::renderer) last_used: u64,
}

/// Dynamic-cut pieces and wound marks are made during play and never come back once gone.
/// Their meshes leave the GPU when unused; one that is only out of view is uploaded again.
pub(in crate::renderer) fn transient_mesh_expired(key: &str, last_used: u64, now: u64) -> bool {
    const IDLE_PREPARES: u64 = 600;
    now.saturating_sub(last_used) >= IDLE_PREPARES && (key.contains("#dyncut") || key.contains("#gore"))
}

pub(in crate::renderer) struct Ghoul2RtComputeMesh {
    pub(in crate::renderer) input_buffer: wgpu::Buffer,
    pub(in crate::renderer) draw_indices_buffer: wgpu::Buffer,
    pub(in crate::renderer) draw_indices_capacity: u64,
    pub(in crate::renderer) bind_group: wgpu::BindGroup,
    pub(in crate::renderer) vertex_count: u32,
    /// `ghoul2_prepare_serial` of the last prepare that drew this mesh.
    pub(in crate::renderer) last_used: u64,
}

#[derive(Clone)]
pub(in crate::renderer) struct Ghoul2RtComputeBatch {
    pub(in crate::renderer) mesh_key: Arc<str>,
    pub(in crate::renderer) instance_count: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(in crate::renderer) struct RayTracedSkinnedMeshKey {
    pub(in crate::renderer) entity_num: u16,
    pub(in crate::renderer) mesh_key: Arc<str>,
    pub(in crate::renderer) non_opaque: bool,
}

#[derive(Clone)]
pub(in crate::renderer) struct RayTracedSkinnedPrepared {
    pub(in crate::renderer) key: RayTracedSkinnedMeshKey,
    pub(in crate::renderer) first_vertex: u32,
    pub(in crate::renderer) vertex_count: u32,
    pub(in crate::renderer) first_index: u32,
    pub(in crate::renderer) index_count: u32,
    pub(in crate::renderer) alpha_texture: Option<Arc<TextureData>>,
}

pub(in crate::renderer) struct Ghoul2RtSkinningResources {
    pub(in crate::renderer) mesh_layout: wgpu::BindGroupLayout,
    pub(in crate::renderer) global_layout: wgpu::BindGroupLayout,
    pub(in crate::renderer) pipeline: wgpu::ComputePipeline,
    pub(in crate::renderer) meshes: HashMap<Arc<str>, Ghoul2RtComputeMesh>,
    pub(in crate::renderer) vertex_buffer: wgpu::Buffer,
    pub(in crate::renderer) index_buffer: wgpu::Buffer,
    pub(in crate::renderer) vertex_capacity: u64,
    pub(in crate::renderer) index_capacity: u64,
    pub(in crate::renderer) global_bind_group: wgpu::BindGroup,
    pub(in crate::renderer) batches: Vec<Ghoul2RtComputeBatch>,
    pub(in crate::renderer) casters: Vec<RayTracedSkinnedPrepared>,
}

pub(in crate::renderer) struct Ghoul2PreparedDraw {
    pub(in crate::renderer) skin_gore: Option<Arc<str>>,
    pub(in crate::renderer) entity_num: u16,
    pub(in crate::renderer) portal_only: bool,
    pub(in crate::renderer) mesh_key: super::slots::SlotKey,
    pub(in crate::renderer) texture_key: Option<super::slots::SlotKey>,
    pub(in crate::renderer) alpha_mode: DynamicModelAlphaMode,
    pub(in crate::renderer) wireframe_class: DynamicWireframeClass,
    pub(in crate::renderer) authored_glow: bool,
    /// This surface came from a Source 1 VMT, so it needs the pipeline variant
    /// that samples the normal map and runs Valve's phong.
    pub(in crate::renderer) source_material: bool,
    pub(in crate::renderer) first_instance: u32,
    pub(in crate::renderer) instance_count: u32,
}

pub(in crate::renderer) struct Ghoul2PendingDraw {
    pub(in crate::renderer) skin_gore: Option<Arc<str>>,
    pub(in crate::renderer) entity_num: u16,
    pub(in crate::renderer) portal_only: bool,
    pub(in crate::renderer) mesh_key: super::slots::SlotKey,
    pub(in crate::renderer) texture_key: Option<super::slots::SlotKey>,
    pub(in crate::renderer) alpha_mode: DynamicModelAlphaMode,
    pub(in crate::renderer) wireframe_class: DynamicWireframeClass,
    pub(in crate::renderer) authored_glow: bool,
    pub(in crate::renderer) source_material: bool,
    /// Stable material bind-group ID, for material-local Ghoul2 sorting.
    pub(in crate::renderer) texture_binding_id: u64,
    /// Submission order, and the index of this draw's record in `scratch_skin_uniforms`.
    pub(in crate::renderer) sequence: u32,
    // Cached sort/probe hash; exact keys are compared before instancing, so
    // collisions cannot combine incompatible GLM surfaces.
    pub(in crate::renderer) batch_hash: Option<u64>,
    /// Collision-free precomputed identity for mesh/material/pipeline/glow.
    pub(in crate::renderer) batch_group_id: Option<u64>,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(in crate::renderer) struct DynamicEntityLightingUniform {
    // x: EntityAmbientLightingMode (0=off, 1=BSP lightgrid, 2=irradiance volume).
    // BSP lightgrid is applied during dynamic-model preparation (CPU vertices)
    // or in the Ghoul2 vertex shader. Mode 2 samples the map's irradiance
    // volume atlas, shared with BSP, in the MD3/Ghoul2 fragment shader.
    // y: f32 bits of the model brightness multiplier (Setup > Video > Models).
    pub(in crate::renderer) values: [u32; 4],
    // Self-applied Legacy fog, see md3.wgsl apply_self_legacy_fog.
    pub(in crate::renderer) legacy_fog: EntityLegacyFog,
    // Wet weather on entities, see model_weather.wgsl. Models carry no weather
    // bindings of their own, so the few values they need ride here, in the uniform
    // every model draw already binds.
    pub(in crate::renderer) weather: EntityWeather,
    pub(in crate::renderer) studio_lights: [[f32;4];128],
    pub(in crate::renderer) studio_ambient: [f32;4],
    pub(in crate::renderer) studio_sun: [f32;4],
    // w: r_microShadows, outside Studio too.
    pub(in crate::renderer) studio_sun_direction: [f32;4],
    // The relit sky on the models' light volume. Written by model_sky_light
    // and never by write_entity_lighting: [0..6) gain of the map's light on
    // +X -X +Y -Y +Z -Z, w of the first three: what a side facing the sun has
    // more of it (rgb), w of the fourth: 1 where the map's own sun is replaced;
    // [6] rgb radiance of the relit sun or moon, w strength (0 = off);
    // [7] xyz unit direction toward it, w isolation. All render space.
    pub(in crate::renderer) sky_world: [[f32;4];8],
    // Local brush fog volumes for TaystJK's per-entity fog (RB_FogPass), three
    // vec4 each: mins (w = visible-plane code), maxs (w = plane distance),
    // linear rgb + depthForOpaque. Active when legacy_fog.params.w == 1.
    pub(in crate::renderer) local_fogs: [[f32;4];48],
    // r_snowWeatherLight: rgb = luminance-normalized sky hue, w = 1 + sky
    // contribution while active. Trailing so no earlier offset moves; written by set_weather_light.
    pub(in crate::renderer) weather_light: [f32;4],
}

/// Byte offset of `sky_world`; prefix uploads stop here and the fog upload starts after it.
pub(in crate::renderer) const ENTITY_SKY_WORLD_OFFSET: u64 =
    std::mem::offset_of!(DynamicEntityLightingUniform, sky_world) as u64;

/// Byte offset of `weather_light`, written separately from the leading fields.
pub(in crate::renderer) const ENTITY_WEATHER_LIGHT_OFFSET: u64 =
    std::mem::offset_of!(DynamicEntityLightingUniform, weather_light) as u64;

/// Byte offset of `local_fogs`, written separately from the leading fields.
pub(in crate::renderer) const ENTITY_LOCAL_FOG_OFFSET: u64 =
    std::mem::offset_of!(DynamicEntityLightingUniform, local_fogs) as u64;

/// Wet weather applied to entities. Zeroed (wetness 0) disables it.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct EntityWeather {
    /// xyz: the sun's travel direction in render space; w: relative sun intensity
    /// (250 = 1). Matches `WeatherSurfaceUniform`, so a model and the ground it
    /// stands on are lit by the same sun.
    pub sun_direction: [f32; 4],
    /// rgb: linear sun colour; w: wetness 0..1, already faded by rain intensity
    /// and by the camera's own exposure to the rain.
    pub sun_radiance: [f32; 4],
}

/// Legacy fog applied in the entity/grass shaders. Zeroed (mode 0) disables it.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct EntityLegacyFog {
    /// Linear RGB, depthForOpaque.
    pub color_depth: [f32; 4],
    /// x: global mode (0 off, 1 EXP2, 2 manual), y: strength scale.
    /// Models use z for volume count and w for local fog. FX read only x and y.
    pub params: [f32; 4],
}

impl DynamicEntityLightingUniform {
    pub(in crate::renderer) fn new(
        mode: EntityAmbientLightingMode,
        legacy_fog: EntityLegacyFog,
        brightness: f32,
        weather: EntityWeather,
    ) -> Self {
        let value = match mode {
            EntityAmbientLightingMode::Off => 0,
            EntityAmbientLightingMode::BspLightgridClassic => 1,
            EntityAmbientLightingMode::BevyIrradianceVolume => 2,
        };
        Self {
            values: [value, brightness.to_bits(), 0, 0],
            legacy_fog,
            weather,
            studio_lights: [[0.0;4];128],
            studio_ambient:[0.0;4], studio_sun:[0.0;4], studio_sun_direction:[0.0;4],
            sky_world: [[0.0;4];8],
            local_fogs: [[0.0;4];48],
            weather_light: [0.0;4],
        }
    }
}

// CG_ImpactMark's blob-shadow box: projected 20 units against the plane normal
// (the shared projector adds the stock 32-unit near plane).
pub(in crate::renderer) const BLOB_MARK_PROJECTION: f32 = 20.0;

// polygonOffset stand-in: dynamic meshes carry no depth bias, so lift the mark.
pub(in crate::renderer) const BLOB_MARK_SURFACE_LIFT: f32 = 0.25;

pub(in crate::renderer) struct DynamicGpuTexture {
    pub(in crate::renderer) binding_id: u64,
    pub(in crate::renderer) _image: GpuImage,
    /// The surface's `$bumpmap`, kept alive for as long as its bind group. Not
    /// registered with baked brightness: it is linear, which `register` skips.
    pub(in crate::renderer) _normal_image: Option<GpuImage>,
    /// The `_rmo` map of a `ModelPbr` material, also linear.
    pub(in crate::renderer) rmo_image: Option<GpuImage>,
    /// Material only (albedo, sampler, entity lighting uniform, `$bumpmap`).
    /// Shared lighting lives in `DynamicModelRenderer::lighting_bind_group`, so a
    /// map or lighting change never touches this.
    pub(in crate::renderer) bind_group: wgpu::BindGroup,
}

#[derive(Clone)]
pub(in crate::renderer) struct FxGpuSpritePreparedDraw {
    pub(in crate::renderer) entity_num: u16,
    pub(in crate::renderer) first_instance: u32,
    pub(in crate::renderer) instance_count: u32,
    pub(in crate::renderer) texture_key: Option<super::slots::SlotKey>,
    pub(in crate::renderer) alpha_mode: DynamicModelAlphaMode,
    pub(in crate::renderer) wireframe_class: DynamicWireframeClass,
    pub(in crate::renderer) authored_glow: bool,
    pub(in crate::renderer) lightning: bool,
    pub(in crate::renderer) rope: bool,
    /// Modern saber blades (fx_saber.slang).
    pub(in crate::renderer) saber: bool,
    /// Render-space AABB of this draw's billboards; `None` for lightning and
    /// ropes, whose instances are not billboards.
    pub(in crate::renderer) bounds: Option<([f32; 3], [f32; 3])>,
    /// Set per frame by `classify_submerged_fx`: wholly under an opaque
    /// water's surface, so it is drawn before the water, not after.
    pub(in crate::renderer) submerged: bool,
}

impl FxGpuSpritePreparedDraw {
    /// The vertex and fragment module this draw needs.
    pub(in crate::renderer) fn shader(&self) -> super::pipelines::FxShader {
        use super::pipelines::FxShader;
        if self.rope { FxShader::Rope } else if self.saber { FxShader::Saber } else { FxShader::Sprite }
    }

    pub(in crate::renderer) fn vertices(&self) -> u32 {
        if self.lightning || self.rope { 144 } else { 6 }
    }
}

/// Which saber pipeline: `DynamicModelRenderer::fx_saber_pipelines` holds one of each.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::renderer) enum SaberPipeline { Scene, Glow, Mirror, Wireframe }

/// Which translucent FX sprites a phase draws, relative to an opaque,
/// depth-writing water surface. Such water fails the depth test of anything
/// drawn after it that lies beneath, so submerged FX (a saber blade under a
/// lake) are drawn before the water, where it refracts and fogs them.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::renderer) enum FxWaterSplit {
    Off,
    SubmergedOnly,
    DryOnly,
}

pub(in crate::renderer) struct DynamicPreparedDraw {
    pub(in crate::renderer) entity_num: u16,
    pub(in crate::renderer) portal_only: bool,
    pub(in crate::renderer) first_index: u32,
    pub(in crate::renderer) index_count: u32,
    pub(in crate::renderer) base_vertex: i32,
    pub(in crate::renderer) texture_key: Option<super::slots::SlotKey>,
    pub(in crate::renderer) alpha_mode: DynamicModelAlphaMode,
    pub(in crate::renderer) wireframe_class: DynamicWireframeClass,
    pub(in crate::renderer) authored_glow: bool,

}

/// One lazy encoded model PSO bank. A frame's choice of display-space
/// target must not evict the other target's already-created pipelines.
#[derive(Default)]
pub(in crate::renderer) struct LegacyBlendPipelineBank {
    pub(in crate::renderer) format: Option<wgpu::TextureFormat>,
    pub(in crate::renderer) model: [Option<wgpu::RenderPipeline>; DynamicModelAlphaMode::COUNT],
    pub(in crate::renderer) skin: [Option<wgpu::RenderPipeline>; DynamicModelAlphaMode::COUNT],
    /// As `StaleModelPipelines`.
    pub(in crate::renderer) stale_model: u32,
    pub(in crate::renderer) stale_skin: u32,
}

/// One bit per alpha mode: the installed pipeline still draws, with the program
/// of an earlier fog, wetness or Tidewater setting, until its replacement is ready.
#[derive(Clone, Copy, Default)]
pub(in crate::renderer) struct StaleModelPipelines {
    pub model: u32,
    pub skin: u32,
    pub skin_source: u32,
    pub model_glow: u32,
    pub skin_glow: u32,
}

/// Dynamic indexed-mesh path used by cgame entities. CPU-skinned surfaces use
/// the legacy transient stream; GPU Ghoul2 surfaces keep static bind-pose meshes
/// cached here and upload only final CPU-evaluated bones plus per-draw transforms.
/// The renderer still knows nothing about demo/network provenance or JKA state.
pub(in crate::renderer) struct DynamicModelRenderer {
    pub(super) image_cache: Arc<crate::renderer::image_cache::DeviceImages>,
    /// Frame-latched: 4 display-space alias (swapchain or scene target), or 0
    /// when neither alias fits and the bounded FP16 encode/decode transfer runs.
    pub(in crate::renderer) legacy_blend_mode: u8,
    pub(in crate::renderer) legacy_vertex_bounds: super::legacy_blend::VertexBoundsCache,
    /// Frame-latched with `legacy_blend_mode == 4`: the encoded draws target a
    /// UNORM view of the offscreen sRGB scene (or its MSAA) target instead of
    /// the swapchain image.
    pub(in crate::renderer) legacy_scene_alias: bool,
    /// Lazily built scissored MSAA resolve for legacy model draws:
    /// (scene format, samples, layout, pipeline).
    pub(in crate::renderer) legacy_scene_resolve:
        Option<(wgpu::TextureFormat, u32, wgpu::BindGroupLayout, wgpu::RenderPipeline)>,
    /// One lazy transfer allocation, retained across inactive frames. The
    /// active route and eligible draws, not cache residency, gate execution.
    pub(in crate::renderer) legacy_blend: Option<super::legacy_blend::LegacyModelBlend>,
    /// Its pipelines, shared with the world's transfer and kept across resizes.
    pub(in crate::renderer) legacy_blend_passes: Option<super::legacy_blend::TransferPasses>,
    /// Bounded banks: FP16 transfer, 8-bit transfer, and direct UNORM alias.
    /// Cleared together only on a real model pipeline configuration rebuild.
    pub(in crate::renderer) legacy_blend_pipelines: [LegacyBlendPipelineBank; 3],
    pub(in crate::renderer) rt_raw_color_buffer: Option<wgpu::Buffer>,
    pub(in crate::renderer) scratch_raw_colors: Vec<[f32; 4]>,
    pub(in crate::renderer) texture_layout: wgpu::BindGroupLayout,
    pub(in crate::renderer) camera_layout: wgpu::BindGroupLayout,
    pub(in crate::renderer) entity_lighting_buffer: wgpu::Buffer,
    /// The current BSP map's Bevy ambient-cube volume; rebound only on map
    /// changes, never uploaded or reconstructed during a render frame.
    pub(in crate::renderer) irradiance_volume_view: wgpu::TextureView,
    pub(in crate::renderer) irradiance_volume_info_buffer: wgpu::Buffer,
    pub(in crate::renderer) indirect_probe_view: wgpu::TextureView,
    pub(in crate::renderer) indirect_probe_info: wgpu::Buffer,
    pub(in crate::renderer) _irradiance_fallback_texture: wgpu::Texture,
    pub(in crate::renderer) irradiance_fallback_view: wgpu::TextureView,
    pub(in crate::renderer) irradiance_fallback_info_buffer: wgpu::Buffer,
    pub(in crate::renderer) fallback_white_view: wgpu::TextureView,
    pub(in crate::renderer) celestial_shadow_view: wgpu::TextureView,
    pub(in crate::renderer) celestial_shadow_sampler: wgpu::Sampler,
    pub(in crate::renderer) celestial_shadow_uniform: wgpu::Buffer,
    pub(in crate::renderer) tidewater_receiver: crate::renderer::lighting::shadow_resources::TidewaterReceiverBinding,
    pub(in crate::renderer) water_caustics: crate::renderer::lighting::water_caustics::WaterCausticsBinding,
    /// Group 4 for every lit model pass: slots 4..=30, the shared per-frame
    /// lighting resources. Rebuilt only by `rebind_model_lighting`.
    pub(in crate::renderer) lighting_layout: wgpu::BindGroupLayout,
    pub(in crate::renderer) lighting_bind_group: wgpu::BindGroup,
    pub(in crate::renderer) entity_ambient_lighting: EntityAmbientLightingMode,
    /// Set by the renderer each frame before `prepare`; None keeps the stock
    /// lightgrid sample untouched.
    pub(in crate::renderer) entity_sun_relight: Option<EntitySunRelight>,
    /// Relighting is on: entity light multiplies in linear space, as relit
    /// vertex-lit map props do, instead of rd-vanilla's byte product.
    pub(in crate::renderer) classic_light_linear: bool,
    /// `r_snowWeatherLight` while the snow ground is active, set with
    /// `entity_sun_relight`; None leaves classic entity light untouched.
    pub(in crate::renderer) entity_weather_light: Option<EntityWeatherLight>,
    /// The light volume holds the weather light (model_light_probes.rs): the shader must not add it.
    pub(in crate::renderer) weather_in_volume: bool,
    /// `r_ponlaiMapGrade`, set by `sync_entity_map_grade`.
    pub(in crate::renderer) entity_map_grade: Option<EntityMapGrade>,
    /// Runtime dynamic lights folded into classic entity lighting, set by the
    /// renderer each frame before `prepare`. Empty while dynamic lights are off.
    pub(in crate::renderer) entity_dlights: Vec<EntityDlight>,
    /// First `entity_dlights` entry the classic fold takes. In Forward+ the runtime
    /// lights ahead of it are lit per pixel by `studio_light_color` instead (the
    /// capsule shadows still read the whole list); 0 otherwise.
    pub(in crate::renderer) entity_dlights_fold_start: usize,
    pub(in crate::renderer) studio_lights: Vec<crate::renderer::TransientLight>,
    pub(in crate::renderer) studio_environment: Option<crate::renderer::StudioSceneLighting>,
    /// The RT model receivers light this frame's RT-prepared models per pixel,
    /// so `prepare_rt_skinned` leaves `entity_dlights` out rather than add them twice.
    pub(in crate::renderer) entity_dlights_rt_per_pixel: bool,
    pub(in crate::renderer) model_brightness: f32,
    pub(in crate::renderer) micro_shadows: f32,
    pub(in crate::renderer) entity_legacy_fog: EntityLegacyFog,
    pub(in crate::renderer) entity_weather: EntityWeather,
    pub(in crate::renderer) entity_water: Arc<std::collections::HashMap<u16, crate::water_wetness::WaterProfile>>,
    /// `sky_world` holds GPU-written values (possibly from an earlier frame).
    pub(in crate::renderer) sky_world_live: bool,
    /// This frame's Blue Water pass refreshed `sky_world`.
    pub(in crate::renderer) sky_world_refreshed: bool,
    /// Whether the colour pipelines were built with ENABLE_LEGACY_FOG.
    pub(in crate::renderer) legacy_fog_compiled: bool,
    /// ENABLE_MODEL_WET in the model pipelines (see `set_model_wet`).
    pub(in crate::renderer) model_wet_compiled: bool,
    /// Slim layout: camera + material only. For pipelines that never read model
    /// lighting (depth prepasses, entity shadows, FX sprites/ropes, glass masks).
    pub(in crate::renderer) pipeline_layout: wgpu::PipelineLayout,
    /// Camera, material and group 4 lighting: the lit MD3 pipelines.
    pub(in crate::renderer) lit_pipeline_layout: wgpu::PipelineLayout,
    /// Group 2 = shared opaque-scene snapshot, group 4 = lighting; Glass only.
    pub(in crate::renderer) glass_pipeline_layout: wgpu::PipelineLayout,
    /// Group 3 = shared opaque-scene snapshot, group 4 = lighting; Glass only.
    pub(in crate::renderer) glass_skin_pipeline_layout: wgpu::PipelineLayout,
    pub(in crate::renderer) shader: wgpu::ShaderModule,
    pub(in crate::renderer) wireframe_pipeline: Option<wgpu::RenderPipeline>,
    /// Installed model pipelines waiting for a replacement (see `respecialize_pipelines`).
    pub(in crate::renderer) stale_pipelines: StaleModelPipelines,
    /// Lazy per-alpha-mode pipelines; built only for modes with draws.
    pub(in crate::renderer) model_pipelines:
        [Option<wgpu::RenderPipeline>; DynamicModelAlphaMode::COUNT],
    pub(in crate::renderer) model_vertices: [Option<super::native::VertexStage>; DynamicModelAlphaMode::COUNT],
    pub(in crate::renderer) skin_vertices: [Option<super::native::VertexStage>; DynamicModelAlphaMode::COUNT],
    pub(in crate::renderer) skin_source_vertices: [Option<super::native::VertexStage>; DynamicModelAlphaMode::COUNT],
    /// Single-sample scene-view pipelines for TaystJK-style mirror portals.
    pub(in crate::renderer) planar_model_pipelines:
        [Option<wgpu::RenderPipeline>; DynamicModelAlphaMode::COUNT],
    pub(in crate::renderer) planar_skin_pipelines:
        [Option<wgpu::RenderPipeline>; DynamicModelAlphaMode::COUNT],
    pub(in crate::renderer) planar_skin_source_pipelines:
        [Option<wgpu::RenderPipeline>; DynamicModelAlphaMode::COUNT],
    /// Ordinary front face used only for targeted remote camera portals.
    pub(in crate::renderer) camera_portal_model_pipelines:
        [Option<wgpu::RenderPipeline>; DynamicModelAlphaMode::COUNT],
    pub(in crate::renderer) camera_portal_skin_pipelines:
        [Option<wgpu::RenderPipeline>; DynamicModelAlphaMode::COUNT],
    pub(in crate::renderer) camera_portal_skin_source_pipelines:
        [Option<wgpu::RenderPipeline>; DynamicModelAlphaMode::COUNT],
    /// Mirror-view FX PSOs (single-sample, lazy); saber core and glow are FX.
    pub(in crate::renderer) planar_fx_sprite_pipelines:
        [Option<wgpu::RenderPipeline>; DynamicModelAlphaMode::COUNT],
    pub(in crate::renderer) planar_fx_rope_pipeline: Option<wgpu::RenderPipeline>,
    pub(in crate::renderer) planar_model_format: Option<wgpu::TextureFormat>,
    /// Capture variants keep material coverage separate from additive light.
    pub(in crate::renderer) studio_capture_pipelines:
        [Option<wgpu::RenderPipeline>; DynamicModelAlphaMode::COUNT],
    /// Lazy authored-glow replay variants. They preserve each stage's normal
    /// blend/depth/material behavior but force the OpenJK glow-pass black fog.
    pub(in crate::renderer) model_glow_pipelines:
        [Option<wgpu::RenderPipeline>; DynamicModelAlphaMode::COUNT],
    /// Bit per `DynamicModelAlphaMode::index` with a prepared MD3 draw this frame.
    pub(in crate::renderer) model_alpha_mask: u32,
    pub(in crate::renderer) fx_sprite_shader: Option<wgpu::ShaderModule>,
    /// Modern saber blades, by `SaberPipeline`; compiled for the first lit blade.
    pub(in crate::renderer) fx_saber_pipelines: [Option<wgpu::RenderPipeline>; 4],
    pub(in crate::renderer) fx_rope_shader: Option<wgpu::ShaderModule>,
    pub(in crate::renderer) fx_rope_pipeline: Option<wgpu::RenderPipeline>,
    pub(in crate::renderer) fx_rope_wireframe_pipeline: Option<wgpu::RenderPipeline>,
    pub(in crate::renderer) fx_sprite_surface_format: wgpu::TextureFormat,
    pub(in crate::renderer) fx_sprite_samples: u32,
    pub(in crate::renderer) fx_sprite_wireframe_pipeline: Option<wgpu::RenderPipeline>,
    pub(in crate::renderer) fx_sprite_opaque_pipeline: Option<wgpu::RenderPipeline>,
    pub(in crate::renderer) fx_sprite_mask_pipeline: Option<wgpu::RenderPipeline>,
    pub(in crate::renderer) fx_sprite_blend_pipeline: Option<wgpu::RenderPipeline>,
    pub(in crate::renderer) fx_sprite_mask_blend_pipeline: Option<wgpu::RenderPipeline>,
    pub(in crate::renderer) fx_sprite_additive_one_pipeline: Option<wgpu::RenderPipeline>,
    pub(in crate::renderer) fx_sprite_additive_pipeline: Option<wgpu::RenderPipeline>,
    pub(in crate::renderer) fx_sprite_blend_unlit_pipeline: Option<wgpu::RenderPipeline>,
    pub(in crate::renderer) fx_sprite_modulate_pipeline: Option<wgpu::RenderPipeline>,
    pub(in crate::renderer) fx_sprite_dst_color_add_pipeline: Option<wgpu::RenderPipeline>,
    pub(in crate::renderer) fx_sprite_modulate2x_pipeline: Option<wgpu::RenderPipeline>,
    pub(in crate::renderer) fx_sprite_darken_pipeline: Option<wgpu::RenderPipeline>,
    pub(in crate::renderer) fx_sprite_screen_pipeline: Option<wgpu::RenderPipeline>,
    pub(in crate::renderer) fx_sprite_glow_pipelines:
        [Option<wgpu::RenderPipeline>; DynamicModelAlphaMode::COUNT],
    pub(in crate::renderer) fx_zero_alpha_discard: bool,
    pub(in crate::renderer) skin_layout: wgpu::BindGroupLayout,
    pub(in crate::renderer) skin_pipeline_layout: wgpu::PipelineLayout,
    /// Camera, material, skin and group 4 lighting: the lit Ghoul2 pipelines.
    pub(in crate::renderer) lit_skin_pipeline_layout: wgpu::PipelineLayout,
    pub(in crate::renderer) skin_shader: wgpu::ShaderModule,
    pub(in crate::renderer) skin_gore_gpu: Option<super::skin_gore::SkinGoreGpu>,
    pub(in crate::renderer) skin_wireframe_pipeline: Option<wgpu::RenderPipeline>,
    pub(in crate::renderer) skin_pipelines:
        [Option<wgpu::RenderPipeline>; DynamicModelAlphaMode::COUNT],
    pub(in crate::renderer) skin_glow_pipelines:
        [Option<wgpu::RenderPipeline>; DynamicModelAlphaMode::COUNT],
    /// `ENABLE_SOURCE_MATERIAL` variants of the two lit colour pipelines; see
    /// `ghoul2_skin.wgsl`. Only Opaque/Mask are ever compiled, and only once a
    /// Source 1 character is actually on screen, so a stock session never pays
    /// for them.
    pub(in crate::renderer) skin_source_pipelines:
        [Option<wgpu::RenderPipeline>; DynamicModelAlphaMode::COUNT],
    /// Bit per `DynamicModelAlphaMode::index` with a prepared Ghoul2 draw this frame.
    pub(in crate::renderer) skin_alpha_mask: u32,
    /// Subset of `skin_alpha_mask` whose draws carry a Source 1 VMT material.
    /// Zero in a stock session, which keeps the draw loop byte-identical.
    pub(in crate::renderer) skin_source_mask: u32,
    // Depth-writing entities in the single-sample scene depth prepass. These
    // target the fixed prepass formats, so they never depend on MSAA/HDR.
    pub(in crate::renderer) prepass_pipeline: wgpu::RenderPipeline,
    pub(in crate::renderer) prepass_mask_pipeline: wgpu::RenderPipeline,
    pub(in crate::renderer) skin_prepass_pipeline: wgpu::RenderPipeline,
    pub(in crate::renderer) skin_prepass_mask_pipeline: wgpu::RenderPipeline,
    pub(in crate::renderer) rain_prepass_pipeline: wgpu::RenderPipeline,
    pub(in crate::renderer) rain_prepass_mask_pipeline: wgpu::RenderPipeline,
    pub(in crate::renderer) skin_rain_prepass_pipeline: wgpu::RenderPipeline,
    pub(in crate::renderer) skin_rain_prepass_mask_pipeline: wgpu::RenderPipeline,
    /// Depth-only light-space variants for entity shadow casters, in the order
    /// [md3 opaque, md3 mask, skin opaque, skin mask]. Index 0 is forward-Z (Entity
    /// map and legacy CSM), 1 is reverse-Z (Bevy CSM). Each is built lazily the
    /// first time it draws, so modes that never need it never compile it.
    pub(in crate::renderer) entity_shadow_pipelines: [Option<[wgpu::RenderPipeline; 4]>; 3],
    pub(in crate::renderer) repeat_sampler: wgpu::Sampler,
    pub(in crate::renderer) clamp_sampler: wgpu::Sampler,
    /// 1x1 linear (128, 128, 255): tangent space's own +Z. Bound as the normal
    /// map wherever a surface has none, so the bind group always satisfies the
    /// layout and the perturbed normal collapses to the geometric one.
    pub(in crate::renderer) flat_normal: GpuImage,
    /// Bound where a material has no `_rmo`: rough, not metal, unoccluded.
    pub(in crate::renderer) default_rmo: GpuImage,
    /// `r_aoDebug 3` for models (models/ao_debug.rs).
    pub(in crate::renderer) ao_debug: Option<super::ao_debug::ModelAoDebug>,
    pub(in crate::renderer) fallback_bind_group: wgpu::BindGroup,
    pub(in crate::renderer) textures: super::slots::SlotMap<DynamicGpuTexture>,
    pub(in crate::renderer) vertex_buffer: wgpu::Buffer,
    pub(in crate::renderer) index_buffer: wgpu::Buffer,
    pub(in crate::renderer) vertex_capacity: u64,
    pub(in crate::renderer) index_capacity: u64,
    pub(in crate::renderer) draws: Vec<DynamicPreparedDraw>,
    pub(in crate::renderer) fx_sprite_instance_buffer: wgpu::Buffer,
    pub(in crate::renderer) fx_sprite_instance_capacity: u64,
    pub(in crate::renderer) fx_sprite_draws: Vec<FxGpuSpritePreparedDraw>,
    pub(in crate::renderer) fx_water_split: std::cell::Cell<FxWaterSplit>,
    /// Frame-local fast gate: ordinary FX uses its original single-pipeline loop.
    /// A rope or a saber blade is drawn, so the FX runs switch pipelines.
    pub(in crate::renderer) fx_shapes_mixed: bool,
    pub(in crate::renderer) lightning_gpu: Option<super::lightning_gpu::LightningGpu>,
    pub(in crate::renderer) lightning_gpu_attempted: bool,
    /// Allocated only after the first eligible resident particle is submitted.
    pub(in crate::renderer) resident_fx: Option<super::resident_fx::ResidentFxBackend>,
    pub(in crate::renderer) resident_fx_frame: Option<Arc<crate::renderer::FxGpuResidentFrame>>,
    pub(in crate::renderer) resident_fx_requested_modes: u16,
    pub(in crate::renderer) resident_fx_draws: Vec<super::resident_fx::PreparedResidentFxDraw>,
    pub(in crate::renderer) resident_fx_slots: Vec<u32>,
    pub(in crate::renderer) scratch_fx_sprite_instances: Vec<FxGpuSpriteInstance>,
    /// Floor-clipped blob-shadow mesh (local indices) for the frame's
    /// `FxGpuSprites::blob_shadow` surface, built by the renderer before `prepare`.
    pub(in crate::renderer) blob_mesh_vertices: Vec<DynamicModelVertex>,
    pub(in crate::renderer) blob_mesh_indices: Vec<u32>,
    pub(in crate::renderer) ground_marker_mesh_vertices: Vec<DynamicModelVertex>,
    pub(in crate::renderer) ground_marker_mesh_indices: Vec<u32>,
    pub(in crate::renderer) ghoul2_meshes: super::slots::SlotMap<Ghoul2GpuMesh>,
    pub(in crate::renderer) ghoul2_prepare_serial: u64,
    /// Frame shader time for `ModelDeform::seconds == None`; set before `prepare`.
    pub(in crate::renderer) deform_seconds: f32,
    pub(in crate::renderer) skin_bone_buffer: wgpu::Buffer,
    pub(in crate::renderer) skin_draw_buffer: wgpu::Buffer,
    pub(in crate::renderer) skin_bone_capacity: u64,
    pub(in crate::renderer) skin_draw_capacity: u64,
    pub(in crate::renderer) skin_bind_group: wgpu::BindGroup,
    /// Shared opaque-scene snapshot for the Glass model variants.
    pub(in crate::renderer) glass_bind_group: Option<wgpu::BindGroup>,
    pub(in crate::renderer) skin_draws: Vec<Ghoul2PreparedDraw>,
    /// Entity number for each entry in `skin_draw_buffer`, preserving identity even
    /// when Ghoul2 surfaces are instanced across multiple players.
    pub(in crate::renderer) skin_instance_entities: Vec<u16>,
    /// DLSS active: entity prepass writes motion vectors (see motion.rs).
    pub(in crate::renderer) object_motion: bool,
    /// r_motionBlur active: skinned models write motion vectors the blur can
    /// tell from the world's (motion.rs).
    pub(in crate::renderer) object_blur: bool,
    /// This frame starts a new motion sample; other frames repeat the last.
    pub(in crate::renderer) object_motion_advance: bool,
    pub(in crate::renderer) speed_smear: super::speed_smear::SpeedSmear,
    /// This frame's misc_model_static billboards (RenderSnapshot::static_impostors) and their instanced pass.
    pub(in crate::renderer) static_impostor_frame: Option<Arc<crate::renderer::StaticImpostorFrame>>,
    pub(in crate::renderer) static_impostors: Option<super::static_impostors::StaticImpostorPass>,
    /// This frame's resident misc_model_static props (RenderSnapshot::static_props) and their buffer region.
    pub(in crate::renderer) static_prop_frame: Option<Arc<crate::renderer::StaticPropFrame>>,
    pub(in crate::renderer) static_props: super::static_props::StaticPropBuffer,
    pub(in crate::renderer) motion: super::motion::ObjectMotion,
    pub(in crate::renderer) motion_layout: wgpu::BindGroupLayout,
    pub(in crate::renderer) skin_motion_pipeline_layout: wgpu::PipelineLayout,
    pub(in crate::renderer) ghoul2_batch_draws: Ghoul2BatchMode,
    pub(in crate::renderer) model_state_cache: bool,
    pub(in crate::renderer) dynamic_batch_draws: bool,
    pub(in crate::renderer) model_prepare_threads: u32,
    pub(in crate::renderer) cpu_pack_pool: Option<rayon::ThreadPool>,
    pub(in crate::renderer) scratch_cpu_pack_jobs: Vec<super::prepare::CpuPackJob>,
    pub(in crate::renderer) model_render_bundles: bool,
    pub(in crate::renderer) igpu_ab_mode: u8,
    pub(in crate::renderer) model_bundles: super::bundles::ModelBundles,
    pub(in crate::renderer) perf_bundles: super::bundles::BundlePerf,
    pub(in crate::renderer) md3_geometry_cache: bool,
    pub(in crate::renderer) md3_stream_cache: super::md3_cache::Md3StreamCache,
    pub(in crate::renderer) model_index_upload_cache: bool,
    pub(in crate::renderer) index_upload_cache: super::prepare::IndexUploadCache,
    pub(in crate::renderer) ghoul2_batch_key_cache: bool,
    pub(in crate::renderer) next_texture_binding_id: u64,
    pub(in crate::renderer) next_ghoul2_group_id: u64,
    pub(in crate::renderer) capture_prepare: bool,
    pub(in crate::renderer) perf_prepare: super::prepare::PreparePerf,
    pub(in crate::renderer) perf_phase_calls: std::cell::Cell<super::submission::ModelPhaseCalls>,
    pub(in crate::renderer) perf_phase_cpu_ms: std::cell::Cell<f64>,
    /// Entity hidden only when drawing the secondary first-person spectator view.
    /// `prepare` keeps this entity out of cross-entity Ghoul2 instance batches so
    /// the companion draw can reject it without changing the primary draw list.
    pub(in crate::renderer) companion_excluded_entity: Option<u16>,
    pub(in crate::renderer) ghoul2_input_instances: u32,
    pub(in crate::renderer) ghoul2_encoded_draws: u32,
    // Reused frame scratch storage. Dynamic model preparation runs every frame;
    // retaining these allocations avoids allocator churn in many-entity scenes.
    pub(in crate::renderer) scratch_vertices: Vec<DynamicModelVertex>,
    pub(in crate::renderer) scratch_indices: Vec<u32>,
    pub(in crate::renderer) scratch_bones: Vec<Ghoul2GpuBone>,
    pub(in crate::renderer) scratch_draw_data: Vec<Ghoul2GpuDrawUniform>,
    pub(in crate::renderer) scratch_bone_offsets: super::texture_keys::FastMap<usize, u32>,
    pub(in crate::renderer) scratch_skin_pending: Vec<Ghoul2PendingDraw>,
    /// Draw records by `Ghoul2PendingDraw::sequence`, packed in place. Keeps its
    /// longest length; only this frame's first `skin_pending.len()` are valid.
    pub(in crate::renderer) scratch_skin_uniforms: Vec<Ghoul2GpuDrawUniform>,
    /// Reuse adaptive group counts across frames (no per-frame hashmap allocation).
    pub(in crate::renderer) scratch_batch_counts: HashMap<(u64, u32), u32>,
    /// Linear-time cached-group path; these retain allocations across frames.
    pub(in crate::renderer) scratch_group_lookup: super::texture_keys::FastMap<(u64, u32), usize>,
    pub(in crate::renderer) scratch_frame_groups: Vec<super::prepare::Ghoul2FrameGroup>,
    pub(in crate::renderer) scratch_group_sort: Vec<usize>,
    pub(in crate::renderer) scratch_group_order: Vec<usize>,
    /// Lazily created only while RT Shadows is active. RT-off keeps the original
    /// Ghoul2 vertex-shader skinning path and never allocates/dispatches this.
    pub(in crate::renderer) rt_skinning: Option<Ghoul2RtSkinningResources>,
    /// GPU cloth (r_clothSolver 1) simulation state and per-frame dispatches.
    pub(in crate::renderer) cloth_gpu: super::cloth_gpu::ClothGpuRenderer,
    pub(in crate::renderer) rt_prepared: bool,
    /// Material image addresses -> key into `textures`, so a surface does not
    /// format and hash its texture key again every frame.
    pub(in crate::renderer) texture_keys: super::texture_keys::TextureKeyCache,
    /// r_frameAB 128: rebuild the texture keys every frame.
    pub(in crate::renderer) rebuild_texture_keys: bool,
    /// Latched `r_picmip` for the authored fishing fish maps.
    pub(in crate::renderer) fish_picmip: u32,
}
