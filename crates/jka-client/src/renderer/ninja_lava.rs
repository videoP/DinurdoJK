//! r_lavaPromotion: Fluid Ninja lava replaces authored `surfaceparm lava` sheets,
//! following the water-promotion convention. The upward-facing sheet of a lava
//! brush (all of its stages) is skipped in every colour pass and redrawn from a
//! subdivided copy with the private Fluid Ninja lava material
//! (`jka_ninja::lava_material_wgsl`, FNL 2 Lava_Sparse). The authored flat sheet
//! stays in the depth prepasses (AO, fog and Hi-Z inputs). Collision, contents
//! and lava damage are untouched. Off (the default) allocates nothing.
//!
//! The subdivided mesh is split into world-space chunks culled by frustum, PVS and
//! areamask; triangles the exposure mask proves to lie inside solid BSP leaves are not
//! tessellated (their flat authored sheet in the depth prepass is inside solid too).
pub(in crate::renderer) mod exposure;
pub(in crate::renderer) mod lights;
pub(in crate::renderer) mod lod;
pub(in crate::renderer) mod trail;
mod patch;
mod spurt;
pub(in crate::renderer) use patch::draw_fluid_patches;

use super::{aabb_intersects_clip_frustum, GpuVertex, Mat4, Renderer};
use crate::scene::DrawBatch;
use exposure::LavaExposure;
use std::ops::Range;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;
use wgpu::util::DeviceExt;

// Session-only A/B controls (0..1, f32 bits). Zero leaves the upstream material/solver untouched.
static SLIME_ENABLED: AtomicBool = AtomicBool::new(false);
static SLIME_ACTIVE: AtomicBool = AtomicBool::new(false);
static SLIME_BUBBLES: AtomicU32 = AtomicU32::new(0x3f80_0000); // 1.0
static SLIME_EMISSION: AtomicU32 = AtomicU32::new(0x3eb3_3333); // 0.35
pub(crate) fn slime_enabled() -> bool { SLIME_ENABLED.load(Ordering::Relaxed) }
pub(crate) fn set_slime_enabled(v: bool) { SLIME_ENABLED.store(v, Ordering::Relaxed); }
pub(crate) fn slime_bubbles() -> f32 { load_unit(&SLIME_BUBBLES) }
pub(crate) fn set_slime_bubbles(v: f32) { store_unit(&SLIME_BUBBLES, v); }
pub(crate) fn slime_emission() -> f32 { load_unit(&SLIME_EMISSION) }
pub(crate) fn set_slime_emission(v: f32) { store_unit(&SLIME_EMISSION, v); }
static SLIME_SOURCE_HINTS: AtomicBool = AtomicBool::new(true);
/// r_slimeColor (linear-ish material rgb, f32 bits). Default is a darker acid green;
/// the original first-pass colour was 0.48 0.92 0.035.
static SLIME_COLOR: [AtomicU32; 3] = [AtomicU32::new(0x3eae_147b), AtomicU32::new(0x3f28_f5c3), AtomicU32::new(0x3cf5_c28f)]; // 0.34 0.66 0.03
pub(crate) fn slime_source_hints() -> bool { SLIME_SOURCE_HINTS.load(Ordering::Relaxed) }
pub(crate) fn set_slime_source_hints(v: bool) { SLIME_SOURCE_HINTS.store(v, Ordering::Relaxed); }
pub(crate) fn slime_color() -> [f32; 3] { std::array::from_fn(|i| load_unit(&SLIME_COLOR[i])) }
pub(crate) fn set_slime_color(v: [f32; 3]) { for (slot, value) in SLIME_COLOR.iter().zip(v) { store_unit(slot, value); } }
pub(in crate::renderer) fn replaces_slime() -> bool { SLIME_ACTIVE.load(Ordering::Relaxed) }
fn active_slot(acid: bool) -> &'static AtomicBool { if acid { &SLIME_ACTIVE } else { &ACTIVE } }

static UPWELLING: AtomicU32 = AtomicU32::new(0);
static BUBBLES: AtomicU32 = AtomicU32::new(0x3f80_0000); // 1.0
static CRUST_FLOW: AtomicU32 = AtomicU32::new(0);
static CRUST_VISCOSITY: AtomicU32 = AtomicU32::new(0);
fn load_unit(slot: &AtomicU32) -> f32 { f32::from_bits(slot.load(Ordering::Relaxed)) }
fn store_unit(slot: &AtomicU32, value: f32) {
    slot.store(if value.is_finite() { value.clamp(0.0, 1.0).to_bits() } else { 0 }, Ordering::Relaxed);
}
pub(crate) fn upwelling() -> f32 { load_unit(&UPWELLING) }
pub(crate) fn set_upwelling(value: f32) { store_unit(&UPWELLING, value) }
pub(crate) fn bubbles() -> f32 { load_unit(&BUBBLES) }
pub(crate) fn set_bubbles(value: f32) { store_unit(&BUBBLES, value) }
pub(crate) use spurt::{enabled as spurt_enabled, set_enabled as set_spurt_enabled,
    debug_mode as spurt_debug_mode, set_debug_mode as set_spurt_debug_mode};
pub(crate) fn crust_flow() -> f32 { load_unit(&CRUST_FLOW) }
pub(crate) fn set_crust_flow(value: f32) { store_unit(&CRUST_FLOW, value) }
pub(crate) fn crust_viscosity() -> f32 { load_unit(&CRUST_VISCOSITY) }
pub(crate) fn set_crust_viscosity(value: f32) { store_unit(&CRUST_VISCOSITY, value) }

/// Lava: three ember-linked bubbles plus one upwelling. Acid: seven bubbles plus one upwelling.
pub(in crate::renderer) const BUBBLE_VENTS: usize = 3;
const LAVA_ACTIVITY_SLOTS: usize = BUBBLE_VENTS + 1;
const ACTIVITY_SLOTS: usize = 8; // 7 acid bubbles + 1 upwell; lava uses first four
/// Bubble lifetime at size 1; small bubbles are quicker, large ones slower.
const BUBBLE_LIFETIME: f64 = 2.0;
const UPWELL_LIFETIME: f64 = 5.0;
/// Idle seconds between events on one slot: (minimum, random extra).
const BUBBLE_IDLE: (f64, f64) = (4.0, 10.0);
const UPWELL_IDLE: (f64, f64) = (2.0, 5.0);
/// Bubble footprint radius at size 1, UE cm.
const BUBBLE_RADIUS_CM: f32 = 130.0;
/// Fire pop at a rupture: fuel seconds, then the field drains before it is released.
const BURST_FUEL_SECONDS: f64 = 0.7;
const BURST_TOTAL_SECONDS: f64 = 3.0;
/// Flame field body scale per unit bubble size.
const BURST_FLAME_SCALE: f32 = 1.0;
/// Ninja fire source IDs of the pops (low bits: bubble slot).
const LAVA_BURST_ID: u64 = 0x4C41_5641_0000_0000;
/// Normalized bubble age at rupture; the WGSL dome collapses over 0.55..0.68.
const BUBBLE_RUPTURE: f32 = 0.55;
const BUBBLE_COLLAPSED: f32 = 0.68;
/// Bubble dome peak, UE cm (WGSL `55.0 * grow * collapse`).
const BUBBLE_DOME_CM: f32 = 55.0;
/// Ember emission window after rupture, normalized age.
const BUBBLE_EMIT: f32 = 0.225;

#[derive(Clone, Copy, Default)]
struct ActivityEvent {
    /// Undisplaced authored surface, renderer space.
    anchor: glam::Vec3,
    start: f64,
    radius_cm: f32,
    /// Bubble size (amplitude, radius and lifetime scale); 1 for upwelling.
    scale: f32,
    duration: f64,
    live: bool,
    next: f64,
}

