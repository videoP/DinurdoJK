//! app::egui_menu module facade. Implementations are grouped by responsibility.
mod assets;
mod catalogs;
mod chat_logs;
mod controls;
mod demos;
mod dialogs;
mod editors;
mod frontend_pages;
pub(in crate::app) mod holo;
mod shell_layout;
mod maps;
mod neon_main;
mod neon_submenu;
mod profile;
mod saber_color_picker;
mod render_studio;
mod render_studio_audio;
mod render_studio_camera;
pub(in crate::app) mod render_studio_camera_handles;
mod render_studio_lights;
mod render_studio_director;
mod render_studio_navigation;
mod render_studio_cinematics;
mod render_studio_spatial;
mod render_studio_layout;
mod render_studio_ui;
mod screenshots;
mod servers;
mod server_browser_layout;
pub(in crate::app) mod settings_search;
mod shell;
mod hl2_console;
pub(super) mod emoji;
mod solo;

// The whole in-game menu, drawn with egui.
//
// Everything the player sees once ESC is pressed lives here: the global top
// bar, the Setup tab strip, the Video section rail, the non-Video pages and
// the modal video confirmation. Laying the chrome out with real egui panels
// (rather than free-floating areas over renderer-drawn text) is what keeps
// the tab strip clickable instead of buried under the settings panel.
//
// The renderer-drawn overlay still owns the HUD, chat, console, crosshair and
// loading screen, which are in-world surfaces rather than menu chrome.

use super::egui_theme as theme;
use super::map_editor::MapEditTool;
use super::ui_catalog::CatalogPayload;
use super::*;
pub(in crate::app) use neon_main::NeonMenuState;

const TOP_ITEMS: [&str; 7] = ["JOIN", "SERVERS", "PROFILE", "CONTROLS", "SETUP", "VOTE", "SCREENSHOT"];
const SETUP_TABS: [&str; 10] = [
    "GAME", "MOVEMENT", "CAMERA", "VIDEO", "AUDIO", "NETWORK", "INTERFACE", "EXTENSIONS", "STREAMER MODE", "PACKAGE MANAGER",
];

pub(in crate::app) const TOP_RESUME: usize = 0;
pub(in crate::app) const TOP_PROFILE: usize = 2;
const TOP_CONTROLS: usize = 3;
pub(super) const TOP_SETUP: usize = 4;
const TOP_VOTE: usize = 5;
pub(in crate::app) const TOP_SCREENSHOT: usize = 6;

pub(in crate::app) const SETUP_TAB_GAME: usize = 0;
pub(in crate::app) const SETUP_TAB_MOVEMENT: usize = 1;
pub(in crate::app) const SETUP_TAB_CAMERA: usize = 2;
pub(in crate::app) const SETUP_TAB_VIDEO: usize = 3;
pub(in crate::app) const SETUP_TAB_AUDIO: usize = 4;
pub(in crate::app) const SETUP_TAB_NETWORK: usize = 5;
pub(in crate::app) const SETUP_TAB_INTERFACE: usize = 6;
pub(in crate::app) const SETUP_TAB_EXTENSIONS: usize = 7;
pub(in crate::app) const SETUP_TAB_STREAMER: usize = 8;
pub(in crate::app) const SETUP_TAB_PK3: usize = 9;
pub(in crate::app) const SETUP_TAB_MOD: usize = 10;

/// Widest the settings/page column is allowed to get. Sized to just fit a
/// label, a full-width meter and its readout: on the Video page the world
/// behind the menu is deliberately left un-blurred so the effect of a setting
/// is visible, and every extra point of panel width hides more of it.
const CONTENT_MAX_W: f32 = 720.0;
/// Left inset shared by the tab strip, the rail and the page column so all
/// three read off the same vertical line.
const GUTTER: f32 = 24.0;

/// Keep the renderer hidden until the frontend BSP is actually ready, then
/// reveal it gently behind the menu. This also replaces the renderer's empty
/// world/fog clear color with intentional black during startup.
pub(in crate::app) const FRONTEND_SCENE_FADE_IN_SECS: f32 = 0.55;

