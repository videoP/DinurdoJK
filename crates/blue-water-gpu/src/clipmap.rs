//! Camera-centred clipmap mesh of the promoted ocean surfaces: lattice and index variants on the GPU,
//! footprint/PVS pruning on the CPU. The lattice is the vendored upstream one (`crate::geometry`);
//! `ninja_host.wgsl` places it.
use crate::geometry;
use wgpu::util::DeviceExt;

/// Ring strides 1, 2, 4, 8, 16. Every variant keeps both border rows dense, so levels always join.
const RING_LODS: usize = 5;
type RingLods = std::sync::Arc<[[std::ops::Range<u32>; RING_LODS]]>;

/// Finite pools draw the rings only; the horizon ring and skirt belong to pools JKA's sky contacts extend.
pub struct SurfaceClipmap {
    clipmap: geometry::Clipmap,
    vertices: wgpu::Buffer,
    prune: PruneSource,
}

/// CPU-only view of the clipmap's index variants for footprint/PVS pruning.
/// Cloning shares the source buffers, so a prune can run on a worker thread.
#[derive(Clone)]
pub struct PruneSource {
    levels: usize,
    segments: u32,
    horizon: std::ops::Range<u32>,
    capacity: usize,
    fills: std::sync::Arc<[std::ops::Range<u32>]>,
    ring_lods: RingLods,
    vertices: std::sync::Arc<[geometry::OceanVertex]>,
    indices: std::sync::Arc<[u32]>,
}

/// One pruned segment (the centre fill or one ring variant) and its inputs.
struct PrunedSegment {
    context: u64,
    range: std::ops::Range<u32>,
    extra_pad: u32,
    /// The segment's vertices read `frames[frame_base..frame_base + frames.len()]`.
    frame_base: usize,
    frames: Vec<[u32; 4]>,
    indices: Vec<u32>,
}

impl PrunedSegment {
    fn matches(&self, context: u64, range: &std::ops::Range<u32>, extra_pad: f32, frames: &[[f32; 4]; 10]) -> bool {
        self.context == context
            && self.range == *range
            && self.extra_pad == extra_pad.to_bits()
            && frames.get(self.frame_base..self.frame_base + self.frames.len()).is_some_and(|current| {
                current.iter().zip(&self.frames).all(|(frame, bits)| frame.map(f32::to_bits) == *bits)
            })
    }
}

/// Memo for `PruneSource::prune`. A camera move that re-snaps one clipmap level re-prunes only the
/// segments whose vertices read that level's frame; the rest are reused verbatim. `context` names the
/// admission callback: callers change it whenever `admit` could answer differently for the same cell.
#[derive(Default)]
pub struct PruneSegmentCache {
    segments: Vec<Option<PrunedSegment>>,
}

