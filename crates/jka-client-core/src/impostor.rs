//! Octahedral impostor bake, shared by the reef corals (renderer/world/reef.rs) and the misc_model_static
//! billboards (cgame/entity_presenter.rs). Generated on the player's machine and kept in
//! `DinurdoJK/cache/impostors/`, keyed by a hash of everything the bake reads: nothing is shipped, so custom
//! maps' models get impostors too.
//!
//! Capture follows boimp (github.com/robtfm/boimp, MIT/Apache-2.0): src/oct_coords.rs `normal_from_grid`
//! (hemispherical or spherical grid of views) and the bake camera of src/bake.rs `extract_imposter_cameras`
//! (orthographic, +-radius around the centre, `looking_at` the centre from centre + normal * radius, so a
//! tile's columns run along `right = up x normal` and its rows down `right x normal`). Like boimp's
//! standard-material baker, alpha-masked texels under 0.5 are not written; each tile is supersampled and
//! averaged weighted by coverage (boimp's multisample blit). Here the views are rasterised on the CPU, on rayon
//! workers, instead of with the GPU: a bake runs once per model and machine, and the CPU path needs no readback
//! or extra pipelines. Space is Y-up like boimp; callers convert.
use std::{io::{Read, Write}, path::PathBuf, sync::Arc};
use rayon::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Grid { Hemispherical, Spherical }

/// Bake layout. The atlas is `views * tile` texels square; `samples` per texel side.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Params {
    pub grid: Grid,
    pub views: u32,
    pub tile: u32,
    pub samples: u32,
    /// Capture radius over the bounding radius (keeps silhouettes off the tile border).
    pub pad: f32,
    /// Mip levels (the first is the full atlas); whole tiles stay aligned down to `tile >> (mips - 1)`.
    pub mips: u32,
}
impl Params {
    pub fn size(&self) -> u32 { self.views * self.tile }
    fn words(&self) -> [u32; 6] {
        [u32::from(self.grid == Grid::Spherical), self.views, self.tile, self.samples, self.pad.to_bits(), self.mips]
    }
}

/// An RGBA8 image with its mip chain, largest first (row-major, tightly packed).
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub levels: Vec<Arc<[u8]>>,
    /// Repeat addressing (else clamp to edge).
    pub repeat: bool,
}
impl Image {
    fn level(&self, mip: usize) -> (usize, usize, &[u8]) {
        let m = mip.min(self.levels.len().saturating_sub(1));
        ((self.width >> m).max(1) as usize, (self.height >> m).max(1) as usize, &self.levels[m])
    }
}

pub struct Material {
    /// sRGB albedo; alpha is coverage where `alpha_test`.
    pub albedo: Arc<Image>,
    /// Tangent-space normal map, glTF convention (+Y up the image), xy in r/g.
    pub normal: Option<Arc<Image>>,
    pub alpha_test: bool,
    pub two_sided: bool,
}

pub struct Mesh {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    /// Counter-clockwise front faces (face normal along the vertex normals).
    pub indices: Vec<u32>,
    pub material: usize,
}

pub struct Model {
    pub meshes: Vec<Mesh>,
    pub materials: Vec<Material>,
    pub centre: [f32; 3],
    pub radius: f32,
}

/// The atlases: albedo (sRGB rgb, a = coverage) and normal + depth (rgb = normal * 0.5 + 0.5 in model space,
/// a = depth along the view axis, 0..1 = -R..+R toward the eye), each a mip chain of RGBA8 levels. `corners`:
/// per view the coverage-weighted mean normal of its four quadrants (top-left, top-right, bottom-left,
/// bottom-right), for billboards lit per vertex.
pub struct Baked {
    pub size: u32,
    pub albedo: Vec<Vec<u8>>,
    pub normal: Vec<Vec<u8>>,
    pub corners: Vec<[[f32; 3]; 4]>,
}

/// A bake as it is kept and drawn: both atlases as BC3, their mips one after the other.
pub struct Atlas {
    pub size: u32,
    pub mips: u32,
    pub albedo: Vec<u8>,
    pub normal: Vec<u8>,
    pub corners: Vec<[[f32; 3]; 4]>,
    /// `outlines` of the uncompressed bake.
    pub outlines: Vec<[f32; 4]>,
}
impl Atlas {
    fn new(baked: &Baked, params: &Params) -> Self {
        let pack = |levels: &[Vec<u8>]| levels.iter().enumerate().flat_map(|(m, level)| {
            let side = (baked.size >> m) as usize;
            bc3(level, side, side)
        }).collect();
        Self { size: baked.size, mips: params.mips, albedo: pack(&baked.albedo), normal: pack(&baked.normal),
            corners: baked.corners.clone(), outlines: outlines(baked, params) }
    }
    /// The albedo mips as RGBA8, for drawing without the impostor pass.
    pub fn albedo_rgba(&self) -> Option<Vec<u8>> {
        let surface = image_dds::Surface { width: self.size, height: self.size, depth: 1, layers: 1, mipmaps: self.mips,
            image_format: image_dds::ImageFormat::BC3RgbaUnormSrgb, data: &self.albedo[..] };
        surface.decode_rgba8().map(|rgba| rgba.data)
            .map_err(|error| eprintln!("[IMPOSTOR] albedo: {error}")).ok()
    }
}

