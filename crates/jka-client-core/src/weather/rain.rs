//! CPU occlusion solve begun by scene preparation and consumed at world upload.
use crate::scene::WeatherOcclusionSource;
use glam::Vec3;
use std::{sync::Arc, thread::{self, JoinHandle}, time::Instant};

pub const WEATHER_NO_SURFACE_HEIGHT: f32 = -1.0e20;
#[derive(Clone, Copy)]
pub struct WeatherOcclusionInfo { pub min_xz: [f32; 2], pub inv_extent_xz: [f32; 2], pub width: u32, pub height: u32 }

pub struct WeatherOcclusionBuildResult {
    pub info: WeatherOcclusionInfo,
    pub field: super::cpu_field::CpuField,
    pub rain_surface: Vec<[u16; 4]>,
    /// Packed bounds for fully sheltered and open surfaces, mip 3 (`field/shelter.rs`).
    pub shelter: Vec<[f32; 4]>,
    /// Same grid: two lowest drawn undersides (see field.rs `build_sky_cover`).
    pub sky_cover: Vec<[f32; 2]>,
    /// Mip 1 of it: how much sky the water sees past them (`field/sky_share.rs`).
    pub sky_share: Vec<[u8; 2]>,
    /// Same grid, two layers: air under the cover (`field::build_air_gaps`).
    pub air_gaps: Vec<[u16; 4]>,
    pub brush_count: usize, pub triangle_count: usize, pub topography_triangle_count: usize, pub build_ms: f64,
}

pub enum WeatherOcclusionCache {
    Unavailable, Pending(Arc<WeatherOcclusionSource>), Building(JoinHandle<Option<WeatherOcclusionBuildResult>>), Ready(WeatherOcclusionInfo),
}
/// The CPU solve of a prepared map's weather field, started by the map worker.
/// Clones share one solve: the first world upload takes its result, and a later
/// upload of the same prepared map solves again from the shared source.
#[derive(Debug, Clone)]
pub struct WeatherOcclusionJob {
    source: Arc<WeatherOcclusionSource>,
    solve: Arc<std::sync::Mutex<Option<JoinHandle<Option<WeatherOcclusionBuildResult>>>>>,
}

impl WeatherOcclusionJob {
    pub fn start(source: WeatherOcclusionSource) -> Self {
        let source = Arc::new(source);
        let solve = Self::spawn(&source).map_err(|error| {
            eprintln!("Could not start weather-occlusion worker: {error}; the world upload tries again");
        }).ok();
        Self { source, solve: Arc::new(std::sync::Mutex::new(solve)) }
    }

    fn spawn(source: &Arc<WeatherOcclusionSource>) -> std::io::Result<JoinHandle<Option<WeatherOcclusionBuildResult>>> {
        let source = Arc::clone(source);
        thread::Builder::new()
            .name("jka-weather-field".into())
            .spawn(move || build_weather_occlusion_cpu(&source))
    }

    pub fn source(&self) -> &WeatherOcclusionSource { &self.source }

    pub fn into_cache(self) -> WeatherOcclusionCache {
        let started = self.solve.lock().unwrap_or_else(std::sync::PoisonError::into_inner).take();
        match started.map_or_else(|| Self::spawn(&self.source), Ok) {
            Ok(handle) => WeatherOcclusionCache::Building(handle),
            Err(error) => {
                eprintln!("Could not start weather-occlusion worker: {error}; falling back to synchronous first-use build");
                WeatherOcclusionCache::Pending(self.source)
            }
        }
    }
}

pub fn build_weather_occlusion_cpu(source: &WeatherOcclusionSource) -> Option<WeatherOcclusionBuildResult> {
    let started = Instant::now();
    let brush_count = source.brushes.len();
    let triangle_count = source.triangles.len();
    let topography_triangle_count = source.topography_triangles.len();
    let (layers, snow_ground, air_gaps, (sky_cover, sky_share)) = thread::scope(|scope| {
        let ground = scope.spawn(|| super::field::build_snow_ground(source));
        let gaps = scope.spawn(|| super::field::build_air_gaps(source));
        let cover = scope.spawn(|| {
            let cover = super::field::build_sky_cover(source);
            let share = super::field::build_sky_share(source, &cover);
            (cover, share)
        });
        let layers = super::field::build_surface_layers(source);
        (
            layers,
            ground.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic)),
            gaps.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic)),
            cover.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic)),
        )
    });
    let (info, surface_field, cover_detail, spread) = layers?;
    let shelter = super::field::build_shelter(info, &surface_field, &cover_detail, &spread);
    let heat = super::field::build_heat(source, &snow_ground);
    let glow = source.glow.iter().map(|&[x, y, z]| Vec3::new(x, z, -y)).collect();
    let field = super::cpu_field::CpuField::with_detail(info, surface_field, cover_detail, spread, heat)
        .with_snow_ground(snow_ground, glow)
        .with_water(&source.water_volumes);
    let rain_surface = field.bake_rain_surface();
    Some(WeatherOcclusionBuildResult {
        info,
        field,
        rain_surface,
        shelter,
        sky_cover,
        sky_share,
        air_gaps,
        brush_count,
        triangle_count,
        topography_triangle_count,
        build_ms: started.elapsed().as_secs_f64() * 1000.0,
    })
}

