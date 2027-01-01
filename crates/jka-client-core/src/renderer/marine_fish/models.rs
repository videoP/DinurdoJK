//! The authored fish for the fishing game, drawn through the skinned model path with the pack's own maps, so a hooked
//! or carried fish gets the same map light, shadows, water and fading as everything else in the scene. The schools use
//! `authored`.
use super::authored::{self, FISH, LODS, Layout, Pack};
use crate::materials::TextureData;
use crate::renderer::{Ghoul2GpuBone, Ghoul2GpuVertex, MeshKey, SourceMaterialParams};
use glam::{Mat3, Quat, Vec3};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// Number of catchable fish in model order.
pub const COUNT: usize = FISH;

pub struct Mesh {
    /// Identifies the mesh to the renderer, which keeps one copy on the GPU.
    pub key: MeshKey,
    /// Both sides: the model pipelines cull back faces and the fins are single sheets.
    pub vertices: Arc<Vec<Ghoul2GpuVertex>>,
    pub indices: Arc<Vec<u32>>,
    /// The foremost vertices, whose middle is the mouth.
    mouth: Vec<u32>,
}
#[derive(Clone, Copy)]
struct Bone { m: Mat3, t: Vec3 }
/// One species, normalised to length 1 with its head towards +Z.
pub struct Model {
    meshes: Vec<Mesh>, joints: usize, bones: Vec<Bone>, frames: usize, seconds: f32,
    pub glow: Option<Arc<TextureData>>,
    /// Middle of what each joint moves, in bind space.
    pivots: Vec<Vec3>,
    pub texture: Arc<TextureData>, pub material: SourceMaterialParams,
}

