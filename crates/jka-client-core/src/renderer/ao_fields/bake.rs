//! Independent implementation of Reed, GDC 2012, slides 9–25.
//! Cubemap texel visibility is evaluated via the existing CPU BVH instead of
//! rasterizing and reading back 6 faces per voxel. All rays are solid-angle weighted.
use crate::renderer::static_ao::{bvh::StaticAoBvh, types::StaticAoRenderTriangle};
use glam::Vec3;
use sha2::{Digest, Sha256};
use std::{fs, io::Write, path::Path, sync::Arc};

const VERSION: &[u8; 8] = b"DJK AOF3";
/// Cube face size of the ray set. 16^3 cells * 6 * 16^2 is at most 6.3M rays a field.
const FACE: usize = 16;
const MIN_PADDING: f32 = 4.0;
const EPSILON: f32 = 0.25;
type Key = [u8; 32];
pub(super) struct Field {
    pub min: Vec3,
    pub max: Vec3,
    /// How far the box extends past the caster on each side; not stored, `bounds` gives it again.
    pub padding: Vec3,
    /// The part of the box where the field can darken anything; None when it never does.
    pub reach: Option<(Vec3, Vec3)>,
    pub dims: [u32; 3],
    pub rgba: Vec<u8>,
}

fn key(tris: &[StaticAoRenderTriangle]) -> Key {
    let mut h = Sha256::new();
    h.update(VERSION);
    for t in tris {
        for p in t.positions {
            for x in p {
                h.update(x.to_le_bytes());
            }
        }
    }
    h.finalize().into()
}

fn area(x: f32, y: f32) -> f32 {
    (x * y).atan2((x * x + y * y + 1.0).sqrt())
}
fn samples(face: usize) -> Vec<(Vec3, f32)> {
    let mut result = Vec::with_capacity(6 * face * face);
    let step = 2.0 / face as f32;
    for y in 0..face {
        for x in 0..face {
            let u0 = x as f32 * step - 1.0;
            let v0 = y as f32 * step - 1.0;
            let u1 = u0 + step;
            let v1 = v0 + step;
            let weight = area(u1, v1) - area(u0, v1) - area(u1, v0) + area(u0, v0);
            let u = (u0 + u1) * 0.5;
            let v = (v0 + v1) * 0.5;
            for d in [
                Vec3::new(1., u, v),
                Vec3::new(-1., u, v),
                Vec3::new(u, 1., v),
                Vec3::new(u, -1., v),
                Vec3::new(u, v, 1.),
                Vec3::new(u, v, -1.),
            ] {
                result.push((d.normalize(), weight));
            }
        }
    }
    result
}
fn encode(x: f32) -> u8 {
    (x.clamp(0., 1.) * 255.).round() as u8
}

/// Offset along the receiver normal, in cells, that keeps a surface from sampling behind itself.
pub(super) const RECEIVER_BIAS: f32 = 0.35;

/// The covered cells, and as far around them as filtering and the receiver offset still read them.
fn reach(min: Vec3, max: Vec3, dims: [u32; 3], rgba: &[u8]) -> Option<(Vec3, Vec3)> {
    let (mut first, mut last) = ([u32::MAX; 3], [0u32; 3]);
    for (i, _) in rgba.chunks_exact(4).enumerate().filter(|(_, cell)| cell[3] != 0) {
        let i = i as u32;
        for (axis, at) in [i % dims[0], i / dims[0] % dims[1], i / (dims[0] * dims[1])].into_iter().enumerate() {
            first[axis] = first[axis].min(at);
            last[axis] = last[axis].max(at);
        }
    }
    if first[0] == u32::MAX {
        return None;
    }
    let cell = (max - min) / Vec3::from_array(dims.map(|d| d as f32));
    let around = 0.5 + RECEIVER_BIAS;
    let low = min + cell * (Vec3::from_array(first.map(|c| c as f32)) - around);
    let high = min + cell * (Vec3::from_array(last.map(|c| c as f32)) + 1. + around);
    Some((low.max(min), high.min(max)))
}