/// A Ninja fire pop at a bubble rupture (see `ninja_fire::LavaBurst`).
#[derive(Clone, Copy)]
struct FlameBurst {
    anchor: glam::Vec3,
    start: f64,
    scale: f32,
    radius_cm: f32,
    seed: u32,
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct ActivityGpu {
    /// UE cm xyz, radius cm.
    centre_radius: [f32; 4],
    /// Normalized age, intensity, kind (0 bubble, 1 upwell), unused.
    phase_strength: [f32; 4],
}

fn activity_random(rng: &mut u32) -> f32 {
    if *rng == 0 { *rng = 0x7f4a_7c15; }
    *rng ^= *rng << 13;
    *rng ^= *rng >> 17;
    *rng ^= *rng << 5;
    (*rng >> 8) as f32 / 16_777_216.0
}

/// Authored sheets are replaced only while the lava draw is ready this frame.
static ACTIVE: AtomicBool = AtomicBool::new(false);

pub(in crate::renderer) fn replaces_authored() -> bool {
    ACTIVE.load(Ordering::Relaxed)
}

/// Target triangle edge for the WPO mesh, map units (about 40 cm).
const CELL_UNITS: f32 = 16.0;
/// Whole-map triangle budget; larger lava areas get a coarser cell.
const MAX_TRIANGLES: f32 = 1_000_000.0;
const MAX_SUBDIVISION: u32 = 256;
/// World-space chunk edge for frustum/PVS culling of the subdivided mesh, map units.
const CHUNK_UNITS: f32 = 512.0;
/// Material WPO clamps each term to +-100 cm.
const WPO_MARGIN_UNITS: f32 = 200.0 / crate::ninja_fire_debug::CM_PER_MAP_UNIT;
/// NinjaLive_PawnTrail ExtentsXYZ 60 m (the material's SimUV window).
const PAWN_TRAIL_WINDOW_CM: f32 = 6000.0;

/// One promoted lava sheet in renderer space (Y up).
pub(in crate::renderer) struct LavaFace {
    triangles: Vec<[[f32; 3]; 3]>,
    min: [f32; 3],
    max: [f32; 3],
    /// Acid only: authored source hue (peak channel 1), or zero when the shader
    /// carries no usable colour cue. Consumed by r_slimeSourceHints.
    pub(in crate::renderer) hue: [f32; 3],
}

/// Most saturated colour cue among a surface's authored stages, as a hue with peak 1.
/// Multiplicative (DstColor/Zero source) shadow stages, lightmaps and environment
/// stages carry no body colour. Same stage colour as ocean promotion hints.
fn source_hue(source: &DrawBatch, vertices: &[GpuVertex], textures: &[crate::materials::TextureData]) -> Option<([f32; 3], f32)> {
    use crate::{materials::BlendFactor, scene::BlendMode};
    if source.texture_is_lightmap || matches!(source.tc_gen, jka_assets::shader::TcGen::Environment)
        || matches!(source.pipeline.blend, BlendMode::Custom(BlendFactor::DstColor | BlendFactor::Zero, _))
    {
        return None;
    }
    let color = crate::ocean::appearance::from_stage(source, vertices, textures).color;
    let rgb = [color[0], color[1], color[2]];
    if !rgb.iter().all(|c| c.is_finite()) { return None; }
    let peak = rgb.iter().copied().fold(0.0f32, f32::max);
    let low = rgb.iter().copied().fold(1.0f32, f32::min);
    let saturation = if peak > 0.02 { (peak - low) / peak } else { 0.0 };
    if saturation <= 0.08 { return None; }
    // Mean texels are washed out by highlights: deepen the hue a little.
    let boost = ((saturation * 1.35).min(1.0)) / saturation;
    let hue = rgb.map(|c| ((peak + (c - peak) * boost) / peak).clamp(0.0, 1.0));
    Some((hue, saturation * peak))
}

/// Upward-facing sheets of `surfaceparm lava` world surfaces, once per
/// surface (sibling stages share the key). Same face test as water promotion.
pub(in crate::renderer) fn collect_lava_faces(vertices: &[GpuVertex], sources: &[DrawBatch], acid: bool,
    textures: &[crate::materials::TextureData]) -> Arc<[LavaFace]> {
    use crate::ocean::surfaces::{is_upward_water_face, ocean_surface_key, water_surface_extent};
    let key = |source: &DrawBatch| {
        let (plane, minimum, maximum) = water_surface_extent(source, vertices);
        ocean_surface_key(plane, minimum, maximum, source.bsp_shader_index)
    };
    // Acid: best hue over every stage of each surface (siblings share the key).
    let mut hues = std::collections::BTreeMap::new();
    if acid {
        for source in sources.iter().filter(|source| fluid_matches(source, acid) && is_upward_water_face(source, vertices)) {
            if let Some((hue, score)) = source_hue(source, vertices, textures) {
                let best = hues.entry(key(source)).or_insert((hue, score));
                if score > best.1 { *best = (hue, score); }
            }
        }
    }
    let mut seen = std::collections::BTreeSet::new();
    sources.iter()
        .filter(|source| fluid_matches(source, acid) && is_upward_water_face(source, vertices))
        .filter_map(|source| { let k = key(source); seen.insert(k).then_some((source, k)) })
        .map(|(source, k)| {
            let slice = &vertices[source.vertices.start as usize..source.vertices.end as usize];
            let mut min = [f32::INFINITY; 3];
            let mut max = [f32::NEG_INFINITY; 3];
            for vertex in slice {
                for axis in 0..3 {
                    min[axis] = min[axis].min(vertex.position[axis]);
                    max[axis] = max[axis].max(vertex.position[axis]);
                }
            }
            let triangles = slice.chunks_exact(3).map(|t| [t[0].position, t[1].position, t[2].position]).collect();
            let hue = hues.get(&k).map_or([0.0; 3], |&(hue, _)| hue);
            LavaFace { triangles, min, max, hue }
        })
        .collect()
}

/// Lava ownership of one authored stage batch (upward sheet of a world lava surface).
fn fluid_matches(source: &DrawBatch, acid: bool) -> bool {
    // Exclusive after `resolve_exclusive_liquid`; keep slime priority here too.
    if acid { source.acid_slime } else { source.thermal_lava && !source.acid_slime }
}

pub(in crate::renderer) fn owns_batch(source: &DrawBatch, vertices: &[GpuVertex], inline: bool, acid: bool) -> bool {
    !inline && fluid_matches(source, acid) && crate::ocean::surfaces::is_upward_water_face(source, vertices)
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct LavaVertex {
    position: [f32; 3],
    normal: [f32; 3],
    /// Classic entity light grid at the vertex, 0..1 (OpenJK units / 255).
    ambient: [f32; 3],
    directed: [f32; 3],
    /// Unit direction toward the light, UE axes (BSP x, y, z).
    light_dir: [f32; 3],
    /// Acid source hue of the pool (zero: none). Unused by lava.
    tint: [f32; 3],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct LavaParams {
    time_origin: [f32; 4],
    /// x: pawn-trail window (cm); y: crust flow reduction; z: any activity event live; w: acid emission.
    window: [f32; 4],
    activity: [ActivityGpu; ACTIVITY_SLOTS],
    lod_times: [f32; 4],
    /// Acid: r_slimeColor rgb; w 1 when r_slimeSourceHints uses the pool's source hue.
    acid_color: [f32; 4],
}

/// One mesh chunk: index range, WPO-expanded bounds and the BSP leaves it touches.
struct LavaDraw {
    body: u32,
    indices: Range<u32>,
    min: [f32; 3],
    max: [f32; 3],
    /// `None`: unknown (no PVS data or traversal budget), always passes PVS.
    leaves: Option<Vec<(usize, Option<usize>)>>,
}

struct LavaMesh {
    faces: Arc<[LavaFace]>,
    exposure: Arc<LavaExposure>,
    vertex: wgpu::Buffer,
    index: wgpu::Buffer,
    draws: Vec<LavaDraw>,
    /// Chunks passing the main view's frustum/PVS this frame (set by `encode_ninja_lava`).
    visible: Vec<u32>,
    clipmaps: lod::Clipmaps,
    /// LavaSteam FVOL boxes, one per lava body.
    steam_boxes: Vec<SteamBox>,
}

/// One LavaSteam FVOL box in UE world centimetres, with the map light at its sheet.
#[derive(Clone, Copy)]
pub(in crate::renderer) struct SteamBox {
    pub(in crate::renderer) centre_cm: [f32; 3],
    pub(in crate::renderer) size_cm: [f32; 3],
    /// Mean light-grid ambient + directed over the body, 0..1.
    pub(in crate::renderer) light: [f32; 3],
    /// Exposure body (mask grid, ceiling-clipped bounds, PVS leaves).
    pub(in crate::renderer) body: usize,
}

struct LavaPipelines {
    /// World pass colour format, authored-glow (scene) format, sample count.
    target: (wgpu::TextureFormat, wgpu::TextureFormat, u32),
    surface: wgpu::RenderPipeline,
    /// Authored-glow source: same geometry and emissive, no depth write.
    glow: wgpu::RenderPipeline,
    /// r_showtris lava bit: x-ray lines in the world pass format, created on first use.
    wire: Option<wgpu::RenderPipeline>,
    wire_failed: bool,
}

struct LavaGpu {
    field: jka_ninja::LavaField,
    lod_cache: lod::DisplacementCache,
    _inputs: Vec<super::textures::GpuImage>,
    _flow: super::textures::GpuImage,
    _idle_sim: wgpu::Texture,
    uniform: wgpu::Buffer,
    /// Group 1 with the idle pawn-trail texel; `NinjaLavaState::trail` holds the live one.
    bind_group: wgpu::BindGroup,
    group_layout: wgpu::BindGroupLayout,
    tile_sampler: wgpu::Sampler,
    flow_sampler: wgpu::Sampler,
    sim_sampler: wgpu::Sampler,
    layout: wgpu::PipelineLayout,
    shader: wgpu::ShaderModule,
    pipelines: Option<LavaPipelines>,
    /// spawnlava / spawnslime surfaces; compiled while a patch of the kind exists.
    patch: Option<patch::PatchPipelines>,
    /// Their flow map and event-strength uniform (group 3).
    patch_resources: Option<patch::PatchResources>,
}

#[derive(Default)]
pub(in crate::renderer) struct NinjaLavaState {
    acid: bool,
    enabled: bool,
    failed: bool,
    /// A developer patch of this kind exists and the material is present this
    /// frame (independent of `enabled`, which only governs authored sheets).
    dynamic: bool,
    /// The patch pipelines failed; such patches draw as the water preview.
    patch_failed: bool,
    gpu: Option<LavaGpu>,
    mesh: Option<LavaMesh>,
    time: f64,
    activity: [ActivityEvent; ACTIVITY_SLOTS],
    activity_rng: u32,
    bubble_mode: bool,
    /// Fire pops, one per bubble slot, outliving their bubble while the flame drains.
    bursts: [Option<FlameBurst>; BUBBLE_VENTS],
    spurts: spurt::LavaSpurts,
    /// r_lavaLights area placement and tile level readback.
    lights: lights::LavaLights,
    /// r_lavaWake: NinjaLive_PawnTrail window.
    trail: trail::LavaTrail,
}

/// Field-only form of `Renderer::fluid_drawn_as_water`, for use while a pass
/// borrows other renderer fields.
pub(in crate::renderer) fn fluid_drawn_as_water(lava: &NinjaLavaState, slime: &NinjaLavaState,
    kind: crate::river_runtime::FluidKind) -> bool {
    use crate::river_runtime::FluidKind;
    match kind {
        FluidKind::Water => true,
        FluidKind::Lava => lava.failed || lava.patch_failed,
        FluidKind::Slime => slime.failed || slime.patch_failed,
    }
}

impl NinjaLavaState {
    /// The slime state's initial value: `acid` identifies which developer
    /// patches it draws, so it must be set before slime promotion is ever toggled.
    pub(in crate::renderer) fn slime() -> Self { Self { acid: true, ..Default::default() } }
    pub(in crate::renderer) fn is_acid(&self) -> bool { self.acid }
    /// A developer patch of this kind is drawn with the material this frame.
    pub(in crate::renderer) fn patches_wanted(&self) -> bool { self.dynamic }
    /// Bubble `index`'s ember anchor (above its collapsing dome) and whether it is in the
    /// post-rupture emission window. Same world anchor and phase as the displacement.
    pub(in crate::renderer) fn bubble_vent(&self, index: usize) -> Option<(glam::Vec3, bool)> {
        if !self.bubble_mode || index >= BUBBLE_VENTS { return None; }
        let event = self.activity[index];
        if !event.live { return None; }
        let phase = ((self.time - event.start) / event.duration) as f32;
        // At rupture the dome is still raised: start the sprites above its collapsing
        // surface, not inside the displaced lava mesh.
        let t = ((phase - BUBBLE_RUPTURE) / (BUBBLE_COLLAPSED - BUBBLE_RUPTURE)).clamp(0.0, 1.0);
        let collapse = 1.0 - t * t * (3.0 - 2.0 * t);
        let dome = if phase >= BUBBLE_RUPTURE {
            BUBBLE_DOME_CM * event.scale * bubbles() * collapse / crate::ninja_fire_debug::CM_PER_MAP_UNIT
        } else { 0.0 };
        let lift = super::ninja_fire::lava_embers::LIFT_UNITS + dome;
        Some((event.anchor + glam::Vec3::Y * lift,
            (BUBBLE_RUPTURE..BUBBLE_RUPTURE + BUBBLE_EMIT).contains(&phase)))
    }

    pub(in crate::renderer) fn bubble_mode(&self) -> bool { self.bubble_mode }

    /// Ninja fire pops for this frame: a fuel burst at the rupture, then fuel 0 while
    /// the field drains; released `BURST_TOTAL_SECONDS` after the rupture.
    fn fire_bursts(&self) -> [Option<super::ninja_fire::LavaBurst>; BUBBLE_VENTS] {
        std::array::from_fn(|index| self.bursts[index].map(|burst| super::ninja_fire::LavaBurst {
            id: LAVA_BURST_ID | index as u64,
            origin: burst.anchor,
            fuel: if self.time - burst.start < BURST_FUEL_SECONDS { 1.0 } else { 0.0 },
            scale: BURST_FLAME_SCALE * burst.scale,
            progress: ((self.time - burst.start) / BURST_FUEL_SECONDS).clamp(0.0, 1.0) as f32,
            radius_cm: burst.radius_cm,
            seed: burst.seed,
        }))
    }

    /// Advances the bubble/upwelling events and packs the live ones for the shader.
    /// New events land on open lava (exposure mask) ahead of the camera, like ember vents.
    fn update_activity(&mut self, camera: glam::Vec3, forward: glam::Vec3, view_proj: Mat4) -> [ActivityGpu; ACTIVITY_SLOTS] {
        use bytemuck::Zeroable;
        let mut output = [ActivityGpu::zeroed(); ACTIVITY_SLOTS];
        let acid = self.acid;
        let bubble_strength = if acid { slime_bubbles() } else { bubbles() };
        let upwell_strength = if acid { bubble_strength * 0.35 } else { upwelling() };
        let count = if acid { ACTIVITY_SLOTS } else { LAVA_ACTIVITY_SLOTS };
        let bubble_count = count - 1;
        if !self.bubble_mode && bubble_strength > 0.0 {
            // Stagger the first bubbles.
            for (index, event) in self.activity[..bubble_count].iter_mut().enumerate() {
                event.next = self.time + index as f64 * if acid { 0.13 } else { 1.4 };
            }
        }
        self.bubble_mode = bubble_strength > 0.0;
        for burst in &mut self.bursts {
            if burst.is_some_and(|b| self.time - b.start >= BURST_TOTAL_SECONDS || bubble_strength == 0.0) {
                *burst = None;
            }
        }
        if bubble_strength == 0.0 && upwell_strength == 0.0 {
            self.activity = Default::default();
            return output;
        }
        // Copies: `pick_vent` borrows the whole state.
        let mut activity = self.activity;
        let mut rng = self.activity_rng;
        for (index, event) in activity[..count].iter_mut().enumerate() {
            let is_upwell = index == bubble_count;
            let strength = if is_upwell { upwell_strength } else { bubble_strength };
            if strength <= 0.0 { *event = ActivityEvent::default(); continue; }
            if !acid && event.live && !is_upwell && self.bursts[index].is_none() {
                // The rupture lights a fire pop that outlives the bubble while it drains.
                let rupture = event.start + event.duration * f64::from(BUBBLE_RUPTURE);
                if self.time >= rupture && self.time < rupture + BURST_FUEL_SECONDS {
                    self.bursts[index] = Some(FlameBurst {
                        anchor: event.anchor, start: rupture, scale: event.scale, radius_cm: event.radius_cm,
                        seed: (activity_random(&mut rng) * 16_777_216.0) as u32,
                    });
                    log::debug!("[NINJA LAVA] bubble {index} fire pop at {:?} (size {:.2})",
                        event.anchor.to_array(), event.scale);
                }
            }
            if event.live && self.time >= event.start + event.duration {
                event.live = false;
                let (idle, extra) = if acid { if is_upwell { (0.5, 1.5) } else { (0.12, 0.55) } } else if is_upwell { UPWELL_IDLE } else { BUBBLE_IDLE };
                event.next = self.time + idle + f64::from(activity_random(&mut rng)) * extra;
            }
            if !event.live && self.time >= event.next {
                match super::ninja_fire::lava_embers::pick_vent(self, camera, forward, view_proj, false, 0.0, &mut rng) {
                    Some(anchor) => {
                        let r = activity_random(&mut rng);
                        // Mostly small bubbles with an occasional large one (0.45..1.55).
                        let scale = if is_upwell { 1.0 } else { 0.45 + 1.1 * r * r };
                        *event = ActivityEvent {
                            anchor, start: self.time,
                            radius_cm: if acid { if is_upwell { 180.0 + 90.0 * r } else { 90.0 * scale } } else if is_upwell { 240.0 + 120.0 * r } else { BUBBLE_RADIUS_CM * scale },
                            scale,
                            duration: if acid { if is_upwell { 2.4 } else { 0.85 * f64::from(0.7 + 0.45 * scale) } } else if is_upwell { UPWELL_LIFETIME } else { BUBBLE_LIFETIME * f64::from(0.7 + 0.45 * scale) },
                            live: true, next: 0.0,
                        };
                    }
                    None => event.next = self.time + 1.0,
                }
            }
            if event.live {
                let cm = crate::ninja_fire_debug::CM_PER_MAP_UNIT;
                let [x, y, z] = crate::scene::jka_position(event.anchor.to_array());
                output[index] = ActivityGpu {
                    centre_radius: [x * cm, y * cm, z * cm, event.radius_cm],
                    phase_strength: [((self.time - event.start) / event.duration) as f32, strength,
                        if is_upwell { 1.0 } else { 0.0 }, event.scale],
                };
            }
        }
        self.activity = activity;
        self.activity_rng = rng;
        output
    }

    pub(in crate::renderer) fn steam_boxes(&self) -> &[SteamBox] {
        self.mesh.as_ref().map_or(&[], |mesh| &mesh.steam_boxes)
    }

    pub(in crate::renderer) fn exposure(&self) -> Option<&Arc<LavaExposure>> {
        self.mesh.as_ref().map(|mesh| &mesh.exposure)
    }

    pub(in crate::renderer) fn haze_material(&self) -> Option<(&wgpu::BindGroupLayout, &wgpu::BindGroup)> {
        self.gpu.as_ref().map(|gpu| (&gpu.group_layout, &gpu.bind_group))
    }

    /// Authored lava height under renderer (x, z) where the exposure mask keeps steam in
    /// every cell around it with at least `clearance` map units of air (the steam's rule);
    /// `None` off the lava, near any cap or solid, or without mask data.
    pub(in crate::renderer) fn open_lava_height(&self, x: f32, z: f32, clearance: f32) -> Option<f32> {
        let mesh = self.mesh.as_ref()?;
        for (index, face) in mesh.faces.iter().enumerate() {
            if x < face.min[0] || x > face.max[0] || z < face.min[2] || z > face.max[2] {
                continue;
            }
            let Some(height) = face.triangles.iter().find_map(|t| exposure::vertical_hit(t, x, z)) else { continue; };
            let open = mesh.exposure.body_of_face.get(index).is_some_and(|&b| {
                let cell = mesh.exposure.bodies.get(b as usize).map_or(0.0, |body| body.grid.cell);
                mesh.exposure.open_around(b as usize, x, z, cell, clearance)
            });
            return open.then_some(height);
        }
        None
    }

    /// Drawn lava sheet height under renderer (x, z), unless the exposure mask proves the
    /// spot solid (the mesh omits those cells). Low ceilings are allowed: capped lava is drawn.
    fn lava_height_at(&self, x: f32, z: f32) -> Option<f32> {
        let mesh = self.mesh.as_ref()?;
        for (index, face) in mesh.faces.iter().enumerate() {
            if x < face.min[0] || x > face.max[0] || z < face.min[2] || z > face.max[2] {
                continue;
            }
            let Some(height) = face.triangles.iter().find_map(|t| exposure::vertical_hit(t, x, z)) else { continue; };
            let solid = mesh.exposure.body_of_face.get(index)
                .is_some_and(|&b| mesh.exposure.solid_around(b as usize, x, z, 0.0));
            if !solid { return Some(height); }
        }
        None
    }

    /// Whether a square window (JKA cm, x/y) overlaps any lava sheet's bounds.
    fn window_over_lava(&self, centre_cm: [f32; 2], half_cm: f32) -> bool {
        let cm = crate::ninja_fire_debug::CM_PER_MAP_UNIT;
        // Renderer (x, z) -> JKA (x, -z).
        self.mesh.as_ref().is_some_and(|mesh| mesh.faces.iter().any(|f| {
            f.max[0] * cm >= centre_cm[0] - half_cm && f.min[0] * cm <= centre_cm[0] + half_cm
                && -f.min[2] * cm >= centre_cm[1] - half_cm && -f.max[2] * cm <= centre_cm[1] + half_cm
        }))
    }

    pub(in crate::renderer) fn tile_view(&self) -> Option<&wgpu::TextureView> {
        self.gpu.as_ref().map(|gpu| gpu.field.tile_view())
    }

    pub(in crate::renderer) fn time(&self) -> f32 {
        (self.time % 4096.0) as f32
    }

    fn ready(&self) -> Option<(&LavaGpu, &LavaPipelines, &LavaMesh)> {
        let gpu = self.gpu.as_ref()?;
        Some((gpu, gpu.pipelines.as_ref()?, self.mesh.as_ref().filter(|mesh| !mesh.draws.is_empty())?))
    }
}

impl Renderer {
    pub(in crate::renderer) fn set_lava_promotion(&mut self, enabled: bool) {
        if self.ninja_lava.enabled == enabled {
            return;
        }
        // Off releases everything; a later on retries a failed setup.
        self.ninja_lava = NinjaLavaState { enabled, ..Default::default() };
        // The ember pools follow lava: off releases them too (and resets bubble vents).
        self.ninja_lava_embers = Default::default();
        self.ninja_fire.set_lava_bursts(&[], false);
        self.ninja_fire.set_lava_resident(false);
        ACTIVE.store(false, Ordering::Relaxed);
    }

    /// A spawnlava / spawnslime patch whose Ninja material or patch pipelines are
    /// unavailable keeps the water presentation as a labelled hydraulic preview.
    pub(in crate::renderer) fn fluid_drawn_as_water(&self, kind: crate::river_runtime::FluidKind) -> bool {
        fluid_drawn_as_water(&self.ninja_lava, &self.ninja_slime, kind)
    }

    /// Whether the material for `acid` is stepped this frame for patches.
    pub(in crate::renderer) fn fluid_patches_wanted(&self, acid: bool) -> bool {
        if acid { self.ninja_slime.dynamic } else { self.ninja_lava.dynamic }
    }

    /// Per frame, before the world passes: creates the lava resources and the
    /// sheet mesh when wanted. ACTIVE is decided by `encode_ninja_lava`.
    /// Returns whether authored sheets are wanted; `fluid_patches_wanted`
    /// reports developer patches of the kind, which never claim authored faces.
    pub(in crate::renderer) fn prepare_ninja_lava(&mut self, draw_world: bool, acid: bool) -> bool {
        let source = self.world.as_ref().map(|world| if acid {
            (Arc::clone(&world.slime_faces), Arc::clone(&world.slime_exposure))
        } else { (Arc::clone(&world.lava_faces), Arc::clone(&world.lava_exposure)) });
        let has_faces = source.as_ref().is_some_and(|(faces, _)| !faces.is_empty());
        // spawnlava / spawnslime request the material regardless of the authored
        // replacement switch, without changing it or claiming authored faces.
        let kind = patch::kind_of(acid);
        let patches = self.live_rivers.iter().any(|river| river.kind() == kind);
        // Toggling acid releases (or resets) its state; a later on retries a failed setup.
        // Do not retain the large acid tile/mesh across a map with no slime either.
        if acid && (self.ninja_slime.enabled != slime_enabled()
            || (self.ninja_slime.gpu.is_some() && !has_faces && !patches))
        {
            self.ninja_slime = NinjaLavaState { acid: true, enabled: slime_enabled(), ..Default::default() };
        }
        // Likewise release a lava material held only for patches that are gone.
        if !acid && self.ninja_lava.gpu.is_some() && !has_faces && !patches {
            self.ninja_lava = NinjaLavaState { enabled: self.ninja_lava.enabled, ..Default::default() };
            self.ninja_lava_embers.reset_vents();
        }
        let state = if acid { &self.ninja_slime } else { &self.ninja_lava };
        let wanted = state.enabled && draw_world && !state.failed && has_faces;
        let dynamic = patches && draw_world && !state.failed && !state.patch_failed;
        if !wanted && !dynamic {
            let state = if acid { &mut self.ninja_slime } else { &mut self.ninja_lava };
            state.dynamic = false;
            if !acid {
                self.ninja_fire.set_lava_bursts(&[], false);
                self.ninja_fire.set_lava_resident(false);
            }
            active_slot(acid).store(false, Ordering::Relaxed);
            return false;
        }
        if state.gpu.is_none() {
            let result = self.create_ninja_lava(acid);
            let state = if acid { &mut self.ninja_slime } else { &mut self.ninja_lava };
            match result {
                Ok(gpu) => state.gpu = Some(gpu),
                Err(error) => {
                    state.dynamic = false;
                    if dynamic {
                        eprintln!("[NINJA FLUID] {}: {} material unavailable ({error}); drawing the water hydraulic preview instead",
                            kind.command(), kind.label());
                    }
                    if !acid {
                        self.ninja_fire.set_lava_bursts(&[], false);
                        self.ninja_fire.set_lava_resident(false);
                    }
                    return fail_fluid(state, "Promotion unavailable", &error);
                }
            }
        }
        let state = if acid { &mut self.ninja_slime } else { &mut self.ninja_lava };
        state.dynamic = dynamic;
        if !wanted {
            // Patches only: no authored sheet, so no mesh, events, vents or claim.
            if state.mesh.take().is_some() {
                state.activity = Default::default();
                state.bubble_mode = false;
                state.bursts = Default::default();
                state.spurts = Default::default();
                state.lights = Default::default();
                if !acid { self.ninja_lava_embers.reset_vents(); }
            }
            if !acid {
                self.ninja_fire.set_lava_bursts(&[], false);
                self.ninja_fire.set_lava_resident(false);
            }
            active_slot(acid).store(false, Ordering::Relaxed);
            return false;
        }
        let (faces, exposure) = source.expect("wanted implies a world");
        if state.mesh.as_ref().is_none_or(|mesh| !Arc::ptr_eq(&mesh.faces, &faces)) {
            let world = self.world.as_ref();
            let grid = world.and_then(|world| world.entity_light_grid.as_ref());
            let visibility = world.and_then(|world| world.visibility.as_ref());
            state.mesh = Some(build_mesh(&self.device, faces, exposure, grid, visibility));
            // Events and vents were placed on the old mesh.
            state.activity = Default::default();
            state.bubble_mode = false;
            state.bursts = Default::default();
            state.spurts = Default::default();
            state.lights = Default::default();
            if !acid { self.ninja_lava_embers.reset_vents(); }
        }
        // Map load (or promotion turned on): build the fire pop resources now.
        if !acid && !self.ninja_fire.lava_resident() {
            self.prewarm_lava_fire();
        }
        true
    }

    /// Once per frame, before the colour passes, with the frame encoder and the
    /// world pass colour format: advances the tile generator and the material
    /// clock, and selects the mesh chunks the main view can see (frustum, PVS,
    /// areamask). Returns whether lava replaces the authored sheets this frame.
    #[allow(clippy::too_many_arguments)]
    pub(in crate::renderer) fn encode_ninja_lava(&mut self, encoder: &mut wgpu::CommandEncoder,
        camera_position: glam::Vec3, camera_forward: glam::Vec3, view_proj: Mat4, area_mask: Option<&[u8; 32]>,
        format: wgpu::TextureFormat, frame_delta: f32, acid: bool) -> bool {
        let target = (format, self.scene_format(), self.msaa_samples);
        if if acid { self.ninja_slime.dynamic } else { self.ninja_lava.dynamic } {
            self.prepare_fluid_patch(acid, target);
        }
        let state = if acid { &mut self.ninja_slime } else { &mut self.ninja_lava };
        let mut cache_needed = false;
        let dynamic_lod = lod::clipmap_enabled() && lod::dynamic_updates();
        if let Some(mesh) = state.mesh.as_mut() {
            let world = self.world.as_ref();
            let visibility = world.and_then(|world| world.visibility.as_ref());
            let pvs = visibility.filter(|_| self.pvs_mode != super::PvsMode::Off);
            let cluster = pvs.and_then(|vis| vis.cluster_at(crate::scene::jka_position(camera_position.to_array())));
            let area_mask = area_mask.filter(|_| cluster.is_some());
            mesh.visible.clear();
            for (index, draw) in mesh.draws.iter().enumerate() {
                if lava_draw_visible(draw, pvs, cluster, area_mask, view_proj) {
                    mesh.visible.push(index as u32);
                    // Match the distance blend in ninja_lava.wgsl. A chunk
                    // straddling the threshold also needs a valid snapshot.
                    if dynamic_lod && !cache_needed {
                        let far = (camera_position - glam::Vec3::from_array(draw.min)).abs()
                            .max((camera_position - glam::Vec3::from_array(draw.max)).abs());
                        cache_needed = far.length_squared() > 4096.0 * 4096.0;
                    }
                }
            }
            mesh.clipmaps.update(&self.device, &self.queue, &mesh.exposure,
                world.and_then(|world| world.entity_light_grid.as_ref()), visibility,
                &mesh.draws, &mesh.visible, camera_position, view_proj, pvs, cluster, area_mask);
        }
        // Without an authored mesh (patches only) the authored sheet pipelines,
        // events, splashes and lights are not needed.
        let authored = state.mesh.is_some();
        let Some(gpu) = state.gpu.as_mut() else { return false; };
        if authored && gpu.pipelines.as_ref().is_none_or(|p| p.target != target) {
            match lava_pipelines(&self.device, &gpu.layout, &gpu.shader, target) {
                Ok(pipelines) => gpu.pipelines = Some(pipelines),
                Err(error) => {
                    if !acid { self.ninja_fire.set_lava_bursts(&[], false); }
                    return fail_fluid(state, "Fluid pipelines failed", &error);
                }
            }
        }
        // Like the Ninja ocean: the wire pipeline exists only once r_showtris asks for it.
        if self.wireframe_mask & crate::ui::wireframe::LAVA != 0
            && self.device.features().contains(wgpu::Features::POLYGON_MODE_LINE)
        {
            if let Some(pipelines) = gpu.pipelines.as_mut().filter(|p| p.wire.is_none() && !p.wire_failed) {
                let scope = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
                let wire = lava_pipeline(&self.device, &gpu.layout, &gpu.shader, target.0, target.2, LavaPipelineKind::Wire);
                match jka_river::river_ninja::checked_scope(scope) {
                    Ok(()) => pipelines.wire = Some(wire),
                    Err(error) => {
                        log::warn!("[NINJA LAVA] lava wireframe unavailable ({error})");
                        pipelines.wire_failed = true;
                    }
                }
            }
        }
        let delta = f64::from(frame_delta.max(0.0));
        state.time += delta;
        let time = (state.time % 4096.0) as f32;
        let activity = if authored {
            state.update_activity(camera_position, camera_forward, view_proj)
        } else {
            [bytemuck::Zeroable::zeroed(); ACTIVITY_SLOTS]
        };
        // The fire pops' local post, built for this frame format before a pop
        // (the lava and flame formats follow the same post-path choice).
        if !acid && authored {
            self.prewarm_lava_fire_local_post(format);
        }
        let state = if acid { &mut self.ninja_slime } else { &mut self.ninja_lava };
        // Rupture fire pops: Ninja fire fields, encoded by `encode_ninja_fire` this frame.
        if !acid {
            let bursts = state.fire_bursts();
            self.ninja_fire.set_lava_bursts(&bursts, authored && state.bubble_mode());
        }
        let gpu = state.gpu.as_mut().expect("checked above");
        // Patches shade with the authored material, so the tile generator always steps.
        gpu.field.set_crust_viscosity(if acid { 0.0 } else { crust_viscosity() });
        let stepped = match gpu.field.encode(&self.queue, encoder, delta) {
            Ok(stepped) => stepped,
            Err(error) => {
                if !acid { self.ninja_fire.set_lava_bursts(&[], false); }
                return fail_fluid(state, "Tile generator stopped", &error);
            }
        };
        let lod_times = gpu.lod_cache.update(&self.device, encoder, gpu.field.tile_view(),
            state.time as f32, time, stepped, cache_needed);
        // The pawn-trail window follows the view (the UE actor rides the pawn).
        let eye = crate::scene::jka_position(camera_position.to_array());
        let cm = crate::ninja_fire_debug::CM_PER_MAP_UNIT;
        let eye_cm = [eye[0] * cm, eye[1] * cm];
        // r_lavaWake (shared by lava and acid): the live trail window replaces the
        // idle texel (binding 5). Players wading and weapon impacts paint it.
        let mut trail = std::mem::take(&mut state.trail);
        trail.acid = acid;
        let window_centre = {
            let state = if acid { &self.ninja_slime } else { &self.ninja_lava };
            let gpu = state.gpu.as_ref().expect("checked above");
            let near = state.window_over_lava(eye_cm, jka_ninja::LAVA_TRAIL_EXTENT_CM * 0.5);
            let actors = self.river_ninja_entities.as_deref().map(Vec::as_slice).unwrap_or(&[]);
            let images: [&wgpu::TextureView; jka_ninja::LAVA_TRAIL_IMAGES] = std::array::from_fn(|i| &gpu._inputs[i].view);
            let centre = trail.prepare(&self.device, &self.queue, encoder, delta, eye_cm, near, actors, images,
                |q| state.lava_height_at(q[0], -q[1]));
            if centre.is_some() && trail.bind_group.is_none() {
                let group = trail.view().map(|sim| gpu.bind_group_for(&self.device, sim));
                trail.bind_group = group;
            }
            centre.filter(|_| trail.bind_group.is_some())
        };
        let state = if acid { &mut self.ninja_slime } else { &mut self.ninja_lava };
        state.trail = trail;
        let origin = window_centre.unwrap_or(eye_cm);
        let gpu = state.gpu.as_ref().expect("checked above");
        let params = LavaParams {
            time_origin: [time, 0.0, origin[0], origin[1]],
            window: [PAWN_TRAIL_WINDOW_CM, if acid { 0.0 } else { crust_flow() },
                if activity.iter().any(|e| e.phase_strength[1] > 0.0) { 1.0 } else { 0.0 },
                if acid { slime_emission() } else { 0.0 }],
            activity,
            lod_times,
            acid_color: if acid {
                let c = slime_color();
                [c[0], c[1], c[2], f32::from(u8::from(slime_source_hints()))]
            } else { [0.0; 4] },
        };
        self.queue.write_buffer(&gpu.uniform, 0, bytemuck::bytes_of(&params));
        if !acid && authored {
            state.spurts.prepare(&self.device, &self.queue, &self.base,
                self.detail_texture_game.as_deref(), &gpu.layout, target,
                state.time, &state.bursts, bubbles(), view_proj);
        }
        // r_lavaLights 2: area placement and the tile level readback (after this frame's tile).
        if !acid && authored { state.update_lights(&self.device, encoder, camera_position); }
        let active = state.ready().is_some();
        active_slot(acid).store(active, Ordering::Relaxed);
        active
    }

    fn create_ninja_lava(&self, acid: bool) -> Result<LavaGpu, String> {
        let images = jka_ninja::lava_images().ok_or("Fluid Ninja is not included in this build")?;
        let material = jka_ninja::lava_material_wgsl().ok_or("Fluid Ninja is not included in this build")?;
        let mut assets = self.ninja_asset_path()?;
        let decode = |assets: &mut super::AssetSearchPath, spec: &jka_ninja::LavaImage| {
            let asset = assets.read(spec.qpath, 16 * 1024 * 1024).map_err(|error| error.to_string())?
                .ok_or_else(|| format!("required local texture missing: {}", spec.qpath))?;
            let data = crate::materials::decode_texture_data_with_color_space(
                spec.qpath, &asset.bytes, false, spec.mipmaps, spec.srgb)?;
            if [data.width, data.height] != spec.size {
                return Err(format!("texture {} is {}x{}, expected {}x{}",
                    spec.qpath, data.width, data.height, spec.size[0], spec.size[1]));
            }
            Ok::<_, String>(data)
        };
        let simulation = images.simulation.iter().map(|spec| decode(&mut assets, spec)).collect::<Result<Vec<_>, _>>()?;
        let flow = decode(&mut assets, &images.flow_map)?;

        let scope = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let inputs: Vec<_> = simulation.iter()
            .map(|data| super::textures::upload_texture(&self.device, &self.queue, data)).collect();
        let flow = super::textures::upload_texture(&self.device, &self.queue, &flow);
        let views: [&wgpu::TextureView; jka_ninja::LAVA_SIM_IMAGES] = std::array::from_fn(|i| &inputs[i].view);
        let mut field = jka_ninja::LavaField::new(&self.device, &self.queue, views)?;
        field.set_acid_preset(acid);
        let lod_cache = lod::DisplacementCache::new(&self.device, field.tile_texture());
        // Rgba16Float like the trail export, so one filterable binding serves both.
        let idle_sim = self.device.create_texture_with_data(&self.queue, &wgpu::TextureDescriptor {
            label: Some("Ninja lava pawn-trail idle VelocityDensity"),
            size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba16Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        }, wgpu::util::TextureDataOrder::LayerMajor, bytemuck::cast_slice(&jka_ninja::LAVA_PAWN_TRAIL_IDLE.map(f32_to_f16_bits)));
        let uniform = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Ninja lava params"),
            contents: bytemuck::bytes_of(&LavaParams { time_origin: [0.0; 4], window: [PAWN_TRAIL_WINDOW_CM, 0.0, 0.0, 0.0],
                activity: [bytemuck::Zeroable::zeroed(); ACTIVITY_SLOTS], lod_times: [0.0; 4], acid_color: [0.0; 4] }),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let sampler = |label, address, mip| self.device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some(label),
            address_mode_u: address,
            address_mode_v: address,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: mip,
            ..Default::default()
        });
        // RT_FluidTemp14_wrapped_hi: TA_WRAP, no mips. Flow map: world group, mipped.
        let tile_sampler = sampler("Ninja lava tile map", wgpu::AddressMode::Repeat, wgpu::MipmapFilterMode::Nearest);
        let flow_sampler = sampler("Ninja lava flow map", wgpu::AddressMode::Repeat, wgpu::MipmapFilterMode::Linear);
        let texture_entry = |binding, filterable| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let sampler_entry = |binding, kind| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Sampler(kind),
            count: None,
        };
        let layout = self.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Ninja lava"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                texture_entry(1, true),
                sampler_entry(2, wgpu::SamplerBindingType::Filtering),
                texture_entry(3, true),
                sampler_entry(4, wgpu::SamplerBindingType::Filtering),
                // Pawn trail (Rgba16Float): idle texel or the r_lavaWake export.
                texture_entry(5, true),
                sampler_entry(6, wgpu::SamplerBindingType::Filtering),
                texture_entry(7, true),
                texture_entry(8, true),
            ],
        });
        let idle_view = idle_sim.create_view(&Default::default());
        // Niagara sim render target: TA_Clamp, bilinear (outside the window = edge texels,
        // which the export's edge mask holds at the idle value).
        let sim_sampler = sampler("Ninja lava pawn trail", wgpu::AddressMode::ClampToEdge, wgpu::MipmapFilterMode::Nearest);
        let bind_group = lava_bind_group(&self.device, &layout, &uniform, field.tile_view(), &tile_sampler,
            &flow.view, &flow_sampler, &idle_view, &sim_sampler, &lod_cache);
        let pipeline_layout = self.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Ninja lava"),
            bind_group_layouts: &[Some(&self.camera_layout), Some(&layout)],
            immediate_size: 0,
        });
        let shader = self.device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Ninja lava surface"),
            source: wgpu::ShaderSource::Wgsl(format!("{material}\nconst FLUID_ACID: bool = {acid};\n{}\n{}", include_str!("ninja_lava.wgsl"), include_str!("ninja_slime.wgsl")).into()),
        });
        jka_river::river_ninja::checked_scope(scope)?;
        Ok(LavaGpu {
            field, lod_cache, _inputs: inputs, _flow: flow, _idle_sim: idle_sim, uniform, bind_group,
            group_layout: layout, tile_sampler, flow_sampler, sim_sampler,
            layout: pipeline_layout, shader, pipelines: None, patch: None, patch_resources: None,
        })
    }
}

