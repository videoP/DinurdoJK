//! Public contract for the optional Ninja snow painter and material.

/// Ground marks per step: a trail and two feet for some forty bodies.
pub const SNOW_MAX_CONTACTS: usize = 128;

/// Cells per side of the sim window's slope input, 39 cm each (the Snow level's
/// Stage 1 sim reads its landscape every 33 cm).
pub const SNOW_SLOPE_CELLS: usize = 128;

/// Downhill push of the ground under the sim window: Composite's landscape term
/// (UE VeloFromLandscapeGradient).
#[derive(Clone, Copy)]
pub struct SnowSlope<'a> {
    /// Changes whenever `fill` would give the same window other values.
    pub key: u64,
    /// Writes the velocity (sim UV units, UE X/Y) at the cell centres, row by row, of the
    /// window centred on a point in UE-facing world centimetres.
    pub fill: &'a dyn Fn([f32; 2], &mut [[f32; 2]]),
}

/// BSP fragment templates that have a Ninja snow composition in Slang.
#[derive(Clone, Copy)]
pub enum SnowWorldSlang {
    Encoded,
    Lean,
    RtLeanScalar,
    RtLeanGlass,
}

/// Fluid Ninja Live level whose weather is on screen. Sand shares every part
/// of the Snow port with its own authored values.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SnowLevel {
    #[default]
    Snow,
    Sand,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SnowProfile {
    Minimal,
    Composite,
    /// The Sand level's Stage 2 sim and MI_Sand_Composite (JKA sand weather).
    SandComposite,
}

impl SnowProfile {
    /// The 50 m Stage 2 fluid sim, whichever level it is set up as.
    pub const fn is_composite(self) -> bool { !matches!(self, Self::Minimal) }

    pub const fn extent_metres(self) -> f32 {
        match self {
            Self::Minimal => 100.0,
            Self::Composite | Self::SandComposite => 50.0,
        }
    }
}

#[derive(Clone, Copy)]
pub struct SnowImage {
    pub qpath: &'static str,
    pub size: [u32; 2],
    pub srgb: bool,
}

pub struct SnowMaterialImages {
    /// Humpy1 tile maps 1/2 and dedicated roughness map, in that order.
    pub surface_images: [SnowImage; 3],
    /// Amplitude noise, density input, and velocity-only input.
    pub painter_images: [SnowImage; 3],
    pub density_image: SnowImage,
}

/// The Snow level's NS_PASSIVE_Blizzard snowfall (or the Sand level's
/// NS_PASSIVE_SandStorm dust): GPU simulation and sprite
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
    /// Distance from the middle at which the mark is half as strong.
    pub radius_cm: f32,
}

/// The parts of a spread step, `done` of them recorded. They come due evenly over the `period` until the next step,
/// `elapsed` seconds of which have passed. The host answers how many more to record now.
#[derive(Clone, Copy, Debug)]
pub struct SnowParts {
    pub count: u32,
    pub done: u32,
    pub elapsed: f64,
    pub period: f64,
}

/// What a call of `SnowField::step` did. A step of a composite profile is spread over several frames, and its output and
/// window are the last step's until it is finished. A call may finish one and start the next.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SnowStep {
    /// The contacts and the window of this call were taken.
    pub started: bool,
    pub finished: bool,
}
