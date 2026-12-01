//! Menu pages added for the jaPRO cgame options: the Setup -> Camera page and
//! its in-game editor, Network and Vote pages, plus visibility and race HUD controls.

use super::egui_menu::jka_colored_text;
use super::egui_theme as theme;
use super::*;
use crate::japro_cg::style;

/// Third-person settings as they were when the editor opened, so CANCEL (or
/// ESC) can put every value back.
pub(super) struct CameraEditState {
    pub(super) original: ThirdPersonSettings,
}

/// Text boxes and numbers of the Vote page's "call a vote" forms.
pub(super) struct VoteMenuState {
    map: String,
    poll: String,
    time_limit: u32,
    frag_limit: u32,
    capture_limit: u32,
}

impl Default for VoteMenuState {
    fn default() -> Self {
        Self { map: String::new(), poll: String::new(), time_limit: 20, frag_limit: 20, capture_limit: 8 }
    }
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

    // ------------------------------------------------------------ network --

    // --------------------------------------------------------------- vote --

    pub(super) fn egui_vote_page(&mut self, ui: &mut egui::Ui) {
        theme::page_title(ui, "VOTE", "Vote on the running vote or call a new one.");
        if !self.live_connected() {
            theme::banner(ui, "Voting is only available while connected to a server.", theme::WARNING());
            return;
        }
        let vote = self.game_session.as_ref().and_then(|session| session.vote_ui.clone());
        let japro = self.connected_server_mod() == crate::net::mod_support::ServerMod::Japro;
        let gametype = self.game_session.as_ref().map_or(0, |session| session.client_game.gametype());
        let players: Vec<(usize, String)> = self
            .game_session
            .as_ref()
            .map(|session| {
                (0..64)
                    .filter_map(|client| {
                        session
                            .client_game
                            .client_name(client)
                            .filter(|name| !name.is_empty())
                            .map(|name| (client, name))
                    })
                    .collect()
            })
            .unwrap_or_default();

        let mut command: Option<String> = None;
        egui::ScrollArea::vertical()
            .id_salt("jka_vote_page")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                theme::section(ui, "CURRENT VOTE", "");
                match &vote {
                    Some(vote) => {
                        let title = match vote.param.as_deref().filter(|param| !param.is_empty()) {
                            Some(param) => format!("{}: {param}", vote.label),
                            None => vote.label.clone(),
                        };
                        ui.label(jka_colored_text(&title, 15.0, theme::TEXT()));
                        ui.add_space(2.0);
                        theme::label(
                            ui,
                            theme::plain(
                                &format!(
                                    "{} s left  ·  Yes {}  ·  No {}",
                                    vote.seconds_left, vote.yes, vote.no
                                ),
                                12.0,
                                theme::TEXT_DIM(),
                            ),
                        );
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            if theme::primary_button(ui, "VOTE YES").clicked() {
                                command = Some("vote yes".into());
                            }
                            ui.add_space(8.0);
                            if theme::ghost_button(ui, "VOTE NO").clicked() {
                                command = Some("vote no".into());
                            }
                        });
                    }
                    None => {
                        theme::label(ui, theme::plain("No vote is running.", 12.5, theme::TEXT_FAINT()));
                    }
                }

                theme::section(ui, "CALL A VOTE", "Servers decide which votes they allow; a refused vote is explained in the console.");
                if menu_call(ui, "Restart map", "Vote to restart the current map.") {
                    command = Some("callvote map_restart".into());
                }
                if menu_call(ui, "Next map", "Vote to move on to the next map in the rotation.") {
                    command = Some("callvote nextmap".into());
                }
                if menu_call(ui, "Warmup", "Vote to hold a warmup period before the next round.") {
                    command = Some("callvote g_doWarmup 1".into());
                }
                if japro {
                    if menu_call(ui, "Pause", "jaPRO: vote to pause the game.") {
                        command = Some("callvote pause".into());
                    }
                    if menu_call(ui, "Restart scores", "jaPRO: vote to reset every player's score.") {
                        command = Some("callvote score_restart".into());
                    }
                }

                theme::section(ui, "MAP", "Type a map name, or pick one from the maps this client knows.");
                ui.horizontal(|ui| {
                    let response = ui.add(
                        egui::TextEdit::singleline(&mut self.vote_menu.map)
                            .desired_width(240.0)
                            .hint_text("mp/ffa3"),
                    );
                    let enter = response.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
                    let ready = crate::vote::map_vote(&self.vote_menu.map);
                    ui.add_enabled_ui(ready.is_some(), |ui| {
                        if theme::primary_button(ui, "CALL MAP VOTE").clicked() || (enter && ready.is_some()) {
                            command = ready.clone();
                        }
                    });
                });
                let needle = self.vote_menu.map.trim().to_ascii_lowercase();
                if !needle.is_empty() {
                    let matches: Vec<String> = self
                        .solo_maps
                        .iter()
                        .filter(|map| map.map_name.to_ascii_lowercase().contains(&needle) && !map.map_name.eq_ignore_ascii_case(&needle))
                        .take(10)
                        .map(|map| map.map_name.clone())
                        .collect();
                    ui.horizontal_wrapped(|ui| {
                        for name in matches {
                            if theme::chip(ui, &name, false).clicked() {
                                self.vote_menu.map = name;
                            }
                        }
                    });
                } else if self.solo_maps.is_empty() {
                    self.ensure_solo_map_catalog();
                }

                theme::section(ui, "GAME TYPE", "Vote to switch the server to another game type (the map restarts).");
                ui.horizontal_wrapped(|ui| {
                    for &(number, label) in crate::vote::GAME_TYPES {
                        if theme::chip(ui, label, i32::from(number) == gametype).clicked() {
                            command = Some(crate::vote::gametype_vote(number));
                        }
                    }
                });

                theme::section(ui, "LIMITS", "");
                let capture = matches!(gametype, 8 | 9);
                let limits: [(&str, &str, &str, u32); 3] = [
                    ("Time limit", "timelimit", "minutes", 0),
                    ("Frag limit", "fraglimit", "frags", 1),
                    ("Capture limit", "capturelimit", "captures", 2),
                ];
                for (label, kind, unit, slot) in limits {
                    if (slot == 2) != capture && slot != 0 {
                        // Frag limits apply outside capture-the-flag, capture limits inside it.
                        continue;
                    }
                    theme::row(ui, label, &format!("Vote to change the {unit} limit. 0 means no limit."), theme::Reset::None, |ui| {
                        let value = match slot {
                            0 => &mut self.vote_menu.time_limit,
                            1 => &mut self.vote_menu.frag_limit,
                            _ => &mut self.vote_menu.capture_limit,
                        };
                        ui.add(egui::DragValue::new(value).range(0..=999).speed(0.2).suffix(format!(" {unit}")));
                        ui.add_space(8.0);
                        if theme::ghost_button(ui, "CALL").clicked() {
                            command = Some(crate::vote::limit_vote(kind, *value));
                        }
                    });
                }

                theme::section(ui, "PLAYERS", "Vote to remove a player from the game or the server.");
                if players.is_empty() {
                    theme::label(ui, theme::plain("No players are listed yet.", 12.0, theme::TEXT_FAINT()));
                }
                let own = self
                    .game_session
                    .as_ref()
                    .and_then(|session| session.current_snapshot.as_ref())
                    .and_then(|snapshot| snapshot.player_state.field_i32("clientNum"))
                    .and_then(|client| usize::try_from(client).ok());
                for (client, name) in &players {
                    ui.horizontal(|ui| {
                        ui.set_min_height(26.0);
                        theme::label(ui, theme::plain(&format!("{client:>2}"), 11.5, theme::TEXT_FAINT()));
                        ui.add_space(6.0);
                        ui.label(jka_colored_text(name, 13.0, theme::TEXT()));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let is_self = Some(*client) == own;
                            ui.add_enabled_ui(!is_self, |ui| {
                                if theme::ghost_button(ui, "KICK").clicked() {
                                    command = Some(crate::vote::clientkick_vote(*client));
                                }
                                if japro && theme::ghost_button(ui, "FORCE SPECTATE").clicked() {
                                    command = Some(crate::vote::forcespec_vote(*client));
                                }
                            });
                        });
                    });
                }

                if japro {
                    theme::section(ui, "POLL", "jaPRO: ask everyone a yes/no question.");
                    ui.horizontal(|ui| {
                        let response = ui.add(
                            egui::TextEdit::singleline(&mut self.vote_menu.poll)
                                .desired_width(320.0)
                                .hint_text("Question"),
                        );
                        let enter = response.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
                        let ready = crate::vote::poll_vote(&self.vote_menu.poll);
                        ui.add_enabled_ui(ready.is_some(), |ui| {
                            if theme::primary_button(ui, "CALL POLL").clicked() || (enter && ready.is_some()) {
                                command = ready.clone();
                            }
                        });
                    });
                }
            });

        if let Some(command) = command {
            self.forward_command_to_server(&command);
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

/// A left-aligned action row: title and explanation with a CALL button.
fn menu_call(ui: &mut egui::Ui, title: &str, detail: &str) -> bool {
    let mut clicked = false;
    theme::row(ui, title, detail, theme::Reset::None, |ui| {
        clicked = theme::ghost_button(ui, "CALL VOTE").clicked();
    });
    clicked
}
