//! renderer module facade. Implementations are grouped by responsibility.

// Live A/B of model color transfers; default 4 uses native SDR blending
// with exact reference fallback when direct presentation is incompatible.
// The renderer snapshots this once per frame so target selection and drawing agree.
// Experimental CPU-throughput A/B: mode 0 leaves configured settings unchanged.
// Bits: 1 single encoder, 2 force bind-group caching, 4 force model bundles,
// 8 use write_buffer_with for Ghoul2 staging uploads,
// 16 reuse six precomputed homogeneous frustum planes for main-view AABB tests.
static IGPU_AB_MODE: std::sync::atomic::AtomicU8 =
    std::sync::atomic::AtomicU8::new(0);

pub fn igpu_ab_mode() -> u8 {
    IGPU_AB_MODE.load(std::sync::atomic::Ordering::Relaxed)
}

pub fn set_igpu_ab_mode(mode: u8) {
    IGPU_AB_MODE.store(mode.min(31), std::sync::atomic::Ordering::Relaxed);
}

/// Alternate staging for the same Ghoul2 upload bytes and ordering.
#[inline]
fn igpu_ab_model_upload(queue: &wgpu::Queue, buffer: &wgpu::Buffer, bytes: &[u8], mode: u8) {
    if bytes.is_empty() { return; }
    if mode & 8 != 0 {
        if let Some(size) = std::num::NonZeroU64::new(bytes.len() as u64) {
            if let Some(mut staging) = queue.write_buffer_with(buffer, 0, size) {
                staging.copy_from_slice(bytes);
                return;
            }
        }
    }
    queue.write_buffer(buffer, 0, bytes);
}

// Session-only A/B: flat-shaded native BSP geometry (legacy cvar name).
// Atomic allows a live console toggle without a frame-wide settings rebuild.
static WORLD_VISIBILITY_DEBUG_ALLOWED: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(true);

pub fn set_world_visibility_debug_allowed(allowed: bool) {
    WORLD_VISIBILITY_DEBUG_ALLOWED.store(allowed, std::sync::atomic::Ordering::Relaxed);
}

fn world_visibility_debug_allowed() -> bool {
    WORLD_VISIBILITY_DEBUG_ALLOWED.load(std::sync::atomic::Ordering::Relaxed)
}

static COLLISION_WORLD_ONLY: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

pub fn collision_world_only() -> bool {
    world_visibility_debug_allowed()
        && COLLISION_WORLD_ONLY.load(std::sync::atomic::Ordering::Relaxed)
}
pub fn set_collision_world_only(enabled: bool) {
    COLLISION_WORLD_ONLY.store(enabled, std::sync::atomic::Ordering::Relaxed);
}

// Opt-in lamp shadow trace. An atomic keeps session-only Cvar readback
// independent of saved video settings. Off is a single relaxed read at
// selection time (no GPU readbacks, extra draws or changes to lighting).
static LAMP_SHADOW_DEBUG_MODE: std::sync::atomic::AtomicU8 =
    std::sync::atomic::AtomicU8::new(0);
pub fn lamp_shadow_debug_mode() -> u8 {
    LAMP_SHADOW_DEBUG_MODE.load(std::sync::atomic::Ordering::Relaxed)
}
pub fn set_lamp_shadow_debug_mode(mode: u8) {
    LAMP_SHADOW_DEBUG_MODE.store(mode.min(2), std::sync::atomic::Ordering::Relaxed);
}

// Session-only RC irradiance diagnostic. Source mask is snapshotted once per frame.
static RC_DEBUG_MODE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
pub fn rc_debug_mode() -> u8 {
    RC_DEBUG_MODE.load(std::sync::atomic::Ordering::Relaxed)
}
pub fn set_rc_debug_mode(mode: u8) {
    RC_DEBUG_MODE.store(mode.min(63), std::sync::atomic::Ordering::Relaxed);
}

/// Realtime receiver: 3 screen, 4 lightmap UV, 5 material UV. RNM (2) is internal to the cached bake.
static RC_METHOD: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(4);
pub fn set_rc_method(method: u32) {
    // Migrate old saved RC/RNM selections to the default realtime surfel receiver.
    RC_METHOD.store(if (3..=5).contains(&method) { method } else { 4 }, std::sync::atomic::Ordering::Relaxed);
}
pub fn rc_method() -> u32 {
    RC_METHOD.load(std::sync::atomic::Ordering::Relaxed)
}
// TaystJK com_maxfpsUnfocused: positive replaces com_maxfps while the window
// is unfocused; 0 keeps com_maxfps. Default 30 keeps the existing alt-tab cap.
static UNFOCUSED_FPS_CAP: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(30);
pub fn unfocused_fps_cap() -> u32 {
    UNFOCUSED_FPS_CAP.load(std::sync::atomic::Ordering::Relaxed)
}
pub fn set_unfocused_fps_cap(cap: u32) {
    UNFOCUSED_FPS_CAP.store(cap.min(10_000), std::sync::atomic::Ordering::Relaxed);
}
// Live surfel test controls. Scale changes invalidate the surfel placement;
// ray-budget changes do not reallocate the maximum-size cache.
static SURFEL_SCALE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
static SURFEL_RAYS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(100_000);
static SURFEL_STATS_REQUEST: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn request_surfel_stats() {
    SURFEL_STATS_REQUEST.store(true, std::sync::atomic::Ordering::Relaxed);
}
fn take_surfel_stats_request() -> bool {
    SURFEL_STATS_REQUEST.swap(false, std::sync::atomic::Ordering::Relaxed)
}
pub fn surfel_scale() -> f32 {
    match SURFEL_SCALE.load(std::sync::atomic::Ordering::Relaxed) {
        0 => 100.0 / 2.54,
        bits => f32::from_bits(bits),
    }
}
pub fn set_surfel_scale(scale: f32) {
    SURFEL_SCALE.store(scale.clamp(0.5, 128.0).to_bits(), std::sync::atomic::Ordering::Relaxed);
}
pub fn surfel_ray_budget() -> u32 {
    SURFEL_RAYS.load(std::sync::atomic::Ordering::Relaxed)
}
pub fn set_surfel_ray_budget(rays: u32) {
    SURFEL_RAYS.store(rays.clamp(1, 100_000), std::sync::atomic::Ordering::Relaxed);
}
// Method 4 world lane: precomputed form factors instead of surfels (prototype).
static RC_TRANSPORT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
pub fn rc_transport() -> bool { RC_TRANSPORT.load(std::sync::atomic::Ordering::Relaxed) }
pub fn set_rc_transport(on: bool) { RC_TRANSPORT.store(on, std::sync::atomic::Ordering::Relaxed); }
static SURFEL_ATLAS_TEXELS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(65_536);
pub fn surfel_atlas_texels() -> u32 {
    SURFEL_ATLAS_TEXELS.load(std::sync::atomic::Ordering::Relaxed)
}
pub fn set_surfel_atlas_texels(texels: u32) {
    SURFEL_ATLAS_TEXELS.store(texels.clamp(1, 262_144), std::sync::atomic::Ordering::Relaxed);
}
// Zero selects authored BSP pages. Positive values specify a square packed atlas.
static SURFEL_ATLAS_SIZE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
pub fn surfel_atlas_size() -> u32 {
    SURFEL_ATLAS_SIZE.load(std::sync::atomic::Ordering::Relaxed)
}
pub fn set_surfel_atlas_size(size: u32) {
    if matches!(size, 0 | 1024 | 2048 | 4096 | 8192) {
        SURFEL_ATLAS_SIZE.store(size, std::sync::atomic::Ordering::Relaxed);
    }
}
static SURFEL_MATERIAL_DENSITY: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(16);
pub fn surfel_material_density() -> u32 {
    SURFEL_MATERIAL_DENSITY.load(std::sync::atomic::Ordering::Relaxed)
}
pub fn set_surfel_material_density(density: u32) {
    SURFEL_MATERIAL_DENSITY.store(density.clamp(4, 64), std::sync::atomic::Ordering::Relaxed);
}
/// Cached world lighting density (JKA world units per texel). Shared by
/// direct sun, local lamps, sky and the persistent indirect bake.
static CACHED_WORLD_TEXEL: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(8);

// Session-only cold direct bake requests. No persisted cvar or filename nonce.
static DIRECT_BAKE_REQUEST:std::sync::atomic::AtomicU64=std::sync::atomic::AtomicU64::new(0);
static DIRECT_BAKE_SEQUENCE:std::sync::atomic::AtomicU64=std::sync::atomic::AtomicU64::new(1);
pub fn direct_bake_request()->u64 {DIRECT_BAKE_REQUEST.load(std::sync::atomic::Ordering::Relaxed)}
pub fn request_direct_bake(benchmark:bool) {let n=DIRECT_BAKE_SEQUENCE.fetch_add(1,std::sync::atomic::Ordering::Relaxed);DIRECT_BAKE_REQUEST.store(n*2+u64::from(benchmark),std::sync::atomic::Ordering::Relaxed);}
pub fn normal_direct_bake(){DIRECT_BAKE_REQUEST.store(0,std::sync::atomic::Ordering::Relaxed);}
pub fn finish_direct_rebuild(run:u64)->bool {DIRECT_BAKE_REQUEST.compare_exchange(run,0,std::sync::atomic::Ordering::Relaxed,std::sync::atomic::Ordering::Relaxed).is_ok()}

// Cached GI bake quality (never read by gameplay receiver shaders).
// 0 follows r_cachedWorldTexel.
static WORLD_GI_TEXEL:std::sync::atomic::AtomicU32=std::sync::atomic::AtomicU32::new(24);
pub fn world_gi_texel_setting()->u32{WORLD_GI_TEXEL.load(std::sync::atomic::Ordering::Relaxed)}
pub fn set_world_gi_texel(v:u32){WORLD_GI_TEXEL.store(v.min(64),std::sync::atomic::Ordering::Relaxed);}
pub fn world_gi_texel()->u32{let v=world_gi_texel_setting();if v==0{cached_world_texel()}else{v}}
// Experimental static surface-sample sharing. 1 = original per-texel gather.
static WORLD_GI_SURFEL_STRIDE:std::sync::atomic::AtomicU32=std::sync::atomic::AtomicU32::new(1);
pub fn world_gi_surfel_stride()->u32 {WORLD_GI_SURFEL_STRIDE.load(std::sync::atomic::Ordering::Relaxed)}
pub fn set_world_gi_surfel_stride(v:u32) {WORLD_GI_SURFEL_STRIDE.store(v.clamp(1,3),std::sync::atomic::Ordering::Relaxed);}
// Bake scheduling only: not a lighting-quality/cache identity input.
static WORLD_GI_RAY_WINDOW: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(32);
pub fn world_gi_ray_window() -> u32 { WORLD_GI_RAY_WINDOW.load(std::sync::atomic::Ordering::Relaxed) }
pub fn set_world_gi_ray_window(v: u32) { WORLD_GI_RAY_WINDOW.store(if v >= 128 {128} else if v >= 64 {64} else if v >= 32 {32} else if v >= 16 {16} else if v >= 8 {8} else {4}, std::sync::atomic::Ordering::Relaxed); }
static WORLD_GI_TRANSPORT_RAYS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(32);
pub fn world_gi_transport_rays() -> u32 { WORLD_GI_TRANSPORT_RAYS.load(std::sync::atomic::Ordering::Relaxed) }
pub fn set_world_gi_transport_rays(v: u32) { WORLD_GI_TRANSPORT_RAYS.store(v.clamp(16, 256), std::sync::atomic::Ordering::Relaxed); }
static WORLD_GI_TRANSPORT_SPACING: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(64);
pub fn world_gi_transport_spacing() -> u32 { WORLD_GI_TRANSPORT_SPACING.load(std::sync::atomic::Ordering::Relaxed) }
pub fn set_world_gi_transport_spacing(v: u32) { WORLD_GI_TRANSPORT_SPACING.store(v.clamp(16, 256), std::sync::atomic::Ordering::Relaxed); }
static WORLD_GI_LAMP_SAMPLES: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(8);
pub fn world_gi_lamp_samples() -> u32 { WORLD_GI_LAMP_SAMPLES.load(std::sync::atomic::Ordering::Relaxed) }
pub fn set_world_gi_lamp_samples(v: u32) { WORLD_GI_LAMP_SAMPLES.store(v.clamp(1, 64), std::sync::atomic::Ordering::Relaxed); }
pub fn world_gi_sampling_quality() -> [u32;3] { [world_gi_transport_rays(),world_gi_transport_spacing(),world_gi_lamp_samples()] }
static WORLD_GI_SAMPLES: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1024);
// -1: maximum bounded work; 0: monitor refresh; positive: explicit target FPS.
pub(in crate::renderer) const WORLD_GI_MAX_RAYS: u32 = 16_777_216;
static WORLD_GI_BAKE_FPS: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);
pub fn set_world_gi_bake_fps(v:i32) { WORLD_GI_BAKE_FPS.store(v.clamp(-1,1000),std::sync::atomic::Ordering::Relaxed); }
pub fn world_gi_bake_fps()->i32 { WORLD_GI_BAKE_FPS.load(std::sync::atomic::Ordering::Relaxed) }
// Live receiver controls; deliberately excluded from bake/cache keys.
static WORLD_GI_STRENGTH: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1.0f32.to_bits());
static WORLD_GI_DEBUG: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
static DYNAMIC_GI_STRENGTH: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1.0f32.to_bits());
pub fn dynamic_gi_strength() -> f32 { f32::from_bits(DYNAMIC_GI_STRENGTH.load(std::sync::atomic::Ordering::Relaxed)) }
pub fn set_dynamic_gi_strength(v: f32) { if v.is_finite() { DYNAMIC_GI_STRENGTH.store(v.clamp(0.0, 10.0).to_bits(), std::sync::atomic::Ordering::Relaxed); } }
pub fn world_gi_strength() -> f32 { f32::from_bits(WORLD_GI_STRENGTH.load(std::sync::atomic::Ordering::Relaxed)) }
pub fn set_world_gi_strength(v: f32) { if v.is_finite() { WORLD_GI_STRENGTH.store(v.clamp(0.0, 10.0).to_bits(), std::sync::atomic::Ordering::Relaxed); } }
pub fn world_gi_debug() -> u32 { WORLD_GI_DEBUG.load(std::sync::atomic::Ordering::Relaxed) }
pub fn set_world_gi_debug(v: u32) { WORLD_GI_DEBUG.store(v.min(3), std::sync::atomic::Ordering::Relaxed); }
static WORLD_GI_BOUNCES: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(8);
pub fn set_cached_world_texel(v: u32) { CACHED_WORLD_TEXEL.store(v.clamp(1, 64), std::sync::atomic::Ordering::Relaxed); }
pub fn cached_world_texel() -> u32 { CACHED_WORLD_TEXEL.load(std::sync::atomic::Ordering::Relaxed) }
pub fn set_world_gi_samples(v: u32) { WORLD_GI_SAMPLES.store(v.clamp(64, 16384).div_ceil(16)*16, std::sync::atomic::Ordering::Relaxed); }
pub fn world_gi_samples() -> u32 { WORLD_GI_SAMPLES.load(std::sync::atomic::Ordering::Relaxed) }
pub fn set_world_gi_bounces(v: u32) { WORLD_GI_BOUNCES.store(v.clamp(1, 16), std::sync::atomic::Ordering::Relaxed); }
pub fn world_gi_bounces() -> u32 { WORLD_GI_BOUNCES.load(std::sync::atomic::Ordering::Relaxed) }
// Shaded GI source ownership. Method 4 uses independent histories; legacy
// experiments use one shared cache. Keep one atomic snapshot per frame.
/// Cached direct lighting uses the hardware GPU path integrator; the light
/// benchmark may request another method for a single comparison run.
pub const BAKED_LOCAL_METHOD: u8 = 3;
/// Sky visibility bakes with GPU ray queries (CPU fallback without them).
pub const BAKED_SKY_METHOD: u8 = 1;
pub const GI_WORLD: u8 = 1;
pub const GI_DYNAMIC: u8 = 2;
static GI_SOURCES: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
pub fn gi_sources() -> u8 {
    GI_SOURCES.load(std::sync::atomic::Ordering::Relaxed)
}
pub fn gi_source_enabled(source: u8) -> bool {
    gi_sources() & source != 0
}
pub fn set_gi_source_enabled(source: u8, enabled: bool) {
    let source = source & (GI_WORLD | GI_DYNAMIC);
    if enabled {
        GI_SOURCES.fetch_or(source, std::sync::atomic::Ordering::Relaxed);
    } else {
        GI_SOURCES.fetch_and(!source, std::sync::atomic::Ordering::Relaxed);
    }
}
// The archived mask is a preference, not a renderer enable. Original JKA
// lighting must never dispatch or sample either GI lane, even if saved on.
pub fn effective_gi_sources(relighting_mode: u8) -> u8 {
    if relighting_mode == 0 { 0 } else { gi_sources() }
}
pub fn effective_rc_debug_mode(relighting_mode: u8) -> u8 {
    if relighting_mode == 0 { 0 } else { rc_debug_mode() }
}
pub fn rc_world_bounce_mode(relighting_mode: u8) -> u8 {
    u8::from(effective_gi_sources(relighting_mode) != 0)
}
pub fn rc_material_capture_requested(relighting_mode: u8) -> bool {
    effective_rc_debug_mode(relighting_mode) != 0 || rc_world_bounce_mode(relighting_mode) != 0
}