impl LavaGpu {
    /// Group 1 with `sim` (the live pawn-trail export) at binding 5.
    fn bind_group_for(&self, device: &wgpu::Device, sim: &wgpu::TextureView) -> wgpu::BindGroup {
        lava_bind_group(device, &self.group_layout, &self.uniform, self.field.tile_view(), &self.tile_sampler,
            &self._flow.view, &self.flow_sampler, sim, &self.sim_sampler, &self.lod_cache)
    }
}

#[allow(clippy::too_many_arguments)]
fn lava_bind_group(device: &wgpu::Device, layout: &wgpu::BindGroupLayout, uniform: &wgpu::Buffer,
    tile: &wgpu::TextureView, tile_sampler: &wgpu::Sampler, flow: &wgpu::TextureView, flow_sampler: &wgpu::Sampler,
    sim: &wgpu::TextureView, sim_sampler: &wgpu::Sampler, lod_cache: &lod::DisplacementCache) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("Ninja lava"),
        layout,
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: uniform.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(tile) },
            wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(tile_sampler) },
            wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(flow) },
            wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::Sampler(flow_sampler) },
            wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::TextureView(sim) },
            wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::Sampler(sim_sampler) },
            wgpu::BindGroupEntry { binding: 7, resource: wgpu::BindingResource::TextureView(lod_cache.view(0)) },
            wgpu::BindGroupEntry { binding: 8, resource: wgpu::BindingResource::TextureView(lod_cache.view(1)) },
        ],
    })
}