impl PruneSource {
    /// Indices of the centre fill of level `first`, the rings `first..=outer` (each at the stride
    /// `steps[level]`) and, with `horizon`, every ring plus the horizon ring and skirt, keeping only cells
    /// `admit` accepts (their bounds in native metres). Triangles are genuinely removed; the fragment
    /// mask remains for shoreline precision.
    ///
    /// `extra_pad` (metres) widens every test for callers that pass frames quantized coarser than the
    /// real snap, so one prune stays valid over a longer camera move. Also returns how many segments
    /// were pruned anew.
    #[allow(clippy::too_many_arguments)]
    pub fn prune(
        &self, cache: &mut PruneSegmentCache, context: u64,
        first: usize, outer: usize, steps: &[u8; 10], horizon: bool,
        frames: &[[f32; 4]; 10], extra_pad: f32,
        mut admit: impl FnMut([f32; 2], [f32; 2]) -> bool,
    ) -> (Vec<u32>, usize) {
        let first = first.min(self.levels - 1);
        let last = if horizon { self.levels - 1 }
            else { outer.max(first).min(self.levels - 1) };
        if cache.segments.len() < self.levels + 1 {
            cache.segments.resize_with(self.levels + 1, || None);
        }
        // Slot 0 is the centre fill, slot 1 + level that level's ring.
        let mut wanted = Vec::with_capacity(self.levels + 1);
        wanted.push((0, self.fills[first].clone(), true));
        for level in first..=last {
            let variant = (steps[level].clamp(1, 16).ilog2() as usize).min(RING_LODS - 1);
            wanted.push((1 + level, self.ring_lods[level][variant].clone(), variant == 0));
        }
        let mut rebuilt = 0;
        for (slot, range, original_quads) in &wanted {
            let entry = &mut cache.segments[*slot];
            if !entry.as_ref().is_some_and(|segment| segment.matches(context, range, extra_pad, frames)) {
                *entry = Some(self.prune_segment(context, range, *original_quads, frames, extra_pad, &mut admit));
                rebuilt += 1;
            }
        }
        // Horizon/skirt is valid only under the sky-contact gate; the finite
        // footprint callback cannot bound its far-plane vertices conservatively.
        let mut out = Vec::new();
        for (slot, ..) in &wanted {
            out.extend(cache.segments[*slot].iter().flat_map(|segment| &segment.indices));
        }
        if horizon {
            out.extend_from_slice(&self.indices[self.horizon.start as usize..self.horizon.end as usize]);
        }
        (out, rebuilt)
    }

    fn prune_segment(
        &self, context: u64, range: &std::ops::Range<u32>, original_quads: bool,
        frames: &[[f32; 4]; 10], extra_pad: f32,
        admit: &mut impl FnMut([f32; 2], [f32; 2]) -> bool,
    ) -> PrunedSegment {
        // CPU positions match the shader's snapped frame and inner-edge shift.
        // Its continuous 0..1 geomorph moves vertices by at most one cell,
        // which the bounds expansion below covers.
        let levels = self.levels;
        let segments = self.segments as f32;
        let position = |vertex: &geometry::OceanVertex| {
            let level = (vertex.level[0] as usize).min(levels - 1);
            let frame = frames[level];
            let inner = level > 0 && vertex.position.iter().all(|&v|
                v.abs() <= segments * frame[2] / 4.0 + 1.0e-3);
            let centre = if inner { frames[level - 1] } else { frame };
            [centre[0] + vertex.position[0], centre[1] + vertex.position[1]]
        };
        // The fill and stride-1 rings are six indices per cell: test once per
        // quad. Stitched variants contain triangle fans and go triangle by triangle.
        let stride = if original_quads { 6 } else { 3 };
        let mut kept = Vec::new();
        let (mut lowest, mut highest) = (usize::MAX, 0);
        for indices in self.indices[range.start as usize..range.end as usize].chunks_exact(stride) {
            let mut lo = [f32::INFINITY; 2];
            let mut hi = [f32::NEG_INFINITY; 2];
            for &vertex_index in indices {
                let vertex = &self.vertices[vertex_index as usize];
                let level = (vertex.level[0] as usize).min(levels - 1);
                lowest = lowest.min(level);
                highest = highest.max(level);
                let point = position(vertex);
                for axis in 0..2 {
                    lo[axis] = lo[axis].min(point[axis]);
                    hi[axis] = hi[axis].max(point[axis]);
                }
            }
            let level = (self.vertices[indices[0] as usize].level[0] as usize).min(levels - 1);
            let pad = frames[level][2] * 1.05 + extra_pad;
            for axis in 0..2 { lo[axis] -= pad; hi[axis] += pad; }
            if admit(lo, hi) { kept.extend_from_slice(indices); }
        }
        // Inner vertices also read the next finer level's frame.
        let (frame_base, frame_end) = if lowest == usize::MAX { (0, 0) } else { (lowest.saturating_sub(1), highest + 1) };
        PrunedSegment {
            context,
            range: range.clone(),
            extra_pad: extra_pad.to_bits(),
            frame_base,
            frames: frames[frame_base..frame_end].iter().map(|frame| frame.map(f32::to_bits)).collect(),
            indices: kept,
        }
    }