/// One entry in the Video page's left rail. Splitting the old single scrolling
/// wall of settings into addressable sections is what makes the page skimmable;
/// the RENDERING/ENVIRONMENT split becomes a group heading in the rail instead
/// of a pair of buttons floating in the panel header.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum VideoSection {
    Display,
    Geometry,
    Lighting,
    Relighting,
    EnvironmentLooks,
    AdvancedEnvironment,
    Materials,
    Effects,
    PostProcessing,
    Color,
    DebugTools,
    Physics,
    Sun,
    BlueWater,
    Clouds,
    Weather,
    Surface,
    Water,
    River,
    Lava,
    Slime,
    Glass,
    Optimizations,
}

impl VideoSection {
    pub(in crate::app) const RENDERING: [(Self, &'static str); 8] = [
        (Self::Display, "Display & graphics"),
        (Self::Color, "Color & HDR"),
        (Self::Geometry, "Geometry"),
        (Self::Lighting, "Lighting"),
        (Self::Materials, "Material rendering"),
        (Self::Effects, "Effects"),
        (Self::PostProcessing, "Post processing"),
        (Self::Physics, "Physics"),
    ];
    pub(in crate::app) const ENVIRONMENT: [(Self, &'static str); 12] = [
        (Self::Sun, "Sky"),
        (Self::Relighting, "Relighting"),
        (Self::EnvironmentLooks, "Looks & profiles"),
        (Self::AdvancedEnvironment, "Advanced environment"),
        (Self::Clouds, "Clouds"),
        (Self::Weather, "Weather"),
        (Self::Surface, "Surface"),
        (Self::Water, "Ocean"),
        (Self::River, "River"),
        (Self::Lava, "Lava"),
        (Self::Slime, "Slime"),
        (Self::Glass, "Glass"),
    ];
    pub(in crate::app) const OPTIMIZATIONS: [(Self, &'static str); 1] = [(Self::Optimizations, "Optimizations")];
    pub(in crate::app) const DEBUG: [(Self, &'static str); 1] = [(Self::DebugTools, "Debug & tools")];
}

// Navigation destinations for the grouped non-Video Setup pages. The selection
// lives in the egui context, independently per top-level tab; no gameplay or
// serialized config state is involved. Keep these groups coarse: never a rail
// destination for a single control.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(in crate::app) enum SetupSection {
    GameSystem,
    GameGameplay,
    GamePlayerVisibility,
    GamePresentation,
    AudioGeneral,
    AudioPositional,
    InterfaceHud,
    InterfaceMovement,
    InterfaceOverlays,
    InterfaceChat,
}

impl SetupSection {
    pub(in crate::app) fn label(self) -> &'static str {
        match self {
            Self::GameSystem => "Launch & updates",
            Self::GameGameplay => "Gameplay & animations",
            Self::GamePlayerVisibility => "Player visibility & effects",
            Self::GamePresentation => "Spectating",
            Self::AudioGeneral => "General Audio",
            Self::AudioPositional => "Positional Audio",
            Self::InterfaceHud => "HUD & appearance",
            Self::InterfaceMovement => "Movement HUD",
            Self::InterfaceOverlays => "Scoreboard & overlays",
            Self::InterfaceChat => "Chat & console",
        }
    }

    fn tab(self) -> usize {
        match self {
            Self::GameSystem | Self::GameGameplay | Self::GamePlayerVisibility | Self::GamePresentation => SETUP_TAB_GAME,
            Self::AudioGeneral | Self::AudioPositional => SETUP_TAB_AUDIO,
            Self::InterfaceHud | Self::InterfaceMovement | Self::InterfaceOverlays | Self::InterfaceChat => SETUP_TAB_INTERFACE,
        }
    }
}

const GAME_SECTIONS: &[(SetupSection, &str)] = &[
    (SetupSection::GameSystem, "Launch & updates"),
    (SetupSection::GameGameplay, "Gameplay & animations"),
    (SetupSection::GamePlayerVisibility, "Player visibility & effects"),
    (SetupSection::GamePresentation, "Spectating"),
];
const AUDIO_SECTIONS: &[(SetupSection, &str)] = &[
    (SetupSection::AudioGeneral, "General Audio"),
    (SetupSection::AudioPositional, "Positional Audio"),
];
const INTERFACE_SECTIONS: &[(SetupSection, &str)] = &[
    (SetupSection::InterfaceHud, "HUD & appearance"),
    (SetupSection::InterfaceMovement, "Movement HUD"),
    (SetupSection::InterfaceOverlays, "Scoreboard & overlays"),
    (SetupSection::InterfaceChat, "Chat & console"),
];

pub(in crate::app) fn setup_sections(tab: usize) -> &'static [(SetupSection, &'static str)] {
    match tab {
        SETUP_TAB_GAME => GAME_SECTIONS,
        SETUP_TAB_AUDIO => AUDIO_SECTIONS,
        SETUP_TAB_INTERFACE => INTERFACE_SECTIONS,
        _ => &[],
    }
}

/// Top-level in-game menu destinations, in menu-bar order.
pub(in crate::app) fn top_items() -> &'static [&'static str] {
    &TOP_ITEMS
}

impl App {
    /// The lit menu-bar item: Setup while its overlay is up.
    pub(in crate::app) fn selected_top_item(&self) -> usize {
        if self.egui_display_overlay() == OverlayMode::Video { TOP_SETUP } else { self.menu_selected }
    }