/// `r_gamma` baked into a BC3 atlas: its block's two end colours, which the others lie between.
pub fn bc3_gamma(blocks: &mut [u8], table: &[u8; 256]) {
    for block in blocks.chunks_exact_mut(16) {
        for end in block[8..12].chunks_exact_mut(2) {
            let color = d565(u16::from_le_bytes([end[0], end[1]])).map(|c| f32::from(table[c.round() as usize]));
            end.copy_from_slice(&q565(color).to_le_bytes());
        }
    }
}

type V3 = [f32; 3];
fn sub(a: V3, b: V3) -> V3 { [a[0] - b[0], a[1] - b[1], a[2] - b[2]] }
fn add(a: V3, b: V3) -> V3 { [a[0] + b[0], a[1] + b[1], a[2] + b[2]] }
fn mul(a: V3, s: f32) -> V3 { [a[0] * s, a[1] * s, a[2] * s] }
fn dot(a: V3, b: V3) -> f32 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
fn cross(a: V3, b: V3) -> V3 { [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]] }
fn norm(a: V3) -> V3 { let l = dot(a, a).sqrt(); if l > 1e-12 { mul(a, 1.0 / l) } else { [0.0, 1.0, 0.0] } }

/// boimp `normal_from_grid` and `Transform::looking_at`: (view axis toward the eye, right, down).
pub fn view_basis(params: &Params, gx: u32, gy: u32) -> (V3, V3, V3) {
    let span = (params.views - 1).max(1) as f32;
    let (u, v) = (gx as f32 / span, gy as f32 / span);
    let n = match params.grid {
        Grid::Hemispherical => {
            let (x, z) = (u - v, -1.0 + u + v);
            [x, 1.0 - x.abs() - z.abs(), z]
        }
        Grid::Spherical => {
            let (x, z) = (u * 2.0 - 1.0, v * 2.0 - 1.0);
            let y = 1.0 - x.abs() - z.abs();
            if y < 0.0 { [x.signum() * (1.0 - z.abs()), y, z.signum() * (1.0 - x.abs())] } else { [x, y, z] }
        }
    };
    let n = norm(n);
    let up = if n[1].abs() > 0.99 { [0.0, 0.0, 1.0] } else { [0.0, 1.0, 0.0] };
    let right = norm(cross(up, n));
    (n, right, cross(right, n))
}

/// The nearest view to a model-space direction toward the eye (boimp `sample_positions_from_camera_dir`,
/// rounded instead of blended).
pub fn nearest_view(params: &Params, dir: V3) -> (u32, u32) {
    let span = (params.views - 1) as f32;
    let uv = match params.grid {
        Grid::Hemispherical => {
            let d = norm([dir[0], dir[1].max(0.0), dir[2]]);
            let s = d[0].abs() + d[1].abs() + d[2].abs();
            let o = mul(d, 1.0 / s);
            [(o[0] + o[2] + 1.0) * 0.5, (o[2] - o[0] + 1.0) * 0.5]
        }
        Grid::Spherical => {
            let d = norm(dir);
            let s = d[0].abs() + d[1].abs() + d[2].abs();
            let o = mul(d, 1.0 / s);
            let (x, z) = if o[1] < 0.0 {
                (o[0].signum() * (1.0 - o[2].abs()), o[2].signum() * (1.0 - o[0].abs()))
            } else { (o[0], o[2]) };
            [(x + 1.0) * 0.5, (z + 1.0) * 0.5]
        }
    };
    let pick = |c: f32| (c * span).round().clamp(0.0, span) as u32;
    (pick(uv[0]), pick(uv[1]))
}

fn srgb_lut() -> &'static [f32; 256] {
    static LUT: std::sync::OnceLock<[f32; 256]> = std::sync::OnceLock::new();
    LUT.get_or_init(|| std::array::from_fn(|i| {
        let c = i as f32 / 255.0;
        if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    }))
}
fn linear_to_srgb(c: f32) -> f32 {
    let c = c.clamp(0.0, 1.0);
    if c <= 0.0031308 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 }
}
fn unorm(c: f32) -> u8 { (c.clamp(0.0, 1.0) * 255.0).round() as u8 }