/// Cached World GI always uses camera-independent RNM (internal method 2).
/// The accompanying live lane uses method 4 for independent histories.
pub fn cached_world_gi_requested(sun_override: bool, relighting_mode: u8) -> bool {
    rc_debug_mode() == 0 && gi_source_enabled(GI_WORLD) && sun_override && relighting_mode == 1
}

/// Request shared ray-query geometry independently of direct lighting.
pub fn surfel_ray_queries_requested(relighting_mode: u8) -> bool {
    match rc_method() {
        3 => rc_material_capture_requested(relighting_mode),
        4 | 5 => effective_rc_debug_mode(relighting_mode) == 0 && rc_world_bounce_mode(relighting_mode) != 0,
        _ => false,
    }
}

// Opt-in static Shitter vertex stream; ordinary rendering is unchanged.
static SHITTER_PRECOMPUTE: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);
pub fn shitter_precompute_enabled() -> bool {
    SHITTER_PRECOMPUTE.load(std::sync::atomic::Ordering::Relaxed)
}
pub fn set_shitter_precompute_enabled(enabled: bool) {
    SHITTER_PRECOMPUTE.store(enabled, std::sync::atomic::Ordering::Relaxed);
}

// Native Vulkan RGB565 swapchain A/B. No offscreen conversion or resolution change.
static RGB565_REQUESTED: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
static RGB565_EFFECTIVE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn rgb565_requested() -> u8 {
    RGB565_REQUESTED.load(std::sync::atomic::Ordering::Relaxed)
}

pub fn set_rgb565_requested(mode: u8) {
    RGB565_REQUESTED.store(mode.min(1), std::sync::atomic::Ordering::Relaxed);
}

pub fn rgb565_effective() -> bool {
    RGB565_EFFECTIVE.load(std::sync::atomic::Ordering::Relaxed)
}

static COMPETITIVE_AB_MODE: std::sync::atomic::AtomicU32 =
    std::sync::atomic::AtomicU32::new(0);

pub fn competitive_ab_mode() -> u32 {
    if world_visibility_debug_allowed() {
        COMPETITIVE_AB_MODE.load(std::sync::atomic::Ordering::Relaxed)
    } else { 0 }
}

pub fn set_competitive_ab_mode(mode: u32) {
    COMPETITIVE_AB_MODE.store(mode.min(competitive_probe::MAX_MODE), std::sync::atomic::Ordering::Relaxed);
}

// Bitmask experiments start at mode 16. Values 0..15 keep their exact
// historic meanings; 16 is another unmodified baseline. For independent
// probes set `r_competitiveAB` to 16 + one bit, or combine bits by addition.
// These are diagnostic skip switches, NOT recommended multiplayer defaults.
pub mod competitive_probe {
    pub const BASE: u32 = 16;
    pub const PVS: u32 = 1 << 0;
    pub const AUTO4: u32 = 1 << 1;
    pub const INLINE_PVS: u32 = 1 << 2;
    pub const PATCH_LOD: u32 = 1 << 3;
    pub const BSP_MODEL_LOD: u32 = 1 << 4;
    pub const LEGACY_DLIGHT_LISTS: u32 = 1 << 5;
    pub const ACTIVE_CULL_UPLOAD: u32 = 1 << 6;
    pub const GRASS: u32 = 1 << 7;
    pub const SURFACE_SPRITES: u32 = 1 << 8;
    pub const CPU_COMPACTION: u32 = 1 << 9;
    pub const WORLD_SORT: u32 = 1 << 10;
    pub const FACE_CULL: u32 = 1 << 11;
    pub const WORLD_DRAW: u32 = 1 << 12;
    pub const WORLD_PREP_AND_DRAW: u32 = 1 << 13;
    pub const DYNAMIC_MODELS: u32 = 1 << 14;
    pub const CLIENT_FX: u32 = 1 << 15;
    pub const HUD: u32 = 1 << 16;
    pub const SUN_BAKE_SYNC: u32 = 1 << 17;
    pub const SKY_PORTAL: u32 = 1 << 18;
    pub const WORLD_FLARES: u32 = 1 << 19;
    pub const NATIVE_OCEAN: u32 = 1 << 20;
    pub const ACQUIRE_ONLY: u32 = 1 << 21;
    pub const FORCE_FAST_SKY: u32 = 1 << 22;
    pub const CPU_VISIBILITY_ONLY: u32 = 1 << 23;
    pub const BSP_ONE_STAGE: u32 = 1 << 24;
    pub const BSP_ONE_TEXTURE: u32 = 1 << 25;
    pub const BSP_FLAT: u32 = 1 << 26;
    pub const HIDE_BSP_PROPS: u32 = 1 << 27;
    pub const HIDE_TRANSPARENT: u32 = 1 << 28;
    pub const SHADOW_PASSES: u32 = 1 << 29;
    pub const PLANAR_REFLECTIONS: u32 = 1 << 30;
    pub const MAX_MODE: u32 = BASE + (1 << 31) - 1;
}

#[inline]
pub fn competitive_probe_mask(mode: u32) -> u32 {
    mode.checked_sub(competitive_probe::BASE).unwrap_or(0)
}



#[cfg(test)]
mod competitive_probe_tests {
    use super::{competitive_probe as p, competitive_probe_mask};

    #[test]
    fn legacy_modes_are_not_mask_probes() {
        for mode in 0..=15 { assert_eq!(competitive_probe_mask(mode), 0); }
        assert_eq!(competitive_probe_mask(16), 0);
    }

    #[test]
    fn independent_and_combined_probe_bits() {
        assert_eq!(competitive_probe_mask(16 + p::PVS), p::PVS);
        assert_eq!(competitive_probe_mask(16 + p::PATCH_LOD), p::PATCH_LOD);
        let combined = p::PVS | p::PATCH_LOD | p::ACTIVE_CULL_UPLOAD;
        assert_eq!(competitive_probe_mask(16 + combined), combined);
        assert_eq!(p::MAX_MODE, 16 + (1 << 31) - 1);
    }
}

// Session-only planar reflection fill A/B: 0 full target, 1 scissor to the
// reflector's screen rectangle, 2 scissor + depth mask of its screen polygon.
static PLANAR_REFLECTION_MASK: std::sync::atomic::AtomicU8 =
    std::sync::atomic::AtomicU8::new(0);

pub fn planar_reflection_mask() -> u8 {
    PLANAR_REFLECTION_MASK.load(std::sync::atomic::Ordering::Relaxed)
}

pub fn set_planar_reflection_mask(mode: u8) {
    PLANAR_REFLECTION_MASK.store(mode.min(2), std::sync::atomic::Ordering::Relaxed);
}
// Narrow trace flag bridge for ocean startup instrumentation.
pub fn first_world_frame_trace() -> bool {
    diagnostics::perf_capture::first_world_frame_trace()
}
use api::{FrameInfo, RenderError};
use crate::ui::GlowMode;
use frame::plan::FramePlan;
use lighting::legacy_dlights::legacy_dlight_runs_for_batch;
use visibility::face_plane::{
    authored_face_runs, batch_face_plane_rejected, draw_partial_face_batch, face_plane_selection,
    merged_face_plane, merged_face_runs, packed_face_plane, selection_stats, FacePlaneSelection, RunCull,
};
use overlay::ScreenFxBatch;
use frametime_graph::FrameTimeGraph;
use world::deferred_bundles::{DeferredCommand, DeferredResources, DeferredWorldBundles};
use world::videos::{Mp4Video, RoqWorker, VideoDecoder, WorldVideoPlayer};
pub mod ao_fields;
pub mod api;
pub mod bindings;
pub mod capture;
pub mod photo_capture;
pub mod view_projection;
pub use photo_capture::{PhotoOptions, PhotoProjection, PhotoCaptureRequest};
pub mod companion;
pub mod context;
pub mod collision_world;
pub mod diagnostics;
pub mod environment;

/// Toward the sun Ponlai's sky draws at an engine hour (upstream DayCycle.ts), renderer frame.
pub fn ponlai_sun_toward(hour: f32) -> [f64; 3] {
    let mut clock = environment::ponlai::day_cycle::DayCycle::default();
    if clock.set_engine_hour(hour).is_err() { return [0.0, 1.0, 0.0]; }
    clock.snapshot().sun_dir
}
pub mod dive_lamp;
pub mod ninja_blood;
mod saber_melt;
mod aurora;
mod heat_haze;
pub mod ninja_fire;
pub mod ninja_hvol;
pub mod ninja_snow_volume;
mod snow_clouds;
pub mod ninja_snow_berm;
pub mod ninja_lava;
pub mod ninja_lava_steam;
pub mod frame;
pub mod marine_fish;
pub mod frametime_graph;
pub mod glass;
pub mod initialize;
mod startup_jobs;
pub(crate) use startup_jobs::both;
#[cfg(feature = "nvidia-dlss")]
pub mod dlss;
#[cfg(not(feature = "nvidia-dlss"))]
#[path = "renderer/dlss_off.rs"]
pub mod dlss;
pub mod gpu_adapter;
pub mod input_diagnostic;

#[cfg(target_os = "windows")]
pub fn input_diag_win32_message(message: *const std::ffi::c_void) {
    input_diagnostic::record_win32_message(message);
}

pub mod lighting;
pub mod light_bench;
pub mod live_river;
pub mod fluid_spawn;
pub mod models;
pub use models::static_impostors::{static_impostors_ready, MAX_LAYERS as STATIC_IMPOSTOR_MAX_LAYERS};
pub mod neon_menu;
pub mod screen_slang;
mod compute_layouts;
pub(crate) mod slang_source;
pub mod overlay;
pub mod chat_emoji;
pub mod unicode_fonts;
pub mod ui_gamma;
pub mod ui_slang;
pub mod portal_depth;
pub mod post;
pub mod reflections;
pub mod render_thread;
pub mod shared_present_probe;
pub mod sparse_r8;
pub mod static_ao;
pub mod spectator_highlight;
pub mod stream_output;
pub mod studio_entity_mask;
pub mod targets;
pub mod texture_compression;
pub mod textures;
pub mod image_cache;
pub mod studio_lens;
pub use studio_lens::StudioLens;
pub use ninja_lava::{slime_source_hints, set_slime_source_hints, slime_color, set_slime_color};
pub use ninja_lava::{slime_enabled, set_slime_enabled, slime_bubbles, set_slime_bubbles, slime_emission, set_slime_emission};
pub use ninja_lava::{upwelling as lava_upwelling, set_upwelling as set_lava_upwelling,
    bubbles as lava_bubbles, set_bubbles as set_lava_bubbles,
    spurt_enabled as lava_spurt_enabled, set_spurt_enabled as set_lava_spurt_enabled,
    spurt_debug_mode as lava_spurt_debug_mode, set_spurt_debug_mode as set_lava_spurt_debug_mode,
    crust_flow as lava_crust_flow, set_crust_flow as set_lava_crust_flow,
    crust_viscosity as lava_crust_viscosity, set_crust_viscosity as set_lava_crust_viscosity};
pub use ninja_lava::trail::set_enhanced as set_lava_enhanced_wake;
pub use ninja_lava::lights::{mode as lava_lights_mode, set_mode as set_lava_lights_mode,
    scale as lava_light_scale, set_scale as set_lava_light_scale};
pub use ninja_lava_steam::{enabled as lava_steam_enabled, set_enabled as set_lava_steam_enabled};
pub use heat_haze::{saber_strength as saber_heat_haze, set_saber_strength as set_saber_heat_haze,
    lava::{enabled as lava_haze_enabled, set_enabled as set_lava_haze_enabled,
        debug_mode as lava_haze_debug_mode, set_debug_mode as set_lava_haze_debug_mode}};
pub use ninja_hvol::{temporal_enabled as hvol_temporal_enabled, set_temporal_enabled as set_hvol_temporal_enabled};
pub use world::shader_input::prepare_capsule_stage as prepare_slang_stage;
pub use world::shader_input::prepare_slotted_stage as prepare_slotted_slang_stage;
/// The water, river and Fluid Ninja crates name their Slang sources; compiling and caching them is the client's job.
pub fn install_shader_hosts() {
    use crate::slang_runtime::Stage;
    blue_water_gpu::shader_host::install(|device, source, entry, stage| {
        compile_host_slang(device, source, entry, match stage {
            blue_water_gpu::shader_host::Stage::Vertex => Stage::Vertex,
            blue_water_gpu::shader_host::Stage::Fragment => Stage::Fragment,
            blue_water_gpu::shader_host::Stage::Compute => Stage::Compute,
        })
    });
    egui_wgpu::install_stages(|device, entry, stage| {
        let stage = if stage == wgpu::ShaderStages::VERTEX { Stage::Vertex } else { Stage::Fragment };
        compile_host_slang(device, slang_source::slang_file!("post_ui/egui"), entry, stage)
            .unwrap_or_else(|error| panic!("egui shader {entry}: {error}"))
    });
    jka_ninja::slang_host::install(|device, source, entry, stage| {
        compile_host_slang(device, source, entry, match stage {
            jka_ninja::slang_host::Stage::Vertex => Stage::Vertex,
            jka_ninja::slang_host::Stage::Fragment => Stage::Fragment,
            jka_ninja::slang_host::Stage::Compute => Stage::Compute,
        })
    });
}

