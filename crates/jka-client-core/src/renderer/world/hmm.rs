//! Streamed Tesseract HMM relief for the static BSP world.
//!
//! Upstream (Tesseract-Sauerbraten 2840c2bb hmm.cpp) builds HMM regions for
//! the geometry within `hmmdistance` on worker threads, keeps them inside a
//! 192 MiB residency and fades the relief in the vertex shader
//! (shared.cfg `hmmvertexdecl`). DinurdoJK does the same per BSP surface
//! ("unit"), integrated like patch LOD:
//! - map load classifies every boundary (scene/hmm.rs); a persistent worker
//!   projects units near the camera (`HmmBuilder`);
//! - the projected vertices live in a pool after the static world vertices,
//!   with a fade record per vertex; the static world is never modified;
//! - a draw (world batch or AUTO 4 recipe) that contains a resident unit is
//!   redirected to a copy of its indices, in a pool after the AUTO 4 collapse
//!   cache, in which that unit's authored triangles are replaced. Its cull
//!   record and indirect args follow, so every pass and the compaction see it.
//!   HMM surfaces draw apart from patches and compiled models (GroupKey::hmm),
//!   so no other runtime LOD writes these ranges;
//! - a compute pass applies upstream's fade to the vertices of units in the
//!   fade band, only when the eye or the distances change.
//! The relief strength (r_hmmGlobalScale) is live: resident units are rebuilt
//! near to far while their old projection stays drawn.
//! On a map loaded without mesh relief none of this exists: no pool, worker,
//! pass or redirect.
use super::patch_lod::upload_batch_range;
use crate::renderer::{GpuCullRecord, WorldBatch, WorldGpu};
use crate::scene::{GpuVertex, HmmBuilder, HmmFadeRecord, HmmMesh, PreparedHmm};
use glam::Vec3;
use std::collections::HashMap;
use std::ops::Range;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::thread::JoinHandle;

/// Upstream residency for HMM region buffers.
const RESIDENCY_BYTES: u64 = 192 << 20;
/// Share of the residency kept for redirected draw indices. A unit's relief
/// indices are copied into every draw that contains it (coarse, PVS piece,
/// AUTO 4 recipe, each shader stage), so copies need about as much room as
/// the vertices.
const INDEX_POOL_BYTES: u64 = 96 << 20;
const VERTEX_SIZE: u64 = std::mem::size_of::<GpuVertex>() as u64;
const RECORD_SIZE: u64 = std::mem::size_of::<HmmFadeRecord>() as u64;
/// Units are requested this far beyond `hmmdistance`, so they are resident
/// before any of their relief becomes visible, and kept until twice as far.
const PREFETCH: f32 = 128.0;
/// Eye travel before residency is evaluated again.
const STREAM_STEP: f32 = 16.0;
/// Eye travel after which units that did not fit are tried again.
const RETRY_STEP: f32 = 256.0;
const MAX_PENDING: usize = 24;
const MAX_REPLIES_PER_FRAME: usize = 16;
/// `GpuVertex::normal` in 32-bit words.
const NORMAL_WORD: u32 = 7;
const NONE: u32 = u32::MAX;

/// Where the pools sit in the world buffers.
#[derive(Clone, Copy)]
pub(in crate::renderer) struct HmmPoolLayout {
    /// First pool vertex (aligned so the pool is a legal storage binding).
    pub(in crate::renderer) vertex_base: u32,
    pub(in crate::renderer) vertex_capacity: u32,
    pub(in crate::renderer) index_capacity: u32,
}

impl HmmPoolLayout {
    pub(in crate::renderer) fn new(device: &wgpu::Device, world_vertices: usize) -> Option<Self> {
        let limits = device.limits();
        // 64 vertices of 60 bytes = 15 * 256: a storage offset on every adapter.
        let vertex_base = u32::try_from(world_vertices.next_multiple_of(64)).ok()?;
        let binding = u64::from(limits.max_storage_buffer_binding_size);
        let vertex_room = limits.max_buffer_size.saturating_sub(u64::from(vertex_base) * VERTEX_SIZE);
        let vertex_capacity = ((RESIDENCY_BYTES - INDEX_POOL_BYTES) / (VERTEX_SIZE + RECORD_SIZE))
            .min(binding / VERTEX_SIZE)
            .min(binding / RECORD_SIZE)
            .min(vertex_room / VERTEX_SIZE)
            .min(u64::from(u32::MAX - vertex_base));
        let index_capacity = INDEX_POOL_BYTES / 4;
        if vertex_capacity < 4096 || limits.max_storage_buffers_per_shader_stage < 3 {
            println!("[HMM] streaming pool does not fit this adapter's buffer limits; relief disabled");
            return None;
        }
        Some(Self { vertex_base, vertex_capacity: vertex_capacity as u32, index_capacity: index_capacity as u32 })
    }

    pub(in crate::renderer) fn vertex_bytes(&self) -> u64 {
        (u64::from(self.vertex_base) + u64::from(self.vertex_capacity)) * VERTEX_SIZE
    }
}

/// First-fit range allocator with coalescing.
struct Pool {
    free: Vec<Range<u32>>,
    used: u64,
}

impl Pool {
    fn new(range: Range<u32>) -> Self {
        Self { free: vec![range], used: 0 }
    }

    fn allocate(&mut self, count: u32) -> Option<Range<u32>> {
        if count == 0 {
            return Some(0..0);
        }
        let slot = self.free.iter().position(|range| range.end - range.start >= count)?;
        let start = self.free[slot].start;
        if self.free[slot].end - start == count {
            self.free.remove(slot);
        } else {
            self.free[slot].start += count;
        }
        self.used += u64::from(count);
        Some(start..start + count)
    }

    fn release(&mut self, range: Range<u32>) {
        if range.is_empty() {
            return;
        }
        self.used -= u64::from(range.end - range.start);
        let at = self.free.partition_point(|free| free.start < range.start);
        self.free.insert(at, range);
        if at + 1 < self.free.len() && self.free[at].end == self.free[at + 1].start {
            self.free[at].end = self.free[at + 1].end;
            self.free.remove(at + 1);
        }
        if at > 0 && self.free[at - 1].end == self.free[at].start {
            self.free[at - 1].end = self.free[at].end;
            self.free.remove(at);
        }
    }
}

