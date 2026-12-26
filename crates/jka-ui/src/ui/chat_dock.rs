//! Docked chat (`cg_chatStyle 1`): the typing field sits at the bottom of the
//! chat feed, inside one glass panel with the recent history, instead of a
//! bar across the top of the screen. It eases in and out, the caret blinks,
//! and three dots come and go while you pause mid-message.
//!
//! Drawn inside `draw_placed(Chat)`, so HUD Edit moves and sizes the field
//! together with the feed.
use crate::palette::hud as pal;
use crate::ui::chat::chat_display_cursor;
use crate::ui::flex::{Container, Flex};
use crate::ui::text::UiText;
use crate::ui::{color_escape, disc, rect, ChatMode, ProportionalFont, UiSnapshot, UiVertex, CHATBOX_CUTOFF, CHATBOX_Y};
use std::ops::Range;
use taffy::prelude::AlignItems;

/// Greedy word wrap measured with the text it will be drawn in. Colour codes
/// carry over to the next line so a wrapped message keeps its colour.
pub(super) fn wrap(txt: &UiText, value: &str, px: f32, max_width: f32) -> Vec<String> {
    wrap_rows(value, max_width, |line| txt.width(line, px))
}

fn wrap_rows(value: &str, max_width: f32, measure: impl Fn(&str) -> f32) -> Vec<String> {
    let mut lines = Vec::new();
    let mut colour = String::new();
    // Each row is drawn separately by UiText. Never feed an embedded LF
    // to that single-line renderer. Hard breaks are independent of width.
    for source in value.lines() {
        if source.is_empty() {
            lines.push(String::new());
            continue;
        }
        let mut line = colour.clone();
        let mut has_word = false;
        for word in source.split(' ') {
            let candidate = if has_word { format!("{line} {word}") } else { format!("{line}{word}") };
            if has_word && measure(&candidate) > max_width {
                lines.push(std::mem::take(&mut line));
                line = format!("{colour}{word}");
            } else {
                line = candidate;
            }
            has_word = true;
            // Keep the active colour across both hard breaks and soft wraps.
            let bytes = word.as_bytes();
            let mut at = 0;
            while at < bytes.len() {
                if let Some((skip, _)) = color_escape(bytes, at, 1.0) {
                    colour = word[at..at + skip].to_owned();
                    at += skip;
                } else {
                    at += 1;
                }
            }
        }
        lines.push(line);
    }
    lines
}

/// Fit the tail when possible, scrolling left when the caret would be hidden.
fn visible_input(
    txt: &UiText,
    value: &str,
    caret: usize,
    px: f32,
    max_width: f32,
    mut color: [f32; 4],
) -> (Range<usize>, [f32; 4]) {
    let max_width = max_width.max(0.0);
    let next_offset = |offset| {
        color_escape(value.as_bytes(), offset, 1.0).map_or_else(
            || offset + value[offset..].chars().next().unwrap().len_utf8(),
            |(length, _)| offset + length,
        )
    };
    let mut start = 0;
    while txt.width(&value[start..], px) > max_width {
        if start == caret {
            let mut end = start;
            while end < value.len() {
                let next = next_offset(end);
                if txt.width(&value[start..next], px) > max_width {
                    break;
                }
                end = next;
            }
            return (start..end, color);
        }
        if let Some((_, active)) = color_escape(value.as_bytes(), start, color[3]) {
            color = active;
        }
        start = next_offset(start);
    }
    (start..value.len(), color)
}

/// How many of the three dots show, `idle_ms` into a pause: they appear one
/// by one, then leave one by one.
pub(in crate::ui) fn typing_dots(idle_ms: u32) -> usize {
    const START_MS: u32 = 900;
    const STEP_MS: u32 = 190;
    if idle_ms < START_MS {
        return 0;
    }
    [1, 2, 3, 3, 2, 1, 0][((idle_ms - START_MS) / STEP_MS) as usize % 7]
}

/// The dock has a preferred minimum width, but that minimum cannot exceed
/// the space available in a small or temporarily resized render target.
fn dock_width(extent: f32, w: u32, h: u32, s: f32) -> f32 {
    let max_width = w as f32 * 0.62;
    let min_width = (280.0 * s).min(max_width);
    ((CHATBOX_CUTOFF * extent) * h as f32 / 480.0 * 0.92)
        .clamp(min_width, max_width)
}