/// Bilinear lookup of one level; sRGB channels (rgb when `srgb`) are filtered in linear light.
fn bilinear(image: &Image, mip: usize, u: f32, v: f32, srgb: bool) -> [f32; 4] {
    let (w, h, px) = image.level(mip);
    let x = u * w as f32 - 0.5;
    let y = v * h as f32 - 0.5;
    let (x0, y0) = (x.floor(), y.floor());
    let (fx, fy) = (x - x0, y - y0);
    let wrap = |c: i64, n: usize| if image.repeat { c.rem_euclid(n as i64) as usize } else { c.clamp(0, n as i64 - 1) as usize };
    let (xa, xb, ya, yb) = (wrap(x0 as i64, w), wrap(x0 as i64 + 1, w), wrap(y0 as i64, h), wrap(y0 as i64 + 1, h));
    let lut = srgb_lut();
    let fetch = |x: usize, y: usize| -> [f32; 4] {
        let i = (y * w + x) * 4;
        let p = &px[i..i + 4];
        if srgb { [lut[p[0] as usize], lut[p[1] as usize], lut[p[2] as usize], p[3] as f32 / 255.0] }
        else { [p[0] as f32 / 255.0, p[1] as f32 / 255.0, p[2] as f32 / 255.0, p[3] as f32 / 255.0] }
    };
    let (a, b, c, d) = (fetch(xa, ya), fetch(xb, ya), fetch(xa, yb), fetch(xb, yb));
    std::array::from_fn(|k| a[k] * (1.0 - fx) * (1.0 - fy) + b[k] * fx * (1.0 - fy) + c[k] * (1.0 - fx) * fy + d[k] * fx * fy)
}

/// One view at `tile * samples` texels: per sample (covered, linear rgb, normal, depth -1..1).
fn bake_view(model: &Model, params: &Params, n: V3, right: V3, down: V3) -> Vec<(bool, V3, V3, f32)> {
    let s = (params.tile * params.samples) as usize;
    let radius = model.radius * params.pad;
    let mut out = vec![(false, [0.0; 3], [0.0; 3], 0.0f32); s * s];
    let mut depth = vec![f32::NEG_INFINITY; s * s];
    let project = |p: V3| {
        let r = sub(p, model.centre);
        [(dot(r, right) / (2.0 * radius) + 0.5) * s as f32, (dot(r, down) / (2.0 * radius) + 0.5) * s as f32, dot(r, n) / radius]
    };
    for mesh in &model.meshes {
        let Some(material) = model.materials.get(mesh.material) else { continue };
        let screen: Vec<V3> = mesh.positions.iter().map(|&p| project(p)).collect();
        let (tw, th) = (material.albedo.width as f32, material.albedo.height as f32);
        let normal_shift = material.normal.as_ref().map_or(0, |m| (material.albedo.width as f32 / m.width as f32).log2().round() as i32);
        for tri in mesh.indices.chunks_exact(3) {
            let [ia, ib, ic] = [tri[0] as usize, tri[1] as usize, tri[2] as usize];
            if ia.max(ib).max(ic) >= mesh.positions.len() { continue; }
            let (pa, pb, pc) = (mesh.positions[ia], mesh.positions[ib], mesh.positions[ic]);
            let e1 = sub(pb, pa);
            let e2 = sub(pc, pa);
            let front = dot(cross(e1, e2), n) > 0.0;
            if !front && !material.two_sided { continue; }
            let (a, b, c) = (screen[ia], screen[ib], screen[ic]);
            let area = (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1]);
            if area.abs() < 1e-12 { continue; }
            let x0 = (a[0].min(b[0]).min(c[0]) - 0.5).ceil().max(0.0) as i64;
            let x1 = (a[0].max(b[0]).max(c[0]) - 0.5).floor().min(s as f32 - 1.0) as i64;
            let y0 = (a[1].min(b[1]).min(c[1]) - 0.5).ceil().max(0.0) as i64;
            let y1 = (a[1].max(b[1]).max(c[1]) - 0.5).floor().min(s as f32 - 1.0) as i64;
            if x0 > x1 || y0 > y1 { continue; }
            let (ua, ub, uc) = (mesh.uvs[ia], mesh.uvs[ib], mesh.uvs[ic]);
            // Mip: texel footprint over the supersample footprint (the runtime's trilinear selection).
            let duv = ((ub[0] - ua[0]) * (uc[1] - ua[1]) - (uc[0] - ua[0]) * (ub[1] - ua[1])).abs();
            let lod = (0.5 * ((duv * tw * th).max(1e-12) / area.abs()).log2()).round().max(0.0) as i32;
            // Cotangent frame of the atlas coordinates (reef.wgsl coralShade): gradients of u and v.
            let (du1, dv1, du2, dv2) = (ub[0] - ua[0], ub[1] - ua[1], uc[0] - ua[0], uc[1] - ua[1]);
            for y in y0..=y1 {
                for x in x0..=x1 {
                    let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                    let l0 = ((b[0] - px) * (c[1] - py) - (c[0] - px) * (b[1] - py)) / area;
                    let l1 = ((c[0] - px) * (a[1] - py) - (a[0] - px) * (c[1] - py)) / area;
                    let l2 = 1.0 - l0 - l1;
                    if l0 < -1e-6 || l1 < -1e-6 || l2 < -1e-6 { continue; }
                    let z = a[2] * l0 + b[2] * l1 + c[2] * l2;
                    let i = y as usize * s + x as usize;
                    if z <= depth[i] { continue; }
                    let u = ua[0] * l0 + ub[0] * l1 + uc[0] * l2;
                    let v = ua[1] * l0 + ub[1] * l1 + uc[1] * l2;
                    let col = bilinear(&material.albedo, lod as usize, u, v, true);
                    if material.alpha_test && col[3] < 0.5 { continue; }
                    let nv = norm(add(add(mul(mesh.normals[ia], l0), mul(mesh.normals[ib], l1)), mul(mesh.normals[ic], l2)));
                    let mut normal = nv;
                    if let Some(map) = material.normal.as_ref() {
                        let r1 = cross(e2, nv);
                        let r2 = cross(nv, e1);
                        let det = dot(e1, r1);
                        if det.abs() > 1e-24 {
                            let gu = mul(add(mul(r1, du1), mul(r2, du2)), 1.0 / det);
                            let gv = mul(add(mul(r1, dv1), mul(r2, dv2)), 1.0 / det);
                            let t = norm(gu);
                            let bt = mul(norm(gv), -1.0);
                            let m = bilinear(map, (lod - normal_shift).max(0) as usize, u, v, false);
                            let (nx, ny) = (m[0] * 2.0 - 1.0, m[1] * 2.0 - 1.0);
                            let nz = (1.0 - nx * nx - ny * ny).max(0.0).sqrt();
                            normal = norm(add(add(mul(t, nx), mul(bt, ny)), mul(nv, nz)));
                        }
                    }
                    if !front { normal = mul(normal, -1.0); }
                    depth[i] = z;
                    out[i] = (true, [col[0], col[1], col[2]], normal, z.clamp(-1.0, 1.0));
                }
            }
        }
    }
    out
}

