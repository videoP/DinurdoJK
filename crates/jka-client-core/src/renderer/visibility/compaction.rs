//! Visibility compaction.
use crate::renderer::{
    gpu_vertex_key, mpsc, thread, world_blend_probe_bucket, Arc, AtomicBool, BTreeMap, DrawClass,
    DrawIndexedIndirectArgs, GpuCullRecord, GpuVertex, JoinHandle, Ordering,
    PreparedPortalDrawPlan, PreparedPortalPlanBatchRef, Receiver, WorldBatch, WorldGpu, merged_face_plane, merged_face_runs,
    AUTO4_COLLAPSE_QUEUE_DEPTH,
};

/// Concatenate one AUTO 4 geometry's FULL piece index ranges.
#[derive(Debug)]
pub(in crate::renderer) struct Auto4CollapseRequest {
    pub(in crate::renderer) geometry: usize,
    pub(in crate::renderer) members: Vec<usize>,
}

#[derive(Debug)]
pub(in crate::renderer) struct Auto4CollapseResult {
    pub(in crate::renderer) geometry: usize,
    pub(in crate::renderer) indices: Vec<u32>,
}

pub(in crate::renderer) struct Auto4CollapseWorker {
    pub(in crate::renderer) sender: Option<mpsc::SyncSender<Auto4CollapseRequest>>,
    pub(in crate::renderer) receiver: Receiver<Auto4CollapseResult>,
    pub(in crate::renderer) cancel: Arc<AtomicBool>,
    pub(in crate::renderer) thread: Option<JoinHandle<()>>,
}

impl Auto4CollapseWorker {
    pub(in crate::renderer) fn spawn(
        source_indices: Arc<Vec<u32>>,
        piece_ranges: Arc<Vec<std::ops::Range<u32>>>,
    ) -> Result<Self, String> {
        let (request_tx, request_rx) =
            mpsc::sync_channel::<Auto4CollapseRequest>(AUTO4_COLLAPSE_QUEUE_DEPTH);
        let (result_tx, result_rx) = mpsc::channel::<Auto4CollapseResult>();
        let cancel = Arc::new(AtomicBool::new(false));
        let worker_cancel = Arc::clone(&cancel);
        let thread = thread::Builder::new()
            .name("jka-auto4-collapse".to_owned())
            .spawn(move || {
                while !worker_cancel.load(Ordering::Acquire) {
                    let Ok(request) = request_rx.recv() else {
                        break;
                    };
                    if worker_cancel.load(Ordering::Acquire) {
                        break;
                    }
                    let index_count = request
                        .members
                        .iter()
                        .filter_map(|&member| piece_ranges.get(member))
                        .map(|range| range.end.saturating_sub(range.start) as usize)
                        .sum::<usize>();
                    let mut indices = Vec::with_capacity(index_count);
                    for &member in &request.members {
                        let Some(range) = piece_ranges.get(member) else {
                            continue;
                        };
                        if let Some(slice) =
                            source_indices.get(range.start as usize..range.end as usize)
                        {
                            indices.extend_from_slice(slice);
                        }
                    }
                    if result_tx
                        .send(Auto4CollapseResult {
                            geometry: request.geometry,
                            indices,
                        })
                        .is_err()
                    {
                        break;
                    }
                }
            })
            .map_err(|error| format!("could not start AUTO 4 collapse worker: {error}"))?;
        Ok(Self {
            sender: Some(request_tx),
            receiver: result_rx,
            cancel,
            thread: Some(thread),
        })
    }
}

impl Drop for Auto4CollapseWorker {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Release);
        self.sender.take();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// Residency of one AUTO 4 physical geometry (shared by every stage recipe
/// that draws the same FULL piece ranges).
#[derive(Debug)]
pub(in crate::renderer) enum Auto4GeometryState {
    /// FULL's existing index data already holds this recipe as one run.
    Static,
    Uncached,
    Pending,
    /// Could not fit while every resident geometry was protected by the
    /// current plan. Retry only after entering a different cluster to avoid
    /// rebuild churn on a plan whose working set exceeds the cache.
    Deferred,
    /// Larger than the entire cache; always drawn as its FULL pieces.
    Uncacheable,
    Ready {
        range: std::ops::Range<u32>,
        last_used_frame: u64,
    },
}

/// Per-plan submission statistics, logged when `r_cullDebug` is active.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(in crate::renderer) struct Auto4PlanStats {
    pub(in crate::renderer) physical_draws: usize,
    pub(in crate::renderer) fallback_recipes: usize,
    pub(in crate::renderer) fallback_draws: usize,
    pub(in crate::renderer) area_split_recipes: usize,
    pub(in crate::renderer) base_draws: usize,
}

