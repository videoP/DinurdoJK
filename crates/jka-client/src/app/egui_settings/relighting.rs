//! Runtime overrides of authored map illumination.
use super::*;

impl App {

    pub(in crate::app) fn reset_relighting_page(&mut self) {
        let d = VideoSettings::default();
        self.video.entity_sun_lighting = d.entity_sun_lighting;
        self.video.baked_sun_shadow_map = d.baked_sun_shadow_map;
        self.video.baked_sun_removal = d.baked_sun_removal;
        self.video.baked_sun_removal_auto = d.baked_sun_removal_auto;
        self.video.baked_sun_removal_contour = d.baked_sun_removal_contour;
        self.video.baked_sun_edge_softness = d.baked_sun_edge_softness;
        self.video.baked_sun_direct_limit = d.baked_sun_direct_limit;
        self.video.baked_indirect_scale = d.baked_indirect_scale;
        self.video.baked_indirect_saturation = d.baked_indirect_saturation;
        self.video.baked_indirect_power = d.baked_indirect_power;
        self.video.baked_indirect_highlight_preserve = d.baked_indirect_highlight_preserve;
        self.video.sun_lighting = d.sun_lighting;
        self.video.static_world_csm = d.static_world_csm;
        self.video.promote_shader_glow = d.promote_shader_glow;
        self.video.promote_shader_additive = d.promote_shader_additive;
        self.video.promote_shader_emissive = d.promote_shader_emissive;
        self.video.emissive_area_lights = d.emissive_area_lights;
        self.video.entity_fixture_lighting_ab = false;
        self.render_command(crate::renderer::RenderCommand::SetEntityFixtureLightingAB(false));
        self.video.sky_world_bake_ab = d.sky_world_bake_ab;
        self.video.sky_world_light_isolation = d.sky_world_light_isolation;
        self.video.sky_world_gain_mode = d.sky_world_gain_mode;
        self.video.sky_world_lighting_strength = d.sky_world_lighting_strength;
        self.baked_sun_debug_view = 0;
        self.sun_ray_until = None;
        self.sync_added_map_lights();
        self.sync_map_light_simulation();
        self.sync_cascaded_shadows();
        self.sync_post_effects();
        self.mark_config_dirty();
        self.publish_ui();
    }
}
