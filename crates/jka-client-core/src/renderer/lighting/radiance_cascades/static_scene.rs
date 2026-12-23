//! Static opaque BSP hit attributes, indexed in the exact shared BLAS order.
//! Built only by an RC caller. No extra BLAS or texture upload on ordinary frames.
use crate::renderer::{GpuVertex, WorldGpu, TextureData};
use crate::scene::{BlendMode, DrawBatch, DrawClass};
use jka_assets::shader::{RgbGen, TcGen};
use std::collections::{BTreeSet, HashMap};
use wgpu::util::DeviceExt;

/// Reserved 24-bit Vulkan instance custom ID. The shadow path only reads
/// custom IDs on non-opaque candidates, so this tag does not affect shadows.
pub(in crate::renderer) const STATIC_OPAQUE_ID: u32 = 0x00ff_ffff;
const NONE: u32 = u32::MAX;
// Header: geometry count, geometry offset, triangle offset, material offset,
// texture offset, pixel offset, material count, texture count. All word offsets.
const HEADER: usize = 8;
const _: () = assert!(std::mem::size_of::<GpuVertex>() == 60);
const _: () = assert!(std::mem::offset_of!(GpuVertex, normal) == 28);

pub(in crate::renderer) struct StaticScene {
    pub(in crate::renderer) vertices: wgpu::Buffer,
    pub(super) content_hash: u64,
    pub(super) transport_triangles: Vec<[u32;4]>,
    pub(super) transport_vertices: Vec<GpuVertex>,
    pub(in crate::renderer) words: wgpu::Buffer,
    /// Lightmap page of each packed triangle (u32::MAX without a lightmap),
    /// for the lightmap bake's multi-bounce lookup at hits.
    pub(super) pages: wgpu::Buffer,
    pub(in crate::renderer) supported_triangles: u32,
    pub(in crate::renderer) unsupported_triangles: u32,
    pub(in crate::renderer) bytes: u64,
}

#[derive(Default)]
struct Images {
    ids: HashMap<usize, u32>,
    descriptors: Vec<[u32; 4]>,
    pixels: Vec<u32>,
}
impl Images {
    fn add(&mut self, index: usize, source: &[TextureData], budget_words: usize) -> Result<u32, String> {
        if let Some(&id) = self.ids.get(&index) { return Ok(id); }
        let image = source.get(index).ok_or("RC source image missing")?;
        if image.rgba16f.is_some() || image.width == 0 || image.height == 0
            || image.width > i32::MAX as u32 || image.height > i32::MAX as u32 {
            return Err("RC source image is not a supported RGBA8 material".into());
        }
        let count = (image.width as usize).checked_mul(image.height as usize).ok_or("RC image overflow")?;
        let bytes = count.checked_mul(4).ok_or("RC image overflow")?;
        let rgba = image.rgba.get(..bytes).ok_or("RC image mip 0 missing")?;
        let descriptor_words = self.descriptors.len().checked_add(1).and_then(|n| n.checked_mul(4))
            .ok_or("RC image descriptor overflow")?;
        if self.pixels.len().checked_add(count).and_then(|n| n.checked_add(descriptor_words))
            .ok_or("RC atlas overflow")? > budget_words {
            return Err("RC material atlas exceeds its memory budget".into());
        }
        let id = u32::try_from(self.descriptors.len()).map_err(|_| "RC texture count overflow")?;
        let offset = u32::try_from(self.pixels.len()).map_err(|_| "RC texel offset overflow")?;
        self.descriptors.push([offset, image.width, image.height, u32::from(image.clamp) | (u32::from(image.srgb) << 1)]);
        self.pixels.extend(rgba.chunks_exact(4).map(|p| u32::from_le_bytes([p[0], p[1], p[2], p[3]])));
        self.ids.insert(index, id);
        Ok(id)
    }
}

