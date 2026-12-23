//! Hud scores.
use crate::ui::kit::{alpha, Palette};
use crate::ui::text::UiText;
use crate::ui::{
    duel_icon_atlas_offset, player_icon_atlas_cell, rect, rect_gradient,
    shared_player_icon_count, ProportionalFont, UiEnemyInfo, UiMiniScores, UiSnapshot, UiVertex,
};

pub(in crate::ui) fn build_game_timer(out: &mut Vec<UiVertex>, ui: &UiSnapshot, w: u32, h: u32) {
    let Some(label) = ui.game_timer.as_deref() else {
        return;
    };

    // TaystJK CG_DrawUpperRight stacks cg_drawTimer after cg_drawFPS and uses
    // the FPS text style when both are enabled. Our detailed FPS mode is a
    // native diagnostics panel, so keep the timer in its header instead of
    // letting the panel cover it. No millisecond variant is intentionally
    // exposed: cg_drawTimer is just the classic M:SS readout here.
    // Shares the simple FPS readout's right edge and line size.
    let line_h = 8.0 * 1.55 * 1.5;
    let y = if crate::performance::overlay::corner(ui.video.draw_fps) == 1 { 12.0 + line_h + 6.0 } else { 12.0 };
    super::font::HudFont::new(ui, w, h).draw_right(out, label, w as f32 - 12.0, y, line_h, [1.0; 4]);
}


/// TaystJK CG_DrawHUD score_line, independently draggable from the Force
/// panel. X/Y retain TaystJK's (right/up) 640x480 offset convention.
pub(in crate::ui) fn build_hud_score(out: &mut Vec<UiVertex>, ui: &UiSnapshot, w: u32, h: u32) {
    let Some(score) = ui.hud_score.as_ref() else { return; };
    if !ui.video.draw_hud { return; }
    let ctx = crate::ui::HudRectContext::from_snapshot(ui);
    let stock = crate::ui::hud_stock_rect(crate::ui::HudElementId::Score, &ctx, w, h);
    let sy = h as f32 / 480.0;
    let scale = sy;
    let glyph_w = 6.0 * scale;
    let right = stock.x + stock.width;
    let bottom = stock.y + stock.height;
    // A fixed, left-aligned column inside the right-hand HUD score area.
    // Old right-alignment shifted "Score: 9" when it became "Score: 10".
    let x = (right - 16.0 * glyph_w).max(0.0);
    // The UI's own font (as the scoreboard and menus), with its usual shadow.
    let txt = UiText::new(ui, None, w, h);
    let px = 10.0 * scale;
    let bright = Palette::console().bright;
    for (row, line) in score.lines.iter().enumerate() {
        let y = bottom - (score.lines.len() - row) as f32 * 14.0 * sy;
        txt.draw(out, line, x, txt.baseline_in([x, y, 0.0, 8.0 * scale], px), px, bright);
    }
}

/// Size returned by TaystJK's CG_DrawEnemyInfo(y) before CG_DrawMiniScoreboard.
/// In virtual (640x480) units to preserve its upper-right stack.
pub(in crate::ui) fn enemy_info_extent(enemy: &UiEnemyInfo) -> f32 {
    // icon 1.25 * ICON_SIZE (ICON_SIZE=48); name and title,
    // plus an optional duel score line and duel-health bar.
    let mut height = 60.0;
    if enemy.name.is_some() { height += 15.0; }
    if enemy.detail.is_some() { height += 15.0; }
    if enemy.health.is_some() { height += 15.0; }
    height + 24.0 + 2.0 // BIGCHAR_HEIGHT + 2 after the last text row
}

/// The CG_DrawMiniScoreboard line. Mode 2 colours only the numeric scores.
pub(in crate::ui) fn mini_scores_label(mode: i32, red: Option<i32>, blue: Option<i32>) -> String {
    let score = |score: Option<i32>| score.map_or_else(|| "-".to_owned(), |score| score.to_string());
    let (red, blue) = (score(red), score(blue));
    if mode == 2 {
        format!("RED: ^1{red}^7 BLUE: ^4{blue}^7")
    } else {
        format!("RED: {red} BLUE: {blue}")
    }
}

/// Segments per side in an [`ImageEdgeMask`].
const EDGE_SEGMENTS: u32 = 32;

