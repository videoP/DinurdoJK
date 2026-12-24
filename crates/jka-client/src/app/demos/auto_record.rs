//! TaystJK `cg_autoRecordDemo`: one demo per map, and a new one for each round
//! that a `map_restart` starts (not in FFA). Two differences from TaystJK: a
//! recording started with /record is never stopped or renamed, and a map joined
//! during warmup starts recording when the warmup ends instead of not at all.
use super::recording::demo_recording_timestamp;
use crate::app::{App, SessionPhase};

pub(in crate::app) struct AutoDemo {
    pub(in crate::app) enabled: bool,
    /// A new map or round has no automatic recording yet.
    pending: bool,
}

impl AutoDemo {
    pub(in crate::app) fn new(enabled: bool) -> Self {
        Self { enabled, pending: false }
    }
}

/// TaystJK `gametypeStringShort`.
fn game_type_short(game_type: i32) -> &'static str {
    const NAMES: [&str; 10] = ["FFA", "HOLO", "JM", "1v1", "2v1", "SP", "TDM", "SAGA", "CTF", "CTY"];
    usize::try_from(game_type).ok().and_then(|index| NAMES.get(index).copied()).unwrap_or("GAME")
}

/// `time_gametype_map_player`, without the characters TaystJK strips. The dot
/// and anything outside ASCII go too: this is only a file name.
fn demo_name(time: &str, game_type: i32, map: &str, player: &str) -> String {
    let map = map.rsplit('/').next().unwrap_or(map);
    let player = crate::logging::strip_jka_colors(player);
    format!("{time}_{}_{map}_{player}", game_type_short(game_type))
        .chars()
        .filter(|ch| ch.is_ascii_graphic() && !";:?*<>|\"\\/.'`$%".contains(*ch))
        .take(120)
        .collect()
}

impl App {
    /// `CS_WARMUP`: 0 while a round is played, above 0 during the countdown and
    /// negative while waiting for players.
    pub(in crate::app) fn match_warmup(&self) -> i32 {
        self.game_session
            .as_ref()
            .and_then(|session| session.client_game.configstring(crate::cgame::CS_WARMUP))
            .and_then(|value| std::str::from_utf8(value).ok())
            .and_then(|value| value.trim().parse().ok())
            .unwrap_or(0)
    }

    pub(in crate::app) fn set_auto_demo(&mut self, enabled: bool) {
        if self.auto_demo.enabled == enabled {
            return;
        }
        self.auto_demo.enabled = enabled;
        self.auto_demo.pending = enabled;
        if !enabled {
            self.stop_auto_demo();
        }
    }

    fn stop_auto_demo(&mut self) {
        if self.demo_recording.as_ref().is_some_and(|recording| recording.auto) {
            self.stop_demo_recording();
        }
    }

    /// A gamestate arrived: the old map's demo is complete.
    pub(in crate::app) fn auto_demo_new_map(&mut self) {
        self.stop_auto_demo();
        self.auto_demo.pending = true;
    }

    pub(in crate::app) fn auto_demo_map_restart(&mut self) {
        let rounds = self.game_session.as_ref().is_some_and(|session| session.client_game.gametype() > 1);
        if rounds || self.demo_recording.is_none() {
            self.auto_demo.pending = true;
        }
    }

    pub(in crate::app) fn tick_auto_demo(&mut self) {
        use jka_protocol::session::ConnectionState;
        if !self.auto_demo.enabled || !self.auto_demo.pending {
            return;
        }
        let playing = self.game_session.as_ref()
            .is_some_and(|session| session.live && !session.local && session.phase == SessionPhase::Playing)
            && self.net.as_ref().is_some_and(|net| net.session().state() == ConnectionState::Active);
        if !playing || self.match_warmup() > 0 {
            return;
        }
        self.auto_demo.pending = false;
        if self.demo_recording.as_ref().is_some_and(|recording| !recording.auto) {
            return;
        }
        self.stop_auto_demo();
        let Some(session) = self.game_session.as_ref() else { return };
        let name = demo_name(
            &demo_recording_timestamp(),
            session.client_game.gametype(),
            session.map_name.as_deref().unwrap_or("map"),
            &self.network.name,
        );
        self.start_demo_recording(Some(&name));
        if let Some(recording) = self.demo_recording.as_mut() {
            recording.auto = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::demo_name;

    #[test]
    fn name_follows_taystjk_and_is_a_safe_file_name() {
        assert_eq!(demo_name("2026-12-23_10-00-00", 3, "mp/duel1", "^1Kyle"), "2026-12-23_10-00-00_1v1_duel1_Kyle");
        assert_eq!(demo_name("t", 99, "mp/ffa3", "a/b\\c:d e.dm_26"), "t_GAME_ffa3_abcdedm_26");
    }
}
