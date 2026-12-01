//! Setup > Movement, natively. Rows carry literal label, help and cvar text
//! for the build-time Settings search index (`settings_search_codegen.rs`).
use super::{Id, Rows, Value};
use crate::app::App;
use crate::net::mod_support::ServerMod;
use crate::ui::kit::Tone;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::app) enum MovementId {
    CommandRate,
    CommandWindow,
    /// One cp_pluginDisable bit.
    Plugin(u8),
}

impl From<MovementId> for Id {
    fn from(id: MovementId) -> Self {
        Id::Movement(id)
    }
}

/// Manual cl_commandsize steps after AUTO.
const WINDOWS: [u32; 4] = [64, 128, 256, 512];

fn default_command_rate() -> String {
    crate::net::NetworkSettings::default().command_rate.to_string()
}

impl App {
    pub(super) fn movement_rows(&self, rows: &mut Rows) -> (String, String) {
        rows.section("Client movement");
        // Typed: players pick exact rates, which a 15..1000 slider cannot hit.
        let rate = self.network.command_rate.to_string();
        rows.text(MovementId::CommandRate, "Player movement rate",
            "How often your client sends movement commands, 15 to 1000 per second. With normal pmove_fixed 0 play, those command timestamps drive Pmove; a server that enables pmove_fixed is obeyed automatically. This never caps render FPS or the subframe mouse-look path.",
            "cl_commandRate", &rate, "hz", None, false);
        rows.current_last(&rate);
        rows.reset_by(&default_command_rate(), MovementId::CommandRate);

        let configured = self.japro_cg.lagometer.command_size;
        let ping = self.net.as_ref().map(|net| net.session().ping());
        let effective = self.japro_cg.lagometer.effective_command_backup(self.network.command_rate, ping);
        let automatic = configured == crate::lagometer::AUTO_COMMAND_SIZE;
        let selected = if automatic {
            0
        } else {
            WINDOWS.iter().position(|&size| size as i32 >= configured).unwrap_or(WINDOWS.len() - 1) + 1
        };
        rows.choice(MovementId::CommandWindow, "Command window",
            "Command history kept for prediction. Used for packet selection and CONNECTION INTERRUPTED; Auto sizes it from movement rate and ping (at least 64). It does not change packet cadence.",
            "cl_commandsize", &["Auto", "64", "128", "256", "512"], selected);
        rows.set_default(Some(Value::Index(0)));
        let window_ms = effective as f32 * 1000.0 / self.network.command_rate.max(15) as f32;
        rows.status(Id::None, "Effective window",
            "Commands currently kept. With Auto this follows movement rate and ping.",
            &format!("{effective} commands  (~{window_ms:.0} ms)"), Tone::Dim);

        if let Some(active) = self.ui_mod() {
            rows.section(&active.label());
            match active {
                ServerMod::Japro => {
                    // TaystJK's jaPRO cp_pluginDisable movement cluster: BHOP,
                    // no-roll, no-cartwheel, alternate run and duel teleport.
                    let bits = self.network.plugin_disable;
                    for option in crate::japro_cg::JAPRO_PLUGIN_DISABLE_OPTIONS.iter()
                        .filter(|option| (19..=23).contains(&option.bit))
                    {
                        rows.switch(MovementId::Plugin(option.bit), option.label, option.tooltip, "cp_pluginDisable",
                            option.enabled(bits));
                        rows.set_default(None);
                    }
                }
                _ => rows.note("No client-side movement preferences are available for this mod yet.", Tone::Faint),
            }
        }
        ("Movement".to_owned(), "Client input cadence and movement preferences for the active mod.".to_owned())
    }

    /// A committed text field. Out-of-range numbers clamp; anything else is
    /// reported and leaves the setting alone.
    pub(super) fn apply_movement_text(&mut self, id: MovementId, text: &str) {
        if id != MovementId::CommandRate {
            return;
        }
        match text.trim().parse::<u32>() {
            Ok(rate) => self.set_player_movement_rate(rate),
            Err(_) => self.console_status = "PLAYER MOVEMENT RATE: ENTER A NUMBER FROM 15 TO 1000".into(),
        }
    }

    pub(super) fn apply_movement_setting(&mut self, id: MovementId, value: Value) {
        match (id, value) {
            // Reset to default.
            (MovementId::CommandRate, Value::Press) => self.apply_movement_text(id, &default_command_rate()),
            (MovementId::CommandWindow, Value::Index(0)) => {
                let _ = self.set_console_cvar("cl_commandsize", "auto");
            }
            (MovementId::CommandWindow, Value::Index(k)) => {
                if let Some(size) = WINDOWS.get(k - 1) {
                    let _ = self.set_console_cvar("cl_commandsize", &size.to_string());
                }
            }
            (MovementId::Plugin(bit), Value::Bool(enabled)) => {
                if let Some(option) = crate::japro_cg::JAPRO_PLUGIN_DISABLE_OPTIONS.iter().find(|o| o.bit == bit) {
                    // Same mapping as `PluginDisableOption::enabled`.
                    let mut bits = self.network.plugin_disable;
                    if enabled {
                        bits |= option.mask();
                    } else {
                        bits &= !option.mask();
                    }
                    if let Err(error) = self.set_console_cvar("cp_pluginDisable", &bits.to_string()) {
                        self.push_console_line(error);
                    }
                }
            }
            _ => {}
        }
    }
}
