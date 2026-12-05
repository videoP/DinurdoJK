//! Shared visual language for every egui menu surface.
//!
//! The top bar, Setup tab strip, settings pages and modal dialogs all pull
//! their colors, metrics and widgets from here so the menu reads as one
//! system instead of a pile of one-off panels. The language is deliberately
//! flat: square corners everywhere, hairline rules for structure, and filled
//! states that stay dark enough for light text to keep a comfortable contrast
//! ratio over the live scene behind the panel.

// ---------------------------------------------------------------- palette --
//
// The menu's colours come from one of the schemes in `crate::palette`, picked
// at Setup -> Interface -> PALETTE (`ui_palette`). Each token below is a
// function so a scheme change repaints the very next frame; they are named in
// capitals because they stand in for the constants every menu page reads.
// Classic and Celadon are immutable presets; users can override each token.

use crate::palette::{Scheme, Token};

macro_rules! tokens {
    ($($name:ident => $token:ident),* $(,)?) => { $(
        #[allow(non_snake_case)]
        #[inline]
        pub(super) fn $name() -> egui::Color32 { Token::$token.egui() }
    )* };
}

tokens! {
    CHROME => MenuChrome,
    SURFACE => MenuSurface,
    SURFACE_ALT => MenuSurfaceAlt,
    INSET => MenuInset,
    CONTROL => MenuControl,
    CONTROL_HOVER => MenuControlHover,
    CONTROL_SELECTED => MenuControlSelected,
    CONTROL_SELECTED_HOVER => MenuControlSelectedHover,
    HAIRLINE => MenuHairline,
    LINE => MenuLine,
    LINE_STRONG => MenuLineStrong,
    ACCENT => MenuAccent,
    ACCENT_DEEP => MenuAccentDeep,
    ACCENT_HOVER => MenuAccentHover,
    TEXT => MenuText,
    TEXT_DIM => MenuTextDim,
    TEXT_FAINT => MenuTextFaint,
    TEXT_DISABLED => MenuTextDisabled,
    WARNING => MenuWarning,
    WARNING_DEEP => MenuWarningDeep,
    DANGER => MenuDanger,
    SHADOW => MenuShadow,
    VIDEO_SCRIM => MenuVideoScrim,
    RAIL_FILL => MenuRailFill,
    PANEL_FILL => MenuPanelFill,
}

/// `classic` under the Classic scheme and `other` under any other: for the few
/// colours that are literals at their call site rather than tokens. Under a
/// light theme the Classic literal is used with its lightness mirrored.
pub(super) fn pick(classic: egui::Color32, other: egui::Color32) -> egui::Color32 {
    if !crate::palette::is_light() {
        return pick_dark(classic, other);
    }
    let [r, g, b, a] = classic.to_srgba_unmultiplied();
    let shift = 255 - i16::from(r.max(g).max(b)) - i16::from(r.min(g).min(b));
    let mirror = |v: u8| (i16::from(v) + shift).clamp(0, 255) as u8;
    egui::Color32::from_rgba_unmultiplied(mirror(r), mirror(g), mirror(b), a)
}

/// [`pick`] for surfaces that stay dark under a light theme (Render Studio).
pub(super) fn pick_dark(classic: egui::Color32, other: egui::Color32) -> egui::Color32 {
    if crate::palette::active() == Scheme::Classic { classic } else { other }
}

/// The strongest foreground on a menu surface: white, or the text colour on a
/// light theme.
pub(super) fn bright() -> egui::Color32 {
    if crate::palette::is_light() { TEXT() } else { egui::Color32::WHITE }
}

// ---------------------------------------------------------------- metrics --

pub(super) const TOP_BAR_H: f32 = 44.0;
pub(super) const FOOTER_H: f32 = 40.0;
/// Menus are squared-off throughout: inputs, buttons, dialogs and popups.
pub(super) const CORNER: egui::CornerRadius = egui::CornerRadius::ZERO;

/// egui zoom derived from the drawable height so the menu keeps a usable
/// physical size from 900p up to 4K without a manual UI-scale setting.
pub(super) fn zoom_for_height(height: f32) -> f32 {
    (height / 1080.0).clamp(0.85, 2.0)
}

// ------------------------------------------------------------------ style --

