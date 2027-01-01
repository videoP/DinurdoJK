//! Hud crosshair.
use crate::ui::{
    disc, gameplay_hud_visible, icon_cell_uv, rect, rect_outline, textured_rect_with_source,
    CrosshairSettings, ProportionalFont, UiSnapshot, UiVertex, CROSSHAIR_SHAPE_BASE,
    CROSSHAIR_STRENGTH_MAX, CROSSHAIR_STYLE_LINE, ICON_CROSSHAIR_BASE, ICON_FORCE_BASE,
    ICON_TEXTURE_SOURCE, SHELPER_CROSSHAIR,
};

#[allow(clippy::too_many_arguments)]
pub(in crate::ui) fn hud_line(
    out: &mut Vec<UiVertex>,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    width_px: f32,
    color: [f32; 4],
    width: u32,
    height: u32,
) {
    let dx = x1 - x0;
    let dy = y1 - y0;
    let len = (dx * dx + dy * dy).sqrt();
    if len <= f32::EPSILON {
        return;
    }
    let half = width_px.max(0.25) * 0.5;
    let nx = -dy / len * half;
    let ny = dx / len * half;
    let to_ndc = |x: f32, y: f32| {
        [
            x / width.max(1) as f32 * 2.0 - 1.0,
            1.0 - y / height.max(1) as f32 * 2.0,
        ]
    };
    let make = |x: f32, y: f32| UiVertex {
        position: to_ndc(x, y),
        uv: [0.0, 0.0],
        color: UiVertex::pack_color(color),
        textured: 0.0,
    };
    let a = make(x0 + nx, y0 + ny);
    let b = make(x0 - nx, y0 - ny);
    let c = make(x1 - nx, y1 - ny);
    let d = make(x1 + nx, y1 + ny);
    out.extend_from_slice(&[a, b, c, a, c, d]);
}

/// `CG_DrawCrosshairNames`: the aimed-at player's name, centred at y = 170.
pub(in crate::ui) fn build_crosshair_name(
    out: &mut Vec<UiVertex>,
    ui: &UiSnapshot,
    small_font: Option<&ProportionalFont>,
    w: u32,
    h: u32,
) {
    if ui.falling_death_active { return; }
    let Some(name) = &ui.crosshair_target.name else {
        return;
    };
    if (ui.crosshair.style == 0 && !ui.studio_crosshair_name) || name.alpha <= 0.001 {
        return;
    }
    let color = [
        name.color[0],
        name.color[1],
        name.color[2],
        name.alpha.clamp(0.0, 1.0),
    ];
    // The medium-font role (scale 0.78 of the small font), as for the centre print.
    let sy = h as f32 / 480.0;
    super::font::HudFont::new(ui, w, h).draw_centered(out, &name.text, w as f32 * 0.5, 170.0 * sy,
        super::font::HudFont::legacy_line(small_font, 0.78, sy), color);
}

