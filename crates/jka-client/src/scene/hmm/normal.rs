//! Height from an authored tangent-space normal map (`r_hmmHeightFromNormal`).
//!
//! JKA adaptation, not part of upstream Tesseract hmm.cpp. A material with an
//! authored normal map and no authored height gets its relief by integrating the
//! normal's slopes instead of embossing the diffuse image (the Rend2 fallback).
//!
//! Convention (matches `cotangent_normal` in pbr_surface.wgsl and Rend2's
//! generated normals): a texel decodes to `n = byte / 255 * 2 - 1`, Z is rebuilt
//! from XY (so two-channel BC5 maps and RGB maps agree), `u` runs along columns
//! and `v` along rows of the stored image, and `n = (-dH/du, -dH/dv, 1)` up to
//! scale. The slopes are `dH/du = -nx / nz`, `dH/dv = -ny / nz`, in texel units.
//!
//! The solve is the periodic least-squares (Frankot-Chellappa) Poisson
//! integration, so a repeating tile has no seam. The DC term is zero: the mean
//! slope (including the 128 vs 127.5 flat-normal bias) integrates to nothing and
//! the surface plane stays at the authored plane.

use rayon::prelude::*;

/// Integration grid cap. Relief is smooth, the transform is O(N log N) in f64 and
/// holds three N-sized complex buffers, and the grid is only ever an input to a
/// mesh simplifier that is itself capped by `r_hmmMaxTexSize`.
pub(super) const INTEGRATION_LIMIT: u32 = 1024;
/// Smallest decoded Z: bounds the slope of a near-vertical texel at 10.
const MIN_Z: f64 = 0.1;
/// A texel counts as a valid normal when its XY length is at most this (the
/// 8-bit quantisation of a unit normal reaches ~1.01).
const VALID_XY_LENGTH_SQUARED: f64 = 1.05;
/// A map is usable when at least this fraction (numerator over 4) of its texels
/// decode to a valid normal; a colour image named `_n` fails this.
const MIN_VALID_QUARTERS: usize = 3;
/// A peak height of `1 / PEAK_FLOOR_DIVISOR` of the longest edge already uses the
/// full height range. Gentler (or noisy) maps use a proportional fraction of it
/// instead of being stretched to full displacement. Amplitude is then set by the
/// existing HMM scale controls. Changing this changes the output: bump the
/// `AUTHORED_NORMAL_KIND` version in hmm.rs with it.
const PEAK_FLOOR_DIVISOR: f64 = 64.0;

pub(super) struct Integrated {
    /// 8-bit heights centred on 128 (the authored surface plane).
    pub samples: Vec<u8>,
    /// Largest |height| in texels of the integration grid.
    pub peak_texels: f64,
    /// No relief: every sample is 128.
    pub flat: bool,
}