    /// Maximum indices `prune` can return.
    pub fn capacity(&self) -> usize { self.capacity }
}

/// Reindex the *existing* upstream grid, without moving vertices or changing
/// the shader's clipmap frame/morph logic. The annulus is four non-overlapping
/// rectangles from upstream geometry::build: north/south, east/west.
///
/// Each interior block gets a coarse centre fan. At the annulus borders (both
/// the hole and the exterior) ALL original grid-edge vertices are included,
/// avoiding T-junctions against the independently snapped neighbouring ring.
/// This is built once per mesh quality, not uploaded per frame.
fn append_stitched_ring(indices: &mut Vec<u32>, segments: u32, level: usize, stride: u32) {
    let half = (segments / 2) as i32;
    let hole = (segments / 4) as i32;
    let step = stride as i32;
    debug_assert!(stride.is_power_of_two() && stride <= segments / 4);
    let per_level = (segments + 1) * (segments + 1);
    let at = |x: i32, y: i32| -> u32 {
        level as u32 * per_level + ((y + half) * (segments as i32 + 1) + x + half) as u32
    };
    // Squares completely in the ring, with the hole excluded exactly as in
    // geometry::build. Rectangle boundaries coincide on the same lattice.
    let rects = [
        (-half, half, -half, -hole),
        (-half, half, hole, half),
        (-half, -hole, -hole, hole),
        (hole, half, -hole, hole),
    ];
    for (left, right, bottom, top) in rects {
        for y0 in (bottom..top).step_by(stride as usize) {
            for x0 in (left..right).step_by(stride as usize) {
                let x1 = x0 + step;
                let y1 = y0 + step;
                // An edge touching the true hole or exterior must include
                // every source grid vertex. Adjacent rectangles use identical
                // strides at their internal borders.
                let fine_left = x0 == -half || (x0 == hole && y0 >= -hole && y1 <= hole);
                let fine_right = x1 == half || (x1 == -hole && y0 >= -hole && y1 <= hole);
                let fine_bottom = y0 == -half || (y0 == hole && x0 >= -hole && x1 <= hole);
                let fine_top = y1 == half || (y1 == -hole && x0 >= -hole && x1 <= hole);
                // Traverse clockwise viewed from above, matching the upstream
                // OceanVertex winding (geometry::build's triangle closure).
                // At stride 16 the perimeter has at most 64 samples.
                // No per-block heap allocation during clipmap construction.
                let mut edge = [0u32; 64];
                let mut count = 0usize;
                let mut push = |vertex| { edge[count] = vertex; count += 1; };
                push(at(x0, y0));
                let delta = if fine_left { 1 } else { step };
                for y in (y0 + delta..=y1).step_by(delta as usize) { push(at(x0, y)); }
                let delta = if fine_top { 1 } else { step };
                for x in (x0 + delta..=x1).step_by(delta as usize) { push(at(x, y1)); }
                let delta = if fine_right { 1 } else { step };
                for y in (y0..y1).rev() {
                    // start at y1 - delta, not one below y1 when decimated
                    if (y1 - y) % delta == 0 { push(at(x1, y)); }
                }
                let delta = if fine_bottom { 1 } else { step };
                for x in (x0..x1).rev() {
                    if (x1 - x) % delta == 0 && x > x0 { push(at(x, y0)); }
                }
                // The fan apex is an EXISTING interior lattice vertex;
                // no extra vertex attributes or GPU pipeline changes.
                drop(push);
                let centre = at(x0 + step / 2, y0 + step / 2);
                for i in 0..count {
                    indices.extend_from_slice(&[centre, edge[i], edge[(i + 1) % count]]);
                }
            }
        }
    }
}