/// IEEE half bits for the finite, normal-or-zero idle texel values.
fn f32_to_f16_bits(value: f32) -> u16 {
    if value == 0.0 { return 0; }
    let bits = value.to_bits();
    let sign = ((bits >> 16) & 0x8000) as u16;
    let exponent = ((bits >> 23) & 0xff) as i32 - 127 + 15;
    let mantissa = bits & 0x007f_ffff;
    // Round to nearest (ties up); a carry into the exponent is the correct result.
    let rounded = (((exponent as u32) << 10) | (mantissa >> 13)) + ((mantissa >> 12) & 1);
    sign | rounded as u16
}

fn fail_fluid(state: &mut NinjaLavaState, what: &str, error: &str) -> bool {
    log::warn!("[NINJA FLUID] {} {what} ({error})", if state.acid { "slime" } else { "lava" });
    state.failed = true;
    state.trail.idle();
    state.gpu = None;
    state.mesh = None;
    state.spurts = Default::default();
    active_slot(state.acid).store(false, Ordering::Relaxed);
    false
}

fn lava_pipelines(device: &wgpu::Device, layout: &wgpu::PipelineLayout, shader: &wgpu::ShaderModule,
    target: (wgpu::TextureFormat, wgpu::TextureFormat, u32)) -> Result<LavaPipelines, String> {
    let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let surface = lava_pipeline(device, layout, shader, target.0, target.2, LavaPipelineKind::Surface);
    let glow = lava_pipeline(device, layout, shader, target.1, target.2, LavaPipelineKind::Glow);
    jka_river::river_ninja::checked_scope(scope)?;
    Ok(LavaPipelines { target, surface, glow, wire: None, wire_failed: false })
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum LavaPipelineKind {
    /// Main colour pass, BLEND_Opaque.
    Surface,
    /// Authored-glow source: same geometry and emissive, no depth write.
    Glow,
    /// r_showtris: lines, never occluded (JKA DrawTris x-ray), no depth write.
    Wire,
}

fn lava_pipeline(device: &wgpu::Device, layout: &wgpu::PipelineLayout, shader: &wgpu::ShaderModule,
    format: wgpu::TextureFormat, samples: u32, kind: LavaPipelineKind) -> wgpu::RenderPipeline {
    let attributes = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x3, 3 => Float32x3, 4 => Float32x3, 5 => Float32x3];
    let (label, fragment, depth_write, depth_compare, polygon_mode) = match kind {
        LavaPipelineKind::Surface => ("Ninja lava surface (BLEND_Opaque)", "lava_fragment", true,
            super::camera_depth_compare(), wgpu::PolygonMode::Fill),
        LavaPipelineKind::Glow => ("Ninja lava authored-glow source", "lava_glow_fragment", false,
            super::camera_depth_compare(), wgpu::PolygonMode::Fill),
        LavaPipelineKind::Wire => ("Ninja lava wireframe", "lava_wire_fragment", false,
            wgpu::CompareFunction::Always, wgpu::PolygonMode::Line),
    };
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("lava_vertex"),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<LavaVertex>() as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &attributes,
            })],
            compilation_options: Default::default(),
        },
        // MI TwoSided.
        primitive: wgpu::PrimitiveState { cull_mode: None, polygon_mode, ..Default::default() },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: super::depth_format(),
            depth_write_enabled: Some(depth_write),
            depth_compare: Some(depth_compare),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: wgpu::MultisampleState { count: samples, ..Default::default() },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some(fragment),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

