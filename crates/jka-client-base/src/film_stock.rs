//! Film stock looks and the white-balance shift.
//!
//! Ported from oximedia-lut 0.2.1 (`creative_grade.rs` and `temperature.rs`),
//! Copyright COOLJAPAN OU (Team Kitasan), Apache License 2.0,
//! <https://github.com/cool-japan/oximedia>.
//!
//! Changes: only the four stocks and the one shift function the client uses;
//! fields and branches that never differ between those stocks are gone. The
//! arithmetic and constants are unchanged.

type Rgb = [f64; 3];

/// Control points `(input, output)` in ascending input order.
type Curve = [(f64, f64); 5];

pub struct FilmStock {
    /// Per-channel density response for R, G, B.
    tone_curves: [Curve; 3],
    /// Chroma scale in CIE Lab.
    saturation: f64,
    /// Additive lift per channel.
    color_balance: Rgb,
    grain_strength: f64,
    grain_seed: u64,
    /// Highlight compression.
    white_point: f64,
}

pub const KODAK_VISION3_250D: FilmStock = FilmStock {
    tone_curves: [
        [(0.0, 0.02), (0.18, 0.20), (0.5, 0.52), (0.9, 0.88), (1.0, 0.96)],
        [(0.0, 0.01), (0.18, 0.19), (0.5, 0.50), (0.9, 0.87), (1.0, 0.95)],
        [(0.0, 0.005), (0.18, 0.175), (0.5, 0.47), (0.9, 0.84), (1.0, 0.93)],
    ],
    saturation: 1.08,
    color_balance: [0.005, 0.002, -0.003],
    grain_strength: 0.006,
    grain_seed: 0xDEAD_BEEF,
    white_point: 0.96,
};

pub const KODAK_PORTRA_400: FilmStock = FilmStock {
    tone_curves: [
        [(0.0, 0.02), (0.1, 0.12), (0.5, 0.53), (0.8, 0.82), (1.0, 0.98)],
        [(0.0, 0.01), (0.1, 0.11), (0.5, 0.50), (0.8, 0.80), (1.0, 0.97)],
        [(0.0, 0.01), (0.1, 0.10), (0.5, 0.49), (0.8, 0.79), (1.0, 0.96)],
    ],
    saturation: 0.98,
    color_balance: [0.003, 0.001, -0.001],
    grain_strength: 0.008,
    grain_seed: 0xC0DE_4321,
    white_point: 0.98,
};

pub const FUJI_ETERNA_500: FilmStock = FilmStock {
    tone_curves: [
        [(0.0, 0.01), (0.18, 0.18), (0.5, 0.50), (0.9, 0.88), (1.0, 0.96)],
        [(0.0, 0.01), (0.18, 0.19), (0.5, 0.51), (0.9, 0.89), (1.0, 0.97)],
        [(0.0, 0.02), (0.18, 0.20), (0.5, 0.53), (0.9, 0.90), (1.0, 0.97)],
    ],
    saturation: 1.05,
    color_balance: [-0.002, 0.001, 0.004],
    grain_strength: 0.005,
    grain_seed: 0xFACE_CAFE,
    white_point: 0.97,
};

pub const FUJI_VELVIA_50: FilmStock = FilmStock {
    tone_curves: [
        [(0.0, 0.0), (0.18, 0.22), (0.5, 0.56), (0.8, 0.84), (1.0, 1.0)],
        [(0.0, 0.0), (0.18, 0.20), (0.5, 0.52), (0.8, 0.82), (1.0, 1.0)],
        [(0.0, 0.0), (0.18, 0.21), (0.5, 0.55), (0.8, 0.85), (1.0, 1.0)],
    ],
    saturation: 1.25,
    color_balance: [0.0, 0.0, 0.0],
    grain_strength: 0.002,
    grain_seed: 0xEEE1_A507,
    white_point: 1.0,
};

