//! Profile -> Force: TaystJK presets (`forcecfg/<side>/*.fcf`), the Light
//! and Dark cards, the point budget as a growing blade, and three kyber
//! crystals per power. Allocation rules live in `app::profile_force`.
use super::{cycle, Action, Build, FieldId, Frame, PopupKind};
use crate::app::profile_force::{
    self as rules, ProfileForceConfig, FORCE_COSTS, FORCE_DARK_ORDER, FORCE_LIGHT_ORDER, FORCE_MASTERY_NAMES,
    FORCE_NAMES, FORCE_NEUTRAL_ORDER,
};
use crate::app::App;
use crate::ui::kit::{Palette, Rgba, Tone};
use crate::ui::profile_page::{Align, Widget};
use std::time::Instant;

const LIGHT: Rgba = [0.36, 0.62, 1.0, 1.0];
const DARK: Rgba = [1.0, 0.29, 0.24, 1.0];

/// The free Jump level, and free saber levels, cannot be removed.
fn min_level(power: usize, limits: &rules::ForceLimits) -> u8 {
    u8::from(power == 1 || (limits.free_saber && matches!(power, 15 | 16)))
}

impl App {
    /// The stored loadout, legalized for this server.
    fn profile_force_config(&self, limits: &rules::ForceLimits) -> ProfileForceConfig {
        let mut force = ProfileForceConfig::parse(&self.network.forcepowers);
        force.rank = limits.max_rank;
        if let Some(side) = limits.forced_side {
            force.side = side;
        }
        force.normalize(limits.max_rank, limits.disabled, limits.gametype, limits.free_saber);
        force
    }

    fn profile_write_force(&mut self, force: ProfileForceConfig) {
        let value = force.serialize();
        if value == self.network.forcepowers {
            return;
        }
        match self.profile_set_cvar("forcepowers", &value) {
            Ok(()) => self.profile_force_pending = true,
            Err(error) => self.console_status = error,
        }
    }

    fn profile_presets(&mut self, side: u8) -> Vec<rules::ForcePreset> {
        if self.profile_page.presets.as_ref().is_none_or(|(cached, _)| *cached != side) {
            let list = rules::list_presets(&self.base, self.game.as_deref(), side);
            self.profile_page.presets = Some((side, list));
        }
        self.profile_page.presets.as_ref().map(|(_, list)| list.clone()).unwrap_or_default()
    }