// Deliberately accept only an unambiguous base-diffuse stage. Never use baked
// lightmap RGB as reflectance. Unsupported stages stay opaque blockers, but do
// not provide invented albedo/radiance. A later material compiler must cover
// animated, general blended/multipass, and generated-UV materials.
// The marked reverse-lightmap pair below is the only multipass exception.
pub(in crate::renderer) fn simple_diffuse(s: &DrawBatch) -> bool {
    !s.texture_is_lightmap && s.alpha_cutoff == 0.0 && (s.texture.is_some() || s.texture_is_white)
        && s.tc_gen == TcGen::Base && s.tc_mods.is_empty() && s.animation.is_none()
        && s.deforms.is_empty() && !s.pipeline.auto_sprite && !s.pipeline.auto_sprite2
        && s.lightstyle_slot == 0 && s.legacy_srgb_overlay.is_none()
        && (s.additive_companions.is_empty() || s.opaque_stack()) && !s.force_sight_only
        && (matches!(s.rgb_gen, RgbGen::Identity | RgbGen::IdentityLighting | RgbGen::Const)
            || (s.vertex_lit && matches!(s.rgb_gen, RgbGen::Vertex | RgbGen::ExactVertex)))
}

/// Mean factor by which a later stage multiplies the diffuse below it, such as
/// `blendFunc GL_DST_COLOR GL_ONE` detail: destination * (1 + texel).
///
/// Stages blend in display space, so the factor on linear light grows with
/// brightness: this value in dim light, about its 2.2th power in bright light.
/// One reflectance has to serve both. Dim light is where bounced light is most
/// of what is seen, and the higher value would leave pale walls reflecting
/// nearly everything.
fn layer_gain(s: &DrawBatch, textures: &[TextureData], means: &mut HashMap<usize, Option<[f32; 3]>>) -> Option<[f32; 3]> {
    use crate::renderer::BlendFactor as F;
    let BlendMode::Custom(source, destination) = s.pipeline.blend else { return None };
    // destination * (base + scale * texel)
    let (base, scale) = match (source, destination) {
        (F::DstColor, F::Zero) | (F::Zero, F::SrcColor) => (0.0, 1.0),
        (F::DstColor, F::One) => (1.0, 1.0),
        (F::DstColor, F::SrcColor) => (0.0, 2.0),
        _ => return None,
    };
    if s.texture_is_lightmap || s.modulate_lightmap || s.reverse_lightmap_fold_role != 0 || s.texture_is_white
        || s.alpha_cutoff != 0.0 || s.animation.is_some() || s.lightstyle_slot != 0 || s.authored_glow || s.fog_only
        || matches!(s.tc_gen, TcGen::Lightmap)
        || !matches!(s.rgb_gen, RgbGen::Identity | RgbGen::IdentityLighting) {
        return None;
    }
    let index = s.texture?;
    let mean = (*means.entry(index).or_insert_with(|| {
        let image = textures.get(index).filter(|image| image.rgba16f.is_none())?;
        let count = (image.width as usize).checked_mul(image.height as usize).filter(|&n| n != 0)?;
        let sum = image.rgba.get(..count.checked_mul(4)?)?.chunks_exact(4).fold([0u64; 3], |sum, p|
            std::array::from_fn(|c| sum[c] + u64::from(p[c])));
        Some(sum.map(|v| (v as f64 / (count as f64 * 255.0)) as f32))
    }))?;
    Some(mean.map(|v| base + scale * v))
}

