//! Source/HL2-inspired floating developer console.
//!
//! The underlying command editor/history, execution, log records and search
//! stay in App. This is exclusively an opt-in presentation; the original
//! WGPU console and its mouse hit-testing are bypassed only while con_hl2=1.
//! The HL2 renderer must NOT create an independent egui text selection; it
//! uses the same ConsolePoint and clipboard handler as the classic console.
use crate::app::console_state::{ConsolePoint, Hl2LogAnchor, Hl2LogLayout};
use crate::app::egui_menu::App;
use crate::logging::ConsoleLineKind;

const PANEL: egui::Color32 = egui::Color32::from_rgba_premultiplied(39, 43, 45, 246);
const LOG_BG: egui::Color32 = egui::Color32::from_rgb(29, 32, 33);
const EDGE: egui::Color32 = egui::Color32::from_rgb(105, 110, 111);
const LABEL: egui::Color32 = egui::Color32::from_rgb(222, 224, 221);
const DIM: egui::Color32 = egui::Color32::from_rgb(160, 168, 167);
const INPUT: egui::Color32 = egui::Color32::from_rgb(204, 209, 206);
const LOG_MIN_ROW_HEIGHT: f32 = 16.0;
const TRANSLATE_GUTTER: f32 = 21.0;
const REFLOW_BATCH: usize = 128;

fn log_text_width(width: f32, is_chat: bool) -> f32 {
    (width - if is_chat { TRANSLATE_GUTTER } else { 0.0 }).max(1.0)
}

fn log_row_height(galley: &LogGalley) -> f32 {
    galley.height().ceil().max(LOG_MIN_ROW_HEIGHT)
}

// Autocomplete is a dropdown BELOW the prompt/window. Reserve its full height
// *even when no suggestions are visible*, so Tab/typing cannot move the console.
const COMPLETION_ROW_HEIGHT: f32 = 20.0;
const COMPLETION_ROW_SPACING: f32 = 3.0;
const COMPLETION_MAX_ROWS: usize = 5;
const COMPLETION_HINT_HEIGHT: f32 = 20.0;
const COMPLETION_FRAME_PADDING: f32 = 12.0;
const COMPLETION_DROPDOWN_GAP: f32 = 7.0;
const COMPLETION_VIEWPORT_SLACK: f32 = 6.0;
const COMPLETION_MAX_RESERVE: f32 = COMPLETION_DROPDOWN_GAP
    + COMPLETION_FRAME_PADDING
    + COMPLETION_MAX_ROWS as f32 * (COMPLETION_ROW_HEIGHT + COMPLETION_ROW_SPACING)
    + COMPLETION_HINT_HEIGHT + COMPLETION_VIEWPORT_SLACK;

fn completion_height(rows: usize, show_hint: bool) -> f32 {
    COMPLETION_FRAME_PADDING + rows as f32 * (COMPLETION_ROW_HEIGHT + COMPLETION_ROW_SPACING)
        + if show_hint { COMPLETION_HINT_HEIGHT } else { 0.0 }
}

fn completion_rows_that_fit(free_height: f32, show_hint: bool) -> usize {
    let overhead = completion_height(0, show_hint);
    ((free_height - overhead).max(0.0) / (COMPLETION_ROW_HEIGHT + COMPLETION_ROW_SPACING))
        .floor().min(COMPLETION_MAX_ROWS as f32) as usize
}

/// Reserve a persistent strip BELOW the floating window. This is used for
/// both header dragging and all edge/corner resize limits, regardless of whether
/// autocomplete is currently shown. On tiny viewports use whatever can remain
/// after the minimum console height; suggestions then show fewer rows or hide.
fn console_work_area(viewport: egui::Rect) -> egui::Rect {
    let min_console_height = 220.0_f32.min(viewport.height());
    let reserve = COMPLETION_MAX_RESERVE.min((viewport.height() - min_console_height).max(0.0));
    egui::Rect::from_min_max(
        viewport.min, egui::pos2(viewport.right(), viewport.bottom() - reserve),
    )
}

/// One-way dropdown placement: always below the actual window bottom, NEVER
/// flipped above the prompt, and never outside the current viewport. The
/// reserved work-area margin normally fits all five rows (with ARGUMENT hint).
fn completion_popup_geometry(
    window: egui::Rect, prompt: egui::Rect, viewport: egui::Rect,
    count: usize, hint: bool,
) -> Option<(egui::Rect, usize)> {
    if count == 0 || prompt.width() <= 0.0 || viewport.width() <= 0.0 { return None; }
    let top = window.bottom() + COMPLETION_DROPDOWN_GAP;
    let available_height = (viewport.bottom() - COMPLETION_VIEWPORT_SLACK - top).max(0.0);
    let rows = count.min(completion_rows_that_fit(available_height, hint));
    if rows == 0 { return None; }
    let width = prompt.width().min(460.0).min(viewport.width());
    let x = prompt.left().clamp(viewport.left(), viewport.right() - width);
    let popup = egui::Rect::from_min_size(
        egui::pos2(x, top), egui::vec2(width, completion_height(rows, hint)),
    );
    debug_assert!(popup.top() > window.bottom() && popup.bottom() <= viewport.bottom());
    Some((popup, rows))
}


fn kind_color(kind: ConsoleLineKind) -> egui::Color32 {
    match kind {
        ConsoleLineKind::Error => egui::Color32::from_rgb(248, 105, 95),
        ConsoleLineKind::CommandEcho | ConsoleLineKind::TeamChatCommandEcho =>
            egui::Color32::from_rgb(219, 189, 139),
        ConsoleLineKind::NotifyMention | ConsoleLineKind::TeamChatMention =>
            egui::Color32::from_rgb(135, 211, 224),
        ConsoleLineKind::NotifyVote => egui::Color32::from_rgb(243, 186, 112),
        ConsoleLineKind::NotifyConnect => egui::Color32::from_rgb(171, 205, 139),
        ConsoleLineKind::Normal | ConsoleLineKind::TeamChat => log_default_color(),
    }
}

fn log_default_color() -> egui::Color32 {
    // Use the regular console's configurable palette, except when its light
    // theme text would be dark on the fixed dark HL2 log background.
    let [r, g, b] = crate::palette::Token::HudConsoleText.current_rgb();
    if crate::palette::is_light() && (u32::from(r) * 2126 + u32::from(g) * 7152 + u32::from(b) * 722) < 1_280_000 {
        LABEL
    } else {
        egui::Color32::from_rgb(r, g, b)
    }
}

fn console_rgb([r, g, b, a]: [f32; 4]) -> egui::Color32 {
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    egui::Color32::from_rgba_unmultiplied(byte(r), byte(g), byte(b), byte(a))
}

/// Recognize the visible timestamp, including its separator space, without
/// adding any characters to the shared logical record.
fn timestamp_columns(text: &str) -> usize {
    let b = text.as_bytes();
    if b.len() >= 11 && b[0] == b'[' && b[3] == b':' && b[6] == b':'
        && b[9] == b']' && b[10] == b' '
        && [1, 2, 4, 5, 7, 8].iter().all(|&i| b[i].is_ascii_digit())
    { 11 } else { 0 }
}