pub(in crate::renderer) struct Auto4CollapseCache {
    pub(in crate::renderer) worker: Option<Auto4CollapseWorker>,
    pub(in crate::renderer) states: Vec<Auto4GeometryState>,
    pub(in crate::renderer) capacity_indices: u32,
    pub(in crate::renderer) free_ranges: Vec<std::ops::Range<u32>>,
    pub(in crate::renderer) used_indices: u32,
    pub(in crate::renderer) frame: u64,
    pub(in crate::renderer) queued: u64,
    pub(in crate::renderer) completed: u64,
    pub(in crate::renderer) evictions: u64,
    pub(in crate::renderer) oversize: u64,
    pub(in crate::renderer) current_cluster: Option<usize>,
    pub(in crate::renderer) current_area_mask: Option<[u8; 32]>,
    /// Geometries referenced by the current plan; reused scratch so eviction
    /// never allocates.
    pub(in crate::renderer) protected: Vec<bool>,
    pub(in crate::renderer) stats: Auto4PlanStats,
}

impl Auto4CollapseCache {
    pub(in crate::renderer) fn new(states: Vec<Auto4GeometryState>) -> Self {
        let geometry_count = states.len();
        Self {
            worker: None,
            states,
            capacity_indices: 0,
            free_ranges: Vec::new(),
            used_indices: 0,
            frame: 0,
            queued: 0,
            completed: 0,
            evictions: 0,
            oversize: 0,
            current_cluster: None,
            current_area_mask: None,
            protected: vec![false; geometry_count],
            stats: Auto4PlanStats::default(),
        }
    }

    pub(in crate::renderer) fn allocate(&mut self, count: u32) -> Option<std::ops::Range<u32>> {
        let slot = self
            .free_ranges
            .iter()
            .position(|range| range.end.saturating_sub(range.start) >= count)?;
        let start = self.free_ranges[slot].start;
        let end = start.checked_add(count)?;
        if end == self.free_ranges[slot].end {
            self.free_ranges.remove(slot);
        } else {
            self.free_ranges[slot].start = end;
        }
        self.used_indices = self.used_indices.saturating_add(count);
        Some(start..end)
    }

    pub(in crate::renderer) fn release(&mut self, range: std::ops::Range<u32>) {
        self.used_indices = self
            .used_indices
            .saturating_sub(range.end.saturating_sub(range.start));
        self.free_ranges.push(range);
        self.free_ranges.sort_unstable_by_key(|range| range.start);
        let mut merged = Vec::<std::ops::Range<u32>>::with_capacity(self.free_ranges.len());
        for range in self.free_ranges.drain(..) {
            if let Some(last) = merged.last_mut() {
                if last.end >= range.start {
                    last.end = last.end.max(range.end);
                    continue;
                }
            }
            merged.push(range);
        }
        self.free_ranges = merged;
    }
}

pub(in crate::renderer) struct IndexedGeometryBuilder<'a> {
    pub(in crate::renderer) source: &'a [GpuVertex],
    pub(in crate::renderer) source_triangle_surfaces: &'a [u32],
    pub(in crate::renderer) vertices: Vec<GpuVertex>,
    pub(in crate::renderer) legacy_dlight_surface_ids: Vec<u32>,
    // A shared geometric vertex may belong to different authored BSP surfaces.
    // Keep those identities distinct so the Legacy-only flat surface-id stream
    // remains exact without enlarging GpuVertex for every renderer mode.
    // `intern`'s open-addressing table of indices into `vertices`
    // (`u32::MAX` = empty). Map loads number everything in `batch_ranges`.
    #[cfg(test)]
    table: Vec<u32>,
    #[cfg(test)]
    table_mask: usize,
    pub(in crate::renderer) indices: Vec<u32>,
    pub(in crate::renderer) cache: BTreeMap<(u32, u32, u32), std::ops::Range<u32>>,
    pub(in crate::renderer) source_to_index: Vec<Option<u32>>,
}

impl<'a> IndexedGeometryBuilder<'a> {
    pub(in crate::renderer) fn new(
        source: &'a [GpuVertex],
        source_triangle_surfaces: &'a [u32],
    ) -> Self {
        // At most one entry per source vertex, so this keeps the load under 2/3.
        #[cfg(test)]
        let slots = (source.len() * 3 / 2).max(16).next_power_of_two();
        Self {
            source,
            source_triangle_surfaces,
            vertices: Vec::new(),
            legacy_dlight_surface_ids: Vec::new(),
            #[cfg(test)]
            table: vec![u32::MAX; slots],
            #[cfg(test)]
            table_mask: slots - 1,
            indices: Vec::new(),
            cache: BTreeMap::new(),
            source_to_index: vec![None; source.len()],
        }
    }