/// Untransformed dock input geometry in physical pixels. Shared by the
/// native composer and its egui actions, before applying the HUD placement.
pub fn composer_field(extent: f32, open: f32, w: u32, h: u32) -> ([f32; 4], f32) {
    let s = (h as f32 / 1080.0).clamp(0.6, 2.0);
    let width = dock_width(extent, w, h, s);
    let input_h = 38.0 * s;
    let bottom = CHATBOX_Y / 480.0 * h as f32;
    ([20.0 * s, bottom - input_h + (1.0 - open) * 10.0 * s,
      width + 8.0 * s, input_h], s)
}

/// Height reserved for the All / Team / Private row above the field (1080p).
const TAB_ROW: f32 = 28.0;

/// Top left of the chat tab row and its scale, before the HUD placement: above
/// the field when docked, above the history box in the classic style. The tabs
/// themselves are egui buttons (`app::chat_tabs`).
pub fn tab_row(docked: bool, extent: [f32; 2], open: f32, w: u32, h: u32) -> ([f32; 2], f32) {
    if docked {
        let (field, s) = composer_field(extent[0], open, w, h);
        ([field[0], field[1] - TAB_ROW * s], s)
    } else {
        let s = (h as f32 / 1080.0).clamp(0.6, 2.0);
        let top = (CHATBOX_Y - 13.0 - 52.0 * extent[1]) / 480.0 * h as f32;
        ([w as f32 * (30.0 / 640.0), top - TAB_ROW * s], s)
    }
}

