//! Selection and source controls for independent local river patches.
use super::*;
use crate::river_authoring::Id;

impl App {

    /// World-only trace from the view (OpenJK SOLID | TERRAIN) for placing
    /// rivers and drains. Prints why and returns None when nothing is hit.
    pub(in crate::app) fn river_crosshair_trace(&mut self, verb: &str) -> Option<jka_movement::TraceResult> {
        use jka_movement::{TraceQuery, TraceWorld, ENTITY_NONE};
        let start = crate::scene::jka_position(self.camera.position.to_array());
        let direction = crate::scene::jka_position(self.camera.forward().to_array());
        let end = std::array::from_fn(|axis| start[axis] + direction[axis] * 131_072.0);
        let Some(world) = self.map_collision.as_mut() else {
            self.push_console_line(format!("^3{verb}: no map collision loaded"));
            return None;
        };
        let trace = world.trace(TraceQuery { start, mins: [0.0; 3], maxs: [0.0; 3], end, pass_entity: ENTITY_NONE, mask: 0x1 | 0x1000 });
        if trace.fraction >= 1.0 || trace.start_solid != 0 {
            self.push_console_line(format!("^3{verb}: aim at the ground"));
            return None;
        }
        Some(trace)
    }

    /// The water surface under the crosshair (map units) for `spawnvortex`: the first
    /// water brush top the view ray reaches (OpenJK SOLID | TERRAIN | WATER), or an
    /// authored sea's plane (`misc_sailing_ocean`, which may have no brush) in front of
    /// the first solid hit. Prints why and returns None when there is none.
    pub(in crate::app) fn water_crosshair_point(&mut self, verb: &str) -> Option<[f32; 3]> { self.surface_crosshair_point(verb, true) }

    /// As `water_crosshair_point`, on the ground too unless `water_only`.
    pub(in crate::app) fn surface_crosshair_point(&mut self, verb: &str, water_only: bool) -> Option<[f32; 3]> {
        use jka_movement::{TraceQuery, TraceWorld, ENTITY_NONE};
        const CONTENTS_WATER: i32 = 0x4;
        const REACH: f32 = 131_072.0;
        let start = crate::scene::jka_position(self.camera.position.to_array());
        let direction = crate::scene::jka_position(self.camera.forward().to_array());
        let end = std::array::from_fn(|axis| start[axis] + direction[axis] * REACH);
        let mut limit = REACH;
        let mut best: Option<(f32, [f32; 3])> = None;
        if let Some(world) = self.map_collision.as_mut() {
            let trace = world.trace(TraceQuery { start, mins: [0.0; 3], maxs: [0.0; 3], end, pass_entity: ENTITY_NONE,
                mask: 0x1 | 0x1000 | CONTENTS_WATER });
            if trace.fraction < 1.0 && trace.start_solid == 0 {
                limit = trace.fraction * REACH;
                if !water_only || trace.contents & CONTENTS_WATER != 0 { best = Some((limit, trace.end)); }
            }
        }
        if direction[2] < -1.0e-4 {
            for ocean in &self.authored_oceans {
                let distance = (ocean.height - start[2]) / direction[2];
                if distance <= 0.0 || distance > limit || best.is_some_and(|(d, _)| d <= distance) { continue; }
                let p: [f32; 3] = std::array::from_fn(|axis| start[axis] + direction[axis] * distance);
                if (0..2).all(|axis| (ocean.mins[axis]..=ocean.maxs[axis]).contains(&p[axis])) {
                    best = Some((distance, [p[0], p[1], ocean.height]));
                }
            }
        }
        if best.is_none() { self.push_console_line(format!("^3{verb}: aim at {}", if water_only { "a water surface" } else { "the ground or water" })); }
        best.map(|(_, point)| point)
    }

    /// Map and `spawnvortex` whirlpools to the render thread.
    pub(in crate::app) fn send_ocean_vortices(&mut self) {
        let all = self.map_vortices.iter().chain(&self.local_vortices).copied().collect();
        self.render_command(crate::renderer::RenderCommand::SetOceanVortices(all));
    }

    /// Send every drain to the render thread (all rivers share them).
    pub(in crate::app) fn send_river_drains(&mut self) {
        let drains = self.river_editor.drain_list();
        self.render_command(crate::renderer::RenderCommand::RiverDrains(drains));
    }

    /// Do not read the BSP on the gameplay thread. Both new sources and
    /// rebuilds use the same render-owned background queue and map cache.
    pub(in crate::app) fn queue_river_spawn(&self, definition: crate::river_authoring::Definition) {
        self.render_command(crate::renderer::RenderCommand::RiverSpawn(
            definition,
            crate::scene::RiverMapInput {
                root: self.base.clone(),
                game: self.game.clone(),
                source: self.initial_source.clone(),
                allow_asset_overrides: self.video.allow_asset_overrides,
            },
        ));
    }

    pub(in crate::app) fn rebuild_river(&mut self, id: Id) {
        let Some(entry) = self.river_editor.entry_mut(id) else {
            return;
        };
        if entry.pending {
            return;
        }
        let mut definition = entry.definition;
        definition.source = entry.draft.at(definition.source.center);
        if let Err(error) = definition.source.validate() {
            entry.error = Some(error);
            return;
        }
        entry.pending = true;
        entry.error = None;
        self.queue_river_spawn(definition);
    }
}

