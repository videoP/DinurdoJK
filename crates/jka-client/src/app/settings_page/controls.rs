//! Native Controls page (in game and on the main menu): one rail entry per
//! binding group, Spectate, Demo and the active mod's binds, then Mouse.
//! Clicking a binding arms capture; the raw key/button/wheel handler binds it.
use super::{Id, Rows, Value};
use crate::app::egui_menu::TOP_CONTROLS;
use crate::app::{App, FrontendPage, OverlayMode};
use crate::keybinds;
use crate::ui::kit::Tone;

/// (label, help, cvar) of the numeric mouse fields.
const MOUSE_NUMBERS: [(&str, &str, &str); 4] = [
    ("Sensitivity", "Mouse sensitivity multiplier; default is 5. Raw input still uses this scaling.", "sensitivity"),
    ("Yaw scale", "Horizontal mouse scale applied after sensitivity/acceleration; default is 0.022.", "m_yaw"),
    ("Pitch scale", "Vertical mouse scale applied after sensitivity/acceleration; default is 0.022. \
        A negative value inverts vertical look.", "m_pitch"),
    ("Mouse acceleration", "Legacy mouse acceleration; 0 disables it. With subframe input, acceleration uses the \
        raw-event interval instead of waiting for a client frame.", "cl_mouseAccel"),
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::app) enum ControlsId {
    /// Arm capture for a control selection (`keybinds::*_selection`).
    Bind(usize),
    /// Unbind, or restore inheritance for Spectate/Demo overrides.
    Clear(usize),
    Restore,
    /// Index into `MOUSE_NUMBERS`.
    Number(usize),
    RepeatDelay,
}

impl From<ControlsId> for Id {
    fn from(id: ControlsId) -> Self {
        Id::Controls(id)
    }
}

/// Rail caption of a binding group.
fn group_label(group: &str) -> String {
    match group {
        "JAPRO" => "jaPRO".to_owned(),
        _ => crate::app::egui_menu::title_case(&group.to_ascii_lowercase()),
    }
}

impl App {
    /// The Controls page is up: in-game menu or main-menu page.
    pub(in crate::app) fn native_controls_visible(&self) -> bool {
        self.egui_display_overlay() == OverlayMode::Game
            && if self.front_end {
                self.frontend_page == FrontendPage::Controls
            } else {
                self.menu_selected == TOP_CONTROLS && self.native_menu_bar_visible()
            }
    }

