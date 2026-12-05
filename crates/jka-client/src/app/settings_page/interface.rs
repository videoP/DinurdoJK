//! Setup > Interface, natively: HUD & appearance, Movement HUD, Scoreboard &
//! overlays, Chat & console (with translation and the local chat filter).
//! Rows carry literal label, help and cvar text for the Settings search
//! index; the codegen assigns sections by the `fn *_rows(` markers below
//! (keep their order: hud, movement_hud, overlay, chat).
use super::{Id, Rows, Value};
use crate::app::chat_llm::ChatModelUse;
use crate::app::egui_menu::SetupSection;
use crate::app::{App, OverlayMode};
use crate::chat_llm::{self as cl, engine, ModelState};
use crate::chat_translation::{lang, Codepage, Mode, ProviderKind};
use crate::ui::color_picker;
use crate::ui::kit::Tone;
use crate::ui::{movement_components as components, HudElementId};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::app) enum InterfaceId {
    Palette,
    PaletteColor(crate::palette::Token),
    PaletteAll,
    PaletteFilter,
    PaletteRandom,
    PalettePrevious,
    PaletteSave,
    PaletteLoad,
    PaletteReload,
    EditHud,
    Component(HudElementId),
    XonoticCenter,
    XonoticProjection,
    HelperDirections,
    HelperOffset,
    HelperColor,
    SpeedometerBit(u8),
    Crosshair,
    CrosshairColor,
    LeadMode,
    KillfeedStyle,
    Unmute(i32),
    TranslateUrl,
    TranslateKey,
    ModelUrl(bool),
    ModelStop(bool),
    ModelDelete(bool),
    ModelDeleteConfirm(bool),
    ModelDeleteCancel(bool),
    ModelReview(bool),
    ModelDownload,
    ModelDownloadCancel,
    FilterModel,
    Prompt(PromptKind),
    PromptApply(PromptKind),
    PromptDefault(PromptKind),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::app) enum PromptKind {
    Translate,
    Censor,
    Summary,
}

impl PromptKind {
    fn cvar(self) -> &'static str {
        match self {
            Self::Translate => "cg_chatTranslatePrompt",
            Self::Censor => "cg_chatCensorPrompt",
            Self::Summary => "cg_quickRundownPrompt",
        }
    }

    fn default_text(self) -> &'static str {
        match self {
            Self::Translate => cl::DEFAULT_TRANSLATE_PROMPT,
            Self::Censor => cl::DEFAULT_CENSOR_PROMPT,
            Self::Summary => cl::DEFAULT_SUMMARY_PROMPT,
        }
    }
}

impl From<InterfaceId> for Id {
    fn from(id: InterfaceId) -> Self {
        Id::Interface(id)
    }
}

/// Neon-friendly presets under the colour picker.
const SWATCHES: [[u8; 3]; 8] = [
    [255, 255, 255], [255, 64, 64], [64, 255, 96], [64, 220, 255],
    [255, 230, 64], [255, 80, 220], [255, 160, 40], [0, 0, 0],
];
/// Crosshair shapes offered (Box, 6, stays valid but is not offered).
const SHAPES: [(u8, &str); 6] = [
    (1, "Classic"), (2, "Dot"), (3, "Plus"), (4, "Plus with dot"), (5, "Brackets"),
    (crate::ui::CROSSHAIR_STYLE_LINE, "Line"),
];
const DIRECTIONS: [(u32, &str); 6] = [
    (crate::ui::SHELPER_W, "W"), (crate::ui::SHELPER_WA, "WA"), (crate::ui::SHELPER_WD, "WD"),
    (crate::ui::SHELPER_A, "A"), (crate::ui::SHELPER_D, "D"), (crate::ui::SHELPER_CENTER, "Center"),
];
const SPEEDOMETER_BITS: [u8; 6] = [8, 9, 11, 12, 13, 15];

fn percent(value: f32) -> String {
    format!("{:.0}%", value * 100.0)
}

fn choices_for(id: HudElementId) -> &'static [(u32, &'static str)] {
    match id {
        HudElementId::StrafeGuide => components::GUIDE_CHOICES,
        HudElementId::Speedometer | HudElementId::AccelMeter => components::READOUT_CHOICES,
        HudElementId::VelocityCompass => components::COMPASS_CHOICES,
        HudElementId::SpeedGraph => components::GRAPH_CHOICES,
        _ => components::NATIVE_CHOICES,
    }
}

/// One palette swatch; the picker offers the token's two preset colours.
fn palette_color_row(rows: &mut Rows, token: crate::palette::Token, help: &str) {
    let presets = crate::palette::Scheme::ALL.map(|s| color_picker::from_bytes(token.preset_rgb(s)));
    rows.color(InterfaceId::PaletteColor(token), token.label(), help, "",
        color_picker::from_bytes(token.current_rgb()), &presets);
    rows.set_default(Some(Value::Color(color_picker::from_bytes(token.inherited_rgb()))));
}

fn main_color_help(token: crate::palette::Token) -> &'static str {
    use crate::palette::Token;
    match token {
        Token::MainBackground => "Window, panel and control surfaces, console body and HUD slabs.",
        Token::MainBorders => "Rules and outlines; also tints raised surfaces and controls.",
        Token::MainText => "Text on light themes; tints secondary text on dark ones, where regular text is white.",
        Token::MainMutedText => "Dim, faint and disabled text, and HUD labels.",
        Token::MainAccent => "Menu and HUD highlights, hover and selection.",
        Token::MainSecondary => "Menu and HUD danger and rose tones.",
        Token::MainWarning => "Warnings, gold and amber.",
        Token::MainNeonAccent => "Console, native setup pages and Render Studio highlights. In Celadon it follows Accent until set.",
        Token::MainNeonSecondary => "Console and Render Studio magenta and danger. In Celadon it follows Secondary accent until set.",
        Token::MainTeamRed => "Red team on the HUD and scoreboard.",
        Token::MainTeamBlue => "Blue team on the HUD and scoreboard.",
        _ => "",
    }
}

impl App {
    pub(super) fn interface_rows(&self, rows: &mut Rows, section: Option<SetupSection>) -> (String, String) {
        let (title, summary) = match section {
            Some(SetupSection::InterfaceHud) => {
                self.hud_rows(rows);
                ("HUD & appearance", "HUD style and layout, crosshair and targeting.")
            }
            Some(SetupSection::InterfacePalette) => {
                self.palette_rows(rows);
                ("Colour palette", "Edit the active colours, restore a preset, or save and load your own palettes.")
            }
            Some(SetupSection::InterfaceMovement) => {
                self.movement_hud_rows(rows);
                ("Movement HUD", "Strafehelper, movement readouts and jump metrics. Move enabled components with Edit HUD.")
            }
            Some(SetupSection::InterfaceOverlays) => {
                self.overlay_rows(rows);
                ("Scoreboard & overlays", "Kill feed and scoreboard presentation.")
            }
            _ => {
                self.chat_rows(rows);
                ("Chat & console", "Chat display, translation, filtering and the console.")
            }
        };
        (title.to_owned(), summary.to_owned())
    }

