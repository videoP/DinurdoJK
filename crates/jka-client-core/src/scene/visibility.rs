//! Visibility.
use crate::scene::{
    jka_position, BTreeMap, BTreeSet, DrawBatch, DrawClass, FoldHasher, GpuVertex, HashMap,
    PipelineKey, PreparedMap, PreparedPortalDrawPlan, PreparedPortalGeometry,
    PreparedPortalMergedVariant, PreparedPortalPlanBatchRef, Range, Visibility,
};
use rayon::prelude::*;

pub(in crate::scene) fn pvs_signature(vis: &Visibility, target_clusters: &[usize]) -> Vec<u64> {
    vis.pvs_signature(target_clusters)
}

pub(in crate::scene) fn portal_batch_visible_from_cluster(
    source: &DrawBatch,
    cluster: usize,
) -> bool {
    if source.pvs_signature.is_empty() {
        return true;
    }
    source
        .pvs_signature
        .get(cluster / 64)
        .is_some_and(|word| word & (1_u64 << (cluster % 64)) != 0)
}

/// Pieces AUTO 4 keeps as individual draws: promoted/authored water and planar
/// mirror stages are replaced or special-cased per piece by the renderer.
/// Everything else (including blended and sky stages) collapses within its
/// MINIMAL batch, which preserves MINIMAL's primitive order exactly.
pub(in crate::scene) fn auto4_collapsible(source: &DrawBatch) -> bool {
    !source.water
        && !source.water_primary
        && source.authored_ocean.is_none()
        && !source.planar_reflection
        && !source.planar_environment_candidate
}

/// Opaque/alpha-tested pieces are order-free under the depth test, so the
/// audit's ideal may merge them across MINIMAL batches by draw state.
pub(in crate::scene) fn auto4_merge_safe(source: &DrawBatch) -> bool {
    matches!(source.pipeline.class, DrawClass::Opaque | DrawClass::Mask)
        && auto4_collapsible(source)
}

/// For each FULL piece, the MINIMAL batch (same material stage, geometry
/// range containing the piece) that owns it. `None` keeps the piece as an
/// individual draw.
pub(in crate::scene) fn auto4_piece_owners(
    coarse: &[DrawBatch],
    full: &[DrawBatch],
) -> Vec<Option<usize>> {
    // All stages of one coarse geometry share one vertex range and are pushed
    // consecutively, in stage order.
    let mut order = (0..coarse.len()).collect::<Vec<_>>();
    order.sort_by_key(|&index| (coarse[index].vertices.start, index));
    let mut groups = Vec::<(Range<u32>, Vec<usize>)>::new();
    for index in order {
        let range = coarse[index].vertices.clone();
        if range.is_empty() {
            continue;
        }
        match groups.last_mut() {
            Some((last, stages)) if *last == range => stages.push(index),
            _ => groups.push((range, vec![index])),
        }
    }

    let mut owners = vec![None; full.len()];
    let mut stage = 0usize;
    for (index, piece) in full.iter().enumerate() {
        stage = if index > 0 && full[index - 1].vertices == piece.vertices {
            stage + 1
        } else {
            0
        };
        if piece.vertices.is_empty() {
            continue;
        }
        let Some(group) = groups
            .partition_point(|(range, _)| range.start <= piece.vertices.start)
            .checked_sub(1)
        else {
            continue;
        };
        let (range, stages) = &groups[group];
        if piece.vertices.end > range.end {
            continue;
        }
        owners[index] = stages
            .get(stage)
            .copied()
            .filter(|&owner| draw_batches_share_state(&coarse[owner], piece))
            .or_else(|| {
                stages
                    .iter()
                    .copied()
                    .find(|&owner| draw_batches_share_state(&coarse[owner], piece))
            });
    }
    owners
}

pub fn auto4_source_bounds(
    source: &DrawBatch,
    vertices: &[GpuVertex],
) -> ([f32; 3], [f32; 3]) {
    let start = usize::try_from(source.vertices.start).unwrap_or(usize::MAX);
    let end = usize::try_from(source.vertices.end)
        .unwrap_or(usize::MAX)
        .min(vertices.len());
    if start >= end {
        return ([0.0; 3], [0.0; 3]);
    }
    let mut minimum = [f32::INFINITY; 3];
    let mut maximum = [f32::NEG_INFINITY; 3];
    for vertex in &vertices[start..end] {
        // Camera-facing quads store their center/long-axis midpoint instead of
        // their visible corners. Expand conservatively in all dimensions so
        // AUTO4/GPU frustum culling cannot remove a visible billboard edge.
        let billboard_radius = if source.pipeline.auto_sprite && vertex.normal[2] == -1337.0 {
            vertex.normal[0].hypot(vertex.normal[1])
        } else if source.pipeline.auto_sprite2 && vertex.lightmap_uv[1] == -1337.0 {
            vertex.lightmap_uv[0].abs()
        } else if source.pipeline.auto_sprite2 && vertex.normal[2] > 2048.0 {
            (vertex.normal[2] - 8192.0).abs()
        } else {
            0.0
        };
        for axis in 0..3 {
            minimum[axis] = minimum[axis].min(vertex.position[axis] - billboard_radius);
            maximum[axis] = maximum[axis].max(vertex.position[axis] + billboard_radius);
        }
    }
    if !source.deforms.is_empty() {
        let (lo, hi) = source.deforms.bounds();
        for axis in 0..3 {
            minimum[axis] += lo[axis];
            maximum[axis] += hi[axis];
        }
    }
    if source.foliage_wind {
        for axis in 0..3 {
            minimum[axis] -= crate::foliage::BOUNDS_PADDING;
            maximum[axis] += crate::foliage::BOUNDS_PADDING;
        }
    }
    (minimum, maximum)
}