/// Integrates already decoded (and, for large maps, already scaled) X and Y
/// planes of a tangent-space normal map. `None` for invalid input.
pub(super) fn integrate(x_plane: &[u8], y_plane: &[u8], width: u32, height: u32) -> Option<Integrated> {
    let (w, h) = (width as usize, height as usize);
    let texels = w.checked_mul(h)?;
    if texels == 0 || x_plane.len() != texels || y_plane.len() != texels || width.max(height) > INTEGRATION_LIMIT {
        return None;
    }
    let mut gx = vec![C::ZERO; texels];
    let mut gy = vec![C::ZERO; texels];
    let mut valid = 0_usize;
    for i in 0..texels {
        let mut x = f64::from(x_plane[i]) / 255.0 * 2.0 - 1.0;
        let mut y = f64::from(y_plane[i]) / 255.0 * 2.0 - 1.0;
        let mut length_squared = x * x + y * y;
        if length_squared <= VALID_XY_LENGTH_SQUARED {
            valid += 1;
        }
        if length_squared > 0.99 {
            // Out-of-range texel: pull it onto the unit disc instead of letting
            // sqrt(negative) or a near-zero Z produce an unbounded slope.
            let scale = (0.99 / length_squared).sqrt();
            x *= scale;
            y *= scale;
            length_squared = 0.99;
        }
        let z = (1.0 - length_squared).sqrt().max(MIN_Z);
        gx[i].re = -x / z;
        gy[i].re = -y / z;
    }
    if valid * 4 < texels * MIN_VALID_QUARTERS {
        return None;
    }

    let (plan_x, plan_y) = (Plan::new(w), Plan::new(h));
    let mut scratch = vec![C::ZERO; texels];
    fft2(&mut gx, &mut scratch, w, h, &plan_x, &plan_y, false);
    fft2(&mut gy, &mut scratch, w, h, &plan_x, &plan_y, false);

    // H(k) = -i (wx Gx + wy Gy) / (wx^2 + wy^2), with wx, wy = 2 pi k / N for the
    // signed frequency and the (unpaired) Nyquist frequency of an even axis zeroed
    // so the derivative operator stays odd and the result stays real.
    let omega = |index: usize, size: usize| -> f64 {
        if index * 2 == size {
            0.0
        } else if index * 2 < size {
            std::f64::consts::TAU * index as f64 / size as f64
        } else {
            -std::f64::consts::TAU * (size - index) as f64 / size as f64
        }
    };
    let omega_x = (0..w).map(|index| omega(index, w)).collect::<Vec<_>>();
    let omega_y = (0..h).map(|index| omega(index, h)).collect::<Vec<_>>();
    for (y, row) in gx.chunks_exact_mut(w).enumerate() {
        let wy = omega_y[y];
        for (x, cell) in row.iter_mut().enumerate() {
            let wx = omega_x[x];
            let denominator = wx * wx + wy * wy;
            let source_y = gy[y * w + x];
            *cell = if denominator == 0.0 {
                C::ZERO
            } else {
                let real = wx * cell.re + wy * source_y.re;
                let imaginary = wx * cell.im + wy * source_y.im;
                C { re: imaginary / denominator, im: -real / denominator }
            };
        }
    }
    drop(gy);
    fft2(&mut gx, &mut scratch, w, h, &plan_x, &plan_y, true);
    drop(scratch);

    let normalise = 1.0 / texels as f64;
    let mut peak = 0.0_f64;
    for cell in &mut gx {
        cell.re *= normalise;
        if !cell.re.is_finite() {
            return None;
        }
        peak = peak.max(cell.re.abs());
    }
    // Numerical noise on a flat map is ~1e-12 texels; anything below a thousandth
    // of a texel is flat, so a flat normal gives a constant field, not 127/128 speckle.
    let flat = peak < 1.0e-3;
    let half_range = peak.max(w.max(h) as f64 / PEAK_FLOOR_DIVISOR / 2.0);
    let samples = gx
        .iter()
        .map(|cell| if flat { 128 } else { (128.0 + cell.re / half_range * 127.0).round().clamp(0.0, 255.0) as u8 })
        .collect();
    Some(Integrated { samples, peak_texels: peak, flat })
}

#[derive(Clone, Copy)]
struct C {
    re: f64,
    im: f64,
}

impl C {
    const ZERO: Self = Self { re: 0.0, im: 0.0 };

    fn mul(self, other: Self) -> Self {
        Self { re: self.re * other.re - self.im * other.im, im: self.re * other.im + self.im * other.re }
    }

    fn conj(self) -> Self {
        Self { re: self.re, im: -self.im }
    }
}

/// Forward DFT of any length: radix-2 for powers of two, Bluestein otherwise.
struct Plan {
    size: usize,
    /// exp(-2 pi i k / m), k < m / 2, for the power-of-two length `m`.
    twiddles: Vec<C>,
    bluestein: Option<Bluestein>,
}

struct Bluestein {
    sub: Box<Plan>,
    /// exp(-i pi k^2 / n).
    chirp: Vec<C>,
    /// Forward transform of the conjugate chirp, wrapped to the sub-plan length.
    kernel: Vec<C>,
}

impl Plan {
    fn new(size: usize) -> Self {
        if size.is_power_of_two() {
            let twiddles = (0..size / 2)
                .map(|k| {
                    let angle = -std::f64::consts::TAU * k as f64 / size as f64;
                    C { re: angle.cos(), im: angle.sin() }
                })
                .collect();
            return Self { size, twiddles, bluestein: None };
        }
        let sub = Box::new(Plan::new((2 * size - 1).next_power_of_two()));
        let chirp = (0..size)
            .map(|k| {
                // k^2 mod 2n keeps the angle small and exact for large n.
                let angle = -std::f64::consts::PI * ((k * k) % (2 * size)) as f64 / size as f64;
                C { re: angle.cos(), im: angle.sin() }
            })
            .collect::<Vec<_>>();
        let mut kernel = vec![C::ZERO; sub.size];
        kernel[0] = chirp[0].conj();
        for k in 1..size {
            kernel[k] = chirp[k].conj();
            kernel[sub.size - k] = chirp[k].conj();
        }
        sub.radix2(&mut kernel);
        Self { size, twiddles: Vec::new(), bluestein: Some(Bluestein { sub, chirp, kernel }) }
    }

