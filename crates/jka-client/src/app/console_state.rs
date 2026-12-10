//! Console state.
use crate::app::{
    ui, App, ConsoleNotifyRecord, ConsoleSearchMatch, Duration, Instant, OverlayMode, Path,
    PathBuf,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::app) struct ConsolePoint {
    pub(in crate::app) line: usize,
    pub(in crate::app) col: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::app) enum DemoConsoleSource {
    Indexed(usize),
    Derived(i32),
}

#[derive(Debug, Clone)]
pub(in crate::app) struct ConsolePathLink {
    pub(in crate::app) start_col: usize,
    pub(in crate::app) end_col: usize,
    pub(in crate::app) target: PathBuf,
}

/// A scroll position in logical text, independent of the current wrap width.
/// `inset` is the viewport top relative to the visual row containing `col`.
#[derive(Clone, Copy, Debug)]
pub(in crate::app) struct Hl2LogAnchor {
    pub line: usize,
    pub col: usize,
    pub inset: f32,
}

#[derive(Clone, Copy)]
struct Hl2RowMetric {
    height: f32,
    fresh: bool,
}

/// Keep last-known heights as estimates during reflow. Only visible records
/// must be exact immediately; the rest are measured in bounded batches.
/// Absolute f64 prefix offsets permit O(1) front eviction and append without
/// shifting the whole ring (even in a long-running console session).
#[derive(Default)]
pub(in crate::app) struct Hl2LogLayout {
    pub width: f32,
    pub pixels_per_point: f32,
    pub allow_hex_colors: bool,
    rows: std::collections::VecDeque<Hl2RowMetric>,
    offsets: std::collections::VecDeque<f64>,
    dirty_from: Option<usize>,
    next_stale: usize,
    pub anchor: Option<Hl2LogAnchor>, // None = follow the live bottom
    pub font_refresh_frames: u8,
}

impl Hl2LogLayout {
    pub fn invalidate(&mut self) {
        self.rows.clear();
        self.offsets.clear();
        self.dirty_from = None;
        self.next_stale = 0;
        self.anchor = None;
    }

    pub fn invalidate_row(&mut self, index: usize) {
        if let Some(row) = self.rows.get_mut(index) {
            row.fresh = false;
            self.next_stale = self.next_stale.min(index);
        }
    }

    pub fn invalidate_metrics(&mut self) {
        for row in &mut self.rows { row.fresh = false; }
        self.next_stale = 0;
    }

    pub fn drop_front(&mut self) {
        if self.rows.pop_front().is_some() {
            self.offsets.pop_front();
            self.dirty_from = self.dirty_from.map(|i| i.saturating_sub(1));
            self.next_stale = self.next_stale.saturating_sub(1);
        }
        if let Some(anchor) = &mut self.anchor {
            if anchor.line == 0 { anchor.col = 0; anchor.inset = 0.0; }
            anchor.line = anchor.line.saturating_sub(1);
        }
    }

    pub fn sync_count(&mut self, count: usize, estimate: f32) {
        if self.rows.len() > count { self.invalidate(); }
        if self.offsets.is_empty() { self.offsets.push_back(0.0); }
        while self.rows.len() < count {
            self.rows.push_back(Hl2RowMetric { height: estimate, fresh: false });
            let next = self.offsets.back().copied().unwrap_or(0.0) + f64::from(estimate);
            self.offsets.push_back(next);
        }
    }

    pub fn needs_measurement(&self, index: usize) -> bool {
        !self.rows[index].fresh
    }

    pub fn set_height(&mut self, index: usize, height: f32) {
        let row = &mut self.rows[index];
        if row.height != height {
            row.height = height;
            self.dirty_from = Some(self.dirty_from.map_or(index, |i| i.min(index)));
        }
        row.fresh = true;
    }

    pub fn next_stale(&mut self) -> Option<usize> {
        while self.next_stale < self.rows.len() && self.rows[self.next_stale].fresh {
            self.next_stale += 1;
        }
        (self.next_stale < self.rows.len()).then_some(self.next_stale)
    }

    pub fn sync_offsets(&mut self) {
        if let Some(start) = self.dirty_from.take() {
            for i in start..self.rows.len() {
                self.offsets[i + 1] = self.offsets[i] + f64::from(self.rows[i].height);
            }
        }
    }

    pub fn offset(&self, index: usize) -> f32 {
        (self.offsets[index] - self.offsets[0]) as f32
    }

    pub fn height(&self, index: usize) -> f32 { self.rows[index].height }

    pub fn row_at(&self, y: f32) -> usize {
        let absolute = self.offsets[0] + f64::from(y);
        self.offsets.partition_point(|&offset| offset <= absolute)
            .saturating_sub(1).min(self.rows.len().saturating_sub(1))
    }
}

/// One physical text row, referring to a visible-character interval in an
/// unchanged logical console message. Explicit line breaks are separate sources.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::app) struct ConsoleWrappedRow {
    pub line: usize,
    pub start_col: usize,
    pub end_col: usize,
}

/// One word definition for log double-click and command-line double-click.
/// Coordinates are Unicode scalar indices, not UTF-8 byte offsets.
pub(in crate::app) fn console_word_range(input: &str, column: usize) -> Option<(usize, usize)> {
    let chars: Vec<char> = input.chars().collect();
    if chars.is_empty() { return None; }
    let index = column.min(chars.len() - 1);
    if chars[index].is_whitespace() { return None; }
    let word_char = |ch: char| ch.is_alphanumeric() || matches!(ch, '_' | '-' | '.' | '/' | '\\' | ':' | '@');
    let is_word = word_char(chars[index]);
    let same_class = |ch: char| !ch.is_whitespace() && word_char(ch) == is_word;
    let mut start = index;
    while start > 0 && same_class(chars[start - 1]) { start -= 1; }
    let mut end = index + 1;
    while end < chars.len() && same_class(chars[end]) { end += 1; }
    Some((start, end))
}

/// Reuse the log's 450 ms / adjacent-character multi-click policy for the prompt.
pub(in crate::app) fn console_next_click_count(continues: bool, previous: u8) -> u8 {
    if continues && previous < 3 { previous + 1 } else { 1 }
}

#[derive(Debug, Default)]
pub(in crate::app) struct ConsoleReflow {
    pub columns: usize,
    pub nwh_hex_colors: bool,
    pub valid: bool,
    pub rows: Vec<ConsoleWrappedRow>,
}