/// Coverage-weighted resolve of one view to `tile` texels, then every empty texel takes the mean of its filled
/// neighbours, ring by ring (no dark rims under filtering). Returns (coverage, rgb, normal, depth) per texel.
fn resolve(samples: &[(bool, V3, V3, f32)], params: &Params) -> Vec<(f32, V3, V3, f32)> {
    let (t, ss) = (params.tile as usize, params.samples as usize);
    let s = t * ss;
    let mut texels = vec![(0.0f32, [0.0; 3], [0.0; 3], 0.0f32); t * t];
    for ty in 0..t {
        for tx in 0..t {
            let (mut count, mut rgb, mut nrm, mut d) = (0usize, [0.0f32; 3], [0.0f32; 3], 0.0f32);
            for sy in 0..ss {
                for sx in 0..ss {
                    let (covered, c, n, z) = samples[(ty * ss + sy) * s + tx * ss + sx];
                    if covered { count += 1; rgb = add(rgb, c); nrm = add(nrm, n); d += z; }
                }
            }
            if count > 0 {
                let k = 1.0 / count as f32;
                texels[ty * t + tx] = (count as f32 / (ss * ss) as f32, mul(rgb, k), norm(nrm), d * k);
            }
        }
    }
    let mut filled: Vec<bool> = texels.iter().map(|t| t.0 > 0.0).collect();
    if !filled.iter().any(|&f| f) { return texels; }
    loop {
        let mut next = Vec::new();
        for y in 0..t {
            for x in 0..t {
                if filled[y * t + x] { continue; }
                let (mut k, mut rgb, mut nrm, mut d) = (0.0f32, [0.0f32; 3], [0.0f32; 3], 0.0f32);
                for (dx, dy) in [(-1i64, -1i64), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)] {
                    let (nx, ny) = (x as i64 + dx, y as i64 + dy);
                    if nx < 0 || ny < 0 || nx >= t as i64 || ny >= t as i64 { continue; }
                    let j = ny as usize * t + nx as usize;
                    if filled[j] { let (_, c, n, z) = texels[j]; k += 1.0; rgb = add(rgb, c); nrm = add(nrm, n); d += z; }
                }
                if k > 0.0 { next.push((y * t + x, (0.0, mul(rgb, 1.0 / k), norm(nrm), d / k))); }
            }
        }
        if next.is_empty() { break; }
        for (i, texel) in next { texels[i] = texel; filled[i] = true; }
    }
    texels
}

/// import_corals.py coverage_fix: scale alpha so the share above the 0.5 cut matches the top level's.
fn coverage_fix(alpha: &mut [f32], target: f32) {
    if target <= 0.0 || alpha.is_empty() { return; }
    let share = |scale: f32| alpha.iter().filter(|&&a| (a * scale).min(1.0) > 0.5).count() as f32 / alpha.len() as f32;
    let (mut lo, mut hi) = (0.5f32, 4.0f32);
    for _ in 0..12 {
        let mid = (lo + hi) * 0.5;
        if share(mid) < target { lo = mid; } else { hi = mid; }
    }
    for a in alpha.iter_mut() { *a = (*a * hi).min(1.0); }
}