    /// Binding groups in rail order; Mouse follows them.
    pub(super) fn controls_groups(&self) -> Vec<&'static str> {
        let mut groups: Vec<&'static str> = Vec::new();
        for action in keybinds::CONTROL_ACTIONS {
            if !groups.contains(&action.group) {
                groups.push(action.group);
            }
        }
        if !keybinds::SPECTATOR_CONTROL_ACTIONS.is_empty() {
            groups.push("Spectate");
        }
        groups.push("Demo");
        if self.ui_mod() == Some(crate::net::mod_support::ServerMod::Japro)
            && !keybinds::JAPRO_CONTROL_ACTIONS.is_empty()
        {
            groups.push("JAPRO");
        }
        groups
    }

    pub(super) fn controls_rail(&self) -> Vec<String> {
        self.controls_groups().into_iter().map(group_label).chain(["Mouse".to_owned()]).collect()
    }

    /// The rail entry shown, clamped to the current groups.
    pub(super) fn controls_section_index(&self) -> usize {
        self.controls_section.min(self.controls_groups().len())
    }

    pub(super) fn select_controls_section(&mut self, index: usize) {
        let index = index.min(self.controls_groups().len());
        if index != self.controls_section {
            self.controls_section = index;
            self.controls_waiting_for_key = false;
            self.settings_page.controls_restore_armed = false;
        }
    }

    /// One binding: the bound key (click to rebind) and a clear button.
    fn controls_bind_row(&self, rows: &mut Rows, selection: usize, label: &str, help: &str, binding: &str,
        unset: bool, clear: &str) {
        let waiting = self.controls_waiting_for_key && self.controls_selected == selection;
        let shown = if waiting { "Press a key\u{2026}" } else if binding == "UNBOUND" { "Unbound" } else { binding };
        rows.actions(label, help, &[
            (ControlsId::Bind(selection).into(), shown, waiting, true),
            (ControlsId::Clear(selection).into(), clear, false, !unset),
        ]);
    }

    pub(super) fn controls_rows(&self, rows: &mut Rows) -> (String, String) {
        let groups = self.controls_groups();
        let section = self.controls_section_index();
        if self.controls_waiting_for_key {
            rows.note("Press any key, mouse button or wheel direction\u{2026}  ESC cancels.", Tone::Warning);
        }
        let Some(&group) = groups.get(section) else {
            self.controls_mouse_rows(rows);
            return ("Mouse".to_owned(), "Mouse look, raw-input scaling and client input latency.".to_owned());
        };
        let title = crate::app::egui_menu::title_case;
        let summary = match group {
            "Fishing" => {
                rows.section("Fishing");
                for (index,action) in keybinds::CONTROL_ACTIONS.iter().enumerate().filter(|(_,a)|a.group=="Fishing"){
                    let binding=self.bindings.display_for_command(action.command);
                    self.controls_bind_row(rows,index,&title(action.label),match action.command{"fish_inventory"=>"Manage carried fish and the current catch, even with rod stowed.","spearfishing"=>"Take out or stow the spear gun. Attack shoots a spear that only you see; hold attack to reel it in.",_=>"Toggle fishing mode; normal binding."},&binding,binding=="UNBOUND","Clear");
                }
                for (index,action) in keybinds::FISHING_CONTROL_ACTIONS.iter().enumerate(){
                    let binding=self.bindings.display_for_fishing(action.command);
                    let cycle=action.command=="fish_cycle";
                    self.controls_bind_row(rows,keybinds::fishing_selection(index),&title(action.label),if cycle{"Cycle spinning, tenkara and fly rods, each with a floating and a sinking lure, while the line is in. Independent fishing-only binding."}else{"Overrides the normal key only while fishing; wheel pulses or hold a key."},&binding,binding=="UNBOUND","Clear");
                }
                "Fishing-only inputs replace the usual key action while the rod is equipped."
            }
            "Spectate" => {
                rows.section("Spectate");
                for (index, action) in keybinds::SPECTATOR_CONTROL_ACTIONS.iter().enumerate() {
                    let binding = self.bindings.display_for_spectator_inheritance(action.command);
                    self.controls_bind_row(rows, keybinds::spectator_selection(index), &title(action.label),
                        &format!("Spectator override for the \"{}\" command. Inherit restores the normal bind.",
                            action.command),
                        &binding, binding.starts_with("Inherit "), "Inherit");
                }
                "Spectating-only overrides. Inherit shows the underlying normal command and live key."
            }
            "Demo" => {
                rows.section("Demo");
                for (index, action) in keybinds::DEMO_CONTROL_ACTIONS.iter().enumerate() {
                    let binding = self.bindings.display_for_demo_command(action.command);
                    self.controls_bind_row(rows, keybinds::demo_selection(index), &title(action.label),
                        &format!("Demo action {}. Inherits {} unless overridden.", action.command,
                            keybinds::demo_inherit_command(action.command)),
                        &binding, binding.starts_with("Inherit "), "Inherit");
                }
                "Demo playback only. Inherit uses the gameplay/spectator bind. Walk tap pauses; Walk hold shows the demo cursor."
            }
            "JAPRO" => {
                rows.section("jaPRO");
                for (index, action) in keybinds::JAPRO_CONTROL_ACTIONS.iter().enumerate() {
                    let binding = self.bindings.display_for_command(action.command);
                    self.controls_bind_row(rows, keybinds::japro_selection(index), &title(action.label),
                        &format!("Bound to the \"{}\" command.", action.command),
                        &binding, binding == "UNBOUND", "Clear");
                }
                "Bindings exposed by the active jaPRO integration."
            }
            _ => {
                rows.section(&group_label(group));
                for (index, action) in keybinds::CONTROL_ACTIONS.iter().enumerate().filter(|(_, a)| a.group == group) {
                    let binding = self.bindings.display_for_command(action.command);
                    self.controls_bind_row(rows, index, &title(action.label),
                        &format!("Bound to the \"{}\" command.", action.command),
                        &binding, binding == "UNBOUND", "Clear");
                }
                "Click a binding, then press the key, mouse button or wheel direction to use."
            }
        };
        rows.section("Defaults");
        let armed = self.settings_page.controls_restore_armed;
        rows.action(ControlsId::Restore, "Default bindings",
            "Restores normal JKA, spectator camera and inherited demo controls. Clears all demo overrides.",
            if armed { "Click again to confirm" } else { "Restore defaults" }, armed, true);
        (group_label(group), summary.to_owned())
    }

    fn controls_mouse_rows(&self, rows: &mut Rows) {
        rows.section("Mouse");
        rows.cvar_switch("Confine cursor to window",
            "Keep the visible mouse pointer inside the focused game window while using menus, console or other \
             cursor-based UI. Turning this off never changes the locked mouse-look during gameplay.",
            "in_confineCursor", self.in_confine_cursor);
        let input = self.mouse_input;
        for (k, (label, help, cvar)) in MOUSE_NUMBERS.iter().enumerate() {
            let value = [input.sensitivity, input.yaw, input.pitch, input.accel][k];
            let default = crate::console::find(cvar).map_or("", |entry| entry.default);
            rows.text(ControlsId::Number(k), label, help, cvar, &value.to_string(), default, None, false);
        }
        rows.cvar_choice("Mouse button repeat",
            "Repeat held MOUSE4 and MOUSE5, or MOUSE4 only. Uses the existing real-time repeat cadence, \
             independent of render FPS.",
            "in_mouserepeat", &[("0", "Off"), ("1", "MOUSE4 + MOUSE5"), ("2", "MOUSE4 only")],
            &self.in_mouserepeat.to_string());
        rows.text(ControlsId::RepeatDelay, "Repeat start delay",
            "Extra delay in milliseconds (0 to 2000) before a held MOUSE4/MOUSE5 starts repeating. Later repeats \
             are about 16 ms apart.",
            "in_mouserepeatDelay", &self.in_mouserepeat_delay.to_string(), "0", None, false);
        rows.cvar_switch("Late-latched view",
            "Experimental A/B switch. Subframe input is always enabled; the render thread resamples the newest real \
             view orientation at the latest point that is still coherent with camera-dependent work. No mouse \
             prediction or extra physics ticks.",
            "cl_input_latelatch", self.video.input_latelatch);

        rows.section("Advanced latency (A/B)");
        rows.cvar_switch("1 ms Windows timer",
            "Windows only: requests timeBeginPeriod(1) while enabled. Can improve sleep wake precision (for \
             example capped frame pacing); raw mouse input already wakes the event loop immediately. May increase \
             power use.",
            "cl_timerResolution1ms", self.video.timer_resolution_1ms);
        rows.disable_last(!cfg!(windows));
    }

    pub(super) fn apply_controls_setting(&mut self, id: ControlsId, value: Value) {
        if !matches!(id, ControlsId::Restore) {
            self.settings_page.controls_restore_armed = false;
        }
        match (id, value) {
            (ControlsId::Bind(selection), Value::Press) => {
                self.controls_selected = selection;
                self.controls_waiting_for_key = true;
            }
            (ControlsId::Clear(selection), Value::Press) => {
                self.controls_selected = selection;
                self.unbind_selected_control();
            }
            (ControlsId::Restore, Value::Press) => {
                if self.settings_page.controls_restore_armed {
                    self.settings_page.controls_restore_armed = false;
                    self.bindings = keybinds::Bindings::default();
                    self.controls_waiting_for_key = false;
                    self.refresh_bound_state();
                    self.mark_config_dirty();
                } else {
                    self.settings_page.controls_restore_armed = true;
                }
            }
            _ => {}
        }
        self.publish_ui();
    }

    pub(super) fn apply_controls_text(&mut self, id: ControlsId, text: &str) {
        let (cvar, valid) = match id {
            ControlsId::Number(k) if k < MOUSE_NUMBERS.len() => (MOUSE_NUMBERS[k].2, text.parse::<f32>().is_ok()),
            ControlsId::RepeatDelay => ("in_mouserepeatDelay", text.parse::<u32>().is_ok_and(|ms| ms <= 2000)),
            _ => return,
        };
        if !valid {
            self.console_status = format!("{cvar}: invalid value \"{text}\"");
        } else if let Err(error) = self.set_console_cvar(cvar, text) {
            self.console_status = error;
        }
        self.publish_ui();
    }
}
