//! Public contract for the optional Ninja snow painter and material.

pub const SNOW_MAX_CONTACTS: usize = 96;
/// Tracked points per Stage 2 step: 64 players x the shared wake's joints.
pub const SNOW_MAX_TRACKS: usize = 1024;

/// Stage 2 tracked-object input (UE OverlapBasedInteraction with no bone
/// filter: every joint of a skeleton overlapping the sim volume paints).
/// `tracks` use absolute UE-facing world centimetres (X/Y horizontal, Z up);
/// the field makes them window-relative. `frame_velocity_cm_s` is the
/// pawn-attached window's own motion.
#[derive(Clone, Copy)]
pub struct SnowTracks<'a> {
    pub tracks: &'a [crate::WakeTrack],
    pub frame_velocity_cm_s: [f32; 3],
}

/// BSP fragment templates that have a Ninja snow composition in Slang.
#[derive(Clone, Copy)]
pub enum SnowWorldSlang {
    Encoded,
    Enhanced,
    Lean,
    RtEnhancedScalar,
    RtEnhancedGlass,
    RtLeanScalar,
    RtLeanGlass,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SnowProfile {
    Minimal,
    Composite,
}

impl SnowProfile {
    pub const fn extent_metres(self) -> f32 {
        match self {
            Self::Minimal => 100.0,
            Self::Composite => 50.0,
        }
    }
}

#[derive(Clone, Copy)]
pub struct SnowImage {
    pub qpath: &'static str,
    pub size: [u32; 2],
    pub srgb: bool,
}

pub struct SnowMaterialShaders {
    /// Humpy1 material functions for the renderer's snow shell.
    pub humpy1: &'static str,
    pub composite: &'static str,
    /// SnowPatterns input material used by the full Snow demo.
    pub density_pattern: &'static str,
    /// Humpy1 tile maps 1/2 and dedicated roughness map, in that order.
    pub surface_images: [SnowImage; 3],
    /// Amplitude noise, density input, and velocity-only input.
    pub painter_images: [SnowImage; 3],
    pub density_image: SnowImage,
}

/// The Snow level's NS_PASSIVE_Blizzard snowfall: GPU simulation and sprite
/// Slang sources and the emitter's TilingCurl16 field.
#[derive(Clone, Copy)]
pub struct SnowBlizzardAssets {
    /// Compute entries `bz_begin`, `bz_update_main`, `bz_spawn_main`, `bz_end`.
    pub sim: &'static str,
    /// Render entries `bz_vs`, `bz_fs`.
    pub draw: &'static str,
    /// 16^3 RGBA16F voxels, x fastest, bounds (-500,-500,0)-(500,500,1000) cm.
    pub curl16: &'static [u8],
}

/// A traced ground source in UE-facing world centimetres (X/Y horizontal,
/// Z up). Previous position uses the same world origin, not the old window UV.
#[derive(Clone, Copy, Debug)]
pub struct SnowContact {
    pub position_cm: [f32; 3],
    pub previous_cm: [f32; 3],
    pub velocity_cm_s: [f32; 3],
    pub previous_velocity_cm_s: [f32; 3],
}