/// Build the same visible character stream as classic console selection.
/// Numeric colors reuse the classic table (including ^8 and ^9). RGB
/// escapes are accepted only in the same verified NWH sessions as copy/find.
fn console_line_job(line: &str, kind: ConsoleLineKind, width: f32, allow_hex: bool) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    let mut active = kind_color(kind);
    let font = egui::FontId::monospace(12.0);
    let mut remaining = line;
    // Legacy unmarked timestamps still receive the classic gray tone.
    if timestamp_columns(remaining) != 0 {
        job.append(&remaining[..10], 0.0, egui::TextFormat {
            font_id: font.clone(), color: console_rgb(crate::ui::color_code('9', 1.0).unwrap()), ..Default::default()
        });
        remaining = &remaining[10..];
    }
    while !remaining.is_empty() {
        let n = remaining.find('^').unwrap_or(remaining.len());
        if n > 0 {
            job.append(&remaining[..n], 0.0, egui::TextFormat {
                font_id: font.clone(), color: active, ..Default::default()
            });
            remaining = &remaining[n..];
        }
        if remaining.starts_with('^') {
            let bytes = remaining.as_bytes();
            let escape = if allow_hex {
                crate::nwh_colors::parse_hex_escape(bytes, 0, 1.0)
                    .filter(|(skip, _)| remaining.is_char_boundary(*skip))
            } else { None };
            let escape = escape.or_else(|| bytes.get(1)
                .and_then(|&code| crate::ui::color_code(code as char, 1.0))
                .map(|color| (2, color)));
            if let Some((skip, color)) = escape {
                active = console_rgb(color);
                remaining = &remaining[skip..];
                continue;
            }
            job.append("^", 0.0, egui::TextFormat {
                font_id: font.clone(), color: active, ..Default::default()
            });
            remaining = &remaining[1..];
        }
    }
    job.wrap.max_width = width;
    job.wrap.max_rows = usize::MAX;
    job.wrap.break_anywhere = false;
    job
}

/// The timestamp is a fixed first-row gutter, while the message is a normal
/// wrapped galley. Both still represent one logical record for search/copy.
struct LogGalley {
    timestamp: Option<std::sync::Arc<egui::Galley>>,
    body: std::sync::Arc<egui::Galley>,
    indent: f32,
    prefix_cols: usize,
}

impl LogGalley {
    fn layout(ui: &egui::Ui, job: egui::text::LayoutJob) -> Self {
        let prefix_cols = timestamp_columns(&job.text);
        ui.fonts_mut(|fonts| {
            if prefix_cols != 0 {
                let mut prefix = egui::text::LayoutJob::default();
                let mut body = egui::text::LayoutJob::default();
                body.wrap = job.wrap.clone();
                for section in &job.sections {
                    let start = section.byte_range.start.0;
                    let end = section.byte_range.end.0;
                    if start < prefix_cols {
                        prefix.append(&job.text[start..end.min(prefix_cols)], 0.0, section.format.clone());
                    }
                    if end > prefix_cols {
                        body.append(&job.text[start.max(prefix_cols)..end], 0.0, section.format.clone());
                    }
                }
                let timestamp = fonts.layout_job(prefix);
                let indent = timestamp.size().x.max(timestamp.pos_from_cursor(egui::text::CCursor::new(prefix_cols)).left());
                // A very narrow viewport must still have room for actual text.
                if job.wrap.max_width - indent >= 12.0 {
                    body.wrap.max_width -= indent;
                    return Self { timestamp: Some(timestamp), body: fonts.layout_job(body), indent, prefix_cols };
                }
            }
            Self { timestamp: None, body: fonts.layout_job(job), indent: 0.0, prefix_cols: 0 }
        })
    }

    fn height(&self) -> f32 {
        self.body.size().y.max(self.timestamp.as_ref().map_or(0.0, |g| g.size().y))
    }

    fn len(&self) -> usize { self.prefix_cols + self.body.text().chars().count() }

    fn body_origin(&self, origin: egui::Pos2) -> egui::Pos2 {
        origin + egui::vec2(self.indent, 0.0)
    }

    fn column_at(&self, pos: egui::Vec2) -> usize {
        if let Some(timestamp) = &self.timestamp {
            if pos.x < self.indent && pos.y < timestamp.size().y {
                return timestamp.cursor_from_pos(pos).index.0.min(self.prefix_cols);
            }
        }
        self.prefix_cols + self.body.cursor_from_pos(pos - egui::vec2(self.indent, 0.0)).index.0
    }
}

/// Selection coordinates are character offsets into logical records, not
/// virtualized widget positions. One normalized range works for both views.
fn selected_columns(
    bounds: Option<(ConsolePoint, ConsolePoint)>, row: usize, length: usize,
) -> Option<(usize, usize)> {
    let (start, end) = bounds?;
    if row < start.line || row > end.line { return None; }
    let left = if row == start.line { start.col.min(length) } else { 0 };
    let right = if row == end.line { end.col.min(length) } else { length };
    (left < right).then_some((left, right))
}

/// Paint a logical character interval across every wrapped visual row.
/// A single x-to-x rectangle cannot represent a selection spanning a wrap.
fn for_each_log_range_rect(
    galley: &egui::Galley, origin: egui::Pos2,
    start: usize, end: usize, mut visit: impl FnMut(egui::Rect),
) {
    let mut col = 0;
    for row in &galley.rows {
        let row_end = col + row.glyphs.len();
        let left = start.max(col);
        let right = end.min(row_end);
        if left < right {
            let first = row.glyphs[left - col].logical_rect();
            let last = row.glyphs[right - col - 1].logical_rect();
            let rect = first.union(last).translate(origin.to_vec2() + row.pos.to_vec2());
            visit(rect);
        }
        // A hard newline is a character, but a soft wrap isn't.
        col = row_end + usize::from(row.ends_with_newline);
        if col >= end { break; }
    }
}

fn paint_log_range(
    painter: &egui::Painter, galley: &LogGalley, origin: egui::Pos2,
    start: usize, end: usize, color: egui::Color32,
) {
    if let Some(timestamp) = &galley.timestamp {
        for_each_log_range_rect(timestamp, origin, start, end.min(galley.prefix_cols), |rect| {
            painter.rect_filled(rect, 0.0, color);
        });
    }
    for_each_log_range_rect(&galley.body, galley.body_origin(origin),
        start.saturating_sub(galley.prefix_cols), end.saturating_sub(galley.prefix_cols), |rect| {
            painter.rect_filled(rect, 0.0, color);
        });
}

/// Map a displayed galley hit to shared (line, character) coordinates. Using
/// the actual laid-out glyph positions avoids inaccurate x / fixed-width
/// guesses on DPI scaling and Unicode text.
fn galley_point(
    line: usize, galley: &LogGalley, origin: egui::Pos2, pointer: egui::Pos2,
) -> ConsolePoint {
    ConsolePoint {
        line,
        col: galley.column_at(pointer - origin),
    }
}

/// Layout uses the same display string and formatting for both measurement
/// and painting. Keep atlas-owned galleys only within this egui pass.
fn log_galley(app: &App, ui: &egui::Ui, index: usize, width: f32) -> LogGalley {
    let kind = app.console_line_kinds.get(index).copied().unwrap_or_default();
    let is_chat = app.console_chat_ids.get(index).is_some_and(Option::is_some);
    let display = app.console_selection_line(index).unwrap_or_default();
    let job = console_line_job(&display, kind, log_text_width(width, is_chat), app.console_nwh_hex_colors());
    LogGalley::layout(ui, job)
}

fn measure_log_row(app: &App, ui: &egui::Ui, layout: &mut Hl2LogLayout, index: usize) {
    if layout.needs_measurement(index) {
        let galley = log_galley(app, ui, index, layout.width);
        layout.set_height(index, log_row_height(&galley));
    }
}

fn caret_y(galley: &LogGalley, col: usize) -> f32 {
    let padding = (log_row_height(galley) - galley.height()) * 0.5;
    if col < galley.prefix_cols { return padding; }
    let mut cursor = egui::text::CCursor::new(col.min(galley.len()) - galley.prefix_cols);
    cursor.prefer_next_row = true;
    galley.body.pos_from_cursor(cursor).top() + padding
}

fn log_anchor_at(galley: &LogGalley, line: usize, y: f32) -> Hl2LogAnchor {
    let y = y.clamp(0.0, (log_row_height(galley) - 0.01).max(0.0));
    let padding = (log_row_height(galley) - galley.height()) * 0.5;
    let col = galley.column_at(egui::vec2(0.0, y - padding));
    Hl2LogAnchor { line, col, inset: y - caret_y(galley, col) }
}