impl ConsoleReflow {
    fn push(&mut self, line: &str, line_index: usize, nwh_hex_colors: bool) -> usize {
        // Preserve original character offsets for selection, links and Ctrl+C.
        // Prefer a word boundary when a word would straddle the final column;
        // exceptionally long words still split to guarantee forward progress.
        let plain = crate::logging::strip_jka_colors_with_hex(line, nwh_hex_colors);
        let chars: Vec<char> = plain.chars().collect();
        let capacity = self.columns.max(1);
        let mut start: usize = 0;
        let before = self.rows.len();
        loop {
            let mut end = start;
            let mut cells = 0;
            while end < chars.len() {
                let width = ui::console_character_cells(chars[end]);
                if end > start && cells + width > capacity { break; }
                cells += width;
                end += 1;
            }
            if end < chars.len()
                && !chars[end - 1].is_whitespace()
                && !chars[end].is_whitespace()
            {
                if let Some(split) = (start + 1..end)
                    .rev()
                    .find(|&index| chars[index - 1].is_whitespace())
                {
                    end = split;
                }
            }
            self.rows.push(ConsoleWrappedRow {
                line: line_index,
                start_col: start,
                end_col: end,
            });
            if end == chars.len() { break; }
            start = end;
        }
        self.rows.len() - before
    }

    pub fn row_for_point(&self, point: ConsolePoint, end_point: bool) -> usize {
        // The beginning of a selection on a wrap boundary belongs to the
        // next physical row; its end belongs to the preceding one.
        let row = self.rows.partition_point(|row| {
            row.line < point.line ||
                (row.line == point.line && (row.end_col < point.col ||
                 (!end_point && row.end_col == point.col && row.start_col != row.end_col)))
        });
        row.min(self.rows.len().saturating_sub(1))
    }
}

/// Extract a physical row without splitting standard or NWH hex colors.
/// A carried-over color must be the entire original code, not merely ^x.
pub(in crate::app) fn console_colored_fragment(raw: &str, start: usize, end: usize, nwh_hex_colors: bool) -> String {
    let mut chars = raw.char_indices().peekable();
    let mut column = 0usize;
    let mut active: Option<&str> = None;
    let mut out = String::new();
    while let Some((at, ch)) = chars.next() {
        let skip = if ch == '^' {
            nwh_hex_colors.then(|| crate::nwh_colors::parse_hex_escape(raw.as_bytes(), at, 1.0))
                .flatten().map(|(bytes, _)| bytes)
                .or_else(|| raw.as_bytes().get(at + 1)
                    .filter(|byte| byte.is_ascii_digit()).map(|_| 2))
        } else { None };
        if let Some(skip) = skip.filter(|skip| raw.is_char_boundary(at + *skip)) {
            let code = &raw[at..at + skip];
            active = Some(code);
            if column >= start && column < end { out.push_str(code); }
            while chars.peek().is_some_and(|(index, _)| *index < at + skip) {
                chars.next();
            }
            continue;
        }
        if column == start && start > 0 && out.is_empty() {
            if let Some(code) = active { out.push_str(code); }
        }
        if column >= start && column < end { out.push(ch); }
        column += 1;
        if column >= end { break; }
    }
    out
}

pub(in crate::app) fn parse_console_notify_terms(value: &str) -> Vec<String> {
    value
        .split_whitespace()
        .take(8)
        .filter_map(|word| {
            // TaystJK stores each parsed term in `char notifyWords[8][32]` via
            // Q_strncpyz, leaving 31 bytes for text plus the terminator.
            let mut end = word.len().min(31);
            while end > 0 && !word.is_char_boundary(end) {
                end -= 1;
            }
            let word = &word[..end];
            (!word.is_empty()).then(|| word.to_ascii_lowercase())
        })
        .collect()
}

impl App {
    /// A NWH server is established by the verification challenge, never by hostname.
    pub(in crate::app) fn console_nwh_hex_colors(&self) -> bool {
        self.game_session.as_ref().is_some_and(|session| session.live)
            && self.net.as_ref().is_some_and(crate::net::NetClient::is_nwh_server)
    }

    fn console_strip_colors(&self, raw: &str) -> String {
        crate::logging::strip_jka_colors_with_hex(raw, self.console_nwh_hex_colors())
    }

    pub(in crate::app) fn clear_session_chatbox(&mut self) {
        self.chat_lines.clear();
        self.last_clean_chat_message = None;
        self.clear_player_translation_rules();
        self.cancel_chat_translations();
        self.last_chat_refresh = Instant::now();
        self.publish_transient_ui();
    }

    pub(in crate::app) fn clear_console_output(&mut self) {
        self.console_reflow.borrow_mut().valid = false;
        self.console_hl2_layout.invalidate();
        self.console_lines.clear();
        self.console_line_kinds.clear();
        // TaystJK's Con_Clear_f blanks the console text backing the recent
        // notify rows as well, so nothing remains visible in Con_DrawNotify.
        // Our notify rows are stored separately from the scrollback buffer;
        // clearing the ring is the equivalent observable behavior.
        self.console_notify.clear();
        self.last_console_notify_refresh = Instant::now();
        self.console_path_links.clear();
        self.console_chat_ids.clear();
        self.console_demo_source.clear();
        self.console_scroll = 0;
        self.console_hl2_scroll_to = Some(0);
        self.console_hl2_page_delta = 0;
        self.console_selection_anchor = None;
        self.console_selection_focus = None;
        self.console_selecting = false;
        self.console_last_click = None;
        self.console_click_count = 0;
        self.console_search_matches.clear();
        self.console_search_index = None;
        self.console_status.clear();
    }

    pub(in crate::app) fn append_console_line(
        &mut self,
        line: String,
        path_links: Vec<ConsolePathLink>,
        kind: crate::logging::ConsoleLineKind,
        chat_id: Option<u64>,
    ) {
        self.append_console_line_with_demo_source(line, path_links, kind, chat_id, None);
    }

