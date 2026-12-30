pub use jka_client_core::weather::{cpu_field, field, melt, melt_impacts, slope, wake};
pub mod atmosphere;
pub mod blizzard;
pub mod fog;
pub mod ground_debris;
pub mod open_sky;
pub mod rain;
pub mod rain_beads;
pub mod rain_glass;
pub mod snow;
pub mod wind_visuals;

pub use atmosphere::AtmosphereSystem;
pub use fog::{FogSystem, FroxelUniform, FROXEL_X, FROXEL_Y, FROXEL_Z};
pub use rain::{
    RainSystem, WeatherOcclusionCache, WeatherOcclusionJob, WeatherSurfaceEnvironment,
    WeatherSurfaceUniform,
    RAIN_PUDDLE_EPSILON, RAIN_SKY_BLEND_CEILING, RAIN_SKY_BLEND_WINDOW, RAIN_WETNESS_EPSILON,
    RAIN_WETNESS_FADE_END, RAIN_WETNESS_FADE_START,
};
pub use rain_glass::RainGlassResources;
pub use snow::SnowSystem;

/// Upper bound of `r_snowFlakeDensity`.
pub const SNOW_FLAKE_DENSITY_MAX: f32 = 50.0;

/// `color` with its hue and saturation at full brightness, the top edge of the
/// color picker. Black has no hue and gives white.
pub fn full_brightness(color: [f32; 3]) -> [f32; 3] {
    let peak = color.into_iter().fold(0.0f32, f32::max);
    if peak > 1e-4 { color.map(|c| c.max(0.0) / peak) } else { [1.0; 3] }
}
pub use cpu_field::CpuField;
pub use wind_visuals::WindVisualSystem;
pub use ground_debris::{GroundDebrisFrame, GroundDebrisSystem};

pub struct WeatherSystem {
    pub rain: RainSystem,
    pub snow: SnowSystem,
    pub atmosphere: AtmosphereSystem,
    pub fog: FogSystem,
    pub wind_visuals: WindVisualSystem,
    pub ground_debris: GroundDebrisSystem,
}

impl WeatherSystem {
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        camera_layout: &wgpu::BindGroupLayout,
        surface_format: wgpu::TextureFormat,
        sample_count: u32,
        wind_noise_texture: &wgpu::Texture,
    ) -> Self {
        let ((rain, snow, wind_visuals, ground_debris), (atmosphere, fog)) = crate::renderer::both(|| {
            let rain = RainSystem::new(
                device,
                queue,
                camera_layout,
                surface_format,
                sample_count,
                wind_noise_texture,
            );
            let snow = SnowSystem::new(
                device,
                queue,
                camera_layout,
                surface_format,
                sample_count,
                rain.collision_view(),
                &rain.gpu.air_gap_view,
                &rain.gpu.wind_noise_view,
                &rain.gpu.wind_noise_sampler,
            );
            let wind_visuals = WindVisualSystem::new(
                device,
                camera_layout,
                surface_format,
                sample_count,
                rain.collision_view(),
                &rain.gpu.wind_noise_view,
                &rain.gpu.wind_noise_sampler,
            );
            let ground_debris = GroundDebrisSystem::new(
                device,
                camera_layout,
                surface_format,
                sample_count,
                rain.collision_view(),
                &rain.gpu.wind_noise_view,
                &rain.gpu.wind_noise_sampler,
            );
            (rain, snow, wind_visuals, ground_debris)
        }, || (
            AtmosphereSystem::new(device, camera_layout, surface_format, sample_count),
            FogSystem::new(device),
        ));
        Self { rain, snow, atmosphere, fog, wind_visuals, ground_debris }
    }
}
