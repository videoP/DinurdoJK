//! Exact whole-surface draw ownership. This is a cold-path admission check,
//! not a shader-name or a bounding-box suppression heuristic.
use crate::scene::{DrawBatch, DrawClass};
use jka_river::river_promotion::Plan;
use std::collections::{BTreeMap, BTreeSet};

fn supported_stage(b: &DrawBatch) -> bool {
    // Depth-writing/cutout/opaque stages may enter indirect draws, shadow maps
    // and RT geometry. Keep those authored until those consumers are ported.
    b.pipeline.class == DrawClass::Transparent
        && !b.pipeline.depth_write
        && !b.pipeline.depth_equal
        && !b.pipeline.depth_test_disabled
        && !b.pipeline.auto_sprite
        && !b.pipeline.auto_sprite2
        // An authored ripple is replaced with the rest of the surface.
        && !b.deforms.translates()
        && !b.planar_reflection
        && !b.planar_environment_candidate
        && !b.glass_primary
        && !b.authored_glow
        && !b.force_sight_only
        && b.authored_ocean.is_none()
        && b.additive_companions.iter().all(supported_stage)
}

fn ranges_for_body(
    plan: &Plan,
    batches: &[DrawBatch],
    triangle_surfaces: &[u32],
) -> Result<BTreeSet<(u32, u32)>, &'static str> {
    let expected: BTreeMap<u32, u32> = plan
        .surfaces
        .iter()
        .map(|&(surface, _, shader)| (surface as u32, shader as u32))
        .collect();
    let mut seen = BTreeSet::new();
    let mut ranges = BTreeSet::new();
    for b in batches {
        let range = &b.vertices;
        let Some(ids) = triangle_surfaces.get(range.start as usize / 3..range.end as usize / 3)
        else {
            if expected
                .values()
                .any(|&shader| shader == b.bsp_shader_index)
            {
                return Err("missing source surface metadata");
            }
            continue;
        };
        if !ids.iter().any(|id| expected.contains_key(id)) {
            continue;
        }
        if range.start % 3 != 0 || range.end % 3 != 0 || !supported_stage(b) {
            return Err("unsupported authored draw stage");
        }
        if !ids
            .iter()
            .all(|id| expected.get(id) == Some(&b.bsp_shader_index))
        {
            return Err("batch mixes authored river with other geometry");
        }
        seen.extend(ids.iter().copied());
        ranges.insert((range.start, range.end));
    }
    if seen.len() != expected.len() || ranges.is_empty() {
        return Err("not every river surface has an exact draw owner");
    }
    Ok(ranges)
}

pub(in crate::scene) fn admit(
    plans: &mut [Plan],
    debug: &mut [super::debug::BodyDebug],
    coarse: &mut [DrawBatch],
    full: &mut [DrawBatch],
    triangle_surfaces: &[u32],
) {
    let mut reject = |id: u64, reason: &str| {
        if let Some(body) = debug.iter_mut().find(|body| body.plan == Some(id)) {
            body.outcome = super::debug::Outcome::Rejected;
            body.reason = reason.to_owned();
        }
    };
    for plan in plans.iter_mut() {
        if !plan.replace {
            continue;
        }
        if plan.surfaces.iter().any(|&(_, model, _)| model != 0) {
            plan.replace = false;
            reject(plan.id, "part of an entity");
            eprintln!(
                "[RIVER PROMOTION] {}: inline entity remains preview-only",
                plan.id
            );
            continue;
        }
        let result = ranges_for_body(plan, coarse, triangle_surfaces).and_then(|mut ranges| {
            if !full.is_empty() {
                ranges.extend(ranges_for_body(plan, full, triangle_surfaces)?);
            }
            Ok(ranges)
        });
        match result {
            Ok(ranges) => plan.world_ranges = ranges.into_iter().collect(),
            Err(reason) => {
                plan.replace = false;
                reject(plan.id, reason);
                eprintln!(
                    "[RIVER PROMOTION] {}: authored draw retained: {reason}",
                    plan.id
                );
            }
        }
    }
    // The ocean leaves these surfaces to the river.
    let owned: BTreeSet<(u32, u32)> = plans.iter().filter(|plan| plan.replace)
        .flat_map(|plan| plan.world_ranges.iter().copied()).collect();
    for batch in coarse.iter_mut().chain(full) {
        batch.river_promoted = owned.contains(&(batch.vertices.start, batch.vertices.end));
    }
}
