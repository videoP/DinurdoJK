//! Exact whole-surface draw ownership. This is a cold-path admission check,
//! not a shader-name or a bounding-box suppression heuristic.
use crate::{
    materials::TextureData,
    ocean::appearance::{source_water, SourceWater},
    scene::{DrawBatch, DrawClass, GpuVertex, InlineModelGeometry},
};
use jka_assets::bsp::Bsp;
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
        .filter(|&&(_, model, _)| model == 0)
        .map(|&(surface, _, shader)| (surface as u32, shader as u32))
        .collect();
    if expected.is_empty() {
        return Ok(BTreeSet::new());
    }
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

/// Draws of the river's static entities. An entity draws all its surfaces with
/// one shader together, so the river must own every one of them.
fn ranges_for_entities(
    plan: &Plan,
    bsp: &Bsp,
    models: &[InlineModelGeometry],
    batches: &[DrawBatch],
) -> Result<BTreeSet<(u32, u32)>, &'static str> {
    let owned: BTreeSet<(u32, usize)> = plan.surfaces.iter()
        .filter(|&&(_, model, _)| model != 0)
        .map(|&(_, model, shader)| (model, shader)).collect();
    let mut ranges = BTreeSet::new();
    for (model, shader) in owned {
        let source = bsp.models.get(model as usize).ok_or("unknown entity model")?;
        if source.surfaces.clone().any(|surface| {
            bsp.surfaces.get(surface).is_none_or(|s| s.shader == shader)
                && !plan.surfaces.contains(&(surface, model, shader))
        }) {
            return Err("only part of an entity's water");
        }
        let mut drawn = models.iter().filter(|geometry| geometry.model == model);
        let (Some(geometry), None) = (drawn.next(), drawn.next()) else {
            return Err("the entity has no single draw");
        };
        let stages = batches.get(geometry.batches.clone()).ok_or("the entity has no single draw")?;
        let mut found = false;
        for stage in stages.iter().filter(|b| b.bsp_shader_index == shader as u32) {
            if !supported_stage(stage) {
                return Err("unsupported authored draw stage");
            }
            ranges.insert((stage.vertices.start, stage.vertices.end));
            found = true;
        }
        if !found {
            return Err("not every river surface has an exact draw owner");
        }
    }
    Ok(ranges)
}

/// Colour and clarity of the water that the admitted rivers replace, from each one's largest draw.
pub(in crate::scene) fn color(
    plans: &mut [Plan],
    world: [&[DrawBatch]; 2],
    vertices: &[GpuVertex],
    inline: &[DrawBatch],
    inline_vertices: &[GpuVertex],
    textures: &[TextureData],
) {
    for plan in plans.iter_mut().filter(|plan| plan.replace) {
        // Both world lists can draw the same range: its stages come from one of them.
        plan.source_water = [(world[0], vertices, &plan.world_ranges), (world[1], vertices, &plan.world_ranges),
            (inline, inline_vertices, &plan.inline_ranges)].into_iter()
            .filter_map(|(batches, vertices, ranges)| {
                let owned = batches.iter().map(|b| &b.vertices).filter(|v| ranges.contains(&(v.start, v.end)));
                let largest = owned.max_by_key(|v| v.end - v.start)?;
                let water = source_water(batches.iter().filter(|b| b.vertices == *largest), vertices, textures)?;
                Some((largest.end - largest.start, water))
            })
            .max_by_key(|(size, _)| *size)
            .map(|(_, water)| water);
        match plan.source_water {
            Some(SourceWater { color: [r, g, b], through: [x, y, z] }) =>
                eprintln!("[RIVER PROMOTION] {}: map water {r:.2} {g:.2} {b:.2}, lets through {x:.2} {y:.2} {z:.2}", plan.id),
            None => eprintln!("[RIVER PROMOTION] {}: no picture in the map's water shader", plan.id),
        }
    }
}

pub(in crate::scene) fn admit(
    plans: &mut [Plan],
    debug: &mut [super::debug::BodyDebug],
    coarse: &mut [DrawBatch],
    full: &mut [DrawBatch],
    triangle_surfaces: &[u32],
    bsp: &Bsp,
    inline_models: &[InlineModelGeometry],
    inline: &[DrawBatch],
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
        let result = ranges_for_body(plan, coarse, triangle_surfaces).and_then(|mut ranges| {
            if !full.is_empty() {
                ranges.extend(ranges_for_body(plan, full, triangle_surfaces)?);
            }
            Ok((ranges, ranges_for_entities(plan, bsp, inline_models, inline)?))
        });
        match result {
            Ok((world, entities)) => {
                plan.world_ranges = world.into_iter().collect();
                plan.inline_ranges = entities.into_iter().collect();
            }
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
