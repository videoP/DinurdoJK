//! Environment -> Glass. Menu changes use the same archived cvars as console edits.
use super::*;
use crate::glass::Settings;

impl App {

    pub(in crate::app) fn set_glass_menu_cvar(&mut self, name: &str, value: &str) {
        let result = if name == "r_glassPromotion" {
            self.set_console_cvar_from_console(name, value).map(|_| ())
        } else {
            self.set_console_cvar(name, value)
        };
        if let Err(error) = result {
            self.push_console_line(format!("^1{error}"));
        }
        self.egui_repaint_requested = true;
        self.publish_ui();
    }

    pub(in crate::app::egui_settings) fn reset_glass_control(&mut self, name: &'static str) {
        let defaults = Settings::preset(crate::glass::settings().style);
        let value = match name {
            "r_glassPromotion" => "0".to_owned(),
            "r_glassStyle" => "liquid".to_owned(),
            "r_glassTint" => format!(
                "{} {} {}",
                defaults.tint[0], defaults.tint[1], defaults.tint[2]
            ),
            "r_glassEdgeProfile" => defaults.edge_profile.name().to_owned(),
            _ => defaults.value(name).to_string(),
        };
        self.set_glass_menu_cvar(name, &value);
    }
}
