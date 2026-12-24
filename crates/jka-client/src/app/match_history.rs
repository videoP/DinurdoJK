//! Saved match history (`cl_matchHistory`): one JSON line per finished or left
//! match in `DinurdoJK/match_history.jsonl`, shown on the History page.
//!
//! Numbers come from `match_stats`, so they are what this client measured. Only
//! live server play with at least one kill or death outside warmup is saved.
use crate::app::App;
use serde::{Deserialize, Serialize};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

const TEAM_RED: i32 = 1;
const TEAM_BLUE: i32 = 2;
const TEAM_SPECTATOR: i32 = 3;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(in crate::app) struct Matchup {
    pub name: String,
    pub kills: u32,
    pub deaths: u32,
}

/// Unknown and missing fields are fine, so the file outlives format changes.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(in crate::app) struct MatchRecord {
    pub ended_unix_ms: u64,
    pub duration_secs: u32,
    /// Colour codes intact.
    pub server: String,
    pub address: String,
    pub map: String,
    pub mode: String,
    pub player: String,
    /// The match reached its end screen while we were in it.
    pub finished: bool,
    pub score: i32,
    /// 1 = top score; only when finished.
    pub place: Option<u32>,
    pub players: u32,
    pub team: i32,
    /// Red, blue; only for finished team games.
    pub team_scores: Option<[i32; 2]>,
    pub kills: u32,
    pub deaths: u32,
    pub suicides: u32,
    pub best_streak: u32,
    pub saber_kills: u32,
    pub aerial_kills: u32,
    pub hits: u32,
    pub damage_taken: u32,
    pub accuracy: Option<i32>,
    pub matchups: Vec<Matchup>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum Outcome {
    Won,
    Lost,
    Draw,
    Place(u32),
    Left,
}

impl MatchRecord {
    pub fn outcome(&self) -> Outcome {
        if !self.finished {
            return Outcome::Left;
        }
        if let Some([red, blue]) = self.team_scores {
            let (own, other) = match self.team {
                TEAM_RED => (red, blue),
                TEAM_BLUE => (blue, red),
                _ => return Outcome::Left,
            };
            return match own.cmp(&other) {
                std::cmp::Ordering::Greater => Outcome::Won,
                std::cmp::Ordering::Less => Outcome::Lost,
                std::cmp::Ordering::Equal => Outcome::Draw,
            };
        }
        match (self.place, self.players) {
            (Some(1), 2) => Outcome::Won,
            (Some(2), 2) => Outcome::Lost,
            (Some(place), _) => Outcome::Place(place),
            (None, _) => Outcome::Left,
        }
    }

    pub fn search_text(&self) -> String {
        let mut text = format!("{} {} {} {}", self.map, self.mode,
            crate::logging::strip_jka_colors(&self.server), self.address);
        for matchup in &self.matchups {
            text.push(' ');
            text.push_str(&crate::logging::strip_jka_colors(&matchup.name));
        }
        text.to_lowercase()
    }
}

pub(in crate::app) fn history_path(base: &Path) -> PathBuf {
    jka_assets::pk3::dinurdojk_directory(base).join("match_history.jsonl")
}

fn append(path: &Path, record: &MatchRecord) -> std::io::Result<()> {
    let mut line = serde_json::to_vec(record)?;
    line.push(b'\n');
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::OpenOptions::new().create(true).append(true).open(path)?.write_all(&line)
}

fn parse(text: &str) -> Vec<MatchRecord> {
    // A line cut short by a crash must not hide the others.
    let mut records: Vec<MatchRecord> = text.lines()
        .filter_map(|line| serde_json::from_str(line).ok())
        .collect();
    records.sort_by_key(|record| std::cmp::Reverse(record.ended_unix_ms));
    records
}

/// Newest first. Runs on the catalog worker.
pub(in crate::app) fn read_history(base: &Path) -> Result<Vec<MatchRecord>, String> {
    let path = history_path(base);
    match std::fs::read(&path) {
        Ok(bytes) => Ok(parse(&String::from_utf8_lossy(&bytes))),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(format!("{}: {error}", path.display())),
    }
}

/// History page state.
#[derive(Default)]
pub(in crate::app) struct MatchHistoryPage {
    /// The History page shows matches instead of chat logs.
    pub open: bool,
    /// Entries match the file, or a scan is on its way.
    pub loaded: bool,
    pub pending: bool,
    pub records: Vec<MatchRecord>,
    /// Lower-case text of each record for the search box.
    pub search_texts: Vec<String>,
    pub error: Option<String>,
    pub search: String,
    /// Index into `records`.
    pub selected: Option<usize>,
}

