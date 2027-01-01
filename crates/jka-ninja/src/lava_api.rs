//! Private Fluid Ninja lava (FNL 2 `Levels/Misc/Lava_Sparse`) provider boundary.
//!
//! The demo's lava planes (tag `LavaPlanes1`) are shaded by
//! `MI_Lava5_dual_worldspace_spotted_sea_v1`, applied by the pawn-attached
//! `NinjaLive_PawnTrail` sim. Its world-space TileMap1 is `RT_FluidTemp14_wrapped_hi`,
//! written by the wrapped `NinjaLive_TileGenerator_Lava1` sim (`LavaField`).
//! World coordinates are UE centimetres, Z up.

#[derive(Clone, Copy, Debug)]
pub struct LavaImage {
    pub qpath: &'static str,
    pub size: [u32; 2],
    /// Decode as sRGB (true) or linear data (false), per the UE asset.
    pub srgb: bool,
    /// The material samples it through the UE mip chain (world texture group).
    pub mipmaps: bool,
}

pub const LAVA_SIM_IMAGES: usize = 5;

pub struct LavaImages {
    /// Tile generator inputs: painter noise, density noise, amplitude noise,
    /// velocity-only input, velocity-density (bitmap) input, in that order.
    pub simulation: [LavaImage; LAVA_SIM_IMAGES],
    /// Material FlowMapTexture.
    pub flow_map: LavaImage,
    /// The lava pools' (`ninja_lava_pool_*`) FlowMapTexture.
    pub pool_flow_map: LavaImage,
    /// LavaSteam Noise1Texture (3D).
    pub steam_noise: crate::FogImage,
}

/// LavaSteam FVOL box (VolumeFog_Mesh_Sim2Driven) relative to the lava planes: Engine Cube
/// x (200, 200, 10) = 10 m tall, centred 150 cm above the planes (bottom 350 cm below them).
pub const LAVA_STEAM_BOX_HEIGHT_CM: f32 = 1000.0;
pub const LAVA_STEAM_BOX_CENTRE_ABOVE_PLANE_CM: f32 = 150.0;

/// `lava_steam_wgsl()` defines `ninja_lava_steam(world_cm, box_centre_cm, box_size_cm, eye_cm,
/// time) -> NinjaLavaSteamSample(extinction per metre, albedo)` in UE world centimetres. The host
/// binds `ninja_lava_steam_vd` (the LavaField tile view), `ninja_lava_steam_noise` (3D) and
/// `ninja_lava_steam_wrap` (repeat, linear) and integrates it as volumetric fog.
pub const LAVA_STEAM_CONTRACT: () = ();

/// VelocityDensityBuffer texel the material reads where the pawn-trail sim has
/// no strokes: zero velocity, inverted (InvertFluidDensity) empty density = 1,
/// export alpha floor .01. The host binds a 1 x 1 texture of this value where no
/// `LavaTrailField` runs (Enhanced water wake off, or no lava under the window).
pub const LAVA_PAWN_TRAIL_IDLE: [f32; 4] = [0.0, 0.0, 1.0, 0.01];

/// Pawn-trail interaction (`LavaTrailField`, NinjaLive_PawnTrail): a square
/// window of 60 m at 1600 solver cells that follows the player.
/// Track positions are relative to the window centre (UE cm, z up, z = 0 at the
/// lava sheet under the point). Its velocity/density export replaces
/// `LAVA_PAWN_TRAIL_IDLE` as the material's VelocityDensityBuffer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LavaTrailDesc {
    pub max_tracks: u32,
}

/// NinjaLive_PawnTrail ExtentsXYZ (60, 60, 1) m and ResolutionX/Y 1600.
pub const LAVA_TRAIL_EXTENT_CM: f32 = 6000.0;
pub const LAVA_TRAIL_REFERENCE_CELLS: u32 = 1600;
/// The trail reads the first three `LavaImages::simulation` inputs (painter,
/// density and amplitude noise: the NinjaLiveCore defaults it shares with the tile generator).
pub const LAVA_TRAIL_IMAGES: usize = 3;

pub struct LavaTrailFrame<'a> {
    /// Game-time seconds since the previous call; the field steps at its own fixed rate.
    pub game_delta: f64,
    /// Host-admitted tracks only (contact is decided by the host, no GPU flags).
    pub tracks: &'a [crate::WakeTrack],
    /// The window's own motion (cm/s); see `OceanFrame::frame_velocity_cm_s`.
    pub frame_velocity_cm_s: [f32; 3],
}

/// `lava_material_wgsl()` (binding-free) defines, in UE world centimetres:
///
/// - `ninja_lava_tile1_uv(world_xy_cm, time) -> vec2<f32>`: TileMap1 UV.
/// - `ninja_lava_wpo_cm(sim_density, tile1_b, vertex_normal_ws) -> vec3<f32>`:
///   WorldPositionOffset, UE world axes.
/// - `ninja_lava_surface(flow_tex, flow_sampler, tile_tex, tile_sampler,
///   sim_tex, sim_sampler, inputs: NinjaLavaInputs) -> NinjaLavaSurface`:
///   Inputs also carry optional crust_flow (0 = upstream flow).
///   BaseColor, Emissive, tangent-space Normal, Roughness, Specular
///   (BLEND_Opaque, MSM_DefaultLit, two-sided).
/// - `ninja_lava_surface_with_sim(flow_tex, flow_sampler, tile_tex, tile_sampler,
///   sim: vec4<f32>, sim_normal: vec3<f32>, inputs)`: the same graph with the
///   VelocityDensityBuffer sample (RG velocity, B density) and its height normal
///   supplied by the host (`inputs.sim_uv` unused).
///
/// - `ninja_lava_pool_wpo_cm(sim_density, tile1_b, vertex_normal_ws)` and
///   `ninja_lava_pool_surface_with_sim(...)`: the same for the demo's lava pools
///   (`MI_Lava5_single_local_spotted1`), with `LavaImages::pool_flow_map`.
///
/// Sample the tile map with the explicit level 0 (render target, no mips).
pub const LAVA_MATERIAL_CONTRACT: () = ();