    pub(super) fn profile_force_page(&mut self, b: &mut Build, f: &Frame) {
        let s = f.s;
        let a = f.content;
        let limits = self.profile_server_force_limits();
        if rules::all_force_disabled(limits.disabled) {
            // The stock menu shows "Force Disabled" and leaves the string alone.
            let panel = [a[0], a[1] + 10.0 * s, a[2], 120.0 * s];
            b.add(Widget::Plate { b: panel });
            b.add(Widget::Saber { a: [panel[0] + 22.0 * s, panel[1] + 30.0 * s], b: [panel[0] + panel[2] - 22.0 * s, panel[1] + 30.0 * s],
                width: 3.0 * s, color: DARK, lit: 1.0 });
            b.text_at([panel[0], panel[1] + 54.0 * s, panel[2], 28.0 * s], "FORCE DISABLED", 17.0, Tone::Danger, Align::Center);
            b.text_at([panel[0], panel[1] + 84.0 * s, panel[2], 22.0 * s], "Force abilities have been disabled on this server.",
                12.0, Tone::Dim, Align::Center);
            return;
        }
        let force = self.profile_force_config(&limits);
        let mut y = a[1];

        // Presets: TaystJK lists the templates of the current side only.
        let presets = self.profile_presets(force.side);
        let selected = self.profile_page.preset_selected.clone().filter(|name| presets.iter().any(|p| &p.name == name));
        b.heading([a[0], y, a[2], 22.0 * s], "PRESETS", format!("{} {} side", presets.len(),
            if force.side == 2 { "dark" } else { "light" }));
        y += 28.0 * s;
        let open = self.profile_popup_open(&PopupKind::Preset);
        b.select([a[0], y, a[2], 32.0 * s], selected.as_deref().unwrap_or("Custom"), open, !presets.is_empty(),
            PopupKind::Preset, Action::PresetStep(-1), Action::PresetStep(1));
        y += 40.0 * s;
        let bw = 88.0 * s;
        let name = self.profile_page.preset_name.clone();
        self.profile_field_widget(b, [a[0], y, a[2] - 2.0 * bw - 16.0 * s, 32.0 * s], FieldId::PresetName, &name, "Preset name");
        let can_save = !rules::preset_file_name(&name).is_empty();
        b.button([a[0] + a[2] - 2.0 * bw - 8.0 * s, y, bw, 32.0 * s], "Save", false, can_save, Action::PresetSave);
        let user = selected.as_ref().is_some_and(|name| presets.iter().any(|p| &p.name == name && p.user));
        b.button([a[0] + a[2] - bw, y, bw, 32.0 * s], "Delete", false, user, Action::PresetDelete);
        y += 46.0 * s;

        // Alignment.
        let half = (a[2] - 12.0 * s) * 0.5;
        for (k, side, title, order, color) in [(0.0, 1u8, "LIGHT SIDE", "JEDI", LIGHT), (1.0, 2u8, "DARK SIDE", "SITH", DARK)] {
            let locked = limits.forced_side.is_some_and(|forced| forced != side);
            let cb = [a[0] + k * (half + 12.0 * s), y, half, 80.0 * s];
            let hit = b.act(Action::ForceSide(side));
            b.add(Widget::Side { b: cb, title: title.to_owned(), order: order.to_owned(), color,
                selected: force.side == side, enabled: !locked, hit });
            if locked {
                b.tip(cb, &["Fixed by g_forceBasedTeams for your current team."]);
            }
        }
        y += 92.0 * s;

        // Rank, points and the budget blade.
        let used = force.used(limits.free_saber);
        let budget = force.budget().max(1);
        let side_color = if force.side == 2 { DARK } else { LIGHT };
        b.text([a[0], y, a[2] * 0.6, 24.0 * s], FORCE_MASTERY_NAMES[limits.max_rank.min(7) as usize].to_ascii_uppercase(), 13.0, Tone::Text);
        b.text_at([a[0], y, a[2], 24.0 * s], format!("{used} / {budget} POINTS"), 12.0,
            if used >= budget { Tone::Warning } else { Tone::Dim }, Align::Right);
        y += 28.0 * s;
        let fraction = (used as f32 / budget as f32).clamp(0.0, 1.0);
        b.add(Widget::Saber { a: [a[0] + 2.0 * s, y + 8.0 * s], b: [a[0] + a[2] - 2.0 * s, y + 8.0 * s], width: 3.0 * s,
            color: side_color, lit: fraction });
        y += 26.0 * s;

        // Powers: neutral first, then the chosen side's.
        let neutral = Palette::console().cyan;
        let aligned: &[usize] = if force.side == 2 { &FORCE_DARK_ORDER } else { &FORCE_LIGHT_ORDER };
        let rows = FORCE_NEUTRAL_ORDER.len() + aligned.len();
        let row = ((a[1] + a[3] - y - 2.0 * 30.0 * s) / rows as f32).clamp(26.0 * s, 36.0 * s);
        for (title, powers, color) in [
            ("CORE POWERS", &FORCE_NEUTRAL_ORDER[..], neutral),
            (if force.side == 2 { "DARK SIDE POWERS" } else { "LIGHT SIDE POWERS" }, aligned, side_color),
        ] {
            b.heading([a[0], y + 4.0 * s, a[2], 22.0 * s], title, "");
            y += 30.0 * s;
            for &power in powers {
                self.profile_power_row(b, [a[0], y, a[2], row], &force, &limits, power, color);
                y += row;
            }
        }
    }

    fn profile_power_row(&self, b: &mut Build, rb: [f32; 4], force: &ProfileForceConfig, limits: &rules::ForceLimits,
        power: usize, color: Rgba) {
        let s = b.s;
        let level = force.powers[power];
        let lock = rules::lock_reason(power, limits.disabled, limits.gametype, force);
        let min_level = min_level(power, limits);
        b.force_rows.push((rb, power));
        b.text([rb[0] + 10.0 * s, rb[1], rb[2] * 0.5, rb[3]], FORCE_NAMES[power], 13.5,
            if lock.is_some() { Tone::Faint } else { Tone::Text });
        let crystal = 38.0 * s;
        let crystals_x = rb[0] + rb[2] - 3.0 * crystal;
        if let Some(reason) = lock {
            b.tip(rb, &[FORCE_NAMES[power], reason]);
        }
        for index in 0..3u8 {
            let target = index + 1;
            let lit = level >= target;
            // Clicking the top lit crystal steps back down a level.
            let next = if lit && level == target { target - 1 } else { target }.max(min_level);
            let mut trial = *force;
            trial.powers[power] = next;
            let affordable = trial.used(limits.free_saber) <= trial.budget();
            let usable = lock.is_none() && (affordable || next < level);
            let tint = if lock.is_some() { Palette::console().faint } else if usable { color } else { Palette::console().danger };
            let kb = [crystals_x + f32::from(index) * crystal, rb[1], crystal, rb[3]];
            let hit = b.act(Action::ForcePower(power, next));
            b.add(Widget::Kyber { b: kb, color: tint, lit, enabled: usable && next != level, rank: target, hit });
            if lock.is_none() {
                if usable {
                    let cost = FORCE_COSTS[power][usize::from(target)];
                    b.tip(kb, &[&format!("{} level {target}", FORCE_NAMES[power]), &format!("{cost} points")]);
                } else {
                    b.tip(kb, &["Not enough Force points."]);
                }
            }
        }
    }