    /// One vertex at a time; `batch_ranges` must number a map the same way.
    #[cfg(test)]
    pub(in crate::renderer) fn intern(&mut self, vertex: GpuVertex, surface_id: u32) -> u32 {
        use std::hash::Hasher;
        let key = gpu_vertex_key(&vertex);
        let mut words = [0_u32; 16];
        words[..15].copy_from_slice(&key);
        words[15] = surface_id;
        let mut hasher = crate::scene::FoldHasher::default();
        hasher.write(bytemuck::cast_slice(&words));
        let mut slot = hasher.finish() as usize & self.table_mask;
        loop {
            let existing = self.table[slot];
            if existing == u32::MAX {
                break;
            }
            let candidate = existing as usize;
            if self.legacy_dlight_surface_ids[candidate] == surface_id
                && gpu_vertex_key(&self.vertices[candidate]) == key
            {
                return existing;
            }
            slot = (slot + 1) & self.table_mask;
        }
        let index = u32::try_from(self.vertices.len()).unwrap_or(u32::MAX);
        self.vertices.push(vertex);
        self.legacy_dlight_surface_ids.push(surface_id);
        self.table[slot] = index;
        index
    }

    /// Index ranges of a whole list of source ranges, for a builder that is
    /// still empty. Equal vertices share one number, given in first-visit order.
    pub(in crate::renderer) fn batch_ranges(
        &mut self, batches: impl Iterator<Item = std::ops::Range<u32>>,
    ) -> Vec<std::ops::Range<u32>> {
        use rayon::prelude::*;
        use std::hash::Hasher;
        const SHARDS: usize = 64;
        assert!(self.vertices.is_empty() && self.indices.is_empty() && self.cache.is_empty());
        // Distinct source ranges in first-seen order, with their index runs.
        let mut runs = Vec::<std::ops::Range<usize>>::new();
        let mut index_count = 0_u32;
        let ranges = batches.map(|range| {
            let key = (range.start, range.end, 0_u32);
            self.cache.entry(key).or_insert_with(|| {
                let run = key.0 as usize..key.1 as usize;
                let start = index_count;
                index_count = index_count.saturating_add(u32::try_from(run.len()).unwrap_or(u32::MAX));
                runs.push(run);
                start..index_count
            }).clone()
        }).collect();
        // Source vertices in first-visit order.
        let source = self.source;
        let mut visited = vec![false; source.len()];
        let mut order = Vec::<u32>::with_capacity(source.len());
        for run in &runs {
            for index in run.clone() {
                if !std::mem::replace(&mut visited[index], true) { order.push(index as u32); }
            }
        }
        drop(visited);
        let surfaces = self.source_triangle_surfaces;
        let words = |index: u32| {
            let mut words = [0_u32; 16];
            words[..15].copy_from_slice(&gpu_vertex_key(&source[index as usize]));
            words[15] = surfaces.get(index as usize / 3).copied().unwrap_or(u32::MAX);
            words
        };
        let hashes = order.par_iter().map(|&index| {
            let mut hasher = crate::scene::FoldHasher::default();
            hasher.write(bytemuck::cast_slice(&words(index)));
            hasher.finish()
        }).collect::<Vec<u64>>();
        // Equal vertices share a hash, so a shard sees all of them, in order:
        // each entry resolves to the earliest equal position.
        let matched = (0..SHARDS).into_par_iter().map(|shard| {
            crate::thread_activity::label_rayon_worker();
            let positions = hashes.iter().enumerate()
                .filter(|(_, hash)| (*hash >> 58) as usize == shard)
                .map(|(position, _)| position as u32).collect::<Vec<_>>();
            let mask = (positions.len() * 3 / 2).max(16).next_power_of_two() - 1;
            let mut table = vec![u32::MAX; mask + 1];
            positions.into_iter().filter_map(|position| {
                let hash = hashes[position as usize];
                let mut slot = hash as usize & mask;
                loop {
                    let first = table[slot];
                    if first == u32::MAX {
                        table[slot] = position;
                        return None;
                    }
                    if hashes[first as usize] == hash
                        && words(order[first as usize]) == words(order[position as usize])
                    {
                        return Some((position, first));
                    }
                    slot = (slot + 1) & mask;
                }
            }).collect::<Vec<_>>()
        }).collect::<Vec<_>>();
        let mut first_of = (0..order.len() as u32).collect::<Vec<_>>();
        for (position, first) in matched.into_iter().flatten() { first_of[position as usize] = first; }
        // Number the first occurrences in order, chunk by chunk, then their repeats.
        const CHUNK: usize = 1 << 15;
        let is_first = |(position, first): (usize, &u32)| *first as usize == position;
        let mut next = 0_u32;
        let bases = first_of.par_chunks(CHUNK).enumerate()
            .map(|(chunk, firsts)| firsts.iter().enumerate()
                .filter(|&(offset, first)| is_first((chunk * CHUNK + offset, first))).count() as u32)
            .collect::<Vec<_>>().into_iter()
            .map(|count| { let base = next; next += count; base }).collect::<Vec<_>>();
        let mut first_numbers = vec![0_u32; order.len()];
        first_numbers.par_chunks_mut(CHUNK).zip(first_of.par_chunks(CHUNK)).zip(bases).enumerate()
            .for_each(|(chunk, ((numbers, firsts), mut number))| {
                for (offset, (slot, first)) in numbers.iter_mut().zip(firsts).enumerate() {
                    if is_first((chunk * CHUNK + offset, first)) { *slot = number; number += 1; }
                }
            });
        let unique = first_of.par_iter().enumerate().filter(|&entry| is_first(entry))
            .map(|(position, _)| position as u32).collect::<Vec<_>>();
        for (&index, &first) in order.iter().zip(&first_of) {
            self.source_to_index[index as usize] = Some(first_numbers[first as usize]);
        }
        let source_to_index = &self.source_to_index;
        self.indices = vec![0; index_count as usize];
        let mut slices = Vec::with_capacity(runs.len());
        let mut rest = &mut self.indices[..];
        for run in runs {
            let (slice, tail) = std::mem::take(&mut rest).split_at_mut(run.len());
            slices.push((slice, run));
            rest = tail;
        }
        slices.into_par_iter().for_each(|(slice, run)| for (value, index) in slice.iter_mut().zip(run) {
            *value = source_to_index[index].expect("visited source vertex");
        });
        let (vertices, surface_ids) = rayon::join(
            || unique.par_iter().map(|&position| source[order[position as usize] as usize]).collect(),
            || unique.par_iter().map(|&position| words(order[position as usize])[15]).collect(),
        );
        self.vertices = vertices;
        self.legacy_dlight_surface_ids = surface_ids;
        ranges
    }