/// Which stretches of an image's outer pixels are opaque, per side (top,
/// right, bottom, left), as `EDGE_SEGMENTS` bits running left-to-right /
/// top-to-bottom. Computed once per image by the renderer when the portrait
/// changes; the frame then draws border only where the picture reaches the
/// edge, so cut-out portraits are not boxed in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ImageEdgeMask {
    sides: [u32; 4],
}

impl ImageEdgeMask {
    /// `rgba` is top-down RGBA8 with at least `width * height` texels (mip 0
    /// first). A segment counts as opaque when at least half of its texels
    /// are, looking two texels deep so a one-pixel antialiased rim still counts.
    pub fn from_rgba(width: u32, height: u32, rgba: &[u8]) -> Option<Self> {
        let (w, h) = (width as usize, height as usize);
        if w < 2 || h < 2 || rgba.len() < w * h * 4 {
            return None;
        }
        let alpha = |x: usize, y: usize| rgba[(y * w + x) * 4 + 3];
        let opaque = |x: usize, y: usize, inward: (isize, isize)| {
            (0..2).any(|d| {
                let px = (x as isize + inward.0 * d).clamp(0, w as isize - 1) as usize;
                let py = (y as isize + inward.1 * d).clamp(0, h as isize - 1) as usize;
                alpha(px, py) >= 128
            })
        };
        let side = |len: usize, at: &dyn Fn(usize) -> (usize, usize), inward: (isize, isize)| {
            let mut bits = 0u32;
            for segment in 0..EDGE_SEGMENTS as usize {
                let start = segment * len / EDGE_SEGMENTS as usize;
                let end = ((segment + 1) * len / EDGE_SEGMENTS as usize).max(start + 1).min(len);
                let solid = (start..end).filter(|&i| { let (x, y) = at(i); opaque(x, y, inward) }).count();
                if solid * 2 >= end - start {
                    bits |= 1 << segment;
                }
            }
            bits
        };
        Some(Self { sides: [
            side(w, &|i| (i, 0), (0, 1)),
            side(h, &|i| (w - 1, i), (-1, 0)),
            side(w, &|i| (i, h - 1), (0, -1)),
            side(h, &|i| (0, i), (1, 0)),
        ] })
    }

    /// Every edge opaque: the plain square frame.
    const FULL: Self = Self { sides: [u32::MAX; 4] };

    /// Runs of opaque segments on `side`, as fractions `[start, end)` of it.
    fn runs(self, side: usize) -> impl Iterator<Item = (f32, f32)> {
        let bits = self.sides[side];
        let mut segment = 0;
        std::iter::from_fn(move || {
            while segment < EDGE_SEGMENTS && bits & (1 << segment) == 0 {
                segment += 1;
            }
            if segment >= EDGE_SEGMENTS {
                return None;
            }
            let start = segment;
            while segment < EDGE_SEGMENTS && bits & (1 << segment) != 0 {
                segment += 1;
            }
            Some((start as f32 / EDGE_SEGMENTS as f32, segment as f32 / EDGE_SEGMENTS as f32))
        })
    }
}

/// The console frame around the leader / enemy portrait: a cyan rim and the
/// console's cyan-to-magenta neon edge along the bottom with a soft glow,
/// drawn only along the stretches of edge where the picture is opaque.
fn portrait_frame(out: &mut Vec<UiVertex>, b: [f32; 4], mask: ImageEdgeMask, sy: f32, w: u32, h: u32) {
    let c = Palette::console();
    let s = (sy / 2.25).max(0.5); // 1.0 at 1080p
    let t = (2.0 * s).max(1.0);
    let [x, y, bw, bh] = b;
    let rim = alpha(c.cyan, 0.55);
    // Top and bottom bars include the corners when their run reaches one.
    let span = |from: f32, to: f32| {
        let left = if from <= 0.0 { x - t } else { x + from * bw };
        let right = if to >= 1.0 { x + bw + t } else { x + to * bw };
        (left, right - left)
    };
    for (from, to) in mask.runs(0) {
        let (sx0, sw) = span(from, to);
        rect(out, sx0, y - t, sw, t, rim, w, h);
    }
    for (side, edge_x) in [(1, x + bw), (3, x - t)] {
        for (from, to) in mask.runs(side) {
            rect(out, edge_x, y + from * bh, t, (to - from) * bh, rim, w, h);
        }
    }
    // Bottom: the console neon edge, its colour taken from its place on the
    // full-width cyan-to-magenta gradient so separate runs still read as one.
    let edge = (3.0 * s).max(1.5);
    let tint = |fx: f32, a: f32| {
        let k = ((fx - (x - t)) / (bw + 2.0 * t)).clamp(0.0, 1.0);
        alpha(crate::ui::kit::mix(c.cyan, c.magenta, k), a)
    };
    for (from, to) in mask.runs(2) {
        let (sx0, sw) = span(from, to);
        let mut band_y = y + bh;
        for (height, a) in [(edge, 0.95), (3.0 * s, 0.17), (4.0 * s, 0.07)] {
            rect_gradient(out, sx0, band_y, sw, height, tint(sx0, a), tint(sx0 + sw, a),
                tint(sx0, a), tint(sx0 + sw, a), w, h);
            band_y += height;
        }
    }
}

