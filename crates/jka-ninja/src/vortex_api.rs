//! Private Fluid Ninja whirlpool (FNL 2 `Levels/Misc/Water_Sparse_DoubleSim_Vortex`)
//! provider boundary.
//!
//! The demo's funnel (`SM_plane_200x200_Twisted`) and the sea around it are
//! shaded by `MI_Water_Vortex_Simulated_Normal`. Its TileMap1 is the clamped
//! `RT_FluidTemp13_clamped_hi`, written by the dedicated twister sim
//! (`VortexField`); its SimUV buffers come from the pawn-attached area sim,
//! whose role the host's own ocean field takes. World coordinates are UE
//! centimetres, Z up.

use crate::lava_api::LavaImage;

pub const VORTEX_SIM_IMAGES: usize = 5;

pub struct VortexImages {
    /// Twister inputs: painter noise, density noise, amplitude noise,
    /// velocity-only input, velocity-density (bitmap) input, in that order.
    pub simulation: [LavaImage; VORTEX_SIM_IMAGES],
    /// Material FlowMapTexture, TileMap2 and RoughnessMap, in that order.
    pub material: [LavaImage; 3],
    /// The funnel mesh (game path): b"VORT", u32 version 1, u32 vertex count,
    /// u32 index count, then per vertex 10 f32 (position, normal, tangent xyz,
    /// bitangent sign; positions over the radius so the square spans [-1, 1],
    /// UE axes), then u16 indices (u32 past 65535 vertices). Front faces wound
    /// counter-clockwise about the upper side.
    pub mesh: &'static str,
}

/// `vortex_material_wgsl()` (binding-free; requires the river primitives that
/// the Ocean2 and Coast material WGSL include) defines, in UE world
/// centimetres:
///
/// - `ninja_vortex_tile1_uv(local) -> vec2<f32>` and
///   `ninja_vortex_tile2_uv(world_xy_cm, time) -> vec2<f32>`: the tile UVs
///   (`local` = funnel-local position over the radius, unmirrored mesh axes).
/// - `ninja_vortex_tile_density(tile1_b, tile2_b) -> f32`.
/// - `ninja_vortex_wpo_cm(pressure, tile_density, vertex_normal_ws) -> vec3<f32>`.
/// - `ninja_vortex_sim_normal(pd_tex, pd_sampler, sim_uv) -> vec3<f32>`.
/// - `ninja_vortex_surface(flow, tile2, rough, repeat, tile1, clamp,
///   NinjaVortexInputs) -> NinjaVortexSurface` (BaseColor unsaturated,
///   Emissive, tangent-space Normal, Roughness, Opacity, Specular, Refraction).
/// - `ninja_vortex_volume() -> NinjaVortexVolume` (Single Layer Water
///   coefficients per UE cm).
///
/// Sample TileMap1 (`VortexField::tile_view`) with clamp addressing at level 0.
pub const VORTEX_MATERIAL_CONTRACT: () = ();