    pub(in crate::renderer) fn append_indices(&mut self, values: &[u32]) -> std::ops::Range<u32> {
        let start = u32::try_from(self.indices.len()).unwrap_or(u32::MAX);
        self.indices.extend_from_slice(values);
        let end = u32::try_from(self.indices.len()).unwrap_or(u32::MAX);
        start..end
    }

    #[cfg(test)]
    pub(in crate::renderer) fn batch_range(&mut self, batch: &crate::renderer::DrawBatch) -> std::ops::Range<u32> {
        let key = (batch.vertices.start, batch.vertices.end, 0u32);
        if let Some(range) = self.cache.get(&key) {
            return range.clone();
        }

        let start = batch.vertices.start as usize;
        let end = batch.vertices.end as usize;
        let source = self.source;
        let mut values = Vec::with_capacity(end.saturating_sub(start));
        for source_index in start..end {
            // FULL pieces re-cover the coarse batches' source vertices. A source
            // index always interns to the same result, so repeat visits reuse it
            // instead of hashing the vertex again.
            let known = self.source_to_index.get(source_index).copied().flatten();
            let index = match known {
                Some(index) => index,
                None => {
                    let surface_id = self
                        .source_triangle_surfaces
                        .get(source_index / 3)
                        .copied()
                        .unwrap_or(u32::MAX);
                    let index = self.intern(source[source_index], surface_id);
                    if let Some(slot) = self.source_to_index.get_mut(source_index) {
                        *slot = Some(index);
                    }
                    index
                }
            };
            values.push(index);
        }
        let range = self.append_indices(&values);
        self.cache.insert(key, range.clone());
        range
    }
}

