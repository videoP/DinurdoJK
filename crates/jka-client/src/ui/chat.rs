//! Chat.
use crate::ui::{
    color_escape, fixed_charset_text, proportional_text_uniform, rect, visible_jka_chars,
    wrap_proportional_text, ChatMode, ProportionalFont, UiSnapshot, UiVertex, CHATBOX_CUTOFF,
    CHATBOX_FONT_HEIGHT, CHATBOX_FONT_SCALE, CHATBOX_Y,
};

const MARK_CENSORED: [f32; 3] = [0.86, 0.22, 0.24];
const MARK_TRANSLATED: [f32; 3] = [0.24, 0.56, 0.96];

/// Width taken by the marks for `flags`, for a mark of diameter `size`.
pub(in crate::ui) fn chat_marks_width(flags: u8, size: f32) -> f32 {
    f32::from((flags & (super::CHAT_FLAG_CENSORED | super::CHAT_FLAG_TRANSLATED)).count_ones() as u8) * (size * 1.25)
}

/// Marks before a chat line's sender: a red no-entry disc when the chat
/// filter changed or withheld the message, a blue disc with two text bars
/// when the line is a translation. Drawn left to right from `x`, centred
/// on `center_y`.
#[allow(clippy::too_many_arguments)]
pub(in crate::ui) fn draw_chat_marks(out: &mut Vec<UiVertex>, flags: u8, x: f32, center_y: f32, size: f32, alpha: f32, w: u32, h: u32) {
    let radius = size * 0.5;
    let white = [1.0, 1.0, 1.0, alpha];
    let mut cx = x + radius;
    if flags & super::CHAT_FLAG_CENSORED != 0 {
        let [r, g, b] = MARK_CENSORED;
        super::disc(out, cx, center_y, radius, 14, [r, g, b, alpha], w, h);
        rect(out, cx - radius * 0.58, center_y - radius * 0.17, radius * 1.16, radius * 0.34, white, w, h);
        cx += size * 1.25;
    }
    if flags & super::CHAT_FLAG_TRANSLATED != 0 {
        let [r, g, b] = MARK_TRANSLATED;
        super::disc(out, cx, center_y, radius, 14, [r, g, b, alpha], w, h);
        rect(out, cx - radius * 0.55, center_y - radius * 0.36, radius * 1.1, radius * 0.24, white, w, h);
        rect(out, cx - radius * 0.55, center_y + radius * 0.12, radius * 0.7, radius * 0.24, white, w, h);
    }
}

pub(in crate::ui) fn wrap_fixed_chat_text(value: &str, max_columns: usize) -> String {
    wrap_chat_text_with_caret(value, 0, max_columns.max(1) as f32, |_, columns| columns as f32).0
}

fn wrap_chat_text_with_caret(
    value: &str,
    caret: usize,
    max_width: f32,
    measure: impl Fn(&str, usize) -> f32,
) -> (String, usize) {
    let mut out = String::with_capacity(value.len() + value.len() / 32);
    let mut wrapped_caret = caret;
    let mut line_start = 0usize;
    let mut line_columns = 0usize;
    let mut last_space_out = None::<usize>;
    let mut chars = value.char_indices().peekable();
    while let Some((index, ch)) = chars.next() {
        if let Some((skip, _)) = color_escape(value.as_bytes(), index, 1.0) {
            out.push_str(&value[index..index + skip]);
            while chars.peek().is_some_and(|(at, _)| *at < index + skip) { chars.next(); }
            continue;
        }
        if ch == '\n' {
            out.push('\n'); line_start = out.len(); line_columns = 0;
            last_space_out = None; continue;
        }
        if ch == ' ' { last_space_out = Some(out.len()); }
        out.push(ch);
        line_columns += 1;
        let width = measure(&out[line_start..], line_columns);
        if width >= max_width {
            if let Some(space) = last_space_out.filter(|space| *space >= line_start) {
                out.replace_range(space..=space, "\n");
                line_start = space + 1;
                line_columns = visible_jka_chars(&out[line_start..]);
            } else {
                // Keep the overflowing glyph on the next line when possible.
                let trailing_bytes = if width > max_width && line_columns > 1 {
                    ch.len_utf8()
                } else {
                    0
                };
                if index + ch.len_utf8() - trailing_bytes <= caret {
                    wrapped_caret += 1;
                }
                let split = out.len() - trailing_bytes;
                out.insert(split, '\n');
                line_start = split + 1;
                line_columns = usize::from(trailing_bytes > 0);
            }
            last_space_out = None;
        }
    }
    (out, wrapped_caret)
}