pub(in crate::ui) fn build_force_select(
    out: &mut Vec<UiVertex>,
    ui: &UiSnapshot,
    small_font: Option<&ProportionalFont>,
    w: u32,
    h: u32,
) {
    if ui.native_replaced(crate::extensions::NativeHud::ForceSelect) { return; }
    // OpenJK/TaystJK forcePowerSorted[] and CG_DrawForceSelect().
    use super::movement::{FORCE_POWER_SORTED, FORCE_POWER_NAMES};
    // JK2 source: CODE-mp/cgame/cg_draw.c showPowersName[] / CT_ICON_BLUE.
    const JK2_NAMES: [&str; 18] = [
        "Heal", "Jump", "Speed", "Push", "Pull", "Mind Trick", "Grip",
        "Lightning", "Dark Rage", "Protect", "Absorb", "Team Heal",
        "Team Replenish", "Drain", "Seeing", "Saber Attack",
        "Saber Defend", "Saber Throw",
    ];
    let Some(selector) = ui.force_select else {
        return;
    };
    if ui.jk2_mode && ui.video.hud_style == 1 && selector.remaining_ms <= 130 { return; }
    let valid = |power: u8| {
        power < 18
            && selector.known_bits & (1_u32 << power) != 0
            && !matches!(power, 1 | 15 | 16 | 17)
    };
    if !valid(selector.selected) {
        return;
    }
    let Some(selected_sorted) = FORCE_POWER_SORTED
        .iter()
        .position(|&p| p == selector.selected)
    else {
        return;
    };

    let count = FORCE_POWER_SORTED
        .iter()
        .copied()
        .filter(|&power| valid(power))
        .count();
    if count == 0 {
        return;
    }

    // CG_DrawForceSelect: at most three neighbour icons on either side. For six
    // powers JKA intentionally uses 2 left / 3 right; for seven or more, 3 / 3.
    let hold_count = count - 1;
    let (left_count, right_count) = if hold_count == 0 {
        (0, 0)
    } else if count > 6 {
        (3, 3)
    } else {
        let left = hold_count / 2;
        (left, hold_count - left)
    };

    let sy = h as f32 / 480.0;
    let small = 30.0;
    let big = 60.0;
    let pad = 12.0;
    let center_x = 320.0;
    let y = 425.0;

    let draw_icon = |out: &mut Vec<UiVertex>, power: u8, x: f32, y: f32, size: f32| {
        let (uv0, uv1) = ui.icon_uv(ICON_FORCE_BASE + usize::from(power));
        // Virtual 640x480 UI coordinates, but preserve square image pixels
        // on widescreen: the old `sx` made Force icons 33% wider at 16:9.
        let x_px = w as f32 * 0.5 + (x - 320.0) * sy;
        textured_rect_with_source(
            out,
            x_px,
            y * sy,
            size * sy,
            size * sy,
            uv0,
            uv1,
            [1.0; 4],
            ui.icon_texture_source(ICON_FORCE_BASE + usize::from(power)),
            w,
            h,
        );
    };

    // Work backwards/forwards through forcePowerSorted[] with wrap, skipping
    // powers ForcePower_Valid() rejects. This is the important JKA behaviour;
    // neighbours are not simply clipped at either end of the sorted array.
    let mut sorted_index = selected_sorted;
    let mut hold_x = center_x - ((big * 0.5) + pad + small);
    for _ in 0..left_count {
        loop {
            sorted_index = if sorted_index == 0 {
                FORCE_POWER_SORTED.len() - 1
            } else {
                sorted_index - 1
            };
            let power = FORCE_POWER_SORTED[sorted_index];
            if valid(power) {
                draw_icon(out, power, hold_x, y, small);
                hold_x -= small + pad;
                break;
            }
        }
    }

    draw_icon(
        out,
        selector.selected,
        center_x - big * 0.5,
        y - (big - small) * 0.5,
        big,
    );

    sorted_index = selected_sorted;
    hold_x = center_x + big * 0.5 + pad;
    for _ in 0..right_count {
        loop {
            sorted_index = (sorted_index + 1) % FORCE_POWER_SORTED.len();
            let power = FORCE_POWER_SORTED[sorted_index];
            if valid(power) {
                draw_icon(out, power, hold_x, y, small);
                hold_x += small + pad;
                break;
            }
        }
    }

    let is_jk2_native = ui.jk2_mode && ui.video.hud_style == 1;
    let name = if is_jk2_native { JK2_NAMES[usize::from(selector.selected)] }
        else { FORCE_POWER_NAMES[usize::from(selector.selected)] };
    let tint = if is_jk2_native { [0.567, 0.685, 1.0, 0.75] } else { [1.0; 4] };
    super::font::HudFont::new(ui, w, h).draw_centered(out, name, w as f32 * 0.5, 455.0 * sy,
        super::font::HudFont::legacy_line(small_font, 0.55, sy), tint);
}

