//! Visibility pvs.
use crate::renderer::{
    auto4_accept_collapse, scene, Auto4CollapseRequest, Auto4GeometryState, Auto4PlanStats, Camera,
    PreparedPortalPlanBatchRef, PvsMode, WorldBatch, WorldGpu, DrawClass,
};

pub(in crate::renderer) fn visible_batches_by_cluster(
    batches: &[WorldBatch],
    vis: &jka_assets::bsp::Visibility,
) -> Vec<Vec<usize>> {
    // One rayon task per signature word: a batch's 64 cluster bits are read
    // once and only its set bits visited. Each list is still in batch order.
    use rayon::prelude::*;
    let signatures: Vec<&[u64]> = batches.iter().map(|batch| &*batch.source.pvs_signature).collect();
    (0..vis.clusters.div_ceil(64))
        .into_par_iter()
        .flat_map_iter(|word| {
            crate::thread_activity::label_rayon_worker();
            let count = (vis.clusters - word * 64).min(64);
            let used = u64::MAX >> (64 - count);
            let mut lists = vec![Vec::new(); count];
            for (batch_index, signature) in signatures.iter().enumerate() {
                // No signature, or one too short for this cluster: always visible.
                let mut bits = signature.get(word).copied().unwrap_or(u64::MAX) & used;
                while bits != 0 {
                    lists[bits.trailing_zeros() as usize].push(batch_index);
                    bits &= bits - 1;
                }
            }
            lists
        })
        .collect()
}

/// Conservative main-view sky reachability, prepared at map upload / live shader remap.
/// Use the exact FULL PVS pieces when present, not AUTO 4's changing draw plan
/// (or coarse merged stages, whose union can include sky from other rooms).
/// A cluster with no sky source cannot draw an authored BSP sky polygon.
/// The caller still preserves portals, water, reflections, and unknown PVS.
pub(in crate::renderer) fn sky_reachability_by_cluster(
    batches: &[WorldBatch], visible: &[Vec<usize>],
) -> Vec<bool> {
    let sky = batches.iter().map(|batch| {
        !batch.is_inline_entity && batch.source.pipeline.class == DrawClass::Sky
    }).collect::<Vec<_>>();
    sky_reachability_from_mask(&sky, visible)
}

fn sky_reachability_from_mask(sky: &[bool], visible: &[Vec<usize>]) -> Vec<bool> {
    visible.iter().map(|indices| {
        // Missing indices are unexpected; fail open rather than remove sky.
        indices.iter().any(|&index| sky.get(index).copied().unwrap_or(true))
    }).collect()
}

#[cfg(test)]
mod sky_reachability_tests {
    use super::sky_reachability_from_mask;

    #[test]
    fn only_clusters_with_a_sky_source_are_marked() {
        let sky = [false, true, false, true];
        let visible = vec![vec![0, 2], vec![0, 1], vec![2, 3], vec![]];
        assert_eq!(sky_reachability_from_mask(&sky, &visible), [false, true, true, false]);
    }

    #[test]
    fn unexpected_source_indices_fail_open() {
        assert_eq!(sky_reachability_from_mask(&[false], &[vec![37]]), [true]);
    }
}

pub(in crate::renderer) fn update_visibility(
    world: &mut WorldGpu,
    camera: &Camera,
) -> Option<usize> {
    let cluster = world
        .visibility
        .as_ref()
        .and_then(|vis| vis.cluster_at(scene::jka_position(camera.position.to_array())));
    world.last_cluster = Some(cluster);
    cluster
}