    /// A byte RGBA cvar's colour row; alpha is kept as stored.
    fn color_row(&self, rows: &mut Rows, id: InterfaceId, label: &str, help: &str, cvar: &str, rgba: [u8; 4]) {
        let presets = SWATCHES.map(color_picker::from_bytes);
        rows.color(id, label, help, cvar, color_picker::from_bytes([rgba[0], rgba[1], rgba[2]]), &presets);
        let default = crate::console::find(cvar).and_then(|entry| {
            let bytes: Vec<u8> = entry.default.split_whitespace().filter_map(|v| v.parse::<f32>().ok())
                .map(|v| v.round().clamp(0.0, 255.0) as u8).collect();
            (bytes.len() >= 3).then(|| color_picker::from_bytes([bytes[0], bytes[1], bytes[2]]))
        });
        rows.set_default(default.map(Value::Color));
    }

    fn hud_rows(&self, rows: &mut Rows) {
        rows.section("HUD");
        rows.cvar_choice("HUD style",
            "Look of the heads-up display. Native uses Jedi Outcast artwork in JK2 mode and Jedi Academy artwork in JKA mode, drawn without extensions.",
            "cg_hudStyle", &[("0", "DinurdoJK"), ("1", "Native")], &self.video.hud_style.to_string());
        rows.cvar_switch("Team HUD tint",
            "Tint HUD artwork red or blue by your team. Team gametypes only; Siege excluded.",
            "cg_tintHud", self.video.tint_hud);
        rows.action(InterfaceId::EditHud, "HUD layout",
            "Move and scale HUD components. Opens HUD Edit Mode (also /hudedit); only enabled components appear and layouts are saved separately.",
            "Edit HUD", true, !self.front_end);
        if self.front_end {
            rows.note("Enter a game to edit the HUD.", Tone::Faint);
        }

        rows.section("Crosshair");
        if self.strafe_helper.flags & crate::ui::SHELPER_CROSSHAIR != 0 {
            rows.note("The strafehelper's center line (cg_strafeHelper 16384) replaces the normal crosshair.", Tone::Warning);
        }
        let (tiles, selected) = self.crosshair_tiles();
        rows.crosshairs(InterfaceId::Crosshair,
            "Click a crosshair to use it; click it again to turn the crosshair off.",
            &tiles, selected, self.crosshair, self.strafe_helper.line_width);
        let ch = &self.crosshair;
        if ch.style == crate::ui::CROSSHAIR_STYLE_LINE && ch.image == 0 {
            rows.cvar_slider("Line width",
                "Width of the line crosshair. jaPRO draws it with the strafehelper line width, so this also sets the strafehelper lines; Size stretches its length.",
                "cg_strafeHelperLineWidth", self.strafe_helper.line_width, 0.25, 5.0, 0.05);
        }
        rows.cvar_slider("Size",
            "Crosshair size in pixels. JKA's default is 24; image crosshairs compensate for padding in the artwork.",
            "cg_crosshairSize", ch.size, 4.0, 96.0, 1.0);
        rows.cvar_slider("Strength",
            "Crosshair opacity and strength. 100% is as authored; below fades it, above draws faint stock images stronger.",
            "cg_crosshairStrength", ch.strength, 0.0, crate::ui::CROSSHAIR_STRENGTH_MAX, 0.01);
        rows.display_last(&percent(ch.strength));
        self.color_row(rows, InterfaceId::CrosshairColor, "Color",
            "Crosshair colour. Stored as R G B A, 0 to 255.", "cg_crosshairColor", ch.color);
        let line = ch.is_line_shape();
        rows.cvar_choice("Dynamic crosshair",
            "Where the crosshair points. Off keeps it centred; Always traces from the muzzle; Smart stays static for saber, melee, race mode and some strafehelper modes.",
            "cg_dynamicCrosshair", &[("0", "Off"), ("1", "Always"), ("2", "Smart")], &ch.effective_dynamic_mode().to_string());
        rows.disable_last(line);
        if line {
            rows.note("The jaPRO line crosshair is always centred; your dynamic mode returns with another crosshair.", Tone::Faint);
        }
        rows.cvar_switch("Color by target",
            "Colour the crosshair by what it is on. Red on enemies, green on teammates, yellow on neutral objects, grey on other duelists.",
            "cg_crosshairIdentifyTarget", ch.identify_target);
        rows.cvar_choice("Player names",
            "Show the name of the player under the crosshair. Only while aimed, or for that many seconds after.",
            "cg_drawCrosshairNames", &[("0", "Off"), ("-1", "While aimed"), ("1", "1 s"), ("3", "3 s"), ("5", "5 s")],
            &format!("{}", ch.names));
        rows.cvar_switch("Name colors",
            "Draw names with their own colour codes. Off strips them and colours the name red or green by friend or foe.",
            "cg_drawCrosshairNamesColours", ch.names_colours);
        rows.cvar_slider("Name opacity", "Opacity of crosshair names.",
            "cg_drawCrosshairNamesOpacity", ch.names_opacity, 0.0, 1.0, 0.01);
        rows.display_last(&percent(ch.names_opacity));

        rows.section("Projectile lead");
        let restricted = self.server_restrictions().contains(crate::app::restrictions::LEAD_INDICATOR);
        let lead = self.japro_cg.lead_indicator;
        let mode = if lead < 1.0 { 0 } else if lead < 2.0 { 1 } else { 2 };
        rows.choice(InterfaceId::LeadMode, "Lead indicator",
            "Where to aim moving targets with projectiles. Ping uses snapshot ping; Manual uses the offset below. The server's RESTRICT_LEAD always wins.",
            "cg_leadIndicator", &["Off", "Ping", "Manual"], mode);
        rows.set_default(Some(Value::Index(0)));
        rows.disable_last(restricted || self.fs_roots.active_jk2.is_some());
        if restricted {
            rows.note("Disabled by this server (restricts & 4). Your saved preference is unchanged.", Tone::Warning);
        }
        if lead >= 2.0 {
            rows.cvar_slider("Manual lead offset", "Lead offset in milliseconds for Manual mode.",
                "cg_leadIndicator", lead, 2.0, 500.0, 1.0);
            rows.display_last(&format!("{lead:.0} ms"));
        }
    }

    /// Crosshair picker tiles (images the assets provide, then shapes) and
    /// the selected one.
    fn crosshair_tiles(&self) -> (Vec<(u8, u8)>, Option<usize>) {
        let style = self.crosshair.style;
        let image = self.crosshair.image;
        let mut tiles: Vec<(u8, u8)> = (1..=crate::ui::CROSSHAIR_IMAGE_COUNT)
            .filter(|index| !self.ui_catalog.icons_missing.contains(&Self::crosshair_image_key(*index)))
            .map(|index| (style.max(1), index))
            .collect();
        tiles.extend(SHAPES.iter().map(|&(id, _)| (id, 0)));
        let selected = if style == 0 {
            None
        } else if image != 0 {
            tiles.iter().position(|&(_, tile_image)| tile_image == image)
        } else {
            tiles.iter().position(|&(tile_style, tile_image)| tile_image == 0 && tile_style == style)
        };
        (tiles, selected)
    }