/// Build the ordinary JKA crosshair at an optional framebuffer coordinate.
/// The render thread uses this for dynamic crosshairs after late-latching.
pub fn build_crosshair_vertices(
    out: &mut Vec<UiVertex>,
    ui: &UiSnapshot,
    screen_position: Option<[f32; 2]>,
    w: u32,
    h: u32,
) {
    if ui.falling_death_active || !gameplay_hud_visible(ui, w, h) {
        return;
    }
    // TaystJK CG_DrawCrosshair: no ordinary crosshair over zoomMode 1 or 2,
    // except cg_crossHairScope 1. This shared entry point covers both the
    // cached screen-centred and the late-latched dynamic-crosshair paths.
    if ui.studio_hud_virtual_layout && ui.crosshair.style == 0 { return; }
    let helper_line = ui.strafe_helper.flags & SHELPER_CROSSHAIR != 0;
    // TaystJK DF_DrawStrafeHUD owns the line crosshair, separately from
    // CG_DrawCrosshair: it is fixed at 320,240, including in dynamic mode.
    // Draw it only in the stable HUD batch, never the projected render tail.
    if screen_position.is_some() && (helper_line || ui.crosshair.is_line_shape()) { return; }
    if !helper_line && ui.zoom_scope.is_some() && ui.crosshair.scope_mode != 1 {
        return;
    }
    let start=out.len();
    if ui.crosshair_target.spread > 0.0 {
        if helper_line || ui.crosshair.style != 0 { draw_spear_gun_crosshair(out, ui, screen_position, w, h); }
    } else if helper_line {
        let color = ui.crosshair_target.color.map_or_else(|| {
            let [r, g, b, a] = ui.crosshair.color;
            if r == 0 && g == 0 && b == 0 { [1.0, 1.0, 1.0, 1.0] }
            else { [f32::from(r)/255.0, f32::from(g)/255.0,
                    f32::from(b)/255.0, f32::from(a)/255.0] }
        }, |[r, g, b]| [r, g, b, 1.0]);
        let unit = super::layout::hud_art_scale(w, h);
        rect(out,
            w as f32 * 0.5 - ui.strafe_helper.line_width.clamp(0.25, 5.0) * unit * 0.5,
            h as f32 * 0.5 - 5.0 * unit,
            ui.strafe_helper.line_width.clamp(0.25, 5.0) * unit,
            10.0 * unit,
            color, w, h);
    } else {
        let crosshair = ui.crosshair;
        // CG_DrawCrosshair selects the .veh crosshairShader in modes 0/1,
        // not Smart (2). Keep DinurdoJK's fixed line helper separate.
        let vehicle = ui.vehicle_hud.as_ref().filter(|_| crosshair.dynamic < 2
            && crosshair.style != 0 && !crosshair.is_line_shape());
        let size_factor = crosshair_size_factor(crosshair, vehicle.is_some(), w, h);
        let drawn = vehicle.and_then(|hud| hud.crosshair_shader.as_ref()).is_some_and(|name| {
            draw_vehicle_reticle(out, ui, name, screen_position, w, h, size_factor)
        });
        if !drawn {
            build_crosshair_impl(
            out,
            crosshair,
            ui.crosshair_target.color,
            screen_position,
            ui.strafe_helper.line_width,
            w,
            h,
            Some(&ui.icon_atlas_uvs),
            Some(&ui.icon_shader_flags),
            size_factor,
            );
        }
    }
    if ui.crosshair.style != 0 {
        draw_hacking_bar(out, ui, screen_position, w, h);
    }
    // The Studio reuses its otherwise-unused CrosshairName layout slot to
    // position the *actual* crosshair. This transform only runs in Studio:
    // cg_hudCrosshairName and normal gameplay remain unchanged.
    if ui.studio_hud_virtual_layout && out.len()>start && w>0 && h>0 {
        let layout=ui.hud_layout.crosshair_name;
        let offset_px=super::layout::hud_offset_to_pixels(layout.offset, w, h);
        let center=screen_position.unwrap_or([w as f32*0.5,h as f32*0.5]);
        for v in &mut out[start..] {
            let x=(v.position[0]+1.0)*0.5*w as f32;
            let y=(1.0-v.position[1])*0.5*h as f32;
            let x=center[0]+(x-center[0])*layout.scale+offset_px[0];
            let y=center[1]+(y-center[1])*layout.scale+offset_px[1];
            v.position=[x*2.0/w as f32-1.0,1.0-y*2.0/h as f32];
        }
    }
}