pub(in crate::ui) fn build(out: &mut Vec<UiVertex>, ui: &UiSnapshot, small_font: Option<&ProportionalFont>, w: u32, h: u32) {
    // Renderer initialization and Render Studio source changes can expose a
    // 1x1 placeholder target while gamma/video settings are being applied.
    // There is no useful HUD to draw at that size.
    if w <= 1 || h <= 1 {
        return;
    }
    let s = (h as f32 / 1080.0).clamp(0.6, 2.0);
    let txt = UiText::chat(ui, small_font, w, h);
    let px = 17.5 * s;
    let line_h = 25.0 * s;
    let anim = ui.chat_anim;
    let typing = ui.mode == crate::ui::OverlayMode::Chat;
    let open = if typing { anim.open.max(0.01) } else { anim.open };
    let x0 = 24.0 * s;
    let bottom = CHATBOX_Y / 480.0 * h as f32;
    let width = dock_width(ui.hud_layout.chat.extent[0], w, h, s);
    let input_h = 38.0 * s;
    let max_lines = if typing {
        usize::from(ui.chat_settings.history_lines).max(1)
    } else {
        ((52.0 * ui.hud_layout.chat.extent[1]) / 13.0).floor().max(1.0) as usize
    };

    // Lines, wrapped, newest at the bottom; keep the last `max_lines`.
    // A row carries its message's marks (first row only) and received text.
    struct Row<'a> {
        text: String,
        alpha: f32,
        enter: f32,
        flags: u8,
        original: Option<&'a str>,
    }
    let mark = px * 0.86;
    let mut lines: Vec<Row<'_>> = Vec::new();
    for line in &ui.chat_lines {
        let alpha = line.alpha.clamp(0.0, 1.0);
        if alpha <= 0.01 {
            continue;
        }
        let marks = super::chat::chat_marks_width(line.flags, mark);
        for (index, part) in wrap(&txt, &line.text, px, width - 20.0 * s - marks).into_iter().enumerate() {
            lines.push(Row {
                text: part,
                alpha,
                enter: line.enter,
                flags: if index == 0 { line.flags } else { 0 },
                original: line.original.as_deref(),
            });
        }
    }
    let skip = lines.len().saturating_sub(max_lines);
    let lines = &lines[skip..];

    // The field takes the feed's bottom slot while open; the feed rises above it.
    let rise = (input_h + (8.0 + TAB_ROW) * s) * open;
    let feed_bottom = bottom - rise;
    let feed_top = feed_bottom - lines.len() as f32 * line_h;
    if open > 0.0 {
        let top = if lines.is_empty() { feed_bottom - 4.0 * s } else { feed_top - 10.0 * s };
        let panel_h = bottom + 6.0 * s - top;
        rect(out, x0 - 10.0 * s, top, width + 20.0 * s, panel_h, pal::fade(pal::SLAB_BOTTOM(), 0.70 * open), w, h);
        rect(out, x0 - 10.0 * s, top, (2.0 * s).max(1.0), panel_h, pal::fade(pal::ACCENT(), 0.55 * open), w, h);
    }
    // The received text of the marked line under the cursor, and that row.
    let mut hovered: Option<(&str, f32)> = None;
    for (index, row) in lines.iter().enumerate() {
        let enter = row.enter;
        let slide = (1.0 - enter.clamp(0.0, 1.0)).powi(2) * 18.0 * s;
        let row_top = feed_top + index as f32 * line_h;
        let baseline = row_top + (line_h + txt.cap(px)) * 0.5;
        let fade = row.alpha * (1.0 - (1.0 - enter).powi(3));
        let marks = super::chat::chat_marks_width(row.flags, mark);
        if row.flags != 0 {
            super::chat::draw_chat_marks(out, row.flags, x0 - slide, row_top + line_h * 0.5, mark, fade, w, h);
        }
        txt.draw(out, &row.text, x0 - slide + marks, baseline, px, pal::fade(pal::TEXT(), fade));
        if let (Some(original), Some([pointer_x, pointer_y])) = (row.original, ui.chat_anim.pointer) {
            let inside = pointer_x >= x0 - 10.0 * s
                && pointer_x <= x0 + width + 10.0 * s
                && pointer_y >= row_top
                && pointer_y < row_top + line_h;
            if inside {
                hovered = Some((original, row_top));
            }
        }
    }
    if let Some((original, row_top)) = hovered {
        // Local presentation only: the stream snapshot has neither the
        // cursor nor the received text, so this is never drawn there.
        let small = px * 0.86;
        let small_h = line_h * 0.86;
        let body = wrap(&txt, original, small, width - 24.0 * s);
        let tip_h = (body.len() as f32 + 1.0) * small_h + 12.0 * s;
        let above = row_top - tip_h - 4.0 * s;
        let tip_y = if above >= 0.0 { above } else { row_top + line_h + 4.0 * s };
        rect(out, x0 - 10.0 * s, tip_y, width + 20.0 * s, tip_h, pal::fade(pal::SLAB_BOTTOM(), 0.97), w, h);
        rect(out, x0 - 10.0 * s, tip_y, (2.0 * s).max(1.0), tip_h, pal::GOLD(), w, h);
        let mut baseline = tip_y + 6.0 * s + (small_h + txt.cap(small)) * 0.5;
        txt.draw(out, "ORIGINAL MESSAGE - only on this screen, not on the stream output", x0, baseline, small * 0.8, pal::GOLD());
        for line in &body {
            baseline += small_h;
            txt.draw(out, line, x0, baseline, small, pal::TEXT());
        }
    }
    if open <= 0.0 {
        return;
    }

    // The field: mode tag, the text (or a hint), caret, and the pause dots.
    let (field, _) = composer_field(ui.hud_layout.chat.extent[0], open, w, h);
    rect(out, field[0], field[1], field[2], field[3], pal::fade(pal::STRIP(), 0.95 * open), w, h);
    rect(out, field[0], field[1] + field[3] - (2.0 * s).max(1.0), field[2], (2.0 * s).max(1.0), pal::fade(pal::ACCENT(), 0.8 * open), w, h);
    let (tag, tone) = match ui.chat_mode {
        ChatMode::Global => ("SAY".to_owned(), pal::ACCENT()),
        ChatMode::Team => ("TEAM".to_owned(), pal::TEAM_BLUE()),
        ChatMode::Direct(client) if ui.chat_tell_name.is_empty() => (format!("TELL #{client}"), pal::GOLD()),
        ChatMode::Direct(_) => (format!("TELL {}", ui.chat_tell_name.chars().take(18).collect::<String>()), pal::GOLD()),
    };
    let tag_px = 12.5 * s;
    let mut flex = Flex::new();
    let tag_node = flex.leaf(txt.width(&tag, tag_px) + 18.0 * s, 22.0 * s);
    let text_node = flex.spring();
    let row = flex.node(Container::row().width(field[2]).height(field[3]).pad(8.0 * s, 0.0).gap(10.0 * s).align(AlignItems::CENTER), &[tag_node, text_node]);
    flex.compute(row, field[2], field[3]);
    let at = |b: [f32; 4]| [field[0] + b[0], field[1] + b[1], b[2], b[3]];
    let tag_b = at(flex.bounds(tag_node));
    rect(out, tag_b[0], tag_b[1], tag_b[2], tag_b[3], pal::fade(tone, 0.22 * open), w, h);
    txt.draw_centered(out, &tag, tag_b, tag_px, pal::fade(tone, open));
    let text_b = at(flex.bounds(text_node));
    let baseline = text_b[1] + (text_b[3] + txt.cap(px)) * 0.5;
    let reserve = 40.0 * s * (usize::from(ui.chat_emoji_picker_available)
        + usize::from(ui.chat_translate_outgoing_available)).max(1) as f32;
    let input_txt = txt.without_chat_emojis();
    let caret = chat_display_cursor(&ui.chat_input, ui.chat_cursor);
    let (visible, color) = visible_input(
        &input_txt, &ui.chat_input, caret, px, text_b[2] - reserve, pal::fade(pal::TEXT(), open),
    );
    let shown = &ui.chat_input[visible.clone()];
    if ui.chat_input_selected && !shown.is_empty() {
        // Only the visible part of a Ctrl+A selection is drawn in this
        // horizontally scrolling field; the complete message remains selected.
        rect(out, text_b[0], baseline - txt.cap(px) - 2.0 * s,
            input_txt.width(shown, px), txt.cap(px) + 5.0 * s,
            pal::fade([0.18, 0.42, 0.65, 0.80], open), w, h);
    }
    if ui.chat_input.is_empty() {
        // Clear of the caret, which rests at the start of the empty field.
        txt.draw(out, "Type a message", text_b[0] + 8.0 * s, baseline, px, pal::fade(pal::TEXT_FAINT(), 0.8 * open));
    } else {
        input_txt.draw(out, shown, text_b[0], baseline, px, color);
    }
    let caret_x = text_b[0] + input_txt.width(&ui.chat_input[visible.start..caret], px);
    let dots = if !shown.is_empty() && caret == ui.chat_input.len() {
        typing_dots(anim.idle_ms)
    } else {
        0
    };
    if dots == 0 && (anim.caret || anim.idle_ms < 500) {
        rect(out, caret_x, baseline - txt.cap(px) - 2.0 * s, (2.0 * s).max(1.0), txt.cap(px) + 5.0 * s, pal::fade(pal::ACCENT(), open), w, h);
    }
    for i in 0..dots {
        let cx = caret_x + 10.0 * s + i as f32 * 9.0 * s;
        disc(out, cx, baseline - 3.0 * s, 2.6 * s, 10, pal::fade(pal::ACCENT(), 0.9 * open), w, h);
    }
}

