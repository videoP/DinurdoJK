//! Static ao bake.
use crate::renderer::{
    mpsc, static_ao_hq_visibility, static_ao_worker_count, thread, Arc, BTreeSet, DrawBatch,
    DrawClass, GpuVertex, StaticAoBvh, StaticAoJobControl, StaticAoJobKey,
    StaticAoLightmapTriangle, StaticAoRenderTriangle, StaticAoTexelSample, StaticAoWorkerResult,
    StaticAoWorkerUpdate, StaticAoWorldSource, Vec3, STATIC_AO_ADAPTIVE_MAX_CENTER_ERROR,
    STATIC_AO_ADAPTIVE_MAX_VISIBILITY_RANGE, STATIC_AO_ADAPTIVE_MIN_NORMAL_DOT,
};

pub(in crate::renderer) use super::adaptive_density::{
    AdaptiveCell as StaticAoAdaptiveCell, cell_points as static_ao_cell_points,
    subdivide_cell as static_ao_subdivide_cell,
};

pub(in crate::renderer) fn static_ao_cell_has_coverage(
    texels: &[Option<StaticAoTexelSample>],
    width: u32,
    cell: StaticAoAdaptiveCell,
) -> bool {
    for y in cell.y0..cell.y1 {
        let row = y as usize * width as usize;
        for x in cell.x0..cell.x1 {
            if texels[row + x as usize].is_some() {
                return true;
            }
        }
    }
    false
}


pub(in crate::renderer) fn static_ao_trace_adaptive_indices(
    indices: &[usize],
    mask: &mut [u8],
    sampled: &mut [u8],
    texels: &[Option<StaticAoTexelSample>],
    bvh: Arc<StaticAoBvh>,
    sample_pattern: Arc<Vec<[f32; 2]>>,
    range_scale: f32,
    workers: usize,
) {
    if indices.is_empty() {
        return;
    }
    let mut results = vec![255u8; indices.len()];
    let chunk_size = indices.len().div_ceil(workers).max(1);
    thread::scope(|scope| {
        for (result_chunk, index_chunk) in results
            .chunks_mut(chunk_size)
            .zip(indices.chunks(chunk_size))
        {
            let bvh = Arc::clone(&bvh);
            let sample_pattern = Arc::clone(&sample_pattern);
            std::thread::Builder::new().name("jka-static-ao-ray".into()).spawn_scoped(scope, move || {
                for (result, &index) in result_chunk.iter_mut().zip(index_chunk.iter()) {
                    if let Some(sample) = texels[index] {
                        *result = static_ao_hq_visibility(
                            &bvh,
                            sample.position,
                            sample.normal,
                            &sample_pattern,
                            range_scale,
                        );
                    }
                }
            }).expect("spawn named worker");
        }
    });
    for (&index, &visibility) in indices.iter().zip(results.iter()) {
        mask[index] = visibility;
        sampled[index] = 1;
    }
}

pub(in crate::renderer) fn static_ao_adaptive_cell_smooth(
    cell: StaticAoAdaptiveCell,
    width: u32,
    texels: &[Option<StaticAoTexelSample>],
    owners: &[u32],
    mask: &[u8],
    sampled: &[u8],
) -> bool {
    let points = static_ao_cell_points(width, cell);
    let mut owner = 0u32;
    let mut center_normal = Vec3::ZERO;
    let mut min_visibility = u8::MAX;
    let mut max_visibility = 0u8;
    for (point_index, &index) in points.iter().enumerate() {
        let Some(sample) = texels[index] else {
            return false;
        };
        if sampled[index] == 0 || owners[index] == 0 {
            return false;
        }
        if owner == 0 {
            owner = owners[index];
        } else if owners[index] != owner {
            return false;
        }
        let normal = Vec3::from_array(sample.normal).normalize_or_zero();
        if normal.length_squared() < 0.5 {
            return false;
        }
        if point_index == 8 {
            center_normal = normal;
        }
        min_visibility = min_visibility.min(mask[index]);
        max_visibility = max_visibility.max(mask[index]);
    }
    if max_visibility.saturating_sub(min_visibility) > STATIC_AO_ADAPTIVE_MAX_VISIBILITY_RANGE {
        return false;
    }
    for &index in &points[..8] {
        let normal = Vec3::from_array(texels[index].unwrap().normal).normalize_or_zero();
        if center_normal.dot(normal) < STATIC_AO_ADAPTIVE_MIN_NORMAL_DOT {
            return false;
        }
    }
    let corner_average = ((u32::from(mask[points[0]])
        + u32::from(mask[points[1]])
        + u32::from(mask[points[2]])
        + u32::from(mask[points[3]])
        + 2)
        / 4) as u8;
    mask[points[8]].abs_diff(corner_average) <= STATIC_AO_ADAPTIVE_MAX_CENTER_ERROR
}