/// Select the current cluster's AUTO 4 plan. Steady state is one channel poll
/// and two comparisons; the active list is rebuilt only when the cluster, the
/// areaportal mask, or a finished background collapse changes it.
pub(in crate::renderer) fn refresh_auto4_lazy_collapse(
    queue: &wgpu::Queue,
    world: &mut WorldGpu,
    mode: PvsMode,
    area_mask: Option<[u8; 32]>,
    log: bool,
) {
    if mode != PvsMode::Auto || world.auto4_plan_refs.is_empty() {
        return;
    }
    let plan_id = world
        .last_cluster
        .flatten()
        .and_then(|cluster| world.auto4_plan_by_cluster.get(cluster).copied())
        .filter(|&plan_id| plan_id < world.auto4_plan_refs.len());
    let Some(plan_id) = plan_id else {
        if !world.auto4_active_plan.is_empty() {
            world.auto4_active_plan.clear();
            world.inline_pvs.dirty = true;
            world.active_selection_key = None;
        }
        world.auto4_collapse_cache.current_cluster = None;
        return;
    };
    let cluster = world.last_cluster.flatten().unwrap_or_default();

    let cluster_changed = world.auto4_collapse_cache.current_cluster != Some(cluster);
    let mut changed = cluster_changed || world.auto4_collapse_cache.current_area_mask != area_mask;
    loop {
        let result = match world
            .auto4_collapse_cache
            .worker
            .as_ref()
            .map(|worker| worker.receiver.try_recv())
        {
            Some(Ok(result)) => result,
            _ => break,
        };
        auto4_accept_collapse(queue, world, result, plan_id);
        changed = true;
    }
    if !changed {
        return;
    }
    world.auto4_collapse_cache.current_cluster = Some(cluster);
    world.auto4_collapse_cache.current_area_mask = area_mask;
    // LRU clock: advances per plan change, not per frame.
    world.auto4_collapse_cache.frame = world.auto4_collapse_cache.frame.wrapping_add(1);
    let frame = world.auto4_collapse_cache.frame;

    let refs = std::mem::take(&mut world.auto4_plan_refs[plan_id]);
    let variant_base = world.auto4_variant_base;
    let mut active =
        Vec::with_capacity(refs.len() + variant_base.saturating_sub(world.auto4_always_start));
    let mut stats = Auto4PlanStats::default();
    for reference in &refs {
        let variant = match *reference {
            PreparedPortalPlanBatchRef::Base(index) => {
                if index < variant_base {
                    active.push(index);
                    stats.base_draws += 1;
                }
                continue;
            }
            PreparedPortalPlanBatchRef::Merged(variant) => variant,
        };
        let (Some(members), Some(&geometry)) = (
            world.auto4_variant_members.get(variant),
            world.auto4_variant_geometry.get(variant),
        ) else {
            continue;
        };
        let world_members = members
            .iter()
            .copied()
            .filter(|&member| member < variant_base);

        // A closed areaportal that hides only part of a mixed-area recipe:
        // draw its exact pieces (each area-filtered) until the mask changes.
        let area_split = area_mask.is_some()
            && world
                .auto4_variant_area_mixed
                .get(variant)
                .copied()
                .unwrap_or(false)
            && members.iter().any(|&member| {
                world
                    .full_batches
                    .get(member)
                    .is_some_and(|batch| !batch_area_visible(batch, area_mask.as_ref()))
            });
        if area_split {
            active.extend(world_members);
            stats.area_split_recipes += 1;
            stats.fallback_draws += members.len();
            continue;
        }

        if cluster_changed
            && matches!(
                world.auto4_collapse_cache.states[geometry],
                Auto4GeometryState::Deferred
            )
        {
            world.auto4_collapse_cache.states[geometry] = Auto4GeometryState::Uncached;
        }
        match &mut world.auto4_collapse_cache.states[geometry] {
            Auto4GeometryState::Static => {
                active.push(variant_base + variant);
                stats.physical_draws += 1;
                continue;
            }
            Auto4GeometryState::Ready {
                last_used_frame, ..
            } => {
                *last_used_frame = frame;
                active.push(variant_base + variant);
                stats.physical_draws += 1;
                continue;
            }
            _ => {}
        }
        active.extend(world_members);
        stats.fallback_recipes += 1;
        stats.fallback_draws += members.len();
        if matches!(
            world.auto4_collapse_cache.states[geometry],
            Auto4GeometryState::Uncached
        ) {
            let request = Auto4CollapseRequest {
                geometry,
                members: world.auto4_geometry_members[geometry].clone(),
            };
            let sent = world
                .auto4_collapse_cache
                .worker
                .as_ref()
                .and_then(|worker| worker.sender.as_ref())
                .is_some_and(|sender| sender.try_send(request).is_ok());
            if sent {
                world.auto4_collapse_cache.states[geometry] = Auto4GeometryState::Pending;
                world.auto4_collapse_cache.queued =
                    world.auto4_collapse_cache.queued.saturating_add(1);
            }
        }
    }
    world.auto4_plan_refs[plan_id] = refs;
    active.extend(world.auto4_always_start..variant_base);

    if active != world.auto4_active_plan {
        world.auto4_active_plan = active;
        world.inline_pvs.dirty = true;
        world.active_selection_key = None;
    }
    let stats_changed = stats != world.auto4_collapse_cache.stats;
    world.auto4_collapse_cache.stats = stats;
    if log && (cluster_changed || stats_changed) {
        let cache = &world.auto4_collapse_cache;
        let mib = |indices: u32| f64::from(indices) * 4.0 / (1024.0 * 1024.0);
        rverbose!(
            3,
            "AUTO 4 plan: cluster {cluster} plan {plan_id}: {} real draw(s) [{} recipe + {} single-piece], {} cold recipe(s) + {} area-split recipe(s) -> {} FULL piece draw(s); cache {:.2}/{:.2} MiB, {} queued / {} completed, {} eviction(s), {} oversize",
            stats.physical_draws + stats.base_draws,
            stats.physical_draws,
            stats.base_draws,
            stats.fallback_recipes,
            stats.area_split_recipes,
            stats.fallback_draws,
            mib(cache.used_indices),
            mib(cache.capacity_indices),
            cache.queued,
            cache.completed,
            cache.evictions,
            cache.oversize,
        );
    }
}