    /// Right click anywhere on a power's row lowers it one level (TaystJK
    /// UI_ForcePowerRank_HandleKey, A_MOUSE2). False when not on a row.
    pub(super) fn profile_force_right_click(&mut self, p: [f32; 2]) -> bool {
        if self.profile_page.popup.is_some() {
            return false;
        }
        let Some(&(_, power)) = self.profile_page.force_rows.iter().find(|(row, _)| super::contains(*row, p)) else {
            return false;
        };
        let limits = self.profile_server_force_limits();
        let force = self.profile_force_config(&limits);
        if rules::lock_reason(power, limits.disabled, limits.gametype, &force).is_none() {
            let level = force.powers[power].saturating_sub(1).max(min_level(power, &limits));
            self.profile_force_action(Action::ForcePower(power, level));
        }
        true
    }

    pub(super) fn profile_preset_items(&mut self, items: &mut Vec<(String, String, bool, Action)>) {
        let limits = self.profile_server_force_limits();
        let side = self.profile_force_config(&limits).side;
        let selected = self.profile_page.preset_selected.clone();
        for preset in self.profile_presets(side) {
            let is = selected.as_deref() == Some(preset.name.as_str());
            items.push((preset.name.clone(), if preset.user { "saved".to_owned() } else { String::new() }, is,
                Action::PresetLoad(preset.name)));
        }
    }

    pub(super) fn profile_force_action(&mut self, action: Action) {
        let limits = self.profile_server_force_limits();
        let mut force = self.profile_force_config(&limits);
        match action {
            Action::ForceSide(side) => {
                if limits.forced_side.is_some_and(|forced| forced != side) || force.side == side {
                    return;
                }
                force.side = side;
                force.normalize(limits.max_rank, limits.disabled, limits.gametype, limits.free_saber);
                self.profile_page.preset_selected = None;
                self.profile_write_force(force);
            }
            Action::ForcePower(power, level) => {
                if force.powers[power] == level {
                    return;
                }
                force.powers[power] = level;
                force.normalize(limits.max_rank, limits.disabled, limits.gametype, limits.free_saber);
                self.profile_page.preset_selected = None;
                // The preview plays once clicks settle.
                self.profile_force_preview_pending = Some((power, Instant::now()));
                self.profile_write_force(force);
            }
            Action::PresetStep(step) => {
                let presets = self.profile_presets(force.side);
                let names: Vec<&str> = presets.iter().map(|p| p.name.as_str()).collect();
                let current = self.profile_page.preset_selected.clone().unwrap_or_default();
                if let Some(next) = cycle(&names, &current, step).map(str::to_owned) {
                    self.profile_force_action(Action::PresetLoad(next));
                }
            }
            Action::PresetLoad(name) => {
                let loaded = rules::read_preset(&self.base, self.game.as_deref(), force.side, &name)
                    .and_then(|text| rules::load_preset(&text, &limits));
                match loaded {
                    Some(loaded) => {
                        self.profile_page.preset_selected = Some(name.clone());
                        self.profile_page.preset_name = name;
                        self.profile_write_force(loaded);
                        // The loaded side may differ: list its folder next.
                        self.profile_page.presets = None;
                    }
                    None => self.profile_status(format!("Could not load the preset \"{name}\"."), Tone::Warning),
                }
            }
            Action::PresetSave => {
                let name = rules::preset_file_name(&self.profile_page.preset_name);
                if name.is_empty() {
                    self.profile_status("You did not provide a name for the template.", Tone::Warning);
                    return;
                }
                match rules::save_preset(&self.base, self.game.as_deref(), &name, &force) {
                    Ok(()) => {
                        self.profile_page.presets = None;
                        self.profile_page.preset_selected = Some(name.clone());
                        self.profile_page.preset_name = name.clone();
                        self.profile_status(format!("Template saved as \"{name}\"."), Tone::Accent);
                    }
                    Err(error) => self.profile_status(error, Tone::Warning),
                }
            }
            Action::PresetDelete => {
                let Some(name) = self.profile_page.preset_selected.clone() else { return };
                match rules::delete_preset(&self.base, self.game.as_deref(), force.side, &name) {
                    Ok(()) => {
                        self.profile_page.presets = None;
                        self.profile_page.preset_selected = None;
                        self.profile_status(format!("Deleted \"{name}\"."), Tone::Dim);
                    }
                    Err(error) => self.profile_status(error, Tone::Warning),
                }
            }
            _ => {}
        }
    }
}