// Shared by the original mesh and native clipmap adapter. Keep static
// map lighting identical at a given world position.
fn lava_vertex_light(grid: Option<&crate::scene::ClassicEntityLightGrid>, render: glam::Vec3)
    -> ([f32; 3], [f32; 3], [f32; 3]) {
    let mut origin = crate::scene::jka_position(render.to_array());
    origin[2] += 16.0;
    grid.and_then(|grid| grid.sample_classic_entity_light(origin)).map_or(
        ([0.5; 3], [0.0; 3], [0.0, 0.0, 1.0]),
        |light| {
            let toward = crate::scene::jka_position(light.direction);
            (light.ambient.map(|v| v / 255.0), light.directed.map(|v| v / 255.0), toward)
        },
    )
}

fn lava_draw_visible(draw: &LavaDraw, visibility: Option<&jka_assets::bsp::Visibility>,
    cluster: Option<usize>, area_mask: Option<&[u8; 32]>, view_proj: Mat4) -> bool {
    let pvs = match (visibility, draw.leaves.as_deref()) {
        (Some(vis), Some(leaves)) => vis.leaves_visible(cluster, leaves, area_mask),
        _ => true,
    };
    pvs && aabb_intersects_clip_frustum(draw.min, draw.max, view_proj)
}

/// Subdivides every promoted sheet triangle into a regular barycentric grid so the
/// material's world position offset has vertices to move (UE: dense plane mesh), then
/// groups the triangles into `CHUNK_UNITS` world chunks per body. Triangles whose
/// surroundings the exposure mask proves solid are dropped.
fn build_mesh(device: &wgpu::Device, faces: Arc<[LavaFace]>, exposure: Arc<LavaExposure>,
    grid: Option<&crate::scene::ClassicEntityLightGrid>,
    visibility: Option<&jka_assets::bsp::Visibility>) -> LavaMesh {
    let edge = |a: [f32; 3], b: [f32; 3]| ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt();
    let longest = |t: &[[f32; 3]; 3]| edge(t[0], t[1]).max(edge(t[1], t[2])).max(edge(t[2], t[0]));
    let count = |cell: f32| faces.iter().flat_map(|f| &f.triangles)
        .map(|t| ((longest(t) / cell).ceil().clamp(1.0, MAX_SUBDIVISION as f32)).powi(2))
        .sum::<f32>();
    let total = count(CELL_UNITS);
    let cell = if total > MAX_TRIANGLES { CELL_UNITS * (total / MAX_TRIANGLES).sqrt() } else { CELL_UNITS };
    let mut vertices = Vec::<LavaVertex>::new();
    let mut chunks = std::collections::BTreeMap::<(u32, i32, i32), Vec<u32>>::new();
    let mut body_light = vec![([0.0f32; 3], 0usize); exposure.bodies.len()];
    let mut omitted = 0usize;
    for (face_index, face) in faces.iter().enumerate() {
        let first_vertex = vertices.len();
        let body = exposure.body_of_face.get(face_index).copied().unwrap_or(u32::MAX);
        // The mask cell plus one mesh cell around each centroid must be solid.
        let solid_radius = cell + exposure.bodies.get(body as usize).map_or(0.0, |b| b.grid.cell);
        let mut indices = Vec::<u32>::new();
        for t in &face.triangles {
            let [a, b, c] = t.map(glam::Vec3::from_array);
            let mut normal = (b - a).cross(c - a).normalize_or_zero();
            if normal.y < 0.0 {
                normal = -normal;
            }
            let n = (longest(t) / cell).ceil().clamp(1.0, MAX_SUBDIVISION as f32) as u32;
            let base = vertices.len() as u32;
            // Row i holds n - i + 1 vertices; (i, j) with i + j <= n.
            for i in 0..=n {
                for j in 0..=(n - i) {
                    let p = a + (b - a) * (i as f32 / n as f32) + (c - a) * (j as f32 / n as f32);
                    let (ambient, directed, light_dir) = lava_vertex_light(grid, p);
                    vertices.push(LavaVertex { position: p.to_array(), normal: normal.to_array(), ambient, directed, light_dir, tint: face.hue });
                }
            }
            // Row start offset: sum_{k<i} (n - k + 1) = i*(n+1) - i*(i-1)/2.
            let start = |i: u32| base + i * (n + 1) - i * (i.max(1) - 1) / 2;
            for i in 0..n {
                for j in 0..(n - i) {
                    let v00 = start(i) + j;
                    let v01 = v00 + 1;
                    let v10 = start(i + 1) + j;
                    indices.extend_from_slice(&[v00, v10, v01]);
                    if j + 1 < n - i {
                        let v11 = v10 + 1;
                        indices.extend_from_slice(&[v01, v10, v11]);
                    }
                }
            }
        }
        for tri in indices.chunks_exact(3) {
            let p = [tri[0], tri[1], tri[2]].map(|i| vertices[i as usize].position);
            let centre = [(p[0][0] + p[1][0] + p[2][0]) / 3.0, (p[0][2] + p[1][2] + p[2][2]) / 3.0];
            if exposure.solid_around(body as usize, centre[0], centre[1], solid_radius) {
                omitted += 1;
                continue;
            }
            let key = (body, (centre[0] / CHUNK_UNITS).floor() as i32, (centre[1] / CHUNK_UNITS).floor() as i32);
            chunks.entry(key).or_default().extend_from_slice(tri);
        }
        if let Some((sum, count)) = body_light.get_mut(body as usize) {
            for v in &vertices[first_vertex..] {
                for i in 0..3 {
                    sum[i] += v.ambient[i] + v.directed[i];
                }
            }
            *count += vertices.len() - first_vertex;
        }
    }
    let mut indices = Vec::<u32>::with_capacity(chunks.values().map(Vec::len).sum());
    let mut draws = Vec::with_capacity(chunks.len());
    for ((body, _, _), chunk) in chunks {
        let first = indices.len() as u32;
        let mut min = [f32::INFINITY; 3];
        let mut max = [f32::NEG_INFINITY; 3];
        for &i in &chunk {
            let p = vertices[i as usize].position;
            for axis in 0..3 {
                min[axis] = min[axis].min(p[axis] - WPO_MARGIN_UNITS);
                max[axis] = max[axis].max(p[axis] + WPO_MARGIN_UNITS);
            }
        }
        indices.extend_from_slice(&chunk);
        let leaves = visibility.and_then(|vis| {
            let (lo, hi) = exposure::bsp_bounds(min, max);
            vis.box_leaves(lo, hi)
        });
        draws.push(LavaDraw { body, indices: first..indices.len() as u32, min, max, leaves });
    }
    let steam_boxes: Vec<SteamBox> = exposure.bodies.iter().zip(&body_light).enumerate().map(|(index, (body, (sum, count)))| {
        let light = sum.map(|v| v / (*count).max(1) as f32);
        steam_box(body.min, body.max, body.plane, light, index)
    }).collect();
    let count = vertices.len().max(1) as f32;
    let mean = |pick: fn(&LavaVertex) -> [f32; 3]| {
        let sum = vertices.iter().fold([0.0f32; 3], |acc, v| { let x = pick(v); [acc[0] + x[0], acc[1] + x[1], acc[2] + x[2]] });
        sum.map(|v| v / count)
    };
    log::info!("[NINJA LAVA] {} sheets in {} bodies, {} triangles in {} chunks ({omitted} inside solid omitted, cell {cell:.1} units), \
        light grid {}: mean ambient {:.3?} directed {:.3?} toward-light {:.2?}",
        faces.len(), exposure.bodies.len(), indices.len() / 3, draws.len(), if grid.is_some() { "present" } else { "missing" },
        mean(|v| v.ambient), mean(|v| v.directed), mean(|v| v.light_dir));
    let vertex = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("Ninja lava sheet vertices"),
        contents: bytemuck::cast_slice(&vertices),
        usage: wgpu::BufferUsages::VERTEX,
    });
    let index = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("Ninja lava sheet indices"),
        contents: bytemuck::cast_slice(&indices),
        usage: wgpu::BufferUsages::INDEX,
    });
    let clipmaps = lod::Clipmaps::new(cell, exposure.bodies.len());
    LavaMesh { faces, exposure, vertex, index, draws, visible: Vec::new(), clipmaps, steam_boxes }
}

