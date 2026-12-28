//! Blue Water's ocean spectrum, FFT and foam field on wgpu.
//!
//! The three WGSL stages below are the preserved upstream files, without
//! shader edits. The host owns scheduling and integration with JKA surfaces.
//! Copyright (c) 2026 Bill Yang. MIT; see vendor/blue-water-sea-and-sky/LICENSE.

// Temporary facade for the upstream clipmap's 52-degree reference lens.
// The original naval_render crate is absent from the published reference tree.
extern crate self as naval_render;
pub mod camera {
    pub const DEFAULT_FOV_Y_DEGREES: f32 = 52.0;
}
/// The shared sky environment source calls blue-water-render's native registry (Slang stages).
/// Nothing this crate builds has a Slang mapping, so its layouts come straight from the device.
pub mod native {
    pub fn bind_group_layout(device: &wgpu::Device, desc: &wgpu::BindGroupLayoutDescriptor<'_>) -> wgpu::BindGroupLayout {
        device.create_bind_group_layout(desc)
    }
}
#[path = "../../../vendor/blue-water-sea-and-sky/ocean/src/geometry.rs"]
pub mod geometry;
pub mod foam_texture;
pub mod shader_composer;
pub mod shader_host;
pub mod original_surface;
pub mod submerged_mesh;
pub mod scene_copy;
pub mod under_mirror;
pub mod lake_ripples;
pub mod lake_rain;
pub mod reflection_tiles;
pub mod map_environment;
pub mod underwater;
pub mod underwater_optics;
pub mod caustics;
#[path = "../../../vendor/blue-water-sea-and-sky/sky/src/environment.rs"]
pub mod sky_environment;
pub mod surface_waves;
mod crest_limits;
#[path = "../../../vendor/blue-water-sea-and-sky/ocean/src/shore.rs"]
pub mod shore;
#[path = "../../../vendor/blue-water-sea-and-sky/ocean/src/hull_sea.rs"]
pub mod hull_sea;
pub mod lakes;
pub mod water_grade;
use blue_water_core::{sea_state, spectrum, whitecaps, CascadeInfo, QualityTier, WaveParameters};
use bytemuck::{Pod, Zeroable};
use wgpu::util::DeviceExt;

/// Common crest arithmetic for the native and JKA adapter paths.
pub const CREST_MATH_WGSL: &str = include_str!("crest_math.wgsl");
/// Same binding and arithmetic used by native geometry and the eye probe.
pub const CREST_CONTROL_WGSL: &str = concat!(include_str!("crest_math.wgsl"), "\n", include_str!("crest_control.wgsl"));

const FFT: &str = include_str!("../../../vendor/blue-water-sea-and-sky/ocean/shaders/fft.wgsl");
const RESOLVE: &str =
    include_str!("../../../vendor/blue-water-sea-and-sky/ocean/shaders/resolve.wgsl");
const MIPS: &str = include_str!("../../../vendor/blue-water-sea-and-sky/ocean/shaders/mips.wgsl");
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const BUBBLE_LIFE: f64 = 0.5;
const FOAM_SPREAD: f64 = 0.015;
const SPREAD_MOST: f64 = 1.0;
const ACROSS_SHARE: f64 = 0.25;
const SPREAD_LIMIT: f64 = 0.24;

#[repr(C)]
#[derive(Clone, Copy, Default, Pod, Zeroable)]
struct CascadeParams {
    a: [f32; 4],
    b: [f32; 4],
    c: [f32; 4],
    d: [f32; 4],
}
#[repr(C)]
#[derive(Clone, Copy, Default, Pod, Zeroable)]
struct FieldParams {
    time: [f32; 4],
    wind: [f32; 4],
    cascades: [CascadeParams; 3],
    /// xyz: 1 when cascade 0/1/2 carries visible waves (`cascade_visible`); fft.wgsl skips an inactive
    /// cascade and resolve.wgsl writes zeros for it.
    active: [f32; 4],
}
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct PassParams {
    radix: u32,
    span: u32,
    horizontal: u32,
    evolve: u32,
}

struct FieldSet {
    textures: [wgpu::Texture; 3],
    views: [wgpu::TextureView; 3],
}

