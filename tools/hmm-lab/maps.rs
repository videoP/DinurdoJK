//! Phase 1 generators and Phase 2 input preparation for repeating tiles.
use super::{generated_height, normal, source, vision_normal};
use std::io::{Cursor, Write};

type Error = Box<dyn std::error::Error>;

pub(super) fn decode(bytes: &[u8], format: &str) -> Result<image::RgbaImage, Error> {
    let cursor = Cursor::new(bytes);
    let mut reader = if format == "tga" {
        image::ImageReader::with_format(cursor, image::ImageFormat::Tga)
    } else {
        image::ImageReader::new(cursor).with_guessed_format()?
    };
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    reader.limits(limits);
    Ok(reader.decode()?.into_rgba8())
}

// Both protocols start with two little-endian u32 dimensions. Normal maps
// carry a third word for Vision strength. Keep alpha independent of opacity.
pub(super) fn unpack(
    bytes: &[u8],
    header: usize,
    channels: usize,
    limit: u32,
) -> Result<(u32, u32, &[u8]), Error> {
    let data = bytes.get(header..).ok_or("missing image header")?;
    let w = u32::from_le_bytes(bytes[..4].try_into()?);
    let h = u32::from_le_bytes(bytes[4..8].try_into()?);
    if w.min(h) < 2 || w.max(h) > limit || data.len() != w as usize * h as usize * channels {
        return Err("invalid image dimensions or truncated pixels".into());
    }
    Ok((w, h, data))
}

pub(super) fn generate(
    bytes: &[u8],
    method: &str,
    format: &str,
    shader: &str,
    mut out: impl Write,
) -> Result<(), Error> {
    let image = decode(bytes, format)?;
    let (w, h) = image.dimensions();
    if w.min(h) < 2 || w.max(h) > 4096 {
        return Err("choose an image between 2 and 4096 pixels on each axis".into());
    }
    let mut strength = 0;
    let (data, w, h) = match method {
        "input" => (image.into_raw(), w, h),
        "vision" => {
            strength = vision_normal::strength(shader).ok_or("VisionJK skips this shader name")?;
            vision_normal::generate(&image, w, h, false, strength)
        }
        "rend2" => (rend2(&image, w as usize, h as usize), w, h),
        "directx" => (directx(&image, w as usize, h as usize), w, h),
        "three" => (three(&image, w as usize, h as usize), w, h),
        _ => return Err("unknown generator".into()),
    };
    for word in [w, h, u32::from(strength)] {
        out.write_all(&word.to_le_bytes())?;
    }
    out.write_all(&data)?;
    Ok(())
}

pub(super) fn prepare(
    bytes: &[u8],
    channel: &str,
    size: u32,
    mut out: impl Write,
) -> Result<(), Error> {
    let (w, h, rgba) = unpack(bytes, 12, 4, 4096)?;
    if !(16..=normal::INTEGRATION_LIMIT).contains(&size) {
        return Err("invalid height field size".into());
    }
    let plane = |i: usize| {
        let data = rgba.chunks_exact(4).map(|p| p[i]).collect();
        source::prepare_heightmap(data, w, h, size)
    };
    let (samples, w, h) = match channel {
        "normal" => {
            let (x, w, h) = plane(0);
            let (y, _, _) = plane(1);
            let field = normal::integrate(&x, &y, w, h).ok_or("unusable XY normals")?;
            (field.samples, w, h)
        }
        "alpha" => plane(3),
        "red" => plane(0),
        _ => return Err("unknown height source".into()),
    };
    if w.min(h) < 2 {
        return Err("increase the field size for this aspect ratio".into());
    }
    out.write_all(&w.to_le_bytes())?;
    out.write_all(&h.to_le_bytes())?;
    out.write_all(&samples)?;
    Ok(())
}

fn encode(x: f32, y: f32, z: f32, alpha: u8) -> [u8; 4] {
    let len = (x * x + y * y + z * z).sqrt();
    let byte = |v: f32| ((v / len * 0.5 + 0.5) * 255.0).round() as u8;
    if len > 1.0e-8 {
        [byte(x), byte(y), byte(z), alpha]
    } else {
        [128, 128, 255, alpha]
    }
}

fn neighborhood(w: usize, h: usize, i: usize) -> [usize; 9] {
    let (x, y) = (i % w, i / w);
    std::array::from_fn(|j| ((y + h - 1 + j / 3) % h) * w + (x + w - 1 + j % 3) % w)
}

// DinurdoJK materials.rs::rend2_normal, repeating base level. Same integer
// height generator, Sobel operation order, zero-vector fallback and packing.
fn rend2(input: &[u8], w: usize, h: usize) -> Vec<u8> {
    let height = generated_height::generated_height_samples(input);
    (0..w * h)
        .flat_map(|i| {
            let s = neighborhood(w, h, i).map(|j| f32::from(height[j]));
            let x = s[0] - s[2] + 2.0 * s[3] - 2.0 * s[5] + s[6] - s[8];
            let y = s[0] + 2.0 * s[1] + s[2] - s[6] - 2.0 * s[7] - s[8];
            encode(x, y, s[4] * 4.0, height[i])
        })
        .collect()
}

// Microsoft DirectXTex, DirectXTexNormalMaps.cpp EvaluateColor + ComputeNMap.
// Luminance, wrap, amplitude 1, no occlusion. See vendor/normal-generators.txt.
fn directx(input: &[u8], w: usize, h: usize) -> Vec<u8> {
    let v: Vec<_> = input
        .chunks_exact(4)
        .map(|p| {
            f32::from(p[0]) / 255.0 * 0.2125
                + f32::from(p[1]) / 255.0 * 0.7154
                + f32::from(p[2]) / 255.0 * 0.0721
        })
        .collect();
    (0..w * h)
        .flat_map(|i| {
            let a = neighborhood(w, h, i).map(|j| v[j]);
            let x = ((a[0] - a[2]) + (a[3] - a[5]) + (a[6] - a[8])) / 6.0;
            let y = ((a[0] - a[6]) + (a[1] - a[7]) + (a[2] - a[8])) / 6.0;
            // cross((-1,0,x), (0,-1,y)) = (x,y,1)
            encode(x, y, 1.0, 255)
        })
        .collect()
}

// Three.js r71 ImageUtils.getNormalMap, default depth 1. Preserve the
// original clamped red channel, eight unit face normals, truncation and Z.
fn three(input: &[u8], w: usize, h: usize) -> Vec<u8> {
    use glam::DVec3;
    let red = |i| f64::from(input[i * 4]) / 255.0;
    (0..w * h)
        .flat_map(|i| {
            let ring = [
                (-1, 0),
                (-1, -1),
                (0, -1),
                (1, -1),
                (1, 0),
                (1, 1),
                (0, 1),
                (-1, 1),
            ];
            let edges = ring.map(|(dx, dy): (i32, i32)| {
                let x = (i % w).saturating_add_signed(dx as isize).min(w - 1);
                let y = (i / w).saturating_add_signed(dy as isize).min(h - 1);
                DVec3::new(dx.into(), dy.into(), red(y * w + x) - red(i))
            });
            let mut n = DVec3::ZERO;
            for j in 0..8 {
                let face = edges[j].cross(edges[(j + 1) % 8]);
                n += face / face.length();
            }
            n /= 8.0;
            [
                ((n.x + 1.0) * 0.5 * 255.0) as u8,
                ((n.y + 1.0) * 0.5 * 255.0) as u8,
                (n.z * 255.0) as u8,
                255,
            ]
        })
        .collect()
}