/// The LavaSteam cube over one lava body (renderer bounds `min`..`max`, plane height):
/// the footprint widened by the 5 % edge-mask band (EdgeMaskMult 10) so full density covers
/// the lava, the source's height and offset above the plane. Lit by the body's mean
/// light-grid colour. One box per connected body (UE: one box over the pool); per-face
/// boxes double-counted density where BSP-split faces' padded boxes overlapped.
fn steam_box(min: [f32; 3], max: [f32; 3], plane: f32, light: [f32; 3], body: usize) -> SteamBox {
    let cm = crate::ninja_fire_debug::CM_PER_MAP_UNIT;
    // Renderer (x, y up, z) -> BSP (x, -z, y).
    let (x0, x1) = (min[0] * cm, max[0] * cm);
    let (y0, y1) = (-max[2] * cm, -min[2] * cm);
    let pad = exposure::STEAM_PAD;
    SteamBox {
        centre_cm: [(x0 + x1) * 0.5, (y0 + y1) * 0.5, plane * cm + jka_ninja::LAVA_STEAM_BOX_CENTRE_ABOVE_PLANE_CM],
        size_cm: [(x1 - x0).max(1.0) * pad, (y1 - y0).max(1.0) * pad, jka_ninja::LAVA_STEAM_BOX_HEIGHT_CM],
        light,
        body,
    }
}