pub struct WaveField {
    tier: Vec<CascadeInfo>,
    cascades: Vec<CascadeInfo>,
    n: u32,
    count: u32,
    sea: WaveParameters,
    built_for: Option<(WaveParameters, bool)>,
    breaking: Vec<whitecaps::CascadeBreaking>,
    surface_stats: surface_waves::SpectrumStats,
    spectrum: wgpu::Buffer,
    field_params: wgpu::Buffer,
    _scratch: [wgpu::Buffer; 2],
    sets: [FieldSet; 2],
    transform: wgpu::ComputePipeline,
    resolve: wgpu::ComputePipeline,
    mips: wgpu::ComputePipeline,
    passes: Vec<wgpu::BindGroup>,
    resolves: [wgpu::BindGroup; 2],
    mip_groups: [Vec<wgpu::BindGroup>; 2],
    current: usize,
    last_phase: f32,
    spectrum_fresh: bool,
    /// Cascades whose waves are visible (`cascade_visible`), from the last spectrum build.
    visible: [bool; 3],
    /// The active mask of the update begun last (`FieldParams::active`).
    active: [f32; 4],
    crest_limits: crest_limits::CrestLimits,
    /// `r_oceanLongWaves`: the first cascade rebuilt from this many waves
    /// (`sparse_long_waves`); 0 keeps upstream's spectrum.
    long_waves: u32,
    /// `r_oceanMediumWaves`: the same for the second cascade.
    medium_waves: u32,
    /// `r_oceanSmallWaveDetail`: height gain on the third cascade (fine chop).
    small_gain: f32,
    /// `r_oceanMediumWaveDetail`: height gain on the second cascade.
    medium_gain: f32,
    /// A map ocean's physics waves (jaPRO `BG_SailingSea`): when set, the
    /// first two cascades hold exactly these instead of Blue Water's draw.
    authored: Option<std::sync::Arc<Vec<LatticeWave>>>,
}

/// One wave of an authored lattice: the texel at signed index (`nx`, `nz`) of
/// `cascade` holds (`re`, `im`, `m`), its twin at (-`nx`, -`nz`) the conjugate
/// and -`m` (`spectrum::build_spectrum`'s layout).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LatticeWave {
    pub cascade: u32,
    pub nx: i32,
    pub nz: i32,
    pub re: f32,
    pub im: f32,
    pub m: f32,
}

/// Replace the cascades the authored lattice covers (0 and 1) with its waves
/// and recompute their statistics and the field's bounds.
fn apply_authored_lattice(wave: &mut spectrum::WaveSpectrum, lattice: &[LatticeWave], choppiness: f64) {
    for cascade in wave.cascades.iter_mut().take(2) {
        cascade.amplitudes.fill(0.0);
    }
    for entry in lattice {
        let Some(cascade) = wave.cascades.get_mut(entry.cascade as usize) else { continue };
        let n = cascade.resolution as i32;
        let half = n / 2;
        if entry.nx.abs() >= half || entry.nz.abs() >= half {
            continue;
        }
        let texel = |x: i32, z: i32| (z.rem_euclid(n) * n + x.rem_euclid(n)) as usize * 4;
        let (here, twin) = (texel(entry.nx, entry.nz), texel(-entry.nx, -entry.nz));
        cascade.amplitudes[here..here + 3].copy_from_slice(&[entry.re, entry.im, entry.m]);
        cascade.amplitudes[twin..twin + 3].copy_from_slice(&[entry.re, -entry.im, -entry.m]);
    }
    for index in 0..wave.cascades.len().min(2) {
        recompute_cascade_stats(&mut wave.cascades[index]);
    }
    refresh_bounds(wave, choppiness);
}

/// `build_spectrum`'s per-cascade statistics from its stored amplitudes.
/// A cascade whose waves can be seen: significant height (4 sigma) of at least 1 cm or RMS slope of at
/// least .003 (a sub-millimetre normal shift). Below both its FFT, resolve and foam are skipped and the
/// field holds zeros for it; e.g. a 1 m sea leaves the 1 km swell cascade inactive.
pub fn cascade_visible(cascade: &spectrum::CascadeSpectrum) -> bool {
    const MIN_SIGNIFICANT_HEIGHT_M: f64 = 0.01;
    const MIN_RMS_SLOPE: f64 = 0.003;
    let (variance, slope_variance, _) = cascade_stats(cascade);
    4.0 * variance.max(0.0).sqrt() >= MIN_SIGNIFICANT_HEIGHT_M
        || slope_variance.max(0.0).sqrt() >= MIN_RMS_SLOPE
}

/// Cascades the current spectrum keeps active (`cascade_visible`), for diagnostics.
impl WaveField {
    pub fn active_cascades(&self) -> [bool; 3] { self.visible }
}

fn recompute_cascade_stats(cascade: &mut spectrum::CascadeSpectrum) {
    let (variance, slope_variance, reach) = cascade_stats(cascade);
    cascade.variance = variance;
    cascade.slope_variance = slope_variance;
    cascade.slope_length = if slope_variance > 0.0 { 2.0 * reach / slope_variance } else { 0.0 };
}

