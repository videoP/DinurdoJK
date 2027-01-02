//! `r_genNormalMaps 2`: VisionJK's normal map from a diffuse texture, for the
//! surfaces of a level that have no authored one. Port of `Gen_Capped`,
//! `Gen_Luminance`, `Gen_Blur` and `Gen_Normal` (rd-vulkan-vision/common/
//! tr_matgen.cpp) and of the surface classes of tr_automat.cpp, c32fbee37.
//!
//! Against the Rend2 generator: the brightness is smoothed first, so texture
//! noise makes no bumps, the slope does not depend on how bright the texel
//! is, and the strength comes from what the surface is made of.
//!
//! Local differences: clamped images clamp at the edge where VisionJK always
//! wraps, and sizes that are not a power of two are accepted.

use rayon::prelude::*;

/// Pixels each way at most; larger textures are halved until they fit.
const LARGEST: usize = 1024;
/// `normalGen` blur and detail that VisionJK gives every automatic material.
const BLUR_RADIUS: isize = 2;
const DETAIL: f32 = 0.3;
/// `normalGen` strength of a surface no word below names, in hundredths.
const GENERIC: u8 = 40;

/// Words of the shader name and their strength in hundredths; the first match
/// wins (rust before metal, marble before floor).
const STRENGTHS: &[(u8, &[&str])] = &[
    (70, &["grate", "grating", "mesh"]),
    (55, &["rust"]),
    (20, &["marble", "granite", "polish"]),
    (35, &["sand", "dirt", "mud", "dust", "ground"]),
    (55, &["rock", "cliff", "cave", "boulder"]),
    (45, &["brick", "stone", "block", "cobble", "temple"]),
    (45, &["concrete", "cement"]),
    (40, &["plaster", "stucco"]),
    (45, &["wood", "plank", "bark"]),
    (40, &["steel", "chrome", "silver", "brass", "copper", "gold", "alum"]),
    (35, &["computer", "console", "screen", "monitor"]),
    (40, &["metal", "pipe", "panel", "imperial", "tech", "door", "vent", "trim", "beam", "girder"]),
    (40, &["floor", "tile", "plate"]),
];

/// Names of things that are no solid lit surface.
const SKIPPED: &[&str] = &[
    "glass", "crystal", "window", "water", "lava", "slime", "fog", "force", "field", "sky", "flare", "light", "lamp",
    "glow", "neon", "sign", "decal", "blood", "scorch", "shadow", "caulk", "trigger", "clip", "hint", "nodraw",
    "system/", "common/", "sfx/", "effects/", "gfx/", "models/", "skies/", "/env",
];

/// Strength of the bumps of a shader in hundredths, `None` when it gets none.
pub fn strength(shader: &str) -> Option<u8> {
    let name = shader.to_ascii_lowercase();
    let has = |words: &[&str]| words.iter().any(|word| name.contains(word));
    if has(SKIPPED) {
        return None;
    }
    Some(STRENGTHS.iter().find(|(_, words)| has(words)).map_or(GENERIC, |(strength, _)| *strength))
}

/// Neighbour index at the edge: clamped or repeated.
#[inline(always)]
fn edge(index: isize, len: usize, clamp: bool) -> usize {
    if (index as usize) < len {
        index as usize
    } else if clamp {
        index.clamp(0, len as isize - 1) as usize
    } else {
        index.rem_euclid(len as isize) as usize
    }
}

fn byte(value: f32) -> u8 {
    (value * 255.0 + 0.5).floor().clamp(0.0, 255.0) as u8
}

/// The image halved until it fits, each pixel the mean of four.
fn capped(rgba: &[u8], mut width: usize, mut height: usize) -> (std::borrow::Cow<'_, [u8]>, usize, usize) {
    let mut image = std::borrow::Cow::Borrowed(rgba);
    while width > LARGEST || height > LARGEST {
        let (w, h) = ((width / 2).max(1), (height / 2).max(1));
        let mut half = vec![0_u8; w * h * 4];
        half.par_chunks_mut(w * 4).enumerate().for_each(|(y, row)| {
            let rows = [y * 2, (y * 2 + 1).min(height - 1)];
            for (x, pixel) in row.chunks_exact_mut(4).enumerate() {
                let columns = [x * 2, (x * 2 + 1).min(width - 1)];
                for (channel, out) in pixel.iter_mut().enumerate() {
                    let sum: u32 = rows.iter()
                        .flat_map(|y| columns.map(|x| u32::from(image[(y * width + x) * 4 + channel])))
                        .sum();
                    *out = (sum >> 2) as u8;
                }
            }
        });
        image = std::borrow::Cow::Owned(half);
        (width, height) = (w, h);
    }
    (image, width, height)
}