    fn component_row(&self, rows: &mut Rows, id: HudElementId, label: &str) {
        let choices = choices_for(id);
        let current = components::selected(id, self.strafe_helper.flags, self.japro_cg.speedometer.flags);
        let labels: Vec<&str> = choices.iter().map(|(_, label)| *label).collect();
        let selected = choices.iter().position(|(value, _)| *value == current).unwrap_or(0);
        rows.dropdown(InterfaceId::Component(id), label,
            "One style for this component. Off hides it in game and in HUD Edit Mode, which moves and scales enabled components.",
            "", &labels, selected);
        rows.set_default(Some(Value::Index(0)));
    }

    fn palette_rows(&self, rows: &mut Rows) {
        use crate::palette::{self, Group, Scheme, Token};
        rows.section("Presets");
        let scheme = palette::active();
        let schemes = Scheme::ALL.map(Scheme::label);
        rows.choice(InterfaceId::Palette, "Colour palette",
            "Select a built-in palette. This restores all of its original colours, so save yours first to keep it. /ui_palette 0 in the console restores Classic.",
            "ui_palette", &schemes, if palette::is_custom() { usize::MAX } else { scheme.index() as usize });

        rows.section("Random");
        rows.choice(InterfaceId::PaletteFilter, "Random from",
            "Which authored schemes Randomize chooses between.", "", &["Any", "Dark", "Light"],
            self.settings_page.palette_filter);
        rows.actions("Random palette",
            "Apply an authored colour scheme from the tinted-theming collection. Previous steps back, also after loading a preset or saved palette.",
            &[(InterfaceId::PaletteRandom.into(), "Randomize", true, true),
                (InterfaceId::PalettePrevious.into(), "Previous", false, !self.settings_page.palette_history.is_empty())]);
        if let Some(entry) = self.settings_page.palette_rolled.and_then(|index| palette::schemes::AUTHORED.get(index)) {
            if palette::Profile::snapshot() == palette::Profile::authored(entry) {
                rows.note(&format!("{} by {}", entry.name, entry.author), Tone::Faint);
            }
        }

        rows.section("Colours");
        for &token in Token::ALL.iter().filter(|token| token.group() == Group::Main) {
            palette_color_row(rows, token, main_color_help(token));
        }

        rows.section("Custom palettes");
        rows.text(InterfaceId::PaletteSave, "Save custom palette",
            "Save the current colours under a name. Using the same name replaces that saved palette.",
            "", "", "Palette name", Some("Save / replace"), false);
        let names = self.palette_library.names();
        let mut options = vec!["Choose a saved palette…"];
        options.extend(names);
        rows.dropdown(InterfaceId::PaletteLoad, "Load custom palette",
            "Restore the saved base preset and all of its custom colours immediately.", "", &options, 0);
        rows.action(InterfaceId::PaletteReload, "Reload palette library",
            "Read ui-palettes.json again after editing or copying it on disk.", "Reload", false, true);
        if let Some((message, error)) = self.palette_library.status() {
            rows.note(message, if error { Tone::Warning } else { Tone::Faint });
        }

        rows.section("Advanced");
        rows.switch(InterfaceId::PaletteAll, "Show all colours",
            "List every single shade. A shade set here stops following the main colours until you reset it.",
            "", self.settings_page.palette_all);
        if !self.settings_page.palette_all {
            return;
        }
        let groups = [(Group::Menu, "Menus"), (Group::Console, "Console & native setup"),
            (Group::Hud, "HUD, scoreboard & kill feed"), (Group::Studio, "Render Studio")];
        for (group, title) in groups {
            rows.section(title);
            for &token in Token::ALL.iter().filter(|token| token.group() == group) {
                palette_color_row(rows, token,
                    "Follows the main colours until set here; Reset makes it follow again.");
            }
        }
    }