/// The editor can step through a color code, which has zero display width.
pub(super) fn chat_display_cursor(input: &str, cursor: usize) -> usize {
    if cursor >= input.len() || !input.is_char_boundary(cursor) {
        return input.len();
    }
    input[..cursor].char_indices().find_map(|(index, _)| {
        let (length, _) = color_escape(input.as_bytes(), index, 1.0)?;
        (index + length > cursor).then_some(index)
    }).unwrap_or(cursor)
}

pub(in crate::ui) fn clamp_wrapped_chat_lines(value: &str, max_lines: usize) -> String {
    let max_lines = max_lines.max(1);
    let mut kept = value.split('\n').take(max_lines);
    let Some(first) = kept.next() else {
        return String::new();
    };
    let mut out = first.to_owned();
    for line in kept {
        out.push('\n');
        out.push_str(line);
    }
    out
}

pub(in crate::ui) fn build_chat_history(
    out: &mut Vec<UiVertex>,
    ui: &UiSnapshot,
    small_font: Option<&ProportionalFont>,
    w: u32,
    h: u32,
) {
    if ui.chat_settings.docked() {
        super::chat_dock::build(out, ui, small_font, w, h);
        return;
    }
    if ui.chat_lines.is_empty() {
        return;
    }
    if ui.chat_settings.font() != super::ChatFont::Classic
        || (ui.chat_settings.emojis && ui.chat_emoji_atlas.as_ref().is_some_and(|a| a.count > 0)) {
        build_classic_selected_history(out, ui, small_font, w, h);
        return;
    }

    let Some(font) = small_font else {
        // Asset fallback only. Stock JKA uses proportional FONT_SMALL / ocr_a
        // here; charsgrid is retained solely so chat remains visible if a mod
        // removes the retail font files.
        // Uncolored chat starts with the speaker name. Keep that white;
        // inline ^2/^5/etc codes from JKA/TaystJK then color the message body.
        const CHAT_BASE_WHITE: [f32; 4] = [1.0, 1.0, 1.0, 1.0];
        let bottom = h as f32 * (CHATBOX_Y / 480.0);
        let line_step = h as f32 * (CHATBOX_FONT_HEIGHT * CHATBOX_FONT_SCALE / 480.0);
        let chat_width = (CHATBOX_CUTOFF * ui.hud_layout.chat.extent[0]).clamp(120.0, 2200.0);
        let max_columns = (chat_width / 4.5).floor().max(1.0) as usize;
        let max_lines = ((52.0 * ui.hud_layout.chat.extent[1])
            / (CHATBOX_FONT_HEIGHT * CHATBOX_FONT_SCALE))
            .floor()
            .max(1.0) as usize;
        let mut wrapped = Vec::new();
        for line in &ui.chat_lines {
            let alpha = line.alpha.clamp(0.0, 1.0);
            if alpha <= 0.01 {
                continue;
            }
            let text = wrap_fixed_chat_text(&line.text, max_columns);
            let lines = text.bytes().filter(|&byte| byte == b'\n').count() + 1;
            wrapped.push((text, lines, alpha));
        }
        while wrapped.len() > 1
            && wrapped.iter().map(|(_, lines, _)| *lines).sum::<usize>() > max_lines
        {
            wrapped.remove(0);
        }
        if let Some((text, lines, _)) = wrapped.first_mut() {
            if *lines > max_lines {
                *text = clamp_wrapped_chat_lines(text, max_lines);
                *lines = max_lines;
            }
        }
        let total_lines = wrapped
            .iter()
            .map(|(_, lines, _)| *lines)
            .sum::<usize>()
            .min(max_lines);
        let first_y = bottom - total_lines.saturating_sub(1) as f32 * line_step;
        let mut y = first_y;
        for (text, lines, alpha) in wrapped {
            let mut color = CHAT_BASE_WHITE;
            color[3] = alpha;
            fixed_charset_text(
                out,
                &text,
                w as f32 * (30.0 / 640.0),
                y,
                h as f32 * (4.0 / 480.0),
                h as f32 * (8.0 / 480.0),
                h as f32 * (4.5 / 480.0),
                color,
                true,
                w,
                h,
            );
            y += lines as f32 * line_step;
        }
        return;
    };

    // OpenJK CG_ChatBox_DrawStrings uses FONT_SMALL at 0.65 scale. Match a
    // TaystJK-style cg_chatBoxFontSize 0.5 and cg_chatBoxHeight 425 here.
    // JKA's FONT_SMALL default is fonts/ocr_a.{fontdat,tga}.
    const CHATBOX_X: f32 = 30.0;
    // The server chat string carries message colors inline. The initial
    // uncolored run is the player name, so its base color must be white.
    const CHAT_BASE_WHITE: [f32; 3] = [1.0, 1.0, 1.0];

    let chat_width = (CHATBOX_CUTOFF * ui.hud_layout.chat.extent[0]).clamp(120.0, 2200.0);
    let max_lines = ((52.0 * ui.hud_layout.chat.extent[1])
        / (CHATBOX_FONT_HEIGHT * CHATBOX_FONT_SCALE))
        .floor()
        .max(1.0) as usize;
    let mut wrapped = Vec::new();
    for line in &ui.chat_lines {
        let alpha = line.alpha.clamp(0.0, 1.0);
        if alpha <= 0.01 {
            continue;
        }
        let text = wrap_proportional_text(&line.text, font, CHATBOX_FONT_SCALE, chat_width);
        let lines = text.bytes().filter(|&byte| byte == b'\n').count() + 1;
        wrapped.push((text, lines, alpha, line.flags));
    }
    if wrapped.is_empty() {
        return;
    }

    while wrapped.len() > 1 && wrapped.iter().map(|(_, lines, _, _)| *lines).sum::<usize>() > max_lines
    {
        wrapped.remove(0);
    }
    if let Some((text, lines, _, _)) = wrapped.first_mut() {
        if *lines > max_lines {
            *text = clamp_wrapped_chat_lines(text, max_lines);
            *lines = max_lines;
        }
    }
    let total_lines: usize = wrapped.iter().map(|(_, lines, _, _)| *lines).sum();
    let line_step_virtual = CHATBOX_FONT_HEIGHT * CHATBOX_FONT_SCALE;
    let x = CHATBOX_X * w as f32 / 640.0;
    let mut baseline_y = (CHATBOX_Y - line_step_virtual * total_lines as f32) * h as f32 / 480.0;

    for (value, lines, alpha, flags) in wrapped {
        if flags != 0 {
            // In the margin left of the name, so the classic layout and
            // its wrapping stay exactly as they were.
            let row = line_step_virtual * h as f32 / 480.0;
            let size = row * 0.62;
            let marks = chat_marks_width(flags, size);
            draw_chat_marks(out, flags, (x - marks).max(0.0), baseline_y + row * 0.5, size, alpha, w, h);
        }
        proportional_text_uniform(
            out,
            &value,
            font,
            x,
            baseline_y,
            CHATBOX_FONT_SCALE,
            [
                CHAT_BASE_WHITE[0],
                CHAT_BASE_WHITE[1],
                CHAT_BASE_WHITE[2],
                alpha,
            ],
            true,
            w,
            h,
        );
        baseline_y += line_step_virtual * lines as f32 * h as f32 / 480.0;
    }
}