pub(in crate::renderer) struct ActiveBatchSelection<'a> {
    pub(in crate::renderer) batches: &'a [WorldBatch],
    pub(in crate::renderer) indices: &'a [usize],
    /// Number of batches in the representation selected for this cluster before
    /// PVS rejection. This keeps cull diagnostics meaningful for hybrid AUTO
    /// modes even though their backing slice contains coarse and full aliases.
    pub(in crate::renderer) candidate_count: usize,
}

/// Only raster selection is filtered: retain offscreen geometry for shadows,
/// reflections and sky-portal views. Storage is reused across camera changes.
#[derive(Default)]
pub(in crate::renderer) struct InlinePvsSelection {
    key: Option<(PvsMode, Option<usize>, Option<[u8; 32]>)>,
    pub(in crate::renderer) dirty: bool,
    indices: Vec<usize>,
    pub(in crate::renderer) area_rejected_count: usize,
}

pub(in crate::renderer) fn refresh_inline_pvs(
    world: &mut WorldGpu, mode: PvsMode, area_mask: Option<&[u8; 32]>,
) {
    if world.inline_models.is_empty() { return; }
    let cluster = if mode == PvsMode::Off { None } else { world.last_cluster.flatten() };
    if cluster.is_none() || world.visibility.is_none() {
        if world.inline_pvs.key.take().is_some() { world.active_selection_key = None; }
        world.inline_pvs.area_rejected_count = 0;
        return; // PVS OFF / unknown view uses the original unfiltered list directly.
    }
    let area_mask = effective_area_mask(world, mode, area_mask).copied();
    let key = (mode, cluster, area_mask);
    let view_changed = world.inline_pvs.key != Some(key);
    let mut changed = view_changed || world.inline_pvs.dirty;
    for model in &mut world.inline_models {
        if !view_changed && !model.pvs_bounds_dirty && model.pvs_visible.is_some() { continue; }
        let mut area_rejected = false;
        let visible = model.uploaded.flatten().is_some_and(|p| p.is_portal_entity)
            || world.visibility.as_ref().is_none_or(|vis| {
                model.coarse_batches.first().and_then(|&i| world.coarse_batches.get(i))
                    .is_none_or(|batch| {
                        // Bounds are Y-up renderer coordinates; the BSP is Z-up.
                        let mins = [batch.bounds_min[0], -batch.bounds_max[2], batch.bounds_min[1]];
                        let maxs = [batch.bounds_max[0], -batch.bounds_min[2], batch.bounds_max[1]];
                        let visible = vis.box_visible(cluster, mins, maxs, area_mask.as_ref());
                        // Distinguish a closed area from a missing PVS bit in
                        // diagnostics. The extra walk occurs only for rejected
                        // bounds when an area mask is present, on cache refresh.
                        area_rejected = !visible && area_mask.is_some()
                            && vis.box_visible(cluster, mins, maxs, None);
                        visible
                    })
            });
        changed |= model.pvs_visible != Some(visible) || model.pvs_area_rejected != area_rejected;
        model.pvs_visible = Some(visible);
        model.pvs_area_rejected = area_rejected;
        model.pvs_bounds_dirty = false;
    }
    if !changed { return; }
    let mut indices = std::mem::take(&mut world.inline_pvs.indices);
    indices.clear();
    let active = unfiltered_active_batch_selection(world, mode);
    let mut area_rejected_count = 0;
    for &index in active.indices {
        let model = world.inline_models.get(active.batches[index].inline_model_slot as usize);
        if model.is_some_and(|model| model.pvs_visible == Some(false)) {
            area_rejected_count += usize::from(model.is_some_and(|model| model.pvs_area_rejected));
        } else {
            indices.push(index);
        }
    }
    world.inline_pvs.indices = indices;
    world.inline_pvs.area_rejected_count = area_rejected_count;
    world.inline_pvs.key = Some(key);
    world.inline_pvs.dirty = false;
    world.active_selection_key = None;
}

