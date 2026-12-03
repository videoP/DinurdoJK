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

    /// Send every drain to the render thread (all rivers share them).
    pub(in crate::app) fn send_river_drains(&mut self) {
        let drains = self.river_editor.drain_list();
        self.render_command(crate::renderer::RenderCommand::RiverDrains(drains));
    }

    /// The current map's river collision, read on first use and again when
    /// `r_riverCaptureMode 1` first needs the capture geometry.
    pub(in crate::app) fn river_collision(
        &mut self,
    ) -> Result<std::sync::Arc<jka_assets::bsp::river::RiverCollision>, String> {
        let key = format!("{:?}", self.initial_source);
        let with_capture = jka_river::river_reach::capture_mode() == 1;
        if let Some((_, cached)) = self
            .river_collision
            .as_ref()
            .filter(|(k, c)| *k == key && (!with_capture || c.capture.is_some()))
        {
            return Ok(std::sync::Arc::clone(cached));
        }
        self.push_console_line(if with_capture {
            "fluid spawn: reading map collision and capture geometry...".to_owned()
        } else {
            "fluid spawn: reading map collision (first use on this map)...".to_owned()
        });
        let collision = std::sync::Arc::new(crate::scene::river_collision_triangles(
            &self.base,
            self.game.as_deref(),
            &self.initial_source,
            self.video.allow_asset_overrides,
            with_capture,
        )?);
        self.river_collision = Some((key, std::sync::Arc::clone(&collision)));
        Ok(collision)
    }

    pub(in crate::app) fn rebuild_river(&mut self, id: Id) {
        let key = format!("{:?}", self.initial_source);
        if self.river_collision.as_ref().is_none_or(|(k, _)| *k != key) {
            return;
        }
        let collision = match self.river_collision() {
            Ok(collision) => collision,
            Err(error) => {
                if let Some(entry) = self.river_editor.entry_mut(id) {
                    entry.error = Some(error);
                }
                return;
            }
        };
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
        self.render_command(crate::renderer::RenderCommand::RiverSpawn(
            definition, collision,
        ));
    }
}