fn widget(
    bg_fill: egui::Color32,
    weak_bg_fill: egui::Color32,
    stroke: egui::Color32,
    text: egui::Color32,
) -> egui::style::WidgetVisuals {
    egui::style::WidgetVisuals {
        bg_fill,
        weak_bg_fill,
        bg_stroke: egui::Stroke::new(1.0_f32, stroke),
        corner_radius: CORNER,
        fg_stroke: egui::Stroke::new(1.0_f32, text),
        expansion: 0.0,
    }
}

pub(super) fn apply(ctx: &egui::Context) {
    // One egui theme slot whatever the OS prefers, so Windows never swaps the
    // visuals behind these styles. Its defaults follow our palette's lightness.
    ctx.options_mut(|options| options.theme_preference = egui::ThemePreference::Dark);
    let mut visuals = if crate::palette::is_light() { egui::Visuals::light() } else { egui::Visuals::dark() };
    visuals.panel_fill = SURFACE();
    visuals.window_fill = SURFACE();
    visuals.window_stroke = egui::Stroke::new(1.0_f32, LINE_STRONG());
    visuals.window_corner_radius = CORNER;
    visuals.menu_corner_radius = CORNER;
    // A soft, low drop shadow lifts popups and dialogs off the page without
    // the hard outline the flat theme used to rely on.
    visuals.window_shadow = egui::epaint::Shadow { offset: [0, 6], blur: 18, spread: 0, color: egui::Color32::from_black_alpha(110) };
    visuals.popup_shadow = egui::epaint::Shadow { offset: [0, 4], blur: 12, spread: 0, color: egui::Color32::from_black_alpha(90) };
    visuals.extreme_bg_color = INSET();
    visuals.faint_bg_color = SURFACE_ALT();
    visuals.code_bg_color = INSET();
    visuals.warn_fg_color = WARNING();
    visuals.error_fg_color = DANGER();
    visuals.hyperlink_color = ACCENT();
    visuals.override_text_color = None;
    visuals.weak_text_color = Some(TEXT_FAINT());
    visuals.selection.bg_fill = CONTROL_SELECTED();
    visuals.selection.stroke = egui::Stroke::new(1.0_f32, TEXT());
    visuals.slider_trailing_fill = true;
    visuals.handle_shape = egui::style::HandleShape::Rect { aspect_ratio: 0.35 };
    visuals.interact_cursor = Some(egui::CursorIcon::PointingHand);
    visuals.indent_has_left_vline = false;
    visuals.striped = false;
    visuals.disabled_alpha = 0.45;

    visuals.widgets.noninteractive = widget(SURFACE(), SURFACE(), HAIRLINE(), TEXT_DIM());
    visuals.widgets.inactive = widget(CONTROL(), CONTROL(), LINE(), TEXT_DIM());
    visuals.widgets.hovered = widget(CONTROL_HOVER(), CONTROL_HOVER(), LINE_STRONG(), TEXT());
    visuals.widgets.active = widget(CONTROL_SELECTED(), CONTROL_SELECTED(), ACCENT(), TEXT());
    visuals.widgets.open = widget(CONTROL_HOVER(), CONTROL_HOVER(), LINE_STRONG(), TEXT());
    // Slider rails and check boxes read their fill from `inactive.bg_fill`.
    // The rail sits over the live world on the Video page, where the near-black
    // INSET() tone vanished; a hairline-strong grey stays visible on both.
    visuals.widgets.inactive.bg_fill = LINE();
    visuals.widgets.hovered.bg_fill = LINE_STRONG();

    ctx.set_visuals(visuals);

    ctx.global_style_mut(|style| {
        use egui::{FontFamily::Proportional, FontId, TextStyle};
        style.text_styles = [
            (TextStyle::Heading, FontId::new(21.0, Proportional)),
            (TextStyle::Body, FontId::new(13.5, Proportional)),
            (TextStyle::Button, FontId::new(13.0, Proportional)),
            (TextStyle::Small, FontId::new(11.5, Proportional)),
            (
                TextStyle::Monospace,
                FontId::new(12.5, egui::FontFamily::Monospace),
            ),
        ]
        .into();

        // Selecting label text with the mouse looked like a bug on a game
        // menu, and every label here is a caption rather than content.
        style.interaction.selectable_labels = false;
        style.interaction.multi_widget_text_select = false;
        style.wrap_mode = Some(egui::TextWrapMode::Extend);

        style.spacing.item_spacing = egui::vec2(8.0, 6.0);
        style.spacing.button_padding = egui::vec2(11.0, 5.0);
        style.spacing.interact_size = egui::vec2(24.0, 22.0);
        style.spacing.slider_rail_height = 5.0;
        style.spacing.icon_width = 15.0;
        style.spacing.icon_width_inner = 9.0;
        style.spacing.menu_margin = egui::Margin::same(4);
        style.spacing.combo_width = 60.0;
        style.spacing.scroll.bar_width = 9.0;
        style.spacing.scroll.floating = false;
        style.spacing.scroll.bar_inner_margin = 2.0;
        style.spacing.scroll.bar_outer_margin = 0.0;
    });
}

