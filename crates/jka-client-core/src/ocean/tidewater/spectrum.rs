//! Tidewater `src/ocean/OceanFFT.js:26–51,83–124,177–233,605–634`,
//! `src/engine/render/Frame.js:51–55,108`, `src/ui/AppUI.js:56–77,95–117`.
//! WP1 SPEC.md OceanParams layout (224 bytes), then `Sailing`'s 48. Four cascades only, matching WP1/WP2.
//! The PCG, spectrum, bit reversal and twiddle generation are GPU code, not CPU.
//! JS Number arithmetic stays f64 until the exact WGSL f32 uniform packing boundary.

pub const FFT_SIZE: u32 = 256;
pub const CASCADES: usize = 4;
pub const DEFAULT_CASCADE_SIZES: [f64; CASCADES] = [733.0, 157.0, 33.3, 7.1];
pub const GRAVITY: f64 = 9.81;
pub const OCEAN_PARAMS_BYTES: usize = 272;
/// `OceanParams.sailing.w`, the swell's phase: rewritten every frame, between wave fields.
pub const SAILING_PHASE_OFFSET: u64 = 224 + 12;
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
    /// x tile (m), yz whole cells the foam is carried (`set_foam_drift`).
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
    pub sailing: Option<Sailing>,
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
        if let Some(s) = &self.sailing { arr(&mut out, 224, &s.uniform); }
        out
    }
}

/// Cascades a jaPRO map sea replaces: its two physics wave tiles.
pub const SAILING_TILES: usize = 2;
/// `SAILING_SEA_FOLD_PERIOD` (bg_sailing.h): every physics wave turns whole times in it.
pub const SAILING_FOLD_SECONDS: f64 = 4096.0;

/// A jaPRO map ocean's sea (`BG_SailingSea`, what the server and prediction float in) as
/// Tidewater draws it: `tw_sailing_sea.slang` samples it as bg_sailing.c's `SS_Sample` does.
#[derive(Clone, Debug)]
pub struct Sailing {
    tiles: [f64; SAILING_TILES],
    /// Where the physics waves end (rad/m).
    band_end: f64,
    /// `OceanParams.sailing`, `sailingSwell`, `sailingSwell2`.
    uniform: [[f64; 4]; 3],
    /// The swell's radians per second.
    swell_rate: f64,
}
impl Sailing {
    pub fn new(sea: &jka_movement::SailingSea) -> Self {
        let units = f64::from(super::super::OCEAN_UNITS_PER_METER);
        let tiles = [f64::from(sea.tile_sizes[0]), f64::from(sea.tile_sizes[1])];
        // SS_BuildSpectrum's bandHi[1].
        let band_end = (8.0 * TWO_PI / f64::from(sea.tile_sizes[2]).max(1.0))
            .min(std::f64::consts::PI * f64::from(FFT_SIZE) / tiles[1].max(1.0) / 2.0);
        // SS_Sample's analytic swell.
        let blend = f64::from(sea.fft_blend).clamp(0.0, 1.0);
        let (amplitude, wavelength) = (f64::from(sea.swell_amplitude), f64::from(sea.swell_wavelength));
        let swell = blend < 1.0 && wavelength > 0.0 && amplitude > 0.0;
        let heading = f64::from(sea.direction_degrees) * DEG2RAD;
        let steep = (amplitude * TWO_PI / wavelength.max(1e-3)).max(1e-5);
        Self { tiles, band_end,
            uniform: [
                [1.0, blend, f64::from(sea.choppiness), 0.0],
                if swell { [heading.cos(), -heading.sin(), amplitude / units * (1.0 - blend), TWO_PI * units / wavelength] }
                    else { [1.0, 0.0, 0.0, 0.0] },
                [if swell { 0.9 * f64::from(sea.swell_steepness) / steep } else { 0.0 }, 0.0, 0.0, 0.0],
            ],
            swell_rate: if swell { TWO_PI * f64::from(sea.swell_speed) / wavelength } else { 0.0 } }
    }
    pub fn set_phase(&mut self, seconds: f64) { self.uniform[0][3] = self.swell_phase(seconds); }
    /// `OceanParams.sailing.w` at `seconds` of server time.
    pub fn swell_phase(&self, seconds: f64) -> f64 { (self.swell_rate * seconds).rem_euclid(TWO_PI) }

