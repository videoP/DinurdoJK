//! misc_model_static billboards: past the props' last MD3 LOD a placement is drawn as one textured quad, the
//! nearest view of its model's impostor bake (`crate::impostor`, spherical grid, baked on a worker and kept in
//! `DinurdoJK/cache/impostors/`). The quad goes through the ordinary dynamic model path as an alpha-tested
//! surface, so entity lighting, fog, wetness and the static draw merging apply as to the meshes. That is the
//! fallback: where the renderer has its instanced impostor pass (renderer/models/static_impostors.rs, boimp's
//! three-view blend with depth-corrected coordinates), placements go there as `StaticImpostorInstance`s instead.
//!
//! Only the base stage of each surface is baked; a model qualifies when every base stage is opaque or
//! alpha-tested and none glows (an additive, blended or glowing layer would vanish or freeze on the
//! billboard). Overlay stages (environment shine and the like) are not baked. The quad lies in the plane of the
//! chosen view, transformed with the placement, so it keeps the prop's rotation and non-uniform scale; its
//! corners carry that view's mean quadrant normals for the per-vertex entity lighting. In the quad fallback a
//! view change is a hard swap.
use crate::impostor::{self, Grid, Image, Material, Mesh, Model, Params};
use crate::materials::TextureData;
use crate::renderer::{DynamicModelAlphaMode, DynamicModelSurface, DynamicModelVertex, StaticImpostorAtlas, StaticImpostorInstance};
use crate::scene;
use std::sync::{mpsc, Arc};

pub(super) const PARAMS: Params = Params { grid: Grid::Spherical, views: 16, tile: 32, samples: 4, pad: 1.04, mips: 4 };
/// Below this many base triangles a model keeps its last mesh: the billboard would cost about as much.
pub(super) const MIN_TRIANGLES: usize = 64;
/// A placement turns into its billboard where `projected radius * r_lodscale` falls to this: half the projected
/// size at which TaystJK's R_ComputeLOD picks the last of three MD3 LODs. r_lodbias does not move it.
pub(super) const PROJECTED: f32 = 1.0 / 6.0;

/// One model's bake, ready to draw. Model space is renderer space (Y up), as the baked surfaces.
pub(super) struct Billboard {
    pub texture: Arc<TextureData>,
    /// The albedo and the normal + depth atlas as BC3, for the renderer's impostor pass.
    pub atlas: Arc<StaticImpostorAtlas>,
    /// Per view: the mean model-space normal of its quadrants (top-left, top-right, bottom-left, bottom-right).
    pub corners: Vec<[[f32; 3]; 4]>,
    pub centre: [f32; 3],
    pub radius: f32,
}

/// A model's base-stage surfaces at the identity placement (renderer space).
pub(super) struct Job {
    pub key: String,
    pub surfaces: Vec<(Arc<Vec<DynamicModelVertex>>, Arc<Vec<u32>>, Arc<TextureData>, bool)>,
}

pub(super) struct Worker {
    tx: mpsc::Sender<Job>,
    rx: mpsc::Receiver<(String, Option<Arc<Billboard>>)>,
}
impl Worker {
    pub fn new() -> Self {
        let (tx, jobs) = mpsc::channel::<Job>();
        let (results, rx) = mpsc::channel();
        // One serial worker; each bake fans out over rayon.
        let _ = std::thread::Builder::new().name("md3-impostors".into()).spawn(move || {
            while let Ok(job) = jobs.recv() {
                let started = std::time::Instant::now();
                let baked = run(&job);
                devprintln!(1, "MD3 IMPOSTOR {}: {} in {:.0} ms", job.key,
                    match &baked { Some((_, true)) => "cache", Some((_, false)) => "baked", None => "failed" },
                    started.elapsed().as_secs_f64() * 1000.0);
                if results.send((job.key, baked.map(|(b, _)| b))).is_err() { break; }
            }
        });
        Self { tx, rx }
    }
    pub fn queue(&self, job: Job) -> bool { self.tx.send(job).is_ok() }
    pub fn pop(&self) -> Option<(String, Option<Arc<Billboard>>)> { self.rx.try_recv().ok() }
}

