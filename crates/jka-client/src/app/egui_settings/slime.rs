//! Dedicated promoted slime (Ninja acid) controls. Use the registered cvar setters for all changes.
use crate::app::egui_settings::{theme, App};
use crate::renderer as r;

impl App {
    pub(in crate::app::egui_settings) fn egui_slime(&mut self, ui: &mut egui::Ui) {
        theme::section(ui, "SURFACE", "Autonomous Fluid Ninja acid replaces the map's surfaceparm slime sheets. No fire or thermal crust. Collision and slime damage are unchanged.");
        for (label, tip, cvar, current, default) in [
            ("Fluid Ninja slime", "r_slimePromotion: replace authored slime top sheets with bubbling acid. Independent of lava promotion; requires the local lava textures.", "r_slimePromotion", r::slime_enabled(), false),
        ] {
            self.lava_switch(ui, label, tip, cvar, current, default);
        }
        theme::section(ui, "COLOR", "Chemical colour of the acid. The darker mix in the flow is derived from it.");
        for (label, tip, cvar, current, default) in [
            ("Source shader hints", "r_slimeSourceHints: each pool takes its slime shader's authored hue (most saturated colour stage), keeping the picked colour's brightness. Off uses the picked colour everywhere.", "r_slimeSourceHints", r::slime_source_hints(), true),
        ] {
            self.lava_switch(ui, label, tip, cvar, current, default);
        }
        let mut color = r::slime_color();
        let mut changed = false;
        // Source hints own the hue: the picker is inert then (except as brightness), so grey it out.
        ui.add_enabled_ui(!r::slime_source_hints(), |ui| {
            super::color_row_default(ui, "Acid color", "r_slimeColor: bright acid colour. Disabled while Source shader hints is on (the map's hue is used; the picked colour only sets brightness). The original brighter green is 0.48 0.92 0.035.",
                &mut color, [0.34, 0.66, 0.03], &mut changed);
        });
        if changed {
            let _ = self.set_console_cvar("r_slimeColor", &format!("{} {} {}", color[0], color[1], color[2]));
        }
        theme::section(ui, "ACTIVITY", "Local boiling and surface glow.");
        for (label, tip, cvar, value, max, default) in [
            ("Acid bubbles", "r_slimeBubbles: local bubble and upwell amplitude. 0 leaves only the autonomous circulation.", "r_slimeBubbles", r::slime_bubbles(), 1.0, 1.0),
            ("Acid emission", "r_slimeEmission: green surface emissive gain (not a scene light). 0 is lit only.", "r_slimeEmission", r::slime_emission(), 1.0, 0.35),
        ] {
            self.lava_slider(ui, label, tip, cvar, value, max, default);
        }
        theme::section(ui, "SHARED WITH LAVA", "Changing these also changes the Lava page.");
        theme::row(ui, "Slime wake", "r_lavaWake (shared with lava): players wading through slime and weapon impacts on it carve closing furrows. Reduced = 800-cell window, Full = authored 1600 cells. Needs Water wake (cg_waterwake).", theme::Reset::None, |ui| {
            let current = r::lava_wake_mode();
            let mut selected = None;
            for (mode, label) in [(0u8, "Off"), (1, "Reduced"), (2, "Full")] {
                if theme::chip(ui, label, current == mode).clicked() { selected = Some(mode); }
                ui.add_space(3.0);
            }
            if theme::row_label_double_clicked(ui) { selected = Some(1); }
            if let Some(value) = selected { let _ = self.set_console_cvar("r_lavaWake", &value.to_string()); }
        });
        for (label, tip, cvar, current, default) in [
            ("Slime mesh clipmap", "r_lavaClipmap: shared lava/slime camera-centred clipmap; the finest ring keeps the original mesh density, then each ring doubles its spacing. Off restores the original mesh everywhere.", "r_lavaClipmap", r::lava_clipmap_enabled(), true),
            ("Slime dynamic mesh LOD rates", "r_lavaDynamicUpdates: shared with lava. With clipmap enabled, distant vertex displacement uses 32/24 Hz half/quarter-resolution snapshots.", "r_lavaDynamicUpdates", r::lava_dynamic_updates(), false),
        ] {
            self.lava_switch(ui, label, tip, cvar, current, default);
        }
    }
}