impl App {
    /// The current match is over for us (new map, restart, disconnect or quit):
    /// save it and start counting from zero.
    pub(in crate::app) fn archive_match(&mut self) {
        let record = self.match_record();
        self.reset_match_stats();
        let Some(record) = record else { return };
        self.match_history.loaded = false;
        let path = history_path(&self.base);
        let job = move || {
            if let Err(error) = append(&path, &record) {
                eprintln!("Could not save match history to {}: {error}", path.display());
            }
        };
        if let Err(error) = self.background_jobs.io(job) {
            self.push_console_line(format!("^1Could not save match history: {error}"));
        }
    }

    fn match_record(&self) -> Option<MatchRecord> {
        if !self.match_history_enabled {
            return None;
        }
        let session = self.game_session.as_ref().filter(|session| session.live && !session.local)?;
        let net = self.net.as_ref()?;
        let play = self.match_stats.play();
        if !play.counted {
            return None;
        }
        let stats = self.match_stats_ui();
        let me = net.session().client_num();
        let game_type = session.client_game.gametype();
        let mut record = MatchRecord {
            ended_unix_ms: crate::chat_log::unix_ms_now(),
            duration_secs: play.seconds,
            server: self.current_server_hostname().unwrap_or_else(|| net.server_name.clone()),
            address: net.session().server().to_string(),
            map: session.map_name.clone().unwrap_or_default(),
            mode: crate::vote::GAME_TYPES.iter().find(|(number, _)| i32::from(*number) == game_type)
                .map_or("Game", |(_, label)| label).to_owned(),
            player: self.network.name.clone(),
            score: play.score,
            team: play.team,
            kills: stats.kills,
            deaths: stats.deaths,
            suicides: stats.suicides,
            best_streak: stats.best_streak,
            saber_kills: stats.saber_kills,
            aerial_kills: stats.aerial_kills,
            hits: stats.hits,
            damage_taken: stats.damage_taken,
            matchups: stats.matchups.iter().filter(|matchup| matchup.kills > 0 || matchup.deaths > 0)
                .map(|matchup| Matchup {
                    name: matchup.name.clone(),
                    kills: u32::from(matchup.kills),
                    deaths: u32::from(matchup.deaths),
                }).collect(),
            ..Default::default()
        };
        // The server sends everyone the final `scores` with the end screen; an
        // older board says nothing about how the match ended.
        let board = self.scoreboard.as_ref().filter(|_| play.finished);
        if let Some((board, own)) = board.and_then(|board| {
            board.entries.iter().find(|entry| entry.client == me).map(|own| (board, own))
        }) {
            let players = || board.entries.iter().filter(|entry| entry.team != TEAM_SPECTATOR);
            record.finished = true;
            record.score = own.score;
            record.accuracy = (own.accuracy > 0).then_some(own.accuracy);
            record.players = players().count() as u32;
            record.place = Some(1 + players().filter(|entry| entry.score > own.score).count() as u32);
            record.team_scores = board.team_game.then_some(board.team_scores);
        }
        Some(record)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_damaged_line_does_not_hide_the_rest() {
        let old = MatchRecord { ended_unix_ms: 1, map: "mp/ffa3".into(), ..Default::default() };
        let new = MatchRecord { ended_unix_ms: 2, map: "mp/duel1".into(), ..Default::default() };
        let text = format!("{}\n{{\"ended_unix\n{}\n{{\"map\":\"later\",\"future_field\":1}}\n",
            serde_json::to_string(&old).unwrap(), serde_json::to_string(&new).unwrap());
        let records = parse(&text);
        assert_eq!(records.len(), 3);
        assert_eq!(records[0], new);
        assert_eq!(records[1], old);
    }

    #[test]
    fn outcome_comes_from_teams_then_place() {
        let mut record = MatchRecord { finished: true, team: TEAM_BLUE, team_scores: Some([5, 3]), ..Default::default() };
        assert_eq!(record.outcome(), Outcome::Lost);
        record.team = TEAM_RED;
        assert_eq!(record.outcome(), Outcome::Won);
        record.team_scores = None;
        (record.place, record.players) = (Some(2), 2);
        assert_eq!(record.outcome(), Outcome::Lost);
        record.players = 9;
        assert_eq!(record.outcome(), Outcome::Place(2));
        record.finished = false;
        assert_eq!(record.outcome(), Outcome::Left);
    }
}