pub(in crate::renderer) fn static_ao_fill_adaptive_cell(
    cell: StaticAoAdaptiveCell,
    width: u32,
    texels: &[Option<StaticAoTexelSample>],
    owners: &[u32],
    mask: &mut [u8],
    sampled: &mut [u8],
) {
    let points = static_ao_cell_points(width, cell);
    let owner = owners[points[8]];
    let v00 = f32::from(mask[points[0]]);
    let v10 = f32::from(mask[points[1]]);
    let v01 = f32::from(mask[points[2]]);
    let v11 = f32::from(mask[points[3]]);
    let vc = f32::from(mask[points[8]]);
    let center_bilinear = (v00 + v10 + v01 + v11) * 0.25;
    let center_correction = vc - center_bilinear;
    let span_x = cell.x1.saturating_sub(cell.x0 + 1).max(1) as f32;
    let span_y = cell.y1.saturating_sub(cell.y0 + 1).max(1) as f32;
    for y in cell.y0..cell.y1 {
        let ty = (y.saturating_sub(cell.y0) as f32 / span_y).clamp(0.0, 1.0);
        for x in cell.x0..cell.x1 {
            let index = y as usize * width as usize + x as usize;
            if texels[index].is_none() || owners[index] != owner {
                continue;
            }
            if sampled[index] != 0 {
                continue;
            }
            let tx = (x.saturating_sub(cell.x0) as f32 / span_x).clamp(0.0, 1.0);
            let top = v00 + (v10 - v00) * tx;
            let bottom = v01 + (v11 - v01) * tx;
            let mut value = top + (bottom - top) * ty;
            let center_weight = (4.0 * tx * (1.0 - tx)) * (4.0 * ty * (1.0 - ty));
            value += center_correction * center_weight;
            mask[index] = value.clamp(0.0, 255.0).round() as u8;
            sampled[index] = 2;
        }
    }
}


pub(in crate::renderer) fn bake_static_lightmap_texture_adaptive(
    texels: &[Option<StaticAoTexelSample>],
    owners: &[u32],
    width: u32,
    height: u32,
    scale: u32,
    bvh: Arc<StaticAoBvh>,
    sample_pattern: Arc<Vec<[f32; 2]>>,
    range_scale: f32,
    workers: usize,
) -> (Vec<u8>, Vec<u8>, usize) {
    let mut mask = vec![255u8; texels.len()];
    let mut sampled = vec![0u8; texels.len()];
    let root_span = (scale.max(1) * 2).max(2);
    let mut cells = Vec::new();
    let mut y = 0u32;
    while y < height {
        let mut x = 0u32;
        while x < width {
            let cell = StaticAoAdaptiveCell {
                x0: x,
                y0: y,
                x1: (x + root_span).min(width),
                y1: (y + root_span).min(height),
            };
            if static_ao_cell_has_coverage(texels, width, cell) {
                cells.push(cell);
            }
            x += root_span;
        }
        y += root_span;
    }

    while !cells.is_empty() {
        let mut needed = BTreeSet::<usize>::new();
        for &cell in &cells {
            for index in static_ao_cell_points(width, cell) {
                if texels[index].is_some() && sampled[index] == 0 {
                    needed.insert(index);
                }
            }
        }
        let needed = needed.into_iter().collect::<Vec<_>>();
        static_ao_trace_adaptive_indices(
            &needed,
            &mut mask,
            &mut sampled,
            texels,
            Arc::clone(&bvh),
            Arc::clone(&sample_pattern),
            range_scale,
            workers,
        );

        let mut next_cells = Vec::new();
        for cell in cells.drain(..) {
            let cell_width = cell.x1 - cell.x0;
            let cell_height = cell.y1 - cell.y0;
            if static_ao_adaptive_cell_smooth(cell, width, texels, owners, &mask, &sampled) {
                static_ao_fill_adaptive_cell(cell, width, texels, owners, &mut mask, &mut sampled);
            } else if cell_width > 1 || cell_height > 1 {
                static_ao_subdivide_cell(cell, &mut next_cells);
            }
        }
        cells = next_cells;
    }

    // Any tiny coverage sliver that never landed on a cell's five probes gets an
    // exact sample here. This keeps adaptive sampling conservative at UV borders.
    let remaining = texels
        .iter()
        .enumerate()
        .filter_map(|(index, sample)| (sample.is_some() && sampled[index] == 0).then_some(index))
        .collect::<Vec<_>>();
    static_ao_trace_adaptive_indices(
        &remaining,
        &mut mask,
        &mut sampled,
        texels,
        bvh,
        sample_pattern,
        range_scale,
        workers,
    );
    let traced = sampled.iter().filter(|&&state| state == 1).count();
    let covered = texels
        .iter()
        .map(|sample| u8::from(sample.is_some()))
        .collect::<Vec<_>>();
    (mask, covered, traced)
}

