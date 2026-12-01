//! Dedicated promoted lava controls. Use the registered cvar setters for all changes.
use crate::app::egui_settings::{theme, App};
use crate::renderer as r;

impl App {
    pub(in crate::app::egui_settings) fn egui_lava(&mut self, ui: &mut egui::Ui) {
        theme::section(ui, "SURFACE & MESH", "Fluid Ninja Lava_Sparse replaces the map's surfaceparm lava sheets. Collision and lava damage are unchanged.");
        for (label, tip, cvar, current, default) in [
            ("Fluid Ninja lava", "r_lavaPromotion: replace authored lava top sheets. Requires the local lava textures.", "r_lavaPromotion", self.video.lava_promotion, false),
            ("Mesh clipmap", "r_lavaClipmap: shared lava/slime native Blue Water camera-centred clipmap; the finest ring retains the original lava mesh density, then each ring doubles its spacing. Off restores the original mesh everywhere.", "r_lavaClipmap", r::lava_clipmap_enabled(), true),
            ("Dynamic mesh LOD rates", "r_lavaDynamicUpdates: with clipmap enabled, distant vertex displacement uses 32/24 Hz half/quarter-resolution snapshots. Near vertices, fragment shading and fluid simulation stay live.", "r_lavaDynamicUpdates", r::lava_dynamic_updates(), false),
        ] {
            self.lava_switch(ui, label, tip, cvar, current, default);
        }
        theme::row(ui, "Lava wake", "r_lavaWake: players wading through lava carve slow, closing glowing furrows (Fluid Ninja PawnTrail). Reduced = 800-cell window, Full = authored 1600 cells. Needs Water wake (cg_waterwake).", theme::Reset::None, |ui| {
            let current = r::lava_wake_mode();
            let mut selected = None;
            for (mode, label) in [(0u8, "Off"), (1, "Reduced"), (2, "Full")] {
                if theme::chip(ui, label, current == mode).clicked() { selected = Some(mode); }
                ui.add_space(3.0);
            }
            if theme::row_label_double_clicked(ui) { selected = Some(1); }
            if let Some(value) = selected { let _ = self.set_console_cvar("r_lavaWake", &value.to_string()); }
        });
        self.lava_switch(ui, "Wake field noise", "r_lavaWakeNoise: the wake sim's authored noise: a small field-wide background velocity plus texture variation inside furrows. Subtle on lava. Off leaves only the furrows from wading and impacts (A/B). Slime never uses it.", "r_lavaWakeNoise", r::lava_wake_noise(), true);
        theme::section(ui, "FLOW & ACTIVITY", "Optional surface events and crust motion controls.");
        for (label, tip, cvar, value, max, default) in [
            ("Upwelling", "r_lavaUpwelling: localized dome amplitude. 0 disables upwelling.", "r_lavaUpwelling", r::lava_upwelling(), 1.0, 0.0),
            ("Bubbles", "r_lavaBubbles: bubble domes, ruptures, fire pops and cooling. 0 disables bubbles.", "r_lavaBubbles", r::lava_bubbles(), 1.0, 0.0),
            ("Crust flow", "r_lavaCrustFlow: reduce material flow-map displacement in crust-like regions.", "r_lavaCrustFlow", r::lava_crust_flow(), 1.0, 0.0),
            ("Crust viscosity", "r_lavaCrustViscosity: density-dependent velocity diffusion in the lava tile solver.", "r_lavaCrustViscosity", r::lava_crust_viscosity(), 1.0, 0.0),
        ] {
            self.lava_slider(ui, label, tip, cvar, value, max, default);
        }
        self.lava_switch(ui, "Bubble splash meshes", "r_lavaBubbleSpurts: launch a glowing molten mesh when a lava bubble ruptures. Requires r_lavaBubbles > 0 and the local spurt mesh PK3; independent of blood, fire and embers.", "r_lavaBubbleSpurts", r::lava_spurt_enabled(), true);
        theme::section(ui, "EMBERS, STEAM & LIGHTING", "Effects over promoted lava and dynamic illumination.");
        theme::row(ui, "Lava embers", "r_lavaEmbers: off, sparse scattered embers, continuous diagnostic vents, or occasional bursts.", theme::Reset::None, |ui| {
            let current = r::lava_embers_mode();
            let mut selected = None;
            for (mode, label) in [(0u8, "Off"), (1, "Scattered"), (2, "Continuous"), (3, "Bursts")] {
                if theme::chip(ui, label, current == mode).clicked() { selected = Some(mode); }
                ui.add_space(3.0);
            }
            if theme::row_label_double_clicked(ui) { selected = Some(1); }
            if let Some(value) = selected { let _ = self.set_console_cvar("r_lavaEmbers", &value.to_string()); }
        });
        for (label, tip, cvar, current, default) in [
            ("Lava heat haze", "r_lavaHeatHaze: subtle depth-aware shimmer above exposed promoted lava, independent of fire and steam; fades with height and respects foreground depth.", "r_lavaHeatHaze", r::lava_haze_enabled(), true),
            ("Lava steam", "r_lavaSteam: glowing volumetric steam driven by the lava tile simulation.", "r_lavaSteam", r::lava_steam_enabled(), true),
        ] {
            self.lava_switch(ui, label, tip, cvar, current, default);
        }
        theme::row(ui, "Lava lights", "r_lavaLights: off, bubble and upwelling lights, or event lights plus up to four lava area lights. Requires dynamic lighting.", theme::Reset::None, |ui| {
            let current = r::lava_lights_mode();
            let mut selected = None;
            for (mode, label) in [(0u8, "Off"), (1, "Events"), (2, "Events + area")] {
                if theme::chip(ui, label, current == mode).clicked() { selected = Some(mode); }
                ui.add_space(3.0);
            }
            if theme::row_label_double_clicked(ui) { selected = Some(0); }
            if let Some(value) = selected { let _ = self.set_console_cvar("r_lavaLights", &value.to_string()); }
        });
        for (label, tip, cvar, value, max, default) in [
            ("Lava light scale", "r_lavaLightScale: intensity multiplier for every lava light.", "r_lavaLightScale", r::lava_light_scale(), 10.0, 1.0),
        ] {
            self.lava_slider(ui, label, tip, cvar, value, max, default);
        }
    }

    pub(in crate::app::egui_settings) fn lava_switch(&mut self, ui: &mut egui::Ui, label: &str, tip: &str, cvar: &str, current: bool, default: bool) {
        theme::row(ui, label, tip, theme::Reset::None, |ui| {
            let changed = theme::switch(ui, current);
            if let Some(value) = if theme::row_label_double_clicked(ui) { Some(default) } else { changed } {
                let _ = self.set_console_cvar(cvar, if value { "1" } else { "0" });
            }
        });
    }

    pub(in crate::app::egui_settings) fn lava_slider(&mut self, ui: &mut egui::Ui, label: &str, tip: &str, cvar: &str, mut value: f32, max: f32, default: f32) {
        theme::row(ui, label, tip, theme::Reset::None, |ui| {
            let readout = format!("{value:.2}");
            let changed = theme::slider_default(ui, &mut value, 0.0..=max, &readout, default);
            let reset = theme::row_label_double_clicked(ui);
            if changed || reset {
                let _ = self.set_console_cvar(cvar, &(if reset { default } else { value }).to_string());
            }
        });
    }
}