/// Bake every view of `model` (rayon over views).
pub fn bake(model: &Model, params: &Params) -> Baked {
    let (views, tile) = (params.views as usize, params.tile as usize);
    let size = views * tile;
    let tiles: Vec<Vec<(f32, V3, V3, f32)>> = (0..views * views).into_par_iter().map(|index| {
        let (gx, gy) = ((index % views) as u32, (index / views) as u32);
        let (n, right, down) = view_basis(params, gx, gy);
        resolve(&bake_view(model, params, n, right, down), params)
    }).collect();
    // Level 0 in atlas layout.
    let mut a = vec![0.0f32; size * size];
    let mut rgb = vec![[0.0f32; 3]; size * size];
    let mut nrm = vec![[0.0f32; 3]; size * size];
    let mut dep = vec![0.0f32; size * size];
    let mut corners = Vec::with_capacity(views * views);
    for (index, texels) in tiles.iter().enumerate() {
        let (gx, gy) = (index % views, index / views);
        let mut quadrants = [[0.0f32; 3]; 4];
        for ty in 0..tile {
            for tx in 0..tile {
                let (c, col, n, d) = texels[ty * tile + tx];
                let i = (gy * tile + ty) * size + gx * tile + tx;
                a[i] = c; rgb[i] = col; nrm[i] = n; dep[i] = d;
                let q = usize::from(ty >= tile / 2) * 2 + usize::from(tx >= tile / 2);
                quadrants[q] = add(quadrants[q], mul(n, c));
            }
        }
        corners.push(quadrants.map(norm));
    }
    let target: Vec<f32> = (0..views * views).map(|index| {
        let (gx, gy) = (index % views, index / views);
        let mut covered = 0usize;
        for ty in 0..tile { for tx in 0..tile { if a[(gy * tile + ty) * size + gx * tile + tx] > 0.5 { covered += 1; } } }
        covered as f32 / (tile * tile) as f32
    }).collect();
    let mut albedo = Vec::new();
    let mut normal = Vec::new();
    let mut level = size;
    for m in 0..params.mips as usize {
        if m > 0 {
            // Coverage-weighted 2x2 box (tiles stay aligned), uncovered blocks keep the dilated mean.
            let half = level / 2;
            let (mut a2, mut rgb2, mut nrm2, mut dep2) = (vec![0.0; half * half], vec![[0.0; 3]; half * half], vec![[0.0; 3]; half * half], vec![0.0; half * half]);
            for y in 0..half {
                for x in 0..half {
                    let ids = [(2 * y) * level + 2 * x, (2 * y) * level + 2 * x + 1, (2 * y + 1) * level + 2 * x, (2 * y + 1) * level + 2 * x + 1];
                    let w: f32 = ids.iter().map(|&i| a[i]).sum();
                    let (mut c, mut n, mut d) = ([0.0f32; 3], [0.0f32; 3], 0.0f32);
                    for &i in &ids {
                        let k = if w > 0.0 { a[i] / w } else { 0.25 };
                        c = add(c, mul(rgb[i], k)); n = add(n, mul(nrm[i], k)); d += dep[i] * k;
                    }
                    let j = y * half + x;
                    a2[j] = w * 0.25; rgb2[j] = c; nrm2[j] = norm(n); dep2[j] = d;
                }
            }
            (a, rgb, nrm, dep, level) = (a2, rgb2, nrm2, dep2, half);
        }
        let t = tile >> m;
        let mut alpha = a.clone();
        if m > 0 && t > 0 {
            for index in 0..views * views {
                let (gx, gy) = (index % views, index / views);
                let mut block: Vec<f32> = (0..t * t).map(|k| alpha[(gy * t + k / t) * level + gx * t + k % t]).collect();
                coverage_fix(&mut block, target[index]);
                for (k, v) in block.into_iter().enumerate() { alpha[(gy * t + k / t) * level + gx * t + k % t] = v; }
            }
        }
        let mut abytes = Vec::with_capacity(level * level * 4);
        let mut nbytes = Vec::with_capacity(level * level * 4);
        for i in 0..level * level {
            abytes.extend_from_slice(&[unorm(linear_to_srgb(rgb[i][0])), unorm(linear_to_srgb(rgb[i][1])), unorm(linear_to_srgb(rgb[i][2])), unorm(alpha[i])]);
            nbytes.extend_from_slice(&[unorm(nrm[i][0] * 0.5 + 0.5), unorm(nrm[i][1] * 0.5 + 0.5), unorm(nrm[i][2] * 0.5 + 0.5), unorm(dep[i] * 0.5 + 0.5)]);
        }
        albedo.push(abytes);
        normal.push(nbytes);
    }
    Baked { size: size as u32, albedo, normal, corners }
}

// ---------------------------------------------------------------- fitted cards
/// float4s per view in `outlines`: two per mip (the 8 supports) and one for the depth range.
pub fn outline_stride(params: &Params) -> usize { params.mips as usize * 2 + 1 }