pub(in crate::renderer) fn active_batch_selection(
    world: &WorldGpu, mode: PvsMode,
) -> ActiveBatchSelection<'_> {
    let mut active = unfiltered_active_batch_selection(world, mode);
    if world.inline_pvs.key.is_some_and(|key| key.0 == mode && key.1 ==
        if mode == PvsMode::Off { None } else { world.last_cluster.flatten() }) {
        active.indices = &world.inline_pvs.indices;
    }
    active
}

/// The skybox water should fall back to: the one whose sky polygons are in the
/// camera's PVS. `primary_skybox` is only the first sky source in the map, so a
/// multi-sky map (RaceArena: space, bespin, dune, ...) can hand the water
/// another arena's sky. No sky in the PVS (indoors, outside the BSP) keeps
/// the map's primary box. Consumers re-bake their environment only on change.
pub(in crate::renderer) fn water_skybox(
    world: &WorldGpu, mode: PvsMode, area_mask: Option<&[u8; 32]>,
) -> Option<[usize; 6]> {
    let area_mask = effective_area_mask(world, mode, area_mask);
    let active = active_batch_selection(world, mode);
    active.indices.iter()
        .map(|&index| &active.batches[index])
        .filter(|batch| batch.source.pipeline.class == DrawClass::Sky && batch_area_visible(batch, area_mask))
        .find_map(|batch| batch.source.skybox)
        .or(world.primary_skybox)
}

fn unfiltered_active_batch_selection(
    world: &WorldGpu,
    mode: PvsMode,
) -> ActiveBatchSelection<'_> {
    let coarse_all = ActiveBatchSelection {
        batches: &world.coarse_batches,
        indices: &world.coarse_all_batches,
        candidate_count: world.coarse_batches.len(),
    };
    if mode == PvsMode::Off {
        return coarse_all;
    }

    let Some(cluster) = world.last_cluster.flatten() else {
        // Outside the BSP tree or a source with no compiled visibility: render
        // conservatively with the lowest-draw-call representation.
        return coarse_all;
    };
    let Some(coarse_visible) = world.coarse_visible_batches_by_cluster.get(cluster) else {
        return coarse_all;
    };

    let coarse = ActiveBatchSelection {
        batches: &world.coarse_batches,
        indices: coarse_visible,
        candidate_count: world.coarse_batches.len(),
    };
    if mode == PvsMode::Minimal || world.full_batches.is_empty() {
        return coarse;
    }

    let Some(full_visible) = world.full_visible_batches_by_cluster.get(cluster) else {
        return coarse;
    };
    let full = ActiveBatchSelection {
        batches: &world.full_batches,
        indices: full_visible,
        candidate_count: world.full_batches.len(),
    };
    match mode {
        PvsMode::Full => full,
        PvsMode::Auto => {
            if world.auto4_batches.is_empty() || world.auto4_active_plan.is_empty() {
                return full;
            }
            ActiveBatchSelection {
                batches: &world.auto4_batches,
                indices: &world.auto4_active_plan,
                candidate_count: world.auto4_batches.len(),
            }
        }
        PvsMode::Off | PvsMode::Minimal => coarse,
    }
}