    /// Setup tab captions, plus the active mod's tab when one is connected.
    pub(in crate::app) fn setup_tab_labels(&self) -> Vec<String> {
        let mut tabs: Vec<String> = SETUP_TABS.iter().map(|tab| (*tab).to_owned()).collect();
        if let Some(active) = self.ui_mod() {
            tabs.push(active.label().to_uppercase());
        }
        tabs
    }
}

pub(in crate::app) fn selected_setup_section(ctx: &egui::Context, tab: usize) -> Option<SetupSection> {
    let sections = setup_sections(tab);
    let &(fallback, _) = sections.first()?;
    let stored = ctx.data(|data| data.get_temp::<SetupSection>(egui::Id::new(("setup_section", tab))));
    Some(stored.filter(|section| section.tab() == tab).unwrap_or(fallback))
}

pub(in crate::app) fn select_setup_section(ctx: &egui::Context, section: SetupSection) {
    ctx.data_mut(|data| data.insert_temp(egui::Id::new(("setup_section", section.tab())), section));
}

// ------------------------------------------------------------- free widgets --

/// The legacy control table stores SHOUTED labels; the menu reads them back in
/// sentence case so it matches every other page.
pub(super) fn title_case(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut start_of_word = true;
    for ch in text.chars() {
        if ch.is_whitespace() {
            start_of_word = true;
            out.push(ch);
        } else if start_of_word {
            start_of_word = false;
            out.extend(ch.to_uppercase());
        } else {
            out.extend(ch.to_lowercase());
        }
    }
    out
}

/// Group heading in the rail. Deliberately unlike a rail item: larger, bold,
/// bright, and closed off with a rule, because at the same weight as the
/// entries beneath it people read it as one more thing to click.
fn rail_group(ui: &mut egui::Ui, title: &str) {
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 30.0), egui::Sense::hover());
    let painter = ui.painter().clone();
    let left = rect.left() + GUTTER - 12.0;
    let galley = painter.layout_no_wrap(title.to_owned(), egui::FontId::proportional(12.0), theme::ACCENT());
    let text_w = galley.size().x;
    painter.galley(egui::pos2(left, rect.center().y - galley.size().y * 0.5 + 2.0), galley, theme::ACCENT());
    // A hairline that fades out to the right of the caption.
    let start = left + text_w + 10.0;
    let end = rect.right() - 12.0;
    if end > start {
        let y = rect.center().y + 2.0;
        let mut mesh = egui::Mesh::default();
        let solid = theme::LINE_STRONG();
        let clear = egui::Color32::TRANSPARENT;
        mesh.colored_vertex(egui::pos2(start, y), solid);
        mesh.colored_vertex(egui::pos2(end, y), clear);
        mesh.colored_vertex(egui::pos2(start, y + 1.0), solid);
        mesh.colored_vertex(egui::pos2(end, y + 1.0), clear);
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(1, 3, 2);
        painter.add(egui::Shape::mesh(mesh));
    }
    ui.add_space(2.0);
}