impl StaticScene {
    /// `textures` must be the decoded image table used for this exact WorldGpu
    /// upload/remap, not an earlier PreparedMap's image list. Keep it only for
    /// an enabled RC scene or rebuild from the existing map loader on demand.
    /// `max_bytes` budgets the new packed GPU table; vertices are shared.
    pub(in crate::renderer) fn new(device: &wgpu::Device, world: &WorldGpu,
        textures: &[TextureData], max_bytes: u64) -> Result<Self, String> {
        let limit = max_bytes.min(u64::from(device.limits().max_storage_buffer_binding_size))
            .min(device.limits().max_buffer_size).min(u64::from(u32::MAX) * 4);
        let budget = usize::try_from(limit / 4).map_err(|_| "RC budget overflow")?;
        if budget < HEADER || world.vertex_buffer.size() > u64::from(device.limits().max_storage_buffer_binding_size)
            || !world.vertex_buffer.usage().contains(wgpu::BufferUsages::STORAGE) {
            return Err("RC static vertex/storage limits exceeded".into());
        }
        // Replay the exact opaque eligibility + first-stage dedup used by
        // world/upload.rs; then verify EVERY index interval against the actual
        // BLAS ranges. Reject drift from remap or changed upload rules.
        // Reuse the engine's *own* reverse-lightmap pair eligibility markers,
        // rather than guessing which blended sibling represents reflectance.
        // Retain only a unique marked second stage for each geometry/material.
        let mut reverse_pairs = HashMap::new();
        for b in world.coarse_batches.iter().filter(|b| !b.is_inline_entity) {
            let s = &b.source;
            if s.reverse_lightmap_fold_role != 2 || !simple_diffuse(s) { continue; }
            let key = (s.vertices.start,s.vertices.end,s.bsp_shader_index,s.material_debug_index);
            reverse_pairs.entry(key).and_modify(|value| *value = None).or_insert(Some(s));
        }
        // Layers that multiply the diffuse stage are part of the wall's colour.
        let mut layers = HashMap::<(u32, u32), [f32; 3]>::new();
        let mut layer_means = HashMap::new();
        for b in world.coarse_batches.iter().filter(|b| !b.is_inline_entity) {
            for s in std::iter::once(&b.source).chain(&b.source.additive_companions) {
                let Some(gain) = layer_gain(s, textures, &mut layer_means) else { continue };
                let total = layers.entry((b.source.vertices.start, b.source.vertices.end)).or_insert([1.0; 3]);
                for c in 0..3 { total[c] *= gain[c]; }
            }
        }
        let mut layered_runs = 0usize;
        let mut seen = BTreeSet::new();
        let mut runs = Vec::new();
        for batch in world.coarse_batches.iter().filter(|b| !b.is_inline_entity) {
            let s = &batch.source;
            if s.pipeline.class != DrawClass::Opaque || s.pipeline.blend != BlendMode::Opaque
                || batch.indexed_range.is_empty() || super::super::glass_transmission::classify_glass(
                    s, s.texture.and_then(|i| textures.get(i)).map(|t| t.label.as_str()), None, true).is_some() {
                continue;
            }
            if seen.insert((s.vertices.start, s.vertices.end)) { runs.push(batch); }
        }
        // Reserve all geometry/material record space BEFORE adding images.
        // An oversized or unsupported image must not prevent visibility-only
        // RC from running on an otherwise valid map.
        let triangle_count = world.rt_shadow_ranges.iter().try_fold(0u64, |sum, range| {
            sum.checked_add(u64::from(range.end.checked_sub(range.start)? / 3))
        }).ok_or("RC triangle count overflow")?;
        let fixed_words = HEADER as u64 + world.rt_shadow_ranges.len() as u64 * 2
            + triangle_count * 4 + runs.len() as u64 * 8;
        if fixed_words > budget as u64 { return Err("RC geometry exceeds memory budget".into()); }
        let image_budget = budget - fixed_words as usize;
        let mut images = Images::default();
        let mut geometries = Vec::<[u32; 2]>::new();
        let mut triangles = Vec::<[u32; 4]>::new();
        let mut pages = Vec::<u32>::new();
        let mut materials = Vec::<[u32; 8]>::new();
        let mut run_index = 0usize;
        let mut supported = 0u32;
        let mut unsupported = 0u32;
        let mut omitted_emission_runs = 0usize;
        let mut surface_emitter_runs = 0usize;
        for range in &world.rt_shadow_ranges {
            let first = u32::try_from(triangles.len()).map_err(|_| "RC triangle overflow")?;
            let mut cursor = range.start;
            while cursor < range.end {
                let batch = *runs.get(run_index).ok_or("RC BLAS material run missing")?;
                run_index += 1;
                let r = &batch.indexed_range;
                if r.start != cursor || r.end > range.end || (r.end-r.start)%3 != 0 {
                    return Err("RC BLAS/material run mismatch (rebuild from current map upload)".into());
                }
                let indices = world.remap_index_source.get(r.start as usize..r.end as usize)
                    .ok_or("RC immutable index range missing")?;
                let prospective = HEADER as u64 + (geometries.len() as u64+1)*2
                    + (triangles.len() as u64 + (indices.len()/3) as u64)*4
                    + (materials.len() as u64+1)*8 + images.descriptors.len() as u64*4 + images.pixels.len() as u64;
                if prospective > budget as u64 { return Err("RC geometry exceeds memory budget".into()); }
                let primary = &batch.source;
                let s = if primary.texture_is_lightmap && primary.reverse_lightmap_fold_role == 1 {
                    let key = (primary.vertices.start,primary.vertices.end,primary.bsp_shader_index,primary.material_debug_index);
                    reverse_pairs.get(&key).copied().flatten().unwrap_or(primary)
                } else { primary };
                let albedo = if simple_diffuse(s) {
                    if s.texture_is_white { Some(NONE) }
                    else { s.texture.and_then(|i| images.add(i, textures, image_budget).ok()) }
                } else { None };
                let material = if let Some(albedo) = albedo {
                    let emission = match s.emissive_texture {
                        Some(i) => match images.add(i, textures, image_budget) {
                            Ok(id) => id,
                            Err(_) => { omitted_emission_runs += 1; NONE },
                        },
                        None => NONE,
                    };
                    let mut tint = if s.rgb_gen == RgbGen::Const { s.color } else { [1.0;4] };
                    if let Some(gain) = layers.get(&(primary.vertices.start, primary.vertices.end)) {
                        for c in 0..3 { tint[c] *= gain[c]; }
                        layered_runs += 1;
                    }
                    // q3map2 surfacelight radiance (scene::authored_surface_emission).
                    let surface = world.authored_surface_emission.get(s.bsp_shader_index as usize)
                        .copied().flatten().unwrap_or([0.0; 3]);
                    if surface != [0.0; 3] { surface_emitter_runs += 1; }
                    let id = u32::try_from(materials.len()).map_err(|_| "RC material overflow")?;
                    materials.push([albedo, emission, tint[0].to_bits(), tint[1].to_bits(), tint[2].to_bits(),
                        surface[0].to_bits(), surface[1].to_bits(), surface[2].to_bits()]);
                    supported = supported.checked_add((r.end-r.start)/3).ok_or("RC triangle count overflow")?;
                    id
                } else {
                    unsupported = unsupported.checked_add((r.end-r.start)/3).ok_or("RC triangle count overflow")?;
                    NONE
                };
                for tri in indices.chunks_exact(3) {
                    if tri.iter().any(|&i| i >= world.rt_vertex_count) { return Err("RC vertex index out of bounds".into()); }
                    triangles.push([tri[0], tri[1], tri[2], material]);
                    pages.push(batch.source.lightmap.and_then(|page| u32::try_from(page).ok()).unwrap_or(NONE));
                }
                cursor = r.end;
                let used = HEADER as u64 + (geometries.len() as u64+1)*2 + triangles.len() as u64*4
                    + materials.len() as u64*8 + images.descriptors.len() as u64*4 + images.pixels.len() as u64;
                if used > budget as u64 { return Err("RC packed scene exceeds memory budget".into()); }
            }
            geometries.push([first, u32::try_from(triangles.len()).map_err(|_| "RC triangle overflow")? - first]);
        }
        if run_index != runs.len() || geometries.is_empty() {
            return Err("RC static BLAS coverage mismatch".into());
        }
        if supported == 0 {
            eprintln!("[RC] no diffuse stages supported; opaque BSP blocks rays but cannot return reflected radiance");
        }
        if surface_emitter_runs != 0 {
            eprintln!("[RC] q3map2 surfacelight emitters: {surface_emitter_runs} material runs");
        }
        if layered_runs != 0 {
            rverbose!(1, "[RC] {layered_runs} material runs carry multiplying shader layers in their reflectance");
        }
        if omitted_emission_runs != 0 {
            eprintln!("[RC] omitted emissive textures in {omitted_emission_runs} material runs (image format or budget)");
        }
        let g = HEADER;
        let t = g + geometries.len()*2;
        let m = t + triangles.len()*4;
        let d = m + materials.len()*8;
        let p = d + images.descriptors.len()*4;
        let size = p + images.pixels.len();
        if size > budget { return Err("RC packed scene exceeds memory budget".into()); }
        let mut words = Vec::with_capacity(size);
        words.extend([geometries.len() as u32,g as u32,t as u32,m as u32,d as u32,p as u32,materials.len() as u32,images.descriptors.len() as u32]);
        words.extend(geometries.into_iter().flatten());
        words.extend(triangles.iter().flatten().copied());
        words.extend(materials.into_iter().flatten());
        words.extend(images.descriptors.into_iter().flatten());
        words.extend(images.pixels);
        let mut content_hash = super::cached_world::hash_bytes(super::cached_world::hash_bytes(0xcbf29ce484222325, bytemuck::cast_slice(&words)), bytemuck::cast_slice(&pages));
        // Include the actual static geometry and alpha casters. The mutable
        // AO/lightmap attributes are not transport inputs.
        for v in &world.static_ao_gpu_vertices {
            content_hash=super::cached_world::hash_bytes(content_hash,bytemuck::cast_slice(&v.position));
            content_hash=super::cached_world::hash_bytes(content_hash,bytemuck::cast_slice(&v.normal));
            content_hash=super::cached_world::hash_bytes(content_hash,bytemuck::cast_slice(&v.uv));
        }
        for mask in &world.rt_shadow_masks {
            content_hash=super::cached_world::hash_bytes(content_hash,bytemuck::cast_slice(&mask.vertices));
            content_hash=super::cached_world::hash_bytes(content_hash,bytemuck::cast_slice(&mask.indices));
            content_hash=super::cached_world::hash_bytes(content_hash,bytemuck::bytes_of(&mask.material.uniform));
            let t=&mask.material.texture;
            content_hash=super::cached_world::hash_bytes(content_hash,bytemuck::cast_slice(&[t.width,t.height,u32::from(t.clamp),u32::from(t.color),u32::from(mask.material.glass)]));
            content_hash=super::cached_world::hash_bytes(content_hash,bytemuck::cast_slice(&t.pixels));
        }
        crate::renderer::diagnostics::gi_reference::scene(&words, &pages, &world.static_ao_gpu_vertices, &world.rt_shadow_masks);
        let bytes = words.len() as u64 * 4;
        let words = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("RC static BSP hit/material atlas"), contents: bytemuck::cast_slice(&words), usage: wgpu::BufferUsages::STORAGE,
        });
        let pages = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("RC static BSP triangle lightmap pages"), contents: bytemuck::cast_slice(&pages), usage: wgpu::BufferUsages::STORAGE,
        });
        let bytes = bytes + pages.size();
        Ok(Self { vertices: world.vertex_buffer.clone(), content_hash, transport_triangles:triangles, transport_vertices:world.static_ao_gpu_vertices.to_vec(), words, pages, supported_triangles:supported, unsupported_triangles:unsupported, bytes })
    }
}