/// The spear gun's own crosshair, in place of the chosen one: four arms as far out as a shot may stray, and two marks
/// below as a hint that the spear drops (near the drop at 5 to 8 m, not a measured scale).
fn draw_spear_gun_crosshair(out: &mut Vec<UiVertex>, ui: &UiSnapshot, screen_position: Option<[f32; 2]>, w: u32, h: u32) {
    let [cx, cy] = screen_position.unwrap_or([w as f32 * 0.5, h as f32 * 0.5]);
    let height = h as f32;
    let mut c = ui.crosshair_target.color.map_or_else(
        || ui.crosshair.color.map(|c| f32::from(c) / 255.0), |[r, g, b]| [r, g, b, 1.0]);
    c[3] *= ui.crosshair.strength.clamp(0.0, 1.0);
    let (gap, arm) = (ui.crosshair_target.spread * height, height * 0.012);
    let thick = (height / 540.0).round().max(1.0);
    for side in [-1.0_f32, 1.0] {
        let from = if side < 0.0 { -gap - arm } else { gap };
        rect(out, cx + from, cy - thick * 0.5, arm, thick, c, w, h);
        rect(out, cx - thick * 0.5, cy + from, thick, arm, c, w, h);
    }
    c[3] *= 0.7;
    for (drop, width) in [(0.022, 0.018), (0.042, 0.011)] {
        rect(out, cx - width * height * 0.5, cy + drop * height - thick * 0.5, width * height, thick, c, w, h);
    }
}

/// CG_DrawCrosshair: scale in virtual 640x480 units only when requested.
/// jaPRO keeps cg_drawCrosshair 10 in physical pixels.
fn crosshair_size_factor(settings: CrosshairSettings, vehicle: bool, w: u32, h: u32) -> f32 {
    if !settings.size_scale || settings.style == 10 { return 1.0; }
    super::layout::hud_art_scale(w, h) * if vehicle { 2.0 } else { 1.0 }
}

/// Authored vehicle art uses the existing extension/vehicle HUD shader atlas.
fn draw_vehicle_reticle(
    out: &mut Vec<UiVertex>, ui: &UiSnapshot, name: &str,
    screen_position: Option<[f32; 2]>, w: u32, h: u32, size_factor: f32,
) -> bool {
    use super::extensions::{EXT_IMAGE_SHADER_SOURCE_BASE, EXT_IMAGE_TEXTURE_SOURCE};
    let Some(index) = ui.extension_images.iter().position(|slot| slot == name) else { return false };
    let authored = ui.extension_shader_flags.get(index).copied().unwrap_or(false);
    let (uv0, uv1, source) = if authored {
        ([0.0, 0.0], [1.0, 1.0], EXT_IMAGE_SHADER_SOURCE_BASE + index as f32)
    } else {
        let Some(&(uv0, uv1)) = ui.extension_image_uvs.get(index) else { return false };
        if uv0 == uv1 { return false; }
        (uv0, uv1, EXT_IMAGE_TEXTURE_SOURCE)
    };
    let [cx, cy] = screen_position.unwrap_or([w as f32 * 0.5, h as f32 * 0.5]);
    let side = ui.crosshair.size.clamp(4.0, 96.0) * size_factor;
    let mut color = ui.crosshair_target.color.map_or_else(|| {
        ui.crosshair.color.map(|c| f32::from(c) / 255.0)
    }, |[r, g, b]| [r, g, b, 1.0]);
    color[3] *= ui.crosshair.strength.clamp(0.0, 1.0);
    textured_rect_with_source(out, cx - side * 0.5, cy - side * 0.5,
        side, side, uv0, uv1, color, source, w, h);
    true
}