/// (height variance, slope variance, slope-weighted |k| sum) of a cascade's drawn texels.
fn cascade_stats(cascade: &spectrum::CascadeSpectrum) -> (f64, f64, f64) {
    let n = cascade.resolution as usize;
    let signed = |i: usize| if i < n / 2 { i as i64 } else { i as i64 - n as i64 };
    let dk = 2.0 * std::f64::consts::PI / cascade.size;
    let (mut variance, mut slope_variance, mut reach) = (0.0, 0.0, 0.0);
    for (texel, a) in cascade.amplitudes.as_chunks::<4>().0.iter().enumerate() {
        if a[2] == 0.0 {
            continue;
        }
        let (fx, fz) = (signed(texel % n) as f64, signed(texel / n) as f64);
        let energy = f64::from(a[0]).powi(2) + f64::from(a[1]).powi(2);
        let k2 = (fx * fx + fz * fz) * dk * dk;
        variance += energy;
        slope_variance += energy * k2;
        reach += energy * k2.sqrt();
    }
    (variance, slope_variance, reach)
}

/// The field's height and horizontal-displacement bounds from every cascade.
fn refresh_bounds(wave: &mut spectrum::WaveSpectrum, choppiness: f64) {
    wave.max_height = wave.cascades.iter().flat_map(|c| c.amplitudes.as_chunks::<4>().0.iter())
        .filter(|a| a[2] != 0.0)
        .map(|a| (f64::from(a[0]).powi(2) + f64::from(a[1]).powi(2)).sqrt())
        .sum();
    wave.max_horizontal_displacement = choppiness.max(0.0) * wave.max_height;
}

/// `r_oceanLongWaves`: rebuild the first cascade (the long waves) from `count`
/// waves instead of the thousands of weak lattice modes `build_spectrum` draws.
/// Systematic importance sampling over the modes' energy: `count` evenly spaced
/// picks through the cumulative energy (a seeded start), each pick worth an
/// equal share of the cascade's energy, merged where a strong mode is picked
/// more than once. The kept modes keep their phase, direction and wavelength,
/// the rest are zeroed, and the cascade's total energy is unchanged, so height
/// and the spectrum's shape and spread hold while the wave count drops. The
/// GPU still evolves and transforms the same lattice; only its contents change.
fn sparse_long_waves(wave: &mut spectrum::WaveSpectrum, cascade_index: usize, count: u32, seed: f64, choppiness: f64) {
    let Some(cascade) = wave.cascades.get_mut(cascade_index) else { return };
    let n = cascade.resolution as usize;
    let signed = |i: usize| if i < n / 2 { i as i64 } else { i as i64 - n as i64 };
    // One canonical member per +/- pair (as build_spectrum draws them), with its energy.
    let mut modes: Vec<(usize, f64)> = Vec::new();
    for z in 0..n {
        for x in 0..n {
            let (nx, nz) = (signed(x), signed(z));
            if nz < 0 || (nz == 0 && nx <= 0) {
                continue;
            }
            let a = &cascade.amplitudes[(z * n + x) * 4..(z * n + x) * 4 + 4];
            let energy = f64::from(a[0]).powi(2) + f64::from(a[1]).powi(2);
            if a[2] != 0.0 && energy > 0.0 {
                modes.push((z * n + x, energy));
            }
        }
    }
    let total: f64 = modes.iter().map(|(_, e)| e).sum();
    if total <= 0.0 || count as usize >= modes.len() {
        return;
    }
    let step = total / f64::from(count);
    let mut next = (seed * 0.618_033_988_749_895 + 0.5 + cascade_index as f64 * 0.754_877_666_246_693)
        .rem_euclid(1.0) * step;
    let mut cumulative = 0.0;
    for &(texel, energy) in &modes {
        cumulative += energy;
        let mut picks = 0u32;
        while next < cumulative {
            picks += 1;
            next += step;
        }
        let scale = if picks > 0 { (f64::from(picks) * step / energy).sqrt() } else { 0.0 };
        let (x, z) = (texel % n, texel / n);
        let twin = ((n - z) % n) * n + (n - x) % n;
        for t in [texel, twin] {
            cascade.amplitudes[t * 4] = (f64::from(cascade.amplitudes[t * 4]) * scale) as f32;
            cascade.amplitudes[t * 4 + 1] = (f64::from(cascade.amplitudes[t * 4 + 1]) * scale) as f32;
        }
    }
    // build_spectrum's statistics, recomputed from the rewritten amplitudes.
    recompute_cascade_stats(cascade);
    refresh_bounds(wave, choppiness);
}

/// `r_oceanSmallWaveDetail`: multiply one cascade's wave heights by `gain`
/// (its statistics and the field's height bound follow).
fn scale_cascade(wave: &mut spectrum::WaveSpectrum, cascade_index: usize, gain: f32, choppiness: f64) {
    let Some(cascade) = wave.cascades.get_mut(cascade_index) else { return };
    for a in cascade.amplitudes.as_chunks_mut::<4>().0 {
        a[0] *= gain;
        a[1] *= gain;
    }
    let g2 = f64::from(gain) * f64::from(gain);
    cascade.variance *= g2;
    cascade.slope_variance *= g2;
    refresh_bounds(wave, choppiness);
}