    /// In place, unnormalised. `inverse` uses the conjugate kernel.
    fn run(&self, data: &mut [C], inverse: bool) {
        debug_assert_eq!(data.len(), self.size);
        if self.size <= 1 {
            return;
        }
        if inverse {
            data.iter_mut().for_each(|value| *value = value.conj());
        }
        match &self.bluestein {
            None => self.radix2(data),
            Some(bluestein) => {
                let m = bluestein.sub.size;
                let mut work = vec![C::ZERO; m];
                for (k, value) in data.iter().enumerate() {
                    work[k] = value.mul(bluestein.chirp[k]);
                }
                bluestein.sub.radix2(&mut work);
                for (value, kernel) in work.iter_mut().zip(&bluestein.kernel) {
                    *value = value.mul(*kernel);
                }
                // Inverse of the sub-transform through conjugation, scaled by 1 / m.
                work.iter_mut().for_each(|value| *value = value.conj());
                bluestein.sub.radix2(&mut work);
                let scale = 1.0 / m as f64;
                for (k, value) in data.iter_mut().enumerate() {
                    let conv = C { re: work[k].re * scale, im: -work[k].im * scale };
                    *value = conv.mul(bluestein.chirp[k]);
                }
            }
        }
        if inverse {
            data.iter_mut().for_each(|value| *value = value.conj());
        }
    }

    fn radix2(&self, data: &mut [C]) {
        let n = data.len();
        let bits = n.trailing_zeros();
        for i in 0..n {
            let j = i.reverse_bits() >> (usize::BITS - bits);
            if j > i {
                data.swap(i, j);
            }
        }
        let mut length = 2;
        while length <= n {
            let half = length / 2;
            let stride = n / length;
            for start in (0..n).step_by(length) {
                for k in 0..half {
                    let twiddle = self.twiddles[k * stride];
                    let even = data[start + k];
                    let odd = data[start + k + half].mul(twiddle);
                    data[start + k] = C { re: even.re + odd.re, im: even.im + odd.im };
                    data[start + k + half] = C { re: even.re - odd.re, im: even.im - odd.im };
                }
            }
            length *= 2;
        }
    }
}

