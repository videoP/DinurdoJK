//! Coral impostor atlases (the reef's last LOD, `fs_impostor` in ocean/reef/reef.wgsl): baked from the coral
//! pack on a worker thread after the reef assets load, through the shared `crate::impostor` bake and its disk
//! cache (one file per variant, keyed by its own mesh and textures: a change to one coral leaves the others). Until they arrive the corals draw
//! their last mesh.
use crate::impostor::{self, Grid, Image, Material, Mesh, Model, Params};
use crate::ocean::reef::CORALS;
use std::sync::{mpsc, Arc};

/// The reef.wgsl impostor layout: IMP_GRID views, hemispherical; the normal/depth atlas is the albedo chain
/// from its second level (IMP_TILE = TILE / 2).
pub(super) const PARAMS: Params = Params { grid: Grid::Hemispherical, views: 8, tile: 64, samples: 4, pad: 1.04, mips: 4 };
pub(super) const NORMAL_MIPS: u32 = PARAMS.mips - 1;

/// Both atlases as BC3 2D arrays, one layer per variant in table order (layer-major, each with its mips).
pub(super) struct Atlases {
    pub albedo: Vec<u8>,
    pub normal: Vec<u8>,
    pub layers: u32,
    /// `impostor::outlines` of every layer in order (the fitted cards, reef.wgsl impOutline).
    pub outlines: Vec<[f32; 4]>,
}

/// Start the bake. `pack`: corals.bin; `albedo` / `normal`: the coral DDS arrays (BC3 sRGB, BC5).
pub(super) fn spawn(pack: Arc<Vec<u8>>, meshes: Vec<(usize, usize, usize)>, albedo: Arc<Vec<u8>>, normal: Arc<Vec<u8>>)
    -> mpsc::Receiver<Result<Atlases, String>> {
    let (tx, rx) = mpsc::channel();
    let spawned = std::thread::Builder::new().name("reef-impostors".into()).spawn(move || {
        let _ = tx.send(run(&pack, &meshes, &albedo, &normal));
    });
    if let Err(error) = spawned { eprintln!("[REEF] impostor worker: {error}"); }
    rx
}

/// Every layer of a DDS array from its second mip down to 4 texels, decoded to RGBA8 (the bake reads at most
/// 256 samples across a coral, so the top level is never needed).
fn layers(bytes: &[u8], repeat: bool) -> Result<Vec<Arc<Image>>, String> {
    let dds = image_dds::ddsfile::Dds::read(std::io::Cursor::new(bytes)).map_err(|e| e.to_string())?;
    let surface = image_dds::Surface::from_dds(&dds).map_err(|e| e.to_string())?;
    (0..surface.layers).map(|layer| {
        let mut levels = Vec::new();
        for mip in 1..surface.mipmaps {
            let (w, h) = ((surface.width >> mip).max(1), (surface.height >> mip).max(1));
            if w < 4 || h < 4 { break; }
            let data = surface.get(layer, 0, mip).ok_or_else(|| format!("layer {layer} mip {mip} missing"))?;
            let one = image_dds::Surface { width: w, height: h, depth: 1, layers: 1, mipmaps: 1, image_format: surface.image_format, data };
            levels.push(Arc::<[u8]>::from(one.decode_rgba8().map_err(|e| e.to_string())?.data));
        }
        if levels.is_empty() { return Err("no mips".into()); }
        Ok(Arc::new(Image { width: (surface.width >> 1).max(1), height: (surface.height >> 1).max(1), levels, repeat }))
    }).collect()
}

/// What the bake can read of each layer of a DDS array (`layers`).
fn layer_hashes(bytes: &[u8]) -> Result<Vec<u64>, String> {
    let dds = image_dds::ddsfile::Dds::read(std::io::Cursor::new(bytes)).map_err(|e| e.to_string())?;
    let surface = image_dds::Surface::from_dds(&dds).map_err(|e| e.to_string())?;
    let layout = format!("{}x{} {} {:?}", surface.width, surface.height, surface.mipmaps, surface.image_format);
    Ok((0..surface.layers).map(|layer| impostor::content_hash(std::iter::once(layout.as_bytes())
        .chain((1..surface.mipmaps).filter_map(|mip| surface.get(layer, 0, mip))))).collect())
}

