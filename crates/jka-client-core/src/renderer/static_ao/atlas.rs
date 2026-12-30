//! World-density BSP AO atlas (the only baked AO storage).
//!
//! Every connected lightmap-UV island (one BSP surface or patch) becomes a
//! chart whose texel size is an absolute number of world units, independent
//! of the map's lightmap scale. The chart reuses the surface's lightmap
//! parameterization, rescaled by the island's world-area / lightmap-area
//! ratio, so curved patches need no new unwrap. Charts are shelf-packed into
//! one R8 occlusion atlas, grouped by world position so neutral space and the
//! nearest-first bake order stay coherent.
//!
//! Inline `*N` models get their own charts (group = slot + 1). Each group is
//! traced against only its own occluders: world charts against the world,
//! a mover's charts against that mover, so its AO holds in every pose.
//!
//! The bake reuses the lightmap AO integrator unchanged (adaptive HQ cells,
//! gutter dilation, owner-limited shoulder). Each 128x128 tile is rasterized
//! on its own from the charts overlapping it, so no full-atlas texel arrays
//! are ever allocated.
use super::bake::{
    bake_static_lightmap_texture_adaptive, static_ao_progressive_worker_count,
    STATIC_AO_RESORT_DISTANCE, STATIC_AO_SAVE_INTERVAL,
};
use super::bvh::{
    bake_static_structural_vertex_ao, dilate_static_ao_mask, rasterize_lightmap_owners,
    rasterize_lightmap_texels, rasterize_lightmap_band, smooth_static_ao_mask, static_ao_sample_pattern, StaticAoBvh,
};
use super::sparse;
use crate::renderer::{
    mpsc, Arc, Instant, StaticAoJobControl, StaticAoJobKey, StaticAoLightmapTriangle,
    StaticAoWorkerResult, StaticAoWorkerUpdate, StaticAoWorldSource, Vec2, Vec3,
};
use std::collections::HashMap;
use std::ops::Range;

/// Bump when chart construction or packing changes: cached texel addresses
/// would otherwise land on the wrong surfaces.
pub(in crate::renderer) const ATLAS_LAYOUT_VERSION: u32 = 2;
/// CPU bake/cache tile edge (texels).
pub(in crate::renderer) const ATLAS_TILE: u32 = 128;
/// Gutter around each chart, filled by dilation (bilinear reads stay inside).
const PAD: u32 = 2;
/// Largest chart edge; larger islands get a coarser density.
const MAX_CHART: u32 = 2048;
const MAX_DIM: u32 = 16384;
/// Atlas dimensions are multiples of the usual 8-bit sparse block (256x256).
const ALIGN: u32 = 256;
/// World-space bucket used to keep nearby charts together in the atlas.
const BUCKET: f32 = 512.0;
/// Lightmap texel size the legacy shoulder/adaptive heuristics were tuned for.
const REFERENCE_LUXEL: f32 = 16.0;

pub(in crate::renderer) struct AtlasChart {
    x: u32,
    y: u32,
    w: u32,
    h: u32,
    triangles: Range<usize>,
    /// Occluder set: 0 = static world, n + 1 = `inline_atlas[n]`.
    group: u32,
    /// Representative render-space points for nearest-first ordering.
    points: Vec<Vec3>,
}

pub(in crate::renderer) struct AtlasLayout {
    pub(in crate::renderer) width: u32,
    pub(in crate::renderer) height: u32,
    /// Effective world units per texel.
    pub(in crate::renderer) texel: f32,
    /// Per source vertex atlas UV in [0, 1]; [-1, -1] without atlas texels.
    pub(in crate::renderer) vertex_uv: Vec<[f32; 2]>,
    /// Inline model vertices: (draw-buffer vertex index, atlas UV in [0, 1]).
    pub(in crate::renderer) inline_uv: Vec<(u32, [f32; 2])>,
    /// Chart triangles with `uvs` in atlas texels and `owner` = chart + 1.
    triangles: Vec<StaticAoLightmapTriangle>,
    charts: Vec<AtlasChart>,
    /// Chart indices overlapping each tile (including the bake halo).
    tile_charts: Vec<Vec<u32>>,
    tiles_x: u32,
    /// Equivalent lightmap supersampling factor for the shared heuristics.
    scale: u32,
}

impl AtlasLayout {
    fn halo(&self) -> u32 {
        // Adaptive-refinement context + gutter dilation + 1.
        (self.scale * 5 + 3) / 4 + PAD + 1
    }

    pub(in crate::renderer) fn tiles(&self) -> (u32, u32) {
        (self.tiles_x, self.height / ATLAS_TILE)
    }
}

struct Island {
    group: u32,
    texture: usize,
    triangles: Vec<usize>,
    lm_min: Vec2,
    lm_max: Vec2,
    world_area: f32,
    lm_area: f32,
    centroid: Vec3,
}

fn find(parent: &mut [usize], mut i: usize) -> usize {
    while parent[i] != i {
        parent[i] = parent[parent[i]];
        i = parent[i];
    }
    i
}