/// A box blur three times, close to a Gaussian.
fn blurred(source: &[f32], width: usize, height: usize, clamp: bool) -> Vec<f32> {
    let weight = 1.0 / (2 * BLUR_RADIUS + 1) as f32;
    let mut image = source.to_vec();
    let mut rows = vec![0.0_f32; image.len()];
    for _ in 0..3 {
        rows.par_chunks_mut(width).zip(image.par_chunks(width)).for_each(|(out, row)| {
            let at = |x: isize| row[edge(x, width, clamp)];
            let mut sum: f32 = (-BLUR_RADIUS..=BLUR_RADIUS).map(at).sum();
            for (x, out) in out.iter_mut().enumerate() {
                let x = x as isize;
                *out = sum * weight;
                sum += at(x + BLUR_RADIUS + 1) - at(x - BLUR_RADIUS);
            }
        });
        let row = |y: isize| {
            let start = edge(y, height, clamp) * width;
            &rows[start..start + width]
        };
        let mut sums = vec![0.0_f32; width];
        for y in -BLUR_RADIUS..=BLUR_RADIUS {
            for (sum, value) in sums.iter_mut().zip(row(y)) {
                *sum += value;
            }
        }
        for (y, out) in image.chunks_exact_mut(width).enumerate() {
            let y = y as isize;
            let (next, last) = (row(y + BLUR_RADIUS + 1), row(y - BLUR_RADIUS));
            for (((out, sum), next), last) in out.iter_mut().zip(&mut sums).zip(next).zip(last) {
                *out = *sum * weight;
                *sum += next - last;
            }
        }
    }
    image
}

/// Tangent normal in RGB and the height, stretched to the full range, in
/// alpha, for the base level `rgba`. Also returns the size, which is smaller
/// than the source for textures above `LARGEST`.
pub fn generate(rgba: &[u8], width: u32, height: u32, clamp: bool, strength: u8) -> (Vec<u8>, u32, u32) {
    let (image, width, height) = capped(rgba, width as usize, height as usize);
    let luminance: Vec<f32> = image
        .par_chunks_exact(4)
        .map(|p| (0.2126 * f32::from(p[0]) + 0.7152 * f32::from(p[1]) + 0.0722 * f32::from(p[2])) / 255.0)
        .collect();
    let mut heights = blurred(&luminance, width, height, clamp);
    let (mut low, mut high) = (f32::INFINITY, f32::NEG_INFINITY);
    for (height, luminance) in heights.iter_mut().zip(&luminance) {
        *height = *height * (1.0 - DETAIL) + luminance * DETAIL;
        low = low.min(*height);
        high = high.max(*height);
    }
    let scale = f32::from(strength) / 100.0 * width.max(height) as f32 / 64.0;
    let mut out = vec![0_u8; width * height * 4];
    out.par_chunks_mut(width * 4).enumerate().for_each(|(y, out)| {
        let y = y as isize;
        let [above, row, below] = [-1, 0, 1].map(|offset| {
            let start = edge(y + offset, height, clamp) * width;
            &heights[start..start + width]
        });
        for (x, out) in out.chunks_exact_mut(4).enumerate() {
            let (left, right) = (edge(x as isize - 1, width, clamp), edge(x as isize + 1, width, clamp));
            let dx = (above[right] + 2.0 * row[right] + below[right] - above[left] - 2.0 * row[left] - below[left]) / 8.0;
            let dy = (below[left] + 2.0 * below[x] + below[right] - above[left] - 2.0 * above[x] - above[right]) / 8.0;
            let (nx, ny) = (-dx * scale, -dy * scale);
            let length = (nx * nx + ny * ny + 1.0).sqrt();
            out[0] = byte(nx / length * 0.5 + 0.5);
            out[1] = byte(ny / length * 0.5 + 0.5);
            out[2] = byte(1.0 / length * 0.5 + 0.5);
            out[3] = if high > low { byte((row[x] - low) / (high - low)) } else { 255 };
        }
    });
    (out, width as u32, height as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_matching_word_decides_and_unlit_surfaces_get_none() {
        assert_eq!(strength("textures/factory/rust_metal"), Some(55));
        assert_eq!(strength("textures/bespin/marble_floor"), Some(20));
        assert_eq!(strength("textures/Yavin/Wall_A"), Some(GENERIC));
        assert_eq!(strength("textures/imperial/glass_panel"), None);
        assert_eq!(strength("models/map_objects/yavin/plant"), None);
    }

    #[test]
    fn slope_does_not_depend_on_brightness() {
        let edge_between = |dark: u8, bright: u8| {
            let rgba: Vec<u8> = (0..64 * 64)
                .flat_map(|i| { let v = if i % 64 < 32 { dark } else { bright }; [v, v, v, 255] })
                .collect();
            let (normal, width, _) = generate(&rgba, 64, 64, true, 40);
            normal[(32 * width as usize + 32) * 4]
        };
        assert!(edge_between(10, 60) < 127, "rising to the right leans left");
        assert!(edge_between(10, 60).abs_diff(edge_between(190, 240)) <= 1);
    }

    #[test]
    fn flat_image_is_flat_and_large_ones_are_halved() {
        let (normal, width, height) = generate(&vec![77; 2048 * 512 * 4], 2048, 512, false, 70);
        assert_eq!((width, height), (1024, 256));
        assert!(normal.chunks_exact(4).all(|p| p[0].abs_diff(128) <= 1 && p[1].abs_diff(128) <= 1 && p[2] == 255));
    }
}
