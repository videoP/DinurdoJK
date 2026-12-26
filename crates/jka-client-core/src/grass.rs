//! Shared grass planting and noise used by map preparation and GPU uploads.
use glam::Vec3;
use std::sync::{Arc, OnceLock};
use fastnoise_lite::{
    CellularDistanceFunction, CellularReturnType, DomainWarpType, FastNoiseLite, FractalType,
    NoiseType,
};
/// The GodotGrass demo is authored in meters. Treat 64 JKA units as one Godot meter.
pub const GODOT_WORLD_SCALE: f32 = 1.0 / 64.0;
pub const SOURCE_REFERENCE_SPRITE_HEIGHT: f32 = 36.0;
/// Upstream defaults: 7 Cube units of grass height, scaled to our JKA reference.
pub const TESSERACT_UNIT: f32 = SOURCE_REFERENCE_SPRITE_HEIGHT / 7.0;
pub const CLUMP_NOISE_SIZE: u32 = 256;
// NoiseTexture2D defaults to 512x512 when width/height are not specified.
pub const WIND_NOISE_SIZE: u32 = 512;
const GODOT_SEAMLESS_SKIRT: f32 = 0.1;
/// Independently planted root populations. The styles draw exactly one of them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GrassPopulation {
    #[default]
    Blades,
    Tufts,
    Clumps,
}

impl GrassPopulation {
    /// What `r_grassStyle` draws where the map and this build have it.
    pub fn for_style(style: u8) -> Self {
        match style {
            3 if jka_ninja::INCLUDED => Self::Clumps,
            2 => Self::Tufts,
            _ => Self::Blades,
        }
    }

    pub fn of(tuft: crate::materials::GrassTuftMaterial) -> Self {
        if tuft.is_ninja_clump() { Self::Clumps } else if tuft.texture.is_some() { Self::Tufts } else { Self::Blades }
    }
}

pub fn pack_static_clump_alpha(
    position: [f32; 3],
    clump_data: &[u8],
    ground_valid: bool,
) -> u16 {
    let root_m3 = Vec3::from_array(position) * GODOT_WORLD_SCALE;
    let clump0 = sample_repeat_linear_r8(
        clump_data,
        CLUMP_NOISE_SIZE,
        root_m3.z * 0.075,
        root_m3.x * 0.075,
    );
    let clump1 = sample_repeat_linear_r8(
        clump_data,
        CLUMP_NOISE_SIZE,
        root_m3.x * 0.5,
        root_m3.z * 0.5,
    );
    let clump2 = sample_repeat_linear_r8(
        clump_data,
        CLUMP_NOISE_SIZE,
        -root_m3.z * 0.035,
        -root_m3.x * 0.035,
    );
    let q0 = (clump0.clamp(0.0, 1.0) * 31.0 + 0.5) as u16;
    let q1 = (clump1.clamp(0.0, 1.0) * 31.0 + 0.5) as u16;
    let q2 = (clump2.clamp(0.0, 1.0) * 31.0 + 0.5) as u16;
    q0 | (q1 << 5) | (q2 << 10) | (u16::from(ground_valid) << 15)
}

fn sample_repeat_linear_r8(data: &[u8], size: u32, u: f32, v: f32) -> f32 {
    let size_i = size as i32;
    let x = u.rem_euclid(1.0) * size as f32 - 0.5;
    let y = v.rem_euclid(1.0) * size as f32 - 0.5;
    let x0 = x.floor() as i32;
    let y0 = y.floor() as i32;
    let tx = x - x.floor();
    let ty = y - y.floor();
    let sample = |sx: i32, sy: i32| -> f32 {
        let ix = sx.rem_euclid(size_i) as usize;
        let iy = sy.rem_euclid(size_i) as usize;
        f32::from(data[iy * size as usize + ix]) / 255.0
    };
    let a = sample(x0, y0);
    let b = sample(x0 + 1, y0);
    let c = sample(x0, y0 + 1);
    let d = sample(x0 + 1, y0 + 1);
    let top = a + (b - a) * tx;
    let bottom = c + (d - c) * tx;
    top + (bottom - top) * ty
}

/// The clump noise image. Deterministic and costly to generate, so it is built
/// once per process and shared by the renderer and the map-prep grass workers;
/// [`prewarm_noise`] lets startup generate it while the GPU device is created.
pub fn godot_clump_noise() -> Arc<Vec<u8>> {
    static CLUMP: OnceLock<Arc<Vec<u8>>> = OnceLock::new();
    Arc::clone(CLUMP.get_or_init(|| Arc::new(generate_clump_noise())))
}