/// The base stages of `surfaces` (stage index 0 in `layers`) as a bake job, or None when the model does not
/// qualify (see the module notes).
pub(super) fn job(key: &str, surfaces: &[DynamicModelSurface], layers: &[u8]) -> Option<Job> {
    let mut out = Vec::new();
    let mut triangles = 0usize;
    for (surface, &layer) in surfaces.iter().zip(layers.iter().chain(std::iter::repeat(&0))) {
        // Extra stage draws (glow layers included) are not baked: a billboarded model keeps drawing its glow
        // layers as mesh (entity_presenter). A base surface that is itself glow cannot be baked.
        if layer != 0 { continue; }
        if surface.authored_glow { return None; }
        let masked = match surface.alpha_mode {
            DynamicModelAlphaMode::Opaque => false,
            DynamicModelAlphaMode::Mask => true,
            _ => return None,
        };
        let texture = surface.texture.as_ref()?;
        triangles += surface.indices.len() / 3;
        out.push((Arc::clone(&surface.vertices), Arc::clone(&surface.indices), Arc::clone(texture), masked));
    }
    (triangles >= MIN_TRIANGLES).then(|| Job { key: key.to_owned(), surfaces: out })
}

fn image(texture: &TextureData) -> Image {
    let mut levels = Vec::new();
    let mut offset = 0usize;
    for m in 0..texture.mip_level_count.max(1) {
        let len = ((texture.width >> m).max(1) * (texture.height >> m).max(1) * 4) as usize;
        let Some(level) = texture.rgba.get(offset..offset + len) else { break };
        levels.push(Arc::<[u8]>::from(level));
        offset += len;
    }
    Image { width: texture.width, height: texture.height, levels, repeat: !texture.clamp }
}

fn run(job: &Job) -> Option<(Arc<Billboard>, bool)> {
    // Bounds of what is baked: centre of the box, radius over the vertices.
    let points = job.surfaces.iter().flat_map(|(v, ..)| v.iter().map(|v| v.position));
    let (lo, hi) = points.fold(([f32::MAX; 3], [f32::MIN; 3]), |(lo, hi), p| {
        (std::array::from_fn(|i| lo[i].min(p[i])), std::array::from_fn(|i| hi[i].max(p[i])))
    });
    if lo[0] > hi[0] { return None; }
    let centre: [f32; 3] = std::array::from_fn(|i| (lo[i] + hi[i]) * 0.5);
    let radius = job.surfaces.iter().flat_map(|(v, ..)| v.iter())
        .map(|v| (0..3).map(|i| (v.position[i] - centre[i]).powi(2)).sum::<f32>().sqrt())
        .fold(0.0f32, f32::max);
    if radius <= 0.0 { return None; }
    // Only what the bake reads: with a texture's name or a vertex's other fields in the key, the same picture was
    // saved again whenever one of those changed.
    let inputs: Vec<(Vec<f32>, [u32; 5])> = job.surfaces.iter().map(|(vertices, _, texture, masked)| (
        vertices.iter().flat_map(|v| v.position.into_iter().chain(v.normal).chain(v.uv)).collect(),
        [texture.width, texture.height, texture.mip_level_count.max(1), u32::from(texture.clamp), u32::from(*masked)],
    )).collect();
    let key = impostor::content_hash(job.surfaces.iter().zip(&inputs).flat_map(|((_, indices, texture, _), (vertices, layout))| [
        bytemuck::cast_slice(vertices.as_slice()), bytemuck::cast_slice(indices.as_slice()),
        texture.rgba.as_slice(), bytemuck::cast_slice(layout),
    ]));
    let model = || {
        let mut materials: Vec<(usize, Material)> = Vec::new();
        let meshes = job.surfaces.iter().map(|(vertices, indices, texture, masked)| {
            let id = Arc::as_ptr(texture) as usize ^ usize::from(*masked);
            let material = materials.iter().position(|(k, _)| *k == id).unwrap_or_else(|| {
                materials.push((id, Material { albedo: Arc::new(image(texture)), normal: None, alpha_test: *masked, two_sided: *masked }));
                materials.len() - 1
            });
            Mesh {
                positions: vertices.iter().map(|v| v.position).collect(),
                normals: vertices.iter().map(|v| v.normal).collect(),
                uvs: vertices.iter().map(|v| v.uv).collect(),
                indices: indices.to_vec(),
                material,
            }
        }).collect();
        Some(Model { meshes, materials: materials.into_iter().map(|(_, m)| m).collect(), centre, radius })
    };
    let (baked, cached) = impostor::cached_or_bake("md3", key, &PARAMS, model)?;
    let rgba = baked.albedo_rgba()?;
    let texture = TextureData {
        label: format!("impostor:{}:{key:016x}", job.key),
        source: None,
        width: baked.size,
        height: baked.size,
        rgba: rgba.into(),
        rgba16f: None,
        mip_level_count: PARAMS.mips,
        clamp: true,
        srgb: true,
    };
    let texture = Arc::new(texture);
    let atlas = Arc::new(StaticImpostorAtlas { key, size: baked.size, mips: baked.mips, albedo: baked.albedo.into(),
        normal: baked.normal.into(), outline: baked.outlines.into() });
    Some((Arc::new(Billboard { texture, atlas, corners: baked.corners, centre, radius }), cached))
}