fn refresh_icon(ui: &mut egui::Ui, tooltip: &str) -> bool {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(28.0, 28.0), egui::Sense::click());
    let painter = ui.painter().clone();
    painter.rect_filled(
        rect,
        egui::CornerRadius::ZERO,
        if response.hovered() {
            theme::CONTROL_HOVER()
        } else {
            theme::CONTROL()
        },
    );
    painter.rect_stroke(
        rect,
        egui::CornerRadius::ZERO,
        egui::Stroke::new(
            1.0_f32,
            if response.hovered() {
                theme::ACCENT()
            } else {
                theme::LINE_STRONG()
            },
        ),
        egui::StrokeKind::Inside,
    );
    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        "↻",
        egui::FontId::proportional(16.0),
        if response.hovered() {
            theme::TEXT()
        } else {
            theme::TEXT_DIM()
        },
    );
    response.on_hover_text(tooltip).clicked()
}

fn chat_log_duration_label(start_ms: u64, end_ms: u64) -> String {
    let seconds = end_ms.saturating_sub(start_ms) / 1000;
    let hours = seconds / 3600;
    let minutes = (seconds / 60) % 60;
    let seconds = seconds % 60;
    if hours != 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

/// Compact affordance for the existing `fs_restart` path. Asset Viewer,
/// source .map browsing, and Solo Game all use the same VFS invalidation and
/// retry behavior rather than maintaining separate partial refresh routines.
fn filesystem_refresh_icon(ui: &mut egui::Ui) -> bool {
    refresh_icon(ui, "Refresh filesystem (fs_restart)")
}

fn jka_ui_color(code: char, fallback: egui::Color32) -> egui::Color32 {
    match code {
        '0' => egui::Color32::from_rgb(0x24, 0x28, 0x2E),
        '1' => egui::Color32::from_rgb(0xFF, 0x5C, 0x5C),
        '2' => egui::Color32::from_rgb(0x70, 0xD8, 0x78),
        '3' => egui::Color32::from_rgb(0xF2, 0xD5, 0x62),
        '4' => egui::Color32::from_rgb(0x6E, 0x9C, 0xFF),
        '5' => egui::Color32::from_rgb(0x63, 0xD7, 0xE8),
        '6' => egui::Color32::from_rgb(0xD9, 0x78, 0xE8),
        '7' => theme::TEXT(),
        '8' => egui::Color32::from_rgb(0xFF, 0x9A, 0x45),
        '9' => egui::Color32::from_rgb(0xB8, 0xBE, 0xC8),
        _ => fallback,
    }
}

/// Render JKA `^0`..`^9` color escapes directly in egui. Server/player names
/// keep their authored colors while searching and sorting continue to use the
/// color-stripped text.
pub(super) fn jka_colored_text(
    text: &str,
    size: f32,
    fallback: egui::Color32,
) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    let mut color = fallback;
    let mut run = String::new();
    let flush = |job: &mut egui::text::LayoutJob, run: &mut String, color: egui::Color32| {
        if run.is_empty() {
            return;
        }
        job.append(
            run,
            0.0,
            egui::TextFormat {
                font_id: egui::FontId::proportional(size),
                color,
                ..Default::default()
            },
        );
        run.clear();
    };

    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '^' {
            if let Some(next) = chars.peek().copied() {
                if next.is_ascii_digit() {
                    flush(&mut job, &mut run, color);
                    chars.next();
                    color = jka_ui_color(next, fallback);
                    continue;
                }
            }
        }
        run.push(ch);
    }
    flush(&mut job, &mut run, color);
    job
}

fn asset_size_label(bytes: usize) -> String {
    const KIB: f64 = 1024.0;
    const MIB: f64 = 1024.0 * 1024.0;
    let bytes = bytes as f64;
    if bytes >= MIB {
        format!("{:.2} MiB", bytes / MIB)
    } else if bytes >= KIB {
        format!("{:.1} KiB", bytes / KIB)
    } else {
        format!("{} B", bytes as usize)
    }
}

fn rail_item(ui: &mut egui::Ui, label: &str, selected: bool) -> egui::Response {
    holo::rail_item(ui, label, selected, GUTTER)
}

