//! Private Fluid Ninja smoke along a path (FNL 2 "Smoking Man") provider boundary: a field laid out along the way
//! something flew, with a lane for each place that sheds smoke. The host bends it into the world.

/// Solver inputs: painter noise, density noise, amplitude noise.
pub const TRAIL_SMOKE_IMAGES: usize = 3;

/// Smoke shed since the last tick, in cells of the field.
#[derive(Clone, Copy, Debug)]
pub struct TrailStroke {
    pub across: f32,
    /// Where it is half as dense as in the middle.
    pub radius: f32,
    /// Density a tick adds, up to 1.
    pub strength: f32,
    /// Along and across: 1 is a push as strong as the solver takes well.
    pub velocity: [f32; 2],
}