pub(in crate::scene) fn auto4_union_bounds(
    a_min: [f32; 3],
    a_max: [f32; 3],
    b_min: [f32; 3],
    b_max: [f32; 3],
) -> ([f32; 3], [f32; 3]) {
    let mut minimum = a_min;
    let mut maximum = a_max;
    for axis in 0..3 {
        minimum[axis] = minimum[axis].min(b_min[axis]);
        maximum[axis] = maximum[axis].max(b_max[axis]);
    }
    (minimum, maximum)
}

pub fn draw_batches_share_state(a: &DrawBatch, b: &DrawBatch) -> bool {
    // AUTO 4 and the renderer's multi-draw compactor must use one authoritative
    // compatibility test: a representative bind group/pipeline is only valid
    // when every draw-relevant field below matches.
    if a.planar_reflection
        || b.planar_reflection
        || a.planar_environment_candidate
        || b.planar_environment_candidate
    {
        return false;
    }
    a.authored_sort_priority == b.authored_sort_priority
        && a.force_sight_only == b.force_sight_only
        && a.acid_slime == b.acid_slime
        && a.thermal_lava == b.thermal_lava
        && a.weather_ground_overlay == b.weather_ground_overlay
        && a.under_lightmap == b.under_lightmap
        && a.seabed == b.seabed
        && a.deep_snow == b.deep_snow
        && a.pipeline == b.pipeline
        && a.foliage_wind == b.foliage_wind
        && a.texture == b.texture
        && a.legacy_srgb_overlay == b.legacy_srgb_overlay
        && a.additive_companions.len() == b.additive_companions.len()
        && a.additive_companions.iter().zip(&b.additive_companions)
            .all(|(a, b)| draw_batches_share_state(a, b)
                && a.thermal_source_stage == b.thermal_source_stage)
        && a.animation == b.animation
        && a.texture_is_lightmap == b.texture_is_lightmap
        && a.texture_is_white == b.texture_is_white
        && a.normal_texture == b.normal_texture
        && a.roughness_texture == b.roughness_texture
        && a.height_texture == b.height_texture
        && a.metallic_texture == b.metallic_texture
        && a.specular_texture == b.specular_texture
        && a.emissive_texture == b.emissive_texture
        && a.height_from_alpha == b.height_from_alpha
        && a.rmo_packed == b.rmo_packed
        && a.rmo_specular_alpha == b.rmo_specular_alpha
        && a.normal_scale == b.normal_scale
        && a.roughness_override == b.roughness_override
        && a.specular_reflectance == b.specular_reflectance
        && a.parallax_depth == b.parallax_depth
        && a.lightmap == b.lightmap
        && a.lightstyle_slot == b.lightstyle_slot
        && a.modulate_lightmap == b.modulate_lightmap
        && a.baked_sky_overlay == b.baked_sky_overlay
        && a.dlight_in_lightmap_stage == b.dlight_in_lightmap_stage
        && a.vertex_lit == b.vertex_lit
        && a.tc_gen == b.tc_gen
        && a.tc_mods == b.tc_mods
        && a.rgb_gen == b.rgb_gen
        && a.alpha_gen == b.alpha_gen
        && a.color == b.color
        && a.alpha_cutoff == b.alpha_cutoff
        && a.shader_time_offset == b.shader_time_offset
        && a.shader_clamp_time == b.shader_clamp_time
        && a.deforms == b.deforms
        && a.no_picmip == b.no_picmip
        && a.authored_environment_composite == b.authored_environment_composite
        && a.fog == b.fog
        && a.fog_plane == b.fog_plane
        && a.fog_only == b.fog_only
        && a.fog_is_global == b.fog_is_global
        && a.fog_color_override == b.fog_color_override
        && a.blend_local_fog_in_stage == b.blend_local_fog_in_stage
        && a.legacy_additive_only == b.legacy_additive_only
        && a.global_fog_post_eligible == b.global_fog_post_eligible
        && a.skybox == b.skybox
}

/// Numbers distinct values in first-seen order. The values stay with the caller,
/// which compares candidates by id, so no key is ever cloned.
#[derive(Default)]
struct Interner {
    newest: HashMap<u64, u32, std::hash::BuildHasherDefault<FoldHasher>>,
    /// Previous id with the same hash, or `u32::MAX`.
    older: Vec<u32>,
}

impl Interner {
    fn find(&self, hash: u64, same: impl Fn(usize) -> bool) -> Option<usize> {
        let mut id = self.newest.get(&hash).copied().unwrap_or(u32::MAX);
        while id != u32::MAX {
            if same(id as usize) {
                return Some(id as usize);
            }
            id = self.older[id as usize];
        }
        None
    }

    /// Give the next id to a value `find` did not know.
    fn push(&mut self, hash: u64) {
        let id = self.older.len() as u32;
        self.older.push(self.newest.insert(hash, id).unwrap_or(u32::MAX));
    }
}

fn fold_hash<T: std::hash::Hash + ?Sized>(value: &T) -> u64 {
    use std::hash::Hasher;
    let mut hasher = FoldHasher::default();
    value.hash(&mut hasher);
    hasher.finish()
}

/// Draw lists of the 64 clusters covered by one PVS word.
struct PlanWord {
    /// One range of `refs` per cluster.
    clusters: Vec<Range<usize>>,
    refs: Vec<PreparedPortalPlanBatchRef>,
    /// Recipes not known yet: slot in `refs`, hash, range of `members`.
    unresolved: Vec<(usize, u64, Range<usize>)>,
    members: Vec<usize>,
    known_hits: usize,
}