/// A Slang source whose bindings are numbered as in the caller's explicit bind group layouts.
pub fn compile_host_slang(device: &wgpu::Device, source: &str, entry: &str,
                          stage: crate::slang_runtime::Stage) -> Result<wgpu::ShaderModule, String> {
    let source = screen_slang::compose(source);
    world::shader_input::prepare_source_numbered_stage(device, &source, entry, stage)
}
pub use ninja_fire::lava_embers::{mode as lava_embers_mode, set_mode as set_lava_embers_mode};
pub mod brightness;
pub mod brightness_settings;
pub mod uniforms;
pub mod visibility;
pub mod world;
pub mod world_flares;
use api::{
    dynamic_model_writes_depth, Ghoul2RtInputVertex, LegacyDlightPerfStats, RenderBatchTiming,
    DYNAMIC_MODEL_ALPHA_ORDER, DYNAMIC_MODEL_VERTEX_WORDS, MAX_CLOUD_FOREGROUND_BLADES,
};
pub use api::{
    ClientFramePerf, ClothGpuCollider, ClothGpuFrame, ClothGpuGarment, ClothGpuSurface, ClothGpuTuning, UnifiedClothSettings,
    CloudForegroundBlade, CompanionId, CompanionSceneView, DynamicModelAlphaMode,
    DynamicModelSurface, DynamicModelVertex, DynamicWireframeClass, EguiRenderData, ModelGeometrySource,
    CapsuleProxyMesh, CapsuleProxySource,
    FxGpuSpriteInstance, FxGpuSprites, FxGpuResidentSprites, FxGpuResidentFrame, Ghoul2GpuBone, Ghoul2GpuSkinning, Ghoul2GpuVertex, ModelDeform, Ghoul2SkinGore, GlmAoGroup, GlmAoSource,
    InlineModelInstance, InspectorEntityHint, PostEffects, RayTracedRigidInstance, RenderCommand, SunBakeStage,
    BakedSunAutoStatus, BakedSunDirectionStatus,
    RenderSnapshot, StaticImpostorAtlas, StaticImpostorFrame, StaticImpostorInstance, StaticPropFrame, StaticPropSet, StaticPropSurface, VisibilityDebugPolicy, FrontendSceneToken, TileCostCommand, ScreenshotFormat, SourceMaterialParams, SpectatorHighlight,
    StudioSourceFrame, StudioSceneFrame, StudioSceneLighting,
    SpectatorHighlightTeam, TransientLight,
    PBR_PROFILE_COMPANION_SAMPLER_TRILINEAR, PBR_PROFILE_MATERIALS, PBR_PROFILE_PARALLAX_OCCLUSION,
    PBR_PROFILE_POM_ADAPTIVE_STEPS, PBR_PROFILE_POM_MIP_AWARE, PBR_PROFILE_SHARED_MATERIAL_EVAL,
    PBR_PROFILE_SHARED_TANGENT_FRAME, PBR_PROFILE_VERTEX_LIGHTGRID,
};
use bindings::{
    comparison_sampler_entry, cube_texture_entry, depth_array_texture_entry,
    depth_cube_array_texture_entry, depth_texture_entry, nonfiltering_sampler_entry, sampler_entry,
    sampler_entry_stages, storage_buffer_entry, texture_2d_array_entry, texture_3d_entry,
    texture_3d_entry_stages, texture_entry, texture_entry_stages, unfilterable_texture_entry,
    unfilterable_texture_entry_stages, uniform_entry,
};
use capture::{
    encode_screenshot_job, ScreenshotDestination, ScreenshotEncodeJob, ScreenshotReadbackBuffer,
};
use companion::{CompanionRenderThread, CompanionSceneFrame};
use context::{dlss_jitter, no_vsync_mode, supported_msaa, temporal_jitter};
use diagnostics::debug_geometry::{
    create_hud_extension_pipeline, create_screen_fx_pipeline, create_surface_inspector_pipeline,
    create_ui_pipeline, DebugVolumeRenderer,
};
#[cfg(test)]
use diagnostics::debug_geometry::{sun_ray_vertices, SUN_RAY_LENGTH};
use diagnostics::inspector::{inspector_texture_meta, InspectorTextureMeta, InspectorVertex};
use diagnostics::profiling::{
    GpuPass, GpuProfiler, CULL_DIAGNOSTIC_COUNTER_BYTES, CULL_DIAGNOSTIC_READBACK_SLOTS,
};
/// `gputilecost` scissor hooks for passes encoded outside `crate::renderer`.
pub use diagnostics::tile_cost::{
    constrain as tile_probe_constrain, scissor as tile_probe_scissor, scissor_surface as tile_probe_scissor_surface,
};
use environment::clouds::{create_cloud_fallback_resources, CloudNoiseResources};
use environment::fog::create_world_froxel_bind_group;
use environment::snow::{
    create_snow_shell_gpu, draw_snow_shell, gpu_vertex_key,
    snow_shell_draw_near_center, SnowShellGpu,
};
use environment::surface_sprites::{
    ghoul2_specular_light, ghoul2_specular_viewer, PreparedSurfaceSpriteEffects,
    SurfaceSpriteEffectGpu, SurfaceSpriteEffectRenderer, DYNAMIC_MODEL_VERTEX_ATTRIBUTES,
    FX_GPU_SPRITE_INSTANCE_ATTRIBUTES, GHOUL2_GPU_VERTEX_ATTRIBUTES,
    RT_RECEIVER_RAW_COLOR_ATTRIBUTES, RT_RECEIVER_RAW_COLOR_LOCATION,
};
use environment::water::{
    is_upward_water_face, ocean_surface_key, water_surface_extent, OceanVisibility,
};
use frame::early_submit::EarlyPresentTarget;
use frame::studio_transition::StudioTransitionGpu;
use frame::late_latch::{sample_view_rotation, LatestViewState, ViewSampleMeasurement};
use input_diagnostic::{
    InputDiagFrameSample, InputDiagLatchPhase, InputDiagRendererMetadata, InputDiagnostic,
};
pub use frame::late_latch::{InputLatencySample, ViewLatchMode};
use lighting::cascades::{bevy_cascade_bounds, bevy_cascade_shadow_matrices};
use lighting::entity_shadows::EntityShadowState;
use lighting::legacy_dlights::{
    barycentric_coordinates, legacy_dlight_diagnostic, legacy_dlight_surface_mask, ray_hits_aabb,
    vertex_dlight_cpu,
};
use lighting::local_shadows::{
    aabb_behind_plane, aabb_intersects_clip_frustum, aabb_intersects_shadow_frustum,
    aabb_screen_rect,
    create_local_shadow_resources, gpu_point_lights,
};
use lighting::ray_tracing::{
    create_rt_receiver_bind_group, create_shadow_receiver_bind_group,
    rt_alpha_mask_source_from_gpu_vertices,
    rt_glass_source_from_gpu_vertices,
    RayTracedRigidMeshKey, RayTracedShadowResources, RtAlphaMaskSource, RtAlphaVertexGpu,
};
#[cfg(test)]
use lighting::ray_tracing::{
    create_ray_traced_shadow_receiver_layout,
    rt_alpha_dynamic_material, rt_alpha_empty_buffer_descriptor, rt_alpha_ensure_dynamic_texture,
    rt_alpha_texture_key, RtAlphaGeometryGpu, RtAlphaMaterialGpu,
    RtAlphaTextureGpu,
};
use lighting::shadow_resources::{
    create_shadow_mask_pipeline, create_shadow_pipeline, create_shadow_resources,
    create_shadow_translucent_pipeline, create_sky_admission_pipeline, LocalShadowCacheEntry,
    LocalShadowResources, ShadowResources,
};
use lighting::upload::{upload_reflection_probes, upload_static_light_grid, upload_voxel_probe_gi};
use models::pipelines::{
    create_reflection_world_pipeline, create_world_pipeline,
    create_companion_world_pipeline, create_world_pipeline_specialized, create_world_wireframe_pipeline,
    world_base_fragment_entry,
    project_blob_shadow_mark,
};
pub use models::types::{EntityLegacyFog, EntityWeather};
use models::types::{
    sample_entity_classic_light, DynamicEntityLightingUniform,
    DynamicGpuTexture, DynamicModelRenderer, DynamicPreparedDraw, EntityDlight, EntityLightMemo,
    EntitySunRelight, MAX_ENTITY_DLIGHTS,
    FxGpuSpritePreparedDraw, Ghoul2GpuDrawUniform, Ghoul2GpuMesh, Ghoul2PendingDraw,
    Ghoul2PreparedDraw, Ghoul2RtComputeBatch, Ghoul2RtComputeMesh, Ghoul2RtSkinningResources,
    RayTracedSkinnedMeshKey, RayTracedSkinnedPrepared, source_fresnel, source_phong,
    BLOB_MARK_PROJECTION, BLOB_MARK_SURFACE_LIFT,
};
use overlay::{
    empty_ui_font_texture, load_ui_font_texture, load_ui_loading_texture,
    load_studio_overlay_font, load_ui_clean_font, load_ui_unknown_map_texture, PendingUiLevelshot,
    ScreenFxTexture,
};
use post::bindings::{
    create_auto_exposure_bind_group, create_bloom_bind_groups, create_dof_bind_group,
    create_gamma_post_bind_group, create_post_bind_group,
    create_ssao_temporal_bind_groups, create_ssr_temporal_bind_groups,
};
use post::color_lut::create_color_lut_texture;
use post::crt::CrtResources;
use post::pipelines::{
    create_bloom_pipeline,
    create_cull_debug_pipeline, create_dof_pipeline, create_gamma_post_pipeline,
    create_planar_debug_pipeline, create_post_pipeline, create_post_pipeline_for, create_rain_post_pipeline,
    create_legacy_global_fog_pipeline,
    create_ssao_temporal_pipeline,
    create_ssr_temporal_pipeline, create_ssr_visibility_resources, create_taa_post_pipeline,
    create_wireframe_pipeline, wireframe_cull_slot,
};
use post::targets::{
    create_bloom_pyramid, create_dof_target, create_temporal_ssao_history,
    create_temporal_ssr_history,
};
#[cfg(test)]
use reflections::planar::projected_planar_importance;
#[cfg(test)]
use reflections::planar::reflection_matrix;
use reflections::planar::{
    collect_planar_reflectors, create_planar_reflection_resources, select_planar_reflection_views,
};
pub use render_thread::{RenderThread, STUDIO_SCENE_OUT_OF_GPU_MEMORY};
use spectator_highlight::SpectatorHighlightResources;
use static_ao::bake::{
    collect_static_ao_lightmap_triangles, collect_static_ao_render_facing, collect_static_ao_render_triangles,
    collect_static_ao_vertex_receivers, run_static_ao_worker,
};
use static_ao::bvh::{
    static_ao_hq_visibility, static_ao_worker_count, StaticAoBvh,
};
use static_ao::types::{
    StaticAoJobControl, StaticAoJobKey, StaticAoLightmapTriangle, StaticAoPendingJob,
    StaticAoRenderTriangle, StaticAoTexelSample, StaticAoTraceTriangle, StaticAoWorkerResult,
    StaticAoWorkerUpdate, StaticAoWorldSource,
};
use targets::{
    create_menu_backdrop_resources, create_targets, BloomPyramid, CompanionSceneSlot,
    CompanionSceneTarget, DofTarget, MenuBackdropResources, RenderTargets, TemporalSsaoHistory,
    TemporalSsrHistory, COMPANION_SCENE_FRAME_INTERVAL, COMPANION_SCENE_RING_SIZE,
};
use textures::{
    create_texture_sampler, gpu_blend_factor,
    load_ui_key_atlas, timed_init_step, try_load_texture_asset,
    try_load_texture_asset_from_search_path, try_load_ui_font_asset, upload_texture,
    upload_texture_picmip, GpuImage, encoded_view_format,
};
use uniforms::{
    transient_light_gpu, transient_light_samples, AutoExposureState, AutoExposureUniform,
    CameraUniform, CloudHistoryKey, CloudLayerSettings, CloudRenderSettings, CloudSunSettings,
    DofUniform, DrawIndexedIndirectArgs, GammaPostUniform, GpuCullRecord, GpuCullSettings,
    GpuPointLight, IrradianceVolumeUniform, LightingSettings, MaterialUniform, PbrSettings,
    PlanarReflectionUniform, PostAaSettings, PostCameraFxSettings, PostCloudShadowSettings,
    PostCloudShapingSettings, PostCloudSkyAmbientSettings, PostCloudTemporalSettings,
    PostCloudTemporalTuningSettings, PostCloudVariationSettings, PostCloudWindSettings,
    PostColorSettings, PostFilmSettings, PostGrainSettings, PostSceneSettings, PostUniform,
    ShadowCasterUniform, ShadowReceiverUniform, SsaoTemporalUniform, SsrTemporalUniform,
    StaticLightGridUniform, VoxelProbeGiUniform, ENTITY_SHADOW_CAMERAS,
    ENTITY_SHADOW_MAX_STRENGTH, ENTITY_SHADOW_MIN_ELEVATION, ENTITY_SHADOW_RADIUS,
    ENTITY_SHADOW_SMOOTHING_SECONDS,
};
use visibility::bindings::{
    create_cull_debug_bind_group, create_gpu_cull_bind_group, create_hiz_build_bind_group,
    create_hiz_reduce_bind_groups,
};
use visibility::compaction::{
    auto4_accept_collapse, instantiate_portal_draw_plans, Auto4CollapseCache, Auto4CollapseRequest,
    Auto4CollapseWorker, Auto4GeometryState, Auto4Instance, Auto4PlanStats, IndexedGeometryBuilder,
};
use visibility::pvs::{
    active_batch_selection, ActiveBatchSelection, batch_area_visible, effective_area_mask, legacy_dlight_batch_selection,
    refresh_auto4_lazy_collapse, update_active_cull_indices, update_visibility,
    visible_batches_by_cluster, sky_reachability_by_cluster,
};
use visibility::readback::CullDiagnosticsReadback;
use visibility::settings::{fast_sky_clear_color, world_blend_probe_bucket, world_stage_probe_excludes};
use world::bindings::{
    advance_world_animations, build_world_animation, create_fast_world_bind_group,
    create_world_bind_group, rebuild_world_bind_groups,
};
use world::detail_textures::{
    auto_detail_fallback_index, build_auto_detail_by_base_texture, detail_texture_for_source,
    required_auto_detail_indices, AUTO_DETAIL_ENABLED_BIT, AUTO_DETAIL_TEXTURE_FILES,
};
use world::draw::{
    average_skybox_color, claim_ocean_clipmap, draw_world_batch, draw_world_batch_secondary, secondary_batch_range, inspector_index_range,
    ocean_suppresses_batch, hidden_bsp_model_surface,
};
use world::geometry::{
    build_draw_compaction_groups, make_cull_record, posed_inline_vertices, same_draw_state,
};
#[cfg(test)]
use world::inline_models::plan_inline_runs;
use world::inline_models::{
    hidden_inline_batch, inline_run_fog_depth, inline_stage_info, pack_inline_draws, InlineDrawScratch,
};
use world::pipelines::{
    create_depth_prepass_mask_pipeline, create_depth_prepass_pipeline,
    create_depth_prepass_mask_pipeline_with_entry, create_depth_prepass_pipeline_with_entry,
    create_entity_prepass_pipeline, create_entity_rain_prepass_pipeline,
    create_entity_shadow_pipeline, create_hiz_prepass_pipeline,
    create_rain_depth_prepass_pipeline,
    create_world_pipeline_variant_from_plan, create_shader_complexity_pipelines, legacy_dlight_receives,
    WorldPipelineReuseCatalog,
    legacy_fog_pass_jobs, material_uniform, ocean_pipeline_key, same_world_surface,
    material_specialization_eligible, material_specialization_jobs,
    is_sky_cloud_stage,
};
#[cfg(test)]
use world::pipelines::{WorldPassPipelineIdentity, WorldPipelinePass};
use world::types::{
    FacePlaneRun, GpuReflectionProbe, InlineModelGpu, LegacyDlightRun, PlanarReflectionResources,
    PlanarReflectionView, PlanarReflector, PlanarReflectorKind, ReflectionProbeGpuSet,
    OceanPromotionDecision,
    StaticLightGridGpu, UniformArena, UniformSlot, VoxelProbeGiGpu, WorldBatch, WorldBatchSet,
    WorldPipelineBinding,
    WorldAnimationFrame, WorldBatchAnimation,
    WorldDrawGroup, WorldGpu, WorldPipelineCompilePlan, WorldPipelineVariant,
    STATIC_AO_ADAPTIVE_MAX_CENTER_ERROR, STATIC_AO_ADAPTIVE_MAX_VISIBILITY_RANGE,
    STATIC_AO_ADAPTIVE_MIN_NORMAL_DOT, STATIC_AO_BVH_LEAF_TRIANGLES, STATIC_AO_RADIUS, STATIC_AO_LIGHTMAP_BIAS,
    STATIC_AO_VERTEX_BIAS,
};
use world::upload::build_world;
use world::variants::{
    MaterialFragmentKey, WorldShaderVariantKey,
};

