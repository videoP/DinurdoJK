//! Native in-game Vote menu: the running vote and every call-a-vote form.
use super::{Id, Rows, Value};
use crate::app::egui_menu::TOP_VOTE;
use crate::app::{App, OverlayMode};
use crate::ui::kit::Tone;
use std::hash::{Hash, Hasher};

/// Map suggestions shown under the Map field.
const MAP_SUGGESTIONS: usize = 8;
const SUGGESTIONS_PER_ROW: usize = 4;

/// Text and numbers of the "call a vote" forms.
pub(in crate::app) struct VoteMenuState {
    map: String,
    poll: String,
    /// Time, frag and capture limits.
    limits: [u32; 3],
}

impl Default for VoteMenuState {
    fn default() -> Self {
        Self { map: String::new(), poll: String::new(), limits: [20, 20, 8] }
    }
}

/// (label, server limit name, unit).
const LIMITS: [(&str, &str, &str); 3] = [
    ("Time limit", "timelimit", "minutes"),
    ("Frag limit", "fraglimit", "frags"),
    ("Capture limit", "capturelimit", "captures"),
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::app) enum VoteId {
    Yes,
    No,
    Restart,
    NextMap,
    Warmup,
    Pause,
    ScoreRestart,
    Map,
    /// Index into the current map suggestions.
    MapPick(usize),
    Gametype,
    /// Index into `LIMITS`.
    Limit(usize),
    Kick(usize),
    ForceSpec(usize),
    Poll,
}

impl From<VoteId> for Id {
    fn from(id: VoteId) -> Self {
        Id::Vote(id)
    }
}

impl App {
    /// The in-game menu shows the Vote page.
    pub(in crate::app) fn native_vote_visible(&self) -> bool {
        !self.front_end
            && self.egui_display_overlay() == OverlayMode::Game
            && self.menu_selected == TOP_VOTE
            && self.native_menu_bar_visible()
    }

    fn vote_japro(&self) -> bool {
        self.connected_server_mod() == crate::net::mod_support::ServerMod::Japro
    }

    fn vote_players(&self) -> Vec<(usize, String)> {
        self.game_session.as_ref().map(|session| {
            (0..64).filter_map(|client| {
                session.client_game.client_name(client).filter(|name| !name.is_empty()).map(|name| (client, name))
            }).collect()
        }).unwrap_or_default()
    }

    /// Known maps containing what is typed in the Map field.
    fn vote_map_matches(&self) -> Vec<String> {
        let typed = self.settings_text_buffer(Id::Vote(VoteId::Map)).unwrap_or(self.vote_menu.map.as_str());
        let needle = typed.trim().to_ascii_lowercase();
        if needle.is_empty() {
            return Vec::new();
        }
        self.solo_maps.iter()
            .filter(|map| {
                let name = map.map_name.to_ascii_lowercase();
                name.contains(&needle) && name != needle
            })
            .take(MAP_SUGGESTIONS)
            .map(|map| map.map_name.clone())
            .collect()
    }

    pub(super) fn vote_rows(&self, rows: &mut Rows) -> (String, String) {
        let title = "Vote".to_owned();
        let summary = "Vote on the running vote or call a new one.".to_owned();
        if !self.live_connected() {
            rows.note("Voting is only available while connected to a server.", Tone::Warning);
            return (title, summary);
        }
        let japro = self.vote_japro();
        let gametype = self.game_session.as_ref().map_or(0, |session| session.client_game.gametype());

        rows.section("Current vote");
        match self.game_session.as_ref().and_then(|session| session.vote_ui.as_ref()) {
            Some(vote) => {
                let label = match vote.param.as_deref().filter(|param| !param.is_empty()) {
                    Some(param) => format!("{}: {param}", vote.label),
                    None => vote.label.clone(),
                };
                rows.status(Id::None, &label, "The vote the server is running now.",
                    &format!("{} s left  \u{b7}  Yes {}  \u{b7}  No {}", vote.seconds_left, vote.yes, vote.no), Tone::Text);
                rows.buttons("", &[(VoteId::Yes.into(), "Vote yes", true), (VoteId::No.into(), "Vote no", false)]);
            }
            None => rows.note("No vote is running.", Tone::Faint),
        }

        rows.section("Call a vote");
        rows.note("Servers decide which votes they allow; a refused vote is explained in the console.", Tone::Faint);
        rows.action(VoteId::Restart, "Restart map", "Vote to restart the current map.", "Call vote", false, true);
        rows.action(VoteId::NextMap, "Next map", "Vote to move on to the next map in the rotation.", "Call vote", false, true);
        rows.action(VoteId::Warmup, "Warmup", "Vote to hold a warmup period before the next round.", "Call vote", false, true);
        if japro {
            rows.action(VoteId::Pause, "Pause", "jaPRO: vote to pause the game.", "Call vote", false, true);
            rows.action(VoteId::ScoreRestart, "Restart scores", "jaPRO: vote to reset every player's score.",
                "Call vote", false, true);
        }

        rows.section("Map");
        rows.text(VoteId::Map, "Map", "Type a map name, or pick one from the maps this client knows.", "",
            &self.vote_menu.map, "mp/ffa3", Some("Call vote"), false);
        let matches = self.vote_map_matches();
        for (row, chunk) in matches.chunks(SUGGESTIONS_PER_ROW).enumerate() {
            let buttons: Vec<(Id, &str, bool)> = chunk.iter().enumerate()
                .map(|(k, name)| (VoteId::MapPick(row * SUGGESTIONS_PER_ROW + k).into(), name.as_str(), false))
                .collect();
            rows.buttons("", &buttons);
        }

        rows.section("Game type");
        let labels: Vec<&str> = crate::vote::GAME_TYPES.iter().map(|(_, label)| *label).collect();
        let current = crate::vote::GAME_TYPES.iter().position(|(number, _)| i32::from(*number) == gametype)
            .unwrap_or(usize::MAX);
        rows.dropdown(VoteId::Gametype, "Game type", "Vote to switch the server to another game type (the map restarts).",
            "", &labels, current);

        rows.section("Limits");
        let capture = matches!(gametype, 8 | 9);
        for (slot, (label, _, unit)) in LIMITS.iter().enumerate() {
            // Frag limits apply outside capture-the-flag, capture limits inside it.
            if slot != 0 && (slot == 2) != capture {
                continue;
            }
            rows.text(VoteId::Limit(slot), label, &format!("Vote to change the {unit} limit. 0 means no limit."), "",
                &self.vote_menu.limits[slot].to_string(), "0", Some("Call vote"), false);
        }

        rows.section("Players");
        let players = self.vote_players();
        if players.is_empty() {
            rows.note("No players are listed yet.", Tone::Faint);
        }
        let own = self.game_session.as_ref()
            .and_then(|session| session.current_snapshot.as_ref())
            .and_then(|snapshot| snapshot.player_state.field_i32("clientNum"))
            .and_then(|client| usize::try_from(client).ok());
        for (client, name) in &players {
            let other = Some(*client) != own;
            let mut buttons: Vec<(Id, &str, bool, bool)> = vec![(VoteId::Kick(*client).into(), "Kick", false, other)];
            if japro {
                buttons.push((VoteId::ForceSpec(*client).into(), "Force spectate", false, other));
            }
            rows.actions(name, &format!("Client {client}. Vote to remove this player from the game or the server."),
                &buttons);
        }

        if japro {
            rows.section("Poll");
            rows.text(VoteId::Poll, "Question", "jaPRO: ask everyone a yes/no question.", "", &self.vote_menu.poll,
                "Question", Some("Call poll"), false);
        }
        (title, summary)
    }

