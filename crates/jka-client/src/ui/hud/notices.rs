//! Hud notices.
use super::font::HudFont;
use crate::ui::{center_print_layout, ProportionalFont, UiSnapshot, UiVertex};

pub(in crate::ui) fn build_center_print(
    out: &mut Vec<UiVertex>,
    ui: &UiSnapshot,
    medium_font: Option<&ProportionalFont>,
    w: u32,
    h: u32,
) {
    let Some(print) = &ui.center_print else {
        return;
    };
    let alpha = print.alpha.clamp(0.0, 1.0);
    if alpha <= 0.001 {
        return;
    }

    let (lines, count) = center_print_layout(&print.text);
    if lines.is_empty() {
        return;
    }
    let y_scale = h as f32 / 480.0;
    let center_y = 480.0 * print.y_fraction.clamp(0.0, 1.0);

    // CG_DrawCenterString: y = centerPrintY - centerPrintLines * BIGCHAR_HEIGHT / 2,
    // each line drawn at y + h, then y += h + 6. h is the line's text height in
    // virtual units: the small-font-derived size (0.78 maps the medium role onto
    // the small font metrics, capped at 18.72), so the spacing follows the glyphs.
    const BIGCHAR_HEIGHT: f32 = 16.0;
    let font = HudFont::new(ui, w, h);
    let line_h = HudFont::legacy_line(medium_font, 0.78, y_scale).min(24.0 * 0.78 * y_scale);
    let text_h = line_h / y_scale;
    // The C over-count can put the first line above the screen; keep the first
    // line box fully on screen (deliberate deviation, bottom edge stays free).
    let mut y = (center_y - count as f32 * BIGCHAR_HEIGHT * 0.5).max(2.0 - text_h);
    for line in lines {
        font.draw_centered(out, &line, w as f32 * 0.5, (y + text_h) * y_scale, line_h, [1.0, 1.0, 1.0, alpha]);
        y += text_h + 6.0;
    }
}

pub(in crate::ui) fn build_follow_indicator(
    out: &mut Vec<UiVertex>,
    ui: &UiSnapshot,
    small_font: Option<&ProportionalFont>,
    w: u32,
    h: u32,
) {
    let Some(follow) = ui.follow_name.as_deref() else {
        return;
    };
    // Second line (optional) is the jaPRO racemode movement style.
    let (name, style) = match follow.split_once('\n') {
        Some((name, style)) => (name, Some(style)),
        None => (follow, None),
    };
    if name.is_empty() {
        return;
    }

    // jaPRO CG_DrawFollow: CG_Text_Paint(4, 27, 0.85, colorWhite, name, ..,
    // FONT_MEDIUM) - the name, top-left, no drop shadow; in jaPRO racemode the
    // style goes at (4, 44) scale 0.7. 0.85 * 0.78 maps the medium-font role
    // onto the shared OCR font (see build_center_print).
    let x = 4.0 * w as f32 / 640.0;
    let sy = h as f32 / 480.0;
    let font = HudFont::new(ui, w, h);
    let lines = std::iter::once((name, 27.0, 0.85)).chain(style.map(|style| (style, 44.0, 0.7)));
    for (text, y, scale) in lines {
        font.draw(out, text, x, y * sy, HudFont::legacy_line(small_font, scale * 0.78, sy), [1.0; 4]);
    }
}

/// `CG_DrawVote`: two `CG_DrawSmallString` lines at (4, 62) while a vote is open.
pub(in crate::ui) fn build_vote(out: &mut Vec<UiVertex>, ui: &UiSnapshot, w: u32, h: u32) {
    let Some(line) = ui.vote_line.as_deref() else {
        return;
    };
    let x = 4.0 * w as f32 / 640.0;
    let line_h = h as f32 * (12.0 / 480.0);
    let font = HudFont::new(ui, w, h);
    let mut y = 62.0 * h as f32 / 480.0;
    // Cursor mode (double-tap the scores key) offers the vote buttons.
    for text in [line, "double-tap SCORES to vote, or ESC > Vote"] {
        font.draw(out, text, x, y, line_h, [1.0; 4]);
        y += h as f32 * (18.0 / 480.0);
    }
}

#[cfg(test)]
mod widescreen_vote_tests {
    use super::*;

    #[test]
    fn vote_line_stays_on_its_left_anchor_in_ultrawide() {
        for (w, h) in [(640, 480), (1920, 1080), (2560, 1080), (1920, 700)] {
            let mut ui = UiSnapshot::default();
            ui.vote_line = Some("Vote".into());
            let mut out = Vec::new();
            build_vote(&mut out, &ui, w, h);
            assert!(out.len() >= 6);
            let x = |v: &UiVertex| (v.position[0] + 1.0) * w as f32 * 0.5;
            let left = out.iter().map(x).fold(f32::INFINITY, f32::min);
            assert!((left - 4.0 * w as f32 / 640.0).abs() < 3.0, "{left}");
        }
    }
}