    fn append_console_line_with_demo_source(
        &mut self,
        line: String,
        path_links: Vec<ConsolePathLink>,
        kind: crate::logging::ConsoleLineKind,
        chat_id: Option<u64>,
        demo_source: Option<DemoConsoleSource>,
    ) {
        const MAX_CONSOLE_LINES: usize = 10_000;
        let preserve_scroll = self.console_scroll > 0;
        if self.console_lines.len() >= MAX_CONSOLE_LINES {
            self.console_reflow.borrow_mut().valid = false;
            self.console_hl2_layout.drop_front();
            self.console_lines.pop_front();
            self.console_line_kinds.pop_front();
            self.console_path_links.pop_front();
            self.console_chat_ids.pop_front();
            self.console_demo_source.pop_front();

            let shift_point = |point: Option<ConsolePoint>| {
                point.map(|point| ConsolePoint {
                    line: point.line.saturating_sub(1),
                    col: if point.line == 0 { 0 } else { point.col },
                })
            };
            self.console_selection_anchor = shift_point(self.console_selection_anchor);
            self.console_selection_focus = shift_point(self.console_selection_focus);
            self.console_last_click = self.console_last_click.and_then(|(when, point)| {
                (point.line > 0).then_some((
                    when,
                    ConsolePoint {
                        line: point.line - 1,
                        col: point.col,
                    },
                ))
            });
        }
        let added_rows = {
            let nwh_hex_colors = self.console_nwh_hex_colors();
            let mut layout = self.console_reflow.borrow_mut();
            if layout.valid && layout.nwh_hex_colors != nwh_hex_colors {
                layout.valid = false; // rebuild with the new escape rules
            }
            if layout.valid {
                let index = self.console_lines.len();
                layout.push(&line, index, nwh_hex_colors)
            } else {
                0
            }
        };
        self.console_lines.push_back(line);
        self.console_line_kinds.push_back(kind);
        self.console_path_links.push_back(path_links);
        self.console_chat_ids.push_back(chat_id);
        self.console_demo_source.push_back(demo_source);
        self.mark_companion_console_dirty();

        // If the user has scrolled up to inspect/select older output, keep the
        // viewport anchored on that same content as new lines arrive. At the
        // live bottom, remain pinned to the newest line as before.
        if preserve_scroll {
            // Preserve the inspected physical row as new wrapped rows arrive.
            let added_rows = if added_rows > 0 { added_rows } else {
                let layout = self.console_wrap_layout();
                layout.rows.last().map_or(1, |last| {
                    layout.rows.iter().rev().take_while(|row| row.line == last.line).count()
                })
            };
            self.console_scroll = (self.console_scroll + added_rows).min(self.console_max_scroll());
        } else {
            self.console_scroll = 0;
        }
    }

    /// Remove only demo-authored console rows. Local commands, errors, chat
    /// from real servers and engine diagnostics are never discarded.
    pub(in crate::app) fn clear_demo_console_history(&mut self) {
        if self.console_demo_source.iter().any(Option::is_some) {
            self.remove_demo_console_rows(|_| true);
        }
        self.demo_console_cursor = 0;
        self.demo_console_pending_chats.clear();
    }

    pub(in crate::app) fn queue_demo_chat_console_row(
        &mut self, original: String, displayed: String, id: u64,
        kind: crate::logging::ConsoleLineKind,
    ) {
        if self.demo_console_pending_chats.len() >= 64 {
            self.demo_console_pending_chats.pop_front();
        }
        self.demo_console_pending_chats.push_back((original, displayed, id, kind));
    }

    fn remove_demo_console_rows(&mut self, drop: impl Fn(DemoConsoleSource) -> bool) {
        // All parallel metadata buffers must follow the same logical rows.
        let keep: Vec<bool> = self.console_demo_source.iter()
            .map(|source| match source { Some(source) => !drop(*source), None => true })
            .collect();
        if keep.iter().all(|&keep| keep) { return; }
        let mut cursor = 0;
        self.console_hl2_layout.invalidate();
        self.console_lines.retain(|_| { let keep = keep[cursor]; cursor += 1; keep });
        let mut cursor = 0;
        self.console_line_kinds.retain(|_| { let keep = keep[cursor]; cursor += 1; keep });
        let mut cursor = 0;
        self.console_path_links.retain(|_| { let keep = keep[cursor]; cursor += 1; keep });
        let mut cursor = 0;
        self.console_chat_ids.retain(|_| { let keep = keep[cursor]; cursor += 1; keep });
        let mut cursor = 0;
        self.console_demo_source.retain(|_| { let keep = keep[cursor]; cursor += 1; keep });
        self.console_reflow.borrow_mut().valid = false;
        // Row indices are no longer stable after removing timeline records.
        self.console_selection_anchor = None;
        self.console_selection_focus = None;
        self.console_selecting = false;
        self.console_last_click = None;
        self.console_click_count = 0;
        self.console_scroll = 0;
        self.console_hl2_scroll_to = None;
        self.mark_companion_console_dirty();
        if self.console_search_open { self.rebuild_console_search(false); }
    }

    /// Derived CGame lines (kill/pickup/localized notices) only exist when
    /// playback visits those frames. Still tag them so rewinding removes future
    /// events; unlike the recorded server transcript they are not backfilled.
    pub(in crate::app) fn push_demo_derived_console_line(&mut self, line: String) {
        let at = self.current_demo_elapsed_ms(Instant::now()).unwrap_or(0.0).floor() as i32;
        for segment in line.split('\n') {
            self.append_console_line_with_demo_source(
                segment.to_owned(), Vec::new(), crate::logging::ConsoleLineKind::Normal,
                None, Some(DemoConsoleSource::Derived(at)),
            );
        }
        if self.overlay == OverlayMode::Console { self.publish_ui(); }
    }

    pub(in crate::app) fn trim_demo_derived_console(&mut self, elapsed_ms: i32) {
        if self.console_demo_source.iter().any(|source| {
            matches!(source, Some(DemoConsoleSource::Derived(at)) if *at > elapsed_ms)
        }) {
            self.remove_demo_console_rows(|source| matches!(source,
                DemoConsoleSource::Derived(at) if at > elapsed_ms));
        }
    }