fn build_classic_selected_history(out: &mut Vec<UiVertex>, ui: &UiSnapshot,
    small_font: Option<&ProportionalFont>, w: u32, h: u32,
) {
    let txt = super::text::UiText::chat(ui, small_font, w, h);
    let sy = h.max(1) as f32 / 480.0;
    let step = CHATBOX_FONT_HEIGHT * CHATBOX_FONT_SCALE * sy;
    let px = small_font.map_or(CHATBOX_FONT_HEIGHT, |font| f32::from(font.height)) * CHATBOX_FONT_SCALE * sy;
    let max_width = (CHATBOX_CUTOFF * ui.hud_layout.chat.extent[0]).clamp(120.0, 2200.0) * sy;
    let max_lines = ((52.0 * ui.hud_layout.chat.extent[1])
        / (CHATBOX_FONT_HEIGHT * CHATBOX_FONT_SCALE)).floor().max(1.0) as usize;
    let mut rows = Vec::new();
    for line in &ui.chat_lines {
        let alpha = line.alpha.clamp(0.0, 1.0);
        if alpha <= 0.01 { continue; }
        for (index, part) in super::chat_dock::wrap(&txt, &line.text, px, max_width).into_iter().enumerate() {
            rows.push((part, alpha, if index == 0 { line.flags } else { 0 }));
        }
    }
    let skip = rows.len().saturating_sub(max_lines);
    let rows = &rows[skip..];
    let x = 30.0 * w as f32 / 640.0;
    let mut baseline = CHATBOX_Y * sy - step * rows.len() as f32;
    for (value, alpha, flags) in rows {
        if *flags != 0 {
            let size = step * 0.62;
            let marks = chat_marks_width(*flags, size);
            draw_chat_marks(out, *flags, (x - marks).max(0.0), baseline + step * 0.5, size, *alpha, w, h);
        }
        txt.draw(out, value, x, baseline, px, [1.0, 1.0, 1.0, *alpha]);
        baseline += step;
    }
}

