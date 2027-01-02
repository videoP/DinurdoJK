//! Prepared, bounded authored river domain. All coordinates are BSP map units.
use jka_render_core::source_water::SourceWater;

/// One bit each in the renderer's ownership mask.
pub const MAX_PLANS: usize = 8;
pub const MAX_CELLS: usize = 180_000;
/// Dry cells between the water and every border of a simulated plan.
pub const MARGIN_CELLS: u32 = 3;
pub const ID_BIT: u64 = 1 << 63;

pub fn is_promoted(id: u64) -> bool {
    id & ID_BIT != 0
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Cell {
    pub level: f32,
    pub bed: f32,
    pub velocity: [f32; 2],
    pub wet: bool,
    /// Water is drawn here: every wet cell, and rock or bank the sheet runs on into.
    pub covered: bool,
    /// Signed boundary exchange rate in units/s (positive inlet, negative outlet).
    pub exchange: f32,
    pub target: f32,
}
/// A brush model of the map that may move in the water (`river_movers`).
#[derive(Clone, Debug)]
pub struct Mover {
    pub model: u32,
    /// Its solid brushes as planes in model space: inside where `dot(xyz, p) <= w`.
    pub brushes: Vec<Vec<[f32; 4]>>,
    /// A sphere around them.
    pub center: [f32; 3],
    pub radius: f32,
}
/// A river that runs without a simulation (`r_rivers 1`): its mesh in metres, height over `plane`.
#[derive(Clone, Debug)]
pub struct FlowSheet {
    pub vertices: Vec<blue_water_gpu::lakes::RiverVertex>,
    pub indices: Vec<u32>,
    /// Render-space height, in map units like the bounds.
    pub plane: f32,
    /// Painted speed in metres per second.
    pub speed: f32,
    pub minimum: [f32; 3],
    pub maximum: [f32; 3],
}

#[derive(Clone, Debug)]
pub struct Plan {
    pub id: u64,
    pub corner: [f32; 2],
    pub dx: f32,
    pub dims: [u32; 2],
    pub cells: Vec<Cell>,
    /// (BSP surface, inline model, BSP shader).
    pub surfaces: Vec<(usize, u32, usize)>,
    pub replace: bool,
    /// The water lies flat: it can start at rest and build up its flow.
    pub level: bool,
    /// A steep stream: it runs thin and fast over a raised bed.
    pub steep: bool,
    /// Sorted exact authored world vertex ranges, including all sibling stages.
    pub world_ranges: Vec<(u32, u32)>,
    /// The same for water that belongs to a static map entity, in inline vertices.
    pub inline_ranges: Vec<(u32, u32)>,
    /// Colour and clarity of the authored water shader.
    pub source_water: Option<SourceWater>,
    /// Draw this sheet as Source water. None: a simulated river, with `cells`.
    pub flow: Option<std::sync::Arc<FlowSheet>>,
    /// The map's brush models, shared by its simulated rivers.
    pub movers: std::sync::Arc<Vec<Mover>>,
}
