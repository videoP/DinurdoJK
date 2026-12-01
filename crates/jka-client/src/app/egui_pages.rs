//! The in-game third-person camera editor and the jaPRO player style bits.

use super::egui_theme as theme;
use super::*;

/// Third-person settings as they were when the editor opened, so CANCEL (or
/// ESC) can put every value back.
pub(super) struct CameraEditState {
    pub(super) original: ThirdPersonSettings,
}

const CAMERA_RANGE: std::ops::RangeInclusive<f32> = 20.0..=500.0;

impl App {
    // ------------------------------------------------------------- camera --

    /// The full-screen camera editor: the live game with a toolbar over it.
    pub(super) fn egui_camera_editor(&mut self, root: &mut egui::Ui) {
        let surface = root.interact(
            root.max_rect(),
            egui::Id::new("jka_camera_edit_surface"),
            egui::Sense::click_and_drag(),
        );
        let mut changed = false;
        let panning = surface.dragged_by(egui::PointerButton::Primary);
        let aiming = surface.dragged_by(egui::PointerButton::Secondary);
        if panning || aiming {
            root.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        } else if surface.hovered() {
            root.ctx().set_cursor_icon(egui::CursorIcon::Grab);
        }

        // Wheel: zoom. Multiplicative so a notch feels the same close up and far away.
        if surface.hovered() {
            let scroll = root.input(|input| input.smooth_scroll_delta.y);
            if scroll.abs() > f32::EPSILON {
                let range = self.third_person.range * (-scroll * 0.002).exp();
                self.third_person.range = range.clamp(*CAMERA_RANGE.start(), *CAMERA_RANGE.end());
                changed = true;
            }
        }
        let drag = surface.drag_delta();
        if panning && drag != egui::Vec2::ZERO {
            // The player follows the cursor: dragging right slides the view
            // right (the camera moves left), dragging down lowers the target.
            self.third_person.horz_offset = (self.third_person.horz_offset + drag.x * 0.25).clamp(-200.0, 200.0);
            self.third_person.vert_offset = (self.third_person.vert_offset + drag.y * 0.25).clamp(-80.0, 200.0);
            changed = true;
        }
        if aiming && drag != egui::Vec2::ZERO {
            // Dragging right swings the camera round to the right of the
            // player; dragging down lifts it to look down at them.
            let angle = self.third_person.angle + drag.x * 0.3;
            self.third_person.angle = (angle + 180.0).rem_euclid(360.0) - 180.0;
            self.third_person.pitch_offset = (self.third_person.pitch_offset + drag.y * 0.2).clamp(-80.0, 60.0);
            changed = true;
        }

        let (mut save, mut cancel, mut reset) = (false, false, false);
        if root.input(|input| input.key_pressed(egui::Key::Enter)) {
            save = true;
        }
        let third = self.third_person;
        egui::Area::new(egui::Id::new("jka_camera_edit_toolbar"))
            .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 14.0))
            .order(egui::Order::Foreground)
            .show(root.ctx(), |ui| {
                egui::Frame::new()
                    .fill(crate::app::egui_theme::pick(egui::Color32::from_rgba_premultiplied(10, 15, 22, 236), theme::PANEL_FILL()))
                    .stroke(egui::Stroke::new(1.0_f32, theme::LINE_STRONG()))
                    .inner_margin(egui::Margin::symmetric(14, 9))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            theme::glow_label(ui, "CAMERA", 13.0, theme::TEXT());
                            ui.separator();
                            for (label, value) in [
                                ("Range", format!("{:.0}", third.range)),
                                ("Horizontal", format!("{:.0}", third.horz_offset)),
                                ("Vertical", format!("{:.0}", third.vert_offset)),
                                ("Angle", format!("{:.0}°", third.angle)),
                                ("Pitch", format!("{:.0}°", third.pitch_offset)),
                            ] {
                                theme::label(ui, theme::plain(label, 11.0, theme::TEXT_FAINT()));
                                theme::label(ui, theme::plain(&value, 12.5, theme::TEXT()));
                                ui.add_space(6.0);
                            }
                            ui.separator();
                            if theme::primary_button(ui, "SAVE").clicked() {
                                save = true;
                            }
                            if theme::ghost_button(ui, "RESET").clicked() {
                                reset = true;
                            }
                            if theme::ghost_button(ui, "CANCEL").clicked() {
                                cancel = true;
                            }
                        });
                        theme::label(
                            ui,
                            theme::plain(
                                "Scroll: zoom  ·  Drag: move the camera  ·  Hold right mouse: aim  ·  Enter: save  ·  Esc: cancel",
                                10.5,
                                theme::TEXT_FAINT(),
                            ),
                        );
                    });
            });

        if reset {
            self.reset_camera_view();
            changed = true;
        }
        if save {
            self.finish_camera_edit(true);
        } else if cancel {
            self.finish_camera_edit(false);
        } else if changed {
            self.egui_repaint_requested = true;
        }
    }

    // --------------------------------------------------------- cosmetics --

    pub(in crate::app) fn set_style_bit(&mut self, bit: u32, on: bool) {
        let mut style = self.japro_cg.style_player;
        if on {
            style |= bit;
        } else {
            style &= !bit;
        }
        let _ = self.set_console_cvar("cg_stylePlayer", &style.to_string());
    }

}