/// TaystJK/OpenJK `Con_DrawNotify`: recent console output over the top-left of
/// gameplay. These are console/game notices, not chatbox history.
pub(in crate::ui) fn build_console_notify(
    out: &mut Vec<UiVertex>,
    ui: &UiSnapshot,
    w: u32,
    h: u32,
) {
    if ui.console_notify_lines.is_empty() {
        return;
    }
    // TaystJK `Con_DrawNotify` uses the same physical charWidth/charHeight
    // set by `Con_CheckResize` for the open console. Keep the overlay in
    // physical pixels (never scale from a 640x480 virtual canvas).
    let (char_w, char_h) = super::console::console_char_metrics(w, ui.console_scale);
    let mut y = 0.0;
    for line in &ui.console_notify_lines {
        fixed_charset_text(
            out,
            &line.text,
            char_w,
            y,
            char_w,
            char_h,
            char_w,
            [1.0, 1.0, 1.0, 1.0],
            false,
            w,
            h,
        );
        y += char_h;
    }
}

pub(in crate::ui) fn build_chat_input(
    out: &mut Vec<UiVertex>,
    ui: &UiSnapshot,
    small_font: Option<&ProportionalFont>,
    w: u32,
    h: u32,
) {
    // TaystJK Con_DrawNotify owns message entry independently from the HUD
    // chatbox: SAY/SAY_TEAM and Field_BigDraw sit at the top/notify area and
    // consume screen width, not cg_chatBoxWidth/Height. Keep that ownership
    // boundary so resizing the HUD chat history cannot clip or displace input.
    // Unlike the legacy single-line Field_BigDraw, wrap the *whole* composer
    // (prompt included) so long messages remain visible while being typed.
    // The docked style draws its field with the feed (see chat_dock).
    if ui.chat_settings.docked() {
        return;
    }
    const BIG_CHAR_VIRTUAL: f32 = 16.0;
    const CHAT_WHITE: [f32; 4] = [1.0, 1.0, 1.0, 1.0];
    let scale = (h as f32 / 480.0).max(0.5);
    let big_char = BIG_CHAR_VIRTUAL * scale;
    let margin = 8.0 * scale;
    let padding_x = 8.0 * scale;
    let padding_y = 6.0 * scale;
    let underline = (2.0 * scale).max(1.0);
    let width = (w as f32 - margin * 2.0).max(big_char);
    // Keep the right end of the native bar free for the egui composer actions.
    let reserved_width = 43.0 * scale * (usize::from(ui.chat_emoji_picker_available)
        + usize::from(ui.chat_translate_outgoing_available)) as f32;
    let text_width = (width - reserved_width).max(big_char);
    let max_columns = ((text_width - padding_x * 2.0) / big_char).floor().max(1.0) as usize;

    let prompt = match ui.chat_mode {
        ChatMode::Global => "SAY:",
        ChatMode::Team => "TEAM:",
        ChatMode::Direct(_) => "TELL:",
    };
    let field = format!("{prompt} {}", ui.chat_input);
    let caret = prompt.len() + 1 + chat_display_cursor(&ui.chat_input, ui.chat_cursor);
    let selected_font = (ui.chat_settings.font() != super::ChatFont::Classic)
        .then(|| super::text::UiText::chat(ui, small_font, w, h).without_chat_emojis());
    let (wrapped, wrapped_caret) = if let Some(txt) = &selected_font {
        wrap_chat_text_with_caret(
            &field,
            caret,
            (text_width - padding_x * 2.0).max(big_char),
            |line, _| txt.width(line, big_char),
        )
    } else {
        wrap_chat_text_with_caret(&field, caret, max_columns as f32, |_, columns| columns as f32)
    };
    let prefix = &wrapped[..wrapped_caret];
    let caret_line = prefix.bytes().filter(|&ch| ch == b'\n').count();
    let line_prefix = prefix.rsplit('\n').next().unwrap_or_default();
    let caret_width = selected_font.as_ref().map_or_else(
        || visible_jka_chars(line_prefix) as f32 * big_char,
        |txt| txt.width(line_prefix, big_char),
    );
    let line_count = wrapped.bytes().filter(|&byte| byte == b'\n').count() + 1;
    let height = padding_y * 2.0 + big_char * line_count as f32 + underline;
    let x = margin;
    let y = margin;

    // Small modern backing plate, but the placement/ownership remains the
    // classic TaystJK message field rather than the editable HUD chat panel.
    rect(out, x, y, width, height, [0.01, 0.018, 0.028, 0.92], w, h);
    rect(
        out,
        x,
        y + height - underline,
        width,
        underline,
        [0.25, 0.78, 0.30, 0.95],
        w,
        h,
    );
    if ui.chat_input_selected && !ui.chat_input.is_empty() {
        // Select the message after the SAY/TEAM/TELL prompt.
        for (index, text) in wrapped.split('\n').enumerate() {
            let prefix_chars = if index == 0 { prompt.chars().count() + 1 } else { 0 };
            let byte = text.char_indices().nth(prefix_chars)
                .map_or(text.len(), |(at, _)| at);
            let selected = &text[byte..];
            if selected.is_empty() { continue; }
            let (offset, selection_width) = if let Some(txt) = &selected_font {
                (txt.width(&text[..byte], big_char), txt.width(selected, big_char))
            } else {
                (visible_jka_chars(&text[..byte]) as f32 * big_char,
                 visible_jka_chars(selected) as f32 * big_char)
            };
            rect(out, x + padding_x + offset, y + padding_y + index as f32 * big_char,
                selection_width, big_char, [0.18, 0.42, 0.65, 0.80], w, h);
        }
    }
    if let Some(txt) = selected_font {
        let mut baseline = y + padding_y + (big_char + txt.cap(big_char)) * 0.5;
        let mut color = CHAT_WHITE;
        for line in wrapped.split('\n') {
            txt.draw(out, line, x + padding_x, baseline, big_char, color);
            color = super::text::colour_after(line, color, CHAT_WHITE[3]);
            baseline += big_char;
        }
    } else {
        fixed_charset_text(
            out,
            &wrapped,
            x + padding_x,
            y + padding_y,
            big_char,
            big_char,
            big_char,
            CHAT_WHITE,
            true,
            w,
            h,
        );
    }
    let caret_x = x + padding_x + caret_width;
    let caret_y = y + padding_y + caret_line as f32 * big_char;
    rect(out, caret_x, caret_y, underline, big_char, CHAT_WHITE, w, h);
}