fn uniform(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::COMPUTE,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}
fn storage(binding: u32, read_only: bool) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::COMPUTE,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Storage { read_only },
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}
fn sampled(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::COMPUTE,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2Array,
            multisampled: false,
        },
        count: None,
    }
}
fn output(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::COMPUTE,
        ty: wgpu::BindingType::StorageTexture {
            access: wgpu::StorageTextureAccess::WriteOnly,
            format: FORMAT,
            view_dimension: wgpu::TextureViewDimension::D2Array,
        },
        count: None,
    }
}
fn level_view(texture: &wgpu::Texture, mip: u32) -> wgpu::TextureView {
    texture.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        base_mip_level: mip,
        mip_level_count: Some(1),
        ..Default::default()
    })
}
fn pipeline(
    device: &wgpu::Device,
    name: &'static str,
    shader: &str,
    layout: &wgpu::BindGroupLayout,
    entry: &str,
) -> wgpu::ComputePipeline {
    let compilation_started = std::time::Instant::now();
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(name),
        source: wgpu::ShaderSource::Wgsl(shader.into()),
    });
    let pipe_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(name),
        bind_group_layouts: &[Some(layout)],
        immediate_size: 0,
    });
    let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some(name),
        layout: Some(&pipe_layout),
        module: &module,
        entry_point: Some(entry),
        compilation_options: Default::default(),
        cache: None,
    });
    eprintln!("[BLUE WATER COMPILE] {name}: {:.3} ms (module + pipeline)", compilation_started.elapsed().as_secs_f64() * 1000.0);
    pipeline
}
fn fft_radices(n: u32) -> Vec<u32> {
    assert!(n.is_power_of_two() && n >= 2);
    let bits = n.ilog2();
    let passes = bits.div_ceil(4);
    (0..passes)
        .map(|i| 1 << (bits / passes + u32::from(i < bits % passes)))
        .collect()
}

