//! The reference's textures, made as it makes them (WakeSplashEffects `Source/WakeFx.cs` and `Source/FoamLace.cs`,
//! (c) 2026 Matt Chambers, MIT): the particle sheets, each 2 x 2 variants, and the tiling lace the foam is laid out
//! from. Unity's Mathf.PerlinNoise is replaced by Perlin's own noise over 0..1; the smaller sheets are made at 256
//! texels a variant instead of 64 and 128.
use super::sim::Rng;

/// Texels a variant; a sheet is 2 x 2.
const TILE: usize = 256;
pub const SHEET_SIZE: u32 = 2 * TILE as u32;
pub const SHEET_MIPS: u32 = 5;
pub const LACE_SIZE: u32 = 1024;
pub const LACE_MIPS: u32 = 11;

/// Layers of `sheets`, as VehicleWake__Draw.slang numbers them.
pub const LAYERS: u32 = 5;

pub struct Textures {
    /// Each layer's mips in turn: torn water, drop cloud, puff, mist, foam patches.
    pub sheets: Vec<u8>,
    pub lace: Vec<u8>,
}

impl Textures {
    pub fn generate() -> Self {
        let perlin = Perlin::new();
        let mut sheets = Vec::new();
        for texels in [erode(&perlin), drop_cloud(&perlin), puff(&perlin), mist(&perlin), foam(&perlin)] {
            with_mips(texels, SHEET_SIZE as usize, SHEET_MIPS, &mut sheets);
        }
        let mut lace_mips = Vec::new();
        with_mips(lace(), LACE_SIZE as usize, LACE_MIPS, &mut lace_mips);
        Self { sheets, lace: lace_mips }
    }
}

type Texel = [f32; 4];

fn with_mips(texels: Vec<Texel>, size: usize, mips: u32, out: &mut Vec<u8>) {
    let mut level: Vec<[u8; 4]> = texels.into_iter().map(|t| t.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8)).collect();
    let mut size = size;
    for mip in 0..mips {
        out.extend_from_slice(level.as_flattened());
        if mip + 1 == mips { break; }
        let half = size / 2;
        level = (0..half * half).map(|i| {
            let (x, y) = (i % half * 2, i / half * 2);
            std::array::from_fn(|c| {
                let sum: u32 = [(x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)].iter().map(|&(x, y)| u32::from(level[y * size + x][c])).sum();
                ((sum + 2) / 4) as u8
            })
        }).collect();
        size = half;
    }
}

/// Perlin's improved noise in the plane, over 0..1 as Unity's.
struct Perlin([u8; 512]);
impl Perlin {
    fn new() -> Self {
        let mut rng = Rng::new(0x2545_f491);
        let mut table: [u8; 256] = std::array::from_fn(|i| i as u8);
        for i in (1..256).rev() { table.swap(i, ((rng.unit() * (i + 1) as f32) as usize).min(i)); }
        Self(std::array::from_fn(|i| table[i & 255]))
    }
    fn at(&self, x: f32, y: f32) -> f32 {
        let (fx, fy) = (x.floor(), y.floor());
        let (ix, iy) = ((fx as i32 & 255) as usize, (fy as i32 & 255) as usize);
        let (x, y) = (x - fx, y - fy);
        let fade = |t: f32| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
        let p = |i: usize| usize::from(self.0[i & 511]);
        let grad = |dx: usize, dy: usize| {
            let (gx, gy) = (x - dx as f32, y - dy as f32);
            match p(p(ix + dx) + iy + dy) & 7 {
                0 => gx + gy, 1 => gy - gx, 2 => gx - gy, 3 => -gx - gy,
                4 => gx, 5 => -gx, 6 => gy, _ => -gy,
            }
        };
        let (u, v) = (fade(x), fade(y));
        let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
        let n = mix(mix(grad(0, 0), grad(1, 0), u), mix(grad(0, 1), grad(1, 1), u), v);
        ((n + 0.69) / (0.793 + 0.69)).clamp(0.0, 1.0)
    }
    /// The reference's fractal sums: from amplitude 0.5, halved each octave.
    fn sum(&self, x: [f32; 2], y: [f32; 2], mut f: f32, octaves: u32, step: f32) -> f32 {
        let (mut n, mut amp) = (0.0, 0.5);
        for _ in 0..octaves {
            n += amp * self.at(x[0] + x[1] * f, y[0] + y[1] * f);
            amp *= 0.5;
            f *= step;
        }
        n
    }
}

