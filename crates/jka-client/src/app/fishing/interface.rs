//! Fishing presentation snapshots. No gameplay decisions in the renderer.
use super::*;
use crate::profile_wire::unpack_fish;
use crate::ui::fishing::{Action, Fish, Hud, Inventory, View};

fn fish(species: usize, kg: f32) -> Fish {
    let spec = &SPECIES[species];
    Fish {
        name: spec.name,
        kg,
        cm: fish_length_cm(species, kg),
        rare: spec.rarity <= 0.30,
        feeds: spec.food.eater(),
    }
}

impl Fishing {
    pub(super) fn hud(&self, key: impl Fn(&str) -> String) -> Option<Hud> {
        if !self.active() || (self.state == State::Landing && self.t < 0.8) {
            return None;
        }
        let mut hud = Hud {
            title: String::new(),
            detail: String::new(),
            line: if self.out() { self.line_out } else { 0.0 },
            power: None,
            warning: false,
            pulse: 0.5 + 0.5 * (self.t * 12.0).sin(),
            opacity: 1.0,
            notes: Vec::new(),
        };
        match self.state {
            State::Fighting => {
                // The reel counter is the only instrument during a fight.
                // Pull, direction, fatigue and danger have physical tells.
                if !self.hints {
                    return None;
                }
                hud.line = self.fight.as_ref()?.line_length;
                hud.title = "LINE OUT".into();
                if self.t < 7.0 {
                    hud.detail = match self.rod {
                        RodKind::Spin => String::new(),
                        RodKind::Tenkara => format!("{}   Hold the line     Lean the rod against its run", key("fish_cast")),
                        RodKind::Fly => format!("Let it run     {}   Wind when it rests", key("fish_cast")),
                    };
                }
                hud.opacity = 0.82;
            }
            State::Retrieving if self.auto_retrieve => {
                hud.title = self.notice.into();
                hud.detail = "Reeling in".into();
            }
            State::Floating if self.bite.as_ref().is_some_and(|b| b.phase == Phase::Take) => {
                hud.title = "STRIKE NOW".into();
                hud.warning = true;
                if self.hints {
                    hud.detail = format!("{}   Set the hook", key("fish_cast"));
                }
            }
            State::Landing => {
                hud.line = 0.0;
                hud.title = SPECIES[self.catch?.0].name.into();
                hud.detail = format!(
                    "{}   Unhook     {}   Release",
                    key("fish_retrieve"),
                    key("fish_cast")
                );
            }
            State::Grabbing => {
                hud.title = self.grab_title().into();
                hud.warning = true;
                hud.detail = if self.notice_t > 0.0 {
                    self.notice.into()
                } else {
                    format!("{}   Punch it     {}   Throw it back", key("fish_cast"), key("fish_retrieve"))
                };
            }
            // One stroke each way for as long as the button is held.
            State::Flying if self.whip.held => {
                let e = self.aerial.e;
                hud.title = if e < 0.88 { "FORWARD CAST" } else if e < 1.45 { "PULL BACK NOW" } else { "LINE FALLING" }.into();
                hud.power = Some((e / 1.45).min(1.0));
                hud.line = self.aerial.carry;
                hud.detail = if self.aerial.quality < 0.5 {
                    "Weak stroke - wait for the line to straighten"
                } else if self.dry_fly() && self.wet > 0.35 {
                    "Fly still wet - keep casting to dry it"
                } else if self.rod == RodKind::Fly {
                    "Pull back for more line     Release to shoot"
                } else {
                    "Pull back again     Release to lay it down"
                }.into();
            }
            _ if self.notice_t > 0.0 => {
                hud.title = self.notice.into();
                hud.warning = self.state == State::Broken;
                hud.opacity = (self.notice_t * 3.0).min(1.0);
            }
            State::Windup if self.rod.casts_line() => {
                let e = self.aerial.e;
                hud.title = if e < 0.88 { "BACK CAST" } else if e < 1.45 { "CAST NOW" } else { "LINE FALLING" }.into();
                hud.power = Some((e / 1.45).min(1.0));
                hud.line = self.aerial.carry;
                hud.detail = if self.aerial.room < 0.99 {
                    "No room behind for a full back cast".into()
                } else {
                    "Push the mouse forward, or release".into()
                };
            }
            State::Flying if self.rod == RodKind::Fly && !self.aerial.signalled => {
                hud.title = "CASTING".into();
                if self.hints {
                    hud.detail = format!("{}   Again for a longer cast", key("fish_cast"));
                }
            }
            State::Windup => {
                hud.title = format!("CAST   {:.0}%", self.power * 100.0);
                hud.power = Some(self.power);
                hud.detail = "Release to cast".into();
            }
            State::Flick | State::Flying => hud.title = "CASTING".into(),
            State::Idle => {
                hud.title = self.rod.setup(self.tackle).into();
                if self.hints {
                    hud.detail = format!(
                        "{}   {}     {}   Tackle",
                        key("fish_cast"),
                        if self.rod.casts_line() { "Hold and whip the mouse" } else { "Hold to cast" },
                        key("fish_cycle")
                    );
                    if self.card_t > 0.0 {
                        hud.notes = self.rod.card(self.tackle).into();
                    }
                }
            }
            State::Floating => {
                if self.bite.as_ref().is_some_and(Bite::approaching) {
                    hud.title = if self.rod.casts_line() { "A fish is looking at the fly" } else { "A fish is following" }.into();
                } else if self.bite.as_ref().is_some_and(|b| b.phase == Phase::Nibble) {
                    hud.title = if self.rod.casts_line() { "WAIT FOR IT" } else { "NIBBLE" }.into();
                    if self.hints {
                        hud.detail = "Wait for a committed bite".into();
                    }
                } else if self.water.is_some_and(|w| w.depth < 0.25) {
                    hud.title = "TOO SHALLOW".into();
                } else if self.dry_fly() && self.wet > 0.6 {
                    hud.title = "THE FLY IS SOAKED".into();
                    if self.hints {
                        hud.detail = "False cast to dry it".into();
                    }
                } else if self.rod.casts_line() {
                    hud.title = if self.tackle == Tackle::SinkingLure {
                        format!("Fly depth   {:.1} m", self.lure_depth())
                    } else {
                        "Watching the fly".into()
                    };
                    if self.hints && self.t < 6.0 {
                        hud.detail = if !self.can_pick_up() {
                            format!("{}   Strip line in", key("fish_cast"))
                        } else {
                            format!("{}   Cast again     Lift the rod to twitch", key("fish_cast"))
                        };
                    }
                } else if self.tackle == Tackle::SinkingLure {
                    hud.title = format!("Lure depth   {:.1} m", self.lure_depth());
                    if self.hints && self.t < 4.0 {
                        hud.detail = format!(
                            "{}   Lift     {}   Let sink",
                            key("fish_cast"),
                            key("fish_retrieve")
                        );
                    }
                } else {
                    hud.title = "Watching the float".into();
                }
            }
            State::Retrieving if self.can_pick_up() => {
                hud.title = format!("{}   Pick up and cast again", key("fish_cast"));
            }
            State::Retrieving => hud.title = format!("{}   Hold to retrieve", key("fish_cast")),
            State::Stowed | State::Broken => return None,
        }
        Some(hud)
    }
}

