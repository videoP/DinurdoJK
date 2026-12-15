//! Hud notices.
use super::font::HudFont;
use crate::ui::{center_print_lines, ProportionalFont, UiSnapshot, UiVertex};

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

    if let Some(fight) = &print.fishing_fight {
        build_fishing_fight(out, ui, fight, w, h, print.y_fraction);
        return;
    }
    let lines = center_print_lines(&print.text);
    if lines.is_empty() {
        return;
    }
    let y_scale = h as f32 / 480.0;
    let center_y = 480.0 * print.y_fraction.clamp(0.0, 1.0) * y_scale;

    // CG_DrawCenterString: FONT_MEDIUM lines centred as a block around the
    // print's height (0.78 maps the medium role onto the small font metrics).
    let font = HudFont::new(ui, w, h);
    let line_step = 24.0 * 0.78 * y_scale;
    let line_h = HudFont::legacy_line(medium_font, 0.78, y_scale).min(line_step);
    let mut top = center_y - lines.len() as f32 * line_step * 0.5 + (line_step - line_h) * 0.5;
    for line in lines {
        font.draw_centered(out, &line, w as f32 * 0.5, top, line_h, [1.0, 1.0, 1.0, alpha]);
        top += line_step;
    }
}

// Native 2D HUD geometry; no new texture, shader or pipeline.
fn build_fishing_fight(
    out: &mut Vec<UiVertex>, ui: &UiSnapshot, fight: &crate::ui::UiFishingFight,
    w: u32, h: u32, y_fraction: f32,
) {
    use crate::ui::geometry::rect;
    let scale=(h as f32/480.0).min(w as f32/360.0);
    let cx=w as f32*0.5;
    let top=h as f32*y_fraction-38.0*scale;
    let x=cx-105.0*scale;
    let width=210.0*scale;
    let font=HudFont::new(ui,w,h);
    let white=[1.0,1.0,1.0,1.0];
    let tension=fight.tension;
    let color=if tension>0.85 {[1.0,0.25,0.18,1.0]} else if tension>=0.3 {[0.35,1.0,0.44,1.0]} else {[1.0,0.82,0.25,1.0]};
    rect(out,x-9.0*scale,top-5.0*scale,width+18.0*scale,81.0*scale,[0.02,0.03,0.04,0.78],w,h);
    font.draw_centered(out,&format!("Fish on! {:.1}m | line {:.1}m",fight.distance,fight.line_length),cx,top,13.0*scale,white);
    font.draw_centered(out,&format!("Tension {:.0}%",tension*100.0),cx,top+15.0*scale,10.0*scale,color);
    let y=top+28.0*scale;
    // Tidewater band 0.30..0.85; line breaks above 1.0. Show 20% overrun.
    for (lo,hi,c) in [(0.0,0.3,[0.68,0.48,0.12,1.0]),(0.3,0.85,[0.12,0.53,0.22,1.0]),(0.85,1.0,[0.7,0.27,0.12,1.0]),(1.0,1.2,[0.64,0.08,0.08,1.0])] {
        rect(out,x+width*lo/1.2,y,width*(hi-lo)/1.2,8.0*scale,c,w,h);
    }
    let marker=x+width*tension.clamp(0.0,1.2)/1.2;
    rect(out,marker-1.5*scale,y-2.0*scale,3.0*scale,12.0*scale,white,w,h);
    font.draw_centered(out,&format!("Fish stamina {:.0}%",fight.stamina*100.0),cx,top+39.0*scale,10.0*scale,white);
    rect(out,x,top+51.0*scale,width,4.0*scale,[0.21,0.22,0.24,1.0],w,h);
    rect(out,x,top+51.0*scale,width*fight.stamina.clamp(0.0,1.0),4.0*scale,[0.30,0.66,0.95,1.0],w,h);
    let hint=if tension>0.85 {"Lower rod / pay out line"} else if tension<0.3 {"Lift rod / reel in slack"} else if fight.paying_out {"Line paying out"} else if fight.reeling {"Reeling - keep tension in green"} else {"Move rod or reel to maintain tension"};
    font.draw_centered(out,hint,cx,top+59.0*scale,11.0*scale,color);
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