/// Connected lightmap-UV islands (triangles sharing a lightmap UV corner) of
/// one occluder group; `Island::triangles` index `triangles`.
fn islands(triangles: &[StaticAoLightmapTriangle], lightmap_sizes: &[[u32; 2]], group: u32) -> Vec<Island> {
    let mut parent = (0..triangles.len()).collect::<Vec<_>>();
    let mut corners = HashMap::<(usize, i64, i64), usize>::with_capacity(triangles.len() * 2);
    for (index, triangle) in triangles.iter().enumerate() {
        let Some(&[w, h]) = lightmap_sizes.get(triangle.texture) else { continue };
        for uv in triangle.uvs {
            // 1/64 luxel: identical shared corners, never distinct surfaces.
            let key = (
                triangle.texture,
                (f64::from(uv[0]) * f64::from(w) * 64.0).round() as i64,
                (f64::from(uv[1]) * f64::from(h) * 64.0).round() as i64,
            );
            match corners.get(&key) {
                Some(&other) => {
                    let (a, b) = (find(&mut parent, index), find(&mut parent, other));
                    if a != b {
                        parent[a.max(b)] = a.min(b);
                    }
                }
                None => {
                    corners.insert(key, index);
                }
            }
        }
    }
    let mut groups = HashMap::<usize, Island>::new();
    for (index, triangle) in triangles.iter().enumerate() {
        let Some(&[w, h]) = lightmap_sizes.get(triangle.texture) else { continue };
        let root = find(&mut parent, index);
        let size = Vec2::new(w as f32, h as f32);
        let lm = triangle.uvs.map(|uv| Vec2::from_array(uv) * size);
        let p = triangle.positions.map(Vec3::from_array);
        let world_area = 0.5 * (p[1] - p[0]).cross(p[2] - p[0]).length();
        let lm_area = 0.5 * ((lm[1] - lm[0]).perp_dot(lm[2] - lm[0])).abs();
        let island = groups.entry(root).or_insert_with(|| Island {
            group,
            texture: triangle.texture,
            triangles: Vec::new(),
            lm_min: Vec2::splat(f32::INFINITY),
            lm_max: Vec2::splat(f32::NEG_INFINITY),
            world_area: 0.0,
            lm_area: 0.0,
            centroid: Vec3::ZERO,
        });
        island.triangles.push(index);
        for corner in lm {
            island.lm_min = island.lm_min.min(corner);
            island.lm_max = island.lm_max.max(corner);
        }
        island.world_area += world_area;
        island.lm_area += lm_area;
        island.centroid += (p[0] + p[1] + p[2]) * (world_area / 3.0);
    }
    let mut islands = groups.into_values().collect::<Vec<_>>();
    for island in &mut islands {
        island.centroid /= island.world_area.max(1.0e-6);
    }
    // HashMap order is random; the layout must be deterministic for the cache.
    islands.sort_by_key(|island| island.triangles[0]);
    islands
}

fn morton3(cell: [u32; 3]) -> u32 {
    let spread = |mut v: u32| {
        v &= 0x3ff;
        v = (v | (v << 16)) & 0x0300_00ff;
        v = (v | (v << 8)) & 0x0300_f00f;
        v = (v | (v << 4)) & 0x030c_30c3;
        (v | (v << 2)) & 0x0924_9249
    };
    spread(cell[0]) | (spread(cell[1]) << 1) | (spread(cell[2]) << 2)
}

struct Placement {
    island: usize,
    scale: f32,
    w: u32,
    h: u32,
    x: u32,
    y: u32,
}

fn pack(islands: &[Island], texel: f32) -> Option<(u32, u32, Vec<Placement>)> {
    pack_bounded(islands, texel, 8192, MAX_DIM)
}

