//! What the renderer needs of the enhanced saber-mark simulation.
//!
//! `cgame::saber_melt` owns the simulation. It hands over its coarse fields as
//! immutable tiles; `renderer::saber_melt` uploads the changed ones and draws
//! the cut, the foam and the sparks. Positions here are JKA coordinates.
use std::sync::Arc;

/// Field nodes per tile edge.
pub const TILE_CELLS: usize = 16;
/// Extra nodes on every side, so the shader can look past the tile edge for
/// neighbouring foam bubbles and its B-spline filter.
pub const TILE_BORDER: usize = 4;
pub const TILE_NODES: usize = TILE_CELLS + 1 + 2 * TILE_BORDER;
/// World units between two nodes.
pub const CELL_UNITS: f32 = 0.75;
/// Tiles the renderer can hold (a square atlas of `ATLAS_TILES`^2).
pub const ATLAS_TILES: usize = 14;
pub const MAX_TILES: usize = ATLAS_TILES * ATLAS_TILES;

/// Vertices one tile's mesh may have.
pub const TILE_VERTICES: usize = 2048;

/// One tile's texels, row by row, `TILE_NODES` squared.
#[derive(Debug, PartialEq)]
pub struct MeltTexels {
    /// Heat, cut, foam, warmth of the foam.
    pub field: Vec<[f32; 4]>,
    /// Some of the tile itself is covered by cut or foam.
    pub visible: bool,
    /// Something in the tile or its border still has heat or warmth.
    pub glows: bool,
}

/// A corner of the tile's mesh: the drawn world triangles under the tile,
/// clipped to it like a stock mark. Triangle list.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MeltPoint {
    pub position: [f32; 3],
    /// Node coordinates inside the tile, 0 to `TILE_CELLS`.
    pub local: [f32; 2],
    /// Normal of the world triangle.
    pub normal: [f32; 3],
    /// Which 2 x 2 node cell of the tile this piece belongs to, row by row.
    pub cell: u8,
}

#[derive(Clone, Debug)]
pub struct MeltTile {
    /// Unique for the lifetime of the tile.
    pub id: u64,
    /// Changes with the texels.
    pub revision: u64,
    pub surface: usize,
    /// Tile index on its surface plane.
    pub key: (i32, i32),
    pub texels: Arc<MeltTexels>,
    /// Never changes for one `id`.
    pub mesh: Arc<Vec<MeltPoint>>,
    /// Centre and radius of a sphere around the mesh and its relief.
    pub bounds: [f32; 4],
}

#[derive(Clone, Copy, Debug)]
pub struct MeltSurface {
    pub origin: [f32; 3],
    pub normal: [f32; 3],
    pub u: [f32; 3],
    pub v: [f32; 3],
    /// Linear albedo of the struck material, when it is known.
    pub wall_color: Option<[f32; 3]>,
    /// Decorrelates the bubble pattern between surfaces.
    pub seed: f32,
}

/// A blade that is touching a wall right now.
#[derive(Clone, Copy, Debug)]
pub struct MeltContact {
    pub stroke: u32,
    pub origin: [f32; 3],
    pub normal: [f32; 3],
}

/// Present while enhanced marks are on, even with nothing to draw, so the
/// pipelines are ready before the first contact.
#[derive(Clone, Debug, Default)]
pub struct MeltScene {
    pub time_ms: i32,
    pub surfaces: Vec<MeltSurface>,
    pub tiles: Vec<MeltTile>,
    pub contacts: Vec<MeltContact>,
}