/// The data the impostor shaders fit their card with (a fitted card instead of the full square, after Unreal's
/// ImpostorBaker cutout card: there one hull over every view's alpha; here kept per view and per mip, so the
/// card can be fitted to the three views a frame blends and stays exact). Per view (`gy * views + gx`), per
/// mip: the supports of what a filtered fetch can read as covered (texels with alpha > 0, one ring of the
/// neighbouring tiles included since filtering reads across the tile border, each grown by one texel for the
/// bilinear and anisotropic footprint) along the eight directions k * 45 degrees in tile coordinates
/// (x along `right`, y along `down`, -1..1 across the tile), clipped to the tile; then (min, max) of the
/// baked depth (-1..1) over the tile and the band filtering can reach. An empty mip has supports -4.
pub fn outlines(baked: &Baked, params: &Params) -> Vec<[f32; 4]> {
    let (views, tile, mips) = (params.views as usize, params.tile as usize, params.mips as usize);
    let size = baked.size as usize;
    let diag = std::f32::consts::FRAC_1_SQRT_2;
    let mut out = Vec::with_capacity(views * views * outline_stride(params));
    for index in 0..views * views {
        let (gx, gy) = (index % views, index / views);
        for m in 0..mips {
            let (level, t) = (size >> m, (tile >> m).max(1));
            let alpha = baked.albedo.get(m).map(|l| &l[..]).unwrap_or(&[]);
            let mut h = [-4.0f32; 8];
            for ty in -1..=t as i64 {
                for tx in -1..=t as i64 {
                    let (ax, ay) = (gx as i64 * t as i64 + tx, gy as i64 * t as i64 + ty);
                    if ax < 0 || ay < 0 || ax >= level as i64 || ay >= level as i64 { continue; }
                    if alpha.get((ay as usize * level + ax as usize) * 4 + 3).copied().unwrap_or(0) == 0 { continue; }
                    let texel = 2.0 / t as f32;
                    let (x0, y0) = (tx as f32 * texel - 1.0 - texel, ty as f32 * texel - 1.0 - texel);
                    let (x1, y1) = (x0 + 3.0 * texel, y0 + 3.0 * texel);
                    for (x, y) in [(x0, y0), (x1, y0), (x0, y1), (x1, y1)] {
                        let s = [x, (x + y) * diag, y, (y - x) * diag];
                        for k in 0..4 { h[k] = h[k].max(s[k]); h[k + 4] = h[k + 4].max(-s[k]); }
                    }
                }
            }
            if h[0] + h[4] >= 0.0 {
                for k in 0..8 { h[k] = h[k].min(if k % 2 == 0 { 1.0 } else { std::f32::consts::SQRT_2 }); }
                // No line beyond its neighbours' corner (the octagon is unchanged), so the shaders' consecutive
                // line intersections are its corners.
                for _ in 0..2 {
                    for k in 0..8 { h[k] = h[k].min((h[(k + 7) % 8] + h[(k + 1) % 8]) * diag); }
                }
            }
            out.push([h[0], h[1], h[2], h[3]]);
            out.push([h[4], h[5], h[6], h[7]]);
        }
        // Depth: the coarsest mip's filter reaches 2^mips level-0 texels past the tile.
        let band = 1i64 << mips;
        let depth = baked.normal.first().map(|l| &l[..]).unwrap_or(&[]);
        let (mut lo, mut hi) = (1.0f32, -1.0f32);
        for ty in -band..tile as i64 + band {
            for tx in -band..tile as i64 + band {
                let (ax, ay) = (gx as i64 * tile as i64 + tx, gy as i64 * tile as i64 + ty);
                if ax < 0 || ay < 0 || ax >= size as i64 || ay >= size as i64 { continue; }
                let Some(&b) = depth.get((ay as usize * size + ax as usize) * 4 + 3) else { continue };
                let z = b as f32 / 255.0 * 2.0 - 1.0;
                lo = lo.min(z); hi = hi.max(z);
            }
        }
        if lo > hi { (lo, hi) = (-1.0, 1.0); }
        out.push([lo - 2.0 / 255.0, hi + 2.0 / 255.0, 0.0, 0.0]);
    }
    out
}