/// The wind noise image, built once per process like [`godot_clump_noise`].
pub fn godot_wind_noise() -> Arc<Vec<u8>> {
    static WIND: OnceLock<Arc<Vec<u8>>> = OnceLock::new();
    Arc::clone(WIND.get_or_init(|| Arc::new(generate_wind_noise())))
}

/// Generate both grass noise images on background threads so they are ready (or
/// in progress, and then waited on rather than repeated) by the time the
/// renderer builds its grass resources.
pub fn prewarm_noise() {
    for (name, generate) in [
        ("grass-clump-noise", godot_clump_noise as fn() -> Arc<Vec<u8>>),
        ("grass-wind-noise", godot_wind_noise as fn() -> Arc<Vec<u8>>),
    ] {
        let _ = std::thread::Builder::new()
            .name(name.into())
            .spawn(move || drop(generate()));
    }
}

fn generate_clump_noise() -> Vec<u8> {
    // mat_grass.tres: FastNoiseLite noise_type=Cellular. All other fields use
    // Godot FastNoiseLite's defaults (seed 0, FBM 5 octaves, frequency .01, etc.).
    let mut noise = FastNoiseLite::with_seed(0);
    noise.set_noise_type(Some(NoiseType::Cellular));
    noise.set_frequency(Some(0.01));
    noise.set_fractal_type(Some(FractalType::FBm));
    noise.set_fractal_octaves(Some(5));
    noise.set_fractal_lacunarity(Some(2.0));
    noise.set_fractal_gain(Some(0.5));
    noise.set_cellular_distance_function(Some(CellularDistanceFunction::Euclidean));
    noise.set_cellular_return_type(Some(CellularReturnType::Distance));
    noise.set_cellular_jitter(Some(1.0));

    godot_seamless_noise(CLUMP_NOISE_SIZE, CLUMP_NOISE_SIZE, |x, y| {
        noise.get_noise_2d(x, y)
    })
}

fn generate_wind_noise() -> Vec<u8> {
    // mat_grass.tres exact settings: Perlin, frequency .0275, fractal gain .1,
    // domain warp amplitude 20 and domain warp frequency .005.
    let mut noise = FastNoiseLite::with_seed(0);
    noise.set_noise_type(Some(NoiseType::Perlin));
    noise.set_frequency(Some(0.0275));
    noise.set_fractal_type(Some(FractalType::FBm));
    noise.set_fractal_octaves(Some(5));
    noise.set_fractal_lacunarity(Some(2.0));
    noise.set_fractal_gain(Some(0.1));

    let mut warp = FastNoiseLite::with_seed(0);
    warp.set_domain_warp_type(Some(DomainWarpType::OpenSimplex2));
    warp.set_domain_warp_amp(Some(20.0));
    warp.set_frequency(Some(0.005));
    warp.set_fractal_type(Some(FractalType::DomainWarpProgressive));
    warp.set_fractal_octaves(Some(5));
    // Godot's domain-warp fractal defaults differ from ordinary fractal defaults.
    warp.set_fractal_lacunarity(Some(6.0));
    warp.set_fractal_gain(Some(0.5));

    godot_seamless_noise(WIND_NOISE_SIZE, WIND_NOISE_SIZE, |x, y| {
        let (warped_x, warped_y) = warp.domain_warp_2d(x, y);
        noise.get_noise_2d(warped_x, warped_y)
    })
}