    fn movement_hud_rows(&self, rows: &mut Rows) {
        let helper = &self.strafe_helper;
        rows.section("Movement components");
        self.component_row(rows, HudElementId::StrafeGuide, "Strafehelper");
        self.component_row(rows, HudElementId::Speedometer, "Speedometer");
        self.component_row(rows, HudElementId::AccelMeter, "Accel meter");
        self.component_row(rows, HudElementId::VelocityCompass, "Velocity compass");
        let style = match components::selected(HudElementId::StrafeGuide, helper.flags, self.japro_cg.speedometer.flags) {
            crate::ui::SHELPER_ORIGINAL => 1, crate::ui::SHELPER_UPDATED => 2,
            crate::ui::SHELPER_CGAZ => 3, crate::ui::SHELPER_CINEMATIC => 4,
            crate::ui::SHELPER_XONOTIC => 5, crate::ui::SHELPER_Q3DF => 6,
            crate::ui::SHELPER_WARSOW_HUD => 7, _ => 0,
        };
        if style != 0 {
            rows.section("Strafehelper");
        }
        if style == 4 {
            rows.note("Cinematic draws in the world: Precision sets its length; HUD Edit moves the 2D components.", Tone::Warning);
        }
        if style == 5 {
            rows.switch(InterfaceId::XonoticCenter, "Velocity centered",
                "Center the Xonotic StrafeHUD on your velocity. Off centers it on the view.",
                "cg_strafeHelper", helper.flags & crate::ui::SHELPER_XONOTIC_VELOCITY != 0);
            rows.set_default(None);
            let projection = if helper.flags & crate::ui::SHELPER_XONOTIC_PANORAMIC != 0 { 2 }
                else if helper.flags & crate::ui::SHELPER_XONOTIC_PERSPECTIVE != 0 { 1 } else { 0 };
            rows.choice(InterfaceId::XonoticProjection, "Projection",
                "Xonotic StrafeHUD projection. Linear, tangent perspective, or panoramic half-tangent.",
                "cg_strafeHelper", &["Linear", "Perspective", "Panoramic"], projection);
            rows.set_default(None);
        }
        if (1..=4).contains(&style) {
            let on: Vec<bool> = DIRECTIONS.iter().map(|(bit, _)| helper.flags & bit != 0).collect();
            let labels: Vec<&str> = DIRECTIONS.iter().map(|(_, label)| *label).collect();
            rows.toggles(InterfaceId::HelperDirections, "Directions",
                "Which strafe directions get a guide. Defaults: WA, WD, A, D and Center.",
                "cg_strafeHelper", &labels, &on);
            rows.slider(InterfaceId::HelperOffset, "Offset",
                "Angle offset of the guides. Stored in hundredths of a degree; default 75 (0.75 degrees).",
                "cg_strafeHelperOffset", helper.offset, -500.0, 500.0, 1.0);
            rows.display_last(&format!("{:.2}\u{b0}", helper.offset * 0.01));
            rows.cvar_slider("Line width", "Width of the strafehelper lines.",
                "cg_strafeHelperLineWidth", helper.line_width, 0.25, 5.0, 0.05);
            rows.cvar_slider("Precision",
                "World distance used to project the guides. Cinematic uses it as the 3D line length.",
                "cg_strafeHelperPrecision", helper.precision as f32, 100.0, 10000.0, 10.0);
            rows.cvar_slider("Cutoff", "Clipping of the 2D styles. Cinematic uses Precision instead.",
                "cg_strafeHelperCutoff", helper.cutoff, 0.0, 480.0, 1.0);
            rows.cvar_slider("Inactive alpha", "Opacity of guides you are not using, 0 to 255.",
                "cg_strafeHelperInactiveAlpha", f32::from(helper.inactive_alpha), 0.0, 255.0, 1.0);
            self.color_row(rows, InterfaceId::HelperColor, "Active color", "Colour of the guide you are on.",
                "cg_strafeHelperActiveColor", helper.active_color);
        }
        if style != 0 {
            rows.cvar_slider("Physics FPS",
                "Frame rate the guides assume. Auto follows the movement cadence or a server's fixed Pmove for Xonotic, Q3DF and Warsow; jaPRO styles use com_maxfps, or 125 when uncapped.",
                "cg_strafeHelper_FPS", helper.fps, 0.0, 1000.0, 1.0);
            rows.display_last(&if helper.fps < 1.0 { "Auto".to_owned() } else { format!("{:.0}", helper.fps) });
        }

        rows.section("Speed & direction");
        self.component_row(rows, HudElementId::GroundSpeed, "Pre-speed");
        self.component_row(rows, HudElementId::SpeedometerJumps, "Jump-speed history");
        self.component_row(rows, HudElementId::VerticalSpeed, "Vertical speed");
        self.component_row(rows, HudElementId::YawSpeed, "Yaw speed");
        self.component_row(rows, HudElementId::SpeedGraph, "Speed graph");
        rows.section("Jump metrics");
        self.component_row(rows, HudElementId::JumpHeight, "Jump height");
        self.component_row(rows, HudElementId::JumpDistance, "Jump distance");

        rows.section("Race");
        rows.cvar_choice("Race timer", "Show the jaPRO race timer. Position it in HUD Edit Mode.",
            "cg_raceTimer", &[("0", "Off"), ("1", "jaPRO")], if self.japro_cg.race_timer != 0 { "1" } else { "0" });
        if self.japro_cg.race_timer != 0 {
            rows.cvar_choice("Timer format", "What the race timer shows.",
                "cg_raceTimer", &[("1", "Time"), ("2", "Time + speeds"), ("3", "Milliseconds")],
                &self.japro_cg.race_timer.to_string());
        }
        rows.cvar_choice("Start speed", "Show your race start speed. Position it in HUD Edit Mode.",
            "cg_raceStart", &[("0", "Off"), ("1", "jaPRO")], if self.japro_cg.race_start { "1" } else { "0" });
        rows.cvar_slider("Start speed goal", "Start speed that turns the readout green. 0 turns the colour off.",
            "cg_startGoal", self.japro_cg.start_goal, 0.0, 5000.0, 5.0);

        rows.section("Movement keys");
        rows.cvar_dropdown("Movement keys", "Keyboard overlay style. Off also hides it from HUD Edit Mode, which positions it.",
            "cg_movementKeys", &[("0", "Off"), ("1", "Original"), ("2", "+ Attack"), ("3", "Compact"), ("4", "Movable")],
            &self.movement_keys_hud.mode.to_string());
        rows.cvar_switch("Walk key", "Include the walk/run state in the overlay.",
            "cg_movementKeysWalk", self.movement_keys_hud.walk);

        rows.section("Readout formatting");
        let flags = self.japro_cg.speedometer.flags;
        for bit in SPEEDOMETER_BITS {
            let label = crate::speedometer::TOGGLE_LABELS.get(usize::from(bit)).copied().unwrap_or("");
            rows.switch(InterfaceId::SpeedometerBit(bit), label, "Formatting option of the jaPRO readouts.",
                "cg_speedometer", flags & (1 << bit) != 0);
            rows.set_default(None);
        }
        rows.cvar_slider("Jumps stored", "How many pre-speed jumps the jump history keeps.",
            "cg_speedometerJumps", self.japro_cg.speedometer.jumps as f32, 0.0, 511.0, 1.0);
        rows.cvar_slider("Jump speed goal", "First-jump pre-speed that turns green. 0 turns the colour off.",
            "cg_jumpGoal", self.japro_cg.speedometer.jump_goal, 0.0, 5000.0, 5.0);

        rows.section("Lagometer");
        rows.cvar_dropdown("Lagometer",
            "The jaPRO network graph: snapshot ping and drops below, interpolation above. Not shown against the local server; HUD Edit Mode moves it.",
            "cg_lagometer", &[("0", "Off"), ("1", "Graph"), ("2", "Graph + numbers"), ("3", "Numbers"), ("4", "Numbers + loss")],
            &self.japro_cg.lagometer.mode.to_string());
    }

    fn overlay_rows(&self, rows: &mut Rows) {
        let feed = self.killfeed_settings;
        rows.section("Kill feed");
        rows.cvar_switch("Kill feed", "Top-right obituary list. Off still prints obituaries to the console; Edit HUD moves it.",
            "cg_killfeed", feed.enabled);
        if feed.enabled {
            let styles: Vec<&str> = crate::ui::KillfeedStyle::ALL.iter().map(|style| style.label()).collect();
            let selected = crate::ui::KillfeedStyle::ALL.iter().position(|style| *style == feed.style).unwrap_or(0);
            rows.choice(InterfaceId::KillfeedStyle, "Style", "The look of each line, after the games it borrows from.",
                "cg_killfeedStyle", &styles, selected);
            rows.cvar_switch("Highlight own lines", "Mark your kills and your deaths. In Celadon and Smoky Rose.",
                "cg_killfeedHighlightOwn", feed.highlight_own);
            rows.cvar_slider("Lines", "Most lines shown at once. The newest is on top.",
                "cg_killfeedLines", f32::from(feed.max_lines), 1.0, 12.0, 1.0);
            for (label, time_cvar, tip, time, alpha_cvar, alpha) in [
                ("Your kills", "cg_killfeedOwnKillTime", "How long your own kills stay up.", feed.own_kill_time,
                    "cg_killfeedOwnKillAlpha", feed.own_kill_alpha),
                ("Your deaths", "cg_killfeedOwnDeathTime", "How long your own deaths stay up.", feed.own_death_time,
                    "cg_killfeedOwnDeathAlpha", feed.own_death_alpha),
                ("Other kills", "cg_killfeedTime", "How long everyone else's kills stay up.", feed.other_time,
                    "cg_killfeedAlpha", feed.other_alpha),
            ] {
                rows.slider(Id::Cvar, &format!("{label}: fade after"), tip, time_cvar, time, 0.5, 30.0, 0.1);
                rows.display_last(&format!("{time:.1} s"));
                rows.slider(Id::Cvar, &format!("{label}: opacity"), "Peak opacity of these lines.", alpha_cvar, alpha, 0.0, 1.0, 0.01);
                rows.display_last(&percent(alpha));
            }
        }

        let board = self.scoreboard_settings;
        rows.section("Scoreboard");
        rows.note("Hold your scores key and press Alt Attack to use the mouse; click a player to mute or vote kick.", Tone::Faint);
        rows.cvar_switch("Avatars", "Player portraits next to names.", "cg_scoreboardAvatars", board.avatars);
        rows.cvar_switch("Head-to-head", "Your kills and deaths against each player.", "cg_scoreboardHeadToHead", board.head_to_head);
        let mut muted: Vec<_> = self.muted_clients.iter().map(|(client, name)| (*client, name.clone())).collect();
        muted.sort_by_key(|(client, _)| *client);
        if muted.is_empty() {
            rows.note("Nobody is muted.", Tone::Faint);
        }
        for (client, name) in muted {
            rows.action(InterfaceId::Unmute(client), &crate::logging::strip_jka_colors(&name),
                "Muted on this client: their chat and voice commands are hidden.", "Unmute", false, true);
        }
    }

