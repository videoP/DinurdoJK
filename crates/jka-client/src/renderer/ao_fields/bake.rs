//! Independent implementation of Reed, GDC 2012, slides 9–25.
//! Cubemap texel visibility is evaluated via the existing CPU BVH instead of
//! rasterizing and reading back 6 faces per voxel. All rays are solid-angle weighted.
use crate::renderer::static_ao::{bvh::StaticAoBvh, types::StaticAoRenderTriangle};
use glam::Vec3;
use sha2::{Digest, Sha256};
use std::{fs, io::Write, path::Path, sync::Arc};

const VERSION: &[u8; 8] = b"DJK AOF1";
const RIGID_FACE: usize = 32;
// Use fewer angular samples for the finer GLM spatial grid. 16^3 * 6 * 16^2
// is at most 6.3M rays/field, below the original 16^3 rigid-field budget.
const GLM_FACE: usize = 16;
const GLM_CACHE_REVISION: &[u8] = b"glm-dominant-bone-local-fade-v1";
const GLM_MIN_PADDING: f32 = 4.0;
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Profile {
    Rigid,
    Glm,
}
const EPSILON: f32 = 0.25;
pub(super) type Key = [u8; 32];
pub(super) struct Field {
    pub min: Vec3,
    pub max: Vec3,
    pub dims: [u32; 3],
    pub rgba: Vec<u8>,
}

pub(super) fn key(tris: &[StaticAoRenderTriangle], profile: Profile) -> Key {
    let mut h = Sha256::new();
    h.update(VERSION);
    if profile == Profile::Glm { h.update(GLM_CACHE_REVISION); }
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

fn generate(tris: Vec<StaticAoRenderTriangle>, profile: Profile) -> Result<Field, String> {
    if tris.is_empty() || tris.len() > 250_000 {
        return Err("empty or oversized AO caster".into());
    }
    let mut min = Vec3::splat(f32::INFINITY);
    let mut max = Vec3::splat(f32::NEG_INFINITY);
    for t in &tris {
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
    let min_padding = if profile == Profile::Glm { GLM_MIN_PADDING } else { 0.25 };
    let padding = Vec3::from_array(areas.to_array().map(f32::sqrt)).max(Vec3::splat(min_padding));
    min -= padding;
    max += padding;
    let extent = max - min;
    if !extent.is_finite() || extent.max_element() > 100_000. {
        return Err("invalid AO bounds".into());
    }
    // Original artists selected 8–32 voxels/axis. Automatic aspect-ratio rule,
    // capped at 4096 voxels (16 KiB) for imported JKA assets.
    let mut dims = extent.to_array().map(|e| {
        let use_fine = if profile == Profile::Glm {
            e >= 12. && e / extent.max_element() > 0.5
        } else {
            extent.max_element() > 48. && e / extent.max_element() > 0.5
        };
        if use_fine {
            16
        } else {
            8
        }
    });
    if extent.max_element() > 256. && dims.iter().filter(|&&d| d == 16).count() == 1 {
        for d in &mut dims {
            if *d == 16 {
                *d = 32;
            }
        }
    }
    let bvh = StaticAoBvh::build(Arc::new(tris))?;
    let rays = samples(if profile == Profile::Glm { GLM_FACE } else { RIGID_FACE });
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
                    if bvh.trace(p, d, f32::INFINITY).is_some() {
                        direction += d * w;
                        coverage += w;
                    }
                }
                let width = (coverage / std::f32::consts::TAU).clamp(0., 1.);
                let boundary = x.min(nx - 1 - x).min(y.min(ny - 1 - y)).min(z.min(nz - 1 - z));
                let width = if profile == Profile::Glm {
                    // Suppress only the outer shell, not every sample in the field.
                    // Zero on the outer texel centers makes clamped trilinear
                    // sampling continuous when crossing the box boundary.
                    width * glm_edge_fade(boundary)
                } else {
                    if boundary == 0 { edge = edge.max(width); }
                    width
                };
                voxels.push((direction.normalize_or_zero(), width));
            }
        }
    }
    let mut rgba = Vec::with_capacity(voxels.len() * 4);
    for (d, w) in voxels {
        let w = if profile == Profile::Glm {
            w
        } else if edge < 1. {
            ((w - edge) / (1. - edge)).clamp(0., 1.)
        } else {
            0.
        };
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
        dims,
        rgba,
    })
}

fn glm_edge_fade(boundary: u32) -> f32 {
    // 0, 0.5, 1 for the outer, next and interior texels respectively.
    (boundary as f32 * 0.5).min(1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn glm_boundary_fade_preserves_interior_and_separates_cache() {
        assert_eq!(glm_edge_fade(0), 0.0);
        assert_eq!(glm_edge_fade(1), 0.5);
        assert_eq!(glm_edge_fade(2), 1.0);
        assert_ne!(key(&[], Profile::Rigid), key(&[], Profile::Glm));
    }
}

fn cache_name(key: Key) -> String {
    key.iter().map(|b| format!("{b:02x}")).collect::<String>() + ".aof"
}
fn decode(bytes: &[u8], key: Key) -> Option<Field> {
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
        dims,
        rgba: bytes[108..].to_vec(),
    })
}
pub(super) fn load_or_bake(
    dir: &Path,
    key: Key,
    tris: Vec<StaticAoRenderTriangle>,
    profile: Profile,
) -> Result<Field, String> {
    let name = cache_name(key);
    let path = dir.join(&name);
    if fs::metadata(&path).is_ok_and(|m| m.len() <= 16500) {
        if let Some(field) = fs::read(&path).ok().and_then(|bytes| decode(&bytes, key)) {
            rverbose!(2, "AO FIELDS: cache hit {name}");
            return Ok(field);
        }
    }
    rverbose!(2, "AO FIELDS: baking {name} ({} triangles)", tris.len());
    let f = generate(tris, profile)?;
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
