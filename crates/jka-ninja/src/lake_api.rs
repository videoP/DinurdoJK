//! Public boundary for the Fluid Ninja lake wake field: a small player-following
//! dense-water window over flat (Source) lakes, driven by the shared actor wake
//! (`crate::WakeTrack`). Plain data and wgpu handles only.

/// Square window of `extent_cm` at `resolution` solver cells. Track positions
/// are relative to the window centre (UE-style cm, z up, z = 0 at the lake plane).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LakeDesc {
    pub resolution: u32,
    pub extent_cm: f32,
    pub max_tracks: u32,
}

pub struct LakeFrame<'a> {
    /// Game-time seconds since the previous call; the field steps at its own fixed rate.
    pub game_delta: f64,
    pub tracks: &'a [crate::WakeTrack],
    /// The window's own motion (cm/s, track frame); see `OceanFrame::frame_velocity_cm_s`.
    pub frame_velocity_cm_s: [f32; 3],
    /// GPU contact flags (u32 per track, 1 = touching the water), same order as tracks.
    pub contacts: Option<&'a wgpu::Buffer>,
}

pub struct LakeOutputs<'a> {
    /// RGBA16F: velocity RG, density B, wetness A.
    pub velocity_density: Option<&'a wgpu::TextureView>,
    /// RG16F: pressure R, divergence G.
    pub pressure_divergence: Option<&'a wgpu::TextureView>,
}

/// Slang contract for `lake_wake_slang()`: defines
/// `float4 ninja_lake_wake(Texture2D<float4> vd, Texture2D<float4> pd, Texture2D<float4> flow_map,
/// SamplerState clamp_sampler, SamplerState wrap_sampler, float2 uv, float2 world_cm,
/// float time)` returning (tangent-normal tilt along window U, along
/// window V, foam coverage 0..1, 0). `uv` is the window UV (U = +x, V = +y in the track frame),
/// `world_cm` the absolute horizontal position in the same cm frame.
pub const LAKE_WAKE_CONTRACT: () = ();