/// Faithful TaystJK CG_DrawHaqrBar (cg_draw.c). The yellow region represents
/// time *remaining*, not time completed. Source geometry is in virtual 640x480
/// units, with the same widescreen widthRatioCoef used by the old renderer.
fn draw_hacking_bar(
    out: &mut Vec<UiVertex>,
    ui: &UiSnapshot,
    screen_position: Option<[f32; 2]>,
    w: u32,
    h: u32,
) {
    let Some(hack) = ui.hack_progress else { return; };
    if hack.base_time <= 0 || w == 0 || h == 0 { return; }

    const HEALTH_WIDTH: f32 = 50.0;
    const HEALTH_HEIGHT: f32 = 5.0;
    let sx = w as f32 / 640.0;
    let sy = h as f32 / 480.0;
    let ratio = crate::lagometer::width_ratio_coef(w, h);
    let [cx, cy] = screen_position.unwrap_or([w as f32 * 0.5, h as f32 * 0.5]);
    let ch_w = ui.crosshair.size;
    let ch_h = ui.crosshair.size;
    let ch_x = cx / sx - ch_w * 0.5;
    let ch_y = cy / sy - ch_h * 0.5;
    let x = ch_x + (ch_w * 0.5 - HEALTH_WIDTH * 0.5) * ratio;
    let y = ch_y + ch_h + 8.0;
    let percent = (hack.end_time as f32 - hack.time as f32)
        / hack.base_time as f32 * HEALTH_WIDTH * ratio;
    // CG_DrawHaqrBar returns rather than clamping when the remaining-time
    // calculation is outside the original bounds.
    if percent > HEALTH_WIDTH || percent < 1.0 { return; }

    // CG_DrawRect(x,y,50*ratio,5,1,black), equivalent 4-pixel border.
    let width = HEALTH_WIDTH * ratio;
    let edge = 1.0;
    let black = [0.0, 0.0, 0.0, 1.0];
    rect(out, x*sx, y*sy, width*sx, edge*sy, black, w, h);
    rect(out, x*sx, (y+HEALTH_HEIGHT-edge)*sy, width*sx, edge*sy, black, w, h);
    rect(out, x*sx, (y+edge)*sy, edge*sx, (HEALTH_HEIGHT-2.0*edge)*sy, black, w, h);
    rect(out, (x+width-edge)*sx, (y+edge)*sy, edge*sx, (HEALTH_HEIGHT-2.0*edge)*sy, black, w, h);
    rect(out, (x+ratio)*sx, (y+1.0)*sy,
         (percent-ratio)*sx, (HEALTH_HEIGHT-1.0)*sy,
         [1.0, 1.0, 0.0, 0.4], w, h);
    rect(out, (x+percent)*sx, (y+1.0)*sy,
         ((HEALTH_WIDTH-1.0)*ratio-percent)*sx, (HEALTH_HEIGHT-1.0)*sy,
         [0.5, 0.5, 0.5, 0.1], w, h);

    let icon = super::movement::ICON_HACK_TECH;
    let (uv0, uv1) = ui.icon_uv(icon);
    textured_rect_with_source(
        out, x*sx, (y-HEALTH_WIDTH)*sy,
        HEALTH_WIDTH*ratio*sx, HEALTH_WIDTH*sy,
        uv0, uv1, [1.0; 4], ui.icon_texture_source(icon), w, h,
    );
}

pub(in crate::ui) fn build_crosshair(
    out: &mut Vec<UiVertex>,
    crosshair: CrosshairSettings,
    target_color: Option<[f32; 3]>,
    screen_position: Option<[f32; 2]>,
    line_width: f32,
    w: u32,
    h: u32,
) {
    build_crosshair_impl(out, crosshair, target_color, screen_position, line_width, w, h, None, None, crosshair_size_factor(crosshair, false, w, h));
}