    /// The waves as cascades 0 and 1 of the `h0` buffer (after Copy_H0: h0(k), conj h0(-k)) and of
    /// `waveData` (k, 1/|k|, rad/s), for the whole of both.
    ///
    /// Physics: a wave is 2 Re(a e^{i(k.x - wt)}). FFT_Rows: h0(K) = A gives 2 Re(A e^{i(K.x + wt)}),
    /// so K = -k and A = conj a. A texel is sampled half a texel past its lattice point, which
    /// A's phase makes up for.
    pub fn buffers(&self, waves: &[jka_movement::SailingSeaWave]) -> [Vec<[f32; 4]>; 2] {
        let n = FFT_SIZE as i32;
        let texels = (n * n) as usize;
        let mut h0 = vec![[0.0f32; 4]; texels * SAILING_TILES];
        let mut wave = vec![[0.0f32; 4]; texels * SAILING_TILES];
        for w in waves {
            let tile = w.cascade as usize;
            if tile >= SAILING_TILES || w.nx.abs() >= n / 2 || w.nz.abs() >= n / 2 || (w.nx, w.nz) == (0, 0) { continue; }
            let at = |x: i32, z: i32| tile * texels + ((z + n / 2) * n + x + n / 2) as usize;
            let (nx, nz) = (-w.nx, -w.nz);
            let turn = std::f64::consts::PI * f64::from(nx + nz) / f64::from(n);
            let (re, im) = (f64::from(w.re), -f64::from(w.im));
            let a = [(re * turn.cos() - im * turn.sin()) as f32, (re * turn.sin() + im * turn.cos()) as f32];
            let dk = TWO_PI / self.tiles[tile];
            let omega = TWO_PI / SAILING_FOLD_SECONDS * f64::from(w.m);
            for (x, z, forward) in [(nx, nz, true), (-nx, -nz, false)] {
                let (kx, kz) = (f64::from(x) * dk, f64::from(z) * dk);
                let i = at(x, z);
                if forward { h0[i][..2].copy_from_slice(&a); } else { h0[i][2..].copy_from_slice(&[a[0], -a[1]]); }
                wave[i] = [kx as f32, kz as f32, (1.0 / kx.hypot(kz)) as f32, omega as f32];
            }
        }
        [h0, wave]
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
                time: 0.0, depth: options.depth, seed: 1337, sailing: None },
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
        if let Some(s) = &self.params.sailing {
            // The map's own tiles (`Sailing::h0` fills them); Tidewater's start above their band.
            for c in 0..SAILING_TILES {
                self.params.cuts[c] = [1.0, 0.0, 0.0, 0.0];
                self.params.sizes[c] = [s.tiles[c], 0.0, 0.0, 0.0];
            }
            self.params.cuts[SAILING_TILES][0] = s.band_end;
        }
        self.params.depth = self.depth;
        for (i, s) in [self.local, self.swell].iter().enumerate() {
            let fetch_m = s.fetch.max(1.0) * 1000.0;
            let u = s.wind_speed.max(0.1);
            let alpha = 0.076 * (GRAVITY * fetch_m / (u * u)).powf(-0.22);
            let peak_omega = 22.0 * (u * fetch_m / (GRAVITY * GRAVITY)).powf(-0.33);
            // FFT_Rows runs h0(K) as e^{i(K.x + wt)}, which travels toward -K: peak the spectrum at
            // the half turn so the waves travel toward `wind_direction`. Upstream does not, and
            // its waves run into the wind.
            self.params.sys_a[i] = [s.scale, (s.wind_direction + 180.0).rem_euclid(360.0) * DEG2RAD,
                s.spread_blend, s.swell];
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
    /// A jaPRO map sea in cascades 0 and 1, or None for Tidewater's own; requeues the spectrum.
    pub fn set_sailing(&mut self, sailing: Option<Sailing>) {
        self.params.sailing = sailing;
        self.update_spectrum_uniforms();
    }
    /// Metres in one cell of cascade `c`.
    fn cell(&self, c: usize) -> f64 { self.params.sizes[c][0] / f64::from(FFT_SIZE) }
    /// Foam carried `drift` (m) by the wind: the next `update` stores it that many whole cells on.
    /// Returns the distance those cells make, per cascade.
    pub fn set_foam_drift(&mut self, drift: [f64; 2]) -> [[f64; 2]; CASCADES] {
        std::array::from_fn(|c| {
            let cell = self.cell(c);
            let cells = drift.map(|d| (d / cell).round());
            for (axis, n) in cells.iter().enumerate() {
                self.params.sizes[c][1 + axis] = n.rem_euclid(f64::from(FFT_SIZE));
            }
            cells.map(|n| n * cell)
        })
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