fn smooth(a: f32, b: f32, v: f32) -> f32 {
    let t = ((v - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
fn sat(v: f32) -> f32 { v.clamp(0.0, 1.0) }

/// A sheet from each variant's texels; `make(variant, u, w)` at -0.5..0.5.
fn sheet(mut make: impl FnMut(usize) -> Vec<Texel>) -> Vec<Texel> {
    let mut out = vec![[0.0; 4]; 4 * TILE * TILE];
    for tile in 0..4 {
        let (ox, oy) = ((tile & 1) * TILE, (tile >> 1) * TILE);
        let texels = make(tile);
        for j in 0..TILE { out[(oy + j) * 2 * TILE + ox..][..TILE].copy_from_slice(&texels[j * TILE..][..TILE]); }
    }
    out
}
fn tile(make: impl Fn(f32, f32) -> Texel) -> Vec<Texel> {
    (0..TILE * TILE).map(|i| make(((i % TILE) as f32 + 0.5) / TILE as f32 - 0.5, ((i / TILE) as f32 + 0.5) / TILE as f32 - 0.5)).collect()
}

/// `ErodeTexture`: R a height field, a round body streaked along its length with drops over it; G the streaks.
fn erode(noise: &Perlin) -> Vec<Texel> {
    let mut rng = Rng::new(0x1f12_3bb5);
    sheet(|variant| {
        let seed = 3.7 + variant as f32 * 23.1;
        let mut out = tile(|u, w| {
            let r = (u * u * 1.05 + w * w * 1.25).sqrt() * 2.0;
            let st = 0.6 * noise.at(seed + w * 7.0, seed + u * 3.0) + 0.4 * noise.at(seed * 3.0 + w * 19.0, seed + u * 2.2);
            let fine = noise.at(seed * 2.0 + u * 9.0, seed * 2.0 + w * 9.0) - 0.5;
            let body = sat(1.0 - r * r).powf(0.7);
            [body * (0.5 + 0.5 * st) + 0.18 * fine * body, st, 1.0, 1.0]
        });
        for _ in 0..110 {
            let c = rng.in_circle() * 0.47;
            let small = rng.unit() * rng.unit();
            let (rad, top, shade) = (1.3 + 3.7 * small, rng.range(0.3, 0.8), rng.range(0.5, 1.0));
            let (ci, cj) = (((c.x + 0.5) * TILE as f32) as i32, ((c.y + 0.5) * TILE as f32) as i32);
            let reach = (rad * 1.7) as i32 + 1;
            for j in (cj - reach).max(0)..=(cj + reach).min(TILE as i32 - 1) {
                for i in (ci - reach).max(0)..=(ci + reach).min(TILE as i32 - 1) {
                    let (du, dw) = ((i - ci) as f32 / (rad * 1.6), (j - cj) as f32 / rad);
                    let d = top * (1.0 - smooth(0.4, 1.0, du.hypot(dw)));
                    let texel = &mut out[j as usize * TILE + i as usize];
                    if d > texel[0] { (texel[0], texel[1]) = (d, shade); }
                }
            }
        }
        out
    })
}

/// `DropCloudTexture`: a cloud of droplets as a height field, each drop well above the haze between them.
fn drop_cloud(noise: &Perlin) -> Vec<Texel> {
    let mut rng = Rng::new(9173);
    // Its drops' radii are for 128 texels a variant.
    let scale = TILE as f32 / 128.0;
    sheet(|variant| {
        let seed = 5.3 + variant as f32 * 17.9;
        let env = |u: f32, w: f32| {
            let r = (u * u * 0.85 + w * w * 1.15).sqrt() * 2.0;
            sat(1.0 - r * r).powf(0.8) * (0.55 + 0.45 * noise.at(seed + u * 4.0, seed + w * 4.0))
        };
        let mut out = tile(|u, w| [0.45 * env(u, w) * (0.7 + 0.3 * noise.at(seed * 3.0 + u * 16.0, seed * 3.0 + w * 16.0)), 0.7, 1.0, 1.0]);
        for _ in 0..1400 {
            let (u, w) = (rng.unit() - 0.5, rng.unit() - 0.5);
            let e = env(u, w);
            if rng.unit() > e * 1.3 { continue; }
            let q = rng.unit();
            let rad = 0.8 + 3.2 * q * q * q;
            let top = 0.45 + 0.55 * sat(e * (0.6 + 0.6 * rng.unit()) + 0.1 * rad / 4.0);
            let shade = 0.5 + 0.5 * rng.unit();
            let rad = rad * scale;
            let (cx, cy) = ((u + 0.5) * TILE as f32, (w + 0.5) * TILE as f32);
            for j in (cy - rad - 1.0).max(0.0) as usize..=((cy + rad + 1.0) as usize).min(TILE - 1) {
                for i in (cx - rad - 1.0).max(0.0) as usize..=((cx + rad + 1.0) as usize).min(TILE - 1) {
                    let d = (i as f32 + 0.5 - cx).hypot(j as f32 + 0.5 - cy) / rad;
                    if d >= 1.0 { continue; }
                    let v = top * (1.0 - d * d).sqrt();
                    let texel = &mut out[j * TILE + i];
                    if v > texel[0] { (texel[0], texel[1]) = (v, shade); }
                }
            }
        }
        out
    })
}

/// `PuffTexture`: R its grey, A a soft round broken into billows.
fn puff(noise: &Perlin) -> Vec<Texel> {
    sheet(|variant| {
        let seed = 11.3 + variant as f32 * 31.7;
        tile(|u, w| {
            let n = noise.sum([seed, u], [seed * 1.7, w], 3.0, 4, 2.1);
            let r = (u * u + w * w).sqrt() * 2.0 + (n - 0.47) * 0.5;
            let grey = 0.8 + 0.2 * smooth(0.35, 0.7, n);
            [grey, grey, grey, sat(1.0 - r * r).powf(1.3) * smooth(0.3, 0.62, n)]
        })
    })
}

/// `MistTexture`: one soft round, the same in every variant.
fn mist(noise: &Perlin) -> Vec<Texel> {
    sheet(|_| tile(|u, w| {
        let r = (u * u + w * w).sqrt() * 2.0;
        [1.0, 1.0, 1.0, sat(1.0 - r * r).powf(1.5) * (0.6 + 0.4 * noise.at(u * 5.0 + 3.0, w * 5.0 + 7.0))]
    }))
}

/// `FoamAtlas`: R fbm, G the walls of bubble cells, B a ragged round mask, A a mottle.
fn foam(noise: &Perlin) -> Vec<Texel> {
    const CELLS: usize = 9;
    let mut rng = Rng::new(0x6c07_8965);
    sheet(|_| {
        let (ox, oy, mx) = (rng.range(0.0, 100.0), rng.range(0.0, 100.0), rng.range(0.0, 100.0));
        let cells: Vec<[f32; 2]> = (0..(CELLS + 2) * (CELLS + 2)).map(|_| [rng.unit(), rng.unit()]).collect();
        tile(|u, w| {
            let (u, w) = (u + 0.5, w + 0.5);
            let n = sat((noise.sum([ox, u], [oy, w], 3.0, 5, 2.0) - 0.47) * 1.9 + 0.5);
            let (gx, gy) = (u * CELLS as f32, w * CELLS as f32);
            let (mut f1, mut f2) = (9.0f32, 9.0f32);
            for dy in 0..3 { for dx in 0..3 {
                let (qx, qy) = (gx as usize + dx, gy as usize + dy);
                let point = cells[qy * (CELLS + 2) + qx];
                let d = (qx as f32 - 1.0 + point[0] - gx).hypot(qy as f32 - 1.0 + point[1] - gy);
                if d < f1 { (f1, f2) = (d, f1); } else if d < f2 { f2 = d; }
            } }
            let r = (u - 0.5).hypot(w - 0.5) * 2.0 + (n - 0.5) * 0.45;
            [n, 1.0 - smooth(0.03, 0.16, f2 - f1), 1.0 - smooth(0.45, 0.97, r), noise.at(mx + u * 7.0, mx + w * 7.0)]
        })
    })
}

/// `FoamLace`: domain-warped fractal noise, tiling, each channel uniform over 0..1.
/// R tufts, G a second field, B strands.
fn lace() -> Vec<Texel> {
    const N: usize = LACE_SIZE as usize;
    let around: Vec<[f32; 2]> = (0..65536).map(|i| {
        let (s, c) = (i as f32 * (std::f32::consts::TAU / 65536.0)).sin_cos();
        [c, s]
    }).collect();
    let noise = |x: f32, y: f32, p: i32, seed: u32| {
        let (fx, fy) = (x.floor(), y.floor());
        let (ix, iy, fx, fy) = (fx as i32, fy as i32, x - fx, y - fy);
        let fade = |t: f32| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
        let grad = |ox: i32, oy: i32| {
            let (cx, cy) = ((ix + ox).rem_euclid(p) as u32, (iy + oy).rem_euclid(p) as u32);
            let mut h = cx.wrapping_mul(0x8da6_b343) ^ cy.wrapping_mul(0xd816_3841) ^ seed.wrapping_mul(0xcb1a_b31f);
            h ^= h >> 13;
            h = h.wrapping_mul(0x5bd1_e995);
            h ^= h >> 15;
            let g = around[(h & 0xffff) as usize];
            g[0] * (fx - ox as f32) + g[1] * (fy - oy as f32)
        };
        let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
        let u = fade(fx);
        1.4 * mix(mix(grad(0, 0), grad(1, 0), u), mix(grad(0, 1), grad(1, 1), u), fade(fy))
    };
    let octaves = |u: f32, v: f32, f: i32, count: u32, seed: u32, gain: f32, shape: fn(f32) -> f32| {
        let (mut sum, mut amp, mut norm, mut f) = (0.0, 1.0, 0.0, f);
        for o in 0..count {
            sum += amp * shape(noise(u * f as f32, v * f as f32, f, seed + o * 101));
            norm += amp;
            amp *= gain;
            f *= 2;
        }
        sum / norm
    };
    let fbm = |u: f32, v: f32, f: i32, count: u32, seed: u32| octaves(u, v, f, count, seed, 0.55, |n| n);
    let ridged = |u: f32, v: f32, f: i32, count: u32, seed: u32| octaves(u, v, f, count, seed, 0.5, |n| (1.0 - n.abs()).powi(3));
    let mut texels = vec![[0.0f32, 0.0, 0.0, 1.0]; N * N];
    std::thread::scope(|scope| {
        for (band, rows) in texels.chunks_mut(N * N / 4).enumerate() {
            let (fbm, ridged) = (&fbm, &ridged);
            scope.spawn(move || for (i, texel) in rows.iter_mut().enumerate() {
                let (u, v) = (((i % N) as f32 + 0.5) / N as f32, ((i / N + band * N / 4) as f32 + 0.5) / N as f32);
                let (wx, wy) = (fbm(u, v, 3, 4, 11), fbm(u, v, 3, 4, 23));
                let (ux, vy) = (u + 0.12 * wx, v + 0.12 * wy);
                let (qx, qy) = (fbm(ux, vy, 5, 3, 37), fbm(ux, vy, 5, 3, 41));
                texel[0] = fbm(ux + 0.05 * qx, vy + 0.05 * qy, 4, 6, 53);
                texel[1] = fbm(u - 0.1 * wy, v + 0.1 * wx, 6, 5, 67);
                texel[2] = ridged(u + 0.2 * qx, v + 0.2 * qy, 5, 4, 79);
            });
        }
    });
    // Each value replaced by its rank.
    const BINS: usize = 4096;
    for c in 0..3 {
        let (lo, hi) = texels.iter().fold((f32::MAX, f32::MIN), |(lo, hi), t| (lo.min(t[c]), hi.max(t[c])));
        let k = (BINS - 1) as f32 / (hi - lo).max(1e-6);
        let mut counts = vec![0u32; BINS];
        for t in &texels { counts[((t[c] - lo) * k) as usize] += 1; }
        let mut run = 0u32;
        let ranks: Vec<f32> = counts.iter().map(|&n| { run += n; (run as f32 - 0.5 * n as f32) / (N * N) as f32 }).collect();
        for t in &mut texels { t[c] = ranks[((t[c] - lo) * k) as usize]; }
    }
    texels
}