// ------------------------------------------------------------ primitives --

pub(super) fn plain(text: &str, size: f32, color: egui::Color32) -> egui::RichText {
    egui::RichText::new(text).size(size).color(color)
}

pub(super) fn label(ui: &mut egui::Ui, text: egui::RichText) -> egui::Response {
    ui.add(egui::Label::new(text).selectable(false))
}

/// Draws `text` with a tight dark-blue halo.
///
/// The Video page deliberately leaves the world un-blurred behind it so the
/// effect of a setting is visible while it is being changed. That means every
/// caption has to stay legible over arbitrary geometry, which the halo buys
/// without painting a slab of panel behind the text.
pub(super) fn glow_text(
    painter: &egui::Painter,
    pos: egui::Pos2,
    anchor: egui::Align2,
    text: &str,
    font: egui::FontId,
    color: egui::Color32,
) {
    // A drop shadow, not an outline: ringing the glyphs on all sides made the
    // text look embossed against bright geometry.
    for offset in [egui::vec2(1.0, 1.0), egui::vec2(1.0, 0.0)] {
        painter.text(pos + offset, anchor, text, font.clone(), SHADOW());
    }
    painter.text(pos, anchor, text, font, color);
}

/// [`glow_text`] for a run that wraps at `wrap_width`. Returns its size.
fn glow_wrapped(
    painter: &egui::Painter,
    pos: egui::Pos2,
    text: &str,
    font: egui::FontId,
    color: egui::Color32,
    wrap_width: f32,
) -> egui::Vec2 {
    let galley = painter.layout(text.to_owned(), font, color, wrap_width.max(40.0));
    for offset in [egui::vec2(1.0, 1.0), egui::vec2(1.0, 0.0)] {
        painter.galley_with_override_text_color(pos + offset, galley.clone(), SHADOW());
    }
    let size = galley.size();
    painter.galley(pos, galley, color);
    size
}

/// A haloed text run laid out as a widget, for use inside a control column.
/// It wraps at the space left in the column instead of running past it.
pub(super) fn glow_label(ui: &mut egui::Ui, text: &str, size: f32, color: egui::Color32) {
    let font = egui::FontId::proportional(size);
    let wrap_width = ui.available_width().max(40.0);
    let galley = ui
        .painter()
        .layout(text.to_owned(), font.clone(), color, wrap_width);
    let (rect, _) = ui.allocate_exact_size(galley.size(), egui::Sense::hover());
    let painter = ui.painter().clone();
    glow_wrapped(&painter, rect.left_top(), text, font, color, wrap_width);
}

/// One option inside a segmented control.
pub(super) fn chip(ui: &mut egui::Ui, text: &str, selected: bool) -> egui::Response {
    chip_sized(ui, text, selected, None)
}

/// A [`chip`] with a fixed width, for grids of options that should line up.
/// Text wider than the chip is clipped to it.
pub(super) fn chip_sized(
    ui: &mut egui::Ui,
    text: &str,
    selected: bool,
    width: Option<f32>,
) -> egui::Response {
    let font = egui::FontId::proportional(12.5);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font.clone(), TEXT());
    let size = egui::vec2(width.unwrap_or(galley.size().x + 20.0), 23.0);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    let painter = ui.painter().clone();
    let pending = controls_are_pending(ui);
    let fill = match (selected, response.hovered(), pending) {
        (true, false, true) => WARNING_DEEP(),
        (true, true, true) => WARNING_DEEP().lerp_to_gamma(WARNING(), 0.35),
        (true, false, false) => CONTROL_SELECTED(),
        (true, true, false) => CONTROL_SELECTED_HOVER(),
        (false, false, _) => CONTROL(),
        (false, true, _) => CONTROL_HOVER(),
    };
    painter.rect_filled(rect,egui::CornerRadius::ZERO, fill);
    if selected {
        painter.rect_stroke(rect,egui::CornerRadius::ZERO, egui::Stroke::new(1.0, if pending { WARNING() } else { ACCENT() }), egui::StrokeKind::Inside);
    }
    painter.with_clip_rect(rect).text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        text,
        font,
        if selected { if pending { TEXT() } else { ACCENT() } } else { TEXT_DIM() },
    );
    response
}