impl FilmStock {
    /// Tone curves, saturation, color balance, white point, then grain.
    pub fn apply(&self, input: &Rgb) -> Rgb {
        let after_curves = [
            apply_tone_curve(input[0], &self.tone_curves[0]),
            apply_tone_curve(input[1], &self.tone_curves[1]),
            apply_tone_curve(input[2], &self.tone_curves[2]),
        ];
        let after_sat = adjust_saturation(&after_curves, self.saturation);
        let after_balance = [
            (after_sat[0] + self.color_balance[0]).clamp(0.0, 1.0),
            (after_sat[1] + self.color_balance[1]).clamp(0.0, 1.0),
            (after_sat[2] + self.color_balance[2]).clamp(0.0, 1.0),
        ];
        let after_white = after_balance.map(|v| (v / self.white_point).clamp(0.0, 1.0));
        film_grain(&after_white, self.grain_strength, self.grain_seed)
    }
}

/// Scale `rgb` from the white of `from_kelvin` to that of `to_kelvin`.
/// `None` when either temperature is outside 2000..=11000 K.
pub fn apply_temperature_shift(rgb: &Rgb, from_kelvin: f64, to_kelvin: f64) -> Option<Rgb> {
    let source = temperature_to_rgb(from_kelvin)?;
    let dest = temperature_to_rgb(to_kelvin)?;
    let scale = [dest[0] / source[0], dest[1] / source[1], dest[2] / source[2]];
    Some([rgb[0] * scale[0], rgb[1] * scale[1], rgb[2] * scale[2]])
}

/// Linear RGB to CIE XYZ (D65, Rec.709 primaries).
fn rgb_to_xyz(rgb: &Rgb) -> [f64; 3] {
    [
        0.412_391 * rgb[0] + 0.357_584 * rgb[1] + 0.180_481 * rgb[2],
        0.212_639 * rgb[0] + 0.715_169 * rgb[1] + 0.072_192 * rgb[2],
        0.019_331 * rgb[0] + 0.119_195 * rgb[1] + 0.950_532 * rgb[2],
    ]
}

/// CIE XYZ to linear RGB (D65, Rec.709 primaries).
fn xyz_to_rgb(xyz: &[f64; 3]) -> Rgb {
    [
        3.240_970 * xyz[0] - 1.537_383 * xyz[1] - 0.498_611 * xyz[2],
        -0.969_244 * xyz[0] + 1.875_968 * xyz[1] + 0.041_555 * xyz[2],
        0.055_630 * xyz[0] - 0.203_977 * xyz[1] + 1.056_972 * xyz[2],
    ]
}

fn rgb_to_lab(rgb: &Rgb) -> [f64; 3] {
    let xyz = rgb_to_xyz(rgb);
    let d65 = [0.950_489, 1.000_000, 1.088_840];
    let f = |t: f64| {
        if t > 0.008_856 {
            t.powf(1.0 / 3.0)
        } else {
            7.787 * t + 16.0 / 116.0
        }
    };
    let fx = f(xyz[0] / d65[0]);
    let fy = f(xyz[1] / d65[1]);
    let fz = f(xyz[2] / d65[2]);
    [116.0 * fy - 16.0, 500.0 * (fx - fy), 200.0 * (fy - fz)]
}

fn lab_to_rgb(lab: &[f64; 3]) -> Rgb {
    let d65 = [0.950_489, 1.000_000, 1.088_840];
    let fy = (lab[0] + 16.0) / 116.0;
    let fx = lab[1] / 500.0 + fy;
    let fz = fy - lab[2] / 200.0;
    let f_inv = |t: f64| {
        let t3 = t * t * t;
        if t3 > 0.008_856 {
            t3
        } else {
            (t - 16.0 / 116.0) / 7.787
        }
    };
    let xyz = [f_inv(fx) * d65[0], f_inv(fy) * d65[1], f_inv(fz) * d65[2]];
    xyz_to_rgb(&xyz)
}