pub(in crate::renderer) struct Auto4Instance {
    pub(in crate::renderer) batches: Vec<WorldBatch>,
    pub(in crate::renderer) variant_base: usize,
    pub(in crate::renderer) always_start: usize,
    pub(in crate::renderer) variant_members: Vec<Vec<usize>>,
    pub(in crate::renderer) variant_geometry: Vec<usize>,
    pub(in crate::renderer) variant_area_mixed: Vec<bool>,
    pub(in crate::renderer) geometry_members: Vec<Vec<usize>>,
    pub(in crate::renderer) geometry_variants: Vec<Vec<usize>>,
    pub(in crate::renderer) geometry_states: Vec<Auto4GeometryState>,
}

/// Instantiate AUTO 4's map-worker recipes against the uploaded FULL pieces.
/// FULL batches are aliased as-is (they are the exact cold fallback); every
/// recipe gets one batch with FULL's bind state and its own cull record.
/// Recipes whose pieces are already one run in FULL's index data draw from
/// that run immediately and never touch the collapse cache.
pub(in crate::renderer) fn instantiate_portal_draw_plans(
    plan: &PreparedPortalDrawPlan,
    members: crate::scene::PortalPlanMembers,
    full_batches: &[WorldBatch],
    inline_full_start: usize,
    cull_records: &mut Vec<GpuCullRecord>,
    initial_indirect: &mut Vec<DrawIndexedIndirectArgs>,
    // HMM relief margin (0 without mesh relief): recipe bounds come from authored
    // positions, like the FULL pieces' bounds that upload widened.
    bounds_margin: f32,
) -> Option<Auto4Instance> {
    if plan.plan_by_cluster.is_empty() || full_batches.is_empty() {
        return None;
    }
    use rayon::prelude::*;
    let piece_count = plan.piece_count.min(inline_full_start);
    let world_piece = |member: usize| member < piece_count;

    let geometry_ranges = members
        .geometries
        .par_iter()
        .map(|members| {
            let mut run: Option<std::ops::Range<u32>> = None;
            for &member in members {
                if !world_piece(member) {
                    return None;
                }
                let range = &full_batches[member].indexed_range;
                match &mut run {
                    None => run = Some(range.clone()),
                    Some(run) if run.end == range.start => run.end = range.end,
                    Some(_) => return None,
                }
            }
            run
        })
        .collect::<Vec<_>>();
    let geometry_states = geometry_ranges
        .iter()
        .map(|range| {
            if range.is_some() {
                Auto4GeometryState::Static
            } else {
                Auto4GeometryState::Uncached
            }
        })
        .collect::<Vec<_>>();

    // A precomputed AUTO-4 draw spans multiple FULL pieces. Apply the plane
    // test only if *every* piece has one matching eligible plane; never
    // inherit the representative's plane for mixed geometry. Depends only on
    // the geometry, so it is merged once and shared by its variants.
    let empty_runs: Arc<[crate::renderer::FacePlaneRun]> = Arc::from([]);
    let geometry_faces = members
        .geometries
        .par_iter()
        .map(|members| {
            if members.iter().all(|&member| world_piece(member) && member < full_batches.len()) {
                // One non-empty member with its own runs: merging would only
                // copy them (offsets start at 0), so share that allocation.
                if let [member] = members[..] {
                    let piece = &full_batches[member];
                    if !piece.face_cull_runs.is_empty() && piece.indexed_range.end > piece.indexed_range.start {
                        return (
                            merged_face_plane(std::iter::once(&piece.face_cull_plane)),
                            Arc::clone(&piece.face_cull_runs),
                        );
                    }
                }
                (
                    merged_face_plane(members.iter().map(|&member| &full_batches[member].face_cull_plane)),
                    Arc::from(merged_face_runs(members.iter().map(|&member| &full_batches[member]))),
                )
            } else {
                ([0.0; 4], Arc::clone(&empty_runs))
            }
        })
        .collect::<Vec<_>>();

    // Exact capacity: WorldBatch is large, and growing by doubling left up to
    // half of a ~33 MB allocation unused for the whole map (ctf4).
    let mut batches = Vec::with_capacity(full_batches.len() + plan.variants.len());
    batches.par_extend(full_batches.par_iter().cloned());
    let variant_base = batches.len();
    let mut geometry_variants = vec![Vec::new(); plan.geometries.len()];
    for (index, variant) in plan.variants.iter().enumerate() {
        geometry_variants[variant.geometry].push(index);
    }
    let first_cull_index = cull_records.len();
    let no_signature: Arc<[u64]> = Arc::from([]);
    batches.par_extend(plan.variants.par_iter().enumerate().map(|(index, variant)| {
        let mut batch = full_batches[plan.recipe_piece(variant, inline_full_start)].clone();
        (batch.face_cull_plane, batch.face_cull_runs) = geometry_faces
            .get(variant.geometry)
            .cloned()
            .unwrap_or(([0.0; 4], Arc::clone(&empty_runs)));
        batch.indexed_range = geometry_ranges[variant.geometry].clone().unwrap_or(0..0);
        batch.full_indexed_range = batch.indexed_range.clone();
        batch.patch_geometry = None;
        batch.source.pvs_signature = Arc::clone(&no_signature);
        batch.source.area_signature = variant.area_signature;
        batch.is_inline_entity = false;
        batch.ocean_pool = None;
        batch.ocean_owners = 0;
        // A recipe may claim a river only if all of its exact FULL pieces do.
        let members = &members.geometries[variant.geometry];
        let owner = members.first().and_then(|&i| full_batches.get(i)).and_then(|b| b.river_owner);
        batch.river_owner = owner.filter(|&id| members.iter().all(|&i| full_batches.get(i).is_some_and(|b| b.river_owner == Some(id))));
        batch.river_replaced = false;
        batch.lava_owned = !members.is_empty() && members.iter().all(|&i| full_batches.get(i).is_some_and(|b| b.lava_owned));
        batch.slime_owned = !members.is_empty() && members.iter().all(|&i| full_batches.get(i).is_some_and(|b| b.slime_owned));
        batch.under_sea = members.iter().any(|&i| full_batches.get(i).is_some_and(|b| b.under_sea));
        batch.compact_group = None;
        batch.bounds_min = variant.bounds_min.map(|value| value - bounds_margin);
        batch.bounds_max = variant.bounds_max.map(|value| value + bounds_margin);
        batch.cull_index = u32::try_from(first_cull_index + index).unwrap_or(u32::MAX);
        batch
    }));
    cull_records.reserve(plan.variants.len());
    initial_indirect.reserve(plan.variants.len());
    for batch in &batches[variant_base..] {
        let index_count = batch
            .indexed_range
            .end
            .saturating_sub(batch.indexed_range.start);
        cull_records.push(GpuCullRecord {
            minimum: [
                batch.bounds_min[0],
                batch.bounds_min[1],
                batch.bounds_min[2],
                0.0,
            ],
            maximum: [
                batch.bounds_max[0],
                batch.bounds_max[1],
                batch.bounds_max[2],
                0.0,
            ],
            draw: [
                index_count,
                batch.indexed_range.start,
                u32::from(batch.source.pipeline.class == DrawClass::Sky),
                0,
            ],
            compact: [u32::MAX, 0, 0, 0],
            face_plane: batch.face_cull_plane,
        });
        initial_indirect.push(DrawIndexedIndirectArgs {
            index_count,
            instance_count: 1,
            first_index: batch.indexed_range.start,
            base_vertex: 0,
            first_instance: 0,
        });
    }

    Some(Auto4Instance {
        batches,
        variant_base,
        always_start: piece_count,
        variant_members: members.variants,
        variant_geometry: plan
            .variants
            .iter()
            .map(|variant| variant.geometry)
            .collect(),
        variant_area_mixed: plan
            .variants
            .iter()
            .map(|variant| variant.area_mixed)
            .collect(),
        geometry_members: members.geometries,
        geometry_variants,
        geometry_states,
    })
}