/// Which stored setting a row's label restores when it is clicked.
///
/// Rows carry a tag rather than a reset closure because the closure would have
/// to borrow `App` mutably at the same time as the control closure does. The
/// tag is posted to egui's frame storage and drained once, after the page has
/// been built, by `App::apply_pending_reset`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Reset {
    /// Row has no stored default worth restoring.
    None,
    /// A `ui::VIDEO_ROW_*` row.
    Video(usize),
    /// Live world-foliage sway control on Environment -> Surfaces.
    FoliageWind,
    /// A split-toning control, identified by its archived cvar.
    Color(&'static str),
    /// Glass controls restore the selected style's preset value.
    Glass(&'static str),
    /// One split-toning color picker backed by hue + saturation cvars.
    ColorPair(&'static str, &'static str),
    /// A `ui::ENV_ROW_*` row.
    Environment(usize),
    /// A `ui::CLOUD_ROW_*` row.
    CloudTuning(usize),
    /// A client-side visual-physics field on Video -> Physics.
    Physics(u8),
    /// A global ocean setting, indexed by `OceanField`.
    Ocean(u8),
    /// A per-cascade ocean setting: cascade index, then `OceanField`.
    OceanCascade(u8, u8),
}

/// Read-only preview metadata for one settings row affected by a hovered
/// quality preset. Hovering never applies a preset; it only changes how the row
/// is painted so the destination state is visible in place.
#[derive(Clone)]
pub(super) struct PresetRowPreview {
    pub reset: Reset,
    pub target_label: Option<String>,
}

fn controls_are_pending(ui: &egui::Ui) -> bool {
    ui.visuals().selection.stroke.color == WARNING()
}

// ----------------------------------------------------------------- layout --

/// Section heading with a rule that runs to the right edge.
pub(super) fn section(ui: &mut egui::Ui, title: &str, detail: &str) {
    ui.add_space(16.0);
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 24.0), egui::Sense::hover());
    let painter = ui.painter().clone();
    // A short lit blade marks each section, the caption follows it, and a
    // hairline runs out to the panel edge.
    let blade_x = rect.left() + 1.5;
    super::egui_menu::holo::blade(
        &painter,
        egui::pos2(blade_x, rect.center().y - 7.0),
        egui::pos2(blade_x, rect.center().y + 7.0),
        2.0,
        ACCENT(),
        0.9,
    );
    let font = egui::FontId::proportional(13.0);
    let galley = painter.layout_no_wrap(title.to_owned(), font.clone(), ACCENT());
    glow_text(
        &painter,
        rect.left_center() + egui::vec2(12.0, 0.0),
        egui::Align2::LEFT_CENTER,
        title,
        font,
        ACCENT(),
    );
    let rule_x = rect.left() + 12.0 + galley.size().x + 12.0;
    if rule_x < rect.right() {
        painter.rect_filled(
            egui::Rect::from_min_size(
                egui::pos2(rule_x, rect.center().y),
                egui::vec2(rect.right() - rule_x, 1.0),
            ),
            egui::CornerRadius::ZERO,
            HAIRLINE(),
        );
    }
    if !detail.is_empty() {
        // Wrapped rather than clipped: long captions used to run past the
        // panel edge and into the world view.
        let font = egui::FontId::proportional(11.5);
        let painter = ui.painter().clone();
        let galley = painter.layout(detail.to_owned(), font.clone(), TEXT_FAINT(), width);
        let shadow = painter.layout(detail.to_owned(), font, SHADOW(), width);
        let (detail_rect, _) = ui.allocate_exact_size(
            egui::vec2(width, galley.size().y.max(16.0)),
            egui::Sense::hover(),
        );
        for offset in [egui::vec2(1.0, 1.0), egui::vec2(1.0, 0.0)] {
            painter.galley(detail_rect.left_top() + offset, shadow.clone(), SHADOW());
        }
        painter.galley(detail_rect.left_top(), galley, TEXT_FAINT());
    }
    ui.add_space(4.0);
}