struct Request {
    unit: u32,
    generation: u32,
    scale: f32,
    variants: Vec<Vec<GpuVertex>>,
}

enum Reply {
    Built { unit: u32, generation: u32, meshes: Vec<HmmMesh> },
    Failed { unit: u32, generation: u32, reason: &'static str, changed: Vec<usize> },
}

/// Persistent projection worker (modelled on the AUTO 4 collapse worker).
struct Worker {
    sender: Option<mpsc::Sender<Request>>,
    receiver: mpsc::Receiver<Reply>,
    cancel: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Worker {
    fn spawn(mut builder: HmmBuilder) -> Result<Self, String> {
        let (request_tx, request_rx) = mpsc::channel::<Request>();
        let (reply_tx, reply_rx) = mpsc::channel::<Reply>();
        let cancel = Arc::new(AtomicBool::new(false));
        let worker_cancel = Arc::clone(&cancel);
        let thread = std::thread::Builder::new()
            .name("jka-hmm-stream".to_owned())
            .spawn(move || {
                use rayon::prelude::*;
                while let Ok(first) = request_rx.recv() {
                    if worker_cancel.load(Ordering::Acquire) {
                        break;
                    }
                    let mut requests = vec![first];
                    while requests.len() < MAX_PENDING {
                        match request_rx.try_recv() {
                            Ok(request) => requests.push(request),
                            Err(_) => break,
                        }
                    }
                    let results = requests
                        .par_iter()
                        .map(|request| {
                            crate::thread_activity::label_rayon_worker();
                            builder.build(request.unit as usize, &request.variants, request.scale)
                        })
                        .collect::<Vec<_>>();
                    if worker_cancel.load(Ordering::Acquire) {
                        break;
                    }
                    let failed = requests
                        .iter()
                        .zip(&results)
                        .filter(|(_, result)| result.is_err())
                        .map(|(request, _)| request.unit as usize)
                        .collect::<Vec<_>>();
                    let mut changed = (!failed.is_empty()).then(|| builder.exclude(&failed));
                    for (request, result) in requests.into_iter().zip(results) {
                        let reply = match result {
                            Ok(meshes) => Reply::Built { unit: request.unit, generation: request.generation, meshes },
                            Err(reason) => Reply::Failed {
                                unit: request.unit,
                                generation: request.generation,
                                reason,
                                changed: changed.take().unwrap_or_default(),
                            },
                        };
                        if reply_tx.send(reply).is_err() {
                            return;
                        }
                    }
                }
            })
            .map_err(|error| format!("could not start the HMM stream worker: {error}"))?;
        Ok(Self { sender: Some(request_tx), receiver: reply_rx, cancel, thread: Some(thread) })
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Release);
        self.sender.take();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

struct Block {
    /// Pool-relative vertices.
    vertices: Range<u32>,
    /// Absolute world vertex indices of the projected triangles.
    indices: Vec<u32>,
}

#[derive(Default)]
struct Unit {
    bounds_min: Vec3,
    bounds_max: Vec3,
    triangles: u32,
    /// Authored copies (light styles): world vertex indices, 3 per triangle.
    variants: Vec<Vec<u32>>,
    blocks: Option<Vec<Block>>,
    pending: Option<u32>,
    generation: u32,
    failed: bool,
    deferred: bool,
    /// Boundary flags changed after a neighbour failed: rebuild while drawn.
    stale: bool,
    distance: f32,
    /// Fade class last written to its vertices (0 none, 1 zero, 2 full, 3 band).
    written: u8,
    /// Index copies containing this unit.
    contents: Vec<u32>,
}

#[derive(Clone, Copy)]
struct Segment {
    /// Static index position and count.
    start: u32,
    count: u32,
    unit: u32,
    variant: u32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Ref {
    Coarse(u32),
    /// A FULL piece and its AUTO 4 alias (they share one cull record).
    Full(u32),
    /// Every AUTO 4 recipe batch drawing this geometry.
    Geometry(u32),
}

struct Content {
    segments: Vec<Segment>,
    units: Vec<u32>,
    refs: Vec<Ref>,
    copy: Option<Range<u32>>,
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Params {
    eye: [f32; 3],
    segment_count: u32,
    distance: f32,
    inverse_blend: f32,
    total: u32,
    groups_x: u32,
}

struct Fade {
    pipeline: wgpu::ComputePipeline,
    group: wgpu::BindGroup,
    records: wgpu::Buffer,
    params: wgpu::Buffer,
    segments: wgpu::Buffer,
    segment_capacity: usize,
}

pub(in crate::renderer) struct HmmStream {
    worker: Worker,
    layout: HmmPoolLayout,
    vertices: Pool,
    indices: Pool,
    /// BSP surface of every world vertex (`u32::MAX` for none).
    vertex_surfaces: Vec<u32>,
    surface_units: Vec<u32>,
    units: Vec<Unit>,
    contents: Vec<Content>,
    geometry_contents: Vec<u32>,
    /// Range AUTO 4 currently draws for each recipe geometry.
    geometry_authored: Vec<Range<u32>>,
    /// Geometries of the current AUTO 4 plan; only these get copies.
    geometry_in_plan: Vec<bool>,
    last_plan: Vec<usize>,
    /// Static unit runs (start -> unit, variant, count), for legacy dlights.
    static_runs: HashMap<u32, (u32, u32, u32)>,
    dirty: Vec<bool>,
    dirty_list: Vec<u32>,
    /// Draws whose copy did not fit: retried at the next residency evaluation.
    starved: Vec<u32>,
    /// A unit left the keep radius since the last evaluation: waiting units
    /// may fit now. Evicting a farther unit for a nearer one frees nothing.
    space_freed: bool,
    /// (waiting units, starved draws) last reported.
    reported: (usize, usize),
    residency_eye: Option<Vec3>,
    retry_eye: Vec3,
    settings: [f32; 2],
    fade_key: Option<[u32; 5]>,
    fade: Fade,
    dispatch: Option<[u32; 2]>,
    scratch: Vec<u32>,
    /// Live r_hmmGlobalScale the units are built with.
    scale: f32,
    /// Farthest relief reaches from the authored surface at scale 1.
    unit_margin: f32,
    /// The same at `scale`; every world batch's bounds include it.
    pub(in crate::renderer) margin: f32,
}

impl HmmStream {
    pub(in crate::renderer) fn new(
        device: &wgpu::Device,
        vertex_buffer: &wgpu::Buffer,
        layout: HmmPoolLayout,
        index_base: u32,
        prepared: Arc<PreparedHmm>,
        vertex_surfaces: Vec<u32>,
    ) -> Option<Self> {
        let units = prepared
            .units
            .iter()
            .map(|unit| Unit {
                bounds_min: Vec3::from_array(unit.bounds_min),
                bounds_max: Vec3::from_array(unit.bounds_max),
                triangles: unit.triangles as u32,
                distance: f32::INFINITY,
                ..Unit::default()
            })
            .collect::<Vec<_>>();
        let surface_units = prepared.surface_units.clone();
        let unit_margin = prepared.margin;
        let worker = match Worker::spawn(HmmBuilder::new(prepared)) {
            Ok(worker) => worker,
            Err(error) => {
                println!("[HMM] {error}; relief disabled");
                return None;
            }
        };
        let fade = Fade::new(device, vertex_buffer, &layout, units.len());
        println!(
            "[HMM] streaming {} units: {:.0} MiB vertex pool ({} vertices), {:.0} MiB draw copies",
            units.len(),
            (u64::from(layout.vertex_capacity) * (VERTEX_SIZE + RECORD_SIZE)) as f64 / 1_048_576.0,
            layout.vertex_capacity,
            (u64::from(layout.index_capacity) * 4) as f64 / 1_048_576.0,
        );
        Some(Self {
            worker,
            layout,
            vertices: Pool::new(0..layout.vertex_capacity),
            indices: Pool::new(index_base..index_base + layout.index_capacity),
            vertex_surfaces,
            surface_units,
            units,
            contents: Vec::new(),
            geometry_contents: Vec::new(),
            geometry_authored: Vec::new(),
            geometry_in_plan: Vec::new(),
            last_plan: Vec::new(),
            static_runs: HashMap::new(),
            dirty: Vec::new(),
            dirty_list: Vec::new(),
            starved: Vec::new(),
            space_freed: false,
            reported: (0, 0),
            residency_eye: None,
            retry_eye: Vec3::ZERO,
            settings: [f32::NAN; 2],
            fade_key: None,
            fade,
            dispatch: None,
            scratch: Vec::new(),
            scale: 1.0,
            unit_margin,
            margin: unit_margin,
        })
    }

    fn unit_of_vertex(&self, vertex: u32) -> u32 {
        self.vertex_surfaces
            .get(vertex as usize)
            .and_then(|&surface| self.surface_units.get(surface as usize))
            .copied()
            .unwrap_or(NONE)
    }

    /// Split a static index range into authored stretches and unit runs.
    fn scan(&mut self, source: &[u32], range: Range<u32>, out: &mut Vec<Segment>) {
        let end = (range.end as usize).min(source.len()) as u32;
        let mut at = range.start;
        while at + 3 <= end {
            let unit = self.unit_of_vertex(source[at as usize]);
            let mut next = at + 3;
            while next + 3 <= end && self.unit_of_vertex(source[next as usize]) == unit {
                next += 3;
            }
            let run = &source[at as usize..next as usize];
            let complete = unit != NONE && self.units[unit as usize].triangles as usize * 3 == run.len();
            let variant = if complete {
                let variants = &mut self.units[unit as usize].variants;
                match variants.iter().position(|variant| variant.as_slice() == run) {
                    Some(index) => index as u32,
                    None => {
                        variants.push(run.to_vec());
                        (variants.len() - 1) as u32
                    }
                }
            } else {
                NONE
            };
            if complete {
                self.static_runs.insert(at, (unit, variant, next - at));
                out.push(Segment { start: at, count: next - at, unit, variant });
            } else {
                match out.last_mut() {
                    Some(last) if last.unit == NONE && last.start + last.count == at => last.count += next - at,
                    _ => out.push(Segment { start: at, count: next - at, unit: NONE, variant: NONE }),
                }
            }
            at = next;
        }
    }

    fn add_content(&mut self, segments: Vec<Segment>, reference: Ref) -> Option<u32> {
        let mut units = segments.iter().filter(|segment| segment.unit != NONE).map(|segment| segment.unit).collect::<Vec<_>>();
        if units.is_empty() {
            return None;
        }
        units.sort_unstable();
        units.dedup();
        let id = self.contents.len() as u32;
        for &unit in &units {
            self.units[unit as usize].contents.push(id);
        }
        self.contents.push(Content { segments, units, refs: vec![reference], copy: None });
        self.dirty.push(false);
        Some(id)
    }

    /// Find the draws that contain units. Run once after upload and again
    /// after a shader remap rebuilt the batch tables (which restored every
    /// batch to its authored range).
    pub(in crate::renderer) fn bind(&mut self, queue: &wgpu::Queue, world: &mut WorldGpu) {
        for content in self.contents.drain(..) {
            if let Some(copy) = content.copy {
                self.indices.release(copy);
            }
        }
        self.dirty.clear();
        self.dirty_list.clear();
        self.starved.clear();
        self.static_runs.clear();
        for unit in &mut self.units {
            unit.contents.clear();
        }
        let source = Arc::clone(&world.remap_index_source);
        let mut by_range = HashMap::<(u32, u32), u32>::new();
        let mut segments = Vec::new();
        for (full, batches) in [(false, &world.coarse_batches), (true, &world.full_batches)] {
            for (index, batch) in batches.iter().enumerate() {
                if batch.is_inline_entity || batch.full_indexed_range.is_empty() {
                    continue;
                }
                let reference = if full { Ref::Full(index as u32) } else { Ref::Coarse(index as u32) };
                let key = (batch.full_indexed_range.start, batch.full_indexed_range.end);
                if let Some(&id) = by_range.get(&key) {
                    if id != NONE {
                        self.contents[id as usize].refs.push(reference);
                    }
                    continue;
                }
                segments.clear();
                self.scan(&source, batch.full_indexed_range.clone(), &mut segments);
                let id = self.add_content(std::mem::take(&mut segments), reference).unwrap_or(NONE);
                by_range.insert(key, id);
            }
        }
        // AUTO 4 recipes concatenate FULL pieces (no patch or model LOD runs
        // can be inside an HMM draw), whether drawn from FULL's data or from
        // the collapse cache.
        let geometries = world.auto4_geometry_members.len();
        self.geometry_contents = vec![NONE; geometries];
        self.geometry_authored = vec![0..0; geometries];
        self.geometry_in_plan = vec![false; geometries];
        self.last_plan.clear();
        for geometry in 0..geometries {
            segments.clear();
            for &member in &world.auto4_geometry_members[geometry] {
                if let Some(piece) = world.full_batches.get(member) {
                    self.scan(&source, piece.full_indexed_range.clone(), &mut segments);
                }
            }
            if let Some(id) = self.add_content(std::mem::take(&mut segments), Ref::Geometry(geometry as u32)) {
                self.geometry_contents[geometry] = id;
                let variant = world.auto4_geometry_variants[geometry].first().copied();
                if let Some(batch) = variant.and_then(|variant| world.auto4_batches.get(world.auto4_variant_base + variant)) {
                    self.geometry_authored[geometry] = batch.indexed_range.clone();
                }
            }
        }
        for batch in world.coarse_batches.iter_mut().chain(world.full_batches.iter_mut()).chain(world.auto4_batches.iter_mut()) {
            batch.hmm_redirected = false;
        }
        // Resident units keep their vertices; their draws are copied again.
        for id in 0..self.contents.len() {
            if self.contents[id].units.iter().any(|&unit| self.units[unit as usize].blocks.is_some()) {
                self.mark(id as u32);
            }
        }
        self.refresh_dirty(queue, world);
        let units_in_draws = self.units.iter().filter(|unit| !unit.contents.is_empty()).count();
        rverbose!(
            1,
            "[HMM] {} draws contain {units_in_draws} streamable units ({} AUTO 4 recipes)",
            self.contents.len(),
            self.geometry_contents.iter().filter(|&&id| id != NONE).count()
        );
    }

    fn mark(&mut self, content: u32) {
        if !std::mem::replace(&mut self.dirty[content as usize], true) {
            self.dirty_list.push(content);
        }
    }

    fn mark_unit(&mut self, unit: usize) {
        for index in 0..self.units[unit].contents.len() {
            let content = self.units[unit].contents[index];
            self.mark(content);
        }
        self.units[unit].written = 0;
    }

    fn release_blocks(&mut self, unit: usize) {
        if let Some(blocks) = self.units[unit].blocks.take() {
            for block in blocks {
                self.vertices.release(block.vertices);
            }
            self.mark_unit(unit);
        }
    }

    fn refresh_dirty(&mut self, queue: &wgpu::Queue, world: &mut WorldGpu) {
        // Evictions during refresh can dirty more copies. Drain those entries
        // too, or their dirty bits can strand draws that reference reused vertices.
        let mut next = 0;
        while let Some(&id) = self.dirty_list.get(next) {
            next += 1;
            if self.dirty[id as usize] {
                self.refresh(queue, world, id as usize);
            }
        }
        self.dirty_list.clear();
    }

    /// Rebuild one draw's index copy and point its batches at it (or back at
    /// the authored range once no unit in it is resident).
    fn refresh(&mut self, queue: &wgpu::Queue, world: &mut WorldGpu, id: usize) {
        self.refresh_with(queue, world, id, true);
    }

    /// `may_evict`: when the copy does not fit, release the farthest resident
    /// units (the copies share the 192 MiB residency with the vertices) until
    /// it does, as long as they are farther than this draw's nearest relief.
    fn refresh_with(&mut self, queue: &wgpu::Queue, world: &mut WorldGpu, id: usize, may_evict: bool) {
        if let Some(copy) = self.contents[id].copy.take() {
            self.indices.release(copy);
        }
        loop {
            let content = &self.contents[id];
            let drawn = content.refs.iter().any(|reference| match *reference {
                Ref::Geometry(geometry) => self.geometry_drawn(geometry as usize),
                _ => true,
            });
            let nearest = content
                .units
                .iter()
                .map(|&unit| &self.units[unit as usize])
                .filter(|unit| unit.blocks.is_some())
                .map(|unit| unit.distance)
                .min_by(f32::total_cmp);
            let Some(nearest) = nearest.filter(|_| drawn) else {
                break;
            };
            let source = &world.remap_index_source;
            let mut indices = std::mem::take(&mut self.scratch);
            indices.clear();
            for segment in &content.segments {
                let block = (segment.unit != NONE)
                    .then(|| self.units[segment.unit as usize].blocks.as_ref())
                    .flatten()
                    .and_then(|blocks| blocks.get(segment.variant as usize));
                match block {
                    Some(block) => indices.extend_from_slice(&block.indices),
                    None => indices.extend_from_slice(&source[segment.start as usize..(segment.start + segment.count) as usize]),
                }
            }
            let range = u32::try_from(indices.len()).ok().and_then(|count| self.indices.allocate(count));
            if let Some(range) = range {
                queue.write_buffer(&world.index_buffer, u64::from(range.start) * 4, bytemuck::cast_slice(&indices));
                self.contents[id].copy = Some(range);
                self.scratch = indices;
                break;
            }
            self.scratch = indices;
            let victim = may_evict.then(|| self.eviction_candidate(nearest, None)).flatten();
            let Some(victim) = victim else {
                // Stays authored; retried at the next residency evaluation.
                if !self.starved.contains(&(id as u32)) {
                    self.starved.push(id as u32);
                }
                break;
            };
            self.evict_for_space(queue, world, victim, id);
        }
        let copy = self.contents[id].copy.clone();
        for index in 0..self.contents[id].refs.len() {
            let reference = self.contents[id].refs[index];
            match reference {
                Ref::Coarse(batch) => {
                    if let Some(batch) = world.coarse_batches.get_mut(batch as usize) {
                        let authored = batch.full_indexed_range.clone();
                        redirect(queue, &world.cull_records_buffer, &world.indirect_buffer, batch, authored, copy.clone());
                    }
                }
                Ref::Full(batch) => {
                    let index = batch as usize;
                    if let Some(batch) = world.full_batches.get_mut(index) {
                        let authored = batch.full_indexed_range.clone();
                        redirect(queue, &world.cull_records_buffer, &world.indirect_buffer, batch, authored, copy.clone());
                    }
                    if index < world.auto4_variant_base {
                        if let Some(alias) = world.auto4_batches.get_mut(index) {
                            let authored = alias.full_indexed_range.clone();
                            redirect(queue, &world.cull_records_buffer, &world.indirect_buffer, alias, authored, copy.clone());
                        }
                    }
                }
                Ref::Geometry(geometry) => {
                    let authored = self.geometry_authored[geometry as usize].clone();
                    let target = if self.geometry_drawn(geometry as usize) { copy.clone() } else { None };
                    for &variant in &world.auto4_geometry_variants[geometry as usize] {
                        if let Some(batch) = world.auto4_batches.get_mut(world.auto4_variant_base + variant) {
                            redirect(queue, &world.cull_records_buffer, &world.indirect_buffer, batch, authored.clone(), target.clone());
                        }
                    }
                }
            }
        }
        // Also completes any mark queued by an eviction handled synchronously
        // inside this refresh. A later eviction can enqueue this draw again.
        self.dirty[id] = false;
    }

    fn eviction_candidate(&self, distance: f32, keep_unit: Option<usize>) -> Option<usize> {
        // Upstream pumpregions protects residents within hmmdistance plus its
        // optional hysteresis (which defaults to zero). Use the same cutoff.
        let cutoff = distance.max(self.settings[0]);
        self.units
            .iter()
            .enumerate()
            .filter(|(index, unit)| Some(*index) != keep_unit && unit.blocks.is_some() && unit.distance > cutoff)
            .max_by(|(_, a), (_, b)| a.distance.total_cmp(&b.distance))
            .map(|(index, _)| index)
    }

    /// Release a resident unit to make room for nearer relief. It waits (no
    /// rebuild) until the view moves or a unit leaves the keep radius, so a
    /// full residency settles instead of evicting and rebuilding every frame.
    /// Its other draws drop their copies now, which frees their indices.
    fn evict_for_space(&mut self, queue: &wgpu::Queue, world: &mut WorldGpu, victim: usize, current: usize) {
        self.release_blocks(victim);
        self.units[victim].deferred = true;
        self.units[victim].pending = None;
        for index in 0..self.units[victim].contents.len() {
            let other = self.units[victim].contents[index] as usize;
            if other != current {
                self.refresh_with(queue, world, other, false);
            }
        }
    }

    /// AUTO 4 installed, evicted or reset a recipe's collapsed range.
    fn geometry_changed(&mut self, geometry: usize, range: Range<u32>) {
        let Some(&id) = self.geometry_contents.get(geometry) else {
            return;
        };
        if id == NONE {
            return;
        }
        self.geometry_authored[geometry] = range;
        // The frame updates the view distances and active AUTO 4 plan before
        // rebuilding draw copies and choosing any eviction victims.
        self.mark(id);
    }

    fn geometry_drawn(&self, geometry: usize) -> bool {
        self.geometry_in_plan[geometry] && !self.geometry_authored[geometry].is_empty()
    }

    /// Rebuild every resident unit from the current vertices and scale as it stays
    /// in reach. The current projections keep drawing until the replacements land.
    fn rebuild_units(&mut self) {
        for unit in &mut self.units {
            unit.generation = unit.generation.wrapping_add(1);
            unit.pending = None;
            unit.deferred = false;
            unit.stale = unit.blocks.is_some();
        }
        self.residency_eye = None;
    }

    /// r_hmmGlobalScale changed: move every culling bound by the change of the
    /// relief margin, then rebuild.
    fn set_scale(&mut self, queue: &wgpu::Queue, world: &mut WorldGpu, scale: f32) {
        let scale = if scale.is_finite() { scale.clamp(0.0, 8.0) } else { 1.0 };
        if scale == self.scale {
            return;
        }
        let margin = self.unit_margin * scale;
        // Bounds only grow: the old, larger projections stay drawn until replaced,
        // and slightly large bounds cost next to nothing. The next load resets them.
        let delta = margin - self.margin;
        self.scale = scale;
        if delta > 0.0 {
            self.margin = margin;
            let batches = world.coarse_batches.iter_mut()
                .chain(world.full_batches.iter_mut())
                .chain(world.auto4_batches.iter_mut());
            for batch in batches.filter(|batch| !batch.is_inline_entity) {
                for axis in 0..3 {
                    batch.bounds_min[axis] -= delta;
                    batch.bounds_max[axis] += delta;
                }
                // Water never carries relief, and its record keeps its own bounds.
                if batch.source.water {
                    continue;
                }
                let [a, b, c] = batch.bounds_min;
                let [d, e, f] = batch.bounds_max;
                queue.write_buffer(
                    &world.cull_records_buffer,
                    u64::from(batch.cull_index) * std::mem::size_of::<GpuCullRecord>() as u64
                        + std::mem::offset_of!(GpuCullRecord, minimum) as u64,
                    bytemuck::cast_slice(&[a, b, c, 0.0, d, e, f, 0.0]),
                );
            }
            for (surface, &unit) in self.surface_units.iter().enumerate() {
                if unit == NONE {
                    continue;
                }
                if let Some(surface) = world.legacy_dlight_surfaces.get_mut(surface) {
                    for axis in 0..3 {
                        surface.bounds_min[axis] -= delta;
                        surface.bounds_max[axis] += delta;
                    }
                }
            }
            world.legacy_dlight.surfaces_changed();
        }
        self.rebuild_units();
    }

    /// Index copies currently drawn, by their first index (`relief_runs`).
    pub(in crate::renderer) fn drawn_copies(&self) -> HashMap<u32, u32> {
        self.contents.iter().enumerate()
            .filter_map(|(id, content)| content.copy.as_ref().map(|copy| (copy.start, id as u32)))
            .collect()
    }

    /// Index ranges of one copy that hold relief, without its authored triangles.
    pub(in crate::renderer) fn relief_runs(&self, copy: u32) -> Vec<Range<u32>> {
        let mut runs = Vec::<Range<u32>>::new();
        let Some(content) = self.contents.get(copy as usize) else { return runs };
        let Some(mut at) = content.copy.as_ref().map(|copy| copy.start) else { return runs };
        for segment in &content.segments {
            let block = (segment.unit != NONE)
                .then(|| self.units[segment.unit as usize].blocks.as_ref())
                .flatten()
                .and_then(|blocks| blocks.get(segment.variant as usize));
            let count = block.map_or(segment.count, |block| block.indices.len() as u32);
            if block.is_some() {
                match runs.last_mut() {
                    Some(last) if last.end == at => last.end += count,
                    _ => runs.push(at..at + count),
                }
            }
            at += count;
        }
        runs
    }

    /// Distance from the eye to a unit's authored bounds (relief stays within them plus the margin).
    fn bounds_distance(eye: Vec3, min: Vec3, max: Vec3) -> (f32, f32) {
        let near = eye.clamp(min, max).distance(eye);
        let far = (eye - min).abs().max((eye - max).abs()).length();
        (near, far)
    }

    fn step(&mut self, queue: &wgpu::Queue, world: &mut WorldGpu, eye: Vec3, settings: [f32; 2]) {
        // renderlights.cpp: hmmfade = (max(hmmdistance, 0), blend > 0 ? 1/blend : 0),
        // blend = min(max(hmmfadedistance, 0), drawdistance).
        let distance = if settings[0].is_finite() { settings[0].max(0.0) } else { 0.0 };
        let blend = if settings[1].is_finite() { settings[1].max(0.0).min(distance) } else { 0.0 };
        let inverse_blend = if blend > 0.0 { 1.0 / blend } else { 0.0 };
        let previous_distance = self.settings[0];
        let settings_changed = self.settings != [distance, blend];
        self.settings = [distance, blend];

        let mut first_reply = self.worker.receiver.try_recv().ok();
        let moved = self.residency_eye.is_none_or(|last| last.distance(eye) >= STREAM_STEP);
        let evaluate = moved || settings_changed || first_reply.is_some();
        if evaluate {
            self.residency_eye = Some(eye);
            let keep_radius = if distance > 0.0 { distance + PREFETCH * 2.0 } else { -1.0 };
            for index in 0..self.units.len() {
                let unit = &mut self.units[index];
                if unit.contents.is_empty() || unit.failed {
                    continue;
                }
                let near = eye.clamp(unit.bounds_min, unit.bounds_max).distance(eye);
                if unit.blocks.is_some() {
                    if near > distance && unit.distance <= previous_distance {
                        // A previously protected unit can now make room.
                        self.space_freed = true;
                    }
                    if near > keep_radius {
                        unit.pending = None;
                        self.release_blocks(index);
                        self.space_freed = true;
                    }
                }
                self.units[index].distance = near;
            }
            if std::mem::take(&mut self.space_freed) || self.retry_eye.distance(eye) >= RETRY_STEP {
                self.retry_eye = eye;
                for unit in &mut self.units {
                    unit.deferred = false;
                }
            }
        }

        for slot in 0..MAX_REPLIES_PER_FRAME {
            let reply = if slot == 0 { first_reply.take() } else { self.worker.receiver.try_recv().ok() };
            let Some(reply) = reply else {
                break;
            };
            match reply {
                Reply::Built { unit, generation, meshes } => self.accept(queue, world, unit as usize, generation, meshes, distance),
                Reply::Failed { unit, generation, reason, changed } => {
                    let unit = unit as usize;
                    if self.units[unit].pending == Some(generation) {
                        self.units[unit].pending = None;
                    }
                    self.units[unit].failed = true;
                    rverbose!(1, "[HMM] surface {unit} stays authored: {reason}");
                    self.release_blocks(unit);
                    for changed in changed {
                        let entry = &mut self.units[changed];
                        entry.generation = entry.generation.wrapping_add(1);
                        // Rebuild with the new boundary; the old projection stays drawn meanwhile.
                        entry.pending = None;
                        entry.deferred = false;
                        entry.stale = entry.blocks.is_some();
                    }
                    self.residency_eye = None;
                }
            }
        }

        // Residency (upstream pumpregions): request what is within reach, nearest first.
        if evaluate {
            // Draws whose copy did not fit try again (distances changed).
            for id in std::mem::take(&mut self.starved) {
                self.mark(id);
            }
            let request_radius = if distance > 0.0 { distance + PREFETCH } else { -1.0 };
            let mut wanted = Vec::new();
            for (index, unit) in self.units.iter().enumerate() {
                if unit.contents.is_empty() || unit.failed {
                    continue;
                }
                if unit.distance <= request_radius && unit.pending.is_none() && !unit.deferred && (unit.blocks.is_none() || unit.stale) {
                    wanted.push((unit.distance, index));
                }
            }
            wanted.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
            let mut pending = self.units.iter().filter(|unit| unit.pending.is_some()).count();
            for (_, index) in wanted {
                if pending >= MAX_PENDING {
                    break;
                }
                let unit = &self.units[index];
                let mut variants = Vec::with_capacity(unit.variants.len());
                for variant in &unit.variants {
                    let authored = variant
                        .iter()
                        .map(|&vertex| world.static_ao_gpu_vertices.get(vertex as usize).copied())
                        .collect::<Option<Vec<_>>>();
                    match authored {
                        Some(authored) => variants.push(authored),
                        None => break,
                    }
                }
                if variants.len() != unit.variants.len() {
                    self.units[index].failed = true;
                    continue;
                }
                let generation = unit.generation;
                let request = Request { unit: index as u32, generation, scale: self.scale, variants };
                if self.worker.sender.as_ref().is_some_and(|sender| sender.send(request).is_ok()) {
                    self.units[index].pending = Some(generation);
                    pending += 1;
                }
            }
        }

        // AUTO 4 recipes get copies only while their plan draws them.
        if world.auto4_active_plan != self.last_plan {
            self.last_plan.clone_from(&world.auto4_active_plan);
            let mut active = vec![false; self.geometry_in_plan.len()];
            for &batch in &self.last_plan {
                if let Some(&geometry) = batch
                    .checked_sub(world.auto4_variant_base)
                    .and_then(|variant| world.auto4_variant_geometry.get(variant))
                {
                    if let Some(flag) = active.get_mut(geometry) {
                        *flag = true;
                    }
                }
            }
            for geometry in 0..active.len() {
                if active[geometry] != self.geometry_in_plan[geometry] {
                    self.geometry_in_plan[geometry] = active[geometry];
                    let id = self.geometry_contents[geometry];
                    if id != NONE {
                        self.mark(id);
                    }
                }
            }
        }
        self.refresh_dirty(queue, world);
        if evaluate {
            self.report_budget();
        }
        self.prepare_fade(queue, eye, distance, blend, inverse_blend);
    }

    /// One line when the budget state changes (never per frame).
    fn report_budget(&mut self) {
        let waiting = self.units.iter().filter(|unit| unit.deferred && unit.blocks.is_none()).count();
        let state = (waiting, self.starved.len());
        if state == self.reported {
            return;
        }
        self.reported = state;
        if state != (0, 0) {
            println!(
                "[HMM] residency full: {} surfaces wait for the view to move, {} draws keep authored surfaces (vertices {:.0}/{:.0} MiB, draw copies {:.0}/{:.0} MiB)",
                state.0,
                state.1,
                (self.vertices.used * (VERTEX_SIZE + RECORD_SIZE)) as f64 / 1_048_576.0,
                (u64::from(self.layout.vertex_capacity) * (VERTEX_SIZE + RECORD_SIZE)) as f64 / 1_048_576.0,
                (self.indices.used * 4) as f64 / 1_048_576.0,
                (u64::from(self.layout.index_capacity) * 4) as f64 / 1_048_576.0,
            );
        }
    }

    /// Upload one finished unit, making room by evicting farther units.
    fn accept(&mut self, queue: &wgpu::Queue, world: &WorldGpu, unit: usize, generation: u32, meshes: Vec<HmmMesh>, distance: f32) {
        if self.units[unit].pending != Some(generation) {
            return;
        }
        self.units[unit].pending = None;
        if distance <= 0.0 || self.units[unit].distance > distance + PREFETCH * 2.0 {
            return;
        }
        let mut ranges = Vec::with_capacity(meshes.len());
        for mesh in &meshes {
            let count = u32::try_from(mesh.vertices.len()).unwrap_or(u32::MAX);
            let range = loop {
                if let Some(range) = self.vertices.allocate(count) {
                    break Some(range);
                }
                let victim = self.eviction_candidate(self.units[unit].distance, Some(unit));
                let Some(victim) = victim else {
                    break None;
                };
                // It waits until the view moves (see evict_for_space).
                self.release_blocks(victim);
                self.units[victim].deferred = true;
                self.units[victim].pending = None;
            };
            let Some(range) = range else {
                for range in ranges {
                    self.vertices.release(range);
                }
                self.units[unit].deferred = true;
                return;
            };
            ranges.push(range);
        }
        // The per-vertex BSP surface id stream (legacy dlights) covers the pool too.
        let surface = self.units[unit]
            .variants
            .first()
            .and_then(|variant| variant.first())
            .and_then(|&vertex| self.vertex_surfaces.get(vertex as usize))
            .copied()
            .unwrap_or(NONE);
        let mut blocks = Vec::with_capacity(meshes.len());
        for (mesh, range) in meshes.into_iter().zip(ranges) {
            let first = self.layout.vertex_base + range.start;
            queue.write_buffer(&world.vertex_buffer, u64::from(first) * VERTEX_SIZE, bytemuck::cast_slice(&mesh.vertices));
            queue.write_buffer(&self.fade.records, u64::from(range.start) * RECORD_SIZE, bytemuck::cast_slice(&mesh.records));
            let surfaces = vec![surface; mesh.vertices.len()];
            queue.write_buffer(&world.legacy_dlight_surface_id_buffer, u64::from(first) * 4, bytemuck::cast_slice(&surfaces));
            let indices = mesh.indices.iter().map(|&index| first + index).collect();
            blocks.push(Block { vertices: range, indices });
        }
        self.release_blocks(unit);
        self.units[unit].blocks = Some(blocks);
        self.units[unit].stale = false;
        self.mark_unit(unit);
    }

    /// Queue the fade for units whose vertices need it: those in the fade band
    /// when anything changed, and those whose class changed.
    fn prepare_fade(&mut self, queue: &wgpu::Queue, eye: Vec3, distance: f32, blend: f32, inverse_blend: f32) {
        self.dispatch = None;
        let key = [eye.x.to_bits(), eye.y.to_bits(), eye.z.to_bits(), distance.to_bits(), blend.to_bits()];
        let changed = self.fade_key != Some(key);
        self.fade_key = Some(key);
        let mut segments = Vec::<[u32; 2]>::new();
        let mut total = 0_u32;
        for unit in &mut self.units {
            let Some(blocks) = unit.blocks.as_ref() else {
                continue;
            };
            let (near, far) = Self::bounds_distance(eye, unit.bounds_min, unit.bounds_max);
            let class = if blend > 0.0 {
                if far <= distance - blend { 2 } else if near >= distance { 1 } else { 3 }
            } else if far <= distance {
                2
            } else if near > distance {
                1
            } else {
                3
            };
            if unit.written == class && (class != 3 || !changed) {
                continue;
            }
            unit.written = class;
            for block in blocks {
                if segments.len() >= self.fade.segment_capacity {
                    unit.written = 0;
                    break;
                }
                segments.push([block.vertices.start, total]);
                total += block.vertices.end - block.vertices.start;
            }
        }
        if total == 0 {
            return;
        }
        let groups = total.div_ceil(64);
        let groups_x = groups.min(65_535);
        let params = Params {
            eye: eye.to_array(),
            segment_count: segments.len() as u32,
            distance,
            inverse_blend,
            total,
            groups_x,
        };
        queue.write_buffer(&self.fade.params, 0, bytemuck::bytes_of(&params));
        queue.write_buffer(&self.fade.segments, 0, bytemuck::cast_slice(&segments));
        self.dispatch = Some([groups_x, groups.div_ceil(groups_x)]);
    }

    /// Record the fade pass prepared by this frame's `update`.
    pub(in crate::renderer) fn encode(&self, encoder: &mut wgpu::CommandEncoder) {
        let Some([x, y]) = self.dispatch else {
            return;
        };
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("HMM distance fade"), timestamp_writes: None });
        pass.set_pipeline(&self.fade.pipeline);
        pass.set_bind_group(0, &self.fade.group, &[]);
        pass.dispatch_workgroups(x, y, 1);
    }

    /// Legacy dlights redraw static surface runs; a resident unit's run is
    /// replaced by its projected triangles. Returns false for any other run.
    pub(in crate::renderer) fn append_static_run(&self, first: u32, count: u32, out: &mut Vec<u32>) -> bool {
        let Some(&(unit, variant, run)) = self.static_runs.get(&first) else {
            return false;
        };
        if run != count {
            return false;
        }
        let Some(block) = self.units[unit as usize].blocks.as_ref().and_then(|blocks| blocks.get(variant as usize)) else {
            return false;
        };
        out.extend_from_slice(&block.indices);
        true
    }

}

fn redirect(
    queue: &wgpu::Queue,
    records: &wgpu::Buffer,
    indirect: &wgpu::Buffer,
    batch: &mut WorldBatch,
    authored: Range<u32>,
    copy: Option<Range<u32>>,
) {
    let redirected = copy.is_some() && !authored.is_empty();
    let range = if redirected { copy.unwrap_or_default() } else { authored };
    if batch.indexed_range == range && batch.hmm_redirected == redirected {
        return;
    }
    batch.indexed_range = range;
    batch.hmm_redirected = redirected;
    upload_batch_range(queue, records, indirect, batch);
}

impl Fade {
    fn new(device: &wgpu::Device, vertex_buffer: &wgpu::Buffer, layout: &HmmPoolLayout, units: usize) -> Self {
        let shader = crate::renderer::slang_source::no_module(device);
        use crate::renderer::screen_slang::{self, buffer};
        use wgpu::BufferBindingType::{Storage, Uniform};
        // Explicit layout: the Slang route cannot derive one.
        let pipeline_layout = screen_slang::single_group_layout(device, "HMM distance fade", wgpu::ShaderStages::COMPUTE, &[
            buffer(Storage { read_only: true }),
            buffer(Storage { read_only: false }),
            buffer(Uniform),
            buffer(Storage { read_only: true }),
        ]);
        let pipeline = screen_slang::compute(device, screen_slang::ComputeShader::HmmFade, &wgpu::ComputePipelineDescriptor {
            label: Some("HMM distance fade"),
            layout: Some(&pipeline_layout),
            module: &shader,
            entry_point: Some("fade"),
            compilation_options: Default::default(),
            cache: None,
        });
        let records = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("HMM fade records"),
            size: u64::from(layout.vertex_capacity) * RECORD_SIZE,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let params = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("HMM fade parameters"),
            size: std::mem::size_of::<Params>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        // Every unit has at most four light-style copies.
        let segment_capacity = (units * 4).max(64);
        let segments = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("HMM fade segments"),
            size: segment_capacity as u64 * 8,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("HMM fade"),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: records.as_entire_binding() },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: vertex_buffer,
                        offset: u64::from(layout.vertex_base) * VERTEX_SIZE,
                        size: wgpu::BufferSize::new(u64::from(layout.vertex_capacity) * VERTEX_SIZE),
                    }),
                },
                wgpu::BindGroupEntry { binding: 2, resource: params.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 3, resource: segments.as_entire_binding() },
            ],
        });
        Self { pipeline, group, records, params, segments, segment_capacity }
    }
}