    fn chat_rows(&self, rows: &mut Rows) {
        let chat = self.chat_settings;
        rows.section("Chat box");
        rows.cvar_choice("Font", "Font of chat history and entry. Classic JKA, Jura Bold, or the modern UI font.",
            "cg_chatFont", &[("0", "Classic"), ("1", "Jura"), ("2", "Modern")], &(chat.font() as u8).to_string());
        rows.cvar_choice("Style", "Where you type. Docked puts entry below the feed; Classic uses the top bar.",
            "cg_chatStyle", &[("1", "Docked"), ("0", "Classic")], if chat.docked() { "1" } else { "0" });
        rows.cvar_switch("Image emotes", "Show :name: and symbolic emotes as images. From gfx/emoji PNGs; Unicode emoji stays on.",
            "cg_chatBoxEmojis", chat.emojis);
        rows.cvar_slider("Messages while typing", "Recent messages shown at full strength while you type.",
            "cg_chatHistoryLines", f32::from(chat.history_lines), 1.0, 20.0, 1.0);
        rows.cvar_slider("Fade after", "Seconds a message stays on screen.", "cg_chatFadeTime", chat.fade_time, 1.0, 60.0, 1.0);
        rows.display_last(&format!("{:.0} s", chat.fade_time));
        rows.cvar_slider("Keep history for", "Seconds messages are kept for the typing view.",
            "cg_chatHistoryTime", chat.history_time, 10.0, 600.0, 1.0);
        rows.display_last(&format!("{:.0} s", chat.history_time));
        rows.cvar_slider("Quiet after attacking", "Silence chat sounds after you attack. 0 keeps them on.",
            "cg_chatMuteAfterAttack", chat.mute_after_attack, 0.0, 10.0, 1.0);
        rows.display_last(&format!("{:.0} s", chat.mute_after_attack));

        rows.section("Chat input");
        rows.cvar_switch("Name completion",
            "Tab completes player names. Repeated Tab cycles matches, preferring exact names and names that start with what you typed.",
            "cg_chatboxCompletion", self.chatbox_completion);
        rows.cvar_dropdown("Clean chatbox",
            "Filter repeated messages and common spam. Clean messages strips body colours, or makes a leading body colour green; sender colours stay.",
            "cg_cleanChatbox", &[("0", "Off (original chat)"), ("1", "Clean (no body colors)"), ("2", "Clean (green initial color)")],
            &self.clean_chatbox.to_string());
        rows.cvar_switch("Chat logging",
            "Save live chat to HTML, one file per day and server. Under the active fs_game/chatlogs; demo playback is not logged.",
            "cl_chatLog", self.chat_log_enabled);

        rows.section("Console");
        rows.cvar_switch("HL2-style console",
            "Floating Source-style console window. Drag its header to move and its edges to resize; off keeps the classic console.",
            "con_hl2", self.console_hl2);
        rows.cvar_switch("Live suggestions",
            "Filter commands and cvars as you type. Up/Down pick, Tab completes, Esc hides the list.",
            "con_suggest", self.console_suggest);
        rows.cvar_switch("Timestamps", "Prefix console lines with the local time.", "con_timestamps", self.console_timestamps);

        self.translation_rows(rows);
        self.filter_rows(rows);
    }

    fn translation_rows(&self, rows: &mut Rows) {
        let settings = &self.chat_translation.settings;
        rows.section("Translation");
        let providers: Vec<(&str, &str)> = ProviderKind::ALL.iter().map(|p| (p.name(), p.label())).collect();
        rows.cvar_choice("Service",
            "Where chat is translated. MyMemory is free without a key; DeepL needs an API key; LibreTranslate is a server you choose; Local runs a model on this computer (about 1.1 GB, confirmed before download).",
            "cg_chatTranslateProvider", &providers, settings.provider.name());
        rows.cvar_choice("Translate chat",
            "When to translate incoming chat. Off sends nothing; Manual only messages you pick in the console; Automatic every message in another language.",
            "cg_chatTranslate", &[("0", "Off"), ("1", "Manual"), ("2", "Automatic")], &settings.mode.index().to_string());
        if settings.mode == Mode::Off {
            if settings.provider == ProviderKind::Local {
                self.chat_model_rows(rows, true);
                self.prompt_rows(rows, PromptKind::Translate, "Translation prompt", "{target}, {source} and {text} are filled in.");
            }
            return;
        }
        rows.note(&match settings.provider {
            ProviderKind::Local => "Translated on this computer. Nothing is sent anywhere.".to_owned(),
            ProviderKind::Libre => "Message text (never names or server details) goes to your LibreTranslate server.".to_owned(),
            other => format!("Message text (never names or server details) is sent to {}.", other.label()),
        }, Tone::Dim);
        let resolved = lang::resolve_target(&settings.target);
        let system = format!("System ({})", lang::name(resolved));
        let mut targets: Vec<(&str, &str)> = vec![("", system.as_str())];
        targets.extend(lang::targets().map(|language| (language.code, language.name)));
        rows.cvar_dropdown("Translate into",
            "Target language. System follows the Windows display language; non-Latin translations appear in the console and are marked in the chat box.",
            "cg_chatTranslateTarget", &targets, &settings.target);
        rows.cvar_choice("Show",
            "How translations appear. Translated replaces the text and marks it; Both keeps the original above; Original only when you ask in the console.",
            "cg_chatTranslateDisplay", &[("0", "Translated"), ("1", "Both"), ("2", "Original")], &settings.display.index().to_string());
        if settings.provider == ProviderKind::Local {
            self.chat_model_rows(rows, true);
            self.prompt_rows(rows, PromptKind::Translate, "Translation prompt", "{target}, {source} and {text} are filled in.");
        }
        if settings.provider == ProviderKind::Libre {
            rows.text(InterfaceId::TranslateUrl, "Server address",
                "Your LibreTranslate server. Applies when you press Enter or leave the field.",
                "cg_chatTranslateUrl", &settings.libre_url, "http://localhost:5000", None, false);
        }
        if settings.provider.secret_name().is_some() {
            let has_key = self.settings_page.translation_key_saved;
            rows.text(InterfaceId::TranslateKey, "API key",
                "Stored in Windows Credential Manager. Never in the cfg or console; DeepL free keys end in :fx. Save an empty field to remove it.",
                "", "", if has_key { "saved - type to replace" } else { "paste key" }, Some("Save"), true);
        }
        if let Some(note) = &self.chat_translation.key_note {
            rows.note(note, Tone::Dim);
        }
        rows.cvar_switch("Ignore my own messages",
            "Never translate what you wrote. You can still translate one by hand from the console.",
            "cg_chatTranslateIgnoreSelf", self.chat_llm.settings.translate_ignore_self);
        rows.cvar_switch("Team chat", "Also translate team chat automatically. Off sends it only when you pick a message.",
            "cg_chatTranslateTeam", settings.team);
        rows.cvar_switch("Demo chat", "Translate chat during demo playback.", "cg_chatTranslateDemos", settings.demos);
        let codepages: Vec<(&str, &str)> = Codepage::ALL.iter().map(|c| (c.name(), c.label())).collect();
        rows.cvar_dropdown("Old chat encoding",
            "How to read chat from clients without UTF-8. Automatic recognises Russian (Windows-1251) and Western European (Windows-1252).",
            "cg_chatTranslateCodepage", &codepages, settings.codepage.name());
        rows.note(&self.chat_translation.status_line(), Tone::Dim);
    }