/// The caster's own bounds, and how far its field extends past them.
fn bounds(tris: &[StaticAoRenderTriangle]) -> Result<(Vec3, Vec3, Vec3), String> {
    if tris.is_empty() || tris.len() > 250_000 {
        return Err("empty or oversized AO caster".into());
    }
    let mut min = Vec3::splat(f32::INFINITY);
    let mut max = Vec3::splat(f32::NEG_INFINITY);
    for t in tris {
        for p in t.positions {
            let p = Vec3::from_array(p);
            if !p.is_finite() {
                return Err("nonfinite AO geometry".into());
            }
            min = min.min(p);
            max = max.max(p);
        }
    }
    let extent = (max - min).max(Vec3::splat(0.25));
    // Slide 17: expand each face by sqrt(face area / (4*pi*epsilon)).
    let areas = Vec3::new(
        extent.y * extent.z,
        extent.x * extent.z,
        extent.x * extent.y,
    ) / (4. * std::f32::consts::PI * EPSILON);
    let padding = Vec3::from_array(areas.to_array().map(f32::sqrt)).max(Vec3::splat(MIN_PADDING));
    Ok((min, max, padding))
}

fn generate(tris: Vec<StaticAoRenderTriangle>) -> Result<Field, String> {
    let (min, max, padding) = bounds(&tris)?;
    let (min, max) = (min - padding, max + padding);
    let extent = max - min;
    if !extent.is_finite() || extent.max_element() > 100_000. {
        return Err("invalid AO bounds".into());
    }
    // Original artists selected 8–32 voxels/axis. Automatic aspect-ratio rule,
    // capped at 4096 voxels (16 KiB) for imported JKA assets.
    let mut dims = extent.to_array().map(|e| {
        if e >= 12. && e / extent.max_element() > 0.5 { 16 } else { 8 }
    });
    if extent.max_element() > 256. && dims.iter().filter(|&&d| d == 16).count() == 1 {
        for d in &mut dims {
            if *d == 16 {
                *d = 32;
            }
        }
    }
    // Casters wind their triangles outward (`crate::renderer::outward_triangle`).
    let outward: Vec<Vec3> = tris.iter().map(|t| {
        let [a, b, c] = t.positions.map(Vec3::from_array);
        (b - a).cross(c - a)
    }).collect();
    let bvh = StaticAoBvh::build(Arc::new(tris))?;
    let rays = samples(FACE);
    let [nx, ny, nz] = dims;
    let mut voxels = Vec::with_capacity((nx * ny * nz) as usize);
    let mut edge = 0.0f32;
    for z in 0..nz {
        for y in 0..ny {
            for x in 0..nx {
                let p = min
                    + extent
                        * Vec3::new(
                            (x as f32 + 0.5) / nx as f32,
                            (y as f32 + 0.5) / ny as f32,
                            (z as f32 + 0.5) / nz as f32,
                        );
                let mut direction = Vec3::ZERO;
                let mut coverage = 0.0;
                for &(d, w) in &rays {
                    // A ray that meets the inside of a surface started within the caster. Counting it
                    // would fill the caster with coverage, which filtering then leaks onto its surface.
                    let blocked = bvh.trace_hit_filtered(p, d, f32::INFINITY, |_, _| true)
                        .is_some_and(|(_, t, _)| outward[t].dot(d) < 0.);
                    if blocked {
                        direction += d * w;
                        coverage += w;
                    }
                }
                let width = (coverage / std::f32::consts::TAU).clamp(0., 1.);
                if [(x, nx), (y, ny), (z, nz)].iter().any(|&(i, n)| i == 0 || i == n - 1) {
                    edge = edge.max(width);
                }
                voxels.push((direction.normalize_or_zero(), width));
            }
        }
    }
    let mut rgba = Vec::with_capacity(voxels.len() * 4);
    for (d, w) in voxels {
        // Remove what is left at the box, so that the field reaches zero there without a step.
        let w = if edge < 1. { ((w - edge) / (1. - edge)).clamp(0., 1.) } else { 0. };
        rgba.extend([
            encode(d.x * 0.5 + 0.5),
            encode(d.y * 0.5 + 0.5),
            encode(d.z * 0.5 + 0.5),
            encode(w),
        ]);
    }
    Ok(Field {
        min,
        max,
        padding,
        reach: reach(min, max, dims, &rgba),
        dims,
        rgba,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::renderer::outward_triangle;

    /// A closed box of the given half size whose triangles face outward.
    fn cube(half: f32) -> Vec<StaticAoRenderTriangle> {
        let mut tris = Vec::new();
        for axis in 0..3 {
            for sign in [-1.0f32, 1.0] {
                let mut normal = [0.0; 3];
                normal[axis] = sign;
                let corner = |u: f32, v: f32| {
                    let mut p = [0.0; 3];
                    p[axis] = sign * half;
                    p[(axis + 1) % 3] = u * half;
                    p[(axis + 2) % 3] = v * half;
                    p
                };
                let quad = [corner(-1., -1.), corner(1., -1.), corner(1., 1.), corner(-1., 1.)];
                for t in [[0, 1, 2], [0, 2, 3]] {
                    tris.push(StaticAoRenderTriangle { positions: outward_triangle(t.map(|i| quad[i]), [normal; 3]) });
                }
            }
        }
        tris
    }

    #[test]
    fn coverage_stays_outside_the_caster_and_inside_the_box() {
        let half = 16.0;
        let field = generate(cube(half)).unwrap();
        let dims = field.dims;
        let (mut inside, mut outside, mut shell) = (0u8, 0u8, 0u8);
        for (i, texel) in field.rgba.chunks_exact(4).enumerate() {
            let i = i as u32;
            let cell = [i % dims[0], i / dims[0] % dims[1], i / (dims[0] * dims[1])];
            let at = (Vec3::from_array(cell.map(|c| c as f32)) + 0.5) / Vec3::from_array(dims.map(|d| d as f32));
            let p = field.min + (field.max - field.min) * at;
            let coverage = if p.abs().max_element() < half {
                &mut inside
            } else if (0..3).any(|axis| cell[axis] == 0 || cell[axis] == dims[axis] - 1) {
                &mut shell
            } else {
                &mut outside
            };
            *coverage = (*coverage).max(texel[3]);
        }
        assert_eq!((inside, shell), (0, 0));
        assert!(outside > 100, "a surface still occludes in front of itself: {outside}");
    }
}

fn cache_name(key: Key) -> String {
    key.iter().map(|b| format!("{b:02x}")).collect::<String>() + ".aof"
}
fn decode(bytes: &[u8], key: Key, padding: Vec3) -> Option<Field> {
    // header: magic, key, min/max f32, dims u32, payload SHA256, RGBA8.
    if bytes.len() < 108 || &bytes[..8] != VERSION || bytes[8..40] != key {
        return None;
    }
    let f = |i: usize| f32::from_le_bytes(bytes[i..i + 4].try_into().unwrap());
    let min = Vec3::new(f(40), f(44), f(48));
    let max = Vec3::new(f(52), f(56), f(60));
    let dims = std::array::from_fn(|i| {
        u32::from_le_bytes(bytes[64 + i * 4..68 + i * 4].try_into().unwrap())
    });
    if !min.is_finite()
        || !max.is_finite()
        || !(max - min).cmpgt(Vec3::ZERO).all()
        || !dims.iter().all(|d| matches!(*d, 8 | 16 | 32))
    {
        return None;
    }
    let n = dims.iter().product::<u32>() as usize * 4;
    if n > 16384 || bytes.len() != 108 + n || Sha256::digest(&bytes[108..])[..] != bytes[76..108] {
        return None;
    }
    Some(Field {
        min,
        max,
        padding,
        reach: reach(min, max, dims, &bytes[108..]),
        dims,
        rgba: bytes[108..].to_vec(),
    })
}
pub(super) fn load_or_bake(dir: &Path, tris: Vec<StaticAoRenderTriangle>) -> Result<Field, String> {
    let key = key(&tris);
    let (_, _, padding) = bounds(&tris)?;
    let name = cache_name(key);
    let path = dir.join(&name);
    if fs::metadata(&path).is_ok_and(|m| m.len() <= 16500) {
        if let Some(field) = fs::read(&path).ok().and_then(|bytes| decode(&bytes, key, padding)) {
            rverbose!(2, "AO FIELDS: cache hit {name}");
            return Ok(field);
        }
    }
    rverbose!(2, "AO FIELDS: baking {name} ({} triangles)", tris.len());
    let f = generate(tris)?;
    {
        let mut bytes = Vec::with_capacity(108 + f.rgba.len());
        bytes.extend(VERSION);
        bytes.extend(key);
        for x in f.min.to_array().into_iter().chain(f.max.to_array()) {
            bytes.extend(x.to_le_bytes());
        }
        for d in f.dims {
            bytes.extend(d.to_le_bytes());
        }
        bytes.extend(Sha256::digest(&f.rgba));
        bytes.extend(&f.rgba);
        static NEXT_TEMP: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let serial = NEXT_TEMP.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let tmp = path.with_extension(format!("{}.{serial}.tmp", std::process::id()));
        let saved = (|| -> std::io::Result<()> {
            fs::create_dir_all(dir)?;
            let mut file = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&tmp)?;
            file.write_all(&bytes)?;
            file.sync_all()?;
            drop(file);
            fs::rename(&tmp, &path)
        })();
        if let Err(e) = saved {
            eprintln!("AO FIELDS: cache write failed: {e}");
            let _ = fs::remove_file(tmp);
        }
    }
    rverbose!(2, "AO FIELDS: ready {name} ({} bytes)", f.rgba.len());
    Ok(f)
}