// ---------------------------------------------------------------- BC3 (import_corals.py's encoder)
fn bc4_block(v: &[f32; 16]) -> [u8; 8] {
    let e0 = v.iter().copied().fold(f32::MIN, f32::max).round();
    let e1 = v.iter().copied().fold(f32::MAX, f32::min).round();
    let pal: [f32; 8] = std::array::from_fn(|i| match i { 0 => e0, 1 => e1, k => ((8 - k) as f32 * e0 + (k - 1) as f32 * e1) / 7.0 });
    let mut bits = 0u64;
    if e0 != e1 {
        for (i, &x) in v.iter().enumerate() {
            let idx = (0..8).min_by(|&p, &q| (x - pal[p]).abs().total_cmp(&(x - pal[q]).abs())).unwrap_or(0);
            bits |= (idx as u64) << (3 * i);
        }
    }
    let mut out = [0u8; 8];
    out[0] = e0 as u8; out[1] = e1 as u8;
    for i in 0..6 { out[2 + i] = (bits >> (8 * i)) as u8; }
    out
}
fn q565(c: V3) -> u16 {
    let r = (c[0].clamp(0.0, 255.0) / 255.0 * 31.0).round() as u16;
    let g = (c[1].clamp(0.0, 255.0) / 255.0 * 63.0).round() as u16;
    let b = (c[2].clamp(0.0, 255.0) / 255.0 * 31.0).round() as u16;
    (r << 11) | (g << 5) | b
}
fn d565(q: u16) -> V3 { [((q >> 11) & 31) as f32 * 255.0 / 31.0, ((q >> 5) & 63) as f32 * 255.0 / 63.0, (q & 31) as f32 * 255.0 / 31.0] }
fn bc1_block(rgb: &[V3; 16]) -> [u8; 8] {
    let mean = mul(rgb.iter().fold([0.0; 3], |s, &c| add(s, c)), 1.0 / 16.0);
    let mut cov = [[0.0f32; 3]; 3];
    for c in rgb { let d = sub(*c, mean); for i in 0..3 { for j in 0..3 { cov[i][j] += d[i] * d[j]; } } }
    let mut axis = [1.0f32; 3];
    for _ in 0..4 {
        axis = [dot(cov[0], axis), dot(cov[1], axis), dot(cov[2], axis)];
        let l = dot(axis, axis).sqrt() + 1e-12;
        axis = mul(axis, 1.0 / l);
    }
    let ts: Vec<f32> = rgb.iter().map(|&c| dot(sub(c, mean), axis)).collect();
    let (tmin, tmax) = ts.iter().fold((f32::MAX, f32::MIN), |(lo, hi), &t| (lo.min(t), hi.max(t)));
    let (mut c0, mut c1) = (q565(add(mean, mul(axis, tmax))), q565(add(mean, mul(axis, tmin))));
    if c0 < c1 { std::mem::swap(&mut c0, &mut c1); }
    let (a, b) = (d565(c0), d565(c1));
    let pal = [a, b, mul(add(mul(a, 2.0), b), 1.0 / 3.0), mul(add(a, mul(b, 2.0)), 1.0 / 3.0)];
    let mut bits = 0u32;
    if c0 != c1 {
        for (i, c) in rgb.iter().enumerate() {
            let e = |p: usize| { let d = sub(*c, pal[p]); dot(d, d) };
            let idx = (0..4).min_by(|&p, &q| e(p).total_cmp(&e(q))).unwrap_or(0);
            bits |= (idx as u32) << (2 * i);
        }
    }
    let mut out = [0u8; 8];
    out[0..2].copy_from_slice(&c0.to_le_bytes());
    out[2..4].copy_from_slice(&c1.to_le_bytes());
    out[4..8].copy_from_slice(&bits.to_le_bytes());
    out
}
/// BC3 (BC4 alpha + four-colour BC1) of an RGBA8 level whose sides are multiples of 4.
pub fn bc3(rgba: &[u8], width: usize, height: usize) -> Vec<u8> {
    let (bw, bh) = (width.div_ceil(4), height.div_ceil(4));
    let blocks: Vec<[u8; 16]> = (0..bw * bh).into_par_iter().map(|b| {
        let (bx, by) = (b % bw, b / bw);
        let mut rgb = [[0.0f32; 3]; 16];
        let mut alpha = [0.0f32; 16];
        for k in 0..16 {
            let (x, y) = ((bx * 4 + k % 4).min(width - 1), (by * 4 + k / 4).min(height - 1));
            let p = &rgba[(y * width + x) * 4..(y * width + x) * 4 + 4];
            rgb[k] = [p[0] as f32, p[1] as f32, p[2] as f32];
            alpha[k] = p[3] as f32;
        }
        let mut out = [0u8; 16];
        out[..8].copy_from_slice(&bc4_block(&alpha));
        out[8..].copy_from_slice(&bc1_block(&rgb));
        out
    }).collect();
    blocks.concat()
}

// ---------------------------------------------------------------- cache
const MAGIC: &[u8; 8] = b"DJIMP002"; // bump when the bake changes
const EXTENSION: &str = "bc3";
/// Uncompressed RGBA8 atlases of earlier versions, four times the size.
const OLD_EXTENSION: &str = "imp";
const CACHE_MAX_BYTES: u64 = 256 * 1024 * 1024;
/// Of the whole folder: past it the bakes unused for longest go. A map's models and corals take a small part of it.
const DISK_BUDGET: u64 = 512 * 1024 * 1024;

/// Stable FNV-1a over byte slices (independent of per-process hash seeds).
pub fn content_hash<'a>(parts: impl IntoIterator<Item = &'a [u8]>) -> u64 {
    let mut hash = 0xcbf29ce484222325_u64;
    for part in parts {
        for &byte in part { hash = (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3); }
        hash = (hash ^ 0xff).wrapping_mul(0x100000001b3);
    }
    hash
}