fn pack_bounded(islands: &[Island], texel: f32, max_width: u32, max_height: u32) -> Option<(u32, u32, Vec<Placement>)> {
    if max_width < ALIGN || max_height < ALIGN { return None; }
    let mut placements = Vec::with_capacity(islands.len());
    let mut origin = Vec3::splat(f32::INFINITY);
    for island in islands {
        origin = origin.min(island.centroid);
    }
    let mut order = Vec::with_capacity(islands.len());
    for (index, island) in islands.iter().enumerate() {
        if island.lm_area < 1.0e-6 || island.world_area < 1.0e-3 {
            continue;
        }
        let luxel = (island.world_area / island.lm_area).sqrt();
        let mut scale = (luxel / texel).clamp(1.0 / 16.0, 128.0);
        let extent = island.lm_max - island.lm_min;
        let longest = extent.max_element() * scale;
        let limit = (MAX_CHART - 2 * PAD - 1) as f32;
        if longest > limit {
            scale *= limit / longest;
        }
        let w = (extent.x * scale).ceil() as u32 + 2 * PAD + 1;
        let h = (extent.y * scale).ceil() as u32 + 2 * PAD + 1;
        let cell = ((island.centroid - origin) / BUCKET).max(Vec3::ZERO);
        let bucket = morton3([cell.x as u32, cell.y as u32, cell.z as u32]);
        order.push((bucket, u32::MAX - h, index, scale, w, h));
    }
    order.sort_unstable_by_key(|&(bucket, h, index, ..)| (bucket, h, index));
    let area = order.iter().map(|&(.., w, h)| u64::from(w) * u64::from(h)).sum::<u64>();
    let widest = order.iter().map(|&(.., w, _)| w).max().unwrap_or(1);
    let width = (((area as f64 * 1.3).sqrt().ceil() as u32).next_power_of_two())
        .clamp(ALIGN.min(max_width).max(1024.min(max_width)), max_width)
        .max(widest.next_power_of_two());
    if width > max_width { return None; }
    let (mut x, mut y, mut shelf) = (0u32, 0u32, 0u32);
    for (_, _, island, scale, w, h) in order {
        if x + w > width || (shelf != 0 && h > shelf) {
            y += shelf;
            x = 0;
            shelf = 0;
        }
        if shelf == 0 {
            shelf = h;
        }
        placements.push(Placement { island, scale, w, h, x, y });
        x += w;
    }
    let height = (y + shelf).max(1).next_multiple_of(ALIGN);
    (height <= max_height).then_some((width, height, placements))
}

/// Cached lighting uses the very same islands, shelf packer, world-space
/// density, locality order and padded rectangles as baked AO. Keep authored
/// UVs immutable: the lookup contains the original page's chart ownership
/// and an affine transform into the independently packed receiver atlas.
/// One physical receiver page (four RNM planes) is used, not one per BSP page.
pub(in crate::renderer) struct LightingCharts {
    pub size: [u32; 2],
    pub triangles: Vec<StaticAoLightmapTriangle>,
    // u32 words: four header words filled by the consumer, then page records
    // [width,height,owner-table-offset,0], owners (absolute transform offsets;
    // zero = uncovered), and [scale.xy, offset.xy] as float bit patterns.
    pub lookup: Vec<u32>,
}

pub(in crate::renderer) fn build_lighting_charts(
    source: &[StaticAoLightmapTriangle], sizes: &[[u32; 2]], requested: u32,
    limits: &wgpu::Limits,
) -> Result<LightingCharts, String> {
    if sizes.is_empty() || sizes.iter().any(|s| s.contains(&0)) {
        return Err("World GI: invalid original lightmap pages".into());
    }
    let islands = islands(source, sizes, 0);
    if islands.is_empty() { return Err("World GI: no receiver charts".into()); }
    let max_dim = (limits.max_texture_dimension_2d.min(16384) / 2 / ALIGN) * ALIGN;
    let max_binding = u64::from(limits.max_storage_buffer_binding_size).min(limits.max_buffer_size);
    // The current RNM integrator still needs dense *occupied-receiver*
    // accumulation (64 B/receiver), an atlas index, and a dense HDR preview.
    // Bound these separately; do not budget empty shelf space as path records.
    let mut texel = requested.max(1) as f32;
    let (width, height, placements) = loop {
        if let Some((w, h, placements)) = pack_bounded(&islands, texel, max_dim, max_dim) {
            let pixels = u64::from(w) * u64::from(h);
            let covered_bound: u64 = placements.iter().map(|p| u64::from(p.w)*u64::from(p.h)).sum();
            if !placements.is_empty() && covered_bound.saturating_mul(64) <= max_binding
                && pixels.saturating_mul(4) <= max_binding
                && pixels.saturating_mul(32) <= 128*1024*1024 {
                break (w,h,placements);
            }
        }
        texel *= 1.25;
        if texel > 128.0 { return Err("World GI: chart atlas exceeds temporary bake limits".into()); }
    };
    let extent = Vec2::new(width as f32, height as f32);
    let mut triangles = Vec::with_capacity(source.len());
    let mut authored = Vec::with_capacity(source.len());
    let mut transforms = Vec::with_capacity(placements.len());
    for (i, placement) in placements.iter().enumerate() {
        let island = &islands[placement.island];
        let owner = i as u32 + 1;
        let [lw,lh] = sizes[island.texture];
        let scale = Vec2::new(lw as f32,lh as f32)*placement.scale/extent;
        let offset = (Vec2::new((placement.x+PAD) as f32,(placement.y+PAD) as f32)
            - island.lm_min*placement.scale)/extent;
        transforms.push([scale.x.to_bits(),scale.y.to_bits(),offset.x.to_bits(),offset.y.to_bits()]);
        for &index in &island.triangles {
            let mut original = source[index].clone();
            original.owner = owner;
            let mut packed = original.clone();
            packed.texture = 0;
            packed.uvs = original.uvs.map(|uv| (Vec2::from_array(uv)*scale+offset).to_array());
            authored.push(original);
            triangles.push(packed);
        }
    }
    // The lookup is only the original BSP luxel grid, NOT the new high-res
    // atlas. The existing chart-aware band assigns the nearest original chart
    // to boundary texels. The transform itself is continuous at fragment rate.
    let original_pixels = sizes.iter().try_fold(0u64, |n,s| n.checked_add(u64::from(s[0])*u64::from(s[1])))
        .ok_or("World GI: original UV lookup overflow")?;
    let words = 4u64 + 4*sizes.len() as u64 + original_pixels + 4*transforms.len() as u64;
    if words.saturating_mul(4) > max_binding || words > u32::MAX as u64 {
        return Err("World GI: original chart lookup exceeds storage binding limit".into());
    }
    let mut lookup = vec![0u32;4+sizes.len()*4];
    let (_, owners) = rasterize_lightmap_band(&authored, sizes, 1.5);
    let transform_base = (lookup.len() as u64 + original_pixels) as u32;
    for (page, (size, owners)) in sizes.iter().zip(owners).enumerate() {
        let start = 4+page*4;
        let offset = lookup.len() as u32;
        lookup[start..start+4].copy_from_slice(&[size[0],size[1],offset,0]);
        lookup.extend(owners.into_iter().map(|owner| if owner==0 {0} else {transform_base+(owner-1)*4}));
    }
    for transform in transforms { lookup.extend_from_slice(&transform); }
    let chart_count = placements.len();
    let receiver_triangles = triangles.len();
    let padded_chart_pixels: u64 = placements.iter().map(|p| u64::from(p.w) * u64::from(p.h)).sum();
    let atlas_pixels = u64::from(width) * u64::from(height);
    crate::renderer::light_bench::gi_note(crate::renderer::light_bench::gi_run(), || format!(
        "gi_chart_requested_spacing={requested} gi_chart_packed_spacing={texel:.3} gi_chart_count={chart_count} gi_atlas_width={width} gi_atlas_height={height} gi_atlas_pixels={atlas_pixels} gi_padded_chart_pixels={padded_chart_pixels} gi_chart_triangles={receiver_triangles}"));
    rverbose!(1, "[WorldGI] shared AO chart packing: requested {requested} units/texel, pack density {texel:.2}, {chart_count} charts, {width}x{height} ({receiver_triangles} receiver triangles)");
    Ok(LightingCharts{size:[width,height],triangles,lookup})
}