pub(in crate::renderer) fn auto4_upload_variant_record(
    queue: &wgpu::Queue,
    world: &WorldGpu,
    batch_index: usize,
) {
    let Some(batch) = world.auto4_batches.get(batch_index) else {
        return;
    };
    // Recipe batches are never compacted: each one is a single real draw.
    let record = GpuCullRecord {
        minimum: [
            batch.bounds_min[0],
            batch.bounds_min[1],
            batch.bounds_min[2],
            0.0,
        ],
        maximum: [
            batch.bounds_max[0],
            batch.bounds_max[1],
            batch.bounds_max[2],
            0.0,
        ],
        draw: [
            batch
                .indexed_range
                .end
                .saturating_sub(batch.indexed_range.start),
            batch.indexed_range.start,
            u32::from(batch.source.pipeline.class == DrawClass::Sky),
            (u32::from(!batch.is_inline_entity && world.material_debug.entries
                .get(batch.source.material_debug_index as usize)
                .is_some_and(|entry| entry.name.starts_with("models/"))) << 2)
                | (u32::from(batch.source.pipeline.class == DrawClass::Transparent) << 3)
                | (world_blend_probe_bucket(batch.source.pipeline) << 5)
                | (u32::from(batch.source.water) << 8),
        ],
        compact: [u32::MAX, 0, 0, 0],
        face_plane: batch.face_cull_plane,
    };
    queue.write_buffer(
        &world.cull_records_buffer,
        u64::from(batch.cull_index) * std::mem::size_of::<GpuCullRecord>() as u64,
        bytemuck::bytes_of(&record),
    );
}