/// Settings-page preview: one crosshair at `center` (pixels).
pub(in crate::ui) fn draw_sample(out: &mut Vec<UiVertex>, sample: CrosshairSettings, center: [f32; 2],
    line_width: f32, w: u32, h: u32, ui: &UiSnapshot) {
    build_crosshair_impl(out, sample, None, Some(center), line_width, w, h,
        Some(&ui.icon_atlas_uvs), Some(&ui.icon_shader_flags), 1.0);
}

fn build_crosshair_impl(
    out: &mut Vec<UiVertex>,
    crosshair: CrosshairSettings,
    target_color: Option<[f32; 3]>,
    screen_position: Option<[f32; 2]>,
    line_width: f32,
    w: u32,
    h: u32,
    atlas_uvs: Option<&[([f32; 2], [f32; 2])]>,
    shader_flags: Option<&[bool]>,
    size_factor: f32,
) {
    if crosshair.style == 0 {
        return;
    }

    let [cx, cy] = screen_position.unwrap_or([w as f32 * 0.5, h as f32 * 0.5]);
    // Stock JKA's default is cg_crosshairSize 24, but the source artwork has
    // transparent padding. Scale procedural geometry by 2/3 so 24 retains the
    // apparent size of DinurdoJK's previous 16px crosshair.
    let size = crosshair.size.clamp(4.0, 96.0) * size_factor * (2.0 / 3.0);
    let half = size * 0.5;
    let thickness = (size / 8.0).clamp(1.0, 4.0);
    let gap_max = (half - thickness * 0.5).max(0.5);
    let gap = (size / 8.0).clamp(0.5, gap_max);
    let arm = (half - gap).max(1.0);
    // CG_DrawCrosshair sets the identified colour with alpha 1.
    let mut c = match target_color {
        Some([r, g, b]) => [r, g, b, 1.0],
        None => [
            f32::from(crosshair.color[0]) / 255.0,
            f32::from(crosshair.color[1]) / 255.0,
            f32::from(crosshair.color[2]) / 255.0,
            f32::from(crosshair.color[3]) / 255.0,
        ],
    };
    // Strength below 1 fades everything; above 1 only the images change (below).
    let strength = crosshair.strength.clamp(0.0, CROSSHAIR_STRENGTH_MAX);
    c[3] *= strength.min(1.0);

    let hbar = |out: &mut Vec<UiVertex>, x: f32, y: f32, width: f32| {
        rect(out, x, y - thickness * 0.5, width, thickness, c, w, h);
    };
    let vbar = |out: &mut Vec<UiVertex>, x: f32, y: f32, height: f32| {
        rect(out, x - thickness * 0.5, y, thickness, height, c, w, h);
    };

    if let Some(image) = crosshair.image_index() {
        // The retail artwork carries transparent padding, so the image is drawn
        // `size` pixels square, which matches the apparent size of the shapes above.
        let side = crosshair.size.clamp(4.0, 96.0) * size_factor;
        let index = ICON_CROSSHAIR_BASE + image;
        let shader_authored = shader_flags
            .and_then(|flags| flags.get(index).copied()).unwrap_or(false);
        let (uv0, uv1) = if shader_authored { ([0.0, 0.0], [1.0, 1.0]) }
            else { atlas_uvs.and_then(|uvs| uvs.get(index).copied())
                .unwrap_or_else(|| icon_cell_uv(index)) };
        // The stock artwork is thin and translucent. Above 100% strength the same
        // image is drawn again, each pass raising the coverage of its faint pixels;
        // up to three extra passes at the maximum, the last one fractional.
        let extra = (strength - 1.0).max(0.0) * 3.0;
        let passes = 1 + extra.ceil() as usize;
        for pass in 0..passes {
            let weight = if pass == 0 {
                1.0
            } else {
                (extra - (pass - 1) as f32).min(1.0)
            };
            textured_rect_with_source(
                out,
                cx - side * 0.5,
                cy - side * 0.5,
                side,
                side,
                uv0,
                uv1,
                [c[0], c[1], c[2], c[3] * weight],
                if shader_authored {
                    crate::ui::ICON_SHADER_SOURCE_BASE + index as f32
                } else { ICON_TEXTURE_SOURCE },
                w,
                h,
            );
        }
        return;
    }

    if crosshair.style == CROSSHAIR_STYLE_LINE {
        // A vertical line 1.25x the length of the plus (`size` px, resolution
        // independent like the other shapes), cg_strafeHelperLineWidth units thick in
        // a 640x480 space like the strafehelper's lines.
        let line_w = line_width.clamp(0.25, 5.0)
            * super::layout::hud_art_scale(w, h);
        let line_h = size * 1.25;
        rect(
            out,
            cx - line_w * 0.5,
            cy - line_h * 0.5,
            line_w,
            line_h,
            c,
            w,
            h,
        );
        return;
    }

    match crosshair.style.saturating_sub(CROSSHAIR_SHAPE_BASE) {
        // Classic split cross: the shape DinurdoJK used before this setting.
        1 => {
            hbar(out, cx - half, cy, arm);
            hbar(out, cx + gap, cy, arm);
            vbar(out, cx, cy - half, arm);
            vbar(out, cx, cy + gap, arm);
        }
        // Circular dot.
        2 => {
            let dot = (thickness * 1.6).clamp(2.0, 6.0);
            disc(out, cx, cy, dot * 0.5, 16, c, w, h);
        }
        // Solid plus.
        3 => {
            hbar(out, cx - half, cy, size);
            vbar(out, cx, cy - half, size);
        }
        // Split cross plus center dot.
        4 => {
            hbar(out, cx - half, cy, arm);
            hbar(out, cx + gap, cy, arm);
            vbar(out, cx, cy - half, arm);
            vbar(out, cx, cy + gap, arm);
            let dot = thickness.max(2.0);
            disc(out, cx, cy, dot * 0.5, 16, c, w, h);
        }
        // Side brackets.
        5 => {
            let bracket_h = size * 0.7;
            let cap = (size * 0.2).max(thickness);
            vbar(out, cx - half, cy - bracket_h * 0.5, bracket_h);
            vbar(out, cx + half, cy - bracket_h * 0.5, bracket_h);
            hbar(out, cx - half, cy - bracket_h * 0.5, cap);
            hbar(out, cx - half, cy + bracket_h * 0.5, cap);
            hbar(out, cx + half - cap, cy - bracket_h * 0.5, cap);
            hbar(out, cx + half - cap, cy + bracket_h * 0.5, cap);
        }
        // Square outline.
        _ => {
            rect_outline(out, cx - half, cy - half, size, size, thickness, c, w, h);
        }
    }
}

