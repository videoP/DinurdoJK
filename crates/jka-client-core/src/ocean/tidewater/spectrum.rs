//! Tidewater `src/ocean/OceanFFT.js:26–51,83–124,177–233,605–634`,
//! `src/engine/render/Frame.js:51–55,108`, `src/ui/AppUI.js:56–77,95–117`.
//! WP1 SPEC.md OceanParams layout (224 bytes). Four cascades only, matching WP1/WP2.
//! The PCG, spectrum, bit reversal and twiddle generation are GPU code, not CPU.
//! JS Number arithmetic stays f64 until the exact WGSL f32 uniform packing boundary.

pub const FFT_SIZE: u32 = 256;
pub const CASCADES: usize = 4;
pub const DEFAULT_CASCADE_SIZES: [f64; CASCADES] = [733.0, 157.0, 33.3, 7.1];
pub const GRAVITY: f64 = 9.81;
pub const OCEAN_PARAMS_BYTES: usize = 224;
const TWO_PI: f64 = std::f64::consts::PI * 2.0;
const DEG2RAD: f64 = std::f64::consts::PI / 180.0;

#[derive(Clone, Copy, Debug)]
pub struct WaveSystem {
    pub scale: f64,
    pub wind_speed: f64,
    pub wind_direction: f64,
    pub fetch: f64,
    pub spread_blend: f64,
    pub swell: f64,
    pub peak_enhancement: f64,
    pub short_waves_fade: f64,
}
impl Default for WaveSystem {
    /// JS WaveSystem default values; wind m/s, direction degrees, fetch km.
    fn default() -> Self {
        Self { scale: 1.0, wind_speed: 8.0, wind_direction: 20.0, fetch: 200.0,
            spread_blend: 0.9, swell: 0.2, peak_enhancement: 3.3, short_waves_fade: 0.01 }
    }
}
impl WaveSystem {
    /// OceanFFT's default local system (not the generic WaveSystem defaults).
    pub fn local_default() -> Self {
        Self { wind_speed: 7.0, wind_direction: 25.0, fetch: 120.0,
            spread_blend: 0.85, swell: 0.05, ..Self::default() }
    }
    pub fn swell_default() -> Self {
        Self { scale: 0.48, wind_speed: 6.0, wind_direction: 5.0, fetch: 1200.0,
            spread_blend: 1.0, swell: 0.9, short_waves_fade: 0.1, ..Self::default() }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct OceanOptions {
    pub sizes: [f64; CASCADES],
    pub depth: f64,
    pub local: WaveSystem,
    pub swell: WaveSystem,
    pub choppiness: f64,
}
impl Default for OceanOptions {
    fn default() -> Self {
        Self { sizes: DEFAULT_CASCADE_SIZES, depth: 500.0, local: WaveSystem::local_default(),
            swell: WaveSystem::swell_default(), choppiness: 0.9 }
    }
}

/// CPU mirror; NOT a repr(C) GPU struct. Use pack() for the WGSL layout.
#[derive(Clone, Debug)]
pub struct OceanParams {
    pub sizes: [[f64; 4]; 4],
    pub cuts: [[f64; 4]; 4],
    pub sys_a: [[f64; 4]; 2],
    pub sys_b: [[f64; 4]; 2],
    pub choppiness: f64,
    pub foam_bias: f64,
    pub foam_gain: f64,
    pub foam_decay: f64,
    pub foam_add: f64,
    pub time: f64,
    pub depth: f64,
    pub seed: u32,
}
impl OceanParams {
    /// Explicit little-endian OceanParams ABI; vec4 stride 16, scalar stride 4.
    pub fn pack(&self) -> [u8; OCEAN_PARAMS_BYTES] {
        let mut out = [0; OCEAN_PARAMS_BYTES];
        fn f(out: &mut [u8], off: usize, value: f64) {
            out[off..off+4].copy_from_slice(&(value as f32).to_le_bytes());
        }
        fn arr(out: &mut [u8], off: usize, values: &[[f64; 4]]) {
            for (i, v) in values.iter().enumerate() {
                for (j, &x) in v.iter().enumerate() { f(out, off + i * 16 + j * 4, x); }
            }
        }
        arr(&mut out, 0, &self.sizes);
        arr(&mut out, 64, &self.cuts);
        arr(&mut out, 128, &self.sys_a);
        arr(&mut out, 160, &self.sys_b);
        for (i, x) in [self.choppiness, self.foam_bias, self.foam_gain, self.foam_decay,
            self.foam_add, self.time, self.depth].iter().copied().enumerate() {
            f(&mut out, 192 + i * 4, x);
        }
        out[220..224].copy_from_slice(&self.seed.to_le_bytes());
        out
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OceanKernel {
    InitSpectrum, Conjugate, CopyH0, FftRows, FftColumns,
    MipsADisplacement, MipsADerivatives, MipsBDisplacement, MipsBDerivatives,
}
#[derive(Clone, Copy, Debug)]
pub struct Dispatch {
    pub kernel: OceanKernel,
    /// Workgroup counts, NOT invocation counts.
    pub groups: [u32; 3],
}
const C: u32 = CASCADES as u32;
const INIT_GROUPS: [u32; 3] = [FFT_SIZE / 16, FFT_SIZE / 16, C];
const FFT_GROUPS: [u32; 3] = [FFT_SIZE, C, 1];
const MIP_A_GROUPS: [u32; 3] = [FFT_SIZE / 32, FFT_SIZE / 32, C];
const MIP_B_GROUPS: [u32; 3] = [1, 1, C];

/// Pure CPU dispatch description. Init is consumed before the time increment,
/// then the row/column/mip dispatches in one ordered compute pass.
pub struct OceanFrame {
    /// Present only when the original needsSpectrum flag was set.
    pub init: Option<([u8; OCEAN_PARAMS_BYTES], [Dispatch; 3])>,
    pub params: [u8; OCEAN_PARAMS_BYTES],
    pub dispatches: [Dispatch; 6],
}

#[derive(Clone)]
pub struct OceanFft {
    pub sizes: [f64; CASCADES],
    pub depth: f64,
    pub local: WaveSystem,
    pub swell: WaveSystem,
    pub params: OceanParams,
    pub time_scale: f64,
    pub needs_spectrum: bool,
}
impl OceanFft {
    /// JS OceanFFT constructor, CPU part (GPU initialization deferred).
    pub fn new(options: OceanOptions) -> Self {
        let mut fft = Self { sizes: options.sizes, depth: options.depth,
            local: options.local, swell: options.swell,
            params: OceanParams { sizes: [[0.0;4];4], cuts: [[0.0;4];4],
                sys_a: [[0.0;4];2], sys_b: [[0.0;4];2], choppiness: options.choppiness,
                foam_bias: 0.58, foam_gain: 3.0, foam_decay: 0.35, foam_add: 2.5,
                time: 0.0, depth: options.depth, seed: 1337 },
            time_scale: 1.0, needs_spectrum: true };
        fft.update_spectrum_uniforms();
        fft
    }
    pub fn set_cascade_sizes(&mut self, sizes: [f64; CASCADES]) {
        self.sizes = sizes;
        self.update_spectrum_uniforms();
    }
    /// Call after editing local/swell/depth/size parameters, as upstream does.
    /// Requeues init, conjugate and copy. CopyH0 clears GPU foam on execution; CPU time is not reset.
    pub fn update_spectrum_uniforms(&mut self) {
        for i in 0..CASCADES {
            let low = if i == 0 { 0.0001 } else { (TWO_PI / self.sizes[i]) * 6.0 };
            let high = if i == CASCADES-1 { 9999.0 } else { (TWO_PI / self.sizes[i+1]) * 6.0 };
            self.params.cuts[i] = [low, high, 0.0, 0.0];
            self.params.sizes[i] = [self.sizes[i], 0.0, 0.0, 0.0];
        }
        self.params.depth = self.depth;
        for (i, s) in [self.local, self.swell].iter().enumerate() {
            let fetch_m = s.fetch.max(1.0) * 1000.0;
            let u = s.wind_speed.max(0.1);
            let alpha = 0.076 * (GRAVITY * fetch_m / (u * u)).powf(-0.22);
            let peak_omega = 22.0 * (u * fetch_m / (GRAVITY * GRAVITY)).powf(-0.33);
            self.params.sys_a[i] = [s.scale, s.wind_direction * DEG2RAD, s.spread_blend, s.swell];
            self.params.sys_b[i] = [alpha, peak_omega, s.peak_enhancement, s.short_waves_fade];
        }
        self.needs_spectrum = true;
    }
    /// AppUI spectrum callback: returns frame.windDir (XZ), frame.windSpeed.
    /// Upstream frame initial windDir is separate; do not apply this at creation
    /// merely because the local WaveSystem has a default direction of 25 degrees.
    pub fn apply_spectrum_controls(&mut self, wind: f64, wind_dir: f64, fetch: f64, swell: f64) -> ([f32; 2], f32) {
        self.local.wind_speed = wind;
        self.local.wind_direction = wind_dir;
        self.local.fetch = fetch;
        self.swell.scale = swell;
        self.update_spectrum_uniforms();
        let a = wind_dir * DEG2RAD;
        ([a.cos() as f32, a.sin() as f32], wind as f32)
    }
    /// AppUI whitecaps callback. Not a spectrum invalidation.
    pub fn apply_whitecaps(&mut self, wind: f64, whitecaps: f64) {
        self.params.foam_bias = 0.5 + 0.16 * whitecaps + 0.01 * (wind - 7.0).clamp(-5.0, 12.0);
        self.params.foam_decay = 0.6 - 0.35 * whitecaps;
    }
    /// OceanFFT.update(dt), dt in seconds. Call once per simulation frame.
    /// Caller must execute returned work; dropping an init plan would lose the
    /// flag just as skipping the original dispatch would. frame.dt is unscaled.
    pub fn update(&mut self, dt: f64) -> OceanFrame {
        use self::OceanKernel::*;
        let init = if self.needs_spectrum {
            self.needs_spectrum = false;
            Some((self.params.pack(), [
                Dispatch { kernel: InitSpectrum, groups: INIT_GROUPS },
                Dispatch { kernel: Conjugate, groups: INIT_GROUPS },
                Dispatch { kernel: CopyH0, groups: INIT_GROUPS },
            ]))
        } else { None };
        self.params.time += dt * self.time_scale;
        OceanFrame { init, params: self.params.pack(), dispatches: [
            Dispatch { kernel: FftRows, groups: FFT_GROUPS },
            Dispatch { kernel: FftColumns, groups: FFT_GROUPS },
            Dispatch { kernel: MipsADisplacement, groups: MIP_A_GROUPS },
            Dispatch { kernel: MipsADerivatives, groups: MIP_A_GROUPS },
            Dispatch { kernel: MipsBDisplacement, groups: MIP_B_GROUPS },
            Dispatch { kernel: MipsBDerivatives, groups: MIP_B_GROUPS },
        ] }
    }
}