/// One placement for the renderer's impostor pass (`atlas` index filled in by the caller): the bake centre and
/// the model-to-world columns, both renderer space, from the JKA `origin` and `axis` rows (scaled).
pub(super) fn instance(billboard: &Billboard, origin: [f32; 3], axis: [[f32; 3]; 3], template: &DynamicModelSurface) -> StaticImpostorInstance {
    let to_world_dir = |d: [f32; 3]| {
        let m = scene::jka_position(d);
        scene::render_position(std::array::from_fn(|i| (0..3).map(|j| axis[j][i] * m[j]).sum::<f32>()))
    };
    let c = to_world_dir(billboard.centre);
    let o = scene::render_position(origin);
    StaticImpostorInstance {
        atlas: 0,
        centre: [c[0] + o[0], c[1] + o[1], c[2] + o[2]],
        radius: billboard.radius,
        axes: [to_world_dir([1.0, 0.0, 0.0]), to_world_dir([0.0, 1.0, 0.0]), to_world_dir([0.0, 0.0, 1.0])],
        lighting_origin: template.lighting_origin.unwrap_or(origin),
        authored_lighting: template.authored_lighting,
    }
}

/// The view tile (`gy * views + gx`) of `billboard` placed at JKA `origin` with `axis` rows (scaled by the
/// placement scale) as seen from renderer-space `eye`.
pub(super) fn tile(billboard: &Billboard, origin: [f32; 3], axis: [[f32; 3]; 3], eye: [f32; 3]) -> u32 {
    let m = scene::jka_position(billboard.centre);
    let o = scene::render_position(std::array::from_fn(|i| origin[i] + (0..3).map(|j| axis[j][i] * m[j]).sum::<f32>()));
    // The eye in model space: invert the axis rows (orthogonal, scaled).
    let d = scene::jka_position([eye[0] - o[0], eye[1] - o[1], eye[2] - o[2]]);
    let model_dir = scene::render_position(std::array::from_fn(|j| {
        let len2 = axis[j].iter().map(|c| c * c).sum::<f32>().max(1e-12);
        (0..3).map(|i| axis[j][i] * d[i]).sum::<f32>() / len2
    }));
    let (gx, gy) = impostor::nearest_view(&PARAMS, model_dir);
    gy * PARAMS.views + gx
}