#[cfg(test)]
mod icon_aspect_tests {
    use super::*;

    #[test]
    fn procedural_line_width_uses_height_not_widescreen_width() {
        let settings = CrosshairSettings { style: CROSSHAIR_STYLE_LINE, ..Default::default() };
        for (w, h) in [(1280, 720), (2560, 720), (3440, 1440)] {
            let mut vertices = Vec::new();
            build_crosshair(&mut vertices, settings, None, None, 2.0, w, h);
            let x = vertices.iter().map(|v| (v.position[0] + 1.0) * w as f32 / 2.0);
            let width = x.clone().fold(f32::NEG_INFINITY, f32::max)
                - x.fold(f32::INFINITY, f32::min);
            assert!((width - 2.0 * h as f32 / 480.0).abs() < 0.01);
        }
    }

    #[test]
    fn taystjk_hack_timer_uses_stock_icon_and_depleting_bar() {
        let mut ui = UiSnapshot::default();
        ui.video.draw_2d = true;
        ui.hack_progress = Some(crate::ui::UiHackProgress {
            end_time: 2_000, base_time: 1_000, time: 1_500,
        });
        let (w, h) = (1920_u32, 1080_u32);
        assert_eq!(
            super::super::movement::ICON_NAMES[super::super::movement::ICON_HACK_TECH],
            "gfx/mp/c_icon_tech"
        );

        let mut baseline = Vec::new();
        let mut no_hack = ui.clone();
        no_hack.hack_progress = None;
        build_crosshair_vertices(&mut baseline, &no_hack, None, w, h);
        let mut vertices = Vec::new();
        build_crosshair_vertices(&mut vertices, &ui, None, w, h);
        // CG_DrawRect = four strips, CG_FillRect = two regions, CG_DrawPic = icon.
        assert_eq!(vertices.len() - baseline.len(), 7 * 6);

        let new_vertices = &vertices[baseline.len()..];
        let yellow_quad = &new_vertices[4*6..5*6];
        let bar_width = yellow_quad.iter().map(|v| (v.position[0]+1.0)*w as f32*0.5);
        let bar_width = bar_width.clone().fold(f32::NEG_INFINITY, f32::max)
            - bar_width.fold(f32::INFINITY, f32::min);
        // Half of 50 virtual units, minus the 1-unit widescreen inset.
        let ratio = crate::lagometer::width_ratio_coef(w,h);
        let expected = (25.0*ratio - ratio)*w as f32/640.0;
        assert!((bar_width-expected).abs() < 0.02);

        let icon_quad = &new_vertices[6*6..7*6];
        let bounds = |axis: usize| {
            let coords = icon_quad.iter().map(|v| if axis == 0 {
                (v.position[0]+1.0)*w as f32*0.5
            } else { (1.0-v.position[1])*h as f32*0.5 });
            coords.clone().fold(f32::NEG_INFINITY, f32::max)
                - coords.fold(f32::INFINITY, f32::min)
        };
        assert!((bounds(0)-bounds(1)).abs() < 0.02);

        // Source returns without drawing once the remaining time is below 1.
        ui.hack_progress.as_mut().unwrap().time = 2_000;
        vertices.clear();
        build_crosshair_vertices(&mut vertices, &ui, None, w, h);
        assert_eq!(vertices.len(), baseline.len());
    }