#[path = "renderer/lighting/rt_models.rs"]
pub mod rt_models;
#[path = "renderer/lighting/rt_receiver.rs"]
pub mod rt_receiver;
#[cfg(test)]
#[path = "renderer/tests/shader_audit.rs"]
pub mod shader_audit;

use crate::{
    camera::{late_latch_third_person_view, Camera, ThirdPersonLateLatchView},
    color_lut,
    fx::draw::FxBlend,
    grass::{GrassDrawStats, GrassMapGpu, GrassPreparedDraw, GrassRenderer},
    jump_shade::JumpShadeState,
    materials::{BlendFactor, BlendFunc, CullMode, TextureData},
    pipeline_jobs::{hash_config as pipeline_hash, PipelineJobKey, PipelineJobManager},
    runtime::{
        RenderStats, ScreenshotOutput, SurfaceInspectorInfo, SurfaceInspectorSection, UserEvent,
        WorldUploadTimings,
    },
    scene::{
        self, BlendMode, DirectionalSun, DrawBatch, DrawClass, GpuVertex, PipelineKey, PreparedMap,
        PreparedPortalDrawPlan, PreparedPortalPlanBatchRef,
    },
    surface_deformation::{
        SurfaceDeformationGpu, SurfaceDeformationStamp, SNOW_SHELL_CHUNK_SIZE,
        SNOW_SHELL_DRAW_RADIUS, SNOW_SHELL_TESSELLATION,
    },
    ui::{
        self, CloudRenderResolution, CloudType, ColorLutPreset, CullDebugMode,
        DlssMode, DlssModel, DofMode, DofQuality, DynamicLightsMode, DynamicShadowsMode, EntityAmbientLightingMode,
        FogMode, FootprintMode, Ghoul2BatchMode, Ghoul2SkinningMode,
        PlanarReflectionDebugMode, PlanarReflectionMode, PuddleQuality, PvsMode, RainIntensity,
        ReflectionQuality, RendererBackend, SunVisibilityMode, TextureFilter, UiSnapshot, UiVertex,
        VsyncMode,
    },
    weather::{self, FroxelUniform, WeatherOcclusionCache, WeatherSurfaceUniform, WeatherSystem},
};
use bytemuck::{Pod, Zeroable};
use futures_lite::future::block_on;
use glam::{Mat4, Vec2, Vec3, Vec4};
use jka_assets::{
    bsp::MATERIAL_SNOW,
    pk3::AssetSearchPath,
    shader::{AlphaGen, RgbGen, TcGen, TcMod},
};
use std::{
    collections::{hash_map::Entry, BTreeMap, BTreeSet, HashMap, HashSet, VecDeque},
    hash::{Hash, Hasher},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering},
        mpsc::{self, Receiver, Sender, TryRecvError},
        Arc, Mutex, OnceLock,
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};
use wgpu::util::DeviceExt;
use winit::{dpi::PhysicalSize, event_loop::EventLoopProxy, window::Window};

// Real GPU depth attachment bit-depth A/B; NOT a shader quantization test.
// Changing requested mode does not affect the active device or its pipelines.
// The effective format is selected only during renderer initialization.
static IGPU_DEPTH_REQUESTED: std::sync::atomic::AtomicU8 =
    std::sync::atomic::AtomicU8::new(0);
static IGPU_DEPTH_EFFECTIVE: std::sync::atomic::AtomicU8 =
    std::sync::atomic::AtomicU8::new(0);

pub fn igpu_depth_requested() -> u8 {
    IGPU_DEPTH_REQUESTED.load(Ordering::Acquire)
}

pub fn set_igpu_depth_requested(mode: u8) {
    IGPU_DEPTH_REQUESTED.store(mode.min(1), Ordering::Release);
}

fn depth_format() -> wgpu::TextureFormat {
    match IGPU_DEPTH_EFFECTIVE.load(Ordering::Acquire) {
        1 => wgpu::TextureFormat::Depth16Unorm,
        _ => wgpu::TextureFormat::Depth32Float,
    }
}

fn configure_igpu_depth_ab(adapter: &wgpu::Adapter) {
    let requested = igpu_depth_requested();
    let requested_format = match requested {
        1 => wgpu::TextureFormat::Depth16Unorm,
        _ => wgpu::TextureFormat::Depth32Float,
    };
    // Every scene depth texture is both renderable and sampleable.
    let usages = adapter.get_texture_format_features(requested_format).allowed_usages;
    // Cached sky-depth layers are also copied between depth textures.
    let required = wgpu::TextureUsages::RENDER_ATTACHMENT
        | wgpu::TextureUsages::TEXTURE_BINDING
        | wgpu::TextureUsages::COPY_SRC
        | wgpu::TextureUsages::COPY_DST;
    let effective = if usages.contains(required) { requested } else { 0 };
    IGPU_DEPTH_EFFECTIVE.store(effective, Ordering::Release);
    eprintln!(
        "[IGPU DEPTH A/B] requested={} effective={} depth={:?} bits_nominal={} fallback={} (direct SDR color unchanged)",
        requested, effective, depth_format(),
        if effective == 1 { 16 } else { 32 },
        requested != effective,
    );
}


const UI_BUFFER_BYTES: u64 = 4 * 1024 * 1024;
// Hot gameplay HUD and short-lived chat/center-print geometry are isolated from
// the retained UI. These buffers are intentionally small; a normal frame uses
// only a few hundred vertices.
const UI_DYNAMIC_BUFFER_BYTES: u64 = 512 * 1024;
const UI_TRANSIENT_BUFFER_BYTES: u64 = 1024 * 1024;
const SCREEN_FX_BUFFER_BYTES: u64 = 64 * 1024;
const UI_ICON_SHADER_MAX_VERTICES: usize = 16_384;
const ENEMY_ICON_SHADER_MAX_VERTICES: usize = 64 * 6;
const UI_SHADER_MAX_VERTICES: usize = UI_ICON_SHADER_MAX_VERTICES + ENEMY_ICON_SHADER_MAX_VERTICES;
// AUTO physically collapses non-contiguous per-cluster recipes lazily. The GPU
// index buffer reserves at most this much extra space; LRU eviction keeps custom
// maps with thousands of clusters from multiplying index memory without bound.
const AUTO4_COLLAPSE_CACHE_BYTES: u64 = 64 * 1024 * 1024;
const AUTO4_COLLAPSE_QUEUE_DEPTH: usize = 64;
const CLUSTER_X: u32 = 16;
const CLUSTER_Y: u32 = 9;
const CLUSTER_Z: u32 = 24;
const CLUSTER_COUNT: u32 = CLUSTER_X * CLUSTER_Y * CLUSTER_Z;
const MAX_CLUSTER_LIGHTS: u32 = 64;
// Fully Realtime lights every fixture per pixel, and merged area fixtures
// add their q3map2 pieces; clusters cull this list per tile.
const MAX_DYNAMIC_LIGHTS: usize = 512;
const MAX_LOCAL_SHADOW_LIGHTS: usize = 4;
const LOCAL_SHADOW_CACHE_SLOTS: usize = 8;
const LOCAL_SHADOW_MAP_SIZE: u32 = 512;
/// `camera_water_surface` / `PostUniform::underwater` value for a camera that is not submerged.
pub const NO_WATER_SURFACE: f32 = -1.0e30;

/// The camera against the water, classified once per frame (`classify_camera_water`) for every consumer.
/// Whole-screen effects (underwater blur, tint, fog, DOF) switch on `Submerged`, i.e. `camera_water_surface`;
/// work that changes only submerged pixels (the underwater pass) may skip `Air` alone.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CameraWater {
    /// No fresh eye solve: consumers keep their own conservative bounds.
    #[default]
    Unknown,
    /// The near plane stands clearly above pool `slot`'s surface, allowing for the sample's age.
    Air { slot: usize },
    /// Above the surface but within that allowance: the near plane may reach the water.
    Near,
    /// The eye is inside a water volume (`camera_water_surface` is its top).
    Submerged,
}
const LOCAL_SHADOW_NEAR: f32 = 4.0;
const LOCAL_SHADOW_RESELECT_DISTANCE: f32 = 192.0;
const LOCAL_SHADOW_HYSTERESIS: f32 = 1.35;
const SHADOW_CASCADES: usize = 4;
const SHADOW_MAP_SIZE: u32 = 2048;
// BSP compilers keep only the faces visible from playable space, so a roof or
// ceiling is very often a single face that points down into the room. From the
// sun's side that face is a back face: culling it would let sunlight straight
// through the map's own geometry. Sun casters therefore draw both sides.
const SHADOW_CASTER_CULL: Option<wgpu::Face> = None;
// Bevy 0.19.1 CascadeShadowConfig::default() uses 0.1 / 10.0 / 150.0.
// This renderer already treats 64 JKA units as one metre for weather/world effects,
// so only the unit conversion is applied here; the Bevy cascade ratios are unchanged.
const JKA_UNITS_PER_METER: f32 = 64.0;
const BEVY_CSM_MINIMUM_DISTANCE: f32 = 0.1 * JKA_UNITS_PER_METER;
const BEVY_CSM_FIRST_FAR_BOUND: f32 = 10.0 * JKA_UNITS_PER_METER;
const BEVY_CSM_MAXIMUM_DISTANCE: f32 = 150.0 * JKA_UNITS_PER_METER;
const BEVY_CSM_OVERLAP_PROPORTION: f32 = 0.20;
const BEVY_CSM_SHADOW_DEPTH_BIAS: f32 = 0.02;
const BEVY_CSM_SHADOW_NORMAL_BIAS: f32 = 1.8;
// Dynamic RT casters are deliberately bounded. Static BSP plus inline movers
// occupy fixed slots first; ordinary rigid entities use the remaining tail.
// This avoids allowing an effects-heavy custom server to turn one shadow mode
// into an unbounded TLAS build.
const RT_DYNAMIC_TLAS_INSTANCE_BUDGET: usize = 1024;
const RT_RIGID_BLAS_CACHE_LIMIT: usize = 2048;
const RT_SKINNED_BLAS_CACHE_LIMIT: usize = 2048;
/// Side of the cloud march's interleave block: one texel in grid x grid is
/// marched per frame. Shared by the post uniform and the march viewport.
const CLOUD_INTERLEAVE_GRID: u32 = 2;
const FALLBACK_SUN_DIRECTION: [f32; 3] = [-0.38, -0.84, -0.39];
const FALLBACK_SUN_COLOR: [f32; 3] = [0.57735026, 0.57735026, 0.57735026];
const FALLBACK_SUN_INTENSITY: f32 = 250.0;
const PLANAR_AUTHORED_SCALE_DIVISOR: u32 = 1;
const PLANAR_ENVIRONMENT_SCALE_DIVISOR: u32 = 4;
const PLANAR_REFLECTION_SLOTS: usize = 4;
const PLANAR_REFLECTION_HYSTERESIS: f32 = 1.15;
use crate::cloud_wind;

fn camera_depth_clear() -> f32 {
    0.0
}

fn camera_depth_compare() -> wgpu::CompareFunction {
    wgpu::CompareFunction::GreaterEqual
}

/// Depth bias for shaders that author `polygonOffset` (decals, caustic overlays
/// and other surfaces lying coplanar on a wall).
///
/// The engine calls `glPolygonOffset(-1, -2)` with a forward-Z depth buffer,
/// which pulls the surface toward the camera. The camera depth here is
/// reversed-Z (near -> 1, far -> 0) in a Depth32Float buffer, so "toward the
/// camera" is a POSITIVE bias, and a float buffer's bias unit is far finer than
/// a 24-bit fixed-point unit, so it takes many units to cover the difference in
/// rasterised depth between two coplanar triangles. With the sign wrong the
/// overlay lost the depth test to the wall and only survived in triangle-shaped
/// patches where rounding happened to favour it.
fn polygon_offset_depth_bias() -> wgpu::DepthBiasState {
    debug_assert_eq!(camera_depth_compare(), wgpu::CompareFunction::GreaterEqual);
    wgpu::DepthBiasState {
        constant: 16,
        slope_scale: 1.0,
        clamp: 0.0,
    }
}
const VERTEX_ATTRIBUTES: [wgpu::VertexAttribute; 6] = wgpu::vertex_attr_array![
    0 => Float32x3,
    1 => Float32x2,
    2 => Float32x2,
    5 => Float32x3,
    3 => Float32x4,
    4 => Float32
];
const LEGACY_DLIGHT_SURFACE_ID_ATTRIBUTES: [wgpu::VertexAttribute; 1] =
    wgpu::vertex_attr_array![6 => Uint32];
const UI_VERTEX_ATTRIBUTES: [wgpu::VertexAttribute; 4] = wgpu::vertex_attr_array![
    0 => Float32x2,
    1 => Float32x2,
    2 => Unorm8x4,
    3 => Float32
];