    fn filter_rows(&self, rows: &mut Rows) {
        let settings = &self.chat_llm.settings;
        rows.section("Chat filter");
        rows.note("A local model masks profanity and hostility in incoming chat; filtered lines get a red mark.", Tone::Faint);
        let light = settings.assist_url.trim() == cl::LIGHT_ASSIST_URL;
        let accurate = settings.assist_url.trim().is_empty() || settings.assist_url.trim() == cl::DEFAULT_ASSIST_URL;
        let mut names = vec!["Accurate (4B)", "Light (2B)"];
        if !light && !accurate {
            names.push("Custom");
        }
        rows.choice(InterfaceId::FilterModel, "Filter model",
            "Model used for filtering. Accurate (Qwen3.5 4B, 2.7 GB, about a second per message) tells banter from abuse; Light (2B, 1.3 GB) is faster but misjudges banter. Changing it turns filtering off and never downloads.",
            "cg_chatLlmModel", &names, if light { 1 } else if accurate { 0 } else { 2 });
        rows.set_default(Some(Value::Index(0)));
        rows.cvar_switch("Filter chat",
            "Run the selected model on the CPU. If its file is missing you are asked to confirm the download first.",
            "cg_chatCensor", settings.censor);
        self.chat_model_rows(rows, false);
        if !engine().available() {
            rows.note("This build has no local model runtime (built without local-llm).", Tone::Dim);
        }
        rows.cvar_slider("Strictness",
            "How much counts as hostile. 1 only explicit words, 3 also clear harassment, 5 anything that could be a jab at you; higher hides more banter.",
            "cg_chatCensorSeverity", f32::from(settings.censor_severity), 1.0, 5.0, 1.0);
        rows.display_last(match settings.censor_severity {
            1 => "1 words", 2 => "2 insults", 3 => "3 harassment", 4 => "4 context", _ => "5 protective",
        });
        rows.cvar_switch("Catch ragebait",
            "Also filter messages meant to provoke. Judged from who killed whom and what was said just before; works best with Accurate.",
            "cg_chatCensorRagebait", settings.censor_ragebait);
        rows.cvar_choice("Filtered messages",
            "What a filtered message shows. Mask words replaces the objectionable words with ***; Hide message shows a marked placeholder.",
            "cg_chatCensorAction", &[("0", "Mask words"), ("1", "Hide message")], &settings.censor_action.index().to_string());
        rows.cvar_switch("Hold until checked",
            "Show new messages as ... until checked. About a second, so nothing appears first and is replaced later.",
            "cg_chatCensorHold", settings.censor_hold);
        rows.cvar_slider("CPU threads", "Threads the chat models may use. Auto takes about a third of the cores.",
            "cg_chatLlmThreads", f32::from(settings.threads), 0.0, 16.0, 1.0);
        rows.display_last(&if settings.threads == 0 { format!("auto ({})", jka_llm::default_threads()) }
            else { settings.threads.to_string() });
        self.prompt_rows(rows, PromptKind::Censor, "Filter prompt",
            "Keep the answer format: SAFE, or TOXIC: followed by the offending words. The strictness rule and match context are added after it.");
        self.prompt_rows(rows, PromptKind::Summary, "Summary prompt",
            "Used by chatQRD [minutes] [truth|cleanse]. {player} and {language} are filled in.");
        if let Some(note) = &self.chat_llm.edits.note {
            rows.note(note, Tone::Dim);
        }
        rows.note(&self.chat_llm.status_line(), Tone::Dim);
    }

    fn saved_prompt(&self, kind: PromptKind) -> (String, bool) {
        let settings = &self.chat_llm.settings;
        let saved = match kind {
            PromptKind::Translate => &settings.translate_prompt,
            PromptKind::Censor => &settings.censor_prompt,
            PromptKind::Summary => &settings.summary_prompt,
        };
        (if saved.is_empty() { kind.default_text().to_owned() } else { cl::unescape_prompt(saved) }, !saved.is_empty())
    }

    fn prompt_rows(&self, rows: &mut Rows, kind: PromptKind, label: &str, detail: &str) {
        let (saved, custom) = self.saved_prompt(kind);
        rows.note(&format!("{label}  ({})", kind.cvar()), Tone::Text);
        rows.text_area(InterfaceId::Prompt(kind), detail, &saved, "", if kind == PromptKind::Censor { 7 } else { 3 });
        let edited = self.settings_text_buffer(InterfaceId::Prompt(kind).into())
            .is_some_and(|text| text.trim() != saved.trim());
        rows.buttons(detail, &[
            (InterfaceId::PromptDefault(kind).into(), "Use default", false),
            (InterfaceId::PromptApply(kind).into(), "Apply", true),
        ]);
        rows.button_enabled(0, custom || edited);
        rows.button_enabled(1, edited);
    }