impl Model {
    /// Level of detail for a fish seen from `ratio` body lengths away; the schools' pixel sizes at about 1440p.
    pub fn lod(ratio: f32) -> usize { if ratio < 4.0 { 0 } else if ratio < 14.0 { 1 } else if ratio < 45.0 { 2 } else { 3 } }
    pub fn mesh(&self, lod: usize) -> &Mesh { &self.meshes[lod] }
    /// The bones `seconds` into the swim loop, and the mouth. `bend` moves the body sideways and up in body lengths,
    /// given how far a point is behind the mouth (0..1); it must leave the mouth itself in place.
    pub fn pose(&self, lod: usize, seconds: f32, bend: impl Fn(f32) -> [f32; 2]) -> (Vec<Ghoul2GpuBone>, Vec3) {
        let at = (seconds / self.seconds).rem_euclid(1.0) * self.frames as f32;
        let first = (at as usize).min(self.frames - 1);
        let blend = at - first as f32;
        let frame = |f: usize| &self.bones[f * self.joints..(f + 1) * self.joints];
        let mut bones: Vec<Bone> = frame(first).iter().zip(frame((first + 1) % self.frames)).map(|(a, b)| Bone {
            m: a.m * (1.0 - blend) + b.m * blend, t: a.t.lerp(b.t, blend) }).collect();
        let mesh = &self.meshes[lod];
        let mouth = mesh.mouth.iter().map(|&i| skin(&bones, &mesh.vertices[i as usize])).sum::<Vec3>() / mesh.mouth.len().max(1) as f32;
        for (bone, &pivot) in bones.iter_mut().zip(&self.pivots) {
            const STEP: f32 = 0.02;
            let from = bone.m * pivot + bone.t;
            let tail = (mouth.z - from.z).clamp(0.0, 1.0);
            let [x, y] = bend(tail);
            let ([ax, ay], [bx, by]) = (bend((tail - STEP).max(0.0)), bend(tail + STEP));
            let run = tail + STEP - (tail - STEP).max(0.0);
            // Turn each joint with the bent body as well as moving it: z runs from the tail to the mouth.
            let turn = Mat3::from_quat(Quat::from_rotation_arc(Vec3::Z, Vec3::new((ax - bx) / run, (ay - by) / run, 1.0).normalize()));
            bone.m = turn * bone.m;
            bone.t = turn * (bone.t - from) + from + Vec3::new(x, y, 0.0);
        }
        (bones.iter().map(|b| {
            let (m, t) = (b.m.transpose(), b.t);
            Ghoul2GpuBone { row0: m.x_axis.extend(t.x).to_array(), row1: m.y_axis.extend(t.y).to_array(), row2: m.z_axis.extend(t.z).to_array() }
        }).collect(), mouth)
    }
    fn build(layout: &Layout, bytes: &[u8], fish: usize, pack: Pack, texture: TextureData, normal: TextureData, glow: Option<TextureData>) -> Result<Self, String> {
        let rig = &layout.fish[fish - pack.first];
        let joints = rig.joints as usize;
        let clip = rig.clips[0];
        let first_matrix = clip.first_matrix;
        let start = layout.matrices.start + first_matrix as usize * authored::MATRIX;
        let bones: Vec<Bone> = bytes[start..start + joints * clip.frames * authored::MATRIX].chunks_exact(authored::MATRIX).map(|b| {
            let r: [f32; 12] = std::array::from_fn(|i| half(u16::from_le_bytes([b[i * 2], b[i * 2 + 1]])));
            Bone { m: Mat3::from_cols(Vec3::new(r[0], r[4], r[8]), Vec3::new(r[1], r[5], r[9]), Vec3::new(r[2], r[6], r[10])), t: Vec3::new(r[3], r[7], r[11]) }
        }).collect();
        let mut meshes = Vec::with_capacity(LODS);
        let mut pivots = vec![(Vec3::ZERO, 0.0_f32); joints];
        for (l, lod) in rig.lods.iter().enumerate() {
            let at = layout.indices.start + lod.first_index as usize * 2;
            let front: Vec<u32> = bytes[at..at + lod.count as usize * 2].chunks_exact(2)
                .map(|b| u32::from(u16::from_le_bytes([b[0], b[1]]))).collect();
            let count = front.iter().max().map_or(0, |&i| i as usize + 1);
            let at = layout.vertices.start + lod.base_vertex as usize * authored::VERTEX;
            let vertices = bytes.get(at..at + count * authored::VERTEX).filter(|_| at + count * authored::VERTEX <= layout.vertices.end)
                .ok_or_else(|| format!("fish {fish}: indices out of range"))?;
            let mut vertices: Vec<Ghoul2GpuVertex> = vertices.chunks_exact(authored::VERTEX).map(|b| {
                let f = |i: usize| f32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
                let s = |i: usize| f32::from(b[i] as i8) / 127.0;
                let u = |i: usize| f32::from(u16::from_le_bytes([b[i], b[i + 1]])) / 65535.0;
                // Heaviest first: the shader turns the normal with the first joint only.
                let mut pull: [(u8, u8); 4] = std::array::from_fn(|i| (b[24 + i], b[20 + i]));
                pull.sort_by_key(|p| std::cmp::Reverse(p.0));
                let total: f32 = pull.iter().map(|p| f32::from(p.0)).sum::<f32>().max(1.0);
                Ghoul2GpuVertex { position: [f(0), f(4), f(8)], normal: [s(12), s(13), s(14)], uv: [u(16), u(18)],
                    bone_indices: pull.map(|p| u32::from(p.1)), weights: pull.map(|p| f32::from(p.0) / total),
                    weight_count: pull.iter().filter(|p| p.0 > 0).count().max(1) as u32,
                    jiggle_region: u32::MAX, jiggle_weight: 0.0, jiggle_slope: 0 }
            }).collect();
            if vertices.iter().any(|v| v.bone_indices[..v.weight_count as usize].iter().any(|&j| j as usize >= joints)) {
                return Err(format!("fish {fish}: joints out of range"));
            }
            for v in &vertices {
                for (&joint, &weight) in v.bone_indices.iter().zip(&v.weights).take(v.weight_count as usize) {
                    let pivot = &mut pivots[joint as usize];
                    *pivot = (pivot.0 + Vec3::from_array(v.position) * weight, pivot.1 + weight);
                }
            }
            let rest = &bones[..joints];
            let posed: Vec<Vec3> = vertices.iter().map(|v| skin(rest, v)).collect();
            let normal = |i: u32| { let v = &vertices[i as usize]; rest[v.bone_indices[0] as usize].m * Vec3::from_array(v.normal) };
            // Some of the pack's fish are mirrored: their triangles face against their normals.
            let facing: f32 = front.chunks_exact(3).map(|t| {
                let [a, b, c] = [t[0], t[1], t[2]].map(|i| posed[i as usize]);
                (b - a).cross(c - a).dot(normal(t[0]) + normal(t[1]) + normal(t[2]))
            }).sum();
            let n = count as u32;
            let (ahead, behind) = if facing >= 0.0 { (0, n) } else { (n, 0) };
            let mut indices: Vec<u32> = front.iter().map(|i| i + ahead).collect();
            indices.extend(front.chunks_exact(3).flat_map(|t| [t[0] + behind, t[2] + behind, t[1] + behind]));
            vertices.extend_from_within(..);
            for back in &mut vertices[count..] { back.normal = back.normal.map(|x| -x); }
            let nose = posed.iter().map(|p| p.z).fold(f32::NEG_INFINITY, f32::max);
            meshes.push(Mesh { key: MeshKey::new(format!("{}#{fish}#lod{l}", pack.meshes)), vertices: Arc::new(vertices), indices: Arc::new(indices),
                mouth: (0..n).filter(|&i| posed[i as usize].z > nose - 0.012).collect() });
        }
        // glTF roughness 0.6, metal 0, as every material of the pack has, in the terms of the renderer's phong: a GGX
        // lobe of that width is N.H^13.4, so R.V^3.4, normalised by (13.4 + 2) / 8. Reflectance rises from 0.04 to 1.
        let material = SourceMaterialParams { normal_map: Some(Arc::new(normal)), phong_boost: 1.92, phong_exponent: 3.4,
            phong_fresnel: [0.32, 0.2, 1.6], rimlight_boost: 0.4, rimlight_exponent: 3.4, half_lambert: false, volume_bump: true, metal_rough: false, pbr: None };
        Ok(Self { meshes, joints, bones, frames: clip.frames, seconds: clip.seconds, glow: glow.map(Arc::new), pivots: pivots.into_iter().map(|(p, w)| p / w.max(1e-6)).collect(), texture: Arc::new(texture), material })
    }
}
fn skin(bones: &[Bone], v: &Ghoul2GpuVertex) -> Vec3 {
    let p = Vec3::from_array(v.position);
    v.bone_indices.iter().zip(&v.weights).take(v.weight_count as usize).map(|(&j, &w)| { let b = &bones[j as usize]; (b.m * p + b.t) * w }).sum()
}
pub(super) fn half(v: u16) -> f32 {
    let sign = if v >> 15 != 0 { -1.0 } else { 1.0 };
    let (exponent, fraction) = (i32::from(v >> 10 & 31), f32::from(v & 1023) / 1024.0);
    sign * if exponent == 0 { fraction * 2.0_f32.powi(-14) } else { (1.0 + fraction) * 2.0_f32.powi(exponent - 15) }
}