    /// Reconcile indexed demo output to the *current* playhead, never to the
    /// furthest time visited. This is called on normal playback and explicit
    /// seeks; nothing is emitted into the permanent logger or notify overlay.
    pub(in crate::app) fn sync_demo_console(&mut self, elapsed_ms: i32) {
        let Some(index) = self.game_session.as_ref()
            .filter(|session| !session.live)
            .and_then(|session| session.demo_index.as_ref()) else { return; };
        let wanted = index.console.partition_point(|entry| entry.elapsed_ms <= elapsed_ms);
        if wanted == self.demo_console_cursor { return; }
        if wanted < self.demo_console_cursor {
            self.remove_demo_console_rows(|source| match source {
                DemoConsoleSource::Indexed(index) => index >= wanted,
                DemoConsoleSource::Derived(at) => at > elapsed_ms,
            });
            self.demo_console_pending_chats.clear();
        }
        // Clone only the new entries, not the complete transcript at every frame.
        let added = self.game_session.as_ref().and_then(|session| session.demo_index.as_ref())
            .map(|index| index.console[self.demo_console_cursor.min(wanted)..wanted].to_vec())
            .unwrap_or_default();
        let from = self.demo_console_cursor.min(wanted);
        for (offset, entry) in added.into_iter().enumerate() {
            let mut kind = match entry.kind {
                super::DemoConsoleKind::TeamChat => crate::logging::ConsoleLineKind::TeamChat,
                _ => crate::logging::ConsoleLineKind::Normal,
            };
            let mut displayed = entry.text.clone();
            let mut chat_id = None;
            if matches!(entry.kind, super::DemoConsoleKind::Chat | super::DemoConsoleKind::TeamChat) {
                if let Some(pos) = self.demo_console_pending_chats.iter()
                    .position(|(original, _, _, _)| original == &entry.text)
                {
                    if let Some((_, text, id, chat_kind)) = self.demo_console_pending_chats.remove(pos) {
                        displayed = text;
                        kind = chat_kind;
                        chat_id = Some(id);
                    }
                }
            }
            for text in displayed.split('\n') {
                let text = text.strip_suffix('\r').unwrap_or(text);
                self.append_console_line_with_demo_source(
                    text.to_owned(), Vec::new(), kind, chat_id,
                    Some(DemoConsoleSource::Indexed(from + offset)),
                );
            }
        }
        self.demo_console_cursor = wanted;
        if self.console_search_open { self.rebuild_console_search(false); }
        if self.overlay == OverlayMode::Console { self.publish_ui(); }
    }

    pub(in crate::app) fn sync_console_log(&mut self) -> bool {
        let mut changed = false;
        while let Ok(record) = self.log_rx.try_recv() {
            // Server/engine-authored text (e.g. a multi-line disconnect reason)
            // can carry embedded '\n's. The console draws one row per entry in
            // `console_lines`, so a single entry spanning several visual rows
            // would overlap whatever gets appended after it. Split here so
            // every physical row is its own entry.
            let prefix = if self.console_timestamps {
                format!(
                    // TaystJK g_color_table[9] is gray; ^8 is orange.
                    "^9[{:02}:{:02}:{:02}]^7 ",
                    record.local_time[0], record.local_time[1], record.local_time[2]
                )
            } else {
                String::new()
            };
            for (index, segment) in record.text.split('\n').enumerate() {
                let segment = segment.strip_suffix('\r').unwrap_or(segment);
                let line = if index == 0 {
                    format!("{prefix}{segment}")
                } else {
                    segment.to_owned()
                };
                let plain = self.console_strip_colors(&line);
                let path_links = record
                    .path_links
                    .iter()
                    .filter(|link| {
                        link.target.is_absolute()
                            && !link.label.is_empty()
                            && !link
                                .label
                                .chars()
                                .any(|ch| matches!(ch, '\0' | '\r' | '\n'))
                    })
                    .filter_map(|link| {
                        let byte_start = plain.find(&link.label)?;
                        let start_col = plain[..byte_start].chars().count();
                        let end_col = start_col + link.label.chars().count();
                        Some(ConsolePathLink {
                            start_col,
                            end_col,
                            target: link.target.clone(),
                        })
                    })
                    .collect();
                self.append_console_line(line, path_links, record.console_kind, record.chat_id);
            }
            changed = true;
        }
        if changed && self.console_search_open {
            self.rebuild_console_search(false);
        }
        changed
    }

    fn strip_console_notify_prefix(mut line: String) -> (String, bool) {
        let mut skip_notify = false;
        if let Some(rest) = line.strip_prefix("[skipnotify]") {
            line = rest.to_owned();
            skip_notify = true;
        }
        if let Some(rest) = line.strip_prefix('*') {
            line = rest.to_owned();
            skip_notify = true;
        }
        (line, skip_notify)
    }

    fn record_console_notify_print(&mut self, text: &str, notify: bool, team: bool) {
        // TaystJK keeps NUM_CON_TIMES (64) timestamps for console *rows*. A
        // completed CL_ConsolePrint line leaves con.current on the next blank
        // row, and CL_ConsolePrint timestamps that current row too. Preserve that
        // shape here rather than treating this as an unrelated message deque.
        let now = Instant::now();
        let demo_elapsed_ms = self.current_demo_elapsed_ms(now);
        if self.console_notify.is_empty() {
            self.console_notify.push_back(ConsoleNotifyRecord {
                text: String::new(),
                team: false,
                created: now,
                demo_elapsed_ms,
                notify: false,
            });
        }

        // Rust's push_console_line is a complete-print primitive. Embedded
        // newlines therefore behave like repeated Con_Linefeed calls, including
        // deliberate blank rows.
        for segment in text.split('\n') {
            let segment = segment.strip_suffix('\r').unwrap_or(segment);
            if let Some(current) = self.console_notify.back_mut() {
                current.text.clear();
                current.text.push_str(segment);
                current.team = team;
                current.created = now;
                current.demo_elapsed_ms = demo_elapsed_ms;
                current.notify = notify;
            }
            while self.console_notify.len() >= 64 {
                self.console_notify.pop_front();
            }
            self.console_notify.push_back(ConsoleNotifyRecord {
                text: String::new(),
                team: false,
                created: now,
                demo_elapsed_ms,
                notify: false,
            });
        }

        // CL_ConsolePrint marks the current row at the end of a non-skipped
        // print. `[skipnotify]`/leading `*` instead leave it untimestamped.
        if let Some(current) = self.console_notify.back_mut() {
            current.created = now;
            current.demo_elapsed_ms = demo_elapsed_ms;
            current.notify = notify;
        }
        self.last_console_notify_refresh = now;
    }