/// Draws the promoted lava inside a world colour pass (main scene, or the
/// authored-glow source with `glow`). Leaves world geometry bound again.
pub(in crate::renderer) fn draw_ninja_lava<'a>(
    pass: &mut wgpu::RenderPass<'a>,
    state: &'a NinjaLavaState,
    camera_bind_group: &'a wgpu::BindGroup,
    world: &'a super::WorldGpu,
    view_proj: Mat4,
    glow: bool,
) -> bool {
    if !active_slot(state.acid).load(Ordering::Relaxed) {
        return false;
    }
    let Some((_, pipelines, _)) = state.ready() else { return false; };
    draw_lava_chunks(pass, state, if glow { &pipelines.glow } else { &pipelines.surface }, camera_bind_group, world, view_proj, Some(glow))
}

/// r_showtris lava bit, in the diagnostics pass: the chunks the colour pass drew.
pub(in crate::renderer) fn draw_ninja_lava_wire<'a>(
    pass: &mut wgpu::RenderPass<'a>,
    state: &'a NinjaLavaState,
    camera_bind_group: &'a wgpu::BindGroup,
    world: &'a super::WorldGpu,
    view_proj: Mat4,
) -> bool {
    if !active_slot(state.acid).load(Ordering::Relaxed) {
        return false;
    }
    let Some(wire) = state.ready().and_then(|(_, pipelines, _)| pipelines.wire.as_ref()) else { return false; };
    draw_lava_chunks(pass, state, wire, camera_bind_group, world, view_proj, None)
}