fn append_vignette_vertices(vertices: &mut Vec<UiVertex>) {
    // Approximate the old smooth radial post-process with a few interpolated
    // rings. The centre is an actual hole, so the rasterizer does no vignette
    // work there. 32 segments keeps the zero-alpha boundary visually round.
    const SEGMENTS: usize = 32;
    const RADII_NDC: [f32; 5] = [0.56, 0.80, 1.04, 1.28, 1.56];

    let alpha_at_radius = |radius_ndc: f32| {
        let radius_uv = radius_ndc * 0.5;
        let t = ((radius_uv - 0.28) / (0.78 - 0.28)).clamp(0.0, 1.0);
        let edge = t * t * (3.0 - 2.0 * t);
        edge * 0.28
    };
    let make_vertex = |radius: f32, angle: f32| UiVertex {
        position: [angle.cos() * radius, angle.sin() * radius],
        uv: [0.0, 0.0],
        color: UiVertex::pack_color([0.0, 0.0, 0.0, alpha_at_radius(radius)]),
        textured: 0.0,
    };

    for ring in RADII_NDC.windows(2) {
        let inner = ring[0];
        let outer = ring[1];
        for segment in 0..SEGMENTS {
            let a0 = std::f32::consts::TAU * segment as f32 / SEGMENTS as f32;
            let a1 = std::f32::consts::TAU * (segment + 1) as f32 / SEGMENTS as f32;
            let i0 = make_vertex(inner, a0);
            let i1 = make_vertex(inner, a1);
            let o0 = make_vertex(outer, a0);
            let o1 = make_vertex(outer, a1);
            vertices.extend_from_slice(&[i0, o0, o1, i0, o1, i1]);
        }
    }
}

fn env_flag(name: &str) -> bool {
    std::env::var(name).ok().is_some_and(|value| {
        matches!(
            value.trim().to_ascii_lowercase().as_str(),
            "1" | "true" | "yes" | "on"
        )
    })
}

/// A lost device (driver reset/TDR, removed adapter) fails every later WGPU
/// call, but wgpu reports that *only* through the device-lost callback: its
/// error sink maps `ErrorType::DeviceLost` to a silent return, on the grounds
/// that the callback already covers it. Queue writes then hand back `None` with
/// no explanation, and third-party code turns that into a misleading panic -
/// `egui_wgpu` asserts "Failed to create staging buffer for index data" while
/// printing buffer sizes that are perfectly valid. Record the loss here instead
/// so the render loop can stop on the frame it happens and report the real
/// reason.
static DEVICE_LOST: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static DEVICE_LOST_REASON: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

/// Called from the device-lost callback installed in [`Renderer::new`].
fn note_device_lost(detail: String) {
    if let Ok(mut reason) = DEVICE_LOST_REASON.lock() {
        // Only the first loss is diagnostic; later calls describe the fallout.
        if reason.is_none() {
            *reason = Some(detail);
        }
    }
    DEVICE_LOST.store(true, std::sync::atomic::Ordering::Release);
}

/// True when egui draws into an sRGB-aware target. egui's linear-framebuffer
/// shader converts the *premultiplied* vertex RGB gamma->linear but leaves alpha
/// alone, so a translucent white tint `(a,a,a,a)` over-darkens; callers that
/// crossfade a texture must use `egui_alpha_tint` instead.
pub static EGUI_LINEAR_FRAMEBUFFER: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// Premultiplied white tint that composites as `alpha * texture` in linear light
/// regardless of egui's target type (gamma-encode alpha for the RGB channels
/// when egui will linearise them).
pub fn egui_alpha_tint(alpha: f32) -> egui::Color32 {
    let alpha = alpha.clamp(0.0, 1.0);
    let rgb = if EGUI_LINEAR_FRAMEBUFFER.load(std::sync::atomic::Ordering::Relaxed) {
        alpha.powf(1.0 / 2.2)
    } else {
        alpha
    };
    let byte = |v: f32| (v * 255.0).round() as u8;
    egui::Color32::from_rgba_premultiplied(byte(rgb), byte(rgb), byte(rgb), byte(alpha))
}

/// Cleared for every freshly created device so a backend restart starts clean.
fn clear_device_lost() {
    if let Ok(mut reason) = DEVICE_LOST_REASON.lock() {
        *reason = None;
    }
    DEVICE_LOST.store(false, std::sync::atomic::Ordering::Release);
}

fn device_lost() -> bool {
    DEVICE_LOST.load(std::sync::atomic::Ordering::Acquire)
}

fn device_lost_reason() -> String {
    match DEVICE_LOST_REASON.lock() {
        Ok(reason) => reason.as_deref().unwrap_or("unknown reason").to_owned(),
        Err(_) => "unknown reason".to_owned(),
    }
}

pub mod hdr_output;