    fn push_console_line_kind_with_notify(
        &mut self,
        line: impl Into<String>,
        kind: crate::logging::ConsoleLineKind,
        notify_eligible: bool,
        chat_id: Option<u64>,
    ) {
        let (line, skip_notify) = Self::strip_console_notify_prefix(line.into());
        match chat_id {
            Some(id) => crate::logging::write_chat_console_line(kind, format_args!("{line}"), id),
            None => crate::logging::write_console_line(kind, format_args!("{line}")),
        }
        let team = matches!(kind, crate::logging::ConsoleLineKind::TeamChat | crate::logging::ConsoleLineKind::TeamChatMention | crate::logging::ConsoleLineKind::TeamChatCommandEcho);
        self.record_console_notify_print(&line, notify_eligible && !skip_notify, team);

        let console_changed = self.sync_console_log();
        if console_changed && self.overlay == OverlayMode::Console {
            self.publish_ui();
        } else {
            self.publish_transient_ui();
        }
    }

    fn push_console_line_kind(
        &mut self,
        line: impl Into<String>,
        kind: crate::logging::ConsoleLineKind,
    ) {
        self.push_console_line_kind_with_notify(line, kind, true, None);
    }

    /// TaystJK `trap->Print("*%s\n", ...)`: keep a line in console scrollback
    /// while forcing its Con_DrawNotify timestamp to zero. The semantic line
    /// kind is preserved so notify-word matches can still get the cyan console
    /// stamp/highlight without leaking into the top-left notify area.
    pub(in crate::app) fn push_console_line_no_notify(
        &mut self,
        line: impl Into<String>,
        kind: crate::logging::ConsoleLineKind,
    ) {
        self.push_console_line_kind_with_notify(line, kind, false, None);
    }

    /// A received chat line: [`Self::push_console_line_no_notify`] plus the
    /// message id its console row keeps for the translation menu.
    pub(in crate::app) fn push_console_chat_line(
        &mut self,
        line: impl Into<String>,
        kind: crate::logging::ConsoleLineKind,
        chat_id: u64,
    ) {
        self.push_console_line_kind_with_notify(line, kind, false, Some(chat_id));
    }

    /// Rust-side equivalent of TaystJK `CL_ConsolePrint`: engine/game console
    /// text is eligible for `Con_DrawNotify` unless prefixed by `[skipnotify]`
    /// or a leading `*`. Suppression markers are stripped from console text too.
    pub(in crate::app) fn push_console_line(&mut self, line: impl Into<String>) {
        self.push_console_line_kind(line, crate::logging::ConsoleLineKind::Normal);
    }

    /// Local team-chat echo uses the same console/notify policy as an ordinary
    /// local print, but preserves its protocol category for stream-only redaction.
    pub(in crate::app) fn push_console_team_chat_line(&mut self, line: impl Into<String>) {
        self.push_console_line_kind(line, crate::logging::ConsoleLineKind::TeamChat);
    }

    /// Console command echo. The amber gutter is explicit metadata rather than
    /// inferred from rendered `] ...` text.
    pub(in crate::app) fn push_console_command_echo(&mut self, line: impl Into<String>) {
        let line = line.into();
        // The trusted local echo prefix is `] `, unlike arbitrary server text.
        // Preserve the normal amber command styling while marking team sends.
        let plain = self.console_strip_colors(&line);
        let command = plain.trim_start().strip_prefix(']').unwrap_or(&plain).trim_start();
        let kind = if crate::streamer::is_team_chat_command(command) {
            crate::logging::ConsoleLineKind::TeamChatCommandEcho
        } else {
            crate::logging::ConsoleLineKind::CommandEcho
        };
        self.push_console_line_kind(line, kind);
    }

    /// Genuine engine/client error. Red JKA text by itself is not an error tag.
    pub(in crate::app) fn push_console_error(&mut self, line: impl Into<String>) {
        self.push_console_line_kind(line, crate::logging::ConsoleLineKind::Error);
    }

    /// TaystJK server `print` classifications that still follow ordinary
    /// CL_ConsolePrint / Con_DrawNotify behavior. Chat mention highlighting is
    /// deliberately excluded: TaystJK prints enabled-chatbox lines with a
    /// leading `*`, which zeroes their notify timestamp.
    pub(in crate::app) fn push_console_notification(
        &mut self,
        line: impl Into<String>,
        kind: crate::logging::ConsoleLineKind,
    ) {
        debug_assert!(matches!(
            kind,
            crate::logging::ConsoleLineKind::NotifyConnect
                | crate::logging::ConsoleLineKind::NotifyVote
        ));
        self.push_console_line_kind(line, kind);
    }

    /// Emit an engine-authored console line with one explicitly trusted local
    /// path target. This still follows the same `CL_ConsolePrint` notify path.
    pub(in crate::app) fn push_console_path_line(
        &mut self,
        line: impl Into<String>,
        path: impl Into<PathBuf>,
    ) {
        let (line, skip_notify) = Self::strip_console_notify_prefix(line.into());
        crate::logging::write_line_with_path(
            crate::logging::Level::Info,
            format_args!("{line}"),
            path.into(),
        );
        self.record_console_notify_print(&line, !skip_notify, false);
        let console_changed = self.sync_console_log();
        if console_changed && self.overlay == OverlayMode::Console {
            self.publish_ui();
        } else {
            self.publish_transient_ui();
        }
    }

    pub(in crate::app) fn console_path_at(&self, point: ConsolePoint) -> Option<PathBuf> {
        self.console_path_links
            .get(point.line)?
            .iter()
            .find(|link| point.col >= link.start_col && point.col < link.end_col)
            .map(|link| link.target.clone())
    }

