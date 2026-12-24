//! Widgets.
use super::*;

impl App {
    pub(in crate::app) fn physics_menu_changed(&mut self) {
        self.render_command(crate::renderer::RenderCommand::SetPhysicsHz(self.video.client_physics_hz));
        self.mark_config_dirty();
        self.ensure_map_physics_mesh();
        self.egui_repaint_requested = true;
        self.publish_ui();
    }

    // --------------------------------------------------------------- rows --

    pub(in crate::app) fn set_world_lighting_quality(&mut self, target: usize) {
        match target.min(2) {
            0 => {
                // Preserve vertex_lighting while disabled so r_fullbright can
                // be used as a true A/B master without forgetting the chosen
                // enabled path.
                self.video.world_lighting = false;
            }
            1 => {
                self.video.world_lighting = true;
                self.video.vertex_lighting = true;
            }
            _ => {
                self.video.world_lighting = true;
                self.video.vertex_lighting = false;
            }
        }
        self.sync_classic_world_lighting();
        self.mark_config_dirty();
    }

}