/// Deterministic atlas layout for `texel` world units per texel. Raises the
/// texel size when the map does not fit a 16k atlas.
pub(in crate::renderer) fn build_atlas_layout(
    source: &StaticAoWorldSource,
    texel: f32,
) -> Result<AtlasLayout, String> {
    let mut islands = islands(&source.lightmap_triangles, &source.lightmap_sizes, 0);
    for (slot, model) in source.inline_atlas.iter().enumerate() {
        islands.extend(self::islands(&model.triangles, &source.lightmap_sizes, slot as u32 + 1));
    }
    if islands.is_empty() {
        return Err("map has no lightmapped BSP surfaces for the AO atlas".into());
    }
    let mut texel = texel.max(0.5);
    let (width, height, placements) = loop {
        if let Some(packed) = pack(&islands, texel) {
            break packed;
        }
        texel *= 1.25;
        if texel > 64.0 {
            return Err("AO atlas does not fit 16384 texels even at 64 units per texel".into());
        }
    };
    let size = Vec2::new(width as f32, height as f32);
    let mut triangles = Vec::new();
    let mut charts = Vec::with_capacity(placements.len());
    let mut vertex_uv = vec![[-1.0f32; 2]; source.vertices.len()];
    let mut inline_uv = Vec::new();
    for placement in &placements {
        let island = &islands[placement.island];
        let owner = charts.len() as u32 + 1;
        let Some(&[lw, lh]) = source.lightmap_sizes.get(island.texture) else { continue };
        let lightmap = Vec2::new(lw as f32, lh as f32);
        let corner = Vec2::new((placement.x + PAD) as f32, (placement.y + PAD) as f32);
        let to_atlas = |uv: [f32; 2]| corner + (Vec2::from_array(uv) * lightmap - island.lm_min) * placement.scale;
        let start = triangles.len();
        let mut points = Vec::new();
        let stride = island.triangles.len().div_ceil(16).max(1);
        let inline = island.group.checked_sub(1).and_then(|slot| source.inline_atlas.get(slot as usize));
        let group_triangles = inline.map_or(&source.lightmap_triangles[..], |model| &model.triangles[..]);
        for (n, &index) in island.triangles.iter().enumerate() {
            let source_triangle = &group_triangles[index];
            let uvs = source_triangle.uvs.map(to_atlas);
            match inline {
                None => {
                    if let Some(&first) = source.lightmap_triangle_vertices.get(index) {
                        for (k, uv) in uvs.iter().enumerate() {
                            if let Some(slot) = vertex_uv.get_mut(first as usize + k) {
                                *slot = (*uv / size).to_array();
                            }
                        }
                    }
                }
                Some(model) => {
                    if let Some(&first) = model.gpu_vertices.get(index) {
                        for (k, uv) in uvs.iter().enumerate() {
                            inline_uv.push((first + k as u32, (*uv / size).to_array()));
                        }
                    }
                }
            }
            if n % stride == 0 {
                let p = source_triangle.positions.map(Vec3::from_array);
                points.push((p[0] + p[1] + p[2]) / 3.0);
            }
            triangles.push(StaticAoLightmapTriangle {
                material: source_triangle.material,
                texture: 0,
                owner,
                patch_group: source_triangle.patch_group,
                positions: source_triangle.positions,
                normals: source_triangle.normals,
                uvs: uvs.map(|uv| uv.to_array()),
            });
        }
        charts.push(AtlasChart {
            x: placement.x,
            y: placement.y,
            w: placement.w,
            h: placement.h,
            triangles: start..triangles.len(),
            group: island.group,
            points,
        });
    }
    let scale = (REFERENCE_LUXEL / texel).round().clamp(1.0, 16.0) as u32;
    let tiles_x = width / ATLAS_TILE;
    let tiles_y = height / ATLAS_TILE;
    let mut layout = AtlasLayout {
        width,
        height,
        texel,
        vertex_uv,
        inline_uv,
        triangles,
        charts,
        tile_charts: vec![Vec::new(); (tiles_x * tiles_y) as usize],
        tiles_x,
        scale,
    };
    let halo = layout.halo();
    for (index, chart) in layout.charts.iter().enumerate() {
        let tx0 = chart.x.saturating_sub(halo) / ATLAS_TILE;
        let ty0 = chart.y.saturating_sub(halo) / ATLAS_TILE;
        let tx1 = ((chart.x + chart.w + halo).min(width) - 1) / ATLAS_TILE;
        let ty1 = ((chart.y + chart.h + halo).min(height) - 1) / ATLAS_TILE;
        for ty in ty0..=ty1 {
            for tx in tx0..=tx1 {
                layout.tile_charts[(ty * tiles_x + tx) as usize].push(index as u32);
            }
        }
    }
    Ok(layout)
}