    pub(in crate::app) fn validated_console_reveal_target(
        &self,
        target: &Path,
    ) -> Result<(PathBuf, bool), String> {
        if !target.is_absolute() {
            return Err("console path link is not absolute".to_owned());
        }
        let raw = target.as_os_str().to_string_lossy();
        if raw.is_empty() || raw.chars().any(|ch| matches!(ch, '\0' | '\r' | '\n')) {
            return Err("console path link contains invalid characters".to_owned());
        }

        // Resolve the nearest existing ancestor. Failed writes can legitimately
        // mention a file that does not exist yet; revealing its existing parent
        // is still useful, but arbitrary non-local destinations are rejected.
        let mut existing = target;
        while !existing.exists() {
            existing = existing
                .parent()
                .ok_or_else(|| "console path link has no existing parent".to_owned())?;
        }
        let canonical_existing = std::fs::canonicalize(existing)
            .map_err(|error| format!("could not validate console path: {error}"))?;

        let mut allowed_roots = Vec::with_capacity(4);
        if let Some(root) = self.base.parent().or(Some(self.base.as_path())) {
            if let Ok(root) = std::fs::canonicalize(root) {
                allowed_roots.push(root);
            }
        }
        let active_game = jka_assets::pk3::game_write_directory(&self.base, self.game.as_deref());
        if let Ok(root) = std::fs::canonicalize(active_game) {
            allowed_roots.push(root);
        }
        if let Some(parent) = self.config_path.parent() {
            if let Ok(root) = std::fs::canonicalize(parent) {
                allowed_roots.push(root);
            }
        }
        if let Ok(exe) = std::env::current_exe() {
            if let Some(parent) = exe.parent() {
                if let Ok(root) = std::fs::canonicalize(parent) {
                    allowed_roots.push(root);
                }
            }
        }
        if !allowed_roots
            .iter()
            .any(|root| canonical_existing.starts_with(root))
        {
            return Err("console path link is outside DinurdoJK/JKA local roots".to_owned());
        }

        let target_exists = target.exists();
        let canonical_target = if target_exists {
            std::fs::canonicalize(target)
                .map_err(|error| format!("could not resolve console path: {error}"))?
        } else {
            canonical_existing
        };
        let is_file = target_exists && canonical_target.is_file();
        Ok((canonical_target, is_file))
    }

    pub(in crate::app) fn reveal_console_path(&mut self, target: &Path) -> bool {
        let (validated, is_file) = match self.validated_console_reveal_target(target) {
            Ok(validated) => validated,
            Err(error) => {
                self.console_status = format!("PATH LINK BLOCKED: {error}");
                return false;
            }
        };

        #[cfg(windows)]
        let result = {
            let mut command = std::process::Command::new("explorer.exe");
            if is_file {
                command.arg("/select,").arg(&validated);
            } else {
                command.arg(&validated);
            }
            command.spawn().map(|_| ())
        };

        #[cfg(target_os = "macos")]
        let result = {
            let mut command = std::process::Command::new("open");
            if is_file {
                command.arg("-R");
            }
            command.arg(&validated).spawn().map(|_| ())
        };

        #[cfg(all(not(windows), not(target_os = "macos")))]
        let result = {
            let directory = if is_file {
                validated.parent().unwrap_or(validated.as_path())
            } else {
                validated.as_path()
            };
            std::process::Command::new("xdg-open")
                .arg(directory)
                .spawn()
                .map(|_| ())
        };

        match result {
            Ok(()) => {
                self.console_status = format!("OPENED FOLDER: {}", validated.display());
                true
            }
            Err(error) => {
                self.console_status = format!("COULDN'T OPEN FOLDER: {error}");
                false
            }
        }
    }