/// The progressive bake runs while the player is in game: leave one more
/// logical core than the shared AO helpers for the render and game threads.
pub(super) fn static_ao_progressive_worker_count() -> usize {
    static_ao_worker_count().saturating_sub(1).max(1)
}

/// Re-sort the remaining tiles once the camera moved this far (render units).
pub(super) const STATIC_AO_RESORT_DISTANCE: f32 = 48.0;
/// Partial progress is flushed to disk at most this often.
pub(super) const STATIC_AO_SAVE_INTERVAL: std::time::Duration = std::time::Duration::from_secs(5);

/// Progressive, resumable BSP AO (world atlas). The sparse raw-occlusion
/// cache is loaded (possibly partial) and sent at `STATIC_AO_STRENGTH`, then
/// remaining tiles are baked nearest to the *live* camera first and streamed
/// to the render thread, which fades them in. Progress is saved periodically and on
/// cancellation, so leaving a map never throws finished tiles away.
pub(in crate::renderer) fn run_static_ao_worker(
    source: StaticAoWorldSource,
    key: StaticAoJobKey,
    force_rebuild: bool,
    progress: &mpsc::Sender<(u32, u32)>,
    updates: &mpsc::Sender<StaticAoWorkerUpdate>,
    control: &StaticAoJobControl,
) -> Result<StaticAoWorkerResult, String> {
    if source.lightmap_sizes.is_empty() || source.lightmap_triangles.is_empty() {
        return Err("map has no usable lightmap-space BSP geometry".into());
    }
    super::atlas::run_static_ao_atlas_worker(source, key, force_rebuild, progress, updates, control)
}

pub(in crate::renderer) fn collect_static_ao_lightmap_triangles(
    vertices: &[GpuVertex],
    batches: &[DrawBatch],
) -> Vec<StaticAoLightmapTriangle> {
    collect_static_ao_lightmap_triangles_with_vertices(vertices, batches).0
}

/// Lightmap receiver triangles and the first source vertex of each.
pub(in crate::renderer) fn collect_static_ao_lightmap_triangles_with_vertices<'a>(
    vertices: &[GpuVertex],
    batches: impl IntoIterator<Item = &'a DrawBatch>,
) -> (Vec<StaticAoLightmapTriangle>, Vec<u32>) {
    let mut seen = BTreeSet::<(u32, u32, usize)>::new();
    let mut triangles = Vec::new();
    let mut first_vertices = Vec::new();
    let mut next_owner = 1u32;
    for batch in batches {
        let Some(texture) = batch.lightmap else {
            continue;
        };
        if batch.pipeline.class == DrawClass::Sky {
            continue;
        }
        let key = (batch.vertices.start, batch.vertices.end, texture);
        if !seen.insert(key) {
            continue;
        }
        let owner = next_owner;
        next_owner = next_owner.saturating_add(1);
        let start = batch.vertices.start as usize;
        let end = batch.vertices.end as usize;
        for (index, triangle) in vertices[start..end].chunks_exact(3).enumerate() {
            if triangle
                .iter()
                .any(|vertex| vertex.lightmap_uv[0] < 0.0 || vertex.lightmap_uv[1] < 0.0)
            {
                continue;
            }
            first_vertices.push((start + index * 3) as u32);
            triangles.push(StaticAoLightmapTriangle {
                material: batch.material_debug_index,
                texture,
                owner,
                patch_group: 0,
                positions: [
                    triangle[0].position,
                    triangle[1].position,
                    triangle[2].position,
                ],
                normals: [triangle[0].normal, triangle[1].normal, triangle[2].normal],
                uvs: [
                    triangle[0].lightmap_uv,
                    triangle[1].lightmap_uv,
                    triangle[2].lightmap_uv,
                ],
            });
        }
    }
    (triangles, first_vertices)
}