/// Bake one atlas tile. Returns the tile's raw occlusion (0 = none) and the
/// traced texel count, or `None` when no chart covers the tile. Charts of
/// different occluder groups are baked in separate passes and merged: every
/// chart carries its own gutter, so passes never write the same texels.
/// Visit chart-owned receiver samples in bounded AO-sized tiles. Unlike the
/// old RNM setup, no full-atlas arrays of Option<StaticAoTexelSample> or band
/// distances are retained. Tile bounds include the same gutter reach; local
/// UVs are normalized only for the existing AO rasterizer.
pub(in crate::renderer) fn visit_lighting_tiles(
    triangles: &[StaticAoLightmapTriangle], size: [u32;2],
    mut visit: impl FnMut(u32,u32,Option<crate::renderer::StaticAoTexelSample>,Option<crate::renderer::StaticAoTexelSample>,u32),
) {
    let [w,h]=size;
    let nx=w.div_ceil(ATLAS_TILE); let ny=h.div_ceil(ATLAS_TILE);
    let extent=Vec2::new(w as f32,h as f32);
    let mut bins=vec![Vec::<usize>::new();(nx*ny) as usize];
    for (i,t) in triangles.iter().enumerate() {
        let p=t.uvs.map(|uv|Vec2::from_array(uv)*extent);
        let lo=(p[0].min(p[1]).min(p[2])-Vec2::splat(2.0)).max(Vec2::ZERO);
        let hi=(p[0].max(p[1]).max(p[2])+Vec2::splat(2.0)).min(extent-Vec2::ONE);
        if hi.x<lo.x || hi.y<lo.y {continue;}
        for ty in (lo.y as u32/ATLAS_TILE)..=(hi.y as u32/ATLAS_TILE) {
            for tx in (lo.x as u32/ATLAS_TILE)..=(hi.x as u32/ATLAS_TILE) {
                bins[(ty*nx+tx) as usize].push(i);
            }
        }
    }
    for ty in 0..ny {for tx in 0..nx {
        let bin=&bins[(ty*nx+tx) as usize];
        if bin.is_empty(){continue;}
        let x=tx*ATLAS_TILE; let y=ty*ATLAS_TILE;
        let tile=[ATLAS_TILE.min(w-x),ATLAS_TILE.min(h-y)];
        let local_size=Vec2::new(tile[0] as f32,tile[1] as f32);
        let offset=Vec2::new(x as f32,y as f32);
        let local=bin.iter().map(|&i| {
            let mut t=triangles[i].clone();
            t.uvs=t.uvs.map(|uv|((Vec2::from_array(uv)*extent-offset)/local_size).to_array());
            t.texture=0;t
        }).collect::<Vec<_>>();
        let mut samples=rasterize_lightmap_texels(&local,&[tile],1).pop().unwrap().into_iter();
        let (mut band,mut owners)=rasterize_lightmap_band(&local,&[tile],1.5);
        let band=band.pop().unwrap();let owners=owners.pop().unwrap();
        for (i,(target,owner)) in band.into_iter().zip(owners).enumerate() {
            let sample=samples.next().unwrap();
            if owner!=0 && target.is_some() {
                visit(x+i as u32%tile[0],y+i as u32/tile[0],sample,target,owner);
            }
        }
    }}
}