struct PlanScratch {
    visible: Vec<Vec<u32>>,
    members_by_owner: Vec<Vec<usize>>,
    slots: Vec<PlanSlot>,
}

#[derive(Clone, Copy)]
enum PlanSlot {
    Base(usize),
    Owner(usize),
}

impl PlanScratch {
    fn new(owners: usize) -> Self {
        Self {
            visible: vec![Vec::new(); 64],
            members_by_owner: vec![Vec::new(); owners],
            slots: Vec::new(),
        }
    }
}

fn group_plan_word(
    word: usize,
    cluster_count: usize,
    full: &[DrawBatch],
    owners: &[Option<usize>],
    variant_members: &[Vec<usize>],
    variant_lookup: &Interner,
    scratch: &mut PlanScratch,
) -> PlanWord {
    let clusters = (cluster_count - word * 64).min(64);
    let in_range = u64::MAX >> (64 - clusters);
    // Pieces visible from each cluster, ascending by piece index (the order the
    // grouping below must see them in).
    for list in &mut scratch.visible {
        list.clear();
    }
    for (index, piece) in full.iter().enumerate() {
        let mut bits = in_range
            & if piece.pvs_signature.is_empty() {
                u64::MAX
            } else {
                piece.pvs_signature.get(word).copied().unwrap_or(0)
            };
        while bits != 0 {
            scratch.visible[bits.trailing_zeros() as usize].push(index as u32);
            bits &= bits - 1;
        }
    }

    let mut out = PlanWord {
        clusters: Vec::with_capacity(clusters),
        refs: Vec::new(),
        unresolved: Vec::new(),
        members: Vec::new(),
        known_hits: 0,
    };
    let PlanScratch { visible, members_by_owner, slots } = scratch;
    for visible in &visible[..clusters] {
        // Pieces are in MINIMAL submission order, so first-touch order of each
        // owner reproduces MINIMAL's draw order exactly.
        slots.clear();
        for &index in visible {
            let index = index as usize;
            match owners[index] {
                Some(owner) if auto4_collapsible(&full[index]) => {
                    let list = &mut members_by_owner[owner];
                    if list.is_empty() {
                        slots.push(PlanSlot::Owner(owner));
                    }
                    list.push(index);
                }
                _ => slots.push(PlanSlot::Base(index)),
            }
        }
        let first = out.refs.len();
        for &slot in slots.iter() {
            let owner = match slot {
                PlanSlot::Base(index) => {
                    out.refs.push(PreparedPortalPlanBatchRef::Base(index));
                    continue;
                }
                PlanSlot::Owner(owner) => owner,
            };
            let members = &mut members_by_owner[owner];
            if let [only] = members[..] {
                out.refs.push(PreparedPortalPlanBatchRef::Base(only));
            } else {
                let hash = fold_hash(&members[..]);
                if let Some(id) = variant_lookup.find(hash, |id| variant_members[id] == *members) {
                    out.known_hits += 1;
                    out.refs.push(PreparedPortalPlanBatchRef::Merged(id));
                } else {
                    let start = out.members.len();
                    out.members.extend_from_slice(members);
                    out.unresolved.push((out.refs.len(), hash, start..out.members.len()));
                    // Replaced with its number before anyone reads it.
                    out.refs.push(PreparedPortalPlanBatchRef::Merged(usize::MAX));
                }
            }
            members.clear();
        }
        out.clusters.push(first..out.refs.len());
    }
    out
}

struct RecipeDetails {
    ranges: Vec<(u32, u32)>,
    ranges_hash: u64,
    contiguous: bool,
    index_count: usize,
    area_signature: [u64; 4],
    area_mixed: bool,
    bounds: ([f32; 3], [f32; 3]),
}

impl RecipeDetails {
    fn of(members: &[usize], full: &[DrawBatch], bounds: &[([f32; 3], [f32; 3])]) -> Self {
        let ranges = members
            .iter()
            .map(|&member| (full[member].vertices.start, full[member].vertices.end))
            .collect::<Vec<_>>();
        let first_area = full[members[0]].area_signature;
        let mut area_signature = [0_u64; 4];
        let mut area_mixed = false;
        let mut merged = bounds[members[0]];
        for &member in members {
            let signature = full[member].area_signature;
            area_mixed |= signature != first_area;
            for (word, value) in area_signature.iter_mut().zip(signature) {
                *word |= value;
            }
            merged = auto4_union_bounds(merged.0, merged.1, bounds[member].0, bounds[member].1);
        }
        Self {
            ranges_hash: fold_hash(&ranges[..]),
            contiguous: ranges.windows(2).all(|pair| pair[0].1 == pair[1].0),
            index_count: ranges.iter().map(|&(start, end)| end.saturating_sub(start) as usize).sum(),
            ranges,
            area_signature,
            area_mixed,
            bounds: merged,
        }
    }
}