/// The billboard of one placement (JKA `origin`, `axis` rows scaled by the placement scale) showing view `tile`
/// (see `tile`). Two-sided; `template` supplies the lighting origin and flags of the prop's surfaces. The quad
/// depends on the tile only, so a caller keeps it while the tile holds (its vertex Arc then stays the same and
/// the renderer's MD3 stream cache reuses the lit vertices).
pub(super) fn surface(billboard: &Billboard, origin: [f32; 3], axis: [[f32; 3]; 3], tile: u32,
    template: &DynamicModelSurface) -> DynamicModelSurface {
    // Model (renderer) -> world (renderer): through JKA, where the placement axis lives.
    let to_world_dir = |d: [f32; 3]| {
        let m = scene::jka_position(d);
        scene::render_position(std::array::from_fn(|i| (0..3).map(|j| axis[j][i] * m[j]).sum::<f32>()))
    };
    let to_world = |p: [f32; 3]| {
        let w = to_world_dir(p);
        let o = scene::render_position(origin);
        [w[0] + o[0], w[1] + o[1], w[2] + o[2]]
    };
    // Normals take the inverse transpose: the axis rows over their squared lengths.
    let to_world_normal = |n: [f32; 3]| {
        let m = scene::jka_position(n);
        let w: [f32; 3] = std::array::from_fn(|i| (0..3).map(|j| {
            let len2 = axis[j].iter().map(|c| c * c).sum::<f32>().max(1e-12);
            axis[j][i] * m[j] / len2
        }).sum::<f32>());
        let l = w.iter().map(|c| c * c).sum::<f32>().sqrt().max(1e-12);
        scene::render_position(w.map(|c| c / l))
    };
    let (gx, gy) = (tile % PARAMS.views, tile / PARAMS.views);
    let (_, right, down) = impostor::view_basis(&PARAMS, gx, gy);
    let quadrants = billboard.corners.get(tile as usize).copied().unwrap_or([[0.0, 1.0, 0.0]; 4]);
    let r = billboard.radius * PARAMS.pad;
    // Half a texel in from the tile border so filtering stays inside the view.
    let inset = 0.5 / PARAMS.tile as f32;
    let views = PARAMS.views as f32;
    let corner = |a: f32, b: f32, normal: [f32; 3]| {
        let offset: [f32; 3] = std::array::from_fn(|i| right[i] * (a - 0.5) * 2.0 * r + down[i] * (b - 0.5) * 2.0 * r);
        let model = [billboard.centre[0] + offset[0], billboard.centre[1] + offset[1], billboard.centre[2] + offset[2]];
        DynamicModelVertex {
            position: to_world(model),
            normal: to_world_normal(normal),
            uv: [(gx as f32 + a) / views, (gy as f32 + b) / views],
            color: [1.0; 4],
            depth_hack: 0.0,
            water_wetness: 0.0,
            foliage_wind: 0.0,
        }
    };
    let (lo, hi) = (inset, 1.0 - inset);
    let vertices = vec![corner(lo, lo, quadrants[0]), corner(hi, lo, quadrants[1]), corner(lo, hi, quadrants[2]), corner(hi, hi, quadrants[3])];
    DynamicModelSurface {
        min_light: false,
        geometry_source: crate::renderer::ModelGeometrySource::Md3,
        authored_lighting: template.authored_lighting,
        material_trace: None,
        entity_num: template.entity_num,
        wireframe_class: template.wireframe_class,
        raster_visible: true,
        portal_only: false,
        vertices: Arc::new(vertices),
        indices: Arc::new(vec![0, 1, 2, 2, 1, 3, 0, 2, 1, 2, 3, 1]),
        lighting_origin: template.lighting_origin,
        rt_rigid: None,
        ao_glm: None,
        rt_skinned_key: None,
        ghoul2_gpu: None,
        fx_gpu_sprites: None,
        cloth_gpu: None,
        authored_glow: false,
        texture: Some(Arc::clone(&billboard.texture)),
        alpha_mode: DynamicModelAlphaMode::Mask,
    }
}