fn bake_atlas_tile(
    layout: &AtlasLayout,
    tx: u32,
    ty: u32,
    bvhs: &[Option<Arc<StaticAoBvh>>],
    sample_pattern: &Arc<Vec<[f32; 2]>>,
    range_scale: f32,
    workers: usize,
) -> Option<(Vec<u8>, usize)> {
    let charts = layout.tile_charts.get((ty * layout.tiles_x + tx) as usize)?;
    let mut groups = charts.iter().map(|&chart| layout.charts[chart as usize].group).collect::<Vec<_>>();
    groups.sort_unstable();
    groups.dedup();
    let mut merged: Option<(Vec<u8>, usize)> = None;
    let mut group_charts = Vec::new();
    for group in groups {
        let Some(bvh) = bvhs.get(group as usize).and_then(Option::as_ref) else { continue };
        group_charts.clear();
        group_charts.extend(charts.iter().copied().filter(|&chart| layout.charts[chart as usize].group == group));
        let Some((occlusion, traced)) =
            bake_atlas_tile_group(layout, tx, ty, &group_charts, bvh, sample_pattern, range_scale, workers)
        else {
            continue;
        };
        match merged.as_mut() {
            None => merged = Some((occlusion, traced)),
            Some((out, count)) => {
                for (dst, src) in out.iter_mut().zip(occlusion) {
                    *dst = (*dst).max(src);
                }
                *count += traced;
            }
        }
    }
    merged
}

/// One occluder group's charts within a tile (see `bake_atlas_tile`).
#[allow(clippy::too_many_arguments)]
fn bake_atlas_tile_group(
    layout: &AtlasLayout,
    tx: u32,
    ty: u32,
    charts: &[u32],
    bvh: &Arc<StaticAoBvh>,
    sample_pattern: &Arc<Vec<[f32; 2]>>,
    range_scale: f32,
    workers: usize,
) -> Option<(Vec<u8>, usize)> {
    if charts.is_empty() {
        return None;
    }
    let halo = layout.halo();
    let (x0, y0) = (tx * ATLAS_TILE, ty * ATLAS_TILE);
    let (x1, y1) = (x0 + ATLAS_TILE, y0 + ATLAS_TILE);
    let (ex0, ey0) = (x0.saturating_sub(halo), y0.saturating_sub(halo));
    let (ex1, ey1) = ((x1 + halo).min(layout.width), (y1 + halo).min(layout.height));
    let (lw, lh) = (ex1 - ex0, ey1 - ey0);
    let offset = Vec2::new(ex0 as f32, ey0 as f32);
    let local_size = Vec2::new(lw as f32, lh as f32);
    let mut local = Vec::new();
    for &chart in charts {
        for triangle in &layout.triangles[layout.charts[chart as usize].triangles.clone()] {
            let mut copy = triangle.clone();
            copy.uvs = triangle.uvs.map(|uv| ((Vec2::from_array(uv) - offset) / local_size).to_array());
            local.push(copy);
        }
    }
    let sizes = [[lw, lh]];
    let texels = rasterize_lightmap_texels(&local, &sizes, 1).pop()?;
    let covered_center = (y0 - ey0..y1 - ey0).any(|y| {
        let row = (y * lw) as usize;
        texels[row + (x0 - ex0) as usize..row + (x1 - ex0) as usize].iter().any(Option::is_some)
    });
    if !covered_center {
        return None;
    }
    let owners = rasterize_lightmap_owners(&local, &sizes, 1).pop()?;
    let (mut mask, mut covered, traced) = bake_static_lightmap_texture_adaptive(
        &texels,
        &owners,
        lw,
        lh,
        layout.scale,
        Arc::clone(bvh),
        Arc::clone(sample_pattern),
        range_scale,
        workers,
    );
    smooth_static_ao_mask(&mut mask, &texels, &owners, lw, lh);
    // Fill exactly the chart gutters (PAD texels).
    dilate_static_ao_mask(&mut mask, &mut covered, lw, lh, PAD / 2);
    let mut occlusion = Vec::with_capacity((ATLAS_TILE * ATLAS_TILE) as usize);
    for y in y0 - ey0..y1 - ey0 {
        let row = (y * lw) as usize;
        occlusion.extend(mask[row + (x0 - ex0) as usize..row + (x1 - ex0) as usize].iter().map(|&v| 255 - v));
    }
    Some((occlusion, traced))
}

/// How much of the traced occlusion darkens the map: as dark overall as the realtime AO
/// (r_ambientOcclusion 6), measured over 16 views of three maps.
const STATIC_AO_STRENGTH: f32 = 0.5;

fn strength_occlusion(raw: &[u8]) -> Vec<u8> {
    raw.iter().map(|&v| (f32::from(v) * STATIC_AO_STRENGTH + 0.5) as u8).collect()
}