/// Build AUTO 4's immutable cluster -> draw-recipe table while the map is still
/// on the CPU preparation path. For each camera cluster the exact PVS-visible
/// FULL pieces are regrouped under the MINIMAL batch that owns them, so a warm
/// plan issues exactly MINIMAL's draws, in MINIMAL's order, with only visible
/// geometry. Recipes are deduplicated globally; each unique member list maps to
/// one physical index recipe shared by every stage of the same surfaces.
pub(in crate::scene) fn build_prepared_portal_draw_plan<F>(
    coarse: &[DrawBatch],
    full: &[DrawBatch],
    visibility: &Visibility,
    vertices: &[GpuVertex],
    mut progress: F,
) -> PreparedPortalDrawPlan
where
    F: FnMut(u32),
{
    let cluster_count = visibility.clusters;
    if cluster_count == 0 || full.is_empty() {
        return PreparedPortalDrawPlan::default();
    }

    let owners = auto4_piece_owners(coarse, full);
    let bounds = full
        .par_iter()
        .map(|piece| {
            crate::thread_activity::label_rayon_worker();
            auto4_source_bounds(piece, vertices)
        })
        .collect::<Vec<_>>();

    let mut variant_members = Vec::<Vec<usize>>::new();
    let mut variant_lookup = Interner::default();
    let mut plans = Vec::<Vec<PreparedPortalPlanBatchRef>>::new();
    let mut plan_lookup = Interner::default();
    let mut plan_by_cluster = Vec::with_capacity(cluster_count);
    let mut reused_variant_hits = 0usize;
    let mut reused_plan_hits = 0usize;
    // Keep loading-screen traffic bounded on maps with hundreds/thousands of
    // clusters while still providing smooth enough progress feedback.
    let progress_stride = cluster_count.div_ceil(128).max(1);

    // Grouping, hashing and lookups of already known lists run on rayon, one
    // PVS word (64 clusters) per task. New recipes and plans get their numbers
    // afterwards in cluster order, so the result never depends on scheduling.
    // Working a few words at a time bounds the memory held by unmerged lists.
    const WORDS_PER_ROUND: usize = 32;
    let words = cluster_count.div_ceil(64);
    for first_word in (0..words).step_by(WORDS_PER_ROUND) {
        let round = first_word..(first_word + WORDS_PER_ROUND).min(words);
        let mut grouped = round
            .into_par_iter()
            .map_init(
                || PlanScratch::new(coarse.len()),
                |scratch, word| {
                    crate::thread_activity::label_rayon_worker();
                    group_plan_word(
                        word, cluster_count, full, &owners, &variant_members, &variant_lookup, scratch,
                    )
                },
            )
            .collect::<Vec<_>>();

        for group in &mut grouped {
            reused_variant_hits += group.known_hits;
            for (slot, hash, range) in std::mem::take(&mut group.unresolved) {
                let members = &group.members[range];
                let known = variant_lookup.find(hash, |id| variant_members[id] == members);
                let variant = known.unwrap_or(variant_members.len());
                if known.is_some() {
                    reused_variant_hits += 1;
                } else {
                    variant_members.push(members.to_vec());
                    variant_lookup.push(hash);
                }
                group.refs[slot] = PreparedPortalPlanBatchRef::Merged(variant);
            }
        }

        let looked_up = grouped
            .par_iter()
            .map(|group| {
                group
                    .clusters
                    .iter()
                    .map(|range| {
                        let refs = &group.refs[range.clone()];
                        let hash = fold_hash(refs);
                        (hash, plan_lookup.find(hash, |id| plans[id] == refs))
                    })
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>();
        for (group, looked_up) in grouped.iter().zip(looked_up) {
            for (range, (hash, known)) in group.clusters.iter().zip(looked_up) {
                let refs = &group.refs[range.clone()];
                let known = known.or_else(|| plan_lookup.find(hash, |id| plans[id] == refs));
                plan_by_cluster.push(known.unwrap_or(plans.len()));
                if known.is_some() {
                    reused_plan_hits += 1;
                } else {
                    plans.push(refs.to_vec());
                    plan_lookup.push(hash);
                }
                let completed = plan_by_cluster.len();
                if completed == cluster_count || completed % progress_stride == 0 {
                    progress(u32::try_from(completed).unwrap_or(u32::MAX));
                }
            }
        }
    }

    // Everything else about a recipe depends only on its own member list.
    let details = variant_members
        .par_iter()
        .map(|members| {
            crate::thread_activity::label_rayon_worker();
            RecipeDetails::of(members, full, &bounds)
        })
        .collect::<Vec<_>>();
    let mut variants = Vec::<PreparedPortalMergedVariant>::with_capacity(variant_members.len());
    let mut geometries = Vec::<PreparedPortalGeometry>::new();
    let mut geometry_ranges = Vec::<Vec<(u32, u32)>>::new();
    let mut geometry_lookup = Interner::default();
    let mut packed_index_count = 0usize;
    for (members, details) in variant_members.into_iter().zip(details) {
        let geometry = geometry_lookup
            .find(details.ranges_hash, |id| geometry_ranges[id] == details.ranges)
            .unwrap_or_else(|| {
                if !details.contiguous {
                    packed_index_count += details.index_count;
                }
                geometries.push(PreparedPortalGeometry {
                    members: members.clone(),
                    contiguous: details.contiguous,
                });
                geometry_ranges.push(details.ranges);
                geometry_lookup.push(details.ranges_hash);
                geometries.len() - 1
            });
        variants.push(PreparedPortalMergedVariant {
            representative: members[0],
            members,
            geometry,
            area_signature: details.area_signature,
            area_mixed: details.area_mixed,
            bounds_min: details.bounds.0,
            bounds_max: details.bounds.1,
        });
    }

    PreparedPortalDrawPlan {
        variants,
        geometries,
        plans,
        plan_by_cluster,
        piece_count: full.len(),
        packed_index_count,
        reused_variant_hits,
        reused_plan_hits,
    }
}

/// Audit probe: makes a stage equal to any other that differs only in which
/// textures and lightmap page it binds. Which slots are filled still counts.
fn ignore_textures(batch: &mut DrawBatch) {
    for slot in [
        &mut batch.texture,
        &mut batch.legacy_srgb_overlay,
        &mut batch.normal_texture,
        &mut batch.roughness_texture,
        &mut batch.height_texture,
        &mut batch.metallic_texture,
        &mut batch.specular_texture,
        &mut batch.emissive_texture,
        &mut batch.lightmap,
    ] {
        *slot = slot.map(|_| 0);
    }
    for companion in &mut batch.additive_companions {
        ignore_textures(companion);
    }
}

/// Offline AUTO 4 audit for `--validate-map`. For every camera cluster it
/// compares MINIMAL, FULL, the current AUTO 4 recipe and the ideal recipe
/// (exact PVS-visible FULL pieces rebatched purely by draw-state class), and
/// attributes every AUTO 4 draw above the ideal to the rule that caused it.
/// `world_program` is the renderer's identity for the program a stage draws with.
pub fn auto4_audit_lines(map: &PreparedMap, world_program: impl Fn(&DrawBatch) -> u64) -> Vec<String> {
    let plan = &map.portal_draw_plan;
    let cluster_count = plan.plan_by_cluster.len();
    if cluster_count == 0 {
        return vec!["AUTO 4 audit: no compiled PVS / no AUTO 4 plan".into()];
    }
    let tris =
        |batch: &DrawBatch| u64::from(batch.vertices.end.saturating_sub(batch.vertices.start) / 3);

    // Global draw-state class ids, shared by FULL and portal pieces so "ideal"
    // and "current" are measured against the renderer's own compatibility key.
    fn classify(batch: &DrawBatch, reps: &mut Vec<DrawBatch>) -> usize {
        if let Some(id) = reps
            .iter()
            .position(|rep| draw_batches_share_state(rep, batch))
        {
            id
        } else {
            reps.push(batch.clone());
            reps.len() - 1
        }
    }
    let mut reps = Vec::<DrawBatch>::new();
    let full_class = map
        .pvs_batches
        .iter()
        .map(|b| classify(b, &mut reps))
        .collect::<Vec<_>>();
    let class_count = reps.len();
    // Relaxed keys for "what if the binding model changed": lightmap page moved
    // into a texture array (lightmap ignored), and fully bindless materials
    // (only the fixed-function PipelineKey remains).
    let mut reps_nolm = Vec::<DrawBatch>::new();
    let full_class_nolm = map
        .pvs_batches
        .iter()
        .map(|b| {
            let mut probe = b.clone();
            probe.lightmap = None;
            classify(&probe, &mut reps_nolm)
        })
        .collect::<Vec<_>>();
    let mut pipelines = Vec::<PipelineKey>::new();
    let full_pipeline = map
        .pvs_batches
        .iter()
        .map(|b| {
            pipelines
                .iter()
                .position(|p| *p == b.pipeline)
                .unwrap_or_else(|| {
                    pipelines.push(b.pipeline);
                    pipelines.len() - 1
                })
        })
        .collect::<Vec<_>>();
    // Merge ceilings if textures came from an array. "textures only": every other
    // material setting still has to match. "same program": settings come from a
    // per-material table, and one draw still runs one shader program.
    let mut reps_textures = Vec::<DrawBatch>::new();
    let full_textures = map
        .pvs_batches
        .iter()
        .map(|b| {
            let mut probe = b.clone();
            ignore_textures(&mut probe);
            classify(&probe, &mut reps_textures)
        })
        .collect::<Vec<_>>();
    let mut programs = Vec::new();
    let full_program = map
        .pvs_batches
        .iter()
        .map(|b| {
            let id = (
                world_program(b),
                b.force_sight_only,
                b.foliage_wind,
                b.acid_slime,
                b.thermal_lava,
                (b.seabed, b.deep_snow),
                b.weather_ground_overlay,
                b.under_lightmap,
            );
            programs.iter().position(|p| *p == id).unwrap_or_else(|| {
                programs.push(id);
                programs.len() - 1
            })
        })
        .collect::<Vec<_>>();

    #[derive(Default, Clone, Copy)]
    struct Sum {
        draws: u64,
        tris: u64,
        max_draws: u64,
        max_tris: u64,
    }
    impl Sum {
        fn add(&mut self, draws: u64, tris: u64) {
            self.draws += draws;
            self.tris += tris;
            self.max_draws = self.max_draws.max(draws);
            self.max_tris = self.max_tris.max(tris);
        }
    }
    let mut minimal = Sum::default();
    let mut minimal_mergeable = 0u64;
    let mut full = Sum::default();
    let mut auto4_warm = Sum::default();
    let mut auto4_cold = Sum::default();
    let mut ideal = Sum::default();
    let mut ideal_nolm = 0u64;
    let mut ideal_bindless = Sum::default();
    let mut textures_only = Sum::default();
    let mut same_program = Sum::default();
    let (mut over_minimal, mut over_ideal) = (0u64, 0u64);
    // Ideal recipe memory: unique (class, visible FULL piece set) pairs that
    // are not "everything in this class", and how many are one contiguous run.
    let mut ideal_recipes = BTreeSet::<(usize, Vec<usize>)>::new();
    let class_full_members = {
        let mut members = vec![Vec::<usize>::new(); class_count];
        for (index, &class) in full_class.iter().enumerate() {
            if auto4_merge_safe(&map.pvs_batches[index]) {
                members[class].push(index);
            }
        }
        members
    };
    let mut worst = (0u64, 0usize);
    let mut rows = Vec::<(usize, [u64; 11])>::new();
    // Per cluster: IDEAL draws with a lightmap texture array, with bindless
    // materials, and MINIMAL's unmergeable draws (for JKA_AUDIT_POS).
    let mut relaxed_by_cluster = Vec::<[u64; 3]>::with_capacity(cluster_count);

    for cluster in 0..cluster_count {
        let visible = |b: &DrawBatch| portal_batch_visible_from_cluster(b, cluster);
        // MINIMAL: every coarse batch with any visible piece, full index range.
        let (mut min_draws, mut min_tris, mut min_unmergeable) = (0u64, 0u64, 0u64);
        for batch in map.batches.iter().filter(|b| visible(b)) {
            min_draws += 1;
            min_tris += tris(batch);
            if !auto4_merge_safe(batch) {
                min_unmergeable += 1;
            }
        }
        minimal.add(min_draws, min_tris);
        minimal_mergeable += min_draws - min_unmergeable;

        // FULL + IDEAL. IDEAL = exact visible FULL pieces; opaque/mask merged by
        // draw-state class (order-free under depth test), everything else kept
        // at MINIMAL's one-draw-per-coarse-batch order with only visible pieces.
        let mut full_by_class = vec![Vec::<usize>::new(); class_count];
        let mut nolm = BTreeSet::<usize>::new();
        let mut bindless = BTreeSet::<usize>::new();
        let mut textures = BTreeSet::<usize>::new();
        let mut program = BTreeSet::<usize>::new();
        let (mut full_draws, mut full_tris) = (0u64, 0u64);
        for (index, batch) in map
            .pvs_batches
            .iter()
            .enumerate()
            .filter(|(_, b)| visible(b))
        {
            full_draws += 1;
            full_tris += tris(batch);
            if auto4_merge_safe(batch) {
                full_by_class[full_class[index]].push(index);
                nolm.insert(full_class_nolm[index]);
                bindless.insert(full_pipeline[index]);
                textures.insert(full_textures[index]);
                program.insert(full_program[index]);
            }
        }
        full.add(full_draws, full_tris);
        let merge_classes = full_by_class.iter().filter(|m| !m.is_empty()).count() as u64;
        let ideal_draws = merge_classes + min_unmergeable;
        ideal.add(ideal_draws, full_tris);
        ideal_nolm += nolm.len() as u64 + min_unmergeable;
        ideal_bindless.add(bindless.len() as u64 + min_unmergeable, 0);
        textures_only.add(textures.len() as u64 + min_unmergeable, 0);
        same_program.add(program.len() as u64 + min_unmergeable, 0);
        relaxed_by_cluster.push([
            nolm.len() as u64 + min_unmergeable,
            bindless.len() as u64 + min_unmergeable,
            min_unmergeable,
        ]);
        for (class, members) in full_by_class.into_iter().enumerate() {
            if !members.is_empty() && members != class_full_members[class] {
                ideal_recipes.insert((class, members));
            }
        }

        // Current AUTO 4 recipe for this cluster. Warm = one draw per ref;
        // cold = members drawn individually until a non-contiguous recipe's
        // physical index range has been built.
        let refs = &plan.plans[plan.plan_by_cluster[cluster]];
        let (mut warm, mut cold, mut a4_tris) = (0u64, 0u64, 0u64);
        for reference in refs {
            warm += 1;
            let members: &[usize] = match reference {
                PreparedPortalPlanBatchRef::Base(index) => std::slice::from_ref(index),
                PreparedPortalPlanBatchRef::Merged(variant) => &plan.variants[*variant].members,
            };
            cold += match reference {
                PreparedPortalPlanBatchRef::Merged(variant)
                    if !plan.geometries[plan.variants[*variant].geometry].contiguous =>
                {
                    members.len() as u64
                }
                _ => 1,
            };
            for &member in members {
                a4_tris += tris(&map.pvs_batches[member]);
            }
        }
        auto4_warm.add(warm, a4_tris);
        auto4_cold.add(cold, a4_tris);
        let row_over_minimal = warm.saturating_sub(min_draws);
        let row_over_ideal = warm.saturating_sub(ideal_draws);
        over_minimal += row_over_minimal;
        over_ideal += row_over_ideal;
        let excess = row_over_ideal;
        if excess > worst.0 {
            worst = (excess, cluster);
        }
        rows.push((
            cluster,
            [
                min_draws,
                min_tris,
                full_draws,
                full_tris,
                warm,
                cold,
                a4_tris,
                ideal_draws,
                row_over_minimal,
                row_over_ideal,
                0,
            ],
        ));
    }

    let n = cluster_count as f64;
    let mut lines = Vec::new();
    lines.push(format!(
        "AUTO 4 audit: {cluster_count} cluster(s), {class_count} draw-state class(es) ({} ignoring lightmap page, {} fixed-function pipelines); {} coarse / {} full batch(es); {} recipe(s) over {} geometr(ies), {} contiguous",
        reps_nolm.len(),
        pipelines.len(),
        map.batches.len(),
        map.pvs_batches.len(),
        plan.variants.len(),
        plan.geometries.len(),
        plan.geometries.iter().filter(|geometry| geometry.contiguous).count(),
    ));
    for (label, sum) in [
        ("MINIMAL", &minimal),
        ("FULL", &full),
        ("AUTO 4 warm", &auto4_warm),
        ("AUTO 4 cold", &auto4_cold),
        ("IDEAL (current key)", &ideal),
    ] {
        lines.push(format!(
            "  {label:<20} avg {:7.1} draws / {:9.0} tris   max {:5} draws / {:8} tris",
            sum.draws as f64 / n,
            sum.tris as f64 / n,
            sum.max_draws,
            sum.max_tris
        ));
    }
    lines.push(format!(
        "  MINIMAL draw mix avg: {:.1} opaque/mask, {:.1} transparent/sky/water/env",
        minimal_mergeable as f64 / n,
        (minimal.draws - minimal_mergeable) as f64 / n,
    ));
    lines.push(format!(
        "  IDEAL with lightmap texture-array avg {:.1} draws; with bindless materials avg {:.1} draws",
        ideal_nolm as f64 / n,
        ideal_bindless.draws as f64 / n,
    ));
    lines.push(format!(
        "  MERGE CEILING draws avg/max: now {:.1}/{}, textures only {:.1}/{}, textures+settings (same program) {:.1}/{}, one general program {:.1}/{}; {} program(s)",
        auto4_warm.draws as f64 / n,
        auto4_warm.max_draws,
        textures_only.draws as f64 / n,
        textures_only.max_draws,
        same_program.draws as f64 / n,
        same_program.max_draws,
        ideal_bindless.draws as f64 / n,
        ideal_bindless.max_draws,
        programs.len(),
    ));
    lines.push(format!(
        "  AUTO 4 warm draws above MINIMAL avg {:.2}, above IDEAL avg {:.2} per cluster",
        over_minimal as f64 / n,
        over_ideal as f64 / n,
    ));
    let recipe_indices: u64 = ideal_recipes
        .iter()
        .map(|(_, members)| {
            members
                .iter()
                .map(|&m| tris(&map.pvs_batches[m]) * 3)
                .sum::<u64>()
        })
        .sum();
    let single_run = ideal_recipes
        .iter()
        .filter(|(_, members)| {
            members
                .windows(2)
                .all(|w| map.pvs_batches[w[0]].vertices.end == map.pvs_batches[w[1]].vertices.start)
        })
        .count();
    lines.push(format!(
        "  IDEAL recipes needing new index data: {} unique ({} already one contiguous vertex run), eager cost {:.2} MiB",
        ideal_recipes.len(),
        single_run,
        recipe_indices as f64 * 4.0 / (1024.0 * 1024.0)
    ));
    rows.sort_by_key(|(_, r)| r[3]);
    let median = rows[rows.len() / 2];
    let heaviest = *rows.last().unwrap();
    let worst_row = *rows.iter().find(|(c, _)| *c == worst.1).unwrap_or(&median);
    for (label, (cluster, r)) in [
        ("median", median),
        ("heaviest", heaviest),
        ("worst-excess", worst_row),
    ] {
        lines.push(format!(
            "  {label:<12} cluster {cluster:5}: MINIMAL {}d/{}t  FULL {}d/{}t  AUTO4 warm {}d (cold {}d)/{}t  IDEAL {}d/{}t  above MINIMAL {}, above IDEAL {}",
            r[0], r[1], r[2], r[3], r[4], r[5], r[6], r[7], r[3], r[8], r[9]
        ));
    }
    // Strict plan verification: every cluster must cover exactly its visible
    // FULL pieces once, and every recipe's bounds must contain its pieces.
    let piece_bounds = map
        .pvs_batches
        .iter()
        .map(|piece| auto4_source_bounds(piece, &map.vertices))
        .collect::<Vec<_>>();
    let mut coverage_errors = 0usize;
    let mut first_coverage_error = None;
    for cluster in 0..cluster_count {
        let mut expected = (0..plan.piece_count.min(map.pvs_batches.len()))
            .filter(|&index| portal_batch_visible_from_cluster(&map.pvs_batches[index], cluster))
            .collect::<Vec<_>>();
        let mut covered = Vec::new();
        for reference in &plan.plans[plan.plan_by_cluster[cluster]] {
            match reference {
                PreparedPortalPlanBatchRef::Base(index) => covered.push(*index),
                PreparedPortalPlanBatchRef::Merged(variant) => {
                    covered.extend_from_slice(&plan.variants[*variant].members)
                }
            }
        }
        expected.sort_unstable();
        covered.sort_unstable();
        if expected != covered {
            coverage_errors += 1;
            first_coverage_error.get_or_insert((cluster, expected.len(), covered.len()));
        }
    }
    let mut bounds_errors = 0usize;
    for variant in &plan.variants {
        let contains = |member: usize| {
            let (minimum, maximum) = piece_bounds[member];
            let empty = map.pvs_batches[member].vertices.is_empty();
            empty
                || (0..3).all(|axis| {
                    minimum[axis] >= variant.bounds_min[axis]
                        && maximum[axis] <= variant.bounds_max[axis]
                })
        };
        if !variant.members.iter().all(|&member| contains(member)) {
            bounds_errors += 1;
        }
    }
    lines.push(format!(
        "  VERIFY: {coverage_errors} cluster(s) with wrong piece coverage{}, {bounds_errors} recipe(s) with bounds not containing their pieces",
        first_coverage_error
            .map(|(cluster, expected, covered)| format!(" (first: cluster {cluster}, expected {expected} pieces, plan covers {covered})"))
            .unwrap_or_default(),
    ));
    // JKA_AUDIT_POS="x y z" in renderer coordinates (as printed by
    // [JKA PERF STATE] camera=[..]) reports that camera's cluster and plan.
    if let (Some(position), Some(vis)) =
        (std::env::var("JKA_AUDIT_POS").ok(), map.visibility.as_ref())
    {
        let parts = position
            .split(|c: char| c == ' ' || c == ',')
            .filter_map(|part| part.trim().parse::<f32>().ok())
            .collect::<Vec<_>>();
        if let [x, y, z] = parts[..] {
            match vis.cluster_at(jka_position([x, y, z])) {
                Some(cluster) if cluster < cluster_count => {
                    let plan_id = plan.plan_by_cluster[cluster];
                    let refs = &plan.plans[plan_id];
                    let visible = map
                        .pvs_batches
                        .iter()
                        .filter(|piece| portal_batch_visible_from_cluster(piece, cluster))
                        .count();
                    lines.push(format!(
                        "  POS [{x}, {y}, {z}] -> cluster {cluster}, plan {plan_id}: {} ref(s), {visible} visible FULL piece(s)",
                        refs.len()
                    ));
                    if let Some((_, r)) = rows.iter().find(|(c, _)| *c == cluster) {
                        let [nolm, bindless, unmergeable] = relaxed_by_cluster[cluster];
                        lines.push(format!(
                            "  POS cluster {cluster}: MINIMAL {}d ({unmergeable} transparent/sky/water/env)  AUTO4 warm {}d  IDEAL {}d  IDEAL+lightmap array {nolm}d  IDEAL+bindless {bindless}d",
                            r[0], r[4], r[7]
                        ));
                    }
                    for reference in refs {
                        if let PreparedPortalPlanBatchRef::Merged(variant) = reference {
                            let recipe = &plan.variants[*variant];
                            let geometry = &plan.geometries[recipe.geometry];
                            lines.push(format!(
                                "    recipe {variant}: {} member(s) {:?}, geometry {} contiguous={} area_mixed={} bounds {:?}..{:?}",
                                recipe.members.len(),
                                &recipe.members[..recipe.members.len().min(8)],
                                recipe.geometry,
                                geometry.contiguous,
                                recipe.area_mixed,
                                recipe.bounds_min,
                                recipe.bounds_max,
                            ));
                        }
                    }
                }
                other => lines.push(format!(
                    "  POS [{x}, {y}, {z}] -> cluster {other:?} (outside PVS)"
                )),
            }
        }
    }
    lines
}

/// Order one MINIMAL batch's PVS pieces so pieces seen from the same camera
/// clusters are adjacent. AUTO 4 draws each cluster's visible pieces of a batch
/// as one indexed draw; when those pieces are adjacent, FULL's index data
/// already holds that draw as one run and nothing has to be built at runtime.
/// The sum of Hamming distances between neighbouring signatures counts the
/// visibility-run boundaries over all clusters, so a greedy nearest-neighbour
/// path over that distance, refined with 2-opt, keeps each cluster's visible
/// pieces together.
pub(in crate::scene) fn order_pvs_pieces<T>(
    pieces: BTreeMap<(Vec<u64>, [u64; 4]), T>,
) -> Vec<((Vec<u64>, [u64; 4]), T)> {
    // Quadratic; very large batches keep signature order to bound load time.
    const MAX_ORDERED_PIECES: usize = 4096;
    let mut pieces = pieces.into_iter().collect::<Vec<_>>();
    let count = pieces.len();
    if count <= 2 || count > MAX_ORDERED_PIECES {
        return pieces;
    }
    // Signatures in one contiguous matrix, zero-padded to a common width. A
    // missing word counts as zero, so xor with the padding equals the old
    // "popcount of the longer tail" and every distance is unchanged.
    let stride = pieces
        .iter()
        .map(|piece| piece.0 .0.len())
        .max()
        .unwrap_or(0);
    let mut matrix = vec![0_u64; count * stride];
    for (index, piece) in pieces.iter().enumerate() {
        matrix[index * stride..index * stride + piece.0 .0.len()].copy_from_slice(&piece.0 .0);
    }
    let signature = |piece: usize| &matrix[piece * stride..(piece + 1) * stride];
    let distance = |a: &[u64], b: &[u64]| -> u32 {
        a.iter()
            .zip(b)
            .map(|(x, y)| (x ^ y).count_ones())
            .sum::<u32>()
    };
    // Start from the most narrowly visible piece: it is a natural path end.
    let mut current = (0..count)
        .min_by_key(|&index| {
            signature(index)
                .iter()
                .map(|word| word.count_ones())
                .sum::<u32>()
        })
        .unwrap_or(0);
    let mut visited = vec![false; count];
    let mut order = Vec::with_capacity(count);
    visited[current] = true;
    order.push(current);
    for _ in 1..count {
        let next = (0..count)
            .filter(|&index| !visited[index])
            .min_by_key(|&index| distance(signature(current), signature(index)))
            .expect("unvisited piece remains");
        visited[next] = true;
        order.push(next);
        current = next;
    }
    // 2-opt: reverse any segment whose endpoints then join more cheaply.
    for _ in 0..8 {
        let mut improved = false;
        for i in 0..count.saturating_sub(2) {
            for j in i + 2..count {
                let (a, b, c) = (order[i], order[i + 1], order[j]);
                let d = order.get(j + 1).copied();
                let before = distance(signature(a), signature(b))
                    + d.map_or(0, |d| distance(signature(c), signature(d)));
                let after = distance(signature(a), signature(c))
                    + d.map_or(0, |d| distance(signature(b), signature(d)));
                if after < before {
                    order[i + 1..=j].reverse();
                    improved = true;
                }
            }
        }
        if !improved {
            break;
        }
    }
    let mut slots = pieces.drain(..).map(Some).collect::<Vec<_>>();
    order
        .into_iter()
        .map(|index| slots[index].take().expect("each piece is ordered once"))
        .collect()
}
