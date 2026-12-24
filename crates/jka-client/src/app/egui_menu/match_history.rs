//! History page, Matches tab: the saved matches (`app::match_history`).
use crate::app::egui_menu::{chat_log_duration_label, jka_colored_text, refresh_icon, theme, App};
use crate::app::match_history::{MatchHistoryPage, MatchRecord, Outcome};
use crate::app::ui_catalog;

const ROW_H: f32 = 44.0;

fn when(unix_ms: u64) -> String {
    i64::try_from(unix_ms).ok()
        .and_then(chrono::DateTime::from_timestamp_millis)
        .map(|at| at.with_timezone(&chrono::Local).format("%Y-%m-%d %H:%M").to_string())
        .unwrap_or_default()
}

fn outcome(record: &MatchRecord) -> (String, egui::Color32) {
    match record.outcome() {
        Outcome::Won => ("WON".to_owned(), theme::ACCENT()),
        Outcome::Lost => ("LOST".to_owned(), theme::DANGER()),
        Outcome::Draw => ("DRAW".to_owned(), theme::TEXT_DIM()),
        Outcome::Place(1) => (format!("1ST OF {}", record.players), theme::ACCENT()),
        Outcome::Place(place) => (format!("#{place} OF {}", record.players), theme::TEXT_DIM()),
        Outcome::Left => ("LEFT EARLY".to_owned(), theme::TEXT_FAINT()),
    }
}

/// Kills per death; a clean sheet counts as one death.
fn ratio(kills: u32, deaths: u32) -> String {
    format!("{:.2}", f64::from(kills) / f64::from(deaths.max(1)))
}

impl App {
    /// Switches the History page between its two lists.
    pub(in crate::app::egui_menu) fn egui_history_tabs(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            for (label, matches) in [("Chat logs", false), ("Matches", true)] {
                if theme::chip(ui, label, self.match_history.open == matches).clicked() {
                    self.match_history.open = matches;
                    self.egui_repaint_requested = true;
                }
            }
        });
        ui.add_space(8.0);
    }

    pub(in crate::app::egui_menu) fn egui_match_history_page(&mut self, ui: &mut egui::Ui) {
        if !self.match_history.loaded {
            self.match_history.loaded = true;
            self.match_history.pending = true;
            self.ui_catalog.request(&self.base, self.game.as_deref(), ui_catalog::CatalogRequest::MatchHistory);
        }
        let mut page = std::mem::take(&mut self.match_history);
        let query = page.search.to_lowercase();
        let terms: Vec<&str> = query.split_whitespace().collect();
        let shown: Vec<usize> = page.search_texts.iter().enumerate()
            .filter(|(_, text)| terms.iter().all(|term| text.contains(term)))
            .map(|(index, _)| index)
            .collect();
        if page.selected.is_none_or(|selected| !shown.contains(&selected)) {
            page.selected = shown.first().copied();
        }

        let height = ui.available_height().max(360.0);
        let total = ui.available_width().max(1.0);
        let gap = 10.0;
        let list_w = (total * 0.36).clamp(320.0, 480.0).min(total * 0.5);
        let mut refresh = false;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            ui.allocate_ui_with_layout(egui::vec2(list_w, height), egui::Layout::top_down(egui::Align::Min), |ui| {
                Self::browser_rail_frame(egui::Margin::symmetric(10, 10)).show(ui, |ui| {
                    ui.set_min_size(egui::vec2((list_w - 20.0).max(1.0), (height - 20.0).max(1.0)));
                    refresh = match_list(ui, &mut page, &shown);
                });
            });
            let detail_w = (total - list_w - gap).max(1.0);
            ui.allocate_ui_with_layout(egui::vec2(detail_w, height), egui::Layout::top_down(egui::Align::Min), |ui| {
                egui::Frame::new()
                    .fill(theme::PANEL_FILL())
                    .stroke(egui::Stroke::new(1.0_f32, theme::LINE()))
                    .inner_margin(egui::Margin::symmetric(14, 12))
                    .show(ui, |ui| {
                        ui.set_min_size(egui::vec2((detail_w - 28.0).max(1.0), (height - 24.0).max(1.0)));
                        match page.selected.and_then(|index| page.records.get(index)) {
                            Some(record) => match_detail(ui, record),
                            None => empty_note(ui, &page, self.match_history_enabled),
                        }
                    });
            });
        });
        if refresh {
            page.loaded = false;
            self.egui_repaint_requested = true;
        }
        self.match_history = page;
    }
}

fn empty_note(ui: &mut egui::Ui, page: &MatchHistoryPage, enabled: bool) {
    let text = if let Some(error) = &page.error {
        theme::banner(ui, &format!("Could not read the match history: {error}"), theme::WARNING());
        return;
    } else if page.pending {
        "Loading matches..."
    } else if !page.records.is_empty() {
        "No match fits this search."
    } else if enabled {
        "No matches yet. A match on a server is saved here when it ends or you leave, if you had a kill or a death."
    } else {
        "Match history is off. Turn it on under Settings, Game, Spectating & demos."
    };
    ui.add(egui::Label::new(theme::plain(text, 12.0, theme::TEXT_FAINT())).wrap());
}