    pub(in crate::app) fn console_wrap_layout(&self) -> std::cell::Ref<'_, ConsoleReflow> {
        let columns = self.window.as_ref().map(|window| {
            ui::console_wrap_columns(window.inner_size().width, self.console_scale)
        }).unwrap_or(98);
        {
            let nwh_hex_colors = self.console_nwh_hex_colors();
            let mut layout = self.console_reflow.borrow_mut();
            if !layout.valid || layout.columns != columns || layout.nwh_hex_colors != nwh_hex_colors {
                layout.columns = columns;
                layout.nwh_hex_colors = nwh_hex_colors;
                layout.rows.clear();
                for (index, line) in self.console_lines.iter().enumerate() {
                    layout.push(line, index, nwh_hex_colors);
                }
                layout.valid = true;
            }
        }
        self.console_reflow.borrow()
    }

    pub(in crate::app) fn console_point_at(
        &self,
        width: u32,
        height: u32,
        x: f64,
        y: f64,
    ) -> Option<ConsolePoint> {
        let (row, col) = ui::console_text_hit(width, height, self.console_size, self.console_scale, x, y)?;
        let capacity = ui::console_visible_line_capacity(width, height, self.console_size, self.console_scale);
        let layout = self.console_wrap_layout();
        // The layout is already borrowed: don't call console_max_scroll(),
        // which would try to mutably borrow the same RefCell again.
        let max_scroll = layout.rows.len().saturating_sub(capacity.max(1));
        let end = layout.rows.len().saturating_sub(self.console_scroll.min(max_scroll));
        let start = end.saturating_sub(capacity);
        let segment = layout.rows.get(start + row)?;
        let plain = crate::logging::strip_jka_colors_with_hex(
            &self.console_lines[segment.line], self.console_nwh_hex_colors());
        let mut cells = 0;
        let mut scalar = segment.start_col;
        for ch in plain.chars().skip(segment.start_col).take(segment.end_col - segment.start_col) {
            let width = ui::console_character_cells(ch);
            if col < cells + width { break; }
            cells += width;
            scalar += 1;
        }
        Some(ConsolePoint {
            line: segment.line,
            col: scalar,
        })
    }

    pub(in crate::app) fn console_max_scroll(&self) -> usize {
        let visible_lines = self
            .window
            .as_ref()
            .map(|window| {
                ui::console_visible_line_capacity(window.inner_size().width, window.inner_size().height, self.console_size, self.console_scale)
            })
            .unwrap_or(1)
            .max(1);
        self.console_wrap_layout().rows.len().saturating_sub(visible_lines)
    }

    pub(in crate::app) fn console_drag_to(&mut self, drag: crate::ui::kit::ScrollDrag, y: f32) {
        self.console_scroll = ((1.0 - drag.fraction(y)) * self.console_max_scroll() as f32).round() as usize;
    }

    pub(in crate::app) fn scroll_console(&mut self, rows: i32) {
        if rows > 0 {
            self.console_scroll =
                (self.console_scroll + rows as usize).min(self.console_max_scroll());
        } else if rows < 0 {
            self.console_scroll = self.console_scroll.saturating_sub((-rows) as usize);
        }
    }

    /// Text the active console actually displays for a logical log line.
    /// The classic viewport always uses its stored row; HL2 may show a live
    /// Unicode chat translation. Hit testing, Ctrl+C, select-all and find
    /// must all use this same view to keep copied text identical to the screen.
    pub(in crate::app) fn console_selection_line(&self, index: usize) -> Option<std::borrow::Cow<'_, str>> {
        let raw = self.console_lines.get(index)?;
        if self.console_hl2 {
            if let Some(id) = self.console_chat_ids.get(index).copied().flatten() {
                if let Some(translated) = self.console_chat_translation_line(raw, id) {
                    return Some(std::borrow::Cow::Owned(translated));
                }
            }
        }
        Some(std::borrow::Cow::Borrowed(raw))
    }

    pub(in crate::app) fn console_word_selection(
        &self,
        point: ConsolePoint,
    ) -> Option<(ConsolePoint, ConsolePoint)> {
        let raw = self.console_selection_line(point.line)?;
        let plain = self.console_strip_colors(&raw);
        let (start, end) = console_word_range(&plain, point.col)?;
        Some((
            ConsolePoint {
                line: point.line,
                col: start,
            },
            ConsolePoint {
                line: point.line,
                col: end,
            },
        ))
    }

    pub(in crate::app) fn console_line_selection(
        &self,
        point: ConsolePoint,
    ) -> Option<(ConsolePoint, ConsolePoint)> {
        let raw = self.console_lines.get(point.line)?;
        let len = self.console_strip_colors(raw).chars().count();
        (len > 0).then_some((
            ConsolePoint {
                line: point.line,
                col: 0,
            },
            ConsolePoint {
                line: point.line,
                col: len,
            },
        ))
    }

    pub(in crate::app) fn begin_console_selection(&mut self, point: ConsolePoint) {
        self.console_input_focused = false;
        self.clear_console_input_selection();
        self.console_input_last_click = None;
        self.console_input_click_count = 0;
        const MULTI_CLICK_WINDOW: Duration = Duration::from_millis(450);
        let now = Instant::now();
        let continues = self
            .console_last_click
            .is_some_and(|(last_time, last_point)| {
                now.saturating_duration_since(last_time) <= MULTI_CLICK_WINDOW
                    && last_point.line == point.line
                    && last_point.col.abs_diff(point.col) <= 1
            });
        self.console_click_count = console_next_click_count(continues, self.console_click_count);
        self.console_last_click = Some((now, point));

        match self.console_click_count {
            2 => {
                if let Some((start, end)) = self.console_word_selection(point) {
                    self.console_selection_anchor = Some(start);
                    self.console_selection_focus = Some(end);
                    self.console_selecting = false;
                } else {
                    self.console_selection_anchor = Some(point);
                    self.console_selection_focus = Some(point);
                    self.console_selecting = true;
                }
            }
            3 => {
                if let Some((start, end)) = self.console_line_selection(point) {
                    self.console_selection_anchor = Some(start);
                    self.console_selection_focus = Some(end);
                } else {
                    self.console_selection_anchor = Some(point);
                    self.console_selection_focus = Some(point);
                }
                self.console_selecting = false;
            }
            _ => {
                self.console_selection_anchor = Some(point);
                self.console_selection_focus = Some(point);
                self.console_selecting = true;
            }
        }
    }

    /// A single character-coordinate selection shared by the classic renderer
    /// and the HL2 log. Neither viewport owns a second copy/selection buffer.
    pub(in crate::app) fn console_selection_bounds(&self) -> Option<(ConsolePoint, ConsolePoint)> {
        let mut start = self.console_selection_anchor?;
        let mut end = self.console_selection_focus?;
        if (start.line, start.col) > (end.line, end.col) {
            std::mem::swap(&mut start, &mut end);
        }
        (start != end).then_some((start, end))
    }

    pub(in crate::app) fn finish_console_selection(&mut self) {
        self.console_selecting = false;
        if self.console_selection_anchor == self.console_selection_focus {
            self.console_selection_anchor = None;
            self.console_selection_focus = None;
        }
    }

    pub(in crate::app) fn select_all_console(&mut self) {
        self.console_input_focused = false;
        self.clear_console_input_selection();
        self.console_input_last_click = None;
        self.console_input_click_count = 0;
        let Some(last_line) = self.console_lines.len().checked_sub(1) else {
            self.console_selection_anchor = None;
            self.console_selection_focus = None;
            self.console_selecting = false;
            return;
        };
        let last_col = self
            .console_selection_line(last_line)
            .map(|raw| self.console_strip_colors(&raw).chars().count())
            .unwrap_or(0);
        self.console_selection_anchor = Some(ConsolePoint { line: 0, col: 0 });
        self.console_selection_focus = Some(ConsolePoint {
            line: last_line,
            col: last_col,
        });
        self.console_selecting = false;
    }

    pub(in crate::app) fn selected_console_text(&self) -> Option<String> {
        let (start, end) = self.console_selection_bounds()?;
        let mut out = String::new();
        for line_index in start.line..=end.line {
            let Some(raw) = self.console_selection_line(line_index) else {
                break;
            };
            let plain = self.console_strip_colors(&raw);
            let chars: Vec<char> = plain.chars().collect();
            let left = if line_index == start.line {
                start.col.min(chars.len())
            } else {
                0
            };
            let right = if line_index == end.line {
                end.col.min(chars.len())
            } else {
                chars.len()
            };
            if right > left {
                out.extend(chars[left..right].iter());
            }
            if line_index != end.line {
                out.push('\n');
            }
        }
        (!out.is_empty()).then_some(out)
    }

    /// The only clipboard-copy path for either console presentation.
    pub(in crate::app) fn copy_console_selection(&mut self) {
        if let Some(text) = self.selected_console_text() {
            if let Err(error) = crate::clipboard::set_text(&text) {
                self.console_status = format!("CLIPBOARD ERROR: {error}");
                self.push_console_line(format!("^1{}", self.console_status));
            }
        }
    }

    pub(in crate::app) fn console_visible_range(&self) -> (usize, usize) {
        let capacity = self
            .window
            .as_ref()
            .map(|window| {
                ui::console_visible_line_capacity(window.inner_size().width, window.inner_size().height, self.console_size, self.console_scale)
            })
            .unwrap_or(1)
            .max(1);
        let layout = self.console_wrap_layout();
        let max_scroll = layout.rows.len().saturating_sub(capacity.max(1));
        let end = layout.rows.len().saturating_sub(self.console_scroll.min(max_scroll));
        (end.saturating_sub(capacity), end)
    }

    pub(in crate::app) fn reveal_console_search_match(&mut self) {
        let Some(hit) = self
            .console_search_index
            .and_then(|index| self.console_search_matches.get(index).copied())
        else {
            return;
        };
        // The floating HL2 log has its own variable-height record index.
        // Let its scroll area reveal the requested line rather than changing
        // the classic console's physical-row scroll offset.
        if self.console_hl2 {
            self.console_hl2_scroll_to = Some(hit.line);
            return;
        }
        let row_index = self.console_wrap_layout().row_for_point(ConsolePoint {
            line: hit.line,
            col: hit.start_col,
        }, false);
        let (visible_start, visible_end) = self.console_visible_range();
        if row_index >= visible_start && row_index < visible_end {
            return;
        }

        let capacity = self
            .window
            .as_ref()
            .map(|window| {
                ui::console_visible_line_capacity(window.inner_size().width, window.inner_size().height, self.console_size, self.console_scale)
            })
            .unwrap_or(1)
            .max(1);
        let centered_start = row_index.saturating_sub(capacity / 2);
        let total_rows = self.console_wrap_layout().rows.len();
        let centered_end = (centered_start + capacity).min(total_rows);
        self.console_scroll = total_rows.saturating_sub(centered_end).min(self.console_max_scroll());
    }

    pub(in crate::app) fn rebuild_console_search(&mut self, reveal: bool) {
        let previous = self
            .console_search_index
            .and_then(|index| self.console_search_matches.get(index).copied());
        let visible_start_row = self.console_visible_range().0;
        let visible_start = self.console_wrap_layout().rows.get(visible_start_row).map_or(0, |row| row.line);
        let needle = self.console_search_input.to_ascii_lowercase();
        let mut matches = Vec::new();

        if !needle.is_empty() {
            for line in 0..self.console_lines.len() {
                let Some(raw) = self.console_selection_line(line) else { continue; };
                let plain = self.console_strip_colors(&raw);
                let haystack = plain.to_ascii_lowercase();
                for (byte_start, _) in haystack.match_indices(&needle) {
                    let byte_end = byte_start + needle.len();
                    let start_col = plain[..byte_start].chars().count();
                    let end_col = start_col + plain[byte_start..byte_end].chars().count();
                    matches.push(ConsoleSearchMatch {
                        line,
                        start_col,
                        end_col,
                    });
                }
            }
        }

        self.console_search_matches = matches;
        self.console_search_index = if self.console_search_matches.is_empty() {
            None
        } else if let Some(previous) = previous {
            self.console_search_matches
                .iter()
                .position(|hit| hit.line == previous.line && hit.start_col == previous.start_col)
                .or_else(|| {
                    self.console_search_matches
                        .iter()
                        .position(|hit| hit.line >= visible_start)
                })
                .or(Some(0))
        } else {
            self.console_search_matches
                .iter()
                .position(|hit| hit.line >= visible_start)
                .or(Some(0))
        };

        if reveal {
            self.reveal_console_search_match();
        }
    }

    pub(in crate::app) fn open_console_search(&mut self) {
        if !self.console_search_open {
            if let Some(selected) = self.selected_console_text() {
                if !selected.contains('\n') && selected.chars().count() <= 128 {
                    self.console_search_input = selected;
                    self.console_search_matches.clear();
                    self.console_search_index = None;
                }
            }
            self.console_search_open = true;
            self.console_selection_anchor = None;
            self.console_selection_focus = None;
            self.console_selecting = false;
            self.rebuild_console_search(true);
        }
        self.publish_ui();
    }

    pub(in crate::app) fn step_console_search(&mut self, backwards: bool) {
        if self.console_search_matches.is_empty() {
            return;
        }
        let len = self.console_search_matches.len();
        self.console_search_index = Some(match self.console_search_index {
            Some(index) if backwards => (index + len - 1) % len,
            Some(index) => (index + 1) % len,
            None if backwards => len - 1,
            None => 0,
        });
        self.reveal_console_search_match();
    }
}