pub(in crate::renderer) fn collect_static_ao_vertex_receivers<'a>(
    vertex_count: usize,
    batches: impl IntoIterator<Item = &'a DrawBatch>,
) -> Vec<u8> {
    let mut receivers = vec![0u8; vertex_count];
    for batch in batches {
        // q3map LIGHTMAP_BY_VERTEX geometry stores baked lighting in vertex color.
        // Only the stage that actually consumes that color should receive cached AO.
        if !batch.vertex_lit
            || !batch.rgb_gen.uses_vertex_color()
            || !matches!(batch.pipeline.class, DrawClass::Opaque | DrawClass::Mask)
        {
            continue;
        }
        let start = batch.vertices.start as usize;
        let end = (batch.vertices.end as usize).min(receivers.len());
        // Batches are non-indexed triangle lists: record each vertex's corner.
        for (offset, receiver) in receivers[start.min(end)..end].iter_mut().enumerate() {
            *receiver = 1 + (offset % 3) as u8;
        }
    }
    receivers
}

pub(in crate::renderer) fn collect_static_ao_render_triangles<'a>(
    vertices: &[GpuVertex],
    batches: impl IntoIterator<Item = &'a DrawBatch>,
) -> Vec<StaticAoRenderTriangle> {
    let mut triangles = Vec::new();
    visit_static_ao_render_triangles(vertices, batches, |triangle| {
        triangles.push(StaticAoRenderTriangle {
            positions: [triangle[0].position, triangle[1].position, triangle[2].position],
        });
    });
    triangles
}

/// Same order as `collect_static_ao_render_triangles`: each triangle's unit
/// geometric normal flipped to agree with its shading normals (zero if they
/// give no direction).
pub(in crate::renderer) fn collect_static_ao_render_facing<'a>(
    vertices: &[GpuVertex],
    batches: impl IntoIterator<Item = &'a DrawBatch>,
) -> Vec<[f32; 3]> {
    let mut facing = Vec::new();
    visit_static_ao_render_triangles(vertices, batches, |triangle| {
        let p = [0, 1, 2].map(|i| Vec3::from_array(triangle[i].position));
        let geometric = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero();
        let shading = triangle.iter().fold(Vec3::ZERO, |sum, v| sum + Vec3::from_array(v.normal));
        let dot = geometric.dot(shading);
        let normal = if dot.abs() < 1.0e-3 { Vec3::ZERO } else { geometric * dot.signum() };
        facing.push(normal.to_array());
    });
    facing
}

fn visit_static_ao_render_triangles<'a>(
    vertices: &[GpuVertex],
    batches: impl IntoIterator<Item = &'a DrawBatch>,
    mut visit: impl FnMut(&[GpuVertex]),
) {
    let mut seen = BTreeSet::<(u32, u32)>::new();
    for batch in batches {
        // For the quality reference bake, use only truly opaque rendered BSP
        // surfaces. Sky/transparent never occlude; alpha-masked surfaces are
        // skipped rather than incorrectly treating their transparent holes as solid.
        if batch.pipeline.class != DrawClass::Opaque {
            continue;
        }
        let key = (batch.vertices.start, batch.vertices.end);
        if !seen.insert(key) {
            continue;
        }
        let start = batch.vertices.start as usize;
        let end = batch.vertices.end as usize;
        for triangle in vertices[start..end].chunks_exact(3) {
            visit(triangle);
        }
    }
}