    #[test]
    fn force_selector_artwork_remains_square_on_widescreen() {
        let mut ui = UiSnapshot::default();
        ui.video.draw_hud = true;
        ui.force_select = Some(crate::ui::UiForceSelect {
            selected: 5, known_bits: (1 << 5) | (1 << 2),
            remaining_ms: 1400,
        });
        let (w, h) = (1920_u32, 1080_u32);
        let mut vertices = Vec::new();
        build_force_select(&mut vertices, &ui, None, w, h);
        let quad = &vertices[0..6];
        let xx = quad.iter().map(|v| (v.position[0] + 1.0) * w as f32 / 2.0).collect::<Vec<_>>();
        let yy = quad.iter().map(|v| (1.0 - v.position[1]) * h as f32 / 2.0).collect::<Vec<_>>();
        let rw = xx.iter().cloned().fold(f32::NEG_INFINITY, f32::max)
            - xx.iter().cloned().fold(f32::INFINITY, f32::min);
        let rh = yy.iter().cloned().fold(f32::NEG_INFINITY, f32::max)
            - yy.iter().cloned().fold(f32::INFINITY, f32::min);
        assert!((rw - rh).abs() < 0.01);
        ui.native_hidden = crate::extensions::NativeHudMask::from_names(
            &["force_select".to_string()]).unwrap();
        vertices.clear();
        build_force_select(&mut vertices, &ui, None, w, h);
        assert!(vertices.is_empty());
        ui.video.draw_hud = false;
        build_force_select(&mut vertices, &ui, None, w, h);
        assert!(!vertices.is_empty());
    }
}