/// Reproduce Godot NoiseTexture2D's default normalized seamless generation:
/// sample a 10% larger source image, normalize it globally to L8, quadrant-swap it,
/// then blend the overlap skirt across the center seams.
fn godot_seamless_noise<F>(width: u32, height: u32, mut sample: F) -> Vec<u8>
where
    F: FnMut(f32, f32) -> f32,
{
    let width = width as usize;
    let height = height as usize;
    let skirt_width = ((width as f32) * GODOT_SEAMLESS_SKIRT).floor().max(1.0) as usize;
    let skirt_height = ((height as f32) * GODOT_SEAMLESS_SKIRT).floor().max(1.0) as usize;
    let src_width = width + skirt_width;
    let src_height = height + skirt_height;
    let half_width = width / 2;
    let half_height = height / 2;
    let skirt_edge_x = half_width + skirt_width;
    let skirt_edge_y = half_height + skirt_height;

    let mut values = Vec::with_capacity(src_width * src_height);
    let mut min_value = f32::INFINITY;
    let mut max_value = f32::NEG_INFINITY;
    for y in 0..src_height {
        for x in 0..src_width {
            let value = sample(x as f32, y as f32);
            min_value = min_value.min(value);
            max_value = max_value.max(value);
            values.push(value);
        }
    }

    let mut source = vec![0_u8; src_width * src_height];
    if max_value != min_value {
        let inv_range = 1.0 / (max_value - min_value);
        for (dst, value) in source.iter_mut().zip(values.into_iter()) {
            *dst = (((value - min_value) * inv_range * 255.0).clamp(0.0, 255.0)) as u8;
        }
    }

    #[derive(Clone, Copy)]
    enum Modulo {
        Default,
        AltX,
        AltY,
        AltXy,
    }

    let read_source = |x: usize, y: usize, mode: Modulo| -> u8 {
        let (mod_x, mod_y) = match mode {
            Modulo::Default => (src_width, src_height),
            Modulo::AltX => (width, src_height),
            Modulo::AltY => (src_width, height),
            Modulo::AltXy => (width, height),
        };
        let sx = (x + half_width) % mod_x;
        let sy = (y + half_height) % mod_y;
        source[sx + sy * src_width]
    };

    let mut output = vec![0_u8; width * height];
    for y in 0..height {
        for x in 0..width {
            output[x + y * width] = read_source(x, y, Modulo::AltXy);
        }
    }

    // Vertical skirt, skipping the center square exactly as Godot does.
    for x in half_width..skirt_edge_x.min(width) {
        let alpha = (255.0
            * (1.0
                - smoothstep(
                    0.1,
                    0.9,
                    (x - half_width) as f32 / skirt_width as f32,
                ))) as u8;
        for y in 0..height {
            if (half_height..skirt_edge_y).contains(&y) {
                continue;
            }
            let idx = x + y * width;
            output[idx] = alpha_blend_u8(output[idx], read_source(x, y, Modulo::AltY), alpha);
        }
    }

    // Horizontal skirt, skipping the center square.
    for y in half_height..skirt_edge_y.min(height) {
        let alpha = (255.0
            * (1.0
                - smoothstep(
                    0.1,
                    0.9,
                    (y - half_height) as f32 / skirt_height as f32,
                ))) as u8;
        for x in 0..width {
            if (half_width..skirt_edge_x).contains(&x) {
                continue;
            }
            let idx = x + y * width;
            output[idx] = alpha_blend_u8(output[idx], read_source(x, y, Modulo::AltX), alpha);
        }
    }

    // Center square combines both skirt directions.
    for y in half_height..skirt_edge_y.min(height) {
        for x in half_width..skirt_edge_x.min(width) {
            let xpos = (255.0
                * (1.0
                    - smoothstep(
                        0.1,
                        0.9,
                        (x - half_width) as f32 / skirt_width as f32,
                    ))) as u8;
            let ypos = (255.0
                * (1.0
                    - smoothstep(
                        0.1,
                        0.9,
                        (y - half_height) as f32 / skirt_height as f32,
                    ))) as u8;
            let top_blend = alpha_blend_u8(
                read_source(x, y, Modulo::AltX),
                read_source(x, y, Modulo::Default),
                xpos,
            );
            let bottom_blend = alpha_blend_u8(
                read_source(x, y, Modulo::AltXy),
                read_source(x, y, Modulo::AltY),
                xpos,
            );
            output[x + y * width] = alpha_blend_u8(bottom_blend, top_blend, ypos);
        }
    }

    output
}

pub fn smoothstep(edge0: f32, edge1: f32, value: f32) -> f32 {
    let t = ((value - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn alpha_blend_u8(background: u8, foreground: u8, alpha: u8) -> u8 {
    let a = u16::from(alpha) + 1;
    let inv_a = 256 - u16::from(alpha);
    ((a * u16::from(foreground) + inv_a * u16::from(background)) >> 8) as u8
}

/// `r_grassQuality`: scale of the LOD and thinning distances.
pub const QUALITY_SCALE: [f32; 5] = [0.5, 0.62, 0.74, 0.87, 1.0];
pub const MAX_QUALITY: u8 = QUALITY_SCALE.len() as u8 - 1;