/// CG_DrawEnemyInfo, drawn below the upper-right FPS/timer rows and before
/// CG_DrawMiniScoreboard. Its model-icon shader is drawn separately at native
/// resolution by the renderer; this batch contains just the panel text/bar.
pub(in crate::ui) fn build_enemy_info(out: &mut Vec<UiVertex>, ui: &UiSnapshot, w: u32, h: u32) {
    let Some(enemy) = ui.enemy_info.as_ref() else { return; };
    let sy = h as f32 / 480.0;
    let ratio = crate::lagometer::width_ratio_coef(w, h);
    let sx = (w as f32 / 640.0) * ratio;
    let icon = crate::ui::enemy_info_icon_rect(ui.video.draw_fps, ui.game_timer.is_some(), w, h);
    // This tagged quad is replaced by native-resolution authored shader stages
    // at this exact position in the transient HUD stream. draw_placed applies
    // the same editor transform to the icon and its labels.
    if !enemy.icon_paths.is_empty() {
        crate::ui::textured_rect_with_source(out, icon.x, icon.y, icon.width, icon.height,
            [0.0, 0.0], [1.0, 1.0], [1.0; 4], crate::ui::ENEMY_INFO_SHADER_SOURCE, w, h);
        let mask = ui.enemy_icon_edges.unwrap_or(ImageEdgeMask::FULL);
        portrait_frame(out, [icon.x, icon.y, icon.width, icon.height], mask, sy, w, h);
    }
    let mut y = icon.y + icon.height;
    let txt = UiText::new(ui, None, w, h);
    let bright = Palette::console().bright;
    let paint_right = |out: &mut Vec<UiVertex>, label: &str, ypos: f32| {
        let px = 12.0 * sy;
        let line = [0.0, ypos, w as f32, 15.0 * sy];
        txt.draw_right(out, label, w as f32 - 5.0 * sx, txt.baseline_in(line, px), px, bright);
    };
    if let Some(name) = &enemy.name {
        paint_right(out, name, y);
        y += 15.0 * sy;
        paint_right(out, &enemy.title, y);
        if let Some(detail) = &enemy.detail {
            y += 15.0 * sy;
            paint_right(out, detail, y);
        }
        if let Some(health) = enemy.health {
            y += 15.0 * sy;
            let bar_x = w as f32 - 69.0 * sx;
            rect(out, bar_x, y, 64.0 * sx, 8.0 * sy, [1.0; 4], w, h);
            let fraction = (health as f32 / 100.0).clamp(0.0, 1.0);
            rect(out, bar_x + sx, y + sy, 62.0 * sx * fraction, 6.0 * sy,
                [0.5 + 0.2 * fraction, 0.0, 0.0, 0.7], w, h);
        }
    } else {
        paint_right(out, &enemy.title, y);
    }
}