/// Progressive, resumable atlas bake; see `run_static_ao_worker` for the
/// shared protocol (cache first, then nearest-to-live-camera tiles).
pub(in crate::renderer) fn run_static_ao_atlas_worker(
    source: StaticAoWorldSource,
    key: StaticAoJobKey,
    force_rebuild: bool,
    progress: &mpsc::Sender<(u32, u32)>,
    updates: &mpsc::Sender<StaticAoWorkerUpdate>,
    control: &StaticAoJobControl,
) -> Result<StaticAoWorkerResult, String> {
    let started = Instant::now();
    let _ = progress.send((1, 100));
    let layout = build_atlas_layout(&source, key.texel.max(1) as f32)?;
    let (tiles_x, tiles_y) = layout.tiles();
    rverbose!(
        1,
        "Static BSP AO atlas: {} charts in {}x{} at {:.2} units/texel ({} tiles), layout {:.1} ms",
        layout.charts.len(),
        layout.width,
        layout.height,
        layout.texel,
        tiles_x * tiles_y,
        started.elapsed().as_secs_f64() * 1000.0
    );
    let _ = updates.send(StaticAoWorkerUpdate::AtlasInit {
        key,
        width: layout.width,
        height: layout.height,
        texel: layout.texel,
        vertex_uv: layout.vertex_uv.clone(),
        inline_uv: layout.inline_uv.clone(),
    });
    let dims = [[layout.width, layout.height]];
    let persist = !key.current_cell_only;
    let path = sparse::cache_path(&source.cache, key);
    if persist {
        sparse::prune_stale(&source.cache);
    }
    let loaded = if persist && !force_rebuild {
        sparse::load(&path, ATLAS_TILE, &dims, source.vertices.len())
    } else {
        None
    };
    let mut cache = match loaded {
        Some(cache) => cache,
        None => sparse::SparseAoCache::empty(ATLAS_TILE, &dims).map_err(|e| e.to_string())?,
    };
    let resumed_tiles = cache.pages[0].done_count();
    let result = |cache_hit, cancelled, baked_tiles| StaticAoWorkerResult {
        key,
        cache_hit,
        cancelled,
        resumed_tiles,
        baked_tiles,
        elapsed_ms: started.elapsed().as_secs_f64() * 1000.0,
    };
    let tile_rect = |tx: u32, ty: u32| [tx * ATLAS_TILE, ty * ATLAS_TILE, ATLAS_TILE, ATLAS_TILE];
    for (&(tx, ty), bytes) in cache.pages[0].stored_tiles() {
        let _ = updates.send(StaticAoWorkerUpdate::AtlasTile {
            key,
            rect: tile_rect(tx, ty),
            occlusion: strength_occlusion(bytes),
            fade: false,
        });
    }
    let _ = progress.send((10, 100));
    let vertex_strength = |raw: &[u8]| -> Vec<u8> {
        raw.iter()
            .map(|&v| ((1.0 - STATIC_AO_STRENGTH * (1.0 - f32::from(v) / 255.0)) * 255.0 + 0.5) as u8)
            .collect()
    };
    if cache.complete {
        let values = cache
            .vertex
            .as_deref()
            .map_or_else(|| vec![255u8; source.vertices.len()], vertex_strength);
        let _ = updates.send(StaticAoWorkerUpdate::VertexAo { key, values });
        let _ = progress.send((100, 100));
        return Ok(result(true, false, 0));
    }

    let bvh = Arc::new(StaticAoBvh::build(source.render_triangles.clone())?.with_facing(&source.render_facing));
    // Occluders per chart group: the world, then each inline model alone.
    let mut bvhs = vec![Some(Arc::clone(&bvh))];
    bvhs.extend(source.inline_atlas.iter().map(|model| {
        StaticAoBvh::build(Arc::clone(&model.occluders))
            .ok()
            .map(|built| Arc::new(built.with_facing(&model.facing)))
    }));
    let workers = static_ao_progressive_worker_count();
    let sample_pattern = Arc::new(static_ao_sample_pattern(key.samples));
    let range_scale = (key.range as f32 / 100.0).clamp(0.25, 4.0);
    if key.current_cell_only {
        let _ = updates.send(StaticAoWorkerUpdate::VertexAo { key, values: vec![255u8; source.vertices.len()] });
    } else {
        if cache.vertex.is_none() {
            cache.vertex = Some(bake_static_structural_vertex_ao(
                &source,
                Arc::clone(&bvh),
                Arc::clone(&sample_pattern),
                range_scale,
                workers,
            ));
        }
        let values = vertex_strength(cache.vertex.as_deref().unwrap_or_default());
        let _ = updates.send(StaticAoWorkerUpdate::VertexAo { key, values });
    }
    let _ = progress.send((20, 100));

    // (tile x, tile y, priority, representative points)
    let mut remaining = Vec::<(u32, u32, f32, Vec<Vec3>)>::new();
    for ty in 0..tiles_y {
        for tx in 0..tiles_x {
            if cache.pages[0].is_done(tx, ty) {
                continue;
            }
            let charts = &layout.tile_charts[(ty * tiles_x + tx) as usize];
            if charts.is_empty() {
                cache.pages[0].store_tile(tx, ty, vec![0; (ATLAS_TILE * ATLAS_TILE) as usize]);
                continue;
            }
            let points = charts
                .iter()
                .flat_map(|&chart| layout.charts[chart as usize].points.iter().copied())
                .collect();
            remaining.push((tx, ty, f32::INFINITY, points));
        }
    }
    let limit = if key.current_cell_only { remaining.len().min(1) } else { remaining.len() };
    rverbose!(
        1,
        "Static BSP AO atlas: {} tile(s) to bake ({} cached), {} threads, nearest-first from the live camera",
        remaining.len(),
        resumed_tiles,
        workers
    );
    let mut sorted_at: Option<Vec3> = None;
    let mut baked_tiles = 0usize;
    let mut traced = 0usize;
    let mut last_save = Instant::now();
    while baked_tiles < limit {
        if control.cancelled() {
            if persist {
                sparse::save(&path, &cache);
            }
            return Ok(result(false, true, baked_tiles));
        }
        let camera = control.camera();
        if sorted_at.is_none_or(|at| at.distance_squared(camera) > STATIC_AO_RESORT_DISTANCE * STATIC_AO_RESORT_DISTANCE) {
            for (_, _, priority, points) in &mut remaining {
                *priority = points.iter().map(|p| p.distance_squared(camera)).fold(f32::INFINITY, f32::min);
            }
            // Farthest first, so the nearest tile pops off the end.
            remaining.sort_by(|a, b| b.2.total_cmp(&a.2));
            sorted_at = Some(camera);
        }
        let Some((tx, ty, ..)) = remaining.pop() else { break };
        let occlusion = match bake_atlas_tile(&layout, tx, ty, &bvhs, &sample_pattern, range_scale, workers) {
            Some((occlusion, count)) => {
                traced += count;
                occlusion
            }
            None => vec![0; (ATLAS_TILE * ATLAS_TILE) as usize],
        };
        if occlusion.iter().any(|&v| v != 0) {
            let _ = updates.send(StaticAoWorkerUpdate::AtlasTile {
                key,
                rect: tile_rect(tx, ty),
                occlusion: strength_occlusion(&occlusion),
                fade: true,
            });
        }
        cache.pages[0].store_tile(tx, ty, occlusion);
        baked_tiles += 1;
        let _ = progress.send(((20 + baked_tiles * 79 / limit.max(1)) as u32, 100));
        if persist && last_save.elapsed() >= STATIC_AO_SAVE_INTERVAL {
            sparse::save(&path, &cache);
            last_save = Instant::now();
        }
    }
    if persist {
        cache.complete = remaining.is_empty() && cache.vertex.is_some();
        sparse::save(&path, &cache);
    }
    rverbose!(
        1,
        "Static BSP AO atlas: baked {} tile(s), traced {} texels x {} rays{}",
        baked_tiles,
        traced,
        sample_pattern.len(),
        if cache.complete { ", cache complete" } else { "" }
    );
    let _ = progress.send((100, 100));
    Ok(result(false, false, baked_tiles))
}