    pub(super) fn apply_vote_setting(&mut self, id: VoteId, value: Value) {
        let command = match (id, value) {
            (VoteId::Yes, Value::Press) => Some("vote yes".to_owned()),
            (VoteId::No, Value::Press) => Some("vote no".to_owned()),
            (VoteId::Restart, Value::Press) => Some("callvote map_restart".to_owned()),
            (VoteId::NextMap, Value::Press) => Some("callvote nextmap".to_owned()),
            (VoteId::Warmup, Value::Press) => Some("callvote g_doWarmup 1".to_owned()),
            (VoteId::Pause, Value::Press) => Some("callvote pause".to_owned()),
            (VoteId::ScoreRestart, Value::Press) => Some("callvote score_restart".to_owned()),
            (VoteId::MapPick(k), Value::Press) => {
                if let Some(name) = self.vote_map_matches().get(k).cloned() {
                    self.settings_text_done(Id::Vote(VoteId::Map));
                    self.vote_menu.map = name;
                }
                None
            }
            (VoteId::Gametype, Value::Index(k)) => crate::vote::GAME_TYPES.get(k)
                .map(|&(number, _)| crate::vote::gametype_vote(number)),
            (VoteId::Kick(client), Value::Press) => Some(crate::vote::clientkick_vote(client)),
            (VoteId::ForceSpec(client), Value::Press) => Some(crate::vote::forcespec_vote(client)),
            _ => None,
        };
        if let Some(command) = command {
            self.forward_command_to_server(&command);
        }
        self.publish_ui();
    }

    pub(super) fn apply_vote_text(&mut self, id: VoteId, text: &str) {
        let command = match id {
            VoteId::Map => {
                self.vote_menu.map = text.to_owned();
                crate::vote::map_vote(text)
            }
            VoteId::Limit(slot) if slot < LIMITS.len() => {
                let Ok(value) = text.trim().parse::<u32>() else {
                    self.console_status = format!("{}: enter a whole number", LIMITS[slot].0);
                    self.publish_ui();
                    return;
                };
                let value = value.min(999);
                self.vote_menu.limits[slot] = value;
                Some(crate::vote::limit_vote(LIMITS[slot].1, value))
            }
            VoteId::Poll => {
                self.vote_menu.poll = text.to_owned();
                crate::vote::poll_vote(text)
            }
            _ => None,
        };
        if let Some(command) = command {
            self.forward_command_to_server(&command);
        }
        self.publish_ui();
    }

    /// Republish when the vote, roster or map catalogue behind the page changes.
    pub(super) fn tick_vote_page(&mut self) -> bool {
        if self.solo_maps.is_empty() {
            self.ensure_solo_map_catalog();
        }
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        (self.live_connected(), self.vote_japro(), self.solo_maps.len()).hash(&mut hasher);
        if let Some(session) = &self.game_session {
            session.client_game.gametype().hash(&mut hasher);
            if let Some(vote) = &session.vote_ui {
                (&vote.label, &vote.param, vote.seconds_left, vote.yes, vote.no).hash(&mut hasher);
            }
        }
        self.vote_players().hash(&mut hasher);
        let signature = hasher.finish();
        let changed = signature != self.settings_page.vote_signature;
        self.settings_page.vote_signature = signature;
        changed
    }
}