/// Row data is kept only for visible (virtualized) rows, never the whole log.
type VisibleLogRow = (usize, egui::Rect, LogGalley, egui::Pos2);

/// Keep the complete floating console on the current egui viewport, including
/// when a stored rectangle is restored after changing resolution or DPI scale.
fn clamp_console_rect(saved: [f32; 4], viewport: egui::Rect) -> [f32; 4] {
    let available_w = viewport.width().max(1.0);
    let available_h = viewport.height().max(1.0);
    let width = saved[2].clamp(360.0_f32.min(available_w), available_w);
    let height = saved[3].clamp(220.0_f32.min(available_h), available_h);
    let x = saved[0].clamp(viewport.left(), viewport.right() - width);
    let y = saved[1].clamp(viewport.top(), viewport.bottom() - height);
    [x, y, width, height]
}

/// Resize only from an explicit pointer drag on a console border. In particular,
/// text width, log content, autocompletion, and repaint frequency must NEVER
/// affect the persisted rectangle.
fn resize_console_rect(
    saved: [f32; 4], delta: egui::Vec2, horizontal: i8, vertical: i8,
    viewport: egui::Rect,
) -> [f32; 4] {
    let mut rect = egui::Rect::from_min_size(
        egui::pos2(saved[0], saved[1]), egui::vec2(saved[2], saved[3]),
    );
    let min_w = 360.0_f32.min(viewport.width());
    let min_h = 220.0_f32.min(viewport.height());
    if horizontal < 0 {
        rect.min.x = (rect.min.x + delta.x).clamp(viewport.left(), rect.max.x - min_w);
    } else if horizontal > 0 {
        rect.max.x = (rect.max.x + delta.x).clamp(rect.min.x + min_w, viewport.right());
    }
    if vertical < 0 {
        rect.min.y = (rect.min.y + delta.y).clamp(viewport.top(), rect.max.y - min_h);
    } else if vertical > 0 {
        rect.max.y = (rect.max.y + delta.y).clamp(rect.min.y + min_h, viewport.bottom());
    }
    [rect.left(), rect.top(), rect.width(), rect.height()]
}

// The visible border is OUTSIDE the window's inner-margin content Ui.
// Keep hit targets centered on that border, not on ui.max_rect(): the old
// version forced the mouse about 8 points inside before resizing worked.
const RESIZE_BORDER_OUTSIDE: f32 = 5.0;
const RESIZE_BORDER_INSIDE: f32 = 5.0;
const RESIZE_CORNER: f32 = 18.0;