#[cfg(test)]
mod lighting_chart_tests {
    use super::*;

    #[test]
    fn packed_chart_lookup_preserves_receiver_world_geometry() {
        let a = StaticAoLightmapTriangle {
            material: 0, texture: 0, owner: 0, patch_group: 0,
            positions: [[0.,0.,0.],[64.,0.,0.],[0.,64.,0.]],
            normals: [[0.,0.,1.];3], uvs: [[0.1,0.1],[0.4,0.1],[0.1,0.4]],
        };
        let mut b = a.clone();
        b.positions = [[100.,0.,0.],[164.,0.,0.],[100.,64.,0.]];
        b.uvs = [[0.6,0.6],[0.9,0.6],[0.6,0.9]];
        let source = [a,b];
        let c=build_lighting_charts(&source,&[[128,128]],4,&wgpu::Limits::default()).unwrap();
        let stride=c.lookup[6] as usize;
        for original in &source {
            let p=original.uvs[0];
            let xy=[(p[0]*128.0) as usize,(p[1]*128.0) as usize];
            let o=c.lookup[stride+xy[1]*128+xy[0]] as usize;
            assert!(o>0);
            let t=c.lookup[o..o+4].iter().map(|&v|f32::from_bits(v)).collect::<Vec<_>>();
            let expected=Vec2::new(p[0]*t[0]+t[2],p[1]*t[1]+t[3]);
            let packed=c.triangles.iter().find(|v|v.positions==original.positions).unwrap();
            assert_eq!(packed.texture,0);
            assert!(expected.distance(Vec2::from_array(packed.uvs[0]))<1e-6);
        }
        assert_ne!(c.triangles[0].owner,c.triangles[1].owner);
    }
}