/// 2-D transform of a `w` x `h` row-major array: rows, transpose, rows, transpose.
fn fft2(data: &mut [C], scratch: &mut [C], w: usize, h: usize, plan_x: &Plan, plan_y: &Plan, inverse: bool) {
    data.par_chunks_mut(w).for_each(|row| plan_x.run(row, inverse));
    for y in 0..h {
        for x in 0..w {
            scratch[x * h + y] = data[y * w + x];
        }
    }
    scratch.par_chunks_mut(h).for_each(|column| plan_y.run(column, inverse));
    for y in 0..h {
        for x in 0..w {
            data[y * w + x] = scratch[x * h + y];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Rend2 `RGBAtoNormal` convention applied to a known height field: a central
    /// difference with `n = (-dH/du, -dH/dv, 1)` normalised and encoded to bytes.
    fn encode(height: &dyn Fn(i32, i32) -> f64, w: usize, h: usize) -> (Vec<u8>, Vec<u8>) {
        let at = |x: i32, y: i32| height(x.rem_euclid(w as i32), y.rem_euclid(h as i32));
        let (mut xs, mut ys) = (Vec::new(), Vec::new());
        for y in 0..h as i32 {
            for x in 0..w as i32 {
                let (dx, dy) = ((at(x + 1, y) - at(x - 1, y)) / 2.0, (at(x, y + 1) - at(x, y - 1)) / 2.0);
                let length = (dx * dx + dy * dy + 1.0).sqrt();
                let byte = |v: f64| ((v / length * 0.5 + 0.5) * 255.0).round() as u8;
                xs.push(byte(-dx));
                ys.push(byte(-dy));
            }
        }
        (xs, ys)
    }

    fn bump(cx: f64, cy: f64, sx: f64, sy: f64, w: usize, h: usize) -> impl Fn(i32, i32) -> f64 {
        move |x, y| {
            let wrap = |d: f64, n: usize| {
                let n = n as f64;
                (d + n / 2.0).rem_euclid(n) - n / 2.0
            };
            let (dx, dy) = (wrap(f64::from(x) - cx, w), wrap(f64::from(y) - cy, h));
            6.0 * (-(dx * dx) / (2.0 * sx * sx) - (dy * dy) / (2.0 * sy * sy)).exp()
        }
    }

    fn argmax(samples: &[u8], w: usize) -> (usize, usize) {
        let (index, _) = samples.iter().enumerate().max_by_key(|(_, value)| **value).unwrap();
        (index % w, index / w)
    }

    #[test]
    fn asymmetric_ridge_stays_raised_and_faces_the_right_way() {
        let (w, h) = (64, 64);
        let height = bump(20.0, 40.0, 2.5, 7.0, w, h);
        let (xs, ys) = encode(&height, w, h);
        let out = integrate(&xs, &ys, w as u32, h as u32).unwrap();
        assert!(!out.flat);
        assert_eq!(argmax(&out.samples, w), (20, 40), "peak moved: a flipped axis mirrors it");
        let sample = |x: usize, y: usize| i32::from(out.samples[y * w + x]);
        assert!(sample(20, 40) > 128 + 40, "ridge must be raised, not sunk");
        // Mirrored positions are at the background level, not at the ridge.
        assert!(sample(64 - 20, 40) < 128 + 10);
        assert!(sample(20, 64 - 40) < 128 + 10);
        // The ridge is longer along v than along u, as authored.
        assert!(sample(20, 40 + 7) > sample(20 + 7, 40));
    }

    #[test]
    fn integrated_height_tracks_the_source_and_tiles_without_a_seam() {
        let (w, h) = (64, 32);
        let height = |x: i32, y: i32| {
            let (u, v) = (f64::from(x) / 64.0, f64::from(y) / 32.0);
            3.0 * (std::f64::consts::TAU * u).sin() + 2.0 * (std::f64::consts::TAU * 2.0 * v).cos()
        };
        let (xs, ys) = encode(&height, w, h);
        let out = integrate(&xs, &ys, w as u32, h as u32).unwrap();
        let (mut sum_ab, mut sum_aa, mut sum_bb) = (0.0, 0.0, 0.0);
        for y in 0..h {
            for x in 0..w {
                let a = f64::from(out.samples[y * w + x]) - 128.0;
                let b = height(x as i32, y as i32);
                sum_ab += a * b;
                sum_aa += a * a;
                sum_bb += b * b;
            }
        }
        assert!(sum_ab / (sum_aa * sum_bb).sqrt() > 0.98, "integrated field must follow the authored height");
        // 2x2 preview: the step across the tile edge is no larger than the steps inside the tile.
        let at = |x: usize, y: usize| i32::from(out.samples[(y % h) * w + (x % w)]);
        let mut interior = 0;
        let mut seam = 0;
        for y in 0..h {
            for x in 0..w {
                interior = interior.max((at(x + 1, y) - at(x, y)).abs());
            }
            seam = seam.max((at(w, y) - at(w - 1, y)).abs());
        }
        assert!(seam <= interior, "seam step {seam} exceeds interior {interior}");
    }

    #[test]
    fn flat_and_biased_flat_normals_stay_flat() {
        for byte in [127_u8, 128] {
            let plane = vec![byte; 32 * 16];
            let out = integrate(&plane, &plane, 32, 16).unwrap();
            assert!(out.flat);
            assert!(out.samples.iter().all(|&sample| sample == 128), "bias {byte}");
        }
    }

    #[test]
    fn non_power_of_two_sizes_integrate() {
        let (w, h) = (48, 20);
        let height = bump(10.0, 5.0, 3.0, 2.0, w, h);
        let (xs, ys) = encode(&height, w, h);
        let out = integrate(&xs, &ys, w as u32, h as u32).unwrap();
        assert_eq!(argmax(&out.samples, w), (10, 5));
    }

    #[test]
    fn near_flat_noise_is_not_stretched_to_full_displacement() {
        let (w, h) = (64, 64);
        let noise = |x: i32, y: i32| 0.02 * f64::from((x * 7 + y * 13) % 5);
        let (xs, ys) = encode(&noise, w, h);
        let out = integrate(&xs, &ys, w as u32, h as u32).unwrap();
        let span = out.samples.iter().map(|&s| i32::from(s)).max().unwrap() - out.samples.iter().map(|&s| i32::from(s)).min().unwrap();
        assert!(span < 40, "noise span {span}");
    }

    #[test]
    fn invalid_inputs_fall_back_without_nan() {
        assert!(integrate(&[], &[], 0, 0).is_none());
        assert!(integrate(&[128; 4], &[128; 3], 2, 2).is_none());
        assert!(integrate(&vec![128; 2048 * 2], &vec![128; 2048 * 2], 2048, 2).is_none());
        // A colour image that is not a normal map: XY far outside the unit disc.
        let white = vec![255_u8; 16 * 16];
        assert!(integrate(&white, &vec![0; 16 * 16], 16, 16).is_none());
        // Mostly valid with a few out-of-range texels: finite, no panic.
        let mut x = vec![128_u8; 16 * 16];
        let mut y = vec![128_u8; 16 * 16];
        for i in 0..8 {
            x[i] = 255;
            y[i] = 255;
        }
        let out = integrate(&x, &y, 16, 16).unwrap();
        assert_eq!(out.samples.len(), 256);
    }
}