    fn chat_model_rows(&self, rows: &mut Rows, translate: bool) {
        let settings = &self.chat_llm.settings;
        let (saved, active, default, default_name) = if translate {
            (settings.translate_url.clone(), settings.translate_model().to_owned(), cl::DEFAULT_TRANSLATE_URL, "Hy-MT2 1.8B, 1.1 GB")
        } else {
            (settings.assist_url.clone(), settings.assist_model().to_owned(), cl::DEFAULT_ASSIST_URL, "Qwen3.5 4B, 2.7 GB")
        };
        rows.text(InterfaceId::ModelUrl(translate), "Model address",
            &format!("A link to a .gguf file. Empty uses {default_name}; Apply only changes the selection and never downloads."),
            "", &saved, default, Some("Apply"), false);
        let host = engine();
        let state = host.state(&active);
        let cached = host.cached(&active);
        let (label, tone) = match &state {
            ModelState::Idle if cached => ("Downloaded \u{b7} unloaded".to_owned(), Tone::Dim),
            ModelState::Idle => ("Not downloaded \u{b7} stopped".to_owned(), Tone::Dim),
            ModelState::Ready => ("Loaded in system RAM \u{b7} CPU".to_owned(), Tone::Accent),
            ModelState::Failed(_) => (state.describe(), Tone::Danger),
            other => (other.describe(), Tone::Warning),
        };
        rows.status(Id::None, "Model state", "Where the selected model is: downloaded, loaded or working.", &label, tone);
        if let ModelState::Downloading { done, total } = state {
            let fraction = if total > 0 { (done as f64 / total as f64).clamp(0.0, 1.0) as f32 } else { 0.0 };
            rows.progress(fraction, &format!("Downloading  {:.0}%", fraction * 100.0));
            rows.note("Cancel keeps the partial download; enable the feature again to resume.", Tone::Faint);
        }
        let mut actions: Vec<(Id, &str, bool)> = Vec::new();
        if self.chat_model_in_use(&active)
            || matches!(state, ModelState::Ready | ModelState::Loading | ModelState::Downloading { .. })
        {
            actions.push((InterfaceId::ModelStop(translate).into(), match state {
                ModelState::Downloading { .. } => "Cancel download",
                ModelState::Loading => "Cancel load",
                _ => "Stop & unload",
            }, false));
        }
        if cached {
            actions.push((InterfaceId::ModelDelete(translate).into(), "Delete file", false));
        }
        let pending = self.chat_llm.edits.download.as_ref().filter(|pending| {
            pending.url == active && matches!(pending.usage, ChatModelUse::Translation(_)) == translate
        });
        if pending.is_none() && self.chat_model_in_use(&active) && matches!(state, ModelState::Idle) && !cached {
            rows.note("Download required. Nothing downloads until you confirm.", Tone::Warning);
            actions.push((InterfaceId::ModelReview(translate).into(), "Review download", true));
        }
        if !actions.is_empty() {
            rows.buttons(if translate {
                "Stop turns local translation off and keeps the downloaded file."
            } else {
                "Stop turns filtering off, cancels summaries and keeps the downloaded file."
            }, &actions);
        }
        if let Some(pending) = pending {
            let size = if active == cl::DEFAULT_TRANSLATE_URL { "about 1.1 GB" }
                else if active == cl::DEFAULT_ASSIST_URL { "about 2.7 GB" }
                else if active == cl::LIGHT_ASSIST_URL { "about 1.3 GB" }
                else { "size depends on the file" };
            rows.note(&format!("Download this model ({size}) to DinurdoJK/cache/llm?"), Tone::Warning);
            rows.note(&active, Tone::Faint);
            let action = match pending.usage {
                ChatModelUse::Filter => "Download & enable filter",
                ChatModelUse::Translation(_) => "Download & enable translation",
                ChatModelUse::Summary { .. } => "Download & summarize",
            };
            rows.buttons("A partial file resumes when the server supports it.", &[
                (InterfaceId::ModelDownloadCancel.into(), "Cancel", false),
                (InterfaceId::ModelDownload.into(), action, true),
            ]);
        }
        if self.chat_llm.edits.delete_model.as_deref() == Some(active.as_str()) {
            rows.note("Delete this model from disk? Features using it stop; using it later needs a new download.", Tone::Warning);
            rows.buttons("Removes the downloaded model file.", &[
                (InterfaceId::ModelDeleteCancel(translate).into(), "Keep file", false),
                (InterfaceId::ModelDeleteConfirm(translate).into(), "Delete file & turn off", true),
            ]);
        }
    }

    /// The active model address for the translation (`true`) or filter model.
    fn active_model(&self, translate: bool) -> String {
        let settings = &self.chat_llm.settings;
        if translate { settings.translate_model().to_owned() } else { settings.assist_model().to_owned() }
    }