/// Point every recipe that draws `geometry` at `range` (empty = not resident).
pub(in crate::renderer) fn auto4_set_geometry_range(
    queue: &wgpu::Queue,
    world: &mut WorldGpu,
    geometry: usize,
    range: std::ops::Range<u32>,
) {
    let variants = std::mem::take(&mut world.auto4_geometry_variants[geometry]);
    for &variant in &variants {
        let batch_index = world.auto4_variant_base.saturating_add(variant);
        if let Some(batch) = world.auto4_batches.get_mut(batch_index) {
            batch.indexed_range = range.clone();
        }
        auto4_upload_variant_record(queue, world, batch_index);
    }
    world.auto4_geometry_variants[geometry] = variants;
    // A recipe holding streamed HMM surfaces draws an index copy instead.
    crate::renderer::world::hmm::auto4_geometry_changed(world, geometry, range);
}

/// Flag the geometries referenced by `plan_id` so eviction keeps them.
pub(in crate::renderer) fn auto4_mark_protected(world: &mut WorldGpu, plan_id: usize) {
    let cache = &mut world.auto4_collapse_cache;
    cache.protected.fill(false);
    let Some(refs) = world.auto4_plan_refs.get(plan_id) else {
        return;
    };
    for reference in refs {
        if let PreparedPortalPlanBatchRef::Merged(variant) = *reference {
            if let Some(&geometry) = world.auto4_variant_geometry.get(variant) {
                cache.protected[geometry] = true;
            }
        }
    }
}

pub(in crate::renderer) fn auto4_evict_lru_geometry(
    queue: &wgpu::Queue,
    world: &mut WorldGpu,
) -> bool {
    let cache = &world.auto4_collapse_cache;
    let victim = cache
        .states
        .iter()
        .enumerate()
        .filter_map(|(geometry, state)| match state {
            Auto4GeometryState::Ready {
                last_used_frame, ..
            } if !cache.protected[geometry] => Some((geometry, *last_used_frame)),
            _ => None,
        })
        .min_by_key(|(_, last_used_frame)| *last_used_frame)
        .map(|(geometry, _)| geometry);
    let Some(victim) = victim else {
        return false;
    };
    let old = std::mem::replace(
        &mut world.auto4_collapse_cache.states[victim],
        Auto4GeometryState::Uncached,
    );
    let Auto4GeometryState::Ready { range, .. } = old else {
        return false;
    };
    if let Some(shitter) = world.shitter_slope_cache.as_mut() {
        shitter.forget_collapsed(range.start);
    }
    world.auto4_collapse_cache.release(range);
    world.auto4_collapse_cache.evictions = world.auto4_collapse_cache.evictions.saturating_add(1);
    auto4_set_geometry_range(queue, world, victim, 0..0);
    true
}