#[cfg(test)]
mod reflow_tests {
    use super::{console_colored_fragment, console_next_click_count, console_word_range, ConsolePoint, ConsoleReflow};

    #[test]
    fn console_words_use_the_same_boundaries_for_log_and_prompt() {
        assert_eq!(console_word_range("say /map mp/ffa3 now", 12), Some((9, 16)));
        assert_eq!(console_word_range("hello 世界", 7), Some((6, 8)));
        assert_eq!(console_word_range("one two", 3), None);
        assert_eq!(console_word_range("", 0), None);
        assert_eq!(console_next_click_count(false, 2), 1);
        assert_eq!(console_next_click_count(true, 1), 2);
        assert_eq!(console_next_click_count(true, 2), 3);
    }

    #[test]
    fn reflow_preserves_source_columns_and_prefers_whole_words() {
        let mut layout = ConsoleReflow { columns: 7, ..Default::default() };
        assert_eq!(layout.push("foo bar baz", 0, false), 2);
        assert_eq!((layout.rows[0].start_col, layout.rows[0].end_col), (0, 7));
        assert_eq!((layout.rows[1].start_col, layout.rows[1].end_col), (7, 11));
        assert_eq!(layout.row_for_point(ConsolePoint { line: 0, col: 7 }, false), 1);
        assert_eq!(layout.row_for_point(ConsolePoint { line: 0, col: 7 }, true), 0);
        assert_eq!(layout.push("abcdefghijk", 1, false), 2); // a word longer than a row
        assert_eq!(layout.push("", 2, false), 1); // empty messages retain one row
        let mut nwh = ConsoleReflow { columns: 3, ..Default::default() };
        assert_eq!(nwh.push("^XFF8000abcdef", 0, true), 2);
        assert_eq!((nwh.rows[1].start_col, nwh.rows[1].end_col), (3, 6));
    }

    #[test]
    fn fragments_keep_the_color_active_at_a_wrap_boundary() {
        assert_eq!(console_colored_fragment("^1hell^2oworld", 2, 7, false), "^1ll^2owo");
        assert_eq!(console_colored_fragment("^4abcdef", 0, 3, false), "^4abc");
        assert_eq!(console_colored_fragment("^XFF8000abcdefgh", 2, 5, true), "^XFF8000cde");
        assert_eq!(console_colored_fragment("^yF80Fabcdefgh", 0, 3, true), "^yF80Fabc");
        assert_eq!(console_colored_fragment("^xF80abcdef", 2, 5, false), "F80");
    }
}