#[derive(Clone, Default)]
enum Slot { #[default] Idle, Loading, Ready(Arc<Model>), Missing }
struct Loader { slots: [Slot; FISH], queue: Vec<usize>, running: bool }
static LOADER: Mutex<Loader> = Mutex::new(Loader { slots: [const { Slot::Idle }; FISH], queue: Vec::new(), running: false });

/// Whether `get` has this fish. Does not ask for it.
pub fn ready(fish: usize) -> bool {
    matches!(LOADER.lock().unwrap_or_else(|e| e.into_inner()).slots.get(fish), Some(Slot::Ready(_)))
}
/// The fish, or None while a worker reads it (a few tenths of a second, once per species) or if its files are missing.
/// Only species that were asked for stay in memory, about 8 MB each.
pub fn get(base: &Path, game: Option<&Path>, fish: usize) -> Option<Arc<Model>> {
    let mut loader = LOADER.lock().unwrap_or_else(|e| e.into_inner());
    match loader.slots.get(fish)? {
        Slot::Ready(model) => return Some(Arc::clone(model)),
        Slot::Loading | Slot::Missing => return None,
        Slot::Idle => {}
    }
    loader.slots[fish] = Slot::Loading;
    loader.queue.push(fish);
    if !loader.running {
        let (base, game) = (base.to_path_buf(), game.map(Path::to_path_buf));
        loader.running = std::thread::Builder::new().name("fishing-fish".into()).spawn(move || work(base, game)).is_ok();
        if !loader.running { loader.queue.clear(); loader.slots[fish] = Slot::Missing; }
    }
    None
}
fn work(base: PathBuf, game: Option<PathBuf>) {
    loop {
        let wanted = {
            let mut loader = LOADER.lock().unwrap_or_else(|e| e.into_inner());
            if loader.queue.is_empty() { loader.running = false; return; }
            // A failed add-on must not discard requests for the existing pack.
            let group=authored::pack_index(loader.queue[0]);
            let mut batch=Vec::new();
            loader.queue.retain(|&id| {
                if authored::pack_index(id)==group {batch.push(id);false} else {true}
            });
            batch
        };
        let models = read(&base, game.as_deref(), &wanted);
        if let Err(error) = &models { eprintln!("Fishing fish: {error}; not drawn"); }
        let mut models = models.unwrap_or_default().into_iter();
        let mut loader = LOADER.lock().unwrap_or_else(|e| e.into_inner());
        for fish in wanted { loader.slots[fish] = models.next().map_or(Slot::Missing, |m| Slot::Ready(Arc::new(m))); }
    }
}
fn read(base: &Path, game: Option<&Path>, wanted: &[usize]) -> Result<Vec<Model>, String> {
    let mut assets = crate::renderer::AssetSearchPath::open_game(base, game).map_err(|e| e.to_string())?;
    let mut file = |qpath: &str| authored::read(&mut assets, qpath);
    let pack=authored::PACKS[authored::pack_index(wanted[0])];
    let meshes = file(pack.meshes)?;
    let layout = Layout::parse(&meshes,pack).map_err(|e| format!("{}: {e}", pack.meshes))?;
    // One species' layer of a map, with its mips.
    let mut decode = |path:&str, format:image_dds::ImageFormat, srgb:bool| {
        let bytes = file(path)?;
        let dds = image_dds::ddsfile::Dds::read(std::io::Cursor::new(&bytes)).map_err(|e| format!("{path}: {e}"))?;
        let maps = image_dds::Surface::from_dds(&dds).map_err(|e| format!("{path}: {e}"))?;
        if maps.image_format != format || maps.layers as usize != layout.fish.len() { return Err(format!("{path}: unexpected layout")); }
        wanted.iter().map(|&fish| {
            let layer = (fish-pack.first) as u32;
            let mut image = maps.decode_layers_mipmaps_rgba8(layer..layer + 1, 0..maps.mipmaps).map_err(|e| format!("{path}: {e}"))?;
            if format == authored::NORMAL.1 { image.data.chunks_exact_mut(4).for_each(unpack_normal); }
            Ok(TextureData { label: format!("{path}#{fish}"), source: None, width: image.width, height: image.height,
                rgba: image.data.into(), rgba16f: None, mip_level_count: image.mipmaps, clamp: true, srgb })
        }).collect::<Result<Vec<_>, String>>()
    };
    let colours = decode(pack.color,authored::ALBEDO.1,true)?;
    let normals = decode(pack.normal,authored::NORMAL.1,false)?;
    let mut glow = match pack.glow {
        Some(path)=>decode(path,image_dds::ImageFormat::BC3RgbaUnorm,false)?,
        None=>Vec::new(),
    }.into_iter();
    wanted.iter().zip(colours.into_iter().zip(normals)).map(|(&fish, (colour, normal))| {
        let light=glow.next().filter(|map|map.rgba.chunks_exact(4).any(|p|p[..3]!=[0,0,0]));
        Model::build(&layout, &meshes, fish, pack, colour, normal,light)
    }).collect()
}
/// Restores z of a two-channel normal and sets the shine mask in alpha. `source_tangent_normal` of the model shaders
/// builds its tangent frame with both axes reversed (screen y runs down) and wants +Y down the texture; the pack has
/// glTF's +Y up, so only x is mirrored here. Mirror it no longer if that function is ever corrected, but flip y then.
fn unpack_normal(texel: &mut [u8]) {
    let [x, y] = [texel[0], texel[1]].map(|v| f32::from(v) / 127.5 - 1.0);
    let z = (1.0 - x * x - y * y).max(0.0).sqrt();
    texel[0] = 255 - texel[0];
    texel[2] = ((z + 1.0) * 127.5).round() as u8;
    texel[3] = 255;
}

#[cfg(test)]
mod tests {
    #[test]
    fn half_floats() {
        for (bits, value) in [(0, 0.0), (0x3c00, 1.0), (0xc000, -2.0), (0x3555, 0.333_251_95), (1, 5.960_464_5e-8)] { assert_eq!(super::half(bits), value); }
    }
    #[test]
    fn normals_are_unpacked_for_the_model_shader() {
        let mut texel = [255, 128, 0, 0];
        super::unpack_normal(&mut texel);
        assert_eq!(texel, [0, 128, 128, 255]);
    }
}
