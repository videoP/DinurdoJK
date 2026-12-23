//! Vegetation.
use crate::scene::{
    bsp_fog_params, materials, pvs_signature, render_position, Arc, BTreeMap, BTreeSet, Bsp,
    GrassInstance, GrassPatch, GrassPatchKey, GrassWorkerPatchKey, HashMap, Instant, MapJobPool, Shader,
    StageFingerprint, StageTexture, SurfaceMaterial, Task, TextureData, Textures, Vec3,
    GRASS_FULL_DENSITY_SPACING, GRASS_MAX_BLADES_PER_TRIANGLE, GRASS_MAX_SPACING,
    GRASS_MIN_SPACING, GRASS_PATCH_SIZE, GRASS_REFERENCE_SPRITE_DENSITY, LIGHTMAP_BY_VERTEX,
};
use crate::{grass::GrassPopulation, map_jobs::JobHandle};

pub(in crate::scene) fn grass_hash(mut value: u32) -> u32 {
    value ^= value >> 16;
    value = value.wrapping_mul(0x7feb_352d);
    value ^= value >> 15;
    value = value.wrapping_mul(0x846c_a68b);
    value ^ (value >> 16)
}

pub(in crate::scene) fn grass_random(seed: u32, salt: u32) -> f32 {
    let value = grass_hash(seed ^ salt);
    (value as f32) / (u32::MAX as f32)
}