/// Returns true when the refresh button was pressed.
fn match_list(ui: &mut egui::Ui, page: &mut MatchHistoryPage, shown: &[usize]) -> bool {
    let mut refresh = false;
    let (kills, deaths) = shown.iter().filter_map(|&index| page.records.get(index))
        .fold((0u32, 0u32), |(kills, deaths), record| (kills + record.kills, deaths + record.deaths));
    ui.horizontal(|ui| {
        theme::label(ui, theme::plain(
            &format!("{} matches  ·  {kills} kills  ·  {deaths} deaths  ·  {} K/D", shown.len(), ratio(kills, deaths)),
            11.0, theme::TEXT_DIM()));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            refresh = refresh_icon(ui, "Read the match history again");
        });
    });
    ui.add_sized([ui.available_width(), 26.0],
        egui::TextEdit::singleline(&mut page.search).hint_text("Search map, mode, server or opponent..."));
    ui.separator();
    let list_h = ui.available_height().max(1.0);
    egui::ScrollArea::vertical().id_salt("match_history_list").auto_shrink([false, false]).max_height(list_h)
        .show_rows(ui, ROW_H, shown.len(), |ui, rows| {
            for index in rows.filter_map(|row| shown.get(row).copied()) {
                let Some(record) = page.records.get(index) else { continue };
                let selected = page.selected == Some(index);
                let (rect, response) = ui.allocate_exact_size(egui::vec2(ui.available_width(), ROW_H), egui::Sense::click());
                let painter = ui.painter().with_clip_rect(rect);
                if selected {
                    painter.rect_filled(rect, egui::CornerRadius::ZERO, theme::CONTROL_SELECTED());
                    painter.rect_filled(egui::Rect::from_min_size(rect.left_top(), egui::vec2(2.0, rect.height())),
                        egui::CornerRadius::ZERO, theme::ACCENT());
                } else if response.hovered() {
                    painter.rect_filled(rect, egui::CornerRadius::ZERO, theme::CONTROL());
                }
                let inset = rect.shrink2(egui::vec2(8.0, 5.0));
                let (result, color) = outcome(record);
                let text = |x: f32, y: f32, align, value: &str, size: f32, color| {
                    painter.text(egui::pos2(x, inset.top() + y), align, value, egui::FontId::proportional(size), color);
                };
                text(inset.left(), 0.0, egui::Align2::LEFT_TOP, &format!("{}  ·  {}", record.map, record.mode), 12.5,
                    if selected { theme::TEXT() } else { theme::TEXT_DIM() });
                text(inset.right(), 0.0, egui::Align2::RIGHT_TOP, &result, 11.0, color);
                text(inset.left(), 18.0, egui::Align2::LEFT_TOP, &when(record.ended_unix_ms), 10.5, theme::TEXT_FAINT());
                text(inset.right(), 18.0, egui::Align2::RIGHT_TOP, &format!("{} / {}", record.kills, record.deaths), 11.0,
                    theme::TEXT_DIM());
                if response.on_hover_text("Kills / deaths").clicked() {
                    page.selected = Some(index);
                }
            }
        });
    refresh
}

fn match_detail(ui: &mut egui::Ui, record: &MatchRecord) {
    let (result, color) = outcome(record);
    ui.horizontal(|ui| {
        theme::label(ui, theme::plain(&record.map, 17.0, theme::TEXT()));
        theme::label(ui, theme::plain(&result, 13.0, color));
    });
    theme::label(ui, theme::plain(
        &format!("{}  ·  {}  ·  {}", record.mode, when(record.ended_unix_ms),
            chat_log_duration_label(0, u64::from(record.duration_secs) * 1000)),
        11.0, theme::TEXT_DIM()));
    ui.add(egui::Label::new(jka_colored_text(&record.server, 12.0, theme::TEXT())).wrap());
    theme::label(ui, theme::plain(&record.address, 10.5, theme::TEXT_FAINT()));
    ui.add_space(8.0);

    let mut stats: Vec<(&str, String)> = vec![
        ("Score", record.score.to_string()),
        ("Kills", record.kills.to_string()),
        ("Deaths", record.deaths.to_string()),
        ("K/D", ratio(record.kills, record.deaths)),
        ("Best streak", record.best_streak.to_string()),
        ("Suicides", record.suicides.to_string()),
        ("Saber kills", record.saber_kills.to_string()),
        ("Airborne kills", record.aerial_kills.to_string()),
        ("Hits landed", record.hits.to_string()),
        ("Damage taken", record.damage_taken.to_string()),
    ];
    if let Some(accuracy) = record.accuracy {
        stats.push(("Accuracy", format!("{accuracy}%")));
    }
    if let Some([red, blue]) = record.team_scores {
        stats.push(("Red / blue", format!("{red} / {blue}")));
    }
    theme::section(ui, "YOUR MATCH", "");
    egui::Grid::new("match_history_stats").num_columns(4).spacing([26.0, 6.0]).show(ui, |ui| {
        for pair in stats.chunks(2) {
            for (label, value) in pair {
                ui.label(theme::plain(label, 11.0, theme::TEXT_FAINT()));
                ui.label(theme::plain(value, 12.5, theme::TEXT()));
            }
            ui.end_row();
        }
    });
    if record.matchups.is_empty() {
        return;
    }
    ui.add_space(8.0);
    theme::section(ui, "OPPONENTS", "Kills and deaths against each player.");
    egui::ScrollArea::vertical().id_salt("match_history_opponents").auto_shrink([false, false]).show(ui, |ui| {
        egui::Grid::new("match_history_opponents_grid").num_columns(3).spacing([26.0, 5.0]).show(ui, |ui| {
            for title in ["Player", "Kills", "Deaths"] {
                ui.label(theme::plain(title, 10.5, theme::TEXT_FAINT()));
            }
            ui.end_row();
            for matchup in &record.matchups {
                ui.label(jka_colored_text(&matchup.name, 12.0, theme::TEXT()));
                ui.label(theme::plain(&matchup.kills.to_string(), 12.0, theme::TEXT()));
                ui.label(theme::plain(&matchup.deaths.to_string(), 12.0, theme::TEXT()));
                ui.end_row();
            }
        });
    });
}
