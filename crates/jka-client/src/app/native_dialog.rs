//! The blocking dialogs: which one is up, what it says and what its input does.
//! Drawing is `ui::dialog`, over every page, and `native_dialog_event` runs
//! before every other handler, so pages never need to know a dialog exists.
use super::siege::SiegeDialog;
use crate::app::{App, OverlayMode};
use crate::ui::dialog::{self, DialogButton, DialogHit, DialogRow, DialogView, TooltipView};
use std::time::{Duration, Instant};
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::keyboard::{KeyCode, PhysicalKey};

/// Content changes (countdown, Siege data) are picked up at this rate.
const REFRESH: Duration = Duration::from_millis(100);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    DisplayConfirm,
    DemoMapMissing,
    Quit,
    Siege(SiegeDialog),
    Disconnected,
}

#[derive(Default)]
pub(in crate::app) struct State {
    kind: Option<Kind>,
    /// What the renderer draws.
    pub(in crate::app) view: Option<DialogView>,
    pub(in crate::app) tip: Option<TooltipView>,
    scroll: usize,
    refreshed: Option<Instant>,
}

pub(in crate::app) fn button(label: &str, primary: bool) -> DialogButton {
    DialogButton { label: label.to_owned(), primary }
}

impl App {
    /// Highest priority first. Only the display countdown stays over the
    /// console; the others wait until it is closed.
    fn current_dialog_kind(&self) -> Option<Kind> {
        if self.window.is_none() || self.video.skip_ui {
            return None;
        }
        if self.video_confirmation.is_some() {
            return Some(Kind::DisplayConfirm);
        }
        if self.overlay == OverlayMode::Console {
            return None;
        }
        if self.demo_missing_map_prompt.is_some() {
            return Some(Kind::DemoMapMissing);
        }
        if self.front_end && self.frontend_quit_confirmation {
            return Some(Kind::Quit);
        }
        if self.loading.is_some() {
            return None;
        }
        if let Some(siege) = self.siege_dialog {
            return Some(Kind::Siege(siege));
        }
        (self.front_end && self.disconnect_notice.is_some()).then_some(Kind::Disconnected)
    }

    fn build_dialog(&self, kind: Kind) -> Option<DialogView> {
        let text = |value: &str| DialogRow::Text(value.to_owned());
        let (title, rows, buttons) = match kind {
            Kind::DisplayConfirm => {
                let seconds = self.video_confirmation_seconds()?;
                let plural = if seconds == 1 { "" } else { "s" };
                (
                    "KEEP THESE DISPLAY SETTINGS?",
                    vec![
                        text("The previous display mode is restored automatically if you do nothing."),
                        DialogRow::Heading(format!("Reverting in {seconds} second{plural}")),
                    ],
                    vec![button("KEEP  (ENTER)", true), button("REVERT  (ESC)", false)],
                )
            }
            Kind::DemoMapMissing => {
                let prompt = self.demo_missing_map_prompt.as_ref()?;
                (
                    "DEMO MAP NOT FOUND",
                    vec![
                        text("This demo was recorded on a map that is not installed locally."),
                        DialogRow::Heading(prompt.map_name.clone()),
                        text(&prompt.reason),
                        text("You can still play the recorded snapshots, but world geometry and map-dependent effects may be missing."),
                    ],
                    vec![button("CONTINUE ANYWAY", true), button("EXIT", false)],
                )
            }
            Kind::Quit => (
                "QUIT DINURDOJK?",
                vec![text("Are you sure you want to exit to desktop?")],
                vec![button("QUIT GAME", true), button("CANCEL", false)],
            ),
            Kind::Disconnected => (
                "DISCONNECTED",
                vec![
                    text("The server closed the connection."),
                    DialogRow::Heading(self.disconnect_notice.clone()?),
                ],
                vec![button("OK", true)],
            ),
            Kind::Siege(siege) => return self.siege_dialog_view(siege),
        };
        Some(DialogView { title: title.to_owned(), rows, buttons, ..Default::default() })
    }

    pub(in crate::app) fn tick_native_dialog(&mut self) {
        self.discard_stale_siege_dialog();
        let kind = self.current_dialog_kind();
        if kind.is_none() && self.native_dialog.kind.is_none() {
            return;
        }
        if kind == self.native_dialog.kind
            && self.native_dialog.refreshed.is_some_and(|at| at.elapsed() < REFRESH)
        {
            return;
        }
        self.refresh_native_dialog();
    }

    fn refresh_native_dialog(&mut self) {
        let kind = self.current_dialog_kind();
        if kind != self.native_dialog.kind {
            self.native_dialog.scroll = 0;
        }
        let pointer = [self.cursor_position.0 as f32, self.cursor_position.1 as f32];
        let mut view = kind.and_then(|kind| self.build_dialog(kind));
        if let Some(view) = &mut view {
            view.scroll = self.native_dialog.scroll;
            view.pointer = pointer;
        }
        self.native_dialog.kind = kind.filter(|_| view.is_some());
        self.native_dialog.refreshed = Some(Instant::now());
        if view == self.native_dialog.view {
            return;
        }
        let was_open = self.native_dialog.view.is_some();
        let is_open = view.is_some();
        self.native_dialog.view = view;
        if is_open && !was_open {
            self.set_capture(false);
        } else if was_open && !is_open && self.overlay == OverlayMode::None {
            if self.demo_playback_active() {
                self.sync_demo_camera_capture();
            } else {
                self.set_capture(true);
            }
        }
        self.publish_ui();
    }