/// Per frame, after AUTO 4 and the other LOD updates: stream units, redirect
/// draws and queue the fade. `settings` are `VideoSettings::hmm_relief`.
pub(in crate::renderer) fn update(queue: &wgpu::Queue, world: &mut WorldGpu, eye: Vec3, settings: [f32; 3]) {
    let Some(mut stream) = world.hmm.take() else {
        return;
    };
    let [distance, fade, scale] = settings;
    stream.set_scale(queue, world, scale);
    stream.step(queue, world, eye, [distance, fade]);
    world.hmm = Some(stream);
}

/// Hook for AUTO 4 whenever it points a recipe geometry at a new range.
pub(in crate::renderer) fn auto4_geometry_changed(world: &mut WorldGpu, geometry: usize, range: Range<u32>) {
    let Some(stream) = world.hmm.as_mut() else {
        return;
    };
    stream.geometry_changed(geometry, range);
}

/// Hook after the authored world vertices changed (static AO): resident
/// projections interpolated the old values.
pub(in crate::renderer) fn invalidate_vertices(world: &mut WorldGpu) {
    let Some(stream) = world.hmm.as_mut() else {
        return;
    };
    stream.rebuild_units();
}

/// Hook for rebuilt batch tables (shader remaps).
pub(in crate::renderer) fn rebind(queue: &wgpu::Queue, world: &mut WorldGpu) {
    let Some(mut stream) = world.hmm.take() else {
        return;
    };
    stream.bind(queue, world);
    world.hmm = Some(stream);
}

// hmm.wgsl writes the normal at this word of each vertex.
const _: () = assert!(std::mem::offset_of!(GpuVertex, normal) == NORMAL_WORD as usize * 4);