/// A wide, flat action row used by the Resume page.
fn menu_action(ui: &mut egui::Ui, label: &str, detail: &str, enabled: bool) -> bool {
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), 48.0),
        if enabled {
            egui::Sense::click()
        } else {
            egui::Sense::hover()
        },
    );
    let painter = ui.painter().clone();
    let hovered = enabled && response.hovered();
    painter.rect_filled(
        rect,
        egui::CornerRadius::ZERO,
        if hovered {
            theme::CONTROL_HOVER()
        } else {
            theme::CONTROL()
        },
    );
    if hovered {
        painter.rect_filled(
            egui::Rect::from_min_size(rect.left_top(), egui::vec2(2.0, rect.height())),
            egui::CornerRadius::ZERO,
            theme::ACCENT(),
        );
    }
    painter.text(
        egui::pos2(rect.left() + 16.0, rect.top() + 15.0),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(14.5),
        if enabled {
            theme::TEXT()
        } else {
            theme::TEXT_DISABLED()
        },
    );
    painter.text(
        egui::pos2(rect.left() + 16.0, rect.top() + 33.0),
        egui::Align2::LEFT_CENTER,
        detail,
        egui::FontId::proportional(11.5),
        theme::TEXT_FAINT(),
    );
    ui.add_space(6.0);
    enabled && response.clicked()
}

pub(super) fn binding_slot(
    ui: &mut egui::Ui,
    text: &str,
    color: egui::Color32,
    waiting: bool,
) -> egui::Response {
    // Inherited bindings include the source command AND resolved key. Give
    // those slots their own width rather than clipping the useful information.
    let width = if text.starts_with("Inherit ") {
        ui.available_width().min(455.0).max(190.0)
    } else { 190.0 };
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(width, 24.0), egui::Sense::click_and_drag());
    let painter = ui.painter().clone();
    let fill = if waiting {
        theme::CONTROL_SELECTED()
    } else if response.hovered() {
        theme::CONTROL_HOVER()
    } else {
        theme::CONTROL()
    };
    painter.rect_filled(rect, egui::CornerRadius::ZERO, fill);
    painter.rect_stroke(
        rect,
        egui::CornerRadius::ZERO,
        egui::Stroke::new(1.0_f32, if waiting { theme::WARNING() } else { theme::LINE() }),
        egui::StrokeKind::Inside,
    );
    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        text,
        egui::FontId::proportional(12.5),
        color,
    );
    response
}

fn confirmation_dialog(ctx: &egui::Context, seconds: u32) -> Option<bool> {
    let mut result = None;
    let screen = ctx.content_rect();
    // Painted straight onto the background layer: an `Area` clips to its own
    // (zero-sized) content rect, so a full-screen scrim drawn inside one never
    // shows up.
    ctx.layer_painter(egui::LayerId::new(
        egui::Order::Background,
        egui::Id::new("jka_video_confirmation_dim"),
    ))
    .rect_filled(
        screen,
        egui::CornerRadius::ZERO,
        egui::Color32::from_rgba_premultiplied(0, 0, 0, 170),
    );
    egui::Area::new(egui::Id::new("jka_video_confirmation"))
        .order(egui::Order::Foreground)
        .fixed_pos(egui::pos2(
            screen.center().x - 250.0,
            screen.center().y - 90.0,
        ))
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(theme::SURFACE())
                .stroke(egui::Stroke::new(1.0_f32, theme::LINE_STRONG()))
                .inner_margin(egui::Margin::same(22))
                .show(ui, |ui| {
                    ui.set_width(456.0);
                    theme::label(
                        ui,
                        theme::plain("KEEP THESE DISPLAY SETTINGS?", 17.0, theme::TEXT()).strong(),
                    );
                    ui.add_space(8.0);
                    theme::label(
                        ui,
                        theme::plain(
                            "The previous display mode is restored automatically if you do nothing.",
                            12.5,
                            theme::TEXT_DIM(),
                        ),
                    );
                    ui.add_space(12.0);
                    theme::banner(
                        ui,
                        &format!("Reverting in {seconds} second{}", if seconds == 1 { "" } else { "s" }),
                        theme::WARNING(),
                    );
                    ui.add_space(14.0);
                    ui.horizontal(|ui| {
                        if theme::primary_button(ui, "KEEP  (ENTER)").clicked() {
                            result = Some(true);
                        }
                        ui.add_space(10.0);
                        if theme::ghost_button(ui, "REVERT  (ESC)").clicked() {
                            result = Some(false);
                        }
                    });
                });
        });
    result
}
