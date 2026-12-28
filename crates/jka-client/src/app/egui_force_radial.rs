//! Hold `/forcewheel` to pick a Force power with the relative-mouse wheel shared
//! with `/dev` and `/emote`. Unlike those, releasing the bind commits the
//! highlighted power; right click, Escape or losing focus cancels. It only
//! selects: `+useforce` still fires the power.
use super::egui_dev_radial::{paint_annular_sector, paint_arc};
use super::egui_emote_radial::selected_sector;
use super::egui_theme as theme;
use super::*;
use crate::net::mod_support::ServerMod;
use crate::ui::{FORCE_POWER_NAMES, FORCE_POWER_SORTED};
use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, PI};

const INNER_RADIUS: f32 = 0.36;
const SECTOR_GAP: f32 = 0.02;

fn sector_angle(index: usize, count: usize) -> f32 {
    -FRAC_PI_2 + index as f32 * 2.0 * PI / count as f32
}

impl App {
    /// The powers on the wheel, clockwise from the top in forcenext order.
    /// Empty whenever forcenext could not select a power either.
    fn force_radial_powers(&self) -> Vec<u8> {
        let local = self.game_session.as_ref().is_some_and(|session| session.live && session.local);
        if !local && !self.live_connected() { return Vec::new(); }
        let Some(ps) = self.live_player_state() else { return Vec::new() };
        if ps.persistant[3] == 3
            || ps.field_i32("pm_type").unwrap_or(0) == 4
            || ps.field_i32("pm_flags").unwrap_or(0) & 4096 != 0
            || crate::net::LiveInput::no_useable_force(ps, self.active_server_mod() == ServerMod::Japro)
        {
            return Vec::new();
        }
        let known = crate::net::LiveInput::selectable_force_bits(ps);
        FORCE_POWER_SORTED.iter().copied().filter(|&power| known & (1 << power) != 0).collect()
    }

    pub(in crate::app) fn toggle_force_radial(&mut self) {
        if self.overlay == OverlayMode::ForceRadial {
            self.close_force_radial();
            return;
        }
        let powers = self.force_radial_powers();
        if powers.is_empty() { return; }
        self.request_force_icons(&powers);
        self.dev_radial_return_overlay = if self.overlay == OverlayMode::Console {
            self.overlay_after_console()
        } else {
            self.overlay
        };
        // Start on the current power, so a quick tap of the bind changes nothing.
        let current = powers.iter().position(|&power| power == self.live_input.force_select).unwrap_or(0);
        let angle = sector_angle(current, powers.len());
        self.dev_radial_offset = [angle.cos() * 0.28, angle.sin() * 0.28];
        self.set_overlay(OverlayMode::ForceRadial);
        self.set_capture(true);
    }

    pub(in crate::app) fn close_force_radial(&mut self) {
        self.set_overlay(self.dev_radial_return_overlay);
    }

    /// Select the highlighted power and show the regular Force selector.
    pub(in crate::app) fn commit_force_radial(&mut self) {
        if self.overlay != OverlayMode::ForceRadial { return; }
        let powers = self.force_radial_powers();
        let power = powers.get(selected_sector(self.dev_radial_offset, powers.len())).copied();
        self.close_force_radial();
        let Some(power) = power else { return };
        let (selected, shown_ms) = if self.live_input.is_jk2() {
            use jka_movement::jk2::select::Outcome;
            let Some(frame) = self.jk2_selection_frame() else { return };
            match self.live_input.jk2_select_force(&frame, power) {
                Ok(outcome) => (outcome == Outcome::Selected, 1530),
                Err(error) => {
                    self.push_console_line(format!("^1forcewheel: {error}"));
                    return;
                }
            }
        } else {
            let Some(ps) = self.live_player_state().cloned() else { return };
            (self.live_input.select_force(&ps, power), 1400)
        };
        if selected {
            self.force_select_until = Some(Instant::now() + Duration::from_millis(shown_ms));
            self.weapon_select_until = None;
            self.inventory_select_until = None;
            self.publish_transient_ui();
        }
    }

    pub(in crate::app) fn key_bound_to_force_wheel(&self, code: KeyCode) -> bool {
        self.bindings
            .get_resolved(keybinds::bind_key_for_code(code), self.spectator_binding_context())
            .is_some_and(|binding| keybinds::binding_contains_command(binding, "forcewheel"))
    }

    pub(in crate::app) fn mouse_button_bound_to_force_wheel(&self, button: MouseButton) -> bool {
        let number = match button {
            MouseButton::Left => 1,
            MouseButton::Right => 2,
            MouseButton::Middle => 3,
            MouseButton::Back => 4,
            MouseButton::Forward => 5,
            _ => return false,
        };
        self.bindings
            .get_resolved(BindKey::Mouse(number), self.spectator_binding_context())
            .is_some_and(|binding| keybinds::binding_contains_command(binding, "forcewheel"))
    }