pub(in crate::renderer) fn legacy_dlight_batch_selection(
    world: &WorldGpu,
    mode: PvsMode,
) -> ActiveBatchSelection<'_> {
    let coarse_all = ActiveBatchSelection {
        batches: &world.coarse_batches,
        indices: &world.coarse_all_batches,
        candidate_count: world.coarse_batches.len(),
    };
    if mode == PvsMode::Off {
        return coarse_all;
    }
    let Some(cluster) = world.last_cluster.flatten() else {
        return coarse_all;
    };
    let Some(indices) = world.coarse_visible_batches_by_cluster.get(cluster) else {
        return coarse_all;
    };
    // Always use the conservative coarse/PVS representation for this redraw.
    // AUTO/FULL/AUTO4 may reorganize or physically collapse index ranges, but
    // depth-EQUAL guarantees that extra conservative triangles cannot light a
    // pixel the material pass did not actually write. This keeps the dlight
    // pass independent of visibility batching while submitting only the small
    // authored surface runs whose masks are non-zero.
    ActiveBatchSelection {
        batches: &world.coarse_batches,
        indices,
        candidate_count: world.coarse_batches.len(),
    }
}

pub(in crate::renderer) fn effective_area_mask<'a>(
    world: &WorldGpu,
    mode: PvsMode,
    area_mask: Option<&'a [u8; 32]>,
) -> Option<&'a [u8; 32]> {
    if mode == PvsMode::Off || world.last_cluster.flatten().is_none() {
        None
    } else {
        area_mask
    }
}

pub(in crate::renderer) fn area_signature_visible(
    signature: &[u64; 4],
    area_mask: Option<&[u8; 32]>,
) -> bool {
    let Some(area_mask) = area_mask else {
        return true;
    };
    if signature.iter().all(|&word| word == 0) {
        // Unknown/not-applicable area membership remains conservatively visible.
        return true;
    }
    for (word_index, &membership) in signature.iter().enumerate() {
        let start = word_index * 8;
        let closed = u64::from_le_bytes(area_mask[start..start + 8].try_into().unwrap());
        if membership & !closed != 0 {
            return true;
        }
    }
    false
}

pub(in crate::renderer) fn batch_area_visible(
    batch: &WorldBatch,
    area_mask: Option<&[u8; 32]>,
) -> bool {
    area_signature_visible(&batch.source.area_signature, area_mask)
}

pub(in crate::renderer) fn update_active_cull_indices(
    queue: &wgpu::Queue,
    world: &mut WorldGpu,
    mode: PvsMode,
    area_mask: Option<&[u8; 32]>,
    debug_enabled: bool,
) -> bool {
    let cluster_key = if mode == PvsMode::Off {
        None
    } else {
        world.last_cluster.flatten()
    };
    let area_mask = effective_area_mask(world, mode, area_mask);
    let key = (mode, cluster_key, area_mask.copied());
    if world.active_selection_key == Some(key) {
        return false;
    }

    let (indices, debug_reasons) = {
        let active = active_batch_selection(world, mode);
        let indices = active
            .indices
            .iter()
            .filter(|&&batch_index| batch_area_visible(&active.batches[batch_index], area_mask))
            .map(|&batch_index| {
                // Hi-Z occluder class in the top two bits (`gpu_cull.slang`).
                let batch = &active.batches[batch_index];
                let side = crate::renderer::world::ground_occluders::hiz_side(batch).map_or(0, |side| side as u32 + 1);
                batch.cull_index | side << 30
            })
            .collect::<Vec<_>>();
        let debug_reasons = debug_enabled.then(|| {
            let mut reasons = vec![0_u32; world.cull_record_count.max(1)];
            // Anything in the selected representation but absent from the PVS
            // active list was rejected before GPU frustum/Hi-Z culling.
            for batch in active.batches {
                if let Some(reason) = reasons.get_mut(batch.cull_index as usize) {
                    *reason = if world.inline_models.get(batch.inline_model_slot as usize)
                        .is_some_and(|model| model.pvs_area_rejected) { 4 } else { 3 };
                }
            }
            for &batch_index in active.indices {
                let cull_index = active.batches[batch_index].cull_index as usize;
                if let Some(reason) = reasons.get_mut(cull_index) {
                    *reason = if batch_area_visible(&active.batches[batch_index], area_mask) {
                        0
                    } else {
                        4
                    };
                }
            }
            reasons
        });
        (indices, debug_reasons)
    };
    if !indices.is_empty() {
        queue.write_buffer(
            &world.active_cull_indices_buffer,
            0,
            bytemuck::cast_slice(&indices),
        );
    }
    if let Some(reasons) = debug_reasons {
        queue.write_buffer(
            &world.cull_debug_reason_buffer,
            0,
            bytemuck::cast_slice(&reasons),
        );
    }
    world.active_cull_count = u32::try_from(indices.len()).unwrap_or(u32::MAX);
    world.active_selection_key = Some(key);
    true
}