impl SurfaceClipmap {
    pub fn new(device: &wgpu::Device, segments: u32, levels: usize) -> Self {
        let clipmap = geometry::Clipmap::new(segments, levels);
        let mesh = geometry::build(clipmap, 512.0);
        let outer_ring_cells = clipmap.segments * clipmap.segments * 3 / 4;
        let horizon = mesh.rings[clipmap.levels - 1] + outer_ring_cells * 6..mesh.indices.len() as u32;
        let mut indices = mesh.indices.clone();
        let ring_lods: Vec<[std::ops::Range<u32>; RING_LODS]> = (0..clipmap.levels).map(|level| {
            let base = mesh.rings[level]..mesh.rings.get(level + 1).copied().unwrap_or(horizon.start);
            std::array::from_fn(|variant| {
                if variant == 0 { return base.clone(); }
                let start = indices.len() as u32;
                append_stitched_ring(&mut indices, clipmap.segments, level,
                    (1u32 << variant).min(clipmap.segments / 4));
                start..indices.len() as u32
            })
        }).collect();
        let longest = |ranges: &[std::ops::Range<u32>]| ranges.iter().map(|r| r.len()).max().unwrap_or(0);
        let capacity = ring_lods.iter().map(|lods| longest(lods)).sum::<usize>()
            + longest(&mesh.fills) + horizon.len();
        let vertices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("ocean clipmap vertices"),
            contents: bytemuck::cast_slice(&mesh.vertices),
            usage: wgpu::BufferUsages::VERTEX,
        });
        Self {
            clipmap,
            vertices,
            prune: PruneSource {
                levels: clipmap.levels,
                segments: clipmap.segments,
                horizon,
                capacity,
                fills: mesh.fills.into(),
                ring_lods: ring_lods.into(),
                vertices: mesh.vertices.into(),
                indices: indices.into(),
            },
        }
    }

    /// Shared CPU data for pruning off the render thread.
    pub fn prune_source(&self) -> &PruneSource { &self.prune }

    pub fn clipmap(&self) -> geometry::Clipmap { self.clipmap }

    /// The clipmap's own vertices: what `PruneSource::prune`'s indices address.
    pub fn vertices(&self) -> &wgpu::Buffer { &self.vertices }

    pub fn outer_level_for_radius(&self, radius_metres: f64) -> usize {
        (0..self.clipmap.levels)
            .find(|&level| self.clipmap.half(level) >= radius_metres)
            .unwrap_or(self.clipmap.levels - 1)
    }

    /// A finite surface nothing displaces, as one quad with its own vertices: over `bounds` (world XZ
    /// metres) plus `pad`, on level 0's lattice (no inner-ring offset there) at even indices (the
    /// geomorph never moves them), clamped to the clipmap's reach. `pad` covers the live level-0 frame
    /// drifting from the quantized `frames` between rebuilds; the fragment stage still clips the shore.
    /// Every corner must lie nearer than the far plane: the vertex stage moves one beyond it, which
    /// would bend the whole quad.
    pub fn flat_mesh(&self, frames: &[[f32; 4]; 10], b: [f32; 4], pad: f32) -> (Vec<geometry::OceanVertex>, Vec<u32>) {
        let clip = self.clipmap;
        let outer = frames[clip.levels - 1];
        let reach = (clip.segments / 2) as f32 * outer[2];
        let base = frames[0];
        let cell = base[2];
        let lo = [(b[0] - pad).max(outer[0] - reach), (b[1] - pad).max(outer[1] - reach)];
        let hi = [(b[2] + pad).min(outer[0] + reach), (b[3] + pad).min(outer[1] + reach)];
        if !(lo[0] < hi[0] && lo[1] < hi[1]) {
            return (Vec::new(), Vec::new());
        }
        let even = |v: f32, origin: f32, up: bool| {
            let i = (v - origin) / (cell * 2.0);
            (if up { i.ceil() } else { i.floor() }) as i32 * 2
        };
        let vertex = |x: i32, y: i32| geometry::OceanVertex {
            position: [x as f32 * cell, y as f32 * cell],
            level: [0.0, 0.0],
        };
        let (x0, x1) = (even(lo[0], base[0], false), even(hi[0], base[0], true));
        let (y0, y1) = (even(lo[1], base[1], false), even(hi[1], base[1], true));
        // The original upstream clockwise winding.
        (vec![vertex(x0, y0), vertex(x1, y0), vertex(x1, y1), vertex(x0, y1)], vec![0, 2, 1, 0, 3, 2])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decimated_rings_keep_exact_dense_boundaries_and_watertight_indices() {
        use std::collections::HashMap;
        for segments in [32u32, 64, 128] {
            let half = (segments / 2) as i32;
            let hole = (segments / 4) as i32;
            for stride in [2, 4, 8, 16] {
                let mut indices = Vec::new();
                append_stitched_ring(&mut indices, segments, 0, stride.min(segments / 4));
                assert_eq!(indices.len() % 3, 0);
                assert!(indices.len() < (segments * segments * 3 / 4 * 6) as usize);
                let point = |id: u32| {
                    let span = segments + 1;
                    ((id % span) as i32 - half, (id / span) as i32 - half)
                };
                let mut edges: HashMap<((i32, i32), (i32, i32)), u32> = HashMap::new();
                let mut doubled_area = 0i64;
                for triangle in indices.chunks_exact(3) {
                    let [a, b, c] = [point(triangle[0]), point(triangle[1]), point(triangle[2])];
                    let cross = (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0);
                    assert!(cross < 0, "zero/inverted triangle, stride={stride}");
                    doubled_area += i64::from(-cross);
                    for (a, b) in [(a, b), (b, c), (c, a)] {
                        *edges.entry(if a < b { (a, b) } else { (b, a) }).or_default() += 1;
                    }
                }
                assert_eq!(doubled_area, i64::from(segments * segments * 3 / 2));
                let boundary: Vec<_> = edges.iter().filter(|edge| *edge.1 == 1).collect();
                assert_eq!(boundary.len(), (6 * segments) as usize);
                for (edge, _) in boundary {
                    let (a, b) = *edge;
                    // Every seam segment is exactly one ORIGINAL grid cell.
                    assert_eq!((a.0 - b.0).abs() + (a.1 - b.1).abs(), 1);
                    assert!(a.0.abs() == half || b.0.abs() == half
                        || a.1.abs() == half || b.1.abs() == half
                        || a.0.abs() == hole || b.0.abs() == hole
                        || a.1.abs() == hole || b.1.abs() == hole);
                }
                assert!(edges.values().all(|&n| n == 1 || n == 2), "nonmanifold index edges");
            }
        }
    }

    #[test]
    fn cached_prune_matches_a_full_prune_and_repeats_only_moved_levels() {
        futures_lite::future::block_on(async {
            let instance = wgpu::Instance::default();
            let adapter = instance.request_adapter(&wgpu::RequestAdapterOptions::default()).await.expect("GPU adapter");
            let (device, _queue) = adapter.request_device(&wgpu::DeviceDescriptor::default()).await.expect("GPU device");
            let (segments, levels) = (256u32, 6usize);
            let clipmap = SurfaceClipmap::new(&device, segments, levels);
            let source = clipmap.prune_source();
            let admit = |lo: [f32; 2], hi: [f32; 2]| hi[0] >= 0.0 && lo[0] <= 900.0 && hi[1] >= -300.0 && lo[1] <= 400.0;
            let steps = [1u8, 1, 2, 4, 8, 16, 1, 1, 1, 1];
            let mut cache = PruneSegmentCache::default();
            let mut partial = 0;
            // Walk the camera so different levels re-snap on different steps.
            for step in 0..40 {
                let frames = clipmap.clipmap().frames(120.0 + f64::from(step) * 3.7, -40.0 + f64::from(step) * 1.9);
                let (expected, _) = source.prune(&mut PruneSegmentCache::default(), 0, 0, levels - 1, &steps, true, &frames, 16.0, admit);
                let (indices, rebuilt) = source.prune(&mut cache, 7, 0, levels - 1, &steps, true, &frames, 16.0, admit);
                assert_eq!(indices, expected, "step {step}");
                assert!(indices.len() <= source.capacity());
                if step > 0 && rebuilt < levels + 1 { partial += 1; }
            }
            // A different admission context must not reuse segments.
            let frames = clipmap.clipmap().frames(120.0, -40.0);
            let (_, rebuilt) = source.prune(&mut cache, 8, 0, levels - 1, &steps, true, &frames, 16.0, admit);
            assert_eq!(rebuilt, levels + 1);
            assert!(partial > 0, "no step reused any segment");
        });
    }

    #[test]
    fn pruned_indices_keep_every_triangle_the_shader_places_over_the_region() {
        futures_lite::future::block_on(async {
            let instance = wgpu::Instance::default();
            let adapter = instance.request_adapter(&wgpu::RequestAdapterOptions::default()).await.expect("GPU adapter");
            let (device, _queue) = adapter.request_device(&wgpu::DeviceDescriptor::default()).await.expect("GPU device");
            let (segments, levels) = (64u32, 6usize);
            let clipmap = SurfaceClipmap::new(&device, segments, levels);
            // A 90 m x 40 m pool 300 m from the origin; camera inside it.
            let (lo_r, hi_r) = ([300.0f32, -120.0], [390.0f32, -80.0]);
            let frames = clipmap.clipmap().frames(331.3, -97.9);
            let steps = [1u8; 10];
            let (kept, _) = clipmap.prune_source().prune(&mut PruneSegmentCache::default(), 0, 0, levels - 1, &steps, false, &frames, 0.0, |lo, hi| {
                hi[0] >= lo_r[0] && lo[0] <= hi_r[0] && hi[1] >= lo_r[1] && lo[1] <= hi_r[1]
            });
            let kept: std::collections::HashSet<[u32; 3]> = kept.chunks_exact(3).map(|t| [t[0], t[1], t[2]]).collect();
            // The vertex shader's snapped lattice position, written independently.
            let shader_position = |vertex: &geometry::OceanVertex| -> [f32; 2] {
                let level = vertex.level[0] as usize;
                let frame = frames[level];
                let lattice = [vertex.position[0] * frame[3], vertex.position[1] * frame[3]];
                let inner = lattice[0].abs().max(lattice[1].abs()) <= segments as f32 / 4.0 && level > 0;
                let finer = frames[level.saturating_sub(1)];
                let shift = if inner { [(finer[0] - frame[0]) * frame[3], (finer[1] - frame[1]) * frame[3]] } else { [0.0; 2] };
                [frame[0] + (lattice[0] + shift[0]) * frame[2], frame[1] + (lattice[1] + shift[1]) * frame[2]]
            };
            let mut ranges = vec![clipmap.prune.fills[0].clone()];
            for level in 0..levels { ranges.push(clipmap.prune.ring_lods[level][0].clone()); }
            let (mut over, mut missing) = (0, 0);
            for range in ranges {
                for tri in clipmap.prune.indices[range.start as usize..range.end as usize].chunks_exact(3) {
                    let points: Vec<[f32; 2]> = tri.iter().map(|&i| shader_position(&clipmap.prune.vertices[i as usize])).collect();
                    let lo = [points.iter().map(|p| p[0]).fold(f32::INFINITY, f32::min), points.iter().map(|p| p[1]).fold(f32::INFINITY, f32::min)];
                    let hi = [points.iter().map(|p| p[0]).fold(f32::NEG_INFINITY, f32::max), points.iter().map(|p| p[1]).fold(f32::NEG_INFINITY, f32::max)];
                    if hi[0] >= lo_r[0] && lo[0] <= hi_r[0] && hi[1] >= lo_r[1] && lo[1] <= hi_r[1] {
                        over += 1;
                        if !kept.contains(&[tri[0], tri[1], tri[2]]) { missing += 1; }
                    }
                }
            }
            eprintln!("triangles over the pool: {over}, missing from the pruned set: {missing}");
            assert!(over > 100 && missing == 0);
        });
    }
}