#[cfg(test)]
mod tests {
    use super::{build, dock_width, typing_dots, wrap_rows};

    #[test]
    fn authored_chat_rows_do_not_merge_even_at_large_width() {
        let rows = wrap_rows("^2Duel time: 01:32\r\nWinner: Kyle\n\n^7Next duel", 1000.0, |_| 1.0);
        assert_eq!(rows, ["^2Duel time: 01:32", "^2Winner: Kyle", "", "^2^7Next duel"]);
    }

    #[test]
    fn hard_breaks_and_width_wraps_are_independent() {
        let rows = wrap_rows("one two\nthree four", 6.0, |line| line.len() as f32);
        assert_eq!(rows, ["one", "two", "three", "four"]);
    }
    use crate::ui::UiSnapshot;

    #[test]
    fn dock_width_keeps_clamp_bounds_valid_for_tiny_and_narrow_targets() {
        for (w, h) in [(1, 1), (200, 1080), (320, 720), (1920, 1080), (3440, 1440)] {
            let s = (h as f32 / 1080.0).clamp(0.6, 2.0);
            let width = dock_width(1.0, w, h, s);
            assert!(width.is_finite());
            assert!(width >= 0.0 && width <= w as f32 * 0.62);
        }
    }

    #[test]
    fn dock_does_not_draw_into_renderer_placeholder_target() {
        let ui = UiSnapshot::default();
        assert!(ui.chat_settings.docked());
        let mut vertices = Vec::new();
        build(&mut vertices, &ui, None, 1, 1);
        assert!(vertices.is_empty());
    }

    #[test]
    fn dots_wait_for_a_pause_then_come_and_go_one_by_one() {
        assert_eq!(typing_dots(0), 0);
        assert_eq!(typing_dots(899), 0);
        let sequence: Vec<usize> = (0..7).map(|i| typing_dots(900 + i * 190)).collect();
        assert_eq!(sequence, [1, 2, 3, 3, 2, 1, 0]);
        assert_eq!(typing_dots(900 + 7 * 190), 1);
    }
}