pub(in crate::scene) fn srgb_u8_to_linear(value: u8) -> f32 {
    let value = f32::from(value) / 255.0;
    if value <= 0.04045 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

#[inline]
fn bilinear_rgb(a: [f32; 3], b: [f32; 3], c: [f32; 3], d: [f32; 3], tx: f32, ty: f32) -> [f32; 3] {
    let mut out = [0.0; 3];
    for channel in 0..3 {
        let top = a[channel] + (b[channel] - a[channel]) * tx;
        let bottom = c[channel] + (d[channel] - c[channel]) * tx;
        out[channel] = top + (bottom - top) * ty;
    }
    out
}

pub(in crate::scene) fn sample_rgba_srgb_bilinear(
    rgba: &[u8],
    width: u32,
    height: u32,
    uv: [f32; 2],
) -> [f32; 3] {
    if width == 0 || height == 0 || rgba.len() < width as usize * height as usize * 4 {
        return [1.0; 3];
    }
    let x = uv[0].clamp(0.0, 1.0) * (width.saturating_sub(1)) as f32;
    let y = uv[1].clamp(0.0, 1.0) * (height.saturating_sub(1)) as f32;
    let x0 = x.floor() as usize;
    let y0 = y.floor() as usize;
    let x1 = (x0 + 1).min(width as usize - 1);
    let y1 = (y0 + 1).min(height as usize - 1);
    let tx = x - x0 as f32;
    let ty = y - y0 as f32;
    let sample = |sx: usize, sy: usize| {
        let offset = (sy * width as usize + sx) * 4;
        [
            srgb_u8_to_linear(rgba[offset]),
            srgb_u8_to_linear(rgba[offset + 1]),
            srgb_u8_to_linear(rgba[offset + 2]),
        ]
    };
    bilinear_rgb(sample(x0, y0), sample(x1, y0), sample(x0, y1), sample(x1, y1), tx, ty)
}

pub(in crate::scene) fn sample_embedded_lightmap_bilinear(
    bytes: &[u8],
    page: usize,
    uv: [f32; 2],
) -> Option<[f32; 3]> {
    const PAGE: usize = 128;
    const BYTES_PER_PAGE: usize = PAGE * PAGE * 3;
    let page_start = page.checked_mul(BYTES_PER_PAGE)?;
    let data = bytes.get(page_start..page_start + BYTES_PER_PAGE)?;
    let x = uv[0].clamp(0.0, 1.0) * (PAGE - 1) as f32;
    let y = uv[1].clamp(0.0, 1.0) * (PAGE - 1) as f32;
    let x0 = x.floor() as usize;
    let y0 = y.floor() as usize;
    let x1 = (x0 + 1).min(PAGE - 1);
    let y1 = (y0 + 1).min(PAGE - 1);
    let tx = x - x0 as f32;
    let ty = y - y0 as f32;
    let sample = |sx: usize, sy: usize| {
        let offset = (sy * PAGE + sx) * 3;
        [
            srgb_u8_to_linear(data[offset]),
            srgb_u8_to_linear(data[offset + 1]),
            srgb_u8_to_linear(data[offset + 2]),
        ]
    };
    let out = bilinear_rgb(sample(x0, y0), sample(x1, y0), sample(x0, y1), sample(x1, y1), tx, ty);
    Some(out)
}

pub(in crate::scene) fn grass_ground_albedo_tint(
    material: &SurfaceMaterial,
    textures: &Textures,
) -> [u8; 4] {
    // Analyze the opaque/base image once while preparing the map. Hardware sRGB
    // sampling yields linear values in the world shader, so average in linear space
    // here too. Limit the work to ~4k texels regardless of source resolution.
    let stage = material
        .stages
        .iter()
        .find(|stage| stage.blend.is_none() && matches!(stage.texture, StageTexture::Image(_)))
        .or_else(|| {
            material
                .stages
                .iter()
                .find(|stage| matches!(stage.texture, StageTexture::Image(_)))
        });
    let Some(stage) = stage else {
        return [0, 0, 0, 0];
    };
    let StageTexture::Image(index) = stage.texture else {
        return [0, 0, 0, 0];
    };
    let Some(image) = textures.images.get(index) else {
        return [0, 0, 0, 0];
    };
    let pixel_count = (image.width as usize).saturating_mul(image.height as usize);
    let base_bytes = pixel_count.saturating_mul(4).min(image.rgba.len());
    if pixel_count == 0 || base_bytes < 4 {
        return [0, 0, 0, 0];
    }
    let stride = ((pixel_count as f64 / 4096.0).sqrt().ceil() as usize).max(1);
    let mut sum = [0.0_f64; 3];
    let mut samples = 0_u64;
    for y in (0..image.height as usize).step_by(stride) {
        for x in (0..image.width as usize).step_by(stride) {
            let offset = (y * image.width as usize + x) * 4;
            if offset + 3 >= base_bytes || image.rgba[offset + 3] < 16 {
                continue;
            }
            for channel in 0..3 {
                let raw = image.rgba[offset + channel];
                let value = if image.srgb {
                    srgb_u8_to_linear(raw)
                } else {
                    f32::from(raw) / 255.0
                };
                sum[channel] += f64::from(value * stage.color[channel]);
            }
            samples += 1;
        }
    }
    if samples == 0 {
        return [0, 0, 0, 0];
    }
    let inv = 1.0 / samples as f64;
    [
        ((sum[0] * inv).clamp(0.0, 1.0) * 255.0 + 0.5) as u8,
        ((sum[1] * inv).clamp(0.0, 1.0) * 255.0 + 0.5) as u8,
        ((sum[2] * inv).clamp(0.0, 1.0) * 255.0 + 0.5) as u8,
        255,
    ]
}

#[derive(Debug, Clone, Copy)]
pub struct SurfaceSpriteEffectTriangle {
    /// Original JKA coordinates are retained because Raven seeds/distributes
    /// effect sprites from the triangle's authored X/Y/Z values.
    pub positions_jka: [[f32; 3]; 3],
    pub normal_z: [f32; 3],
    /// OpenJK's effect path uses the blue byte of the active vertex-color style
    /// as its scalar baked-light value.
    pub light: [u8; 3],
}

#[derive(Debug, Clone)]
pub struct SurfaceSpriteEffectEmitter {
    pub texture: usize,
    pub clamp: bool,
    pub blend: Option<materials::BlendFunc>,
    pub sprite: jka_assets::shader::SurfaceSprite,
    pub alpha_cutoff: f32,
    pub depth_write: bool,
    pub godot_candidate: bool,
    pub triangles: Vec<SurfaceSpriteEffectTriangle>,
    /// Same camera-cluster visibility signature used by ordinary BSP batches.
    pub pvs_signature: Vec<u64>,
}

pub(in crate::scene) fn collect_surface_sprite_effect_emitters(
    bsp: &Bsp,
    mesh: &jka_assets::bsp::Mesh,
    surface_materials: &[SurfaceMaterial],
) -> Vec<SurfaceSpriteEffectEmitter> {
    let mut emitters = Vec::new();
    for batch in &mesh.batches {
        let Some(material) = surface_materials.get(batch.shader) else {
            continue;
        };
        if material.hidden || material.surface_sprite_effects.is_empty() {
            continue;
        }
        let Some(surface) = bsp.surfaces.get(batch.surface) else {
            continue;
        };
        let lightmap_slot =
            (0..4).find(|&i| batch.lightmaps[i] >= 0 && batch.lightmap_styles[i] < 254);
        let vertex_lit_slot = (0..4)
            .find(|&i| batch.lightmaps[i] == LIGHTMAP_BY_VERTEX && surface.vertex_styles[i] < 254);
        let color_slot = vertex_lit_slot
            .or(lightmap_slot)
            .or_else(|| (0..4).find(|&i| surface.vertex_styles[i] < 254))
            .unwrap_or(0);
        let pvs_signature = bsp
            .visibility
            .as_ref()
            .map(|vis| pvs_signature(vis, &vis.surface_clusters[batch.surface]))
            .unwrap_or_default();
        let mut triangles = Vec::new();
        for triangle in mesh.indices[batch.indices.clone()].as_chunks::<3>().0 {
            // Keep original JKA index order here. Render geometry reverses the
            // winding when converting coordinate handedness, but Raven's random
            // interval uses v1.x + v2.y + v3.z and therefore depends on order.
            let source = triangle.map(|index| mesh.vertices[index as usize]);
            triangles.push(SurfaceSpriteEffectTriangle {
                positions_jka: source.map(|vertex| vertex.position),
                normal_z: source.map(|vertex| vertex.normal[2]),
                light: source.map(|vertex| vertex.color[color_slot][2]),
            });
        }
        if triangles.is_empty() {
            continue;
        }
        for effect in &material.surface_sprite_effects {
            emitters.push(SurfaceSpriteEffectEmitter {
                texture: effect.texture,
                clamp: effect.clamp,
                blend: effect.blend,
                sprite: effect.sprite,
                alpha_cutoff: effect.alpha_cutoff,
                depth_write: effect.depth_write,
                godot_candidate: effect.godot_candidate,
                triangles: triangles.clone(),
                pvs_signature: pvs_signature.clone(),
            });
        }
    }
    emitters
}

#[derive(Clone)]
pub(in crate::scene) struct GrassExternalLightmap {
    pub(in crate::scene) width: u32,
    pub(in crate::scene) height: u32,
    pub(in crate::scene) rgba: Arc<[u8]>,
}

#[derive(Clone)]
pub(in crate::scene) struct GrassLightmapSources {
    pub(in crate::scene) embedded: Arc<[u8]>,
    pub(in crate::scene) external: Arc<BTreeMap<usize, GrassExternalLightmap>>,
}

#[derive(Clone)]
pub(in crate::scene) struct GrassEmitterTriangle {
    pub(in crate::scene) tuft: crate::materials::GrassTuftMaterial,
    pub(in crate::scene) positions: [[f32; 3]; 3],
    pub(in crate::scene) colors: [[u8; 4]; 3],
    pub(in crate::scene) lightmap_uv: Option<[[f32; 2]; 3]>,
    pub(in crate::scene) lightmap_page: Option<usize>,
    pub(in crate::scene) relight: Option<(u32, [[f32; 2]; 3])>,
    pub(in crate::scene) signature_id: u32,
    pub(in crate::scene) triangle_seed: u32,
    pub(in crate::scene) tuft_surface_seed: u32,
    pub(in crate::scene) height: f32,
    pub(in crate::scene) density: f32,
    pub(in crate::scene) ground_tint_rgba: [u8; 4],
    pub(in crate::scene) fog_slot: u8,
    /// Plants the Fluid Ninja clumps: one stage (the tallest) per surface, as their
    /// world grid is shared by all of them.
    pub(in crate::scene) clumps: bool,
}

/// Build a compact table only for local brush fogs that grass can actually inherit
/// from a BSP source surface. Global fog remains on the existing whole-scene path.
/// A u8 slot keeps the 24-byte GPU draw record unchanged.
pub(in crate::scene) fn grass_local_fog_slots(
    bsp: &Bsp,
    library: &BTreeMap<String, Shader>,
    global_fog_num: Option<i32>,
) -> (BTreeMap<i32, u8>, Vec<[f32; 4]>) {
    let mut slots = BTreeMap::new();
    let mut fogs = vec![[0.0; 4]]; // slot 0 = no local fog
    for fog_index in 0..bsp.fogs.len() {
        let Ok(fog_num) = i32::try_from(fog_index) else {
            break;
        };
        if global_fog_num == Some(fog_num) {
            continue;
        }
        let params = bsp_fog_params(bsp, library, fog_num);
        if params[3] <= 0.0 {
            continue;
        }
        let Ok(slot) = u8::try_from(fogs.len()) else {
            // 255 local fog slots plus slot 0 is far beyond normal JKA maps.
            break;
        };
        slots.insert(fog_num, slot);
        fogs.push(params);
    }
    (slots, fogs)
}

pub(in crate::scene) fn collect_grass_emitters(
    bsp: &Bsp,
    mesh: &jka_assets::bsp::Mesh,
    surface_materials: &[SurfaceMaterial],
    grass_ground_tints: &[[u8; 4]],
    fog_slots: &BTreeMap<i32, u8>,
    resolve_relight: impl Fn(usize, usize, usize, [[f32; 2]; 3]) -> Option<(u32, [[f32; 2]; 3])>,
) -> (Vec<GrassEmitterTriangle>, Vec<Vec<u64>>) {
    let mut emitters = Vec::new();
    let mut signature_ids = BTreeMap::<Vec<u64>, u32>::new();
    let mut signatures = Vec::<Vec<u64>>::new();
    for batch in &mesh.batches {
        let Some(material) = surface_materials.get(batch.shader) else {
            continue;
        };
        let Some(first_grass) = material.grass else {
            continue;
        };
        // Older/synthetic materials can still supply the single-stage field.
        let grass_stages = if material.grass_stages.is_empty() {
            std::slice::from_ref(&first_grass)
        } else {
            material.grass_stages.as_slice()
        };
        if material.hidden {
            continue;
        }
        let Some(surface) = bsp.surfaces.get(batch.surface) else {
            continue;
        };
        let lightmap_slot =
            (0..4).find(|&i| batch.lightmaps[i] >= 0 && batch.lightmap_styles[i] < 254);
        let vertex_lit_slot = (0..4)
            .find(|&i| batch.lightmaps[i] == LIGHTMAP_BY_VERTEX && surface.vertex_styles[i] < 254);
        let color_slot = vertex_lit_slot
            .or(lightmap_slot)
            .or_else(|| (0..4).find(|&i| surface.vertex_styles[i] < 254))
            .unwrap_or(0);
        let lightmap_page = lightmap_slot
            .filter(|_| !material.sky)
            .map(|slot| batch.lightmaps[slot] as usize);
        let signature = bsp
            .visibility
            .as_ref()
            .map(|vis| pvs_signature(vis, &vis.surface_clusters[batch.surface]))
            .unwrap_or_default();
        let signature_id = if let Some(&id) = signature_ids.get(&signature) {
            id
        } else {
            let id = signatures.len() as u32;
            signature_ids.insert(signature.clone(), id);
            signatures.push(signature);
            id
        };
        let ground_tint_rgba = grass_ground_tints
            .get(batch.shader)
            .copied()
            .unwrap_or([0, 0, 0, 0]);

        for (triangle_index, triangle) in mesh.indices[batch.indices.clone()]
            .as_chunks::<3>()
            .0
            .iter()
            .enumerate()
        {
            let source = [0usize, 2, 1].map(|corner| mesh.vertices[triangle[corner] as usize]);
            let positions = source.map(|vertex| render_position(vertex.position));
            let p = positions.map(Vec3::from_array);
            let cross = (p[1] - p[0]).cross(p[2] - p[0]);
            let double_area = cross.length();
            if double_area <= 1.0e-4 {
                continue;
            }
            let authored_normal = source
                .iter()
                .map(|vertex| Vec3::from_array(render_position(vertex.normal)))
                .fold(Vec3::ZERO, |sum, normal| sum + normal)
                .normalize_or_zero();
            let mut normal = cross / double_area;
            if authored_normal.length_squared() > 0.25 {
                normal = authored_normal;
            }
            let colors = source.map(|vertex| vertex.color[color_slot]);
            let lightmap_uv =
                lightmap_slot.map(|slot| source.map(|vertex| vertex.lightmap_uv[slot]));
            let relight = if vertex_lit_slot.is_none() {
                lightmap_page
                    .zip(lightmap_slot)
                    .zip(lightmap_uv)
                    .and_then(|((page, slot), uv)| resolve_relight(page, batch.surface, slot, uv))
            } else {
                None
            };
            let triangle_seed = grass_hash(
                (batch.surface as u32).wrapping_mul(0x9e37_79b9)
                    ^ (triangle_index as u32).wrapping_mul(0x85eb_ca6b)
                    ^ (batch.shader as u32).wrapping_mul(0xc2b2_ae35),
            );
            let grows = |any_angle: bool| any_angle || normal.y >= 0.5;
            let clump_stage = grass_stages.iter().enumerate()
                .filter(|(_, grass)| jka_ninja::INCLUDED && grows(grass.any_angle))
                .max_by(|a, b| a.1.height.total_cmp(&b.1.height).then(b.0.cmp(&a.0)))
                .map(|(index, _)| index);
            for (stage_index, grass) in grass_stages.iter().enumerate() {
                if !grows(grass.any_angle) {
                    continue;
                }
                // Independent per-stage seeds prevent overlapping blades when
                // several grass sprite stages inhabit the same BSP triangle.
                let stage_seed = if stage_index == 0 {
                    triangle_seed // preserve existing distributions on single-stage maps
                } else {
                    grass_hash(triangle_seed ^ (stage_index as u32).wrapping_mul(0x517c_c1b7))
                };
                emitters.push(GrassEmitterTriangle {
                    tuft: grass.tuft,
                    positions,
                    colors,
                    lightmap_uv,
                    lightmap_page,
                    relight,
                    signature_id,
                    triangle_seed: stage_seed,
                    // Shared by all triangles of this BSP surface/stage, unlike
                    // the original per-triangle random blade seed.
                    tuft_surface_seed: grass_hash((batch.surface as u32).wrapping_mul(0x9e37_79b9)
                        ^ (stage_index as u32).wrapping_mul(0x517c_c1b7) ^ 0xa341_316c),
                    height: grass.height.max(1.0),
                    density: grass.density,
                    ground_tint_rgba,
                    fog_slot: fog_slots.get(&surface.fog_num).copied().unwrap_or(0),
                    clumps: clump_stage == Some(stage_index),
                });
            }
        }
    }
    (emitters, signatures)
}

/// Everything planting reads. A prepared map holds the roots of one grass type; this
/// stays with it so that a style change can plant another without preparing the map.
pub struct GrassPlanting {
    emitters: Vec<GrassEmitterTriangle>,
    signatures: Vec<Vec<u64>>,
    lightmaps: GrassLightmapSources,
    /// Render-space height below which no blade is planted (menu water level);
    /// `f32::NEG_INFINITY` keeps every blade.
    floor_y: f32,
}

type GrassGroups = HashMap<GrassWorkerPatchKey, Vec<GrassInstance>>;

/// Root generation running on the map workers (or already done without a pool).
pub(in crate::scene) struct GrassJobs {
    planting: Arc<GrassPlanting>,
    handles: Vec<JobHandle<(GrassGroups, f64)>>,
    done: Vec<(GrassGroups, f64)>,
}

impl GrassPlanting {
    /// None when no surface grows grass.
    pub(in crate::scene) fn new(
        emitters: Vec<GrassEmitterTriangle>,
        signatures: Vec<Vec<u64>>,
        floor_y: f32,
        lightmaps: impl FnOnce(&BTreeSet<usize>) -> GrassLightmapSources,
    ) -> Option<Arc<Self>> {
        if emitters.is_empty() {
            return None;
        }
        let pages = emitters.iter().filter_map(|emitter| emitter.lightmap_page).collect();
        let lightmaps = lightmaps(&pages);
        Some(Arc::new(Self { emitters, signatures, lightmaps, floor_y }))
    }

    pub fn has_clumps(&self) -> bool {
        self.emitters.iter().any(|emitter| emitter.clumps)
    }

    /// Images of the sprites the tufts would show.
    pub fn tuft_textures(&self) -> BTreeSet<usize> {
        self.emitters.iter().filter_map(|emitter| emitter.tuft.texture).collect()
    }

    /// `wanted`, or the Godot blades where the map has nothing to plant it on.
    pub fn plantable(&self, wanted: GrassPopulation) -> GrassPopulation {
        match wanted {
            GrassPopulation::Clumps if self.has_clumps() => wanted,
            GrassPopulation::Tufts if self.emitters.iter().any(|emitter| emitter.tuft.texture.is_some()) => wanted,
            _ => GrassPopulation::Blades,
        }
    }

    pub(in crate::scene) fn fingerprint(&self, population: GrassPopulation) -> u64 {
        grass_fingerprint(&self.emitters, &self.signatures, &self.lightmaps, self.floor_y, population)
    }

    pub(in crate::scene) fn cpu_bytes(&self) -> usize {
        std::mem::size_of_val(self.emitters.as_slice())
            + self.signatures.iter().map(|signature| std::mem::size_of_val(signature.as_slice())).sum::<usize>()
            + self.lightmaps.embedded.len()
            + self.lightmaps.external.values().map(|image| image.rgba.len()).sum::<usize>()
    }

    pub(in crate::scene) fn start(
        self: &Arc<Self>,
        population: GrassPopulation,
        jobs: Option<&MapJobPool>,
    ) -> Result<GrassJobs, String> {
        let clump_data = crate::grass::godot_clump_noise();
        let count = self.emitters.len();
        let chunk_size = count.div_ceil(jobs.map_or(1, MapJobPool::worker_count).min(count).max(1));
        let mut started = GrassJobs { planting: Arc::clone(self), handles: Vec::new(), done: Vec::new() };
        for first in (0..count).step_by(chunk_size.max(1)) {
            let range = first..(first + chunk_size).min(count);
            let planting = Arc::clone(self);
            let clump_data = Arc::clone(&clump_data);
            let plant = move || {
                let clock = Instant::now();
                let groups = generate_grass_chunk(
                    &planting.emitters[range], &planting.lightmaps, &clump_data, planting.floor_y, population,
                );
                (groups, clock.elapsed().as_secs_f64() * 1000.0)
            };
            match jobs {
                Some(jobs) => started.handles.push(jobs.submit(Task::MapGrass, plant)?),
                None => started.done.push(plant()),
            }
        }
        Ok(started)
    }

    /// Plant one grass type now. An empty list means this map has no place for it.
    pub fn plant(self: &Arc<Self>, population: GrassPopulation, jobs: &MapJobPool) -> Result<Vec<GrassPatch>, String> {
        Ok(self.start(population, Some(jobs))?.finish(Some(jobs))?.0)
    }
}

impl GrassJobs {
    /// Merge the workers' roots into patches. Also returns the worker milliseconds.
    pub(in crate::scene) fn finish(mut self, jobs: Option<&MapJobPool>) -> Result<(Vec<GrassPatch>, f64), String> {
        for handle in self.handles {
            self.done.push(handle.join()?);
        }
        let mut cpu_ms = 0.0;
        let mut merged = BTreeMap::<GrassPatchKey, Vec<GrassInstance>>::new();
        for (groups, worker_ms) in self.done {
            cpu_ms += worker_ms;
            for (key, mut instances) in groups {
                let key = GrassPatchKey {
                    tuft: key.tuft,
                    cell_x: key.cell_x,
                    cell_z: key.cell_z,
                    pvs_signature: self.planting.signatures
                        .get(key.signature_id as usize)
                        .cloned()
                        .unwrap_or_default(),
                };
                match merged.entry(key) {
                    std::collections::btree_map::Entry::Vacant(entry) => {
                        entry.insert(instances);
                    }
                    std::collections::btree_map::Entry::Occupied(mut entry) => {
                        entry.get_mut().append(&mut instances);
                    }
                }
            }
        }
        let (patches, finish_ms) = finish_grass_patches_with_jobs(merged, jobs)?;
        Ok((patches, cpu_ms + finish_ms))
    }
}

/// Fingerprint of everything blade generation reads: the planted type, each emitter
/// triangle, the PVS signatures its `signature_id`s resolve to, and the sampled
/// lightmap pixels.
fn grass_fingerprint(
    emitters: &[GrassEmitterTriangle],
    signatures: &[Vec<u64>],
    lightmaps: &GrassLightmapSources,
    floor_y: f32,
    population: GrassPopulation,
) -> u64 {
    let mut fingerprint = StageFingerprint::new("grass");
    fingerprint.debug(&population).pod(&[emitters.len() as u64, u64::from(floor_y.to_bits())]);
    for emitter in emitters {
        fingerprint
            .pod(&emitter.positions)
            .pod(&emitter.colors)
            .pod(&[
                emitter.signature_id,
                emitter.triangle_seed,
                emitter.tuft_surface_seed,
                emitter.height.to_bits(),
                emitter.density.to_bits(),
                u32::from_le_bytes(emitter.ground_tint_rgba),
                u32::from(emitter.fog_slot),
                u32::from(emitter.clumps),
            ])
            .debug(&emitter.tuft)
            .debug(&emitter.lightmap_uv)
            .debug(&emitter.lightmap_page)
            .debug(&emitter.relight);
    }
    for signature in signatures {
        fingerprint.pod(signature);
    }
    fingerprint.bytes(&lightmaps.embedded);
    for (page, image) in lightmaps.external.iter() {
        fingerprint
            .pod(&[
                *page as u64,
                u64::from(image.width),
                u64::from(image.height),
            ])
            .bytes(&image.rgba);
    }
    fingerprint.finish()
}

/// The lightmap pixels under the grass: `pages` are the ones its surfaces use.
pub(in crate::scene) fn grass_lightmap_sources(
    bsp: &Bsp,
    external_lightmaps: &[TextureData],
    external_lightmap_lookup: &BTreeMap<usize, usize>,
    pages: &BTreeSet<usize>,
) -> GrassLightmapSources {
    let external: BTreeMap<_, _> = external_lightmap_lookup
        .iter()
        .filter(|(page, _)| pages.contains(page))
        .filter_map(|(&page, &index)| {
            let image = external_lightmaps.get(index)?;
            let base_len = (image.width as usize)
                .saturating_mul(image.height as usize)
                .saturating_mul(4)
                .min(image.rgba.len());
            Some((
                page,
                GrassExternalLightmap {
                    width: image.width,
                    height: image.height,
                    rgba: Arc::from(image.rgba[..base_len].to_vec()),
                },
            ))
        })
        .collect();
    let embedded = pages.iter().any(|page| !external.contains_key(page));
    GrassLightmapSources {
        embedded: if embedded { Arc::from(bsp.lightmaps.clone()) } else { Arc::from(Vec::new()) },
        external: Arc::new(external),
    }
}

pub(in crate::scene) fn grass_worker_baked_lighting(
    sources: &GrassLightmapSources,
    page: usize,
    uv: [f32; 2],
) -> Option<[f32; 3]> {
    if let Some(image) = sources.external.get(&page) {
        return Some(sample_rgba_srgb_bilinear(
            &image.rgba,
            image.width,
            image.height,
            uv,
        ));
    }
    sample_embedded_lightmap_bilinear(&sources.embedded, page, uv)
}

pub(in crate::scene) fn pack_grass_height_fog_slot(height: f32, fog_slot: u8) -> f32 {
    debug_assert!(height.is_finite() && height > 0.0);
    f32::from_bits((height.to_bits() & !0xff) | u32::from(fog_slot))
}

pub(in crate::scene) fn grass_instance_height(instance: &GrassInstance) -> f32 {
    f32::from_bits(instance.height.to_bits() & !0xff)
}

fn generate_grass_chunk(
    emitters: &[GrassEmitterTriangle],
    lightmaps: &GrassLightmapSources,
    clump_data: &[u8],
    floor_y: f32,
    population: GrassPopulation,
) -> GrassGroups {
    let mut groups = GrassGroups::new();
    for emitter in emitters {
        let positions = emitter.positions.map(Vec3::from_array);
        let area = (positions[1] - positions[0])
            .cross(positions[2] - positions[0])
            .length()
            * 0.5;
        if area <= 1.0e-4 {
            continue;
        }
        let spacing = (emitter.density.abs() / GRASS_REFERENCE_SPRITE_DENSITY
            * GRASS_FULL_DENSITY_SPACING)
            .clamp(GRASS_MIN_SPACING, GRASS_MAX_SPACING);
        let desired = area / (spacing * spacing);
        let whole = desired.floor() as usize;
        let extra = if whole < GRASS_MAX_BLADES_PER_TRIANGLE
            && grass_random(emitter.triangle_seed, 0xa511_e9b3) < desired.fract()
        {
            1
        } else {
            0
        };
        let count = (whole + extra).min(GRASS_MAX_BLADES_PER_TRIANGLE);
        let mut plant = |bary: [f32; 3], tuft: crate::materials::GrassTuftMaterial, clump: Option<ClumpTile>| {
            let mut position = positions[0] * bary[0] + positions[1] * bary[1] + positions[2] * bary[2];
            if position.y < floor_y {
                return;
            }
            let mut color = [0.0_f32; 3];
            for corner in 0..3 {
                for channel in 0..3 {
                    color[channel] +=
                        f32::from(emitter.colors[corner][channel]) / 255.0 * bary[corner];
                }
            }
            if let (Some(page), Some(uvs)) = (emitter.lightmap_page, emitter.lightmap_uv) {
                let raw_uv = [0usize, 1usize].map(|axis| {
                    uvs[0][axis] * bary[0] + uvs[1][axis] * bary[1] + uvs[2][axis] * bary[2]
                });
                if let Some(baked) = grass_worker_baked_lighting(lightmaps, page, raw_uv) {
                    color = baked;
                }
            }
            let patch_size = if tuft.texture.is_some() { 32.0 * crate::grass::TESSERACT_UNIT } else { GRASS_PATCH_SIZE };
            let cell_x = (position.x / patch_size).floor() as i32;
            let cell_z = (position.z / patch_size).floor() as i32;
            groups
                .entry(GrassWorkerPatchKey {
                    tuft,
                    cell_x,
                    cell_z,
                    signature_id: emitter.signature_id,
                })
                .or_default()
                .push({
                    let packed_clump = crate::grass::pack_static_clump_alpha(
                        position.to_array(),
                        clump_data,
                        emitter.ground_tint_rgba[3] >= 128,
                    );
                    let baked_light_rgba = [
                        (color[0].clamp(0.0, 1.0) * 255.0 + 0.5) as u8,
                        (color[1].clamp(0.0, 1.0) * 255.0 + 0.5) as u8,
                        (color[2].clamp(0.0, 1.0) * 255.0 + 0.5) as u8,
                        packed_clump as u8,
                    ];
                    let mut ground_tint_rgba = emitter.ground_tint_rgba;
                    ground_tint_rgba[3] = (packed_clump >> 8) as u8;
                    let mut height = emitter.height;
                    if let Some(tile) = clump {
                        // Clump records hold their placement in the tint word.
                        ground_tint_rgba = tile.packed;
                        height = tile.height;
                        position.y -= tile.sink;
                    }
                    let (relight_page, relight_uv) =
                        emitter.relight.map_or((u32::MAX, [0.0; 2]), |(page, uv)| {
                            let root_uv = [0, 1].map(|axis| {
                                uv[0][axis] * bary[0] + uv[1][axis] * bary[1] + uv[2][axis] * bary[2]
                            });
                            (page, root_uv)
                        });
                    GrassInstance {
                        position: position.to_array(),
                        height: pack_grass_height_fog_slot(height, emitter.fog_slot),
                        baked_light_rgba,
                        ground_tint_rgba,
                        relight_page,
                        relight_uv,
                    }
                });
        };
        match population {
            // Original Godot roots, density, grouping and seeds are unchanged.
            GrassPopulation::Blades => for blade in 0..count {
                let seed = grass_hash(emitter.triangle_seed ^ (blade as u32).wrapping_mul(0x27d4_eb2d));
                let r1 = grass_random(seed, 0x68bc_21eb).sqrt();
                let r2 = grass_random(seed, 0x02e5_be93);
                plant([1.0-r1, r1*(1.0-r2), r1*r2], Default::default(), None);
            },
            GrassPopulation::Tufts => if emitter.tuft.texture.is_some() {
                for_each_tuft_root(positions, emitter.tuft_surface_seed, |bary| plant(bary, emitter.tuft, None));
            },
            GrassPopulation::Clumps => if emitter.clumps {
                for_each_clump_tile(positions, emitter.height, |bary, tile| {
                    plant(bary, crate::materials::GrassTuftMaterial::NINJA_CLUMP, Some(tile));
                });
            },
        }
    }
    groups
}

/// One tile of a Fluid Ninja clump. `packed`: ground normal x/z (snorm8), tile, yaw.
#[derive(Clone, Copy)]
struct ClumpTile {
    packed: [u8; 4],
    height: f32,
    sink: f32,
}

/// The Fluid Ninja Grass level's clump grid (`GRASS_CLUMP_LAYOUT`), anchored in
/// world space so neighbouring triangles share clumps. A clump's layout is the
/// level's; each of its tiles stands on whichever triangle is under the tile centre.
/// The grid and the clumps scale with the authored grass height; the grid stops
/// shrinking at half size to bound the count under very short grass.
fn for_each_clump_tile(p: [Vec3; 3], height: f32, mut plant: impl FnMut([f32; 3], ClumpTile)) {
    let layout = &jka_ninja::GRASS_CLUMP_LAYOUT;
    let a = p[1] - p[0];
    let b = p[2] - p[0];
    let det = a.x * b.z - a.z * b.x;
    if !det.is_finite() || det.abs() <= 1.0e-4 { return; }
    let mut normal = a.cross(b).normalize_or_zero();
    if normal.y < 0.0 { normal = -normal; }
    if normal.x.abs() + normal.z.abs() > layout.max_tilt { return; }
    let snorm = |v: f32| (v.clamp(-1.0, 1.0) * 127.0).round() as i8 as u8;
    let (nx, nz) = (snorm(normal.x), snorm(normal.z));

    let unit = height / layout.shown_cm; // map units per level centimetre
    let grid = unit.max(0.5 / 2.54);
    let spacing = layout.spacing_cm.map(|v| v * grid);
    let last = (layout.tiles - 1) as f32;
    let farthest = |axis: usize| {
        let first = layout.tile_origin_cm[axis];
        first.abs().max((first + last * layout.tile_step_cm[axis]).abs())
    };
    let reach = farthest(0).hypot(farthest(1)) * layout.scale * (1.0 + 0.5 * layout.scale_range) * unit;
    let margin = spacing.map(|v| v * (0.5 + layout.jitter_cells) + reach);
    let min = p[0].min(p[1]).min(p[2]);
    let max = p[0].max(p[1]).max(p[2]);
    let cells = |lo: f32, hi: f32, axis: usize| {
        (((lo - margin[axis]) / spacing[axis]).floor() as i32, ((hi + margin[axis]) / spacing[axis]).ceil() as i32)
    };
    let (x0, x1) = cells(min.x, max.x, 0);
    let (z0, z1) = cells(min.z, max.z, 1);
    let mut accepted = 0usize;
    let mut scanned = 0usize;
    for z in z0..=z1 {
        for x in x0..=x1 {
            scanned += 1;
            // Bounded work on malformed or pathological BSP triangles.
            if scanned > GRASS_MAX_BLADES_PER_TRIANGLE { return; }
            let seed = grass_hash(grass_hash((x as u32).wrapping_mul(0x9e37_79b9)) ^ (z as u32).wrapping_mul(0x85eb_ca6b));
            let jitter = |salt| 0.5 + (grass_random(seed, salt) - 0.5) * 2.0 * layout.jitter_cells;
            let centre_x = (x as f32 + jitter(0x1b87_3593)) * spacing[0];
            let centre_z = (z as f32 + jitter(0xcc9e_2d51)) * spacing[1];
            if centre_x < min.x - reach || centre_x > max.x + reach || centre_z < min.z - reach || centre_z > max.z + reach { continue; }
            let yaw = (grass_random(seed, 0xe654_6b64) * 256.0) as u32 as u8;
            let (sine, cosine) = (f32::from(yaw) * (std::f32::consts::TAU / 256.0)).sin_cos();
            let random_scale = 1.0 + layout.scale_range * (grass_random(seed, 0x52dc_e729) - 0.5);
            let scale = layout.scale * random_scale * unit;
            for tile in 0..layout.tiles * layout.tiles {
                if layout.tile_mask & (1 << tile) == 0 { continue; }
                let local_x = (layout.tile_origin_cm[0] + (tile % layout.tiles) as f32 * layout.tile_step_cm[0]) * scale;
                let local_y = (layout.tile_origin_cm[1] + (tile / layout.tiles) as f32 * layout.tile_step_cm[1]) * scale;
                // UE yaw about +Z; UE (x, y) is render (x, -z).
                let px = centre_x + cosine * local_x - sine * local_y - p[0].x;
                let pz = centre_z - (sine * local_x + cosine * local_y) - p[0].z;
                let v = (px * b.z - pz * b.x) / det;
                let w = (a.x * pz - a.z * px) / det;
                let u = 1.0 - v - w;
                if u < 0.0 || v < 0.0 || w < 0.0 { continue; }
                plant([u, v, w], ClumpTile {
                    packed: [nx, nz, tile as u8, yaw],
                    height: height * random_scale,
                    sink: layout.sink_cm * unit,
                });
                accepted += 1;
                if accepted >= GRASS_MAX_BLADES_PER_TRIANGLE { return; }
            }
        }
    }
}

// Adapt grass.cpp build(): jitter one point per world-grid cell, then reject
// outside the emitter polygon and intersect its plane. Cube Z-up becomes JKA
// render Y-up; barycentric interpolation supplies BSP lightmap UVs as well.
fn for_each_tuft_root(p: [Vec3; 3], seed: u32, mut plant: impl FnMut([f32; 3])) {
    let a = p[1] - p[0];
    let b = p[2] - p[0];
    let det = a.x*b.z - a.z*b.x;
    if !det.is_finite() || det.abs() <= 1.0e-4 { return; }
    let spacing = 3.5 / 1.5_f32.sqrt() * crate::grass::TESSERACT_UNIT;
    let min = p[0].min(p[1]).min(p[2]);
    let max = p[0].max(p[1]).max(p[2]);
    let x0 = (min.x/spacing).floor() as i32;
    let x1 = (max.x/spacing).floor() as i32;
    let z0 = (min.z/spacing).floor() as i32;
    let z1 = (max.z/spacing).floor() as i32;
    fn combine(seed: u32, v: u32) -> u32 {
        grass_hash(seed ^ v.wrapping_add(0x9e37_79b9).wrapping_add(seed << 6).wrapping_add(seed >> 2))
    }
    fn unit(seed: u32) -> f32 { (grass_hash(seed) & 0xff_ffff) as f32 / 16_777_216.0 }
    let mut accepted = 0usize;
    let mut scanned = 0usize;
    for z in z0..=z1 {
        for x in x0..=x1 {
            scanned += 1;
            // Bounded work on malformed or pathological BSP triangles.
            if scanned > GRASS_MAX_BLADES_PER_TRIANGLE.saturating_mul(16) { return; }
            let cell = combine(combine(seed, x as u32), z as u32);
            let px = (x as f32 + unit(cell))*spacing - p[0].x;
            let pz = (z as f32 + unit(cell ^ 0xb529_7a4d))*spacing - p[0].z;
            let v = (px*b.z - pz*b.x)/det;
            let w = (a.x*pz - a.z*px)/det;
            let u = 1.0-v-w;
            if u < 0.0 || v < 0.0 || w < 0.0 { continue; }
            plant([u,v,w]);
            accepted += 1;
            if accepted >= GRASS_MAX_BLADES_PER_TRIANGLE { return; }
        }
    }
}

pub(in crate::scene) fn grass_instance_lod_key(instance: &GrassInstance) -> u32 {
    let mut value = instance.position[0].to_bits().wrapping_mul(0x9e37_79b9)
        ^ instance.position[1].to_bits().rotate_left(11)
        ^ instance.position[2].to_bits().wrapping_mul(0x85eb_ca6b);
    value ^= value >> 16;
    value = value.wrapping_mul(0x7feb_352d);
    value ^= value >> 15;
    value = value.wrapping_mul(0x846c_a68b);
    value ^ (value >> 16)
}

pub(in crate::scene) fn finish_grass_patch(
    key: GrassPatchKey,
    mut instances: Vec<GrassInstance>,
) -> Option<GrassPatch> {
    if instances.is_empty() {
        return None;
    }
    // Sorting once on the map workers means renderer upload can copy the compact
    // 24-byte records directly instead of re-sorting ~29M blades on the render thread.
    instances.sort_unstable_by_key(grass_instance_lod_key);
    // Kept for the map's lifetime: drop the planting's spare capacity.
    instances.shrink_to_fit();
    let mut minimum = Vec3::splat(f32::INFINITY);
    let mut maximum = Vec3::splat(f32::NEG_INFINITY);
    let mut max_height = 0.0_f32;
    for instance in &instances {
        let position = Vec3::from_array(instance.position);
        minimum = minimum.min(position);
        maximum = maximum.max(position);
        max_height = max_height.max(grass_instance_height(instance));
    }
    maximum.y += max_height * 4.0;
    minimum.y -= max_height * 0.5;
    if key.tuft.texture.is_some() {
        // Tufts use the fixed upstream grassheight (7 Cube units), up to 1.2x scale.
        let tuft_height = 7.0 * crate::grass::TESSERACT_UNIT * 1.2;
        maximum.y = maximum.y.max(minimum.y + 0.5 * max_height + tuft_height * 1.5);
        let margin = tuft_height * (1.2 + 0.5 * f32::from_bits(key.tuft.width_ratio_bits));
        let horizontal = Vec3::new(margin, 0.0, margin);
        minimum -= horizontal;
        maximum += horizontal;
    } else if key.tuft.is_ninja_clump() {
        // Tile reach plus the largest wind and fluid bend.
        let horizontal = Vec3::new(max_height * 3.5, 0.0, max_height * 3.5);
        minimum -= horizontal;
        maximum += horizontal;
    }
    let center = (minimum + maximum) * 0.5;
    let radius = (maximum - center).length();
    Some(GrassPatch {
        tuft: key.tuft,
        instances,
        pvs_signature: key.pvs_signature,
        center: center.to_array(),
        radius,
    })
}

pub(in crate::scene) fn finish_grass_patches(
    groups: BTreeMap<GrassPatchKey, Vec<GrassInstance>>,
) -> Vec<GrassPatch> {
    groups
        .into_iter()
        .filter_map(|(key, instances)| finish_grass_patch(key, instances))
        .collect()
}

pub(in crate::scene) fn finish_grass_patches_with_jobs(
    groups: BTreeMap<GrassPatchKey, Vec<GrassInstance>>,
    jobs: Option<&MapJobPool>,
) -> Result<(Vec<GrassPatch>, f64), String> {
    let Some(jobs) = jobs.filter(|_| groups.len() > 64) else {
        let started = Instant::now();
        let patches = finish_grass_patches(groups);
        return Ok((patches, started.elapsed().as_secs_f64() * 1000.0));
    };
    let entries = groups.into_iter().collect::<Vec<_>>();
    let worker_count = jobs.worker_count().min(entries.len()).max(1);
    let chunk_size = entries.len().div_ceil(worker_count);
    let mut handles = Vec::new();
    let mut base = 0usize;
    let mut iter = entries.into_iter();
    loop {
        let chunk = iter.by_ref().take(chunk_size).collect::<Vec<_>>();
        if chunk.is_empty() {
            break;
        }
        let chunk_base = base;
        base += chunk.len();
        handles.push(jobs.submit(Task::MapGrass, move || {
            let started = Instant::now();
            let patches = chunk
                .into_iter()
                .enumerate()
                .filter_map(|(offset, (key, instances))| {
                    finish_grass_patch(key, instances).map(|patch| (chunk_base + offset, patch))
                })
                .collect::<Vec<_>>();
            (patches, started.elapsed().as_secs_f64() * 1000.0)
        })?);
    }
    let mut ordered = Vec::<(usize, GrassPatch)>::new();
    let mut cpu_ms = 0.0_f64;
    for handle in handles {
        let (mut patches, worker_ms) = handle.join()?;
        cpu_ms += worker_ms;
        ordered.append(&mut patches);
    }
    ordered.sort_unstable_by_key(|(index, _)| *index);
    Ok((
        ordered.into_iter().map(|(_, patch)| patch).collect(),
        cpu_ms,
    ))
}
