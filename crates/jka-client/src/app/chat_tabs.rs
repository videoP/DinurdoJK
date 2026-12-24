//! Chat tabs (All / Team / Private) above the typing field, and replying to
//! the last private message.
//!
//! JKA has no private-message flag on the wire, so private lines come from
//! `streamer::is_private_message`. A tab filters the shown lines and also sets
//! who the message goes to, so a line typed under Team is never sent to all.
use crate::app::{App, ChatMode, ChatRecord, OverlayMode};
use crate::logging::strip_jka_colors;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::app) enum ChatTab {
    #[default]
    All,
    Team,
    Private,
}

impl ChatTab {
    const ORDER: [(Self, &'static str); 3] =
        [(Self::All, "All"), (Self::Team, "Team"), (Self::Private, "Private")];

    pub(in crate::app) fn shows(self, line: &ChatRecord) -> bool {
        match self {
            Self::All => true,
            Self::Team => line.team,
            Self::Private => line.private,
        }
    }
}

/// Who a private message came from. Slots are reused when players leave, so
/// the name is checked again before anything private is sent to the slot.
#[derive(Clone, Debug, PartialEq, Eq)]
struct PrivatePeer {
    client: u8,
    name: String,
}

#[derive(Default)]
pub(in crate::app) struct ChatTabs {
    pub(in crate::app) tab: ChatTab,
    /// Recipient the chat was opened with; All returns to it.
    opened_with: ChatMode,
    peer: Option<PrivatePeer>,
}

/// Sender name in a private line without a client slot: `[Name]: text`.
fn private_sender_name(plain: &str) -> Option<&str> {
    let (name, _) = plain.split_once("]: ")?;
    let name = name.strip_prefix('[').unwrap_or(name).trim();
    (!name.is_empty()).then_some(name)
}

impl App {
    fn plain_client_name(&self, client: u8) -> Option<String> {
        let name = self.game_session.as_ref()?.client_game.client_name(usize::from(client))?;
        let name = strip_jka_colors(&name).trim().to_owned();
        (!name.is_empty()).then_some(name)
    }

    /// Remember who sent a private message. `sender` is the slot from the
    /// server, when it reports one; our own echoes are ignored.
    pub(in crate::app) fn note_private_message(&mut self, sender: Option<i32>, text: &str) {
        let own = self.net.as_ref().map(|net| net.session().client_num());
        let client = match sender.and_then(|client| u8::try_from(client).ok()).filter(|&client| client < 32) {
            Some(client) => Some(client),
            None => {
                let plain = strip_jka_colors(text);
                private_sender_name(&plain).and_then(|name| {
                    let mut matches = (0..32u8).filter(|&client| self.plain_client_name(client).as_deref() == Some(name));
                    // Two players with one name: no safe recipient.
                    matches.next().filter(|_| matches.next().is_none())
                })
            }
        };
        let Some(client) = client.filter(|&client| Some(i32::from(client)) != own) else { return };
        if let Some(name) = self.plain_client_name(client) {
            self.chat_tabs.peer = Some(PrivatePeer { client, name });
        }
    }

    /// We messaged someone first: the Private tab can continue with them.
    pub(in crate::app) fn note_private_sent(&mut self, client: u8) {
        if self.private_peer().is_none() {
            self.chat_tabs.peer = self.plain_client_name(client).map(|name| PrivatePeer { client, name });
        }
    }

    pub(in crate::app) fn forget_private_peer(&mut self) {
        self.chat_tabs.peer = None;
    }

    /// Slot of the last private-message partner, if that player is still here.
    fn private_peer(&self) -> Option<u8> {
        let peer = self.chat_tabs.peer.as_ref()?;
        (self.plain_client_name(peer.client).as_deref() == Some(peer.name.as_str())).then_some(peer.client)
    }

    /// Name shown in the typing field while a private message is composed.
    pub(in crate::app) fn chat_tell_name(&self) -> String {
        match self.chat_mode {
            ChatMode::Direct(client) => self.plain_client_name(client).unwrap_or_default(),
            _ => String::new(),
        }
    }

    pub(in crate::app) fn reset_chat_tab(&mut self, mode: ChatMode) {
        self.chat_tabs.tab = ChatTab::All;
        self.chat_tabs.opened_with = mode;
    }

    /// `reply`: open a private message to whoever messaged us last.
    pub(in crate::app) fn reply_to_private_message(&mut self) {
        if self.chat_unavailable() {
            return;
        }
        if let Some(client) = self.private_peer() {
            self.begin_chat(ChatMode::Direct(client));
            self.chat_tabs.tab = ChatTab::Private;
            self.publish_ui();
            return;
        }
        let text = match &self.chat_tabs.peer {
            Some(peer) => format!("^3{} is no longer on the server.", peer.name),
            None => "^3No private message to reply to.".to_owned(),
        };
        self.push_console_line(text);
    }

    pub(in crate::app) fn select_chat_tab(&mut self, tab: ChatTab) {
        if self.overlay != OverlayMode::Chat || tab == self.chat_tabs.tab {
            return;
        }
        let mode = match tab {
            ChatTab::All => self.chat_tabs.opened_with,
            ChatTab::Team => ChatMode::Team,
            ChatTab::Private => match (self.chat_mode, self.private_peer()) {
                (mode @ ChatMode::Direct(_), _) => mode,
                (_, Some(client)) => ChatMode::Direct(client),
                (_, None) => return,
            },
        };
        self.chat_tabs.tab = tab;
        self.chat_mode = mode;
        self.publish_ui();
        self.egui_repaint_requested = true;
    }

    /// Private needs a recipient, or the message would go to someone else.
    fn chat_tab_available(&self, tab: ChatTab) -> bool {
        tab != ChatTab::Private || matches!(self.chat_mode, ChatMode::Direct(_)) || self.private_peer().is_some()
    }

    /// Ctrl+Tab, or Ctrl+Shift+Tab for the other way round.
    pub(in crate::app) fn cycle_chat_tab(&mut self, back: bool) {
        let count = ChatTab::ORDER.len();
        let mut at = ChatTab::ORDER.iter().position(|(tab, _)| *tab == self.chat_tabs.tab).unwrap_or(0);
        for _ in 1..count {
            at = (at + if back { count - 1 } else { 1 }) % count;
            let tab = ChatTab::ORDER[at].0;
            if self.chat_tab_available(tab) {
                self.select_chat_tab(tab);
                return;
            }
        }
    }

    /// Left edge, top edge and scale of the tab row, in egui points.
    fn chat_tab_geometry(&self, ctx: &egui::Context) -> Option<(egui::Pos2, f32)> {
        let size = self.window.as_ref()?.inner_size();
        let (w, h) = (size.width, size.height);
        if w <= 1 || h <= 1 {
            return None;
        }
        let ppp = ctx.pixels_per_point().max(0.01);
        let layout = self.hud_layout.chat;
        let open = self.chat_anim_ui(std::time::Instant::now()).open.max(0.01);
        let (at, s) = crate::ui::chat_tab_row(self.chat_settings.docked(), layout.extent, open, w, h);
        let [x, y] = crate::ui::chat_hud_point(at, layout, w, h);
        Some((egui::pos2(x / ppp, y / ppp), s * layout.scale.clamp(0.5, 2.0) / ppp))
    }

    pub(in crate::app) fn egui_chat_tabs(&mut self, ctx: &egui::Context) {
        if !self.chat_composer_actions_visible() {
            return;
        }
        let Some((pos, unit)) = self.chat_tab_geometry(ctx) else { return };
        let size = egui::vec2(70.0 * unit, 22.0 * unit);
        let mut picked = None;
        egui::Area::new("chat_tabs".into()).order(egui::Order::Foreground).fixed_pos(pos).show(ctx, |ui| {
            ui.spacing_mut().button_padding = egui::vec2(2.0 * unit, unit);
            ui.spacing_mut().interact_size = size;
            ui.spacing_mut().item_spacing.x = 4.0 * unit;
            ui.horizontal(|ui| {
                for (tab, label) in ChatTab::ORDER {
                    let available = self.chat_tab_available(tab);
                    let button = egui::Button::new(egui::RichText::new(label).size(12.5 * unit))
                        .selected(self.chat_tabs.tab == tab);
                    let response = ui.add_enabled_ui(available, |ui| ui.add_sized(size, button)).inner;
                    let response = match tab {
                        ChatTab::All => response.on_hover_text("Every message (Ctrl+Tab switches tabs)"),
                        ChatTab::Team => response.on_hover_text("Team messages; you write to your team"),
                        ChatTab::Private => response
                            .on_hover_text("Private messages; you write to the last player who messaged you")
                            .on_disabled_hover_text("No private conversation with a player on this server"),
                    };
                    if response.clicked() {
                        picked = Some(tab);
                    }
                }
            });
        });
        if let Some(tab) = picked {
            self.select_chat_tab(tab);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::private_sender_name;

    #[test]
    fn private_line_without_a_slot_names_its_sender() {
        assert_eq!(private_sender_name("[Luke]: meet me at duel3"), Some("Luke"));
        assert_eq!(private_sender_name("[[JKA]Luke]: hi ]: there"), Some("[JKA]Luke"));
        assert_eq!(private_sender_name("Luke: hello"), None);
        assert_eq!(private_sender_name("[]: hello"), None);
    }
}