/// `DinurdoJK/cache/impostors/<kind>-<key>.bc3` (falls back to %LOCALAPPDATA%\DinurdoJK like the MD3 LOD cache).
pub fn cache_path(kind: &str, key: u64) -> PathBuf {
    let root = jka_assets::pk3::installed_dinurdojk_directory().map(|dir| dir.join("cache")).unwrap_or_else(|| {
        std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("DinurdoJK")
    });
    root.join("impostors").join(format!("{kind}-{key:016x}.{EXTENSION}"))
}

/// A cached bake made with exactly `params`, or None.
pub fn load(path: &std::path::Path, params: &Params) -> Option<Atlas> {
    let file = std::fs::File::open(path).ok()?;
    if file.metadata().ok()?.len() > CACHE_MAX_BYTES { return None; }
    let mut data = Vec::new();
    flate2::read::DeflateDecoder::new(file).take(CACHE_MAX_BYTES).read_to_end(&mut data).ok()?;
    if !data.starts_with(MAGIC) { return None; }
    let mut pos = 8;
    let mut word = || -> Option<u32> { let b = data.get(pos..pos + 4)?; pos += 4; Some(u32::from_le_bytes(b.try_into().ok()?)) };
    for expected in params.words() { if word()? != expected { return None; } }
    let size = params.size();
    let mut corners = Vec::new();
    for _ in 0..params.views * params.views {
        let mut c = [[0.0f32; 3]; 4];
        for v in c.iter_mut().flatten() { *v = f32::from_bits(word()?); }
        corners.push(c);
    }
    let mut outlines = vec![[0.0f32; 4]; corners.len() * outline_stride(params)];
    for v in outlines.iter_mut().flatten() { *v = f32::from_bits(word()?); }
    // BC3: a byte per texel.
    let len: usize = (0..params.mips).map(|m| ((size >> m) as usize).pow(2)).sum();
    let atlases = data.get(pos..)?;
    if atlases.len() != len * 2 { return None; }
    let (albedo, normal) = atlases.split_at(len);
    // `prune` goes by last use.
    if let Ok(file) = std::fs::OpenOptions::new().write(true).open(path) { let _ = file.set_modified(std::time::SystemTime::now()); }
    Some(Atlas { size, mips: params.mips, albedo: albedo.to_vec(), normal: normal.to_vec(), corners, outlines })
}

/// Bakes under keys that no longer come up (a changed model, texture or pack) leave this way too.
fn prune(keep: &std::path::Path) {
    let Some(entries) = keep.parent().and_then(|dir| std::fs::read_dir(dir).ok()) else { return };
    let mut files: Vec<_> = entries.flatten()
        .filter(|entry| match entry.path().extension().and_then(|e| e.to_str()) {
            Some(OLD_EXTENSION) => { let _ = std::fs::remove_file(entry.path()); false }
            extension => extension == Some(EXTENSION),
        })
        .filter_map(|entry| { let file = entry.metadata().ok()?; Some((file.modified().ok()?, file.len(), entry.path())) }).collect();
    let mut bytes: u64 = files.iter().map(|file| file.1).sum();
    if bytes <= DISK_BUDGET { return; }
    files.sort();
    for (_, len, path) in files {
        if bytes <= DISK_BUDGET { break; }
        if path != keep && std::fs::remove_file(&path).is_ok() { bytes -= len; }
    }
}

/// Write through a temporary file, so a crash never leaves a truncated cache behind.
pub fn save(path: &std::path::Path, params: &Params, atlas: &Atlas) {
    let write = || -> std::io::Result<()> {
        if let Some(dir) = path.parent() { std::fs::create_dir_all(dir)?; }
        let tmp = path.with_extension("tmp");
        let mut w = flate2::write::DeflateEncoder::new(std::fs::File::create(&tmp)?, flate2::Compression::default());
        w.write_all(MAGIC)?;
        for v in params.words() { w.write_all(&v.to_le_bytes())?; }
        for v in atlas.corners.iter().flatten().flatten().chain(atlas.outlines.iter().flatten()) { w.write_all(&v.to_bits().to_le_bytes())?; }
        w.write_all(&atlas.albedo)?;
        w.write_all(&atlas.normal)?;
        w.finish()?.sync_all()?;
        std::fs::rename(&tmp, path)
    };
    match write() {
        Ok(()) => prune(path),
        Err(error) => eprintln!("[IMPOSTOR] cache write failed: {}: {error}", path.display()),
    }
}

/// The cached bake for `key`, or a fresh one (then saved).
pub fn cached_or_bake(kind: &str, key: u64, params: &Params, model: impl FnOnce() -> Option<Model>) -> Option<(Atlas, bool)> {
    let layout: Vec<u8> = params.words().iter().flat_map(|w| w.to_le_bytes()).collect();
    let path = cache_path(kind, key ^ content_hash([&layout[..]]));
    if let Some(atlas) = load(&path, params) { return Some((atlas, true)); }
    let atlas = Atlas::new(&bake(&model()?, params), params);
    save(&path, params, &atlas);
    Some((atlas, false))
}