type ResizeGrip = (&'static str, i8, i8, egui::Rect);

fn console_resize_hit_rects(rect: egui::Rect) -> [ResizeGrip; 8] {
    let outside = RESIZE_BORDER_OUTSIDE;
    let inside = RESIZE_BORDER_INSIDE;
    let corner = RESIZE_CORNER;
    let left = rect.left();
    let right = rect.right();
    let top = rect.top();
    let bottom = rect.bottom();
    [
        // Corners have their own larger targets, including the actual corners.
        ("nw", -1, -1, egui::Rect::from_min_max(
            egui::pos2(left - outside, top - outside),
            egui::pos2(left + corner, top + corner),
        )),
        ("ne", 1, -1, egui::Rect::from_min_max(
            egui::pos2(right - corner, top - outside),
            egui::pos2(right + outside, top + corner),
        )),
        ("sw", -1, 1, egui::Rect::from_min_max(
            egui::pos2(left - outside, bottom - corner),
            egui::pos2(left + corner, bottom + outside),
        )),
        ("se", 1, 1, egui::Rect::from_min_max(
            egui::pos2(right - corner, bottom - corner),
            egui::pos2(right + outside, bottom + outside),
        )),
        // Edge strips straddle the FRAME stroke, not its inset content area.
        // Exclude corner zones so diagonal grabs always win in corners.
        ("w", -1, 0, egui::Rect::from_min_max(
            egui::pos2(left - outside, top + corner),
            egui::pos2(left + inside, bottom - corner),
        )),
        ("e", 1, 0, egui::Rect::from_min_max(
            egui::pos2(right - inside, top + corner),
            egui::pos2(right + outside, bottom - corner),
        )),
        ("n", 0, -1, egui::Rect::from_min_max(
            egui::pos2(left + corner, top - outside),
            egui::pos2(right - corner, top + inside),
        )),
        ("s", 0, 1, egui::Rect::from_min_max(
            egui::pos2(left + corner, bottom - inside),
            egui::pos2(right - corner, bottom + outside),
        )),
    ]
}

/// Each border section has a transparent foreground Area the exact size of its
/// hitbox. Using the window's inner `Ui` clipped these targets to the padding;
/// using ONE large foreground Area would instead steal input from the log and
/// command prompt. Separate thin Areas avoid both problems.
fn console_resize_grip(ctx: &egui::Context, window_rect: egui::Rect) -> Option<(i8, i8, egui::Vec2)> {
    let mut active = None;
    for (name, horizontal, vertical, hit) in console_resize_hit_rects(window_rect) {
        let cursor = match (horizontal, vertical) {
            (-1, -1) | (1, 1) => egui::CursorIcon::ResizeNwSe,
            (1, -1) | (-1, 1) => egui::CursorIcon::ResizeNeSw,
            (0, _) => egui::CursorIcon::ResizeVertical,
            _ => egui::CursorIcon::ResizeHorizontal,
        };
        let response = egui::Area::new(egui::Id::new(("hl2_console_resize", name)))
            .order(egui::Order::Foreground)
            .fixed_pos(hit.min)
            .constrain(false)
            .sense(egui::Sense::hover())
            .show(ctx, |ui| {
                ui.allocate_exact_size(hit.size(), egui::Sense::drag()).1
            })
            .inner;
        if response.hovered() || response.dragged() {
            ctx.set_cursor_icon(cursor);
        }
        if response.dragged() {
            active = Some((horizontal, vertical, ctx.input(|i| i.pointer.delta())));
        }
    }
    active
}

impl App {
    pub(in crate::app) fn egui_hl2_console(&mut self, ctx: &egui::Context) {
        self.chat_translation.emoji_font.poll(ctx);
        self.chat_translation.request_console_font(&self.console_input, &self.base, self.game.as_deref());
        self.chat_translation.request_console_font(&self.console_search_input, &self.base, self.game.as_deref());
        self.ensure_chat_translation_fonts(ctx);
        // Keep a small inset so even the resize edges remain reachable.
        let viewport = ctx.content_rect().shrink(5.0);
        let work_area = console_work_area(viewport);
        let [x, y, width, height] = clamp_console_rect(self.console_hl2_rect, work_area);
        let mut close_requested = false;
        let mut header_drag = egui::Vec2::ZERO;
        // Completion is painted over the log INSIDE the window; it never gets
        // its own top-level Area and cannot extend beyond the log/frame.
        // Autocomplete must never affect the window's content height or width.
        let (suggestions, _, hint) = self.console_suggest_snapshot();
        // Use a truly fixed rectangle. `default_rect` is only an initial size:
        // egui will otherwise enlarge it to fit greedy child layouts, and the
        // old feedback loop saved that incidental growth on every repaint.
        let window_rect = egui::Rect::from_min_size(
            egui::pos2(x, y), egui::vec2(width, height),
        );
        let mut prompt_rect = None;
        let scroll_to = self.console_hl2_scroll_to.take();
        let page_delta = std::mem::take(&mut self.console_hl2_page_delta);
        egui::Window::new("Console")
            .id(egui::Id::new("dinurdo_hl2_console"))
            .title_bar(false)
            .collapsible(false)
            .fixed_rect(window_rect)
            .constrain_to(work_area)
            .frame(egui::Frame::new().fill(PANEL)
                .stroke(egui::Stroke::new(1.0, EDGE))
                .inner_margin(egui::Margin::same(8)))
            .show(ctx, |ui| {
                ui.style_mut().spacing.item_spacing = egui::vec2(4.0, 3.0);
                // A single drag target covers the *entire unused header*, not
                // just the title text. Place the two real buttons first in an
                // RTL row, then allocate ALL remaining width as the drag area.
                // This keeps the header clickable without stealing Clear/X.
                ui.horizontal(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("×").on_hover_text("Close console").clicked() {
                            close_requested = true;
                        }
                        if ui.small_button("Clear").clicked() {
                            self.clear_console_output();
                        }
                        let (header_rect, drag) = ui.allocate_exact_size(
                            egui::vec2(ui.available_width().max(1.0), 20.0),
                            egui::Sense::drag(),
                        );
                        let drag = drag.on_hover_cursor(egui::CursorIcon::Grab);
                        if drag.dragged() {
                            header_drag += ui.input(|i| i.pointer.delta());
                        }
                        // Paint within the fixed drag target; neither a long
                        // status nor the label can alter window geometry.
                        let painter = ui.painter().with_clip_rect(header_rect);
                        let title = painter.layout_no_wrap(
                            "Developer Console".to_owned(),
                            egui::FontId::proportional(14.0), LABEL,
                        );
                        let title_pos = egui::pos2(
                            header_rect.left(),
                            header_rect.center().y - title.size().y * 0.5,
                        );
                        let status_x = title_pos.x + title.size().x + 10.0;
                        painter.galley(title_pos, title, LABEL);
                        if !self.console_status.is_empty() {
                            painter.text(
                                egui::pos2(status_x, header_rect.center().y),
                                egui::Align2::LEFT_CENTER,
                                &self.console_status,
                                egui::FontId::proportional(12.0), DIM,
                            );
                        }
                    });
                });
                ui.separator();
                if self.console_search_open {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("FIND:").monospace().color(DIM));
                        // Keyboard focus intentionally stays with the shared
                        // console search editor, not a second egui TextEdit.
                        ui.label(egui::RichText::new(format!("{}|", self.console_search_input))
                            .monospace().color(LABEL));
                        ui.label(egui::RichText::new(format!("{} matches", self.console_search_matches.len()))
                            .color(DIM).small());
                        if ui.small_button("Prev").clicked() {
                            self.step_console_search(true);
                        }
                        if ui.small_button("Next").clicked() {
                            self.step_console_search(false);
                        }
                        if ui.small_button("×").on_hover_text("Close search").clicked() {
                            self.console_search_open = false;
                        }
                    });
                }
                // The log always fills the same space regardless of whether
                // autocomplete is visible, preventing Tab from resizing it.
                let log_height = (ui.available_height() - 45.0).max(65.0);
                let mut reveal_path = None;
                let mut chat_action = None;
                let mut toggle_chat = None;
                // Egui is only the painter/window layout here. The classic
                // ConsolePoint selection and Ctrl+C path own all text state.
                // Individual selectable labels cannot select across virtual
                // rows and steal Ctrl+C, so draw rows and hit-test ourselves.
                let mut visible_rows: Vec<VisibleLogRow> = Vec::new();
                let selection = self.console_selection_bounds();
                let log_result = egui::Frame::new()
                    .fill(LOG_BG)
                    .stroke(egui::Stroke::new(1.0, EDGE))
                    .inner_margin(egui::Margin::symmetric(6, 5))
                    .show(ui, |ui| {
                        // Reserve the scrollbar's full width before measuring.
                        // A floating bar with a fixed allocation avoids the
                        // animated solid-bar width changing the wrap key.
                        ui.spacing_mut().item_spacing.y = 0.0;
                        let style = &mut ui.spacing_mut().scroll;
                        style.floating_allocated_width = style.bar_width + style.bar_inner_margin + style.bar_outer_margin;
                        style.floating = true;
                        let width = (ui.available_width() - ui.spacing().scroll.allocated_width() - 1.0)
                            .floor().max(1.0);
                        let pixels_per_point = ui.ctx().pixels_per_point();
                        let count = self.console_lines.len();
                        let allow_hex_colors = self.console_nwh_hex_colors();
                        let mut layout = std::mem::take(&mut self.console_hl2_layout);
                        layout.sync_count(count, LOG_MIN_ROW_HEIGHT);
                        if layout.width != width || layout.pixels_per_point != pixels_per_point
                            || layout.allow_hex_colors != allow_hex_colors || layout.font_refresh_frames > 0
                        {
                            layout.invalidate_metrics();
                            layout.width = width;
                            layout.pixels_per_point = pixels_per_point;
                            layout.allow_hex_colors = allow_hex_colors;
                            layout.font_refresh_frames = layout.font_refresh_frames.saturating_sub(1);
                        }
                        let search_line = scroll_to.filter(|&line| line < count);
                        let focus = search_line.or(layout.anchor.map(|a| a.line))
                            .unwrap_or(count.saturating_sub(1)).min(count.saturating_sub(1));
                        // All rows that could intersect this viewport must be
                        // exact, including when a search centers a distant hit.
                        // Each record is at least LOG_MIN_ROW_HEIGHT tall.
                        let radius = (log_height / LOG_MIN_ROW_HEIGHT).ceil() as usize + 2;
                        for index in focus.saturating_sub(radius)..(focus + radius + 1).min(count) {
                            measure_log_row(self, ui, &mut layout, index);
                        }
                        // Also measure the tail in case the target is clamped
                        // to the bottom (e.g. a resize makes the viewport taller).
                        for index in count.saturating_sub(radius)..count {
                            measure_log_row(self, ui, &mut layout, index);
                        }
                        // Background work is bounded even while the user is
                        // dragging the resize grip. Unmeasured offscreen rows
                        // keep their previous height until their turn comes.
                        for _ in 0..REFLOW_BATCH {
                            let Some(index) = layout.next_stale() else { break; };
                            measure_log_row(self, ui, &mut layout, index);
                        }
                        if layout.next_stale().is_some() || layout.font_refresh_frames > 0 {
                            ui.ctx().request_repaint();
                        }
                        layout.sync_offsets();
                        let total_height = layout.offset(count);
                        let max_offset = (total_height - log_height).max(0.0);
                        let target_offset = if let Some(line) = search_line {
                            let galley = log_galley(self, ui, line, width);
                            let col = self.console_search_index.and_then(|i| self.console_search_matches.get(i))
                                .filter(|hit| hit.line == line).map_or(0, |hit| hit.start_col);
                            layout.offset(line) + caret_y(&galley, col) - log_height * 0.5
                        } else if let Some(anchor) = layout.anchor.filter(|a| a.line < count) {
                            let galley = log_galley(self, ui, anchor.line, width);
                            let local = (caret_y(&galley, anchor.col) + anchor.inset)
                                .clamp(0.0, (layout.height(anchor.line) - 0.01).max(0.0));
                            layout.offset(anchor.line) + local
                        } else {
                            max_offset
                        };
                        let desired_offset = target_offset.clamp(0.0, max_offset);
                        // The logical anchor owns bottom following and reflow
                        // correction; native egui still handles wheel and bar input.
                        let scroll = egui::ScrollArea::vertical()
                            .id_salt("hl2_console_log")
                            .max_height(log_height)
                            .min_scrolled_height(log_height)
                            .auto_shrink([false, false])
                            .content_margin(egui::Margin::same(0))
                            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
                            .vertical_scroll_offset(desired_offset)
                            .animated(false);
                        let result = scroll.show_viewport(ui, |ui, viewport| {
                            let start = if count == 0 { 0 } else { layout.row_at(viewport.min.y) };
                            let end = if count == 0 { 0 } else {
                                (layout.row_at(viewport.max.y) + 1).min(count)
                            };
                            ui.add_space(layout.offset(start));
                            let range = start..end;
                            if page_delta != 0 {
                                ui.scroll_with_delta(egui::vec2(0.0, page_delta as f32 * 16.0));
                            }
                            let primary_down = ui.input(|i| i.pointer.primary_down());
                            let pointer = ui.input(|i| i.pointer.interact_pos());
                            if self.console_selecting && primary_down {
                                // Continue dragging across the top/bottom of
                                // the virtual list, including offscreen rows.
                                if let Some(pointer) = pointer {
                                    let clip = ui.clip_rect();
                                    if pointer.y <= clip.top() + 8.0 {
                                        ui.scroll_with_delta(egui::vec2(0.0, 16.0));
                                        ui.ctx().request_repaint();
                                    } else if pointer.y >= clip.bottom() - 8.0 {
                                        ui.scroll_with_delta(egui::vec2(0.0, -16.0));
                                        ui.ctx().request_repaint();
                                    }
                                }
                            }
                            for index in range {
                                let Some(line) = self.console_lines.get(index) else { continue; };
                                let kind = self.console_line_kinds.get(index).copied().unwrap_or_default();
                                let chat_id = self.console_chat_ids.get(index).copied().flatten()
                                    .filter(|&id| self.chat_translation.has_message(id));
                                let translated = chat_id.and_then(|id| self.console_chat_translation_line(line, id));
                                let display = translated.as_deref().unwrap_or(line);
                                self.chat_translation.request_console_font(display, &self.base, self.game.as_deref());
                                // Reserve a stable gutter on chat records even
                                // if their live Aa control is not available.
                                let is_chat = self.console_chat_ids.get(index).is_some_and(Option::is_some);
                                let text_width = log_text_width(width, is_chat);
                                let job = console_line_job(display, kind, text_width, allow_hex_colors);
                                let galley = LogGalley::layout(ui, job);
                                let row_height = layout.height(index);
                                let (rect, _) = ui.allocate_exact_size(
                                    egui::vec2(width, row_height),
                                    egui::Sense::hover(),
                                );
                                // Explicit per-record id: otherwise the widget
                                // identity changes as the virtualized range moves.
                                let response = ui.interact(
                                    rect, ui.id().with(("hl2_log_row", index)),
                                    egui::Sense::click_and_drag(),
                                ).on_hover_cursor(egui::CursorIcon::Text);
                                let origin = egui::pos2(rect.left(), rect.center().y - galley.height() * 0.5);
                                let clip = ui.clip_rect().intersect(rect);
                                let painter = ui.painter().with_clip_rect(clip);
                                let text_clip = clip.intersect(egui::Rect::from_min_max(
                                    rect.min, egui::pos2(rect.left() + text_width, rect.bottom()),
                                ));
                                let text_painter = painter.with_clip_rect(text_clip);
                                if self.console_demo_source.get(index).is_some_and(|source| source.is_some()) {
                                    painter.rect_filled(rect, 0.0,
                                        egui::Color32::from_rgba_unmultiplied(133, 35, 44, 32));
                                    painter.rect_filled(egui::Rect::from_min_size(
                                        egui::pos2(rect.left() + 1.0, rect.top()),
                                        egui::vec2(2.0, rect.height()),
                                    ), 0.0, egui::Color32::from_rgb(190, 69, 78));
                                }
                                // Show current search hit(s) underneath the
                                // shared selection; navigation moves this list.
                                let hits = &self.console_search_matches;
                                let first = hits.partition_point(|hit| hit.line < index);
                                for hit in hits[first..].iter().take_while(|hit| hit.line == index) {
                                    paint_log_range(&text_painter, &galley, origin,
                                        hit.start_col, hit.end_col, egui::Color32::from_rgb(99, 84, 46));
                                }
                                if let Some((left, right)) = selected_columns(
                                    selection, index, galley.len(),
                                ) {
                                    paint_log_range(&text_painter, &galley, origin,
                                        left, right, egui::Color32::from_rgb(68, 107, 146));
                                }
                                if let Some(timestamp) = &galley.timestamp {
                                    text_painter.galley(origin, timestamp.clone(), log_default_color());
                                }
                                self.chat_translation.emoji_font.paint(&text_painter, galley.body_origin(origin), galley.body.clone(), log_default_color(),
                                    &self.base, self.game.as_deref());
                                let mut toggled_this_row = false;
                                if let Some(id) = chat_id {
                                    if let Some(checked) = self.console_chat_translate_checked(id) {
                                        let edge = 13.0;
                                        let square = egui::Rect::from_min_size(
                                            egui::pos2(rect.right() - edge - 4.0, rect.top() + (LOG_MIN_ROW_HEIGHT - edge) * 0.5),
                                            egui::vec2(edge, edge),
                                        );
                                        let toggle = ui.interact(square,
                                            ui.id().with(("hl2_translate", index)), egui::Sense::click());
                                        if checked {
                                            painter.rect_filled(square, 1.0,
                                                egui::Color32::from_rgba_unmultiplied(42, 150, 171, 70));
                                        }
                                        painter.rect_stroke(square, 1.0, egui::Stroke::new(1.0,
                                            if checked { egui::Color32::from_rgb(109, 220, 230) } else { DIM }),
                                            egui::StrokeKind::Inside);
                                        painter.text(square.center(), egui::Align2::CENTER_CENTER, "Aa",
                                            egui::FontId::monospace(9.0),
                                            if checked { egui::Color32::from_rgb(109, 220, 230) } else { DIM });
                                        if toggle.on_hover_text("Toggle automatic translation for this player").clicked() {
                                            toggled_this_row = true;
                                            toggle_chat = Some(id);
                                        }
                                    }
                                }
                                if !toggled_this_row && response.clicked() {
                                    if let Some(pointer) = response.interact_pointer_pos() {
                                        let point = galley_point(index, &galley, origin, pointer);
                                        self.begin_console_selection(point);
                                        self.finish_console_selection();
                                    }
                                } else if response.drag_started() {
                                    // Anchor at mouse-down, not at the delayed
                                    // drag threshold position.
                                    if let Some(pointer) = ui.input(|i| i.pointer.press_origin()) {
                                        self.begin_console_selection(galley_point(index, &galley, origin, pointer));
                                    }
                                }
                                let path_target = self.console_path_links.get(index)
                                    .and_then(|links| links.first()).map(|link| link.target.clone());
                                // Filtered or translated: the received text on hover.
                                // egui is local only; the stream output never has it.
                                let response = match chat_id.and_then(|id| self.console_chat_original(id)) {
                                    Some(original) if !response.context_menu_opened() => response.on_hover_text(original),
                                    _ => response,
                                };
                                response.context_menu(|ui| {
                                    if ui.add_enabled(self.selected_console_text().is_some(),
                                        egui::Button::new("Copy selected text"))
                                        .clicked()
                                    {
                                        self.copy_console_selection();
                                        ui.close();
                                    }
                                    if ui.button("Select all").clicked() {
                                        self.select_all_console();
                                        ui.close();
                                    }
                                    if chat_id.is_some() || path_target.is_some() {
                                        ui.separator();
                                    }
                                    if let Some(id) = chat_id {
                                        if let Some(action) = self.chat_translation_menu(ui, id) {
                                            chat_action = Some(action);
                                            ui.close();
                                        }
                                    }
                                    if let Some(target) = &path_target {
                                        if chat_id.is_some() { ui.separator(); }
                                        if ui.button("Reveal linked file").clicked() {
                                            reveal_path = Some(target.clone());
                                            ui.close();
                                        }
                                    }
                                });
                                visible_rows.push((index, rect, galley, origin));
                            }
                            // Give the scrollbar the complete virtual height
                            // without allocating widgets for offscreen records.
                            ui.set_min_height(total_height);
                        });
                        // egui applies wheel/bar input after painting. Store
                        // the resulting viewport, not the one from before input.
                        let final_offset = result.state.offset.y.max(0.0);
                        let final_max = (total_height - result.inner_rect.height()).max(0.0);
                        layout.anchor = if count == 0 || final_offset >= final_max - 0.5 {
                            None
                        } else if search_line.is_none() && layout.anchor.is_some()
                            && (final_offset - target_offset).abs() < 0.01
                        {
                            // Retain the original character even if widening
                            // moved it into an earlier visual row. A subsequent
                            // narrowing can then restore its original position.
                            layout.anchor
                        } else {
                            let line = layout.row_at(final_offset);
                            let galley = log_galley(self, ui, line, width);
                            Some(log_anchor_at(&galley, line, final_offset - layout.offset(line)))
                        };
                        if (final_offset - desired_offset).abs() > 0.5 {
                            ui.ctx().request_repaint();
                        }
                        self.console_hl2_layout = layout;
                    });
                // The active drag can travel across rows that are different
                // widgets or past the clipped viewport. Choose the nearest
                // visible record, then let the next scroll frame extend it.
                if self.console_selecting {
                    if ctx.input(|i| i.pointer.primary_down()) {
                        if let Some(pointer) = ctx.input(|i| i.pointer.interact_pos()) {
                            if !visible_rows.is_empty() {
                                let candidate = visible_rows.iter().min_by(|a, b| {
                                    let distance = |row: &VisibleLogRow| {
                                        if pointer.y < row.1.top() { row.1.top() - pointer.y }
                                        else { (pointer.y - row.1.bottom()).max(0.0) }
                                    };
                                    distance(a).total_cmp(&distance(b))
                                });
                                if let Some((line, _, galley, origin)) = candidate {
                                    self.console_selection_focus = Some(galley_point(*line, galley, *origin, pointer));
                                }
                            }
                        }
                    } else {
                        self.finish_console_selection();
                    }
                }
                // Keep the scrollframe a fixed-height element, even when rows
                // are empty, so its content never resizes the floating panel.
                let _ = log_result;
                if let Some(target) = reveal_path {
                    let _ = self.reveal_console_path(&target);
                }
                if let Some(action) = chat_action {
                    self.apply_chat_menu_action(action);
                }
                if let Some(id) = toggle_chat {
                    self.toggle_console_chat_translate(id);
                }
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(">").monospace().color(DIM));
                    // Raw winit console input remains the only text editor.
                    // Render into a fixed-width clipped field, starting at its
                    // LEFT edge. `add_sized(Label)` centered this text before.
                    let field_width = (width - 120.0).max(40.0);
                    let field = egui::Frame::new().fill(INPUT)
                        .stroke(egui::Stroke::new(1.0, EDGE))
                        .inner_margin(egui::Margin::symmetric(5, 3))
                        .show(ui, |ui| {
                            let (text_rect, response) = ui.allocate_exact_size(
                                egui::vec2((field_width - 10.0).max(1.0), 17.0),
                                egui::Sense::click_and_drag(),
                            );
                            let font = egui::FontId::monospace(12.5);
                            let color = egui::Color32::BLACK;
                            let text_galley = ui.painter().layout_no_wrap(
                                self.console_input.clone(), font.clone(), color,
                            );
                            let cursor = self.console_cursor.min(self.console_input.len());
                            let caret_offset = ui.painter().layout_no_wrap(
                                self.console_input[..cursor].to_owned(), font.clone(), color,
                            ).size().x;
                            let visible_width = text_rect.width().max(1.0);
                            let scroll = (caret_offset - visible_width + 3.0).max(0.0);
                            let painter = ui.painter().with_clip_rect(text_rect);
                            let text_y = text_rect.center().y - text_galley.size().y * 0.5;
                            let input_origin = egui::pos2(text_rect.left() - scroll, text_y);
                            let hit = |pointer: egui::Pos2| {
                                text_galley.cursor_from_pos(pointer - input_origin).index.0
                            };
                            if response.drag_started() {
                                if let Some(pointer) = ui.input(|i| i.pointer.press_origin()) {
                                    let cursor = self.console_input_byte_at_char(hit(pointer));
                                    self.begin_console_input_selection(cursor);
                                }
                            } else if response.clicked() || response.double_clicked() || response.triple_clicked() {
                                if let Some(pointer) = response.interact_pointer_pos() {
                                    let cursor = self.console_input_byte_at_char(hit(pointer));
                                    self.begin_console_input_selection(cursor);
                                    self.finish_console_input_selection();
                                }
                            }
                            if self.console_input_selecting {
                                if ui.input(|i| i.pointer.primary_down()) {
                                    if let Some(pointer) = ui.input(|i| i.pointer.interact_pos()) {
                                        self.console_cursor = self.console_input_byte_at_char(hit(pointer));
                                    }
                                    ui.ctx().request_repaint();
                                } else {
                                    self.finish_console_input_selection();
                                }
                            }
                            if let Some((start, end)) = self.console_input_selection_bounds() {
                                let left = ui.painter().layout_no_wrap(
                                    self.console_input[..start].to_owned(), font.clone(), color,
                                ).size().x;
                                let right = ui.painter().layout_no_wrap(
                                    self.console_input[..end].to_owned(), font.clone(), color,
                                ).size().x;
                                painter.rect_filled(egui::Rect::from_min_max(
                                    egui::pos2(input_origin.x + left, text_rect.top() + 1.0),
                                    egui::pos2(input_origin.x + right, text_rect.bottom() - 1.0),
                                ), egui::CornerRadius::ZERO, egui::Color32::from_rgb(120, 174, 211));
                            }
                            self.chat_translation.emoji_font.paint(&painter, input_origin, text_galley, color,
                                &self.base, self.game.as_deref());
                            let caret_offset = ui.painter().layout_no_wrap(
                                self.console_input[..self.console_cursor].to_owned(), font, color,
                            ).size().x;
                            let caret_x = (text_rect.left() + caret_offset - scroll)
                                .clamp(text_rect.left(), text_rect.right());
                            painter.line_segment(
                                [egui::pos2(caret_x, text_rect.top() + 2.0),
                                 egui::pos2(caret_x, text_rect.bottom() - 2.0)],
                                egui::Stroke::new(1.0, color),
                            );
                        });
                    prompt_rect = Some(field.response.rect);
                    if ui.button("Submit").clicked() {
                        self.execute_console();
                    }
                });
                // Keep the little Source-style corner mark inside the frame.
                // The actual resize hitbox is anchored to window_rect outside
                // this inner content Ui, including the visible outer stroke.
                let corner = ui.max_rect().right_bottom();
                for inset in [5.0, 9.0, 13.0] {
                    ui.painter().line_segment(
                        [egui::pos2(corner.x - inset, corner.y - 2.0),
                         egui::pos2(corner.x - 2.0, corner.y - inset)],
                        egui::Stroke::new(1.0, DIM),
                    );
                }
            });
        let resized_by_pointer = console_resize_grip(ctx, window_rect);
        // Do NOT save result.response.rect. Its measured content size can
        // change when a long log arrives or even just moving the mouse repaints
        // egui. Only intentional drag gestures may modify the saved geometry.
        let next = if let Some((horizontal, vertical, delta)) = resized_by_pointer {
            resize_console_rect([x, y, width, height], delta, horizontal, vertical, work_area)
        } else {
            clamp_console_rect([x + header_drag.x, y + header_drag.y, width, height], work_area)
        };
        if next.iter().zip(self.console_hl2_rect).any(|(a, b)| (a - b).abs() > 0.5) {
            self.console_hl2_rect = next;
            self.mark_config_dirty();
        }
        if close_requested {
            self.set_overlay(self.overlay_after_console());
            return;
        }
        // An independent foreground layer is necessary because the popup
        // extends beneath the window, not into its log. Its *position* is
        // derived solely from window/prompt geometry; it never feeds back into
        // fixed_rect or the saved position/size.
        if let Some((popup, rows)) = prompt_rect.and_then(|prompt| {
            completion_popup_geometry(window_rect, prompt, viewport, suggestions.len(), hint)
        }) {
            let selected = if self.console_suggest_picked { self.console_suggest_index } else { 0 };
            let first = crate::ui::console_suggest_first_visible(suggestions.len(), rows, selected);
            egui::Area::new(egui::Id::new("dinurdo_hl2_console_suggestions"))
                .order(egui::Order::Foreground)
                .fixed_pos(popup.min)
                .constrain(false)
                .show(ctx, |ui| {
                    ui.allocate_exact_size(popup.size(), egui::Sense::hover());
                    let painter = ui.painter().with_clip_rect(popup);
                    painter.rect_filled(popup, egui::CornerRadius::ZERO,
                        egui::Color32::from_rgb(53, 57, 59));
                    painter.rect_stroke(popup, egui::CornerRadius::ZERO,
                        egui::Stroke::new(1.0, EDGE), egui::StrokeKind::Inside);
                    let row_width = (popup.width() - 12.0).max(1.0);
                    let mut row_top = popup.top() + 6.0;
                    if hint {
                        painter.text(
                            egui::pos2(popup.left() + 6.0, row_top + 8.0),
                            egui::Align2::LEFT_CENTER, "ARGUMENT",
                            egui::FontId::proportional(11.0), DIM,
                        );
                        row_top += COMPLETION_HINT_HEIGHT;
                    }
                    for (local_row, suggestion) in suggestions.iter().skip(first).take(rows).enumerate() {
                        let idx = first + local_row;
                        let row = egui::Rect::from_min_size(
                            egui::pos2(popup.left() + 6.0, row_top),
                            egui::vec2(row_width, COMPLETION_ROW_HEIGHT),
                        );
                        let response = ui.interact(
                            row, ui.id().with(("hl2_completion", idx)), egui::Sense::click(),
                        );
                        let selected = !hint && selected == idx;
                        if selected || response.hovered() {
                            painter.rect_filled(row, egui::CornerRadius::ZERO,
                                if selected { egui::Color32::from_rgb(77, 101, 120) }
                                else { egui::Color32::from_rgb(70, 75, 77) });
                        }
                        let font = egui::FontId::monospace(12.0);
                        let value_width = if suggestion.value.is_empty() { 0.0 }
                            else { (row_width * 0.34).min(row_width * 0.5) };
                        let text_pos = egui::pos2(row.left() + 5.0, row.center().y);
                        let name_clip = egui::Rect::from_min_max(
                            row.min,
                            egui::pos2((row.right() - value_width - 5.0).max(row.left()), row.bottom()),
                        );
                        painter.with_clip_rect(name_clip).text(
                            text_pos, egui::Align2::LEFT_CENTER,
                            &suggestion.name, font.clone(), LABEL,
                        );
                        if !suggestion.value.is_empty() {
                            let value_clip = egui::Rect::from_min_max(
                                egui::pos2(row.right() - value_width, row.top()), row.max,
                            );
                            painter.with_clip_rect(value_clip).text(
                                egui::pos2(row.right() - 5.0, row.center().y),
                                egui::Align2::RIGHT_CENTER,
                                &suggestion.value, font, DIM,
                            );
                        }
                        if response.clicked() {
                            self.apply_console_suggestion(&suggestion.name);
                        }
                        response.on_hover_text(suggestion.description);
                        row_top += COMPLETION_ROW_HEIGHT + COMPLETION_ROW_SPACING;
                    }
                });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hl2_wrap_job_preserves_text_and_allows_multiple_rows() {
        let job = console_line_job("^1hello ^2world", ConsoleLineKind::Normal, 55.0, false);
        assert_eq!(job.text, "hello world");
        assert_eq!(job.wrap.max_width, 55.0);
        assert_eq!(job.wrap.max_rows, usize::MAX);
        assert!(!job.wrap.break_anywhere);
        assert_eq!(log_text_width(100.0, true), 79.0);
        assert_eq!(log_text_width(100.0, false), 100.0);
    }

    #[test]
    fn hl2_height_index_handles_variable_rows_eviction_and_translation() {
        let mut layout = Hl2LogLayout::default();
        layout.sync_count(3, 16.0);
        layout.set_height(1, 32.0);
        layout.set_height(2, 48.0);
        layout.sync_offsets();
        assert_eq!(layout.offset(3), 96.0);
        assert_eq!(layout.row_at(16.0), 1);
        assert_eq!(layout.row_at(47.0), 1);
        assert_eq!(layout.row_at(48.0), 2);
        layout.anchor = Some(Hl2LogAnchor { line: 1, col: 10, inset: 2.0 });
        layout.drop_front();
        layout.sync_count(3, 16.0);
        assert_eq!(layout.anchor.unwrap().line, 0);
        assert_eq!(layout.offset(3), 96.0);
        layout.invalidate_row(0);
        assert!(layout.needs_measurement(0));
        assert!(!layout.needs_measurement(1));
        assert_eq!(layout.height(0), 32.0);
        layout.set_height(0, 64.0);
        layout.sync_offsets();
        assert_eq!(layout.offset(1), 64.0);
        assert_eq!(layout.offset(3), 128.0);
        layout.invalidate_metrics();
        assert_eq!(layout.next_stale(), Some(0));
        assert_eq!(layout.offset(3), 128.0); // retain estimates
        layout.set_height(0, 16.0);
        assert_eq!(layout.next_stale(), Some(1));
    }

    #[test]
    fn hl2_real_galley_wrap_and_anchor_roundtrip() {
        let ctx = egui::Context::default();
        let _ = ctx.run_ui(egui::RawInput::default(), |ui| {
            let text = "^1hello world ^2this message contains several words and wraps";
            let narrow = LogGalley::layout(ui, console_line_job(text, ConsoleLineKind::Normal, 65.0, false));
            let wide = LogGalley::layout(ui, console_line_job(text, ConsoleLineKind::Normal, 400.0, false));
            assert!(narrow.body.rows.len() > wide.body.rows.len());
            assert_eq!(narrow.body.text(), wide.body.text());
            let y = narrow.body.rows[1].pos.y + (log_row_height(&narrow) - narrow.height()) * 0.5 + 1.0;
            let anchor = log_anchor_at(&narrow, 7, y);
            assert_eq!(anchor.line, 7);
            assert!(anchor.col > 0);
            assert!((caret_y(&narrow, anchor.col) + anchor.inset - y).abs() < 0.1);
            assert!(caret_y(&wide, anchor.col) < caret_y(&narrow, anchor.col));
            let mut rects = Vec::new();
            for_each_log_range_rect(&narrow.body, egui::Pos2::ZERO, 0, narrow.body.text().chars().count(),
                |rect| rects.push(rect));
            assert_eq!(rects.len(), narrow.body.rows.len());
            assert!(rects.windows(2).all(|r| r[0].top() < r[1].top()));
            let origin = egui::pos2(10.0, 10.0);
            let point = galley_point(7, &narrow, origin, origin + egui::vec2(0.0, y - (log_row_height(&narrow) - narrow.height()) * 0.5));
            assert_eq!(point.col, anchor.col);
        });
    }

    #[test]
    fn hl2_timestamp_gutter_keeps_logical_columns_and_classic_colors() {
        let ctx = egui::Context::default();
        let _ = ctx.run_ui(egui::RawInput::default(), |ui| {
            let raw = "^9[12:34:56]^7 hello ^8orange ^2green and several more words";
            let job = console_line_job(raw, ConsoleLineKind::Normal, 170.0, false);
            assert_eq!(job.text, crate::logging::strip_jka_colors_with_hex(raw, false));
            assert_eq!(job.sections[0].format.color, egui::Color32::from_gray(128));
            assert_eq!(job.sections[1].format.color, egui::Color32::WHITE);
            assert_eq!(job.sections[2].format.color, egui::Color32::from_rgb(255, 128, 0));
            let logical_len = job.text.chars().count();
            let galley = LogGalley::layout(ui, job);
            assert_eq!(galley.prefix_cols, 11);
            assert_eq!(galley.len(), logical_len);
            assert!(galley.indent > 0.0);
            assert!(galley.body.rows.len() > 1);
            assert_eq!(galley.timestamp.as_ref().unwrap().text(), "[12:34:56] ");
            assert!(galley.body.text().starts_with("hello"));
            let second = &galley.body.rows[1];
            let col = galley.column_at(egui::vec2(0.0, second.pos.y + 1.0));
            assert!(col > galley.prefix_cols);
            let anchor = log_anchor_at(&galley, 0, second.pos.y + 1.0);
            assert!((caret_y(&galley, anchor.col) + anchor.inset - second.pos.y - 1.0).abs() < 0.1);
        });
    }

    #[test]
    fn hl2_virtual_scroll_uses_explicit_content_offset() {
        let ctx = egui::Context::default();
        let _ = ctx.run_ui(egui::RawInput::default(), |ui| {
            let result = egui::ScrollArea::vertical()
                .max_height(64.0).min_scrolled_height(64.0)
                .auto_shrink([false, false])
                .content_margin(egui::Margin::same(0))
                .vertical_scroll_offset(48.0).animated(false)
                .show_viewport(ui, |ui, viewport| {
                    assert!((viewport.min.y - 48.0).abs() < 0.1);
                    ui.set_min_height(256.0);
                });
            assert!((result.state.offset.y - 48.0).abs() < 0.1);
        });
    }

    #[test]
    fn hl2_selection_uses_shared_character_positions_across_virtual_rows() {
        let bounds = Some((ConsolePoint { line: 2, col: 3 },
                           ConsolePoint { line: 4, col: 2 }));
        assert_eq!(selected_columns(bounds, 1, 10), None);
        assert_eq!(selected_columns(bounds, 2, 9), Some((3, 9)));
        assert_eq!(selected_columns(bounds, 3, 9), Some((0, 9)));
        assert_eq!(selected_columns(bounds, 4, 9), Some((0, 2)));
        assert_eq!(selected_columns(bounds, 5, 9), None);
        assert_eq!(selected_columns(bounds, 2, 2), None);
        assert_eq!(selected_columns(None, 3, 9), None);
    }

    #[test]
    fn console_geometry_changes_only_on_explicit_resize() {
        let viewport = egui::Rect::from_min_size(egui::pos2(5.0, 5.0), egui::vec2(980.0, 560.0));
        let saved = [60.0, 40.0, 650.0, 350.0];
        // No artificial content feedback: the fixed rectangle remains exactly saved.
        assert_eq!(clamp_console_rect(saved, viewport), saved);
        assert_eq!(resize_console_rect(saved, egui::Vec2::ZERO, 0, 0, viewport), saved);
        assert_eq!(resize_console_rect(saved, egui::vec2(30.0, 0.0), 1, 0, viewport),
            [60.0, 40.0, 680.0, 350.0]);
        assert_eq!(resize_console_rect(saved, egui::vec2(30.0, 0.0), -1, 0, viewport),
            [90.0, 40.0, 620.0, 350.0]);
        assert_eq!(resize_console_rect(saved, egui::vec2(0.0, 30.0), 0, 1, viewport),
            [60.0, 40.0, 650.0, 380.0]);
        let edge = resize_console_rect([300.0, 200.0, 600.0, 350.0],
            egui::vec2(5000.0, 5000.0), 1, 1, viewport);
        assert_eq!(edge[0] + edge[2], viewport.right());
        assert_eq!(edge[1] + edge[3], viewport.bottom());
        assert_eq!(completion_rows_that_fit(150.0, true), 5);
    }


    #[test]
    fn autocomplete_opens_down_and_console_cannot_drag_or_resize_under_it() {
        let viewport = egui::Rect::from_min_size(
            egui::pos2(5.0, 5.0), egui::vec2(1600.0, 900.0),
        );
        let work = console_work_area(viewport);
        assert_eq!(viewport.bottom() - work.bottom(), COMPLETION_MAX_RESERVE);

        for saved in [
            [60.0, 80.0, 700.0, 490.0],
            [730.0, 680.0, 800.0, 595.0], // previously below the screen
            [450.0, 800.0, 420.0, 220.0], // a short window dragged low
        ] {
            let [x, y, w, h] = clamp_console_rect(saved, work);
            let window = egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(w, h));
            assert!(window.bottom() <= work.bottom());
            let prompt = egui::Rect::from_min_size(
                egui::pos2(x + 22.0, window.bottom() - 32.0),
                egui::vec2(w - 110.0, 22.0),
            );
            for hint in [false, true] {
                for count in [1, 5, 50] {
                    let (popup, rows) = completion_popup_geometry(
                        window, prompt, viewport, count, hint,
                    ).expect("the reserved strip must always fit completion rows");
                    assert_eq!(rows, count.min(COMPLETION_MAX_ROWS));
                    assert!(popup.top() > window.bottom(), "completion must open DOWN");
                    assert!(popup.top() > prompt.bottom());
                    assert!(popup.bottom() <= viewport.bottom());
                    assert!(popup.left() >= viewport.left() && popup.right() <= viewport.right());
                }
            }
            let resized = resize_console_rect([x, y, w, h],
                egui::vec2(0.0, 5000.0), 0, 1, work);
            assert!(resized[1] + resized[3] <= work.bottom());
            let dragged = clamp_console_rect([x, y + 5000.0, w, h], work);
            assert!(dragged[1] + dragged[3] <= work.bottom());
        }
    }

    #[test]
    fn tiny_viewports_never_flip_autocomplete_upwards() {
        let viewport = egui::Rect::from_min_size(
            egui::pos2(0.0, 0.0), egui::vec2(300.0, 250.0),
        );
        let [x, y, w, h] = clamp_console_rect([10.0, 400.0, 1000.0, 1000.0],
            console_work_area(viewport));
        let window = egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(w, h));
        let prompt = egui::Rect::from_min_size(
            egui::pos2(x + 15.0, window.bottom() - 30.0), egui::vec2(w - 40.0, 20.0),
        );
        // On a very short viewport, no complete row fits. Do not relocate the
        // popup to the top of the console or outside the display.
        assert!(completion_popup_geometry(window, prompt, viewport, 5, true).is_none());
        assert!(window.bottom() <= viewport.bottom());
    }

    #[test]
    fn resize_hitboxes_cover_the_visible_border_not_the_inset_content() {
        let frame = egui::Rect::from_min_size(egui::pos2(100.0, 80.0), egui::vec2(700.0, 420.0));
        let grips = console_resize_hit_rects(frame);
        let cases = [
            ("nw", egui::pos2(100.0, 80.0)),
            ("ne", egui::pos2(800.0, 80.0)),
            ("sw", egui::pos2(100.0, 500.0)),
            ("se", egui::pos2(800.0, 500.0)),
            ("w", egui::pos2(100.0, 300.0)),
            ("e", egui::pos2(800.0, 300.0)),
            ("n", egui::pos2(450.0, 80.0)),
            ("s", egui::pos2(450.0, 500.0)),
        ];
        for (name, point) in cases {
            let hits: Vec<_> = grips.iter().filter(|(_, _, _, hit)| hit.contains(point)).collect();
            assert_eq!(hits.len(), 1, "visible border {name} must have exactly one grip");
            assert_eq!(hits[0].0, name);
        }
        // Explicitly cover 4 points OUTSIDE the border, while leaving log,
        // header body, and command prompt usable a little farther inside.
        for point in [
            egui::pos2(97.0, 300.0), egui::pos2(803.0, 300.0),
            egui::pos2(450.0, 77.0), egui::pos2(450.0, 503.0),
        ] {
            assert_eq!(grips.iter().filter(|(_, _, _, hit)| hit.contains(point)).count(), 1);
        }
        assert!(grips.iter().all(|(_, _, _, hit)| !hit.contains(egui::pos2(450.0, 300.0))));
    }

    #[test]
    fn tiny_viewports_clamp_without_inverting() {
        let viewport = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(300.0, 250.0));
        let [x, y, w, h] = clamp_console_rect([0.0, 0.0, 1000.0, 1000.0], viewport);
        assert!(x + w <= viewport.right());
        assert!(y + h <= viewport.bottom());
    }
}
