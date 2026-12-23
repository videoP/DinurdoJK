//! Material-space receivers (DinurdoJK adaptation, not a Wicked subsystem).
//! Chart = authored BSP surface ID + unwrapped base-material UV. Never read
//! the BSP lightmap UVs. Reuse existing rasterizer and Wicked gather kernel.
use super::atlas::Chunk;
use crate::renderer::{
    GpuVertex, StaticAoLightmapTriangle, WorldGpu,
    lighting::radiance_cascades::{rnm_bake::place_luxel, static_scene::simple_diffuse},
};
use crate::scene::{BlendMode, DrawClass};
use glam::{Vec2, Vec3};
use std::collections::{BTreeMap, BTreeSet};
use wgpu::util::DeviceExt;

const PAD: u32 = 2; // lightmap_atlas.rs padding; 1.5 texel gutter reach
const MIB: u64 = 1024 * 1024;
const BUDGET: u64 = 256 * MIB;
pub(super) struct MaterialData {
    pub texture: wgpu::Texture,
    pub metadata: wgpu::Texture,
    pub chunks: Vec<Chunk>,
    pub size: [u32; 2],
    pub layers: u32,
}
struct Chart {
    id: u32,
    vertices: Vec<usize>,
    lo: Vec2, // integer texel origin in unwrapped material UV space
    size: [u32; 2],
    origin: [u32; 2],
    page: u32,
}

// An affine, nonsingular material chart has a unique world position for
// every UV. Reject overlapping/non-affine charts rather than aliasing them.
fn affine_chart(vertices: &[GpuVertex], ids: &[usize]) -> bool {
    let Some((u0, p0, pu, pv)) = ids.chunks_exact(3).find_map(|tri| {
        let [a, b, c] = [tri[0], tri[1], tri[2]].map(|i| vertices[i]);
        let u0 = Vec2::from_array(a.uv);
        let du = Vec2::from_array(b.uv) - u0;
        let dv = Vec2::from_array(c.uv) - u0;
        let det = du.perp_dot(dv);
        if !det.is_finite() || det.abs() <= 1e-10 {
            return None;
        }
        let p0 = Vec3::from_array(a.position);
        let p1 = Vec3::from_array(b.position) - p0;
        let p2 = Vec3::from_array(c.position) - p0;
        let pu = (p1 * dv.y - p2 * du.y) / det;
        let pv = (p2 * du.x - p1 * dv.x) / det;
        (pu.cross(pv).length_squared() > 1e-12 && pu.is_finite() && pv.is_finite())
            .then_some((u0, p0, pu, pv))
    }) else {
        return false;
    };
    ids.iter().all(|&i| {
        let v = vertices[i];
        let p = Vec3::from_array(v.position);
        let uv = Vec2::from_array(v.uv) - u0;
        let predicted = p0 + pu * uv.x + pv * uv.y;
        // Tolerance for numerical roundoff, not a lighting approximation.
        let tolerance = 0.01_f32.max(
            32.0 * f32::EPSILON
                * (p.abs().max_element()
                    + p0.abs().max_element()
                    + (pu * uv.x).abs().max_element()
                    + (pv * uv.y).abs().max_element()),
        );
        p.is_finite()
            && uv.is_finite()
            && predicted.is_finite()
            && predicted.distance(p) <= tolerance
            && Vec3::from_array(v.normal).is_finite()
    })
}