/// Linear interpolation through the control points.
fn apply_tone_curve(v: f64, curve: &Curve) -> f64 {
    let first = curve[0];
    let last = curve[curve.len() - 1];
    if v <= first.0 {
        return first.1;
    }
    if v >= last.0 {
        return last.1;
    }
    for i in 0..curve.len() - 1 {
        let (x0, y0) = curve[i];
        let (x1, y1) = curve[i + 1];
        if v >= x0 && v <= x1 {
            let t = (v - x0) / (x1 - x0);
            return y0 + t * (y1 - y0);
        }
    }
    v
}

fn adjust_saturation(rgb: &Rgb, saturation: f64) -> Rgb {
    let lab = rgb_to_lab(rgb);
    let new_lab = [lab[0], lab[1] * saturation, lab[2] * saturation];
    lab_to_rgb(&new_lab).map(|v| v.clamp(0.0, 1.0))
}

/// Deterministic grain: the offset is a hash of the quantised color.
fn film_grain(rgb: &Rgb, strength: f64, seed: u64) -> Rgb {
    let quant = |v: f64| -> u64 { (v * 1023.0).round() as u64 };
    let hash_r = quant(rgb[0]).wrapping_mul(2_654_435_761).wrapping_add(seed);
    let hash_g = quant(rgb[1]).wrapping_mul(2_246_822_519).wrapping_add(seed);
    let hash_b = quant(rgb[2]).wrapping_mul(3_266_489_917).wrapping_add(seed);
    let noise = |h: u64| -> f64 {
        // Map the hash to [-1, 1].
        let norm = ((h >> 9) & 0xFF_FFFF) as f64 / 0xFF_FFFF as f64;
        (norm - 0.5) * 2.0
    };
    [
        (rgb[0] + noise(hash_r) * strength).clamp(0.0, 1.0),
        (rgb[1] + noise(hash_g) * strength).clamp(0.0, 1.0),
        (rgb[2] + noise(hash_b) * strength).clamp(0.0, 1.0),
    ]
}

/// Planckian locus approximation, as CIE 1931 xy.
fn temperature_to_xy(kelvin: f64) -> (f64, f64) {
    let t = kelvin;
    let t2 = t * t;
    let t3 = t2 * t;
    let x = if t <= 4000.0 {
        -0.266_123_9e9 / t3 - 0.234_358_9e6 / t2 + 0.877_695_6e3 / t + 0.179_910
    } else {
        -3.025_846_9e9 / t3 + 2.107_037_9e6 / t2 + 0.222_634_7e3 / t + 0.240_390
    };
    let y = if t <= 2222.0 {
        -1.106_381_4 * x * x * x - 1.348_110_20 * x * x + 2.185_558_32 * x - 0.202_196_83
    } else if t <= 4000.0 {
        -0.954_947_6 * x * x * x - 1.374_185_93 * x * x + 2.091_370_15 * x - 0.167_488_67
    } else {
        3.081_758_0 * x * x * x - 5.873_386_70 * x * x + 3.751_129_97 * x - 0.370_014_83
    };
    (x, y)
}

/// Linear sRGB of a color temperature, brightest channel at 1.
fn temperature_to_rgb(kelvin: f64) -> Option<Rgb> {
    if !(2000.0..=11000.0).contains(&kelvin) {
        return None;
    }
    let (x, y) = temperature_to_xy(kelvin);
    let z = 1.0 - x - y;
    let xyz = [x / y, 1.0, z / y];
    let rgb = [
        3.240_454_2 * xyz[0] - 1.537_138_5 * xyz[1] - 0.498_531_4 * xyz[2],
        -0.969_266_0 * xyz[0] + 1.876_010_8 * xyz[1] + 0.041_556_0 * xyz[2],
        0.055_643_4 * xyz[0] - 0.204_025_9 * xyz[1] + 1.057_225_2 * xyz[2],
    ];
    let max = rgb[0].max(rgb[1]).max(rgb[2]);
    if max < 1e-6 {
        return Some([1.0, 1.0, 1.0]);
    }
    Some([rgb[0] / max, rgb[1] / max, rgb[2] / max])
}