impl App {
    fn fish_panel(&self) -> Inventory {
        let f = &self.fishing;
        let speared = self.spearfishing.catch();
        let catch = f.catch.filter(|_| f.state == State::Landing && f.t >= 0.8)
            .or(speared.map(|c| (c.fish.species, c.fish.kg)));
        Inventory {
            pointer: [self.cursor_position.0 as f32, self.cursor_position.1 as f32],
            catch: catch.map(|(i, kg)| fish(i, kg)),
            by_hand: speared.is_none(),
            card: f.rod.card(f.tackle),
            forced: speared.map_or(f.forced_catch, |c| c.forced),
            best: speared.map_or(f.new_best, |c| c.best),
            rod: f.rod.wire() as usize,
            lure: usize::from(f.tackle == Tackle::SinkingLure),
            record: catch.map_or(0.0, |(i, _)| f.best[i]),
            slots: f.sling().map(|word| {
                let (i, q) = unpack_fish(word)?;
                let [min, max] = SPECIES.get(i)?.kg;
                Some(fish(i, lerp(min, max, q)))
            }),
        }
    }

    pub(in crate::app) fn fishing_view(&self) -> Option<View> {
        match self.overlay {
            OverlayMode::FishInventory => Some(View::Inventory(self.fish_panel())),
            OverlayMode::None => self
                .fishing
                .hud(|cmd| self.bindings.display_for_fishing(cmd))
                .or_else(|| {
                    self.spearfishing.hud(self.fishing.hints(), |cmd| self.bindings.display_for_command(cmd))
                })
                .map(View::Hud),
            _ => None,
        }
    }

    pub(in crate::app) fn native_fish_inventory_event(
        &mut self,
        event: &winit::event::WindowEvent,
    ) -> bool {
        use winit::event::{ElementState, MouseButton, WindowEvent};
        if self.overlay != OverlayMode::FishInventory || self.video_confirmation.is_some() {
            return false;
        }
        match event {
            WindowEvent::CursorMoved { position, .. } => {
                self.cursor_position = (position.x, position.y);
                self.publish_transient_ui();
            }
            WindowEvent::CursorLeft { .. } => {
                self.cursor_position = (-1.0, -1.0);
                self.publish_transient_ui();
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } => {
                if !self.fish_inventory_valid() {
                    self.set_overlay(OverlayMode::None);
                    return true;
                }
                let Some(size) = self.window.as_ref().map(|w| w.inner_size()) else {
                    return true;
                };
                match self.fish_panel().hit(size.width, size.height) {
                    Some(Action::Close) => self.set_overlay(OverlayMode::None),
                    Some(Action::Drop(i)) => self.drop_carried_fish(i, self.fishing.sling()[i]),
                    Some(action @ (Action::Keep | Action::Release)) => {
                        self.fishing_catch_command(matches!(action, Action::Keep));
                        if (self.fishing.catch.is_none() || self.fishing.settle.is_some()) && self.spearfishing.catch().is_none() {
                            self.set_overlay(OverlayMode::None);
                        }
                    }
                    Some(Action::Rod(rod)) => {
                        self.fishing.set_tackle(RodKind::from_wire(rod as u8), self.fishing.tackle);
                        self.publish_transient_ui();
                    }
                    Some(Action::Lure(lure)) => {
                        let tackle = if lure == 1 { Tackle::SinkingLure } else { Tackle::Bobber };
                        self.fishing.set_tackle(self.fishing.rod, tackle);
                        self.publish_transient_ui();
                    }
                    None => {}
                }
            }
            WindowEvent::MouseInput { .. } | WindowEvent::MouseWheel { .. } => {}
            _ => return false,
        }
        true
    }
}