pub(super) fn build(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    world: &WorldGpu,
    density: u32,
) -> Result<MaterialData, String> {
    if world.hmm.is_some() {
        return Err("material GI: disable HMM geometry replacement for this first version".into());
    }
    let source = world
        .static_ao_source
        .as_ref()
        .ok_or("material GI: no immutable BSP geometry")?;
    let vertices = &source.vertices;
    let gpu_indices = &world.static_ao_source_to_gpu;
    let gpu_count = world.static_ao_gpu_vertices.len();
    if vertices.len() != gpu_indices.len() || gpu_count == 0 {
        return Err("material GI: mismatched source/GPU vertex map".into());
    }
    let limits = device.limits();
    let dim = limits.max_texture_dimension_3d.min(2048);
    if dim < 64
        || limits.max_storage_textures_per_shader_stage < 1
        || limits.max_bindings_per_bind_group < 22
    {
        return Err("material GI: insufficient texture/binding limits".into());
    }
    // Use RC's existing unambiguous base-stage policy. PVS and repeated
    // stages can reference the same original triangles; deduplicate.
    let mut groups = BTreeMap::<u32, Vec<usize>>::new();
    let mut seen = BTreeSet::new();
    for batch in world.coarse_batches.iter().chain(world.full_batches.iter()) {
        let s = &batch.source;
        if batch.is_inline_entity
            || batch.hmm_redirected
            || batch.patch_geometry.is_some()
            || s.pipeline.class != DrawClass::Opaque
            || s.pipeline.blend != BlendMode::Opaque
            || !simple_diffuse(s)
            || s.water
            || s.water_deformed
            || s.glass_primary
            || s.pipeline.deform_move
            || batch.river_replaced
            || batch.lava_owned
            || batch.slime_owned
        {
            continue;
        }
        let start = s.vertices.start as usize;
        let end = s.vertices.end as usize;
        if start % 3 != 0 || end % 3 != 0 || start > end || end > vertices.len() {
            continue;
        }
        for i in (start..end).step_by(3) {
            let Some(&id) = world.legacy_dlight_triangle_surfaces.get(i / 3) else {
                continue;
            };
            if id == u32::MAX
                || id as usize >= world.legacy_dlight_surfaces.len()
                || gpu_indices[i..i + 3]
                    .iter()
                    .any(|&v| v as usize >= gpu_count)
                || !seen.insert(i)
            {
                continue;
            }
            groups.entry(id).or_default().extend([i, i + 1, i + 2]);
        }
    }
    let mut all_surface_triangles = BTreeMap::<u32, Vec<usize>>::new();
    for (i, &id) in world.legacy_dlight_triangle_surfaces.iter().enumerate() {
        if groups.contains_key(&id) {
            all_surface_triangles.entry(id).or_default().push(i);
        }
    }
    let mut charts = Vec::new();
    let mut rejected = 0usize;
    let density = density as f32;
    for (id, ids) in groups {
        // Never interpolate an atlas address across a triangle with only some
        // addressed vertices. Source/GPU index mapping is immutable for this chart.
        let mapped: BTreeSet<u32> = ids.iter().map(|&i| gpu_indices[i]).collect();
        let mixed = all_surface_triangles
            .get(&id)
            .into_iter()
            .flatten()
            .any(|&i| {
                let Some(tri) = gpu_indices.get(i * 3..i * 3 + 3) else {
                    return true;
                };
                let n = tri.iter().filter(|v| mapped.contains(*v)).count();
                n != 0 && n != 3
            });
        if mixed || !affine_chart(vertices, &ids) {
            rejected += 1;
            continue;
        }
        let mut lo = Vec2::splat(f32::INFINITY);
        let mut hi = Vec2::splat(f32::NEG_INFINITY);
        for &i in &ids {
            let uv = Vec2::from_array(vertices[i].uv) * density;
            lo = lo.min(uv);
            hi = hi.max(uv);
        }
        lo = lo.floor();
        hi = hi.ceil();
        let extent = hi - lo + Vec2::splat((2 * PAD) as f32);
        if !extent.is_finite()
            || extent.min_element() < (2 * PAD + 1) as f32
            || extent.max_element() > dim as f32
        {
            rejected += 1;
            continue;
        }
        charts.push(Chart {
            id,
            vertices: ids,
            lo,
            size: [extent.x as u32, extent.y as u32],
            origin: [0; 2],
            page: 0,
        });
    }
    if charts.is_empty() {
        return Err(format!(
            "material GI: no supported affine material UV charts ({rejected} rejected)"
        ));
    }
    // Deterministic height-sorted shelves (ui/ttf_font.rs packing principle).
    // Each chart owns its entire rectangle including two-texel gutters.
    let largest = charts
        .iter()
        .map(|c| c.size[0].max(c.size[1]))
        .max()
        .unwrap_or(1);
    let side = largest.max(512).next_power_of_two().min(dim);
    if side < largest {
        return Err("material GI: chart exceeds device page size".into());
    }
    charts.sort_unstable_by_key(|c| {
        (
            std::cmp::Reverse(c.size[1]),
            std::cmp::Reverse(c.size[0]),
            c.id,
        )
    });
    let (mut x, mut y, mut shelf, mut page) = (0u32, 0u32, 0u32, 0u32);
    for c in &mut charts {
        if x + c.size[0] > side {
            x = 0;
            y += shelf;
            shelf = 0;
        }
        if y + c.size[1] > side {
            page += 1;
            x = 0;
            y = 0;
            shelf = 0;
        }
        c.origin = [x, y];
        c.page = page;
        x += c.size[0];
        shelf = shelf.max(c.size[1]);
    }
    let layers = page + 1;
    let output_bytes = u64::from(side) * u64::from(side) * u64::from(layers) * 8;
    // Two RGBA16F texels per indexed vertex: exact integer texel coordinates
    // + fractional part stored separately; zero page+1 means invalid.
    let meta_width = dim.min(1024) & !1;
    let count = u32::try_from(gpu_count).map_err(|_| "material GI: vertex count overflow")?;
    let meta_texels = count
        .checked_mul(2)
        .ok_or("material GI: vertex count overflow")?;
    let meta_height = meta_texels.div_ceil(meta_width).min(dim);
    let meta_depth = meta_texels.div_ceil(meta_width * meta_height);
    let meta_len = u64::from(meta_width) * u64::from(meta_height) * u64::from(meta_depth);
    if layers > dim
        || meta_depth > dim
        || layers > limits.max_compute_workgroups_per_dimension
        || side.div_ceil(8) > limits.max_compute_workgroups_per_dimension
        || output_bytes + meta_len * 8 >= BUDGET
    {
        return Err(
            "material GI: texture/metadata exceed 256 MiB budget; lower r_surfelMaterialDensity"
                .into(),
        );
    }
    let max_records = (BUDGET - output_bytes - meta_len * 8) / 32;
    let chunk_capacity = ((16 * MIB)
        .min(u64::from(limits.max_storage_buffer_binding_size))
        .min(limits.max_buffer_size)
        / 32) as usize;
    if chunk_capacity == 0 {
        return Err("material GI: no storage-buffer capacity".into());
    }
    let mut metadata = vec![[0u16; 4]; meta_len as usize];
    let mut chunks = Vec::new();
    let mut records = Vec::<[f32; 8]>::with_capacity(chunk_capacity);
    let mut total = 0u64;
    let mut solid = 0u64;
    let mut used_charts = 0u32;
    let flush = |records: &mut Vec<[f32; 8]>, chunks: &mut Vec<Chunk>| {
        if records.is_empty() {
            return;
        }
        chunks.push(Chunk {
            masks: None,
            count: records.len() as u32,
            records: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Surfel material-space receiver chunk"),
                contents: bytemuck::cast_slice(records),
                usage: wgpu::BufferUsages::STORAGE,
            }),
        });
        records.clear();
    };
    for c in &charts {
        let local =
            |v: &GpuVertex| Vec2::from_array(v.uv) * density - c.lo + Vec2::splat(PAD as f32);
        let triangles = c
            .vertices
            .chunks_exact(3)
            .map(|t| {
                let vs = [t[0], t[1], t[2]].map(|i| &vertices[i]);
                StaticAoLightmapTriangle {
                    material: 0,
                    texture: 0,
                    owner: 1,
                    patch_group: 0,
                    positions: vs.map(|v| v.position),
                    normals: vs.map(|v| v.normal),
                    uvs: vs.map(|v| {
                        (local(v) / Vec2::new(c.size[0] as f32, c.size[1] as f32)).to_array()
                    }),
                }
            })
            .collect::<Vec<_>>();
        // Existing barycentric rasterizer, nearest-edge gutter and solid test.
        // Temporary CPU allocations are bounded to 512² samples per block.
        let before = total;
        for by in (0..c.size[1]).step_by(512) {
            for bx in (0..c.size[0]).step_by(512) {
                let block = [512.min(c.size[0] - bx), 512.min(c.size[1] - by)];
                let input = triangles
                    .iter()
                    .filter_map(|t| {
                        let uv = t.uvs.map(|v| {
                            [
                                v[0] * c.size[0] as f32 - bx as f32,
                                v[1] * c.size[1] as f32 - by as f32,
                            ]
                        });
                        if (0..2).any(|a| {
                            uv.iter().all(|v| v[a] < -2.0)
                                || uv.iter().all(|v| v[a] > block[a] as f32 + 2.0)
                        }) {
                            return None;
                        }
                        let mut t = t.clone();
                        t.uvs = uv.map(|v| [v[0] / block[0] as f32, v[1] / block[1] as f32]);
                        Some(t)
                    })
                    .collect::<Vec<_>>();
                if input.is_empty() {
                    continue;
                }
                let (mut samples, _) =
                    crate::renderer::static_ao::bvh::rasterize_lightmap_band(&input, &[block], 1.5);
                for (i, sample) in samples.pop().expect("one block").into_iter().enumerate() {
                    let Some(sample) = sample else { continue };
                    let n = Vec3::from_array(sample.normal).normalize_or_zero();
                    let p = Vec3::from_array(sample.position);
                    if !n.is_finite() || n.length_squared() < 0.5 || !p.is_finite() {
                        continue;
                    }
                    let Some(p) = place_luxel(world.visibility.as_ref(), p, n) else {
                        solid += 1;
                        continue;
                    };
                    let x = c.origin[0] + bx + (i % block[0] as usize) as u32;
                    let y = c.origin[1] + by + (i / block[0] as usize) as u32;
                    if total >= max_records {
                        return Err("material GI: receivers exceed 256 MiB budget; lower r_surfelMaterialDensity".into());
                    }
                    records.push([
                        p.x,
                        p.y,
                        p.z,
                        f32::from_bits(c.page),
                        n.x,
                        n.y,
                        n.z,
                        f32::from_bits(x | (y << 16)),
                    ]);
                    total += 1;
                    if records.len() == chunk_capacity {
                        flush(&mut records, &mut chunks);
                    }
                }
            }
        }
        if total == before {
            rejected += 1;
            continue;
        }
        used_charts += 1;
        for &i in &c.vertices {
            let v = local(&vertices[i]) + Vec2::new(c.origin[0] as f32, c.origin[1] as f32);
            let f = v.floor();
            let r = v - f;
            let ix = 2 * gpu_indices[i] as usize;
            let h = crate::materials::f32_to_f16_bits;
            let a = [h(f.x), h(f.y), h((c.page + 1) as f32), 0];
            let b = [h(r.x), h(r.y), 0, 0];
            // IndexedGeometryBuilder interns with authored surface ID, so
            // different physical charts cannot alias. Check anyway.
            if metadata[ix][2] != 0 && (metadata[ix] != a || metadata[ix + 1] != b) {
                return Err("material GI: conflicting GPU vertex chart addresses".into());
            }
            metadata[ix] = a;
            metadata[ix + 1] = b;
        }
    }
    flush(&mut records, &mut chunks);
    if total == 0 {
        return Err("material GI: no covered receivers".into());
    }
    let make = |label, width, height, depth, usage| {
        device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: depth,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D3,
            format: wgpu::TextureFormat::Rgba16Float,
            usage,
            view_formats: &[],
        })
    };
    let texture = make(
        "Surfel material-UV HDR atlas",
        side,
        side,
        layers,
        wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::STORAGE_BINDING,
    );
    let meta = make(
        "Surfel indexed vertex material-UV atlas address",
        meta_width,
        meta_height,
        meta_depth,
        wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
    );
    queue.write_texture(
        meta.as_image_copy(),
        bytemuck::cast_slice(&metadata),
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(meta_width * 8),
            rows_per_image: Some(meta_height),
        },
        meta.size(),
    );
    eprintln!(
        "[SurfelGI material-space] {used_charts} independent surface charts, {rejected} rejected, {side}x{side}x{layers}, {density} texels per UV repeat, {total} covered/gutter texels, {solid} solid rejects, {:.2} MiB GPU (atlas, records, vertex address table)",
        (output_bytes + meta_len * 8 + total * 32) as f64 / MIB as f64
    );
    Ok(MaterialData {
        texture,
        metadata: meta,
        chunks,
        size: [side; 2],
        layers,
    })
}