    pub(in crate::app) fn force_icon_key(jk2: Option<u8>, power: u8) -> String {
        format!("force-icon:{jk2:?}:{power}")
    }

    /// Decode missing icons on the UI catalog worker; names show until then.
    fn request_force_icons(&mut self, powers: &[u8]) {
        let jk2 = jka_assets::pk3::active_jk2();
        for &power in powers {
            let key = Self::force_icon_key(jk2, power);
            if self.force_icon_textures.contains_key(&(jk2, power))
                || self.ui_catalog.icons_missing.contains(&key)
                || !self.ui_catalog.icons_inflight.insert(key)
            {
                continue;
            }
            self.ui_catalog.request_as(&self.base, self.game.as_deref(), jk2,
                ui_catalog::CatalogRequest::ForceIcon { jk2, power });
        }
    }

    pub(super) fn egui_force_radial(&mut self, root: &mut egui::Ui) {
        let powers = self.force_radial_powers();
        // Died, or lost every power, while holding the wheel.
        if powers.is_empty() { return; }
        let jk2 = jka_assets::pk3::active_jk2();
        let rect = root.max_rect();
        let center = rect.center();
        let outer = (rect.width().min(rect.height()) * 0.37).clamp(125.0, 205.0);
        let inner = outer * INNER_RADIUS;
        let icon_radius = (inner + outer) * 0.5;
        let step = 2.0 * PI / powers.len() as f32;
        let icon_size = (icon_radius * step * 0.7).min((outer - inner) * 0.62);
        let selected = selected_sector(self.dev_radial_offset, powers.len());
        let painter = root.painter();

        // No fullscreen dimming: this wheel is used in the middle of a fight.
        painter.circle_filled(center, outer + 5.0, egui::Color32::from_black_alpha(90));
        for (index, &power) in powers.iter().enumerate() {
            let angle = sector_angle(index, powers.len());
            let gap = if powers.len() == 1 { 0.0 } else { SECTOR_GAP };
            let (start, end) = (angle - step * 0.5 + gap, angle + step * 0.5 - gap);
            let highlighted = index == selected;
            let fill = if highlighted {
                theme::pick(egui::Color32::from_rgba_unmultiplied(38, 94, 151, 240), egui::Color32::from_rgba_unmultiplied(70, 102, 68, 240))
            } else {
                theme::pick(egui::Color32::from_rgba_unmultiplied(17, 25, 37, 234), egui::Color32::from_rgba_unmultiplied(27, 24, 21, 234))
            };
            let rim = if highlighted { theme::ACCENT() } else { theme::LINE_STRONG() };
            // One or two powers make very wide slices; split them to stay round.
            let parts = ((end - start) / FRAC_PI_4).ceil().max(1.0) as usize;
            let span = (end - start) / parts as f32;
            for part in 0..parts {
                let from = start + part as f32 * span;
                paint_annular_sector(painter, center, inner, outer, from, from + span, fill);
                paint_arc(painter, center, outer, from, from + span, egui::Stroke::new(1.5, rim));
                paint_arc(painter, center, inner, from, from + span, egui::Stroke::new(1.0, theme::LINE()));
            }

            let anchor = center + egui::vec2(angle.cos(), angle.sin()) * icon_radius;
            if let Some(texture) = self.force_icon_textures.get(&(jk2, power)) {
                let size = icon_size * if highlighted { 1.15 } else { 1.0 };
                painter.image(
                    texture.id(),
                    egui::Rect::from_center_size(anchor, egui::Vec2::splat(size)),
                    egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
                    egui::Color32::WHITE,
                );
            } else {
                painter.text(anchor, egui::Align2::CENTER_CENTER, FORCE_POWER_NAMES[usize::from(power)],
                    egui::FontId::proportional(9.5), if highlighted { theme::bright() } else { theme::TEXT() });
            }
        }

        painter.circle_filled(center, inner - 3.0, theme::CHROME());
        painter.circle_stroke(center, inner - 2.0, egui::Stroke::new(1.0, theme::LINE_STRONG()));
        painter.text(center, egui::Align2::CENTER_CENTER, FORCE_POWER_NAMES[usize::from(powers[selected])].to_uppercase(),
            egui::FontId::proportional(if outer < 165.0 { 10.0 } else { 13.0 }), theme::TEXT());
        painter.text(center + egui::vec2(0.0, outer + 20.0), egui::Align2::CENTER_CENTER,
            "RELEASE TO SELECT  ·  RIGHT CLICK CANCELS", egui::FontId::proportional(10.0), theme::TEXT_DIM());
    }
}
