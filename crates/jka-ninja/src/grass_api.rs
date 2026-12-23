//! Host-side contract of the Fluid Ninja grass.

pub struct GrassImage {
    pub qpath: &'static str,
    pub size: [u32; 2],
    pub srgb: bool,
}

/// Fluid Ninja "Grass" level (`r_grassStyle 3`): the SurfaceAlignedMeshes clump
/// layout the map preparation plants. UE centimetres at the level's scale.
///
/// The level lays SM_Grass clumps on a jittered grid. The host keeps that grid in
/// world space but places every tile of a clump on the ground under its own centre.
#[derive(Clone, Copy, Debug)]
pub struct GrassClumpLayout {
    /// Grid cell of the 160 x 140 m, 70 x 70 emitter.
    pub spacing_cm: [f32; 2],
    /// Random placement about the cell centre, in cells (+-).
    pub jitter_cells: f32,
    /// Mesh scale and its random range (scale * (1 + range * (rand - .5))).
    pub scale: f32,
    pub scale_range: f32,
    /// How far the clump origin sits below the ground.
    pub sink_cm: f32,
    /// Height above ground of an average clump: the reference for authored heights.
    pub shown_cm: f32,
    /// `(|nx| + |ny|) * .6 > .7` is not planted.
    pub max_tilt: f32,
    /// Tiles a side, the first tile's centre and the tile step (mesh cm, scale 1).
    pub tiles: usize,
    pub tile_origin_cm: [f32; 2],
    pub tile_step_cm: [f32; 2],
    /// Bit per tile (row major): tiles that hold blades.
    pub tile_mask: u32,
}

pub const GRASS_CLUMP_LAYOUT: GrassClumpLayout = GrassClumpLayout {
    spacing_cm: [16000.0 / 70.0, 200.0],
    jitter_cells: 0.4,
    scale: 5.0,
    scale_range: 0.5,
    sink_cm: 20.0,
    shown_cm: 105.8,
    max_tilt: 0.7 / 0.6,
    tiles: 5,
    tile_origin_cm: [-19.8154, -22.5984],
    tile_step_cm: [10.1544, 12.0667],
    tile_mask: 0x1ffffa4,
};

pub struct GrassClumpAssets {
    /// Entries `ng_vs`, `ng_fs`, `ng_wire_fs`; with DJK_NG_SHADOW `ng_shadow_vs`.
    /// DJK_NG_LEGACY_FOG compiles the host's legacy fog in. With DJK_NG_BLADE the host's
    /// prepared Godot blades (`r_grassStyle 1`): `ng_blade_vs`, `ng_blade_shadow_vs`.
    /// DJK_NG_BURN adds the burn field (binding 10 of group 1) and burning blades.
    pub clump: &'static str,
    /// Compute entries `gd_begin`, `gd_update_main`, `gd_spawn_main`, `gd_end`.
    pub debris_sim: &'static str,
    /// Render entries `gd_vs`, `gd_fs`.
    pub debris_draw: &'static str,
    /// Render entries `gf_ground_vs`, `gf_ground_fs`: the scorched ground.
    pub fire: &'static str,
    /// Render entries `fl_vs`, `fl_fs`, `fl_ember_vs`, `fl_ember_fs`: the flames and embers
    /// over it, for the scene-linear Fire Smoke layer.
    pub flames: &'static str,
    /// 16^3 RGBA16F voxels, x fastest (as `SnowBlizzardAssets::curl16`).
    pub curl16: &'static [u8],
    /// "NGRS" clump mesh in the asset pack.
    pub mesh: &'static str,
    /// Albedo, normal, displacement mask, colour noise, wind noise.
    pub material: [GrassImage; 5],
    pub debris: GrassImage,
    /// Painter noise, density noise, velocity amplitude noise.
    pub simulation: [GrassImage; 3],
}

/// Side of the interactive wind area (UE cm).
pub const GRASS_FIELD_EXTENT_CM: f32 = 4000.0;
/// Tracked joints per wind step.
pub const GRASS_MAX_TRACKS: usize = 512;
/// Explosions per wind step.
pub const GRASS_MAX_BURSTS: usize = 8;

/// An explosion near the grass, UE world centimetres.
#[derive(Clone, Copy, Debug)]
pub struct GrassBurst {
    pub position_cm: [f32; 3],
    pub radius_cm: f32,
    /// 0..1.
    pub strength: f32,
    pub age_seconds: f32,
}

/// One host frame of the wind area, in absolute UE-facing centimetres. The level's
/// area is a fixed actor: strokes keep the actors' full world motion, and the host
/// moves the window only to keep it around the followed body.
#[derive(Clone, Copy)]
pub struct GrassFieldFrame<'a> {
    pub centre_cm: [f32; 2],
    pub tracks: &'a [crate::WakeTrack],
    pub bursts: &'a [GrassBurst],
    pub time: f32,
    pub delta: f64,
}