fn draw_lava_chunks<'a>(
    pass: &mut wgpu::RenderPass<'a>,
    state: &'a NinjaLavaState,
    pipeline: &'a wgpu::RenderPipeline,
    camera_bind_group: &'a wgpu::BindGroup,
    world: &'a super::WorldGpu,
    view_proj: Mat4,
    spurt_glow: Option<bool>,
) -> bool {
    let Some((gpu, _, mesh)) = state.ready() else { return false; };
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, camera_bind_group, &[]);
    pass.set_bind_group(1, state.trail.bind_group.as_ref().unwrap_or(&gpu.bind_group), &[]);
    pass.set_vertex_buffer(0, mesh.vertex.slice(..));
    pass.set_index_buffer(mesh.index.slice(..), wgpu::IndexFormat::Uint32);
    // `visible` is the main view's frustum/PVS selection; re-test the frustum in case
    // a caller passes another view.
    for draw in mesh.visible.iter().filter_map(|&i| mesh.draws.get(i as usize)) {
        if !mesh.clipmaps.active(draw.body) && aabb_intersects_clip_frustum(draw.min, draw.max, view_proj) {
            pass.draw_indexed(draw.indices.clone(), 0, 0..1);
        }
    }
    mesh.clipmaps.draw(pass, view_proj);
    if let Some(glow) = spurt_glow {
        state.spurts.draw(pass, camera_bind_group, &gpu.bind_group, glow);
    }
    pass.set_vertex_buffer(0, world.vertex_buffer.slice(..));
    pass.set_vertex_buffer(1, world.legacy_dlight_surface_id_buffer.slice(..));
    pass.set_index_buffer(world.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn barycentric_grid_indices_stay_in_range() {
        // Mirrors build_mesh's row arithmetic without a device.
        for n in 1..12u32 {
            let start = |i: u32| i * (n + 1) - i * (i.max(1) - 1) / 2;
            let verts = (n + 1) * (n + 2) / 2;
            assert_eq!(start(n), verts - 1);
            let mut tris = 0;
            for i in 0..n {
                for j in 0..(n - i) {
                    assert!(start(i + 1) + j < verts);
                    tris += 1 + u32::from(j + 1 < n - i);
                }
            }
            assert_eq!(tris, n * n);
        }
    }
}
