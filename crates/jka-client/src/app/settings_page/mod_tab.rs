//! Setup > [active mod], natively: client presentation and setup preferences
//! for the connected server mod. Rows carry literal label, help and cvar
//! text for the Settings search index.
use super::movement::MovementId;
use super::{Id, Rows, Value};
use crate::app::App;
use crate::japro_cg::style;
use crate::net::mod_support::ServerMod;
use crate::ui::kit::Tone;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::app) enum ModId {
    /// A cg_stylePlayer bit; `inverted` bits disable the named effect.
    Style { bit: u32, inverted: bool },
}

impl From<ModId> for Id {
    fn from(id: ModId) -> Self {
        Id::Mod(id)
    }
}

impl App {
    pub(super) fn mod_rows(&self, rows: &mut Rows) -> (String, String) {
        let Some(active) = self.ui_mod() else {
            rows.section("Mod");
            rows.note("Connect to a server or start a local game to see its mod settings.", Tone::Faint);
            return ("Mod".to_owned(), "No active mod detected.".to_owned());
        };
        let title = active.label().to_owned();
        if active != ServerMod::Japro {
            rows.section(&title);
            rows.note("No client-side settings are available for this mod yet.", Tone::Faint);
            return (title, "Settings exposed for the active mod.".to_owned());
        }

        let registered: u32 = crate::console::find("cg_stylePlayer")
            .and_then(|entry| entry.default.trim().parse().ok()).unwrap_or(0);
        let on = |bit: u32, inverted: bool| self.japro_cg.style_bit(bit) != inverted;
        let default = |bit: u32, inverted: bool| Some(Value::Bool((registered & bit != 0) != inverted));
        rows.section("Race visibility");
        rows.switch(ModId::Style { bit: style::HIDE_RACERS_FFA, inverted: false }, "Hide racers in FFA",
            "Hide players in race mode while you are not racing.",
            "cg_stylePlayer", on(style::HIDE_RACERS_FFA, false));
        rows.set_default(default(style::HIDE_RACERS_FFA, false));
        rows.switch(ModId::Style { bit: style::HIDE_NONRACERS_IF_RACER, inverted: false }, "Hide non-racers while racing",
            "Hide everyone who is not racing while you race.",
            "cg_stylePlayer", on(style::HIDE_NONRACERS_IF_RACER, false));
        rows.set_default(default(style::HIDE_NONRACERS_IF_RACER, false));
        rows.switch(ModId::Style { bit: style::HIDE_RACERS_IF_RACER, inverted: false }, "Hide other racers while racing",
            "Hide the other racers while you race.",
            "cg_stylePlayer", on(style::HIDE_RACERS_IF_RACER, false));
        rows.set_default(default(style::HIDE_RACERS_IF_RACER, false));
        rows.switch(ModId::Style { bit: style::RACER_VFX_DISABLE, inverted: true }, "Translucent racers",
            "Draw racers as translucent ghosts. While you race or watch from FFA, so they never block your view.",
            "cg_stylePlayer", on(style::RACER_VFX_DISABLE, true));
        rows.set_default(default(style::RACER_VFX_DISABLE, true));
        rows.switch(ModId::Style { bit: style::NONRACER_VFX_DISABLE, inverted: true }, "Translucent FFA players while racing",
            "Draw non-racers as translucent ghosts while you race.",
            "cg_stylePlayer", on(style::NONRACER_VFX_DISABLE, true));
        rows.set_default(default(style::NONRACER_VFX_DISABLE, true));

        rows.section("jaPRO preferences");
        let bits = self.network.plugin_disable;
        for option in crate::japro_cg::JAPRO_PLUGIN_DISABLE_OPTIONS.iter()
            .filter(|option| !(19..=23).contains(&option.bit))
        {
            rows.switch(MovementId::Plugin(option.bit), option.label, option.tooltip, "cp_pluginDisable",
                option.enabled(bits));
            rows.set_default(None);
        }
        rows.cvar_switch("Jump height shade",
            "Tint surfaces by where a jump would land. In jaPRO's SP movement style: green just below your jump height (speed kept) fading to red lower down, blue to cyan above it up to your reach (speed halved).",
            "r_jumpHeightShade", self.jump_height_shade);

        (title, "Client presentation and setup preferences for jaPRO. Core movement preferences are on Movement.".to_owned())
    }

    pub(super) fn apply_mod_setting(&mut self, id: ModId, value: Value) {
        match (id, value) {
            (ModId::Style { bit, inverted }, Value::Bool(on)) => self.set_style_bit(bit, on != inverted),
            _ => {}
        }
    }
}