/// `gfx/hud/keys/*` images `DF_DrawMovementKeys` draws, in atlas order (see
/// `renderer::load_ui_key_atlas`). `KeyArt` indexes this table.
pub const MOVEMENT_KEY_ART: [&str; 27] = [
    "crouch_off",
    "crouch_on",
    "jump_off",
    "jump_on",
    "back_off",
    "back_on",
    "forward_off",
    "forward_on",
    "left_off",
    "left_on",
    "right_off",
    "right_on",
    "attack_off",
    "attack_on",
    "alt_off",
    "alt_on",
    "walk_off",
    "walk_on",
    "crouch_on2",
    "jump_on2",
    "back_on2",
    "forward_on2",
    "left_on2",
    "right_on2",
    "attack_on2",
    "alt_on2",
    "walk_on2",
];

pub const KEY_ART_SIZE: u32 = 128;

pub const KEY_ATLAS_COLUMNS: u32 = 6;

pub(in crate::ui) const KEY_ATLAS_ROWS: u32 =
    (MOVEMENT_KEY_ART.len() as u32).div_ceil(KEY_ATLAS_COLUMNS);

/// Texture source id of the key atlas in `ui.wgsl`.
pub(in crate::ui) const KEY_TEXTURE_SOURCE: f32 = 4.0;