    pub(super) fn apply_interface_setting(&mut self, id: InterfaceId, value: Value) {
        use InterfaceId::*;
        let set = |app: &mut Self, cvar: &str, value: String| {
            if let Err(error) = app.set_console_cvar(cvar, &value) {
                app.console_status = error;
            }
        };
        match (id, value) {
            (Palette, Value::Index(k)) => {
                if let Some(scheme) = crate::palette::Scheme::ALL.get(k) {
                    self.remember_palette();
                    set(self, "ui_palette", scheme.index().to_string());
                }
            }
            (PaletteFilter, Value::Index(k)) if k <= 2 => self.settings_page.palette_filter = k,
            (PaletteRandom, Value::Press) => {
                let page = &self.settings_page;
                if let Some(index) = crate::palette::random_authored(page.palette_filter, page.palette_rolled) {
                    self.remember_palette();
                    crate::palette::Profile::authored(&crate::palette::schemes::AUTHORED[index]).apply();
                    self.settings_page.palette_rolled = Some(index);
                    self.refresh_ui_palette();
                }
            }
            (PalettePrevious, Value::Press) => {
                if let Some((profile, rolled)) = self.settings_page.palette_history.pop() {
                    profile.apply();
                    self.settings_page.palette_rolled = rolled;
                    self.refresh_ui_palette();
                }
            }
            (PaletteAll, Value::Bool(on)) => {
                self.settings_page.palette_all = on;
                self.settings_page.open = None;
                self.settings_page.picker = None;
                self.settings_page.detail = None;
            }
            (PaletteColor(token), Value::Color(rgb)) => {
                let rgb = color_picker::to_bytes(rgb);
                if token.current_rgb() != rgb {
                    token.set_rgb(rgb);
                    self.refresh_ui_palette();
                }
            }
            (PaletteLoad, Value::Index(k)) if k > 0 => {
                if let Some(profile) = self.palette_library.select(k - 1) {
                    self.remember_palette();
                    profile.apply();
                    self.refresh_ui_palette();
                }
            }
            (PaletteReload, Value::Press) => self.palette_library.reload(),
            (EditHud, Value::Press) if !self.front_end => {
                self.hud_edit_selected = None;
                self.hud_edit_drag_origin = None;
                self.hud_edit_drag_delta = [0.0, 0.0];
                self.hud_edit_chat_resize_origin = None;
                self.hud_edit_chat_resize_corner = None;
                self.set_overlay(OverlayMode::HudEdit);
            }
            (Component(element), Value::Index(k)) => {
                let Some(&(choice, _)) = choices_for(element).get(k) else { return };
                let (mut helper, mut native) = (self.strafe_helper.flags, self.japro_cg.speedometer.flags);
                components::select(element, choice, &mut helper, &mut native);
                // Apply both final masks: neither setter may keep an old provider.
                set(self, "cg_speedometer", native.to_string());
                set(self, "cg_strafeHelper", helper.to_string());
            }
            (XonoticCenter, Value::Bool(_)) => {
                set(self, "cg_strafeHelper", (self.strafe_helper.flags ^ crate::ui::SHELPER_XONOTIC_VELOCITY).to_string());
            }
            (XonoticProjection, Value::Index(k)) => {
                let bit = match k { 1 => crate::ui::SHELPER_XONOTIC_PERSPECTIVE, 2 => crate::ui::SHELPER_XONOTIC_PANORAMIC, _ => 0 };
                let flags = (self.strafe_helper.flags
                    & !(crate::ui::SHELPER_XONOTIC_PERSPECTIVE | crate::ui::SHELPER_XONOTIC_PANORAMIC)) | bit;
                set(self, "cg_strafeHelper", flags.to_string());
            }
            (HelperDirections, Value::Index(k)) => {
                if let Some(&(bit, _)) = DIRECTIONS.get(k) {
                    set(self, "cg_strafeHelper", (self.strafe_helper.flags ^ bit).to_string());
                }
            }
            (HelperOffset, Value::Number(n)) => set(self, "cg_strafeHelperOffset", format!("{}", n.round())),
            (CrosshairColor | HelperColor, Value::Color(rgb)) => {
                let rgb = color_picker::to_bytes(rgb);
                let (cvar, alpha) = if id == CrosshairColor {
                    ("cg_crosshairColor", self.crosshair.color[3])
                } else {
                    ("cg_strafeHelperActiveColor", self.strafe_helper.active_color[3])
                };
                set(self, cvar, format!("{} {} {} {}", rgb[0], rgb[1], rgb[2], alpha));
            }
            (SpeedometerBit(bit), Value::Bool(_)) => {
                // 256/512 and 4096/8192 are radio pairs: one clears its partner.
                let flags = crate::speedometer::toggle(self.japro_cg.speedometer.flags, usize::from(bit));
                set(self, "cg_speedometer", flags.to_string());
            }
            (Crosshair, Value::Index(k)) => {
                let (tiles, selected) = self.crosshair_tiles();
                let Some(&(tile_style, tile_image)) = tiles.get(k) else { return };
                let (style, image) = (self.crosshair.style, self.crosshair.image);
                // Clicking the active crosshair turns it off; cg_drawCrosshair
                // stays the on/off switch in every mode.
                let (next_style, next_image) = if selected == Some(k) {
                    (0, image)
                } else if tile_image != 0 {
                    (style.max(1), tile_image)
                } else {
                    (tile_style, 0)
                };
                if next_style != style {
                    set(self, "cg_drawCrosshair", next_style.to_string());
                }
                if next_image != image {
                    set(self, "cg_crosshairImage", next_image.to_string());
                }
            }
            (LeadMode, Value::Index(k)) => {
                set(self, "cg_leadIndicator", ["0", "1", "100"].get(k).copied().unwrap_or("0").to_owned());
            }
            (KillfeedStyle, Value::Index(k)) => {
                if let Some(style) = crate::ui::KillfeedStyle::ALL.get(k) {
                    set(self, "cg_killfeedStyle", style.index().to_string());
                }
            }
            (Unmute(client), Value::Press) => {
                self.muted_clients.remove(&client);
                self.publish_transient_ui();
            }
            (FilterModel, Value::Index(k)) if k < 2 => {
                let value = if k == 1 { cl::LIGHT_ASSIST_URL } else { "" };
                self.chat_llm.edits.note = self.set_console_cvar("cg_chatLlmModel", value).err();
            }
            (ModelStop(translate), Value::Press) => {
                let active = self.active_model(translate);
                self.unload_chat_model(Some(&active));
            }
            (ModelDelete(translate), Value::Press) => {
                self.chat_llm.edits.delete_model = Some(self.active_model(translate));
            }
            (ModelDeleteCancel(_), Value::Press) => self.chat_llm.edits.delete_model = None,
            (ModelDeleteConfirm(translate), Value::Press) => {
                let active = self.active_model(translate);
                self.unload_chat_model(Some(&active));
                self.chat_llm.edits.note = engine().delete_cached(&active).err();
                self.chat_llm.edits.delete_model = None;
            }
            (ModelReview(translate), Value::Press) => {
                let usage = if translate {
                    ChatModelUse::Translation(self.chat_translation.settings.mode)
                } else {
                    ChatModelUse::Filter
                };
                self.request_chat_model_download(usage);
            }
            (ModelDownload, Value::Press) => self.confirm_chat_model_download(),
            (ModelDownloadCancel, Value::Press) => self.chat_llm.edits.download = None,
            (PromptDefault(kind), Value::Press) => {
                self.chat_llm.edits.note = self.set_console_cvar(kind.cvar(), "").err();
                self.settings_text_done(Prompt(kind).into());
            }
            (PromptApply(kind), Value::Press) => {
                let Some(text) = self.settings_text_buffer(Prompt(kind).into()).map(|t| t.trim().to_owned()) else { return };
                // Storing the default text itself would pin it; keep "".
                let value = if text == kind.default_text() { String::new() } else { cl::escape_prompt(&text) };
                self.chat_llm.edits.note = self.set_console_cvar(kind.cvar(), &value).err();
                self.settings_text_done(Prompt(kind).into());
            }
            _ => {}
        }
    }

    pub(super) fn apply_interface_text(&mut self, id: InterfaceId, text: String) {
        match id {
            InterfaceId::PaletteSave => self.palette_library.save(&text, crate::palette::Profile::snapshot()),
            InterfaceId::TranslateUrl => {
                if text != self.chat_translation.settings.libre_url {
                    if let Err(error) = self.set_console_cvar("cg_chatTranslateUrl", &text) {
                        self.chat_translation.key_note = Some(error);
                    }
                }
            }
            InterfaceId::TranslateKey => {
                self.chat_translation.key_input = text;
                self.save_chat_translation_key();
            }
            InterfaceId::ModelUrl(translate) => {
                let cvar = if translate { "cg_chatTranslateModel" } else { "cg_chatLlmModel" };
                self.chat_llm.edits.note = self.set_console_cvar(cvar, &text).err();
            }
            _ => {}
        }
    }

    /// Keep the colours about to be replaced for the Previous button.
    fn remember_palette(&mut self) {
        let page = &mut self.settings_page;
        if page.palette_history.len() >= 32 {
            page.palette_history.remove(0);
        }
        page.palette_history.push((crate::palette::Profile::snapshot(), page.palette_rolled));
    }

    /// One live refresh path for presets, individual colours and saved profiles.
    pub(in crate::app) fn refresh_ui_palette(&mut self) {
        crate::app::egui_theme::apply(&self.egui_ctx);
        if let Some(companion) = self.companion.as_mut() {
            crate::app::egui_theme::apply(&companion.egui_ctx);
            companion.repaint_requested = true;
        }
        self.egui_repaint_requested = true;
        self.mark_config_dirty();
        self.publish_ui();
        self.publish_transient_ui();
    }

    /// Test hook: build the chat filter rows and press their visible
    /// "Stop & unload" button, as a click on the native page would.
    #[cfg(test)]
    pub(in crate::app) fn press_filter_model_stop_for_test(&mut self) -> bool {
        use crate::ui::settings_page::ItemKind;
        let mut rows = Rows::default();
        self.filter_rows(&mut rows);
        let found = rows.items.iter().enumerate().find_map(|(i, item)| match &item.kind {
            ItemKind::Buttons(buttons) => buttons.iter().position(|b| b.label == "Stop & unload").map(|k| (i, k)),
            _ => None,
        });
        let Some((i, k)) = found else { return false };
        let id = rows.buttons[i][k];
        self.settings_apply(id, Value::Press);
        true
    }
}
