// Session-only A/B: flat-shaded native BSP geometry (legacy cvar name).
// Atomic allows a live console toggle without a frame-wide settings rebuild.
static WORLD_VISIBILITY_DEBUG_ALLOWED: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(true);

pub fn set_world_visibility_debug_allowed(allowed: bool) {
    WORLD_VISIBILITY_DEBUG_ALLOWED.store(allowed, std::sync::atomic::Ordering::Relaxed);
}

pub fn world_visibility_debug_allowed() -> bool {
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
/// Cached direct lighting uses the hardware GPU path integrator; the light
/// benchmark may request another method for a single comparison run.
pub const BAKED_LOCAL_METHOD: u8 = 3;
/// Sky visibility bakes with GPU ray queries (CPU fallback without them).
pub const BAKED_SKY_METHOD: u8 = 1;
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

/// `camera_water_surface` / `PostUniform::underwater` value for a camera that is not submerged.
pub const NO_WATER_SURFACE: f32 = -1.0e30;