#[derive(Clone)]
struct SearchJump {
    label: String,
    until: f64,
    scrolled: bool,
}

fn search_jump_id() -> egui::Id { egui::Id::new("jka_settings_jump") }

pub(super) fn jump_to_setting(ctx: &egui::Context, label: &str) {
    let until = ctx.input(|input| input.time) + 2.0;
    ctx.data_mut(|data| data.insert_temp(search_jump_id(), SearchJump {
        label: label.to_owned(), until, scrolled: false,
    }));
}

/// A full-width banner used for "needs apply" and similar page-level notices.
pub(super) fn banner(ui: &mut egui::Ui, text: &str, color: egui::Color32) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 26.0), egui::Sense::hover());
    let painter = ui.painter().clone();
    painter.rect_filled(rect, egui::CornerRadius::ZERO, SURFACE_ALT());
    painter.rect_filled(
        egui::Rect::from_min_size(rect.left_top(), egui::vec2(2.0, rect.height())),
        egui::CornerRadius::ZERO,
        color,
    );
    painter.text(
        egui::pos2(rect.left() + 12.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        text,
        egui::FontId::proportional(11.5),
        color,
    );
}

/// Primary call-to-action button. Square, filled, light text.
pub(super) fn primary_button(ui: &mut egui::Ui, text: &str) -> egui::Response {
    let font = egui::FontId::proportional(13.0);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font.clone(), TEXT());
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(galley.size().x + 32.0, 28.0),
        egui::Sense::click(),
    );
    let painter = ui.painter().clone();
    // Ink on a full Celadon fill: Celadon is light, so dark text is the
    // high-contrast pairing (~10:1), and the button reads as the one bright
    // object on an otherwise warm-dark page.
    let fill = if response.hovered() {
        Token::MenuPrimaryHover.egui()
    } else {
        ACCENT()
    };
    painter.rect_filled(rect, CORNER, fill);
    painter.text(rect.center(), egui::Align2::CENTER_CENTER, text, font, CHROME());
    response
}

/// Secondary button: outline only.
pub(super) fn ghost_button(ui: &mut egui::Ui, text: &str) -> egui::Response {
    let font = egui::FontId::proportional(13.0);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font.clone(), TEXT());
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(galley.size().x + 32.0, 28.0),
        egui::Sense::click(),
    );
    let painter = ui.painter().clone();
    painter.rect_filled(
        rect,
        egui::CornerRadius::ZERO,
        if response.hovered() {
            CONTROL_HOVER()
        } else {
            CONTROL()
        },
    );
    painter.rect_stroke(
        rect,
        egui::CornerRadius::ZERO,
        egui::Stroke::new(
            1.0_f32,
            if response.hovered() { ACCENT() } else { LINE_STRONG() },
        ),
        egui::StrokeKind::Inside,
    );
    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        text,
        font,
        if response.hovered() { TEXT() } else { TEXT_DIM() },
    );
    response
}

/// Page title block shown at the top of every Setup page.
pub(super) fn page_title(ui: &mut egui::Ui, title: &str, detail: &str) {
    // Neon tube lettering, the same letterforms as the Main page's signs.
    let cap = 17.0;
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), cap * 1.9), egui::Sense::hover());
    let painter = ui.painter().clone();
    super::egui_menu::holo::neon_text(
        &painter,
        egui::pos2(rect.left() + 2.0, rect.center().y + cap * 0.5),
        title,
        cap,
        TEXT(),
        0.75,
    );
    if !detail.is_empty() {
        let (detail_rect, _) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), 18.0), egui::Sense::hover());
        let painter = ui.painter().clone();
        glow_text(
            &painter,
            detail_rect.left_center(),
            egui::Align2::LEFT_CENTER,
            detail,
            egui::FontId::proportional(12.0),
            TEXT_FAINT(),
        );
    }
    ui.add_space(8.0);
}