    /// `true`: the dialog took the event. Key and button releases go on, so
    /// held binds and drags still end.
    pub(in crate::app) fn native_dialog_event(&mut self, event: &WindowEvent) -> bool {
        let Some(kind) = self.native_dialog.kind else {
            return false;
        };
        // A command or packet may have resolved it since the last tick.
        if self.current_dialog_kind() != Some(kind) {
            self.refresh_native_dialog();
            return false;
        }
        let Some(size) = self.window.as_ref().map(|window| window.inner_size()) else {
            return false;
        };
        let Some(view) = self.native_dialog.view.as_ref() else {
            return false;
        };
        let layout = dialog::layout(view, size.width, size.height);
        let previous = view.pointer;
        match event {
            WindowEvent::CursorMoved { position, .. } => {
                self.cursor_position = (position.x, position.y);
                // egui keeps tracking the pointer, so its next click is not stale.
                if let (Some(window), Some(state)) = (self.window.as_ref(), self.egui_state.as_mut()) {
                    self.egui_repaint_requested |= state.on_window_event(window, event).repaint;
                }
                let next = [position.x as f32, position.y as f32];
                if let Some(view) = self.native_dialog.view.as_mut() {
                    view.pointer = next;
                }
                if layout.hit(previous) != layout.hit(next) {
                    self.publish_ui();
                }
                true
            }
            WindowEvent::MouseInput { state: ElementState::Pressed, button, .. } => {
                let point = [self.cursor_position.0 as f32, self.cursor_position.1 as f32];
                if *button == MouseButton::Left {
                    if let Some(hit) = layout.hit(point) {
                        self.activate_dialog(kind, hit);
                    }
                }
                true
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let notches = match delta {
                    MouseScrollDelta::LineDelta(_, y) => *y,
                    MouseScrollDelta::PixelDelta(p) => (p.y / 40.0) as f32,
                };
                if notches != 0.0 {
                    self.scroll_dialog(if notches < 0.0 { 3 } else { -3 }, layout.first, layout.max_scroll());
                }
                true
            }
            WindowEvent::KeyboardInput { event: key, .. } => {
                // The countdown's keys are handled next to its timer.
                if key.state != ElementState::Pressed || kind == Kind::DisplayConfirm {
                    return false;
                }
                let PhysicalKey::Code(code) = key.physical_key else {
                    return true;
                };
                match code {
                    KeyCode::Backquote | KeyCode::PrintScreen => return false,
                    KeyCode::Enter | KeyCode::NumpadEnter if self.modifiers.alt_key() => return false,
                    KeyCode::Escape if !key.repeat => {
                        // The second button cancels; a lone button closes.
                        let index = usize::from(matches!(kind, Kind::Quit | Kind::DemoMapMissing));
                        self.activate_dialog(kind, DialogHit::Button(index));
                    }
                    KeyCode::Enter | KeyCode::NumpadEnter if !key.repeat => {
                        // Siege class and briefing pages have no default action.
                        if !matches!(kind, Kind::Siege(siege) if siege != SiegeDialog::RoundMessage) {
                            self.activate_dialog(kind, DialogHit::Button(0));
                        }
                    }
                    KeyCode::ArrowUp => self.scroll_dialog(-1, layout.first, layout.max_scroll()),
                    KeyCode::ArrowDown => self.scroll_dialog(1, layout.first, layout.max_scroll()),
                    KeyCode::PageUp => self.scroll_dialog(-8, layout.first, layout.max_scroll()),
                    KeyCode::PageDown => self.scroll_dialog(8, layout.first, layout.max_scroll()),
                    _ => {}
                }
                true
            }
            WindowEvent::Ime(_) => true,
            _ => false,
        }
    }

    fn scroll_dialog(&mut self, lines: isize, first: usize, max: usize) {
        let next = first.saturating_add_signed(lines).min(max);
        if next == first {
            return;
        }
        self.native_dialog.scroll = next;
        if let Some(view) = self.native_dialog.view.as_mut() {
            view.scroll = next;
        }
        self.publish_ui();
    }

    fn activate_dialog(&mut self, kind: Kind, hit: DialogHit) {
        match (kind, hit) {
            (Kind::DisplayConfirm, DialogHit::Button(0)) => self.confirm_video_settings(),
            (Kind::DisplayConfirm, DialogHit::Button(_)) => self.revert_video_settings("REJECTED"),
            (Kind::DemoMapMissing, DialogHit::Button(0)) => self.choose_demo_missing_map_continue(),
            (Kind::DemoMapMissing, DialogHit::Button(_)) => self.choose_demo_missing_map_exit(),
            (Kind::Quit, DialogHit::Button(index)) => {
                self.frontend_quit_confirmation = false;
                if index == 0 {
                    self.request_quit();
                }
            }
            (Kind::Disconnected, DialogHit::Button(_)) => self.disconnect_notice = None,
            (Kind::Siege(_), DialogHit::Button(_)) => self.close_siege_dialog(),
            (Kind::Siege(_), DialogHit::Choice(index)) => self.siege_select_class(index),
            _ => return,
        }
        if self.quit_requested {
            return;
        }
        self.egui_repaint_requested = true;
        self.refresh_native_dialog();
        self.publish_ui();
    }

    /// Top of the main-menu footer strip, physical pixels. egui hit-tests the
    /// footer, so its height is in egui points.
    pub(in crate::app) fn frontend_footer_top(&self, height: u32) -> f32 {
        let height = height as f32;
        height - (crate::neon_menu::footer::HEIGHT * self.egui_ctx.pixels_per_point()).min(height * 0.19)
    }

    pub(in crate::app) fn set_footer_tip(&mut self, tip: Option<TooltipView>) {
        if self.native_dialog.tip != tip {
            self.native_dialog.tip = tip;
            self.publish_ui();
        }
    }
}