/// Upload one finished physical collapse and switch its recipes to it.
pub(in crate::renderer) fn auto4_accept_collapse(
    queue: &wgpu::Queue,
    world: &mut WorldGpu,
    mut result: Auto4CollapseResult,
    plan_id: usize,
) {
    let geometry = result.geometry;
    if !matches!(
        world.auto4_collapse_cache.states.get(geometry),
        Some(Auto4GeometryState::Pending)
    ) {
        return;
    }
    let count = u32::try_from(result.indices.len()).unwrap_or(u32::MAX);
    if count == 0 || count > world.auto4_collapse_cache.capacity_indices {
        if count != 0 {
            world.auto4_collapse_cache.oversize =
                world.auto4_collapse_cache.oversize.saturating_add(1);
        }
        world.auto4_collapse_cache.states[geometry] = Auto4GeometryState::Uncacheable;
        return;
    }
    let mut range = world.auto4_collapse_cache.allocate(count);
    if range.is_none() {
        auto4_mark_protected(world, plan_id);
        while range.is_none() {
            if !auto4_evict_lru_geometry(queue, world) {
                break;
            }
            range = world.auto4_collapse_cache.allocate(count);
        }
    }
    let Some(range) = range else {
        world.auto4_collapse_cache.states[geometry] = Auto4GeometryState::Deferred;
        return;
    };
    // Recipes containing patches (including mixed patch/compiled-model ones)
    // use patch LOD's padded layout; compiled-model-only recipes are packed.
    if !world.patch_lod.collapse(geometry, &world.auto4_geometry_members[geometry], &world.full_batches,
        &world.bsp_model_lod, &mut result.indices)
        && world.bsp_model_lod.has_recipe(geometry)
    {
        result.indices.clear();
        let members = &world.auto4_geometry_members[geometry];
        for &member in members {
            let batch = &world.full_batches[member];
            if world.bsp_model_lod.append_batch_indices(&batch.full_indexed_range, false, &mut result.indices) { continue; }
            let original = world.bsp_model_lod.source_indices().expect("BSP LOD immutable indices");
            result.indices.extend_from_slice(&original[batch.full_indexed_range.start as usize..batch.full_indexed_range.end as usize]);
        }
    }
    if !result.indices.is_empty() {
        queue.write_buffer(
            &world.index_buffer,
            u64::from(range.start) * std::mem::size_of::<u32>() as u64,
            bytemuck::cast_slice(&result.indices),
        );
    }
    // AUTO4 reuses GPU index-cache address ranges as the viewer moves. When a
    // ShitteR-only slope cache exists, classify this actual collapsed geometry
    // once at installation, not during the subsequent frame/draw path.
    if crate::renderer::collision_world_only() {
        let WorldGpu { shitter_slope_cache, static_ao_gpu_vertices, inline_models, .. } = &mut *world;
        if let Some(cache) = shitter_slope_cache.as_mut() {
            cache.cache_collapsed(range.start, &result.indices, |vertex_index| {
                if let Some(vertex) = static_ao_gpu_vertices.get(vertex_index as usize) {
                    return Some(vertex.position);
                }
                inline_models.iter().find_map(|model| vertex_index.checked_sub(model.gpu_vertex_start)
                    .and_then(|offset| model.base.get(offset as usize).map(|vertex| vertex.position)))
            });
        }
    }
    let active_range = range.start..range.start+result.indices.len() as u32;
    world.patch_lod.note_collapse(geometry,range.clone(),result.indices.len() as u64*4);
    world.bsp_model_lod.note_collapse(geometry, range.clone());
    world.auto4_collapse_cache.states[geometry] = Auto4GeometryState::Ready {
        range: range.clone(),
        last_used_frame: world.auto4_collapse_cache.frame,
    };
    world.auto4_collapse_cache.completed = world.auto4_collapse_cache.completed.saturating_add(1);
    auto4_set_geometry_range(queue, world, geometry, active_range);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Map upload numbers vertices in parallel; it must match one-by-one interning.
    #[test]
    fn batch_ranges_match_serial_interning() {
        // 40k triangles over few distinct vertices, so repeats cross every chunk.
        let source = (0..120_000_u32).map(|index| {
            let mut vertex: GpuVertex = bytemuck::Zeroable::zeroed();
            vertex.position = [(index.wrapping_mul(2_654_435_761) >> 19) as f32, (index / 40_000) as f32, 0.0];
            vertex
        }).collect::<Vec<_>>();
        let surfaces = (0..39_000_u32).map(|triangle| triangle % 7).collect::<Vec<_>>();
        // Out of order, overlapping, repeated and empty ranges.
        let ranges = [60_000..120_000, 0..30_000, 60_000..120_000, 9_000..9_000, 15_000..75_000, 0..3];

        let mut serial = IndexedGeometryBuilder::new(&source, &surfaces);
        let expected = ranges.iter().map(|range| {
            let start = serial.indices.len() as u32;
            let key = (range.start, range.end, 0);
            if let Some(known) = serial.cache.get(&key) { return known.clone(); }
            for index in range.clone().map(|index| index as usize) {
                let surface = surfaces.get(index / 3).copied().unwrap_or(u32::MAX);
                let number = serial.intern(source[index], surface);
                serial.source_to_index[index] = Some(number);
                serial.indices.push(number);
            }
            let known = start..serial.indices.len() as u32;
            serial.cache.insert(key, known.clone());
            known
        }).collect::<Vec<_>>();

        let mut builder = IndexedGeometryBuilder::new(&source, &surfaces);
        assert_eq!(builder.batch_ranges(ranges.iter().cloned()), expected);
        assert_eq!(builder.indices, serial.indices);
        assert_eq!(builder.source_to_index, serial.source_to_index);
        assert_eq!(builder.legacy_dlight_surface_ids, serial.legacy_dlight_surface_ids);
        assert_eq!(builder.cache, serial.cache);
        assert_eq!(bytemuck::cast_slice::<_, u8>(&builder.vertices), bytemuck::cast_slice::<_, u8>(&serial.vertices));
    }
}