struct Renderer {
    /// Pipeline is compiled only when collision-only world mode is first used.
    collision_world_pipeline: Option<collision_world::CollisionWorldPipeline>,
    collision_world_job: Option<collision_world::CollisionWorldJob>,
    model_frame_log: crate::model_frame_log::ModelFrameLog,
    base: PathBuf,
    /// Retained so auxiliary surfaces can query capabilities against the same GPU adapter.
    adapter: wgpu::Adapter,
    window: Arc<Window>,
    surface: Arc<wgpu::Surface<'static>>,
    /// Scene renderers share the device, but never acquire/configure/present
    /// the window surface. Their complete normal frame goes into this texture.
    offscreen_output: Option<wgpu::Texture>,
    studio_scenes: HashMap<u64, Box<Renderer>>,
    studio_last_scene: Option<Arc<StudioSceneFrame>>,
    studio_last_depth: bool,
    studio_entity_mask: Option<studio_entity_mask::StudioEntityMask>,
    studio_revision: u64,
    scene_time: Option<f32>,
    // Photo views use frozen exposure and no cross-view visibility history.
    photo_capture_active: bool,
    view_projection_gpu: Option<view_projection::ProjectionGpu>,
    /// CGame's multiplayer/demo serverTime for deterministic native lightning.
    weather_server_time_ms: Option<i32>,
    vanilla_water_tint_time_ms: Option<i32>,
    river_wake_debug_subject: Option<jka_river::river_ninja::WakeDebugSubject>,
    studio_settings_signature: String,
    scene_depth_capture: bool,
    device: wgpu::Device,
    queue: wgpu::Queue,
    image_cache: Arc<image_cache::DeviceImages>,
    pipeline_jobs: PipelineJobManager,
    /// Bounded device-local BSP PSO history; survives world/map replacements.
    world_pipeline_catalog: WorldPipelineReuseCatalog,
    /// Composition format; native HDR surfaces use the separate output selection.
    config: wgpu::SurfaceConfiguration,
    hdr_output: Option<hdr_output::HdrOutput>,
    /// Monotonic counter for every primary-surface configure after creation.
    /// Input diagnostics use this to prove whether focus/resize/present changes
    /// altered surface state between a bad and good capture.
    surface_config_generation: u64,
    surface_config_reason: &'static str,
    surface_configured_at: Instant,
    ray_tracing_supported: bool,
    ray_traced_shadows: Option<RayTracedShadowResources>,
    size: PhysicalSize<u32>,
    present_modes: Vec<wgpu::PresentMode>,
    /// Set by [`Renderer::request_scene_rebuild`], consumed once per frame.
    scene_rebuild_pending: bool,
    /// A/B diagnostic: upload BSP vertex alpha=1 without touching material shaders.
    debug_world_vertex_alpha_one: bool,
    /// Format/sample count for which the complete scene pipeline set was last
    /// rebuilt. Unlike `targets`, this is NOT advanced by resize/reconfigure:
    /// those can recreate textures without updating render pipelines.
    scene_pipeline_compat: (wgpu::TextureFormat, u32),
    supported_msaa: Vec<u32>,
    hdr_supported_msaa: Vec<u32>,
    vsync: VsyncMode,
    /// The scene's current target. The settings may already want another one:
    /// see `world::scene_target`.
    msaa_samples: u32,
    scene_target_format: wgpu::TextureFormat,
    /// r_ext_multisample, before the limits of the scene format.
    requested_msaa: u32,
    scene_switch: Option<world::scene_target::SceneSwitch>,
    targets: RenderTargets,
    camera_buffer: wgpu::Buffer,
    camera_layout: wgpu::BindGroupLayout,
    camera_bind_group: wgpu::BindGroup,
    fast_camera_layout: wgpu::BindGroupLayout,
    fast_camera_bind_group: wgpu::BindGroup,
    companion_scene_targets: HashMap<CompanionId, CompanionSceneTarget>,
    companion_scene_generation: u64,
    companion_scene_next_sequence: u64,
    companion_scene_ready: Vec<CompanionSceneFrame>,
    planar_camera_buffers: Vec<wgpu::Buffer>,
    planar_camera_bind_groups: Vec<wgpu::BindGroup>,
    sky_portal_camera_buffer: wgpu::Buffer,
    sky_portal_camera_bind_group: wgpu::BindGroup,
    surface_layout: wgpu::BindGroupLayout,
    fast_surface_layout: wgpu::BindGroupLayout,
    surface_deformation: SurfaceDeformationGpu,
    planar_reflection_layout: wgpu::BindGroupLayout,
    planar_reflection: PlanarReflectionResources,
    weather: WeatherSystem,
    weather_assets: Option<AssetSearchPath>,
    grass_renderer: GrassRenderer,
    surface_sprite_effect_renderer: SurfaceSpriteEffectRenderer,
    world_flares: world_flares::WorldFlareRenderer,
    // The sky portal is another separately depth-tested view.
    world_flares_sky: world_flares::WorldFlareRenderer,
    // Each planar view has independent flare histories, depth bindings and camera buffers.
    world_flares_planar: [world_flares::WorldFlareRenderer; PLANAR_REFLECTION_SLOTS],
    world_flares_mode: u8,
    ocean_layout: wgpu::BindGroupLayout,
    ocean_interaction: crate::ocean::interaction::InteractionGpu,
    ocean_optics_layout: wgpu::BindGroupLayout,
    ocean_optics: crate::ocean::optics::Resources,
    glass_world: Option<glass::WorldPipeline>,
    ocean_inert_bind_group: wgpu::BindGroup,
    lake_normal: wgpu::TextureView,
    /// Static HL2 open-water normal (one array layer), lazily loaded.
    source_water_normal: Option<Option<wgpu::TextureView>>,
    detail_texture: GpuImage,
    detail_texture_auto: bool,
    detail_texture_game: Option<PathBuf>,
    detail_auto_textures: HashMap<String, GpuImage>,
    ocean: Option<crate::ocean::OceanGpu>,
    /// Developer "spawnriver" patches: native Unreal river solver, debug view.
    live_rivers: Vec<crate::river_runtime::LiveRiver>,
    /// Map-owned replacement candidates and the mask of ready candidates.
    river_promotion_claims: Vec<live_river::PromotionClaim>,
    river_promotion_active: u8,
    ninja_blood: ninja_blood::NinjaBloodState,
    saber_melt: saber_melt::SaberMeltState,
    aurora: aurora::AuroraState,
    ninja_fire: ninja_fire::NinjaFireState,
    heat_haze: heat_haze::HeatHaze,
    ninja_snow_volume: ninja_snow_volume::NinjaSnowVolumeState,
    ninja_snow_berms: ninja_snow_berm::NinjaSnowBermState,
    ninja_lava: ninja_lava::NinjaLavaState,
    ninja_slime: ninja_lava::NinjaLavaState,
    ninja_lava_steam: ninja_lava_steam::NinjaLavaSteamState,
    ninja_lava_embers: ninja_fire::lava_embers::LavaEmbers,
    /// Developer drains, applied to every live river and to new ones.
    river_drains: Vec<crate::river_runtime::LocalDrain>,
    /// Presented players for river PreSim collisions (same records the
    /// ocean interaction reads), refreshed every render frame.
    vanilla_wake_gpu: world::vanilla_wake::VanillaWakeGpu,
    vanilla_wake_mode: u8,
    vanilla_wake_contacts: Arc<Vec<crate::ocean::interaction::VanillaWakeContact>>,
    river_actors: Arc<Vec<crate::ocean::interaction::ActorSample>>,
    snow_impacts: Arc<Vec<crate::weather::melt_impacts::MeltImpact>>,
    // Lazy: no vector capacity or GPU work until the Ninja path is requested.
    river_ninja_history: Option<jka_river::river_ninja::ActorHistory>,
    river_ninja_entities: Option<Arc<Vec<jka_river::river_ninja::ActorSample>>>,
    /// Fluid Ninja input images: None = not loaded, Some(None) = load failed (no retry until toggled).
    river_ninja_textures: Option<Option<live_river::NinjaInputTextures>>,
    /// The Water menu's player deformation toggle and strength as set, before
    /// `resolved_for_gpu` (which clears `interaction` for the Lakes backend
    /// even while the ocean is off). Rivers are not an ocean backend.
    river_interaction: (bool, f32),
    river_surface: Option<crate::river_surface::RiverSurface>,
    authored_ocean_definitions: Vec<crate::ocean::authoring::AuthoredOcean>,
    /// Render-space water volumes this frame (at most eight): the bounding box
    /// of each plus the outline slot that cuts holes out of it.
    water_boxes: Vec<crate::ocean::WaterVolume>,
    /// Top of the water volume the camera is inside, or NO_WATER_SURFACE.
    camera_water_surface: f32,
    /// RenderSnapshot::player_view for this frame (the dive lamp's player eye and aim).
    dive_lamp_view: Option<([f32; 3], [f32; 2])>,
    /// RenderSnapshot::other_player_views for this frame (the other players' dive lamps).
    other_player_views: Arc<Vec<([f32; 3], [f32; 2])>>,
    /// RenderSnapshot::free_spectator: the camera is a detached free-fly spectator. Fish keep their
    /// routine instead of fleeing it, and the Tidewater lens stays dry.
    free_spectator: bool,
    /// RenderSnapshot::fish_seed and fish_claims for this frame.
    fish_seed: Option<u32>,
    fish_claims: Arc<Vec<marine_fish::FishClaim>>,
    /// This frame's camera/water classification (`classify_camera_water`).
    camera_water: CameraWater,
    /// Hybrid only: promoted pool under the eye, and how far its rasterized surface
    /// there sits above the flat plane (render units, from the GPU probe; 0 = flat).
    eye_wave_slot: Option<usize>,
    eye_wave_offset: f32,
    /// Offset the optics shader adds to its two-cascade lookup near the eye.
    eye_wave_correction: Option<f32>,
    eye_wave_log: crate::ocean::eye_wave::EyeWaveLog,
    ocean_enabled: bool,
    marine_fish: marine_fish::MarineFish,
    ocean_sky_extend: bool,
    /// Mesh-free far-plane continuation, live only in r_oceanSkyExtend 2.
    ocean_sky_infinite: bool,
    /// Bit per ocean slot: the sky-extension ocean may draw from the camera's
    /// current PVS cluster (see `refresh_ocean_extension_gate`).
    ocean_extension_mask: crate::ocean::OceanSlotMask,
    upstream_shore_source: Option<Arc<crate::ocean::upstream_coast::Source>>,
    /// GPU occlusion query: how many ocean samples actually survived depth.
    ocean_visibility: OceanVisibility,
    /// Seconds since an ocean surface was last drawn (or the camera was last
    /// submerged). The FFT is encoded before this frame's culling runs, so the
    /// simulation gate necessarily uses the previous frame's answer; the grace
    /// period below keeps a glance away from a pond from stuttering the waves.
    ocean_hidden_time: f32,
    ocean_settings: crate::ocean::OceanSettings,
    /// The map ocean's physics waves for the shared FFT (`SetSailingSea`);
    /// re-applied whenever the shared ocean is recreated.
    sailing_sea: Option<std::sync::Arc<jka_movement::SailingSea>>,
    /// The map's jaPRO whirlpools (`misc_sailing_current type vortex`), drawn as Fluid Ninja funnels.
    ocean_vortices: Vec<jka_movement::SailingVortex>,
    world_pipeline_layout_lean: wgpu::PipelineLayout,
    fast_world_pipeline_layout: wgpu::PipelineLayout,
    // Lean Unified shader without the larger area/GI binding layout.
    _world_layout_registrations: [world::shader_input::LayoutRegistration; 2],
    wireframe_supported: bool,
    wireframe_mask: u32,
    patch_curve_error: f32,
    bsp_model_lod_scale: f32,
    bsp_model_lod_bias: i32,
    bsp_model_lod_debug: bool,
    bsp_model_lod_enabled: bool,
    patch_no_curves: bool,
    patch_speeds: i32,
    shader_complexity_enabled: bool,
    shader_complexity_target: Option<diagnostics::shader_complexity::ShaderComplexityTarget>,
    pvs_mode: PvsMode,
    face_plane_cull: bool,
    wireframe_pipeline_layout: wgpu::PipelineLayout,
    wireframe_shader: wgpu::ShaderModule,
    /// World x-ray overlay, one per shader cull mode (`wireframe_cull_slot`).
    wireframe_pipeline: [Option<wgpu::RenderPipeline>; 3],
    world_wireframe_pipelines: BTreeMap<WorldShaderVariantKey, wgpu::RenderPipeline>,
    surface_inspector_shader: wgpu::ShaderModule,
    surface_inspector_pipeline: Option<wgpu::RenderPipeline>,
    debug_volumes: DebugVolumeRenderer,
    debug_volume_shader: wgpu::ShaderModule,
    inspector_vertex_range: Option<std::ops::Range<u32>>,
    inspector_entity_num: Option<u16>,
    /// Scratch for the per-frame blob shadow projection (no allocation once warm).
    blob_mark_buffer: jka_assets::bsp::MarkBuffer,
    ui_pipeline: wgpu::RenderPipeline,
    // Lazily compiled encoded-space variant of the same native UI shader.
    ui_encoded_pipeline: Option<wgpu::RenderPipeline>,
    ui_encoded_format: Option<wgpu::TextureFormat>,
    ui_shader: wgpu::ShaderModule,
    ui_pipeline_layout: wgpu::PipelineLayout,
    screen_fx_shader: wgpu::ShaderModule,
    screen_fx_texture_layout: wgpu::BindGroupLayout,
    screen_fx_pipeline_layout: wgpu::PipelineLayout,
    screen_fx_sampler: wgpu::Sampler,
    screen_fx_repeat_sampler: wgpu::Sampler,
    screen_fx_white_bind_group: wgpu::BindGroup,
    screen_fx_pipelines: HashMap<FxBlend, wgpu::RenderPipeline>,
    screen_fx_encoded_pipelines: HashMap<FxBlend, wgpu::RenderPipeline>,
    screen_fx_textures: HashMap<String, ScreenFxTexture>,
    screen_fx_vertex_buffer: wgpu::Buffer,
    screen_fx_vertex_count: u32,
    screen_fx_source: Vec<crate::fx::draw::ScreenFxDraw>,
    vanilla_water_tint: Option<[f32; 4]>,
    screen_fx_batches: Vec<ScreenFxBatch>,
    /// Resolved native-resolution cg_drawEnemyInfo material (shared HUD stage renderer).
    enemy_icon_resolver: Option<Box<dyn crate::cgame_shared::FxMaterialResolver>>,
    enemy_icon_key: Option<String>,
    enemy_icon_materials: Vec<crate::fx::draw::FxMaterial>,
    /// Opaque edge runs of the resolved portrait image; recomputed only when
    /// `enemy_icon_key` changes.
    enemy_icon_edges: Option<ui::ImageEdgeMask>,
    /// Shader-backed native UI icons share the existing screen FX PSOs and
    /// textures. Only currently visible icons are resolved and submitted.
    ui_icon_shader_resolver: Option<Box<dyn crate::cgame_shared::FxMaterialResolver>>,
    ui_icon_shader_materials: HashMap<usize, Vec<crate::fx::draw::FxMaterial>>,
    ui_icon_shader_buffer: wgpu::Buffer,
    ui_icon_shader_vertices: Vec<UiVertex>,
    ui_icon_shader_batches: Vec<overlay::UiIconShaderBatch>,
    /// Optional third-party fragment effects for extension images. No resources
    /// are allocated and no new pipelines compiled without an active shader.
    hud_shader_sources: Vec<(String, String)>,
    hud_shader_gpu: Option<overlay::HudShaderGpu>,
    ui_texture_layout: wgpu::BindGroupLayout,
    ui_bind_group: wgpu::BindGroup,
    ui_encoded_bind_group: wgpu::BindGroup,
    _ui_font: GpuImage,
    _ui_jura_font: GpuImage,
    /// Source 14, one texture for individual gfx/emoji/*.png emotes.
    _ui_chat_emojis: GpuImage,
    ui_chat_emoji_job: Option<std::sync::mpsc::Receiver<chat_emoji::ChatEmojiBuild>>,
    ui_chat_emoji_scope: Option<(Option<PathBuf>, Option<u8>)>,
    ui_chat_emoji_loaded: bool,
    ui_jura_metrics: Option<std::sync::Arc<ui::UnicodeFallbackFont>>,
    ui_unicode_worker: unicode_fonts::UnicodeFontWorker,
    _ui_small_font: GpuImage,
    /// Clean TrueType UI font (binding 8) and its metrics.
    _ui_clean_font: GpuImage,
    ui_clean_font_metrics: Option<std::sync::Arc<ui::ProportionalFont>>,
    /// Scoreboard/spectator avatars (binding 9). Only displayed player icons
    /// are packed; decoded CPU cells are reused across atlas rebuilds.
    _ui_avatars: GpuImage,
    ui_avatar_atlas: Option<std::sync::Arc<ui::AvatarAtlas>>,
    ui_avatar_job: Option<std::sync::mpsc::Receiver<overlay::UiAvatarBuild>>,
    ui_avatar_loaded_keys: Vec<String>,
    ui_avatar_scope: Option<(Option<PathBuf>, Option<u8>)>,
    ui_avatar_cache: Arc<std::sync::Mutex<overlay::UiAvatarIconCache>>,
    /// Shader Remaps thumbnail slot atlas (binding 10). A 1x1 placeholder
    /// until the page uploads its first thumbnail; released with the page.
    _ui_remap_thumbs: GpuImage,
    ui_remap_thumbs_live: bool,
    /// Studio overlay font, keyed by its choice (None inner = failed to load).
    studio_race_font: Option<(String, Option<(GpuImage, crate::ui::ProportionalFont, wgpu::BindGroup)>)>,
    _ui_splash: GpuImage,
    /// TaystJK `gfx/hud/keys/*` art packed into one atlas (UI texture source 4).
    _ui_keys: GpuImage,
    /// The 27-image movement key atlas is read only once cg_movementKeys is on;
    /// until then `_ui_keys` is a 1x1 placeholder nothing samples.
    ui_keys_loaded: bool,
    /// `gfx/2d/lag` and `gfx/2d/net` (the lagometer frame and phone jack) side by side
    /// (UI texture source 5), read the first time something draws them; until then a
    /// 1x1 placeholder nothing samples.
    _ui_icons: GpuImage,
    ui_icons_loaded: bool,
    /// Native weapon/Force icon atlas owns JK2/JKA-specific image bytes and
    /// shader resolution; unlike extension art it is not keyed by qpaths.
    ui_icon_scope: Option<(Option<PathBuf>, Option<u8>)>,
    ui_icon_job: Option<overlay::NativeIconJob>,
    /// Team overlay model/weapon/powerup art packed on demand (UI texture source 6).
    _ui_team_icons: GpuImage,
    ui_team_icon_key: Vec<String>,
    _ui_ext_images: GpuImage,
    ui_ext_image_key: Vec<String>,
    /// Latest requested image names from the app. Unlike the committed key,
    /// these may be waiting for an asynchronous atlas rebuild.
    ui_ext_requested_images: Vec<String>,
    /// Requested HUD chrome style; the visible style changes with its atlas.
    ui_ext_requested_hud_style: u8,
    /// Persistent async loader; retains its parsed shader library across batches.
    ui_ext_image_loader: Option<overlay::UiExtImageLoader>,
    /// True while bind group binding 3 holds the unknown-map art rather than the
    /// splash/levelshot, so a rebuild for another binding keeps the right image.
    ui_binding_is_unknown_map: bool,
    /// OpenJK MP fallback (`menu/art/unknownmap_mp`) uploaded once with the
    /// renderer so entering a load screen never waits on filesystem/image I/O.
    _ui_unknown_map: GpuImage,
    ui_unknown_map_size: Option<[u32; 2]>,
    ui_splash_size: Option<[u32; 2]>,
    ui_loading_image_key: Option<String>,
    ui_pending_levelshot: Option<PendingUiLevelshot>,
    ui_small_font_metrics: Option<ui::ProportionalFont>,
    _ui_font_sampler: wgpu::Sampler,
    frame_time_graph: FrameTimeGraph,
    /// Finished `gputilecost` heatmap; None until a probe completes.
    tile_cost_overlay: Option<diagnostics::tile_cost::TileCostOverlay>,
    ui_vertex_buffer: wgpu::Buffer,
    ui_vertex_count: u32,
    ui_retained_vertices: Vec<UiVertex>,
    ui_dynamic_vertex_buffer: wgpu::Buffer,
    ui_dynamic_vertex_count: u32,
    ui_dynamic_stable_vertex_count: usize,
    ui_dynamic_vertices: Vec<UiVertex>,
    ui_transient_vertex_buffer: wgpu::Buffer,
    ui_transient_vertex_count: u32,
    ui_transient_stable_vertex_count: usize,
    ui_transient_vertices: Vec<UiVertex>,
    /// Byte offset and bytes of the last uploaded transient tail (crosshair,
    /// player names); an identical tail skips its upload.
    ui_transient_tail_uploaded: Option<(u64, Vec<u8>)>,
    player_names: Option<ui::UiWorldPlayerNames>,
    ui_trace: bool,
    ui_state: UiSnapshot,
    stream_output: stream_output::StreamOutput,
    egui_renderer: egui_wgpu::Renderer,
    egui_paint_jobs: Vec<egui::ClippedPrimitive>,
    egui_pixels_per_point: f32,
    egui_active: bool,
    /// Token carried by the paint data currently being presented.
    egui_present_token: Option<u64>,
    egui_pending_free: Vec<egui::TextureId>,
    asset_preview_mode: bool,
    asset_preview_viewport: Option<[u32; 4]>,
    studio_world_viewport: Option<[u32; 4]>,
    studio_resize_source_size: Option<[u32; 2]>,
    studio_transition_gpu: Option<StudioTransitionGpu>,
    /// Fixed Render Studio output size while exporting. Sources render at it
    /// and captures read an offscreen composite: never the window/swapchain.
    studio_export_size: Option<[u32; 2]>,
    studio_export_target: Option<(StudioTransitionGpu, wgpu::Texture)>,
    /// Last editor preview presented during an export (preview is throttled).
    studio_export_preview_at: Option<std::time::Instant>,
    /// Scene of the latest export capture; the export preview shows it.
    studio_export_shown: Option<Arc<StudioSceneFrame>>,
    /// Export/still captures, oldest first; one is rendered per render loop.
    studio_capture_queue: std::collections::VecDeque<frame::studio_scene::StudioCapture>,
    /// Since when the front capture has waited for its scene's relight bake,
    /// and whether the give-up warning was printed.
    studio_capture_bake_wait: Option<(std::time::Instant, bool)>,
    /// Export readback buffers and the submitted frames mapping into them.
    studio_readback_slots: Vec<frame::studio_scene::StudioReadbackSlot>,
    studio_readbacks: std::collections::VecDeque<frame::studio_scene::PendingStudioReadback>,
    /// Finished export frames, delivered one per `take_screenshot_result`.
    studio_capture_results: std::collections::VecDeque<Result<ScreenshotOutput, String>>,
    /// Repacks mapped export readbacks off the render thread (lazily started).
    studio_unpacker: Option<frame::studio_scene::StudioUnpacker>,
    /// Readback slots the unpacker is still reading.
    studio_unpacking: Vec<usize>,
    /// Bumped when an export ends: late unpacker results are dropped.
    studio_readback_generation: u64,
    studio_lens: Option<StudioLens>,
    studio_lens_gpu: Option<studio_lens::StudioLensGpu>,
    asset_preview_background: Option<frame::preview_background::PreviewBackground>,
    /// Lazy fullscreen presentation of the gameplay-format Profile scene.
    /// Reuses gameplay PSOs even when HDR/bloom needs an FP16 scene target.
    preview_present: Option<frame::preview::PreviewPresent>,
    // Created only after opening a menu page that requests the live blurred/
    // desaturated backdrop. Normal gameplay and the VIDEO setup tab do not
    // compile or allocate this pass.
    menu_backdrop: Option<MenuBackdropResources>,
    /// Renderer-drawn frontend main page (rainy cafÃƒÂ© window).
    neon_menu: neon_menu::NeonMenu,
    world: Option<WorldGpu>,
    studio_active_world: Option<(u64, crate::scene::ShaderRemapState)>,
    /// Three inactive worlds, moved rather than cloned. Never serialized.
    studio_cached_worlds: Vec<world::lifecycle::StudioCachedWorld>,
    /// `videoMap` cinematics of the current world, streamed into `world.textures`.
    world_videos: Vec<WorldVideoPlayer>,
    dynamic_model_renderer: DynamicModelRenderer,
    world_encoded_blend: Option<models::legacy_blend::LegacyModelBlend>,
    encoder_finish_threads: u32,
    igpu_ab_mode: u8,
    encoder_finisher: Option<frame::finish::EncoderFinisher>,
    spectator_highlight: SpectatorHighlightResources,
    white: GpuImage,
    missing: GpuImage,
    flat_normal: GpuImage,
    repeat_sampler: wgpu::Sampler,
    clamp_sampler: wgpu::Sampler,
    pbr_repeat_sampler: wgpu::Sampler,
    pbr_clamp_sampler: wgpu::Sampler,
    lightmap_sampler: wgpu::Sampler,
    sky_sampler: wgpu::Sampler,
    texture_filter: TextureFilter,
    /// Latched `r_picmip`. Existing worlds retain their uploaded textures;
    /// the value is consumed the next time `load_map` builds a WorldGpu.
    picmip: u32,
    /// Latched `r_ext_compress_textures`, consumed by `load_map` and new model
    /// textures (see texture_compression.rs).
    texture_compression: u8,
    detail_textures_enabled: bool,
    /// Loaded map has authored snow surfaces; gates the surface-deformation
    /// shader variant (see `surface_deformation_shader_needed`).
    map_has_snow_surfaces: bool,
    /// The loaded map draws water surfaces (model wetness can come from immersion).
    map_has_water: bool,
    /// Model wetness was needed at some point on this map; keeps ENABLE_MODEL_WET
    /// compiled in until the next map so models never respecialize mid-game.
    model_wet_latched: bool,
    jump_shade: JumpShadeState,
    detail_texture_fade: bool,
    detail_texture_fade_distance: f32,
    gamma: f32,
    /// Emulated OpenJK output shift (0 or 1); never requires hardware gamma.
    overbright_bits: u8,
    /// Set at the protocol transition, not inferred from a map filename.
    /// Enables JK2MV's encoded-space LDR lightmap and output color treatment.
    jk2_legacy_color: bool,
    baked_brightness: brightness::BakedBrightness,
    gamma_method: crate::gamma::GammaMethod,
    /// True only after Windows confirms the display gamma ramp is installed.
    hardware_gamma_active: bool,
    ui_gamma_native: Option<ui_gamma::NativeUiGamma>,
    ui_gamma_egui: Option<ui_gamma::EguiUiGamma>,
    hdr_enabled: bool,
    tone_mapping_enabled: bool,
    tone_mapping_strength: f32,
    auto_exposure_enabled: bool,
    auto_exposure_strength: f32,
    glow_mode: GlowMode,
    halation_enabled: bool,
    ssao_enabled: bool,
    ao_fields_enabled: bool,
    ao_fields: ao_fields::AoFields,
    capsule_shadow_mode: u8,
    /// Light cameras for those tiles (camera-layout bind groups).
    character_shadow_cameras: Option<lighting::entity_shadows::EntityShadowState>,
    character_shadow_map_size: u32,
    character_shadow_softness: f32,
    character_shadow_max_tiles: u8,
    character_shadow_blur_quality: u8,
    capsule_shadow_max_lights: u8,
    capsule_shadow_direct_strength: f32,
    capsule_shadows: lighting::capsule_shadows::CapsuleShadows,
    /// 0 = half-res AO, 1 = full-res AO.
    static_bsp_ao_enabled: bool,
    /// World units per AO atlas texel.
    static_bsp_ao_texel: u32,
    static_bsp_ao_samples: u32,
    static_bsp_ao_strength: u32,
    static_bsp_ao_range: u32,
    static_bsp_ao_current_cell: bool,
    static_ao_pending: Option<StaticAoPendingJob>,
    static_ao_deferred_force_rebuild: bool,
    /// Restart once the (cancelled) pending job reports back.
    static_ao_restart: bool,
    fxaa_enabled: bool,
    smaa_enabled: bool,
    taa_enabled: bool,
    /// Native-resolution DLAA through NVIDIA NGX (`nvidia-dlss` builds on an
    /// NGX-capable Vulkan device). No GPU work when disabled.
    dlss_requested: bool,
    /// Set after an NGX init/evaluation error; cleared when DLAA is toggled.
    dlss_failed: bool,
    dlss_mode: DlssMode,
    dlss_model: DlssModel,
    dlss: dlss::DlssState,
    rt_taa_mode: u32,
    contact_shadows_enabled: bool,
    // Last applied effective scene controls (including command/server overrides).
    // Offscreen capture must not reconstruct these from menu preferences.
    scene_post_effects: Option<PostEffects>,
    relighting_mode: u8,
    sun_override: bool,
    sky_sun_custom: bool,
    sun_yaw: f32,
    sun_pitch: f32,
    sun_intensity: f32,
    sun_shadow_strength: f32,
    sun_lighting: bool,
    /// r_sunLighting: multiplier on the relit direct sun.
    sun_light_scale: f32,
    sun_color: [f32; 3],
    sun_visibility: SunVisibilityMode,
    entity_sun_lighting: bool,
    baked_sun_removal: f32,
    baked_sun_removal_auto: bool,
    baked_sun_removal_contour: bool,
    baked_sun_cache: bool,
    baked_sun_aa: u8,
    baked_local_method: u8,
    baked_sky_method: u8,
    baked_sun_angular_diameter: f32,
    baked_moon_angular_diameter: f32,
    /// Session diagnostics: r_lightmapSignal, r_bakedSunNormals, r_bakedSunTerminator.
    lightmap_signal: u8,
    sun_receiver_normals: u8,
    sun_terminator: bool,
    /// Independent BSP lightmap A/B: 0 = original relighting, 1 = sky approximation.
    sky_world_bake_ab: u8,
    sky_world_light_isolation: bool,
    sky_world_gain_mode: u8,
    sky_world_lighting_strength: f32,
    /// Sun color source: 0 Automatic, 1 Authored (q3map_sun), 2 Custom (sun_color).
    relight_sun_color_mode: u8,
    relight_sky_color_mode: u8,
    relight_sky_color: [f32; 3],
    /// The time of day is changing (a relight slider is held, or r_skyTimeScale plays): live sky and CSM
    /// remain responsive; static sun bakes, GI solves and relit caches wait for it to hold.
    /// Always `relight_slider_held || sky_time_playing`.
    sun_bake_deferred: bool,
    /// UI drag guard from the settings page (RenderCommand::SetRelightBakeDeferred).
    relight_slider_held: bool,
    /// r_skyTimeScale plays the Realtime hour: skies draw live rather than re-baking.
    sky_time_playing: bool,
    /// 0 off, 1 removal amount, 2 authored-sun visibility.
    baked_sun_debug_mode: u32,
    baked_sun_shadow_map: bool,
    baked_sun_edge_softness: f32,
    baked_sun_direct_limit: f32,
    baked_indirect_scale: f32,
    relight_ambient_auto: bool,
    relight_ambient: f32,
    baked_indirect_saturation: f32,
    baked_indirect_power: f32,
    baked_indirect_highlight_preserve: f32,
    sky_fractal_override: bool,
    sky_backend: u8,
    ponlai_hour: f32,
    ponlai_cache_root: std::path::PathBuf,
    ponlai_selection: environment::ponlai_host::Selection,
    /// Opt-in Blue Water pass-isolation A/B; zero leaves all rendering unchanged.
    blue_sky_diag: u8,
    blue_water_environment: crate::blue_water_environment::Settings,
    /// `r_cloudPortalDepth`: 0 off, 1 redraw portal depth, 2 reuse portal pass depth.
    cloud_portal_depth: u8,
    /// Portal-camera depth the cloud passes clip against; see `portal_depth.rs`.
    portal_depth: portal_depth::PortalDepth,
    blue_water_sky: Option<environment::blue_water_sky::AtmosphereRenderer>,
    // Only a completed Ponlai cube may be installed here. No menu option until generation is wired.
    ponlai_cached_sky: Option<environment::ponlai::bsp_display::Display>,
    ponlai_host: Option<environment::ponlai::host::Host>,
    /// Ponlai's environment and key for the relight readers, from the displayed cube.
    ponlai_relight: environment::ponlai_relight::Slot,
    relight_sky: environment::relight_sky::Slot,
    /// Ponlai's physical bloom over its frame grade (r_glow bloom/combined).
    ponlai_bloom: environment::ponlai_bloom::Slot,
    ponlai_shadow_pipelines: Option<environment::ponlai::bsp_shadow::Pipelines>,
    ponlai_shadow_pending: Option<environment::ponlai_host::ShadowPending>,
    clouds_enabled: bool,
    ponlai_clouds_enabled: bool,
    cloud_type: CloudType,
    cloud_quality: f32,
    cloud_coverage: f32,
    cloud_height: f32,
    cloud_thickness: f32,
    weather_wind: crate::ocean::AtmosphericWind,
    cloud_shadows_enabled: bool,
    cloud_render_resolution: CloudRenderResolution,
    cloud_temporal_enabled: bool,
    cloud_temporal_depth_fix: bool,
    cloud_shear: f32,
    cloud_base_variation: f32,
    cloud_shape_evolution: bool,
    cloud_terrain_interaction: bool,
    cloud_empty_skip: bool,
    cloud_aerial: f32,
    cloud_sky_ambient_enabled: bool,
    cloud_history_blend: f32,
    cloud_motion_reject: f32,
    cloud_history_depth_reject: bool,
    cloud_thickness_variation: f32,
    cloud_size: f32,
    /// Linear average of the current map's skybox faces, used to tint cloud
    /// ambient so a desert or night sky does not light clouds cold blue.
    cloud_sky_average: [f32; 3],
    grass_enabled: bool,
    grass_precompute_enabled: bool,
    grass_mid_lod_enabled: bool,
    grass_front_to_back_enabled: bool,
    contact_shadow_debug: u8,
    ssr_debug: u8,
    cloud_history_valid: bool,
    cloud_history_key: Option<CloudHistoryKey>,
    cloud_history_read_index: usize,
    cloud_temporal_frame_index: u32,
    reflection_quality: ReflectionQuality,
    reflection_debug_enabled: bool,
    ssr_enabled: bool,
    chromatic_aberration_strength: f32,
    vignette_enabled: bool,
    film_grain_strength: f32,
    motion_blur_strength: f32,
    depth_of_field_strength: f32,
    dof_mode: DofMode,
    crt_scope: ui::CrtScope,
    crt_style: ui::CrtStyle,
    crt_quality: ui::CrtQuality,
    crt_reference: ui::CrtReferenceResolution,
    crt_mask: ui::CrtMask,
    crt_scanline: f32,
    crt_sharpness: f32,
    crt_mask_intensity: f32,
    crt_curvature: f32,
    crt_corner: f32,
    crt_resources: Option<CrtResources>,
    dof_quality: DofQuality,
    dof_focus_distance: f32,
    dof_focus_valid: bool,
    /// Camera-underwater state the frame plan was built for. Underwater-only DOF
    /// needs the depth prepass and full post only below the surface; the plan
    /// is rebuilt when the camera crosses it.
    dof_plan_underwater: bool,
    /// Live rivers existed when the frame plan was built. The river body
    /// refracts a copy of the scene, so they force the compact post path
    /// (a copyable scene target) even with post-processing and MSAA off.
    plan_has_rivers: bool,
    motion_blur_runtime_scale: f32,
    previous_frame_time: f32,
    color_lut_preset: ColorLutPreset,
    color_lut_strength: f32,
    thermal_vision: u8,
    color_grade: crate::color_grading::ColorGradeSettings,
    split_toning: crate::color_grading::SplitToningSettings,
    color_lut_effective_strength: f32,
    _color_lut_texture: wgpu::Texture,
    color_lut_view: wgpu::TextureView,
    color_lut_sampler: wgpu::Sampler,
    // 8 KiB 1D transfer LUT. JK2-only, updated on gamma/overbright changes.
    _jk2_gamma_lut_texture: wgpu::Texture,
    jk2_gamma_lut_view: wgpu::TextureView,
    /// Ponlai's constant display-grade LUT for post tone mapping 6 (r_ponlaiFrameGrade).
    ponlai_grade_lut_view: wgpu::TextureView,
    jk2_gamma_lut_key: (u32, u8),
    // The existing color grading texture contains JK2's output transfer when
    // SDR grading is active and there are no intervening lens/rain effects.
    jk2_gamma_baked: bool,
    cloud_noise_fallback: CloudNoiseResources,
    frame_plan: FramePlan,
    foliage_wind_enabled: bool,
    indirect_supported: bool,
    gpu_compaction_supported: bool,
    world_compact_min_draws: u32,
    compact_group_scratch: Vec<bool>,
    /// Reused CPU face-plane selection; never allocates every frame.
    face_plane_cull_scratch: Vec<usize>,
    // CPU-culling counterpart to the GPU compactor. These retained vectors let
    // the ordinary PVS + frustum path pack same-state visible draws into the
    // existing indirect buffer without per-frame allocation churn.
    cpu_compact_indirect_scratch: Vec<DrawIndexedIndirectArgs>,
    shitter_gray_draw_scratch: Vec<DrawIndexedIndirectArgs>,
    shitter_inline_draw_scratch: [Vec<DrawIndexedIndirectArgs>; 2],
    cpu_compact_count_scratch: Vec<u32>,
    /// Bytes last uploaded by CPU compaction (indirect args, then counts) and
    /// the args buffer they went to. An unchanged frame skips both uploads: each
    /// queue write is its own GPU copy (~9-14 us apiece on a UHD 630).
    cpu_compact_uploaded: Option<(wgpu::Buffer, Vec<u8>)>,
    reflection_compact_scratch: Vec<DrawIndexedIndirectArgs>,
    /// Per compact group for the current reflection slot: (first packed
    /// entry, entry count). A drawn group's count is reset to 0.
    reflection_compact_groups: Vec<(u32, u32)>,
    /// Visible (list position, compact group or `u32::MAX`) of one planar view.
    reflection_visible_scratch: Vec<(u32, u32)>,
    /// Retained scratch for grouping visible mover batches into multi-draws.
    inline_visible_scratch: Vec<usize>,
    /// Visible transparent BSP stages deferred until promoted Godot water has
    /// written its displaced depth. Stores positions in the already-selected
    /// active draw list so no second visibility/PVS traversal is required.
    post_ocean_transparent_scratch: Vec<usize>,
    /// Lit-overlay stages drawn between the cloud multiplier and the ocean
    /// optics capture (reused across frames).
    pre_optics_overlay_scratch: Vec<usize>,
    inline_pose_scratch: Vec<Vec<InlineModelInstance>>,
    /// Inline mover cull-record bounds skipped while GPU culling was off.
    inline_cull_bounds_stale: bool,
    inline_draw_scratch: InlineDrawScratch,
    deferred_world_bundles: DeferredWorldBundles,
    gpu_driven_enabled: bool,
    /// Debug A/B: omit inline BSP mover geometry, never gameplay entities.
    draw_inline_models: bool,
    /// Pose inline BSP geometry on CPU, CPU workers, or GPU compute.
    inline_transform_mode: ui::InlineTransformMode,
    inline_transform_workers: Option<rayon::ThreadPool>,
    inline_vertex_scratch: Vec<GpuVertex>,
    /// Render-only classification by BSP shader qpath (not original model provenance).
    draw_bsp_model_surfaces: bool,
    /// 0 all, 1 opaque/masked only, 2 transparent only (diagnostic).
    world_stage_probe: u8,
    /// 0 stock, 1..4 diagnostics, 5..9 stripped, 10..15 throughput/fragment experiments.
    competitive_ab: u32,
    /// Requested GPU culling state; competitive CPU-only stage selection
    /// temporarily bypasses indirect submission without losing the user's choice.
    configured_gpu_driven: bool,
    configured_hiz_occlusion: bool,
    /// User-selected fast sky, restored after leaving a competitive mode.
    configured_fast_sky: u8,
    /// TaystJK fast-sky palette mode; never selects an alternate renderer.
    fast_sky: u8,
    /// Session-only sky fragment diagnostic; zero has no effect on authored rendering.
    sky_perf_probe: u8,
    hiz_occlusion_enabled: bool,
    dynamic_lights_mode: DynamicLightsMode,
    dynamic_light_debug: bool,
    /// r_fragmentShaderMode (see `MaterialFragmentKey`).
    fragment_shader_mode: u8,
    /// r_worldSortMode, 0 authored-sort baseline, 1 pipeline-first within safe opaque runs.
    world_sort_mode: u8,
    /// TaystJK-style sky box face PSOs, keyed by (scene format, MSAA).
    sky_box_pipelines: Option<((wgpu::TextureFormat, u32), [wgpu::RenderPipeline; 6])>,
    /// Background build of `sky_box_pipelines` started with the map upload,
    /// so the first world frame does not compile them (same key).
    sky_box_prewarm: Option<((wgpu::TextureFormat, u32), std::thread::JoinHandle<[wgpu::RenderPipeline; 6]>)>,
    /// Held until the first map is uploaded (`reserve_startup_staging`).
    startup_staging: Option<[wgpu::Buffer; 2]>,
    /// The same faces for lake planar captures (planar format, 1 sample),
    /// built on the first lake capture that needs them.
    planar_sky_box_pipelines: Option<[wgpu::RenderPipeline; 6]>,
    /// Cloud-layer PSOs for the box sky, per authored blend; same key as above.
    sky_cloud_pipelines: HashMap<BlendMode, wgpu::RenderPipeline>,
    /// Index buffer of the map `sky_cloud_pipelines` was filled for.
    sky_cloud_world: Option<wgpu::Buffer>,
    /// r_colorClearMode: 0 always clear, 1 skip beneath authored sky,
    /// 2 always load the main world color attachment (even with fast sky).
    color_clear_mode: u8,
    /// r_earlySubmit: see `EarlyPresentTarget`.
    early_submit_enabled: bool,
    /// r_presentCopy: see `Renderer::present_copy_frame`.
    present_copy_enabled: bool,
    /// Timed, session-only acquire/present test: clear and present, no world work.
    acquire_probe_started: Option<Instant>,
    acquire_probe_seconds: u32,
    acquire_probe_frames: u64,
    acquire_probe_acquire_ms: f64,
    acquire_probe_submit_ms: f64,
    /// The surface supports the UNORM twin of the sRGB render format.
    surface_linear_present: bool,
    surface_unorm_alias_supported: bool,
    early_present_target: Option<EarlyPresentTarget>,
    tinted_glass_enabled: bool,
    tinted_glass_debug: u32,
    rt_samples: u32,
    dynamic_light_falloff: u32,
    rt_trace_rate: u32,
    clustered_lighting_enabled: bool,
    map_light_simulation_enabled: bool,
    classic_fullbright: bool,
    classic_vertex_light: bool,
    classic_lightmap_only: bool,
    transient_lights: Vec<TransientLight>,
    cloud_foreground: Vec<CloudForegroundBlade>,
    /// Setup > Video brightness multiplier applied to runtime dynamic lights.
    dynamic_light_brightness: f32,
    added_map_light_sources_mask: u32,
    added_map_light_strengths: [u8; 4],
    /// r_glowLightEstimate: 0 texture stats, 1 area floor, 2 lightgrid fit,
    /// 3 lightmap fit (see lighting::glow_estimate).
    glow_light_estimate: u8,
    baked_local_sources: u32,
    baked_local_shadows: bool,
    // Set by r_lampShadowDebug command; consumed on the next shadow-selection
    // update even if the entire shadow path is disabled.
    lamp_shadow_debug_pending: bool,
    // Deferred one-shot CPU caster probe, printed after the moving cubemap pass.
    lamp_shadow_debug_post_encode_pending: bool,
    irradiance_volume_enabled: bool,
    local_light_shadows_enabled: bool,
    /// Inside a settings batch: `activate_world_pipeline_variant` only records
    /// that it is owed, so intermediate setting combinations never compile.
    settings_batch_open: bool,
    variant_activation_pending: bool,
    /// Desired specialized world variant while its render pipelines compile on
    /// the shared worker pool. The current hot variant remains active meanwhile.
    /// With the scene format, sample count and job it was requested as.
    world_variant_pending: Option<(WorldShaderVariantKey, wgpu::TextureFormat, u32, PipelineJobKey)>,
    pbr_enabled: bool,
    material_map_debug: u8,
    pbr_cubemaps: bool,
    /// Parallax occlusion on top of PBR (`r_pom`). Only meaningful while PBR is on.
    pom_enabled: bool,
    /// Live `r_hmmDistance` / `r_hmmFadeDistance` (upstream `hmmdistance`,
    /// `hmmfadedistance`), consumed by the HMM fade compute pass.
    hmm_fade: [f32; 2],
    deluxe_mapping_enabled: bool,
    deluxe_specular: f32,
    bc_compression_supported: bool,
    cascaded_shadows_enabled: bool,
    cascaded_shadow_mode: DynamicShadowsMode,
    /// The app's selected cascade mode. Cached relighting temporarily lifts
    /// entity-only cascades to world cascades for the live sun-drag preview.
    requested_cascaded_shadow_mode: DynamicShadowsMode,
    /// Set by a Cached sun-drag preview; holds world cascades until the
    /// release rebake is resident.
    cached_sun_preview_hold: bool,
    entity_shadow: EntityShadowState,
    cull_debug_mode: CullDebugMode,
    planar_reflection_mode: PlanarReflectionMode,
    planar_reflection_debug_mode: PlanarReflectionDebugMode,
    last_planar_debug_selection: Option<Vec<usize>>,
    planar_slot_history: [Option<[f32; 4]>; PLANAR_REFLECTION_SLOTS],
    /// Diagnostic only: compiled when an r_planarDebug preview is first shown.
    planar_debug_pipeline: Option<wgpu::RenderPipeline>,
    planar_debug_pipeline_layout: wgpu::PipelineLayout,
    history_valid: bool,
    camera_history_valid: bool,
    previous_view_proj: Mat4,
    previous_unjittered_view_proj: Mat4,
    previous_cloud_view_proj: Mat4,
    previous_camera_position: Vec3,
    taa_frame_index: u32,
    ssao_history_valid: bool,
    ssao_history_read_index: usize,
    ssr_history_valid: bool,
    ssr_history_read_index: usize,
    ssr_frame_index: u32,
    depth_prepass_pipeline: wgpu::RenderPipeline,
    depth_prepass_mask_pipeline: wgpu::RenderPipeline,
    realtime_sky_normals: Option<world::sky_normals::RealtimeSkyNormals>,
    rc_preview: Option<lighting::radiance_cascades::preview::PreviewCache>,
    rc_cached_preview: Option<lighting::radiance_cascades::preview::PreviewCache>,
    world_gi_status: Option<&'static str>,
    // Bounded outstanding GI submissions, retained across map changes.
    world_gi_background_in_flight: std::collections::VecDeque<std::sync::Arc<std::sync::atomic::AtomicBool>>,
    world_gi_bake_budget: u32,
    world_gi_timing: frame::world_gi_timing::WorldGiTiming,
    world_gi_receiver_controls: [u32; 2],
    /// Rain-only variant: writes only R32 linear depth + hardware depth.
    rain_depth_prepass_pipeline: wgpu::RenderPipeline,
    rain_depth_prepass_mask_pipeline: wgpu::RenderPipeline,
    /// Depth-only world pipelines for the Hi-Z early pass (no colour targets,
    /// so none of the full prepass's motion / reflection-policy fill cost).
    hiz_prepass_pipeline: wgpu::RenderPipeline,
    hiz_prepass_mask_pipeline: wgpu::RenderPipeline,
    hiz_build_layout: wgpu::BindGroupLayout,
    hiz_build_pipeline: wgpu::ComputePipeline,
    hiz_build_bind_group: wgpu::BindGroup,
    hiz_reduce_layout: wgpu::BindGroupLayout,
    hiz_reduce_pipeline: wgpu::ComputePipeline,
    hiz_reduce_bind_groups: Vec<wgpu::BindGroup>,
    gpu_cull_layout: wgpu::BindGroupLayout,
    gpu_cull_pipeline: wgpu::ComputePipeline,
    gpu_cull_early_pipeline: wgpu::ComputePipeline,
    gpu_cull_settings_buffer: wgpu::Buffer,
    cull_debug_layout: wgpu::BindGroupLayout,
    cull_debug_pipeline_layout: wgpu::PipelineLayout,
    cull_debug_shader: wgpu::ShaderModule,
    cull_debug_pipeline: Option<wgpu::RenderPipeline>,
    ground_occluders: world::ground_occluders::GroundOccluders,
    cluster_compute_layout: wgpu::BindGroupLayout,
    cluster_compute_pipeline: wgpu::ComputePipeline,
    lighting_layout: wgpu::BindGroupLayout,
    shadow_receiver_layout: wgpu::BindGroupLayout,
    shadow_caster_layout: wgpu::BindGroupLayout,
    lighting_settings_buffer: wgpu::Buffer,
    pbr_settings_buffer: wgpu::Buffer,
    shadow_resources: ShadowResources,
    auto_exposure_layout: wgpu::BindGroupLayout,
    auto_exposure_pipeline: wgpu::ComputePipeline,
    auto_exposure_state_buffer: wgpu::Buffer,
    auto_exposure_settings_buffer: wgpu::Buffer,
    auto_exposure_bind_group: wgpu::BindGroup,
    post_layout: wgpu::BindGroupLayout,
    post_shader: wgpu::ShaderModule,
    post_pipeline_layout: wgpu::PipelineLayout,
    /// `None` until the background compile finishes and a frame needs it; see
    /// `ensure_post_pipeline`.
    post_pipeline: Option<wgpu::RenderPipeline>,
    /// Separate thermal fragment entry point, created only on first activation.
    thermal_post_pipeline: Option<wgpu::RenderPipeline>,
    thermal_depth_pipeline: Option<wgpu::RenderPipeline>,
    thermal_depth_mask_pipeline: Option<wgpu::RenderPipeline>,
    // Lazily compiled only for photographic near-IR (r_thermalVision 6).
    nir_depth_pipeline: Option<wgpu::RenderPipeline>,
    nir_depth_mask_pipeline: Option<wgpu::RenderPipeline>,
    nir_post_pipeline: Option<wgpu::RenderPipeline>,
    nir_taa_pipeline: Option<wgpu::RenderPipeline>,
    thermal_taa_pipeline: Option<wgpu::RenderPipeline>,
    /// r_postSpecialize: full-post pipelines keyed by `POST_FEATURES` mask,
    /// compiled on the pipeline workers the first time a mask is used.
    post_specialize: bool,
    post_specialized: HashMap<(wgpu::TextureFormat, u32), wgpu::RenderPipeline>,
    /// Deferred cloud-shadow multiplier for opaque light only. No work when disabled.
    /// BSP global fog from the scene's own depth (the ordinary path).
    scene_depth_fog: post::scene_depth_fog::SceneDepthFog,
    /// In-scene OpenJK global fog before entity FX, keyed by (attachment
    /// format, samples). Only compiled while `legacy_fog_needs_prepass`.
    legacy_global_fog_pipeline: Option<((wgpu::TextureFormat, u32), wgpu::RenderPipeline)>,
    /// Like the post bindings, but never samples the scene attachment being written.
    legacy_fog_bind_group: wgpu::BindGroup,
    /// Specialized rain-only full-screen post, compiled lazily for A/B testing.
    rain_post_pipeline: Option<wgpu::RenderPipeline>,
    taa_post_pipeline: Option<wgpu::RenderPipeline>,
    rt_taa_resources: Option<post::rt_taa::RtTaaResources>,
    post_sampler: wgpu::Sampler,
    post_buffer: wgpu::Buffer,
    post_bind_groups: [[[[wgpu::BindGroup; 2]; 2]; 2]; 2],
    history_read_index: usize,
    ssao_temporal_layout: wgpu::BindGroupLayout,
    ssao_temporal_pipeline: wgpu::RenderPipeline,
    ssao_temporal_buffer: wgpu::Buffer,
    ssao_temporal_bind_groups: Option<[wgpu::BindGroup; 2]>,
    ssr_temporal_layout: wgpu::BindGroupLayout,
    ssr_temporal_pipeline: wgpu::RenderPipeline,
    ssr_temporal_buffer: wgpu::Buffer,
    ssr_temporal_bind_groups: Option<[wgpu::BindGroup; 2]>,
    _ssr_visibility_layout: Option<wgpu::BindGroupLayout>,
    ssr_visibility_pipeline: Option<wgpu::RenderPipeline>,
    ssr_visibility_bind_group: Option<wgpu::BindGroup>,
    bloom_layout: wgpu::BindGroupLayout,
    bloom_pipeline_layout: wgpu::PipelineLayout,
    bloom_extract_pipeline: Option<wgpu::RenderPipeline>,
    bloom_downsample_pipeline: Option<wgpu::RenderPipeline>,
    bloom_mode_buffer: wgpu::Buffer,
    bloom_bind_groups: Option<[wgpu::BindGroup; 3]>,
    dof_layout: wgpu::BindGroupLayout,
    dof_pipeline_layout: wgpu::PipelineLayout,
    dof_pipeline: Option<wgpu::RenderPipeline>,
    dof_buffer: wgpu::Buffer,
    dof_bind_group: Option<wgpu::BindGroup>,
    gamma_post_layout: wgpu::BindGroupLayout,
    gamma_post_pipeline: wgpu::RenderPipeline,
    gamma_post_buffer: wgpu::Buffer,
    gamma_post_bind_group: wgpu::BindGroup,
    // Created lazily on first use so SMAA adds no resources or pipeline work
    // to the maximum-FPS path unless the user selects it.
    smaa_target: Option<smaa::SmaaTarget>,
    gpu_profiler: GpuProfiler,
    cull_diagnostics_readback: CullDiagnosticsReadback,
    surface_diag_pending: bool,
    frame_diag_pending: bool,
    screenshot_supported: bool,
    screenshot_requested: Option<ScreenshotDestination>,
    screenshot_result: Option<Result<ScreenshotOutput, String>>,
    screenshot_readback_buffer: Option<ScreenshotReadbackBuffer>,
    video_depth_readback_buffer: Option<ScreenshotReadbackBuffer>,
    screenshot_worker_tx: Sender<ScreenshotEncodeJob>,
    screenshot_worker_rx: Receiver<Result<ScreenshotOutput, String>>,
    started: Instant,
}
#[cfg(test)]
#[path = "renderer/tests/sun_shadow_tests.rs"]
pub mod sun_shadow_tests;

#[cfg(test)]
#[path = "renderer/tests/inline_run_tests.rs"]
pub mod inline_run_tests;

#[cfg(test)]
#[path = "renderer/tests/shader_tests.rs"]
pub mod shader_tests;

#[cfg(test)]
#[path = "renderer/tests/smaa_tests.rs"]
pub mod smaa_tests;


#[cfg(test)]
#[path = "renderer/tests/entity_dlight_tests.rs"]
pub mod entity_dlight_tests;