impl WaveField {
    pub fn new(device: &wgpu::Device, quality: QualityTier) -> Self {
        let tier = quality.cascades();
        let n = tier[0].resolution;
        let count = tier.len() as u32;
        let top = (n / 16).ilog2();
        let cells = u64::from(n) * u64::from(n) * u64::from(count);
        let spectrum = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Blue Water spectrum"),
            size: cells * 16,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let scratch: [wgpu::Buffer; 2] = std::array::from_fn(|i| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(if i == 0 {
                    "Blue Water FFT A"
                } else {
                    "Blue Water FFT B"
                }),
                size: cells * 32,
                usage: wgpu::BufferUsages::STORAGE,
                mapped_at_creation: false,
            })
        });
        let field_params = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Blue Water field parameters"),
            size: std::mem::size_of::<FieldParams>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let sets: [FieldSet; 2] = std::array::from_fn(|set| {
            let textures: [wgpu::Texture; 3] = std::array::from_fn(|kind| {
                device.create_texture(&wgpu::TextureDescriptor {
                    label: Some(match kind {
                        0 => "Blue Water displacement",
                        1 => "Blue Water derivatives",
                        _ => "Blue Water extras",
                    }),
                    size: wgpu::Extent3d {
                        width: n,
                        height: n,
                        depth_or_array_layers: count,
                    },
                    mip_level_count: top + 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: FORMAT,
                    usage: wgpu::TextureUsages::STORAGE_BINDING
                        | wgpu::TextureUsages::TEXTURE_BINDING
                        | wgpu::TextureUsages::COPY_SRC,
                    view_formats: &[],
                })
            });
            let views = std::array::from_fn(|i| {
                textures[i].create_view(&wgpu::TextureViewDescriptor {
                    dimension: Some(wgpu::TextureViewDimension::D2Array),
                    ..Default::default()
                })
            });
            let _ = set;
            FieldSet { textures, views }
        });
        let transform_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Blue Water FFT layout"),
            entries: &[
                uniform(0),
                uniform(1),
                storage(2, true),
                storage(3, true),
                storage(4, false),
            ],
        });
        let resolve_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Blue Water resolve layout"),
            entries: &[
                uniform(0),
                uniform(1),
                storage(2, true),
                sampled(3),
                output(4),
                output(5),
                output(6),
                sampled(7),
            ],
        });
        let mip_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Blue Water mips layout"),
            entries: &[
                sampled(0),
                sampled(1),
                sampled(2),
                output(3),
                output(4),
                output(5),
            ],
        });
        let transform = pipeline(
            device,
            "Blue Water FFT",
            FFT,
            &transform_layout,
            "transform",
        );
        let resolve = pipeline(
            device,
            "Blue Water resolve",
            RESOLVE,
            &resolve_layout,
            "resolve",
        );
        let mips = pipeline(device, "Blue Water mips", MIPS, &mip_layout, "downsample");
        let pass_buffer = |params: PassParams| {
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Blue Water FFT pass"),
                contents: bytemuck::bytes_of(&params),
                usage: wgpu::BufferUsages::UNIFORM,
            })
        };
        let radices = fft_radices(n);
        let mut passes = Vec::new();
        let mut make_pass = |index: usize, params: PassParams| {
            let control = pass_buffer(params);
            passes.push(device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Blue Water FFT pass"),
                layout: &transform_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: field_params.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: control.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: spectrum.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: scratch[(index + 1) % 2].as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 4,
                        resource: scratch[index % 2].as_entire_binding(),
                    },
                ],
            }));
        };
        let mut span = 1;
        let mut index = 0;
        for (i, radix) in radices.iter().copied().enumerate() {
            make_pass(
                index,
                PassParams {
                    radix,
                    span,
                    horizontal: 1,
                    evolve: u32::from(i == 0),
                },
            );
            span *= radix;
            index += 1;
        }
        span = 1;
        for radix in radices.iter().copied().take(radices.len() - 1) {
            make_pass(
                index,
                PassParams {
                    radix,
                    span,
                    horizontal: 0,
                    evolve: 0,
                },
            );
            span *= radix;
            index += 1;
        }
        let final_source = &scratch[(index - 1) % 2];
        let final_pass = pass_buffer(PassParams {
            radix: *radices.last().unwrap(),
            span,
            horizontal: 0,
            evolve: 0,
        });
        let resolves = std::array::from_fn(|set| {
            let previous_extras = level_view(&sets[1 - set].textures[2], 0);
            let previous_displacement = level_view(&sets[1 - set].textures[0], 0);
            let outputs: [wgpu::TextureView; 3] =
                std::array::from_fn(|i| level_view(&sets[set].textures[i], 0));
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Blue Water resolve"),
                layout: &resolve_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: field_params.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: final_pass.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: final_source.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: wgpu::BindingResource::TextureView(&previous_extras),
                    },
                    wgpu::BindGroupEntry {
                        binding: 4,
                        resource: wgpu::BindingResource::TextureView(&outputs[0]),
                    },
                    wgpu::BindGroupEntry {
                        binding: 5,
                        resource: wgpu::BindingResource::TextureView(&outputs[1]),
                    },
                    wgpu::BindGroupEntry {
                        binding: 6,
                        resource: wgpu::BindingResource::TextureView(&outputs[2]),
                    },
                    wgpu::BindGroupEntry {
                        binding: 7,
                        resource: wgpu::BindingResource::TextureView(&previous_displacement),
                    },
                ],
            })
        });
        let mip_groups = std::array::from_fn(|set| {
            (1..=top)
                .map(|mip| {
                    let source: [wgpu::TextureView; 3] =
                        std::array::from_fn(|i| level_view(&sets[set].textures[i], mip - 1));
                    let output: [wgpu::TextureView; 3] =
                        std::array::from_fn(|i| level_view(&sets[set].textures[i], mip));
                    let entries: Vec<_> = source
                        .iter()
                        .chain(output.iter())
                        .enumerate()
                        .map(|(i, view)| wgpu::BindGroupEntry {
                            binding: i as u32,
                            resource: wgpu::BindingResource::TextureView(view),
                        })
                        .collect();
                    device.create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some("Blue Water mip"),
                        layout: &mip_layout,
                        entries: &entries,
                    })
                })
                .collect()
        });
        let crest_limits = crest_limits::CrestLimits::new(device, &sets, &field_params, n, count);
        Self {
            crest_limits,
            long_waves: 0,
            medium_waves: 0,
            small_gain: 1.0,
            medium_gain: 1.0,
            authored: None,
            tier: tier.clone(),
            cascades: tier,
            n,
            count,
            sea: WaveParameters::default(),
            built_for: None,
            breaking: Vec::new(),
            surface_stats: surface_waves::SpectrumStats::default(),
            spectrum,
            field_params,
            _scratch: scratch,
            sets,
            transform,
            resolve,
            mips,
            passes,
            resolves,
            mip_groups,
            current: 0,
            last_phase: -1.0,
            spectrum_fresh: false,
            visible: [true; 3],
            active: [1.0; 4],
        }
    }

    pub fn current_index(&self) -> usize {
        self.current
    }
    pub fn set_crest_limits(&mut self, enabled: bool) {
        if enabled && !self.crest_limits.enabled { self.spectrum_fresh = true; }
        self.crest_limits.enabled = enabled;
    }
    pub fn request_update(&mut self) {
        self.spectrum_fresh = true;
    }
    pub fn crest_limits_buffer(&self) -> &wgpu::Buffer {
        &self.crest_limits.buffer
    }
    pub fn prepare_composite_crest_limits(&mut self, device: &wgpu::Device, waves: &surface_waves::SurfaceWaves) {
        self.crest_limits.prepare_composite(device, waves, &self.field_params);
    }
    pub fn views_for(&self, set: usize) -> &[wgpu::TextureView; 3] {
        &self.sets[set].views
    }
    pub fn resolution(&self) -> u32 {
        self.n
    }
    /// `r_oceanLongWaves` / `r_oceanMediumWaves`; a change rebuilds the
    /// spectrum at the next update.
    pub fn set_long_waves(&mut self, long: u32, medium: u32) {
        if (self.long_waves, self.medium_waves) != (long, medium) {
            self.long_waves = long;
            self.medium_waves = medium;
            self.built_for = None;
        }
    }

    /// A map ocean's physics waves for the first two cascades, or None for
    /// Blue Water's own; a change rebuilds the spectrum.
    pub fn set_authored_lattice(&mut self, lattice: Option<std::sync::Arc<Vec<LatticeWave>>>) {
        let same = match (&self.authored, &lattice) {
            (Some(a), Some(b)) => std::sync::Arc::ptr_eq(a, b) || a == b,
            (None, None) => true,
            _ => false,
        };
        if !same {
            self.authored = lattice;
            self.built_for = None;
        }
    }

    /// `r_oceanMediumWaveDetail` / `r_oceanSmallWaveDetail`: height gains on the
    /// medium and fine-chop cascades; a change rebuilds the spectrum.
    pub fn set_wave_detail_gains(&mut self, medium: f32, small: f32) {
        let clean = |g: f32| if g.is_finite() { g.clamp(0.0, 16.0) } else { 1.0 };
        let (medium, small) = (clean(medium), clean(small));
        if (self.medium_gain, self.small_gain) != (medium, small) {
            self.medium_gain = medium;
            self.small_gain = small;
            self.built_for = None;
        }
    }

    pub fn cascades(&self) -> &[CascadeInfo] {
        &self.cascades
    }
    pub fn surface_stats(&self) -> &surface_waves::SpectrumStats {
        &self.surface_stats
    }
    pub fn sea(&self) -> WaveParameters {
        self.sea
    }
    pub fn input_parameters(&self) -> WaveParameters {
        self.built_for.map_or(WaveParameters::default(), |(params, _)| params)
    }
    pub fn breaking(&self) -> &[whitecaps::CascadeBreaking] {
        &self.breaking
    }
    pub fn displacement(&self) -> &wgpu::TextureView {
        &self.sets[self.current].views[0]
    }
    pub fn derivatives(&self) -> &wgpu::TextureView {
        &self.sets[self.current].views[1]
    }
    pub fn extras(&self) -> &wgpu::TextureView {
        &self.sets[self.current].views[2]
    }
    pub fn textures(&self) -> &[wgpu::Texture; 3] {
        &self.sets[self.current].textures
    }

    pub fn rebuild_spectrum(
        &mut self,
        queue: &wgpu::Queue,
        params: WaveParameters,
        realistic: bool,
    ) {
        if self.built_for == Some((params, realistic)) {
            return;
        }
        self.sea = sea_state::drawn_sea(&params, realistic);
        // Explicit wavelengths also need room in the FFT tiles. The upstream
        // growth rule does not require its automatic height/wind sea-state policy.
        self.cascades = sea_state::sea_state_cascades(&self.tier, self.sea.peak_wavelength);
        let mut wave = spectrum::build_spectrum(&self.cascades, &self.sea);
        if let Some(lattice) = &self.authored {
            // The physics waves exactly: no thinning or gain of their own.
            apply_authored_lattice(&mut wave, lattice, self.sea.choppiness);
        } else {
            for (cascade, count) in [self.long_waves, self.medium_waves].into_iter().enumerate() {
                if count > 0 {
                    sparse_long_waves(&mut wave, cascade, count, self.sea.seed, self.sea.choppiness);
                }
            }
            if (self.medium_gain - 1.0).abs() > 1e-6 {
                scale_cascade(&mut wave, 1, self.medium_gain, self.sea.choppiness);
            }
        }
        if (self.small_gain - 1.0).abs() > 1e-6 {
            scale_cascade(&mut wave, 2, self.small_gain, self.sea.choppiness);
        }
        let before = self.visible;
        for (c, cascade) in wave.cascades.iter().enumerate().take(3) {
            self.visible[c] = cascade_visible(cascade);
        }
        if before != self.visible {
            eprintln!("[BLUE WATER] FFT cascades active (1 km / 181 m / 31 m tiles): {:?}", self.visible);
        }
        self.surface_stats = surface_waves::SpectrumStats::from_spectrum(&wave);
        self.surface_stats.set_shore_tables(&wave, self.sea.wind_speed);
        let n = self.n as usize;
        let count = self.count as usize;
        let mut atlas = vec![0f32; n * n * count * 4];
        for (c, cascade) in wave.cascades.iter().enumerate() {
            for z in 0..n {
                let row = &cascade.amplitudes[z * n * 4..(z + 1) * n * 4];
                atlas[(z * count + c) * n * 4..(z * count + c + 1) * n * 4].copy_from_slice(row);
            }
        }
        queue.write_buffer(&self.spectrum, 0, bytemuck::cast_slice(&atlas));
        let (wz, wx) = self.sea.wind_direction.sin_cos();
        self.breaking = whitecaps::cascade_breaking(&wave, wx, wz, self.sea.choppiness.max(0.0));
        self.built_for = Some((params, realistic));
        self.spectrum_fresh = true;
    }

    /// Encodes only Blue Water work. The caller should skip this when another backend is active.
    /// Foam lifetime is expressed in periods, as in the upstream field.
    pub fn update(
        &mut self,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        params: WaveParameters,
        realistic: bool,
        time: f64,
        dt: f64,
        foam_coverage: f64,
        foam_lifetime: f64,
    ) -> bool {
        if !self.begin_update(queue, encoder, params, realistic, time, dt, foam_coverage, foam_lifetime) {
            return false;
        }
        self.encode_transform_passes(encoder, 0..self.transform_pass_count());
        self.finish_update(encoder);
        true
    }

    /// FFT transform passes of one update (`encode_transform_passes`).
    pub fn transform_pass_count(&self) -> usize {
        self.passes.len()
    }

    /// An update split over rendered frames: `begin_update` (spectrum and
    /// field controls for `time`), the transform passes in order in any
    /// slices, then `finish_update` (resolve, mips, crest limits, publish).
    /// The published field stays the previous one until `finish_update`:
    /// resolve writes the other half of the output ping-pong. Same passes and
    /// inputs as `update`. Returns false when there is nothing to update.
    pub fn begin_update(
        &mut self,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        params: WaveParameters,
        realistic: bool,
        time: f64,
        dt: f64,
        foam_coverage: f64,
        foam_lifetime: f64,
    ) -> bool {
        self.rebuild_spectrum(queue, params, realistic);
        if self.spectrum_fresh && self.crest_limits.enabled { self.crest_limits.reset(encoder); }
        let phase = time.rem_euclid(spectrum::FOLD_PERIOD) / spectrum::FOLD_PERIOD;
        if !self.spectrum_fresh && dt <= 0.0 && phase as f32 == self.last_phase {
            return false;
        }
        self.spectrum_fresh = false;
        self.last_phase = phase as f32;
        let (wz, wx) = self.sea.wind_direction.sin_cos();
        whitecaps::set_breaking_thresholds(
            &mut self.breaking,
            whitecaps::whitecap_depth(params.wind_speed, foam_coverage),
        );
        let n = self.n;
        let mut field = FieldParams {
            time: [
                phase as f32,
                self.sea.choppiness as f32,
                dt.max(0.0) as f32,
                (std::f64::consts::TAU * (time / 90.0).fract()) as f32,
            ],
            wind: [wx as f32, wz as f32, n as f32, self.count as f32],
            ..Default::default()
        };
        for (c, breaking) in self.breaking.iter().enumerate() {
            let cascade = self.cascades[c];
            let decay = (foam_lifetime * breaking.period).max(1e-3);
            let texel = cascade.size / f64::from(n);
            let gain = dt.max(0.0) / (texel * texel);
            let period = breaking.period;
            let wavelength = spectrum::GRAVITY * period * period / std::f64::consts::TAU;
            let along = if period > 0.0 {
                SPREAD_MOST.min(FOAM_SPREAD * wavelength * wavelength / period)
            } else {
                0.0
            };
            let across = along * ACROSS_SHARE;
            let (streaks, lines) = if c == 1 {
                let t = ((params.wind_speed - 13.0) / 7.0).clamp(0.0, 1.0);
                let strength = t * t * (3.0 - 2.0 * t);
                if strength > 0.0 {
                    let drift = 0.035 * params.wind_speed / texel;
                    let cycles = cascade.size / 18.0;
                    let mut pair = [(-wz * cycles).round() as f32, (wx * cycles).round() as f32];
                    if pair == [0.0, 0.0] {
                        pair = [0.0, 1.0];
                    }
                    (
                        [
                            (drift * wx) as f32,
                            (drift * wz) as f32,
                            30.0,
                            (0.03 * strength) as f32,
                        ],
                        [
                            pair[0],
                            pair[1],
                            (0.035 * params.wind_speed / texel) as f32,
                            0.8,
                        ],
                    )
                } else {
                    ([0.0; 4], [0.0; 4])
                }
            } else {
                ([0.0; 4], [0.0; 4])
            };
            field.cascades[c] = CascadeParams {
                a: [
                    (std::f64::consts::TAU / cascade.size) as f32,
                    decay as f32,
                    breaking.threshold.min(1e4) as f32,
                    (decay * BUBBLE_LIFE) as f32,
                ],
                b: [
                    breaking.compression as f32,
                    breaking.face as f32,
                    SPREAD_LIMIT.min(gain * (along * wx * wx + across * wz * wz)) as f32,
                    SPREAD_LIMIT.min(gain * (along * wz * wz + across * wx * wx)) as f32,
                ],
                c: streaks,
                d: lines,
            };
        }
        // Wind streaks (cascade 1) need the cascade even when its waves are tiny.
        field.active = std::array::from_fn(|c| {
            let streaks = c < 3 && field.cascades[c].c[3] > 0.0;
            f32::from(u8::from(c < self.count as usize && (self.visible.get(c).copied().unwrap_or(true) || streaks)))
        });
        self.active = field.active;
        queue.write_buffer(&self.field_params, 0, bytemuck::bytes_of(&field));
        true
    }

    /// Transform passes `range` of the update begun last, in order.
    pub fn encode_transform_passes(&self, encoder: &mut wgpu::CommandEncoder, range: std::ops::Range<usize>) {
        let range = range.start.min(self.passes.len())..range.end.min(self.passes.len());
        // Every cascade flat (height 0): resolve alone writes the zeros.
        if range.is_empty() || self.active[..self.count as usize].iter().all(|a| *a < 0.5) {
            return;
        }
        let n = self.n;
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("Blue Water waves"),
            timestamp_writes: None,
        });
        pass.set_pipeline(&self.transform);
        for group in &self.passes[range] {
            pass.set_bind_group(0, group, &[]);
            pass.dispatch_workgroups((n * self.count).div_ceil(16), n.div_ceil(16), 1);
        }
    }

    /// Resolve, mips and crest limits into the other output half; publish it.
    pub fn finish_update(&mut self, encoder: &mut wgpu::CommandEncoder) {
        let n = self.n;
        let next = 1 - self.current;
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("Blue Water resolve"),
            timestamp_writes: None,
        });
        pass.set_pipeline(&self.resolve);
        pass.set_bind_group(0, &self.resolves[next], &[]);
        pass.dispatch_workgroups(n.div_ceil(8), n.div_ceil(8), self.count);
        pass.set_pipeline(&self.mips);
        for (mip, group) in self.mip_groups[next].iter().enumerate() {
            let size = n >> (mip + 1);
            pass.set_bind_group(0, group, &[]);
            pass.dispatch_workgroups(size.div_ceil(8), size.div_ceil(8), self.count);
        }
        drop(pass);
        self.crest_limits.encode(encoder, next, n, self.count);
        self.current = next;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upstream_fft_and_foam_dispatch_validate_on_gpu() {
        futures_lite::future::block_on(async {
            let instance = wgpu::Instance::default();
            let adapter = instance
                .request_adapter(&wgpu::RequestAdapterOptions::default())
                .await
                .expect("GPU adapter for Blue Water validation");
            let (device, queue) = adapter
                .request_device(&wgpu::DeviceDescriptor {
                    required_limits: adapter.limits(),
                    ..Default::default()
                })
                .await
                .expect("GPU device");
            let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
            let mut field = WaveField::new(&device, QualityTier::High);
            let mut encoder = device.create_command_encoder(&Default::default());
            assert!(field.update(
                &queue,
                &mut encoder,
                WaveParameters::default(),
                true,
                1.0 / 48.0,
                1.0 / 48.0,
                1.0,
                1.0
            ));
            let surface = surface_waves::SurfaceWaves::new(&device, &field);
            surface.write(&queue, &field, 1.0 / 48.0, 1.0, 1.0);
            let _surface_group = surface.group(&field);
            let uniforms = surface_waves::WaveUniforms::from_field(
                &field, 1.0 / 48.0, 1.0, 1.0,
            );
            assert_eq!(uniforms.info[1], 3.0);
            assert_eq!(uniforms.info[2], 256.0);
            assert!(uniforms.tile[..3].iter().all(|size| *size > 0.0));
            let n = field.resolution();
            let read = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Blue Water displacement readback"),
                size: u64::from(n) * u64::from(n) * 8,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            });
            encoder.copy_texture_to_buffer(
                wgpu::TexelCopyTextureInfo {
                    texture: &field.textures()[0],
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                wgpu::TexelCopyBufferInfo {
                    buffer: &read,
                    layout: wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(n * 8),
                        rows_per_image: Some(n),
                    },
                },
                wgpu::Extent3d {
                    width: n,
                    height: n,
                    depth_or_array_layers: 1,
                },
            );
            queue.submit(Some(encoder.finish()));
            read.slice(..).map_async(wgpu::MapMode::Read, |_| {});
            device
                .poll(wgpu::PollType::Wait {
                    submission_index: None,
                    timeout: None,
                })
                .expect("Blue Water GPU submission");
            assert!(
                scope.pop().await.is_none(),
                "Blue Water GPU validation error"
            );
            let bytes = read
                .slice(..)
                .get_mapped_range()
                .expect("Blue Water displacement map");
            assert!(
                bytes.iter().any(|&byte| byte != 0),
                "Blue Water FFT produced empty displacement"
            );
        });
    }
}