fn run(pack: &[u8], meshes: &[(usize, usize, usize)], albedo: &[u8], normal: &[u8]) -> Result<Atlases, String> {
    let started = std::time::Instant::now();
    let (albedo_hashes, normal_hashes) = (layer_hashes(albedo)?, layer_hashes(normal)?);
    let mut maps: Option<(Vec<Arc<Image>>, Vec<Arc<Image>>)> = None;
    let mut baked = Vec::new();
    let mut from_cache = 0usize;
    for species in CORALS.iter() {
        for (variant_index, variant) in species.variants.iter().enumerate() {
            let masked = species.surface == 25;
            let missing = || format!("variant {variant_index} of {} is not in the pack", species.name);
            let &(offset, nv, ni) = meshes.get(variant.meshes[0]).ok_or_else(missing)?;
            let float = |i: usize| f32::from_le_bytes(pack[i..i + 4].try_into().unwrap());
            let vertex = |v: usize, k: usize| float(offset + v * 40 + k * 4);
            let layer = vertex(0, 6).round().max(0.0) as usize;
            let indices = &pack[offset + nv * 40..offset + nv * 40 + ni * 4];
            // Position, normal and uv, as the model below.
            let vertices: Vec<u8> = (0..nv).flat_map(|v| [0, 1, 2, 3, 4, 5, 8, 9].map(|k| vertex(v, k).to_le_bytes())).flatten().collect();
            let key = impostor::content_hash([
                &vertices[..], indices, &[u8::from(masked)], &variant.top.to_le_bytes(), &variant.radius.to_le_bytes(),
                &albedo_hashes.get(layer).ok_or_else(missing)?.to_le_bytes(),
                &normal_hashes.get(layer).copied().unwrap_or(0).to_le_bytes(),
            ]);
            let model = || -> Option<Model> {
                if maps.is_none() {
                    match (layers(albedo, true), layers(normal, true)) {
                        (Ok(a), Ok(n)) => maps = Some((a, n)),
                        (Err(error), _) | (_, Err(error)) => { eprintln!("[REEF] impostors: coral maps: {error}"); return None; }
                    }
                }
                let (albedo_layers, normal_layers) = maps.as_ref()?;
                let indices = indices.chunks_exact(4).map(|b| u32::from_le_bytes(b.try_into().unwrap())).collect();
                Some(Model {
                    meshes: vec![Mesh {
                        positions: (0..nv).map(|v| [vertex(v, 0), vertex(v, 1), vertex(v, 2)]).collect(),
                        normals: (0..nv).map(|v| [vertex(v, 3), vertex(v, 4), vertex(v, 5)]).collect(),
                        uvs: (0..nv).map(|v| [vertex(v, 8), vertex(v, 9)]).collect(),
                        indices,
                        material: 0,
                    }],
                    materials: vec![Material {
                        albedo: Arc::clone(albedo_layers.get(layer)?),
                        normal: normal_layers.get(layer).cloned(),
                        alpha_test: masked,
                        two_sided: masked,
                    }],
                    centre: [0.0, variant.top * 0.5, 0.0],
                    radius: variant.radius,
                })
            };
            let (result, cached) = impostor::cached_or_bake("coral", key, &PARAMS, model)
                .ok_or_else(|| format!("variant {} of {} could not be baked", variant_index, species.name))?;
            from_cache += usize::from(cached);
            baked.push(result);
        }
    }
    // BC3, layer-major: albedo levels 0.., normal/depth levels 1.. (half the albedo's resolution).
    let mut atlases = Atlases { albedo: Vec::new(), normal: Vec::new(), layers: baked.len() as u32, outlines: Vec::new() };
    for b in &baked {
        atlases.outlines.extend_from_slice(&b.outlines);
        atlases.albedo.extend_from_slice(&b.albedo);
        atlases.normal.extend_from_slice(&b.normal[(b.size as usize).pow(2)..]);
    }
    eprintln!("[REEF] impostors: {} variants ({from_cache} from cache) in {:.0} ms", baked.len(), started.elapsed().as_secs_f64() * 1000.0);
    Ok(atlases)
}