pub(in crate::ui) fn build_mini_scores(
    out: &mut Vec<UiVertex>,
    ui: &UiSnapshot,
    small_font: Option<&ProportionalFont>,
    w: u32,
    h: u32,
) {
    let Some(scores) = ui.mini_scores.as_ref() else {
        return;
    };
    // Layout and boxes stay TaystJK's; the text uses the UI's own font.
    let txt = UiText::new(ui, small_font, w, h);
    let bright = Palette::console().bright;
    let sx = w.max(1) as f32 / 640.0;
    let sy = h.max(1) as f32 / 480.0;
    // TaystJK uses cgs.widthRatioCoef for horizontally sized HUD pieces.
    // `ratio * sx == sy`, so glyphs/boxes stay square on widescreen instead
    // of stretching with the full 640x480 projection.
    let ratio = crate::lagometer::width_ratio_coef(w, h);
    let score_text =
        |score: Option<i32>| score.map_or_else(|| "-".to_owned(), |score| score.to_string());

    match scores {
        UiMiniScores::Team { mode, red, blue } if *mode == 1 || *mode == 2 => {
            // CG_DrawMiniScoreboard: a single right-aligned line, at the same
            // size as this client's "Score:" readout (build_hud_score).
            let label = mini_scores_label(*mode, *red, *blue);
            let px = 10.0 * sy;
            let right = w as f32 - 10.0;
            // Follow the enemy panel's adjusted stack when present; keep the
            // existing standalone team-score position otherwise.
            let y = if let Some(enemy) = ui.enemy_info.as_ref() {
                let icon = crate::ui::enemy_info_icon_rect(ui.video.draw_fps, ui.game_timer.is_some(), w, h);
                icon.y + enemy_info_extent(enemy) * sy
            } else {
                let rows = (crate::performance::overlay::corner(ui.video.draw_fps) != 0) as usize
                    + ui.game_timer.is_some() as usize;
                (12.0 + rows as f32 * 22.0) * sy
            };
            txt.draw_right(out, &label, right, txt.baseline_in([0.0, y, 0.0, 12.0 * sy], px), px, bright);
        }
        UiMiniScores::Team { mode: 3, red, blue } => {
            // CG_DrawTeamHUD: equal-width blue-left/red-right boxes, centred
            // standalone when cg_drawTimer != 7. This client currently exposes
            // the classic timer only, so this is exactly that standalone path.
            const BLUE: [f32; 4] = [0.02, 0.40, 0.65, 0.70];
            const RED: [f32; 4] = [0.65, 0.01, 0.02, 0.70];
            let blue = score_text(*blue);
            let red = score_text(*red);
            let glyph_w_v = 10.0 * ratio;
            let glyph_h_v = 16.0;
            let widest = blue.chars().count().max(red.chars().count()) as f32;
            let box_w_v = widest * glyph_w_v + 10.0 * ratio;
            let box_h_v = 20.0;
            let y_v = 12.0;
            let blue_x_v = 320.0 - box_w_v;
            let red_x_v = 320.0;
            rect(
                out,
                blue_x_v * sx,
                y_v * sy,
                box_w_v * sx,
                box_h_v * sy,
                BLUE,
                w,
                h,
            );
            rect(
                out,
                red_x_v * sx,
                y_v * sy,
                box_w_v * sx,
                box_h_v * sy,
                RED,
                w,
                h,
            );

            let draw_score = |out: &mut Vec<UiVertex>, value: &str, box_x_v: f32| {
                let bounds = [box_x_v * sx, y_v * sy, box_w_v * sx, box_h_v * sy];
                txt.draw_centered(out, value, bounds, glyph_h_v * sy * 1.2, bright);
            };
            draw_score(out, &blue, blue_x_v);
            draw_score(out, &red, red_x_v);
        }
        UiMiniScores::Duel {
            icon_paths: _,
            blue,
            red,
        } => {
            let icon_count = shared_player_icon_count(ui);
            let icon_offset = duel_icon_atlas_offset(ui);
            let absolute_icon = |index: Option<u16>| {
                index.and_then(|index| u16::try_from(icon_offset + usize::from(index)).ok())
            };
            // CG_DrawDuelHUD: duelist1 is blue/left and duelist2 red/right,
            // including each clientInfo modelIcon beside the equal score boxes.
            const BLACK: [f32; 4] = [0.0, 0.0, 0.0, 0.70];
            const BLUE: [f32; 4] = [0.02, 0.40, 0.65, 0.70];
            const RED: [f32; 4] = [0.65, 0.01, 0.02, 0.70];
            const NAME: [f32; 4] = [0.60, 0.60, 0.60, 1.0];
            let blue_score = score_text(blue.score);
            let red_score = score_text(red.score);
            let score_glyph_w_v = 14.0 * ratio;
            let score_glyph_h_v = 22.0;
            let widest = blue_score.chars().count().max(red_score.chars().count()) as f32;
            let box_w_v = widest * score_glyph_w_v + 15.0 * ratio;
            let box_h_v = 20.0;
            let y_v = 8.0;
            let blue_x_v = 320.0 - box_w_v;
            let red_x_v = 320.0;
            rect(
                out,
                blue_x_v * sx,
                y_v * sy,
                box_w_v * sx,
                box_h_v * sy,
                BLUE,
                w,
                h,
            );
            rect(
                out,
                red_x_v * sx,
                y_v * sy,
                box_w_v * sx,
                box_h_v * sy,
                RED,
                w,
                h,
            );

            // Tayst: iconHeight = background.h - 3, blue icon sits one
            // virtual unit in from the left extension and red two units out.
            let icon_w_v = box_h_v * ratio;
            let icon_h_v = box_h_v - 3.0;
            player_icon_atlas_cell(
                out,
                icon_count,
                absolute_icon(blue.model_icon),
                (blue_x_v - icon_w_v + ratio) * sx,
                (y_v + 1.0) * sy,
                (icon_w_v - 3.0 * ratio) * sx,
                icon_h_v * sy,
                w,
                h,
            );
            player_icon_atlas_cell(
                out,
                icon_count,
                absolute_icon(red.model_icon),
                (red_x_v + box_w_v + 2.0 * ratio) * sx,
                (y_v + 1.0) * sy,
                (icon_w_v - 3.0 * ratio) * sx,
                icon_h_v * sy,
                w,
                h,
            );

            let draw_score = |out: &mut Vec<UiVertex>, value: &str, box_x_v: f32| {
                let bounds = [box_x_v * sx, y_v * sy, box_w_v * sx, box_h_v * sy];
                txt.draw_centered(out, value, bounds, score_glyph_h_v * sy, bright);
            };
            draw_score(out, &blue_score, blue_x_v);
            draw_score(out, &red_score, red_x_v);

            let name_glyph_h_v = 8.0;
            let name_h_v = name_glyph_h_v + 2.0;
            // Tayst's strips include one model-icon-width outside each score box.
            rect(
                out,
                (blue_x_v - icon_w_v) * sx,
                (y_v + box_h_v) * sy,
                (box_w_v + icon_w_v) * sx,
                name_h_v * sy,
                BLACK,
                w,
                h,
            );
            rect(
                out,
                red_x_v * sx,
                (y_v + box_h_v) * sy,
                (box_w_v + icon_w_v) * sx,
                name_h_v * sy,
                BLACK,
                w,
                h,
            );
            let name_px = name_h_v * sy * 1.1;
            let strip = [0.0, (y_v + box_h_v) * sy, 0.0, name_h_v * sy];
            let name_baseline = txt.baseline_in(strip, name_px);
            txt.draw_right(out, &blue.name, (blue_x_v + box_w_v - ratio) * sx, name_baseline, name_px, NAME);
            txt.draw(out, &red.name, (red_x_v + ratio) * sx, name_baseline, name_px, NAME);
        }
        _ => {}
    }
}

#[cfg(test)]
mod edge_mask_tests {
    use super::ImageEdgeMask;

    #[test]
    fn transparent_edges_get_no_border_runs() {
        // 64x64: opaque except a band along the right half of the top edge
        // and along the whole left edge.
        let (w, h) = (64usize, 64usize);
        let mut rgba = vec![255u8; w * h * 4];
        for y in 0..h {
            for x in 0..w {
                if (y < 3 && x >= 32) || x < 3 {
                    rgba[(y * w + x) * 4 + 3] = 0;
                }
            }
        }
        let mask = ImageEdgeMask::from_rgba(w as u32, h as u32, &rgba).unwrap();
        assert_eq!(mask.runs(0).collect::<Vec<_>>(), vec![(1.0 / 32.0, 0.5)]);
        assert_eq!(mask.runs(3).count(), 0);
        assert_eq!(mask.runs(1).collect::<Vec<_>>(), vec![(0.0, 1.0)]);
    }
}
