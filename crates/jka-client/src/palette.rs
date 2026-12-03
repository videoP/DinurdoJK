//! The client's one colour palette.
//!
//! Five base tones, shared by the egui menus (`app::egui_theme`) and the
//! renderer-native gameplay UI (`ui::*`), so a menu, the scoreboard and the
//! kill feed read as one family:
//!
//! | name        | hex      | role                                  |
//! |-------------|----------|---------------------------------------|
//! | Celadon     | `afd5aa` | accent, selection, positive state     |
//! | White Smoke | `f0f2ef` | primary text                          |
//! | Stone Brown | `5c5346` | structure: rules, outlines, surfaces  |
//! | Silver      | `a69f98` | secondary text                        |
//! | Smoky Rose  | `8c6057` | warm secondary accent, danger         |
//!
//! The original resolved menu, native UI and Studio tokens are the immutable
//! presets below. Custom palettes override individual RGB values, preserving
//! the original opacity and exact unedited preset values.

pub(crate) const CELADON: [u8; 3] = [0xAF, 0xD5, 0xAA];
pub(crate) const WHITE_SMOKE: [u8; 3] = [0xF0, 0xF2, 0xEF];
pub(crate) const STONE_BROWN: [u8; 3] = [0x5C, 0x53, 0x46];
pub(crate) const SILVER: [u8; 3] = [0xA6, 0x9F, 0x98];
pub(crate) const SMOKY_ROSE: [u8; 3] = [0x8C, 0x60, 0x57];

/// Darkest surface: Stone Brown at roughly a fifth of its brightness.
pub(crate) const INK: [u8; 3] = [0x14, 0x12, 0x10];

/// Linear mix of two palette tones, `t` = 0 gives `a`.
pub(crate) const fn mix(a: [u8; 3], b: [u8; 3], t: f32) -> [u8; 3] {
    [lerp(a[0], b[0], t), lerp(a[1], b[1], t), lerp(a[2], b[2], t)]
}

const fn lerp(x: u8, y: u8, t: f32) -> u8 {
    (x as f32 + (y as f32 - x as f32) * t + 0.5) as u8
}

/// Palette tone as the `[r, g, b, a]` floats the 2D UI vertices take.
pub(crate) const fn rgba(c: [u8; 3], alpha: f32) -> [f32; 4] {
    [c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0, alpha]
}

/// The colour scheme the menus and gameplay UI are drawn in, picked at
/// Setup -> Interface -> PALETTE (`ui_palette`). Classic is the original blue
/// slate with neon accents; Celadon is the five-tone palette above.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Scheme {
    #[default]
    Classic,
    Celadon,
}

impl Scheme {
    pub(crate) const ALL: [Scheme; 2] = [Scheme::Classic, Scheme::Celadon];

    pub(crate) const fn index(self) -> i32 {
        match self {
            Scheme::Classic => 0,
            Scheme::Celadon => 1,
        }
    }

    /// Unknown values fall back to Classic.
    pub(crate) const fn from_index(index: i32) -> Self {
        match index {
            1 => Scheme::Celadon,
            _ => Scheme::Classic,
        }
    }

    pub(crate) const fn label(self) -> &'static str {
        match self {
            Scheme::Classic => "Classic",
            Scheme::Celadon => "Celadon",
        }
    }

    pub(crate) const fn description(self) -> &'static str {
        match self {
            Scheme::Classic => "Blue slate surfaces with a sky-blue accent: the original menu look.",
            Scheme::Celadon => "Warm Stone Brown surfaces with Celadon green and Smoky Rose.",
        }
    }
}

static ACTIVE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

pub(crate) fn active() -> Scheme {
    Scheme::from_index(i32::from(ACTIVE.load(std::sync::atomic::Ordering::Relaxed)))
}

fn set_scheme(scheme: Scheme) {
    ACTIVE.store(scheme.index() as u8, std::sync::atomic::Ordering::Relaxed);
}


const SLATE_INK: [u8; 3] = [0x0B, 0x0F, 0x15];
const SLATE_LINE: [u8; 3] = [0x3C, 0x49, 0x5A];
const SLATE_TEXT: [u8; 3] = [0xEB, 0xF0, 0xF6];
const SLATE_DIM: [u8; 3] = [0xAD, 0xBA, 0xC9];
const SLATE_FAINT: [u8; 3] = [0x8B, 0x99, 0xAA];
const SKY: [u8; 3] = [0x59, 0xA9, 0xFF];
const CORAL: [u8; 3] = [0xFF, 0x74, 0x66];

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU32, Ordering};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Group { Menu, Hud, Console, Studio }

// Keep the original representation of every preset: native colours are
// straight floats, while egui's translucent colours are premultiplied bytes.
#[derive(Clone, Copy)]
enum PresetColor { Egui(egui::Color32), Hud([f32; 4]) }
const fn rgb(c: [u8; 3]) -> PresetColor {
    PresetColor::Egui(egui::Color32::from_rgb(c[0], c[1], c[2]))
}
const fn premul(r: u8, g: u8, b: u8, a: u8) -> PresetColor {
    PresetColor::Egui(egui::Color32::from_rgba_premultiplied(r, g, b, a))
}
const fn float(c: [f32; 4]) -> PresetColor { PresetColor::Hud(c) }
const fn px(r: u8, g: u8, b: u8) -> [u8; 3] { [r, g, b] }

macro_rules! palette_tokens {
    ($($token:ident, $group:ident, $label:literal => $classic:expr, $celadon:expr;)*) => {
        // Variant names are stable serialized identifiers, independent of row order.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
        #[repr(usize)]
        pub(crate) enum Token { $($token,)* }
        impl Token {
            pub(crate) const ALL: &'static [Self] = &[$(Self::$token,)*];
            pub(crate) const fn key(self) -> &'static str {
                match self { $(Self::$token => stringify!($token),)* }
            }
            pub(crate) const fn group(self) -> Group {
                match self { $(Self::$token => Group::$group,)* }
            }
            pub(crate) const fn label(self) -> &'static str {
                match self { $(Self::$token => $label,)* }
            }
            #[inline]
            fn baseline(self, scheme: Scheme) -> PresetColor {
                const CLASSIC: [PresetColor; Token::ALL.len()] = [$($classic,)*];
                const CELADON_PRESET: [PresetColor; Token::ALL.len()] = [$($celadon,)*];
                match scheme {
                    Scheme::Classic => CLASSIC[self as usize],
                    Scheme::Celadon => CELADON_PRESET[self as usize],
                }
            }
        }
    };
}

palette_tokens! {
    MenuChrome, Menu, "Chrome" => rgb([0x0B, 0x0F, 0x15]), rgb(INK);
    MenuSurface, Menu, "Surface" => rgb([0x13, 0x18, 0x20]), rgb(mix(INK, STONE_BROWN, 0.16));
    MenuSurfaceAlt, Menu, "Alternate surface" => rgb([0x17, 0x1D, 0x26]), rgb(mix(INK, STONE_BROWN, 0.26));
    MenuInset, Menu, "Inset" => rgb([0x0D, 0x11, 0x17]), rgb(mix(INK, [0, 0, 0], 0.25));
    MenuControl, Menu, "Control" => rgb([0x20, 0x28, 0x33]), rgb(mix(INK, STONE_BROWN, 0.38));
    MenuControlHover, Menu, "Control hover" => rgb([0x2B, 0x35, 0x43]), rgb(mix(INK, STONE_BROWN, 0.58));
    MenuControlSelected, Menu, "Control selected" => rgb([0x1C, 0x3E, 0x63]), rgb(mix(INK, CELADON, 0.30));
    MenuControlSelectedHover, Menu, "Control selected hover" => rgb([0x24, 0x4D, 0x79]), rgb(mix(INK, CELADON, 0.40));
    MenuHairline, Menu, "Hairline" => rgb([0x1E, 0x25, 0x2F]), rgb(mix(INK, STONE_BROWN, 0.36));
    MenuLine, Menu, "Line" => rgb([0x2A, 0x33, 0x40]), rgb(mix(INK, STONE_BROWN, 0.62));
    MenuLineStrong, Menu, "Line strong" => rgb([0x3C, 0x49, 0x5A]), rgb(STONE_BROWN);
    MenuAccent, Menu, "Accent" => rgb([0x59, 0xA9, 0xFF]), rgb(CELADON);
    MenuAccentDeep, Menu, "Accent deep" => rgb([0x2C, 0x63, 0xA8]), rgb(mix(CELADON, INK, 0.45));
    MenuAccentHover, Menu, "Accent hover" => rgb([0x3A, 0x7C, 0xCB]), rgb(mix(CELADON, INK, 0.25));
    MenuPrimaryHover, Menu, "Primary button hover" => rgb(mix(CELADON, WHITE_SMOKE, 0.35)), rgb(mix(CELADON, WHITE_SMOKE, 0.35));
    MenuText, Menu, "Text" => rgb([0xEB, 0xF0, 0xF6]), rgb(WHITE_SMOKE);
    MenuTextDim, Menu, "Text dim" => rgb([0xAD, 0xBA, 0xC9]), rgb(mix(WHITE_SMOKE, SILVER, 0.55));
    MenuTextFaint, Menu, "Text faint" => rgb([0x8B, 0x99, 0xAA]), rgb(SILVER);
    MenuTextDisabled, Menu, "Text disabled" => rgb([0x55, 0x5F, 0x6C]), rgb(mix(SILVER, INK, 0.50));
    MenuWarning, Menu, "Warning" => rgb([0xFF, 0xB8, 0x3C]), rgb([0xE6, 0xC2, 0x6E]);
    MenuWarningDeep, Menu, "Warning deep" => rgb([0x8D, 0x59, 0x13]), rgb(mix([0xE6, 0xC2, 0x6E], INK, 0.55));
    MenuDanger, Menu, "Danger" => rgb([0xFF, 0x74, 0x66]), rgb(mix(SMOKY_ROSE, WHITE_SMOKE, 0.30));
    MenuShadow, Menu, "Shadow" => premul(0x01, 0x03, 0x08, 0xE6), premul(0x05, 0x04, 0x03, 0xE6);
    MenuVideoScrim, Menu, "Video scrim" => premul(0x06, 0x09, 0x0E, 0x99), premul(0x0C, 0x0B, 0x09, 0x99);
    MenuRailFill, Menu, "Rail fill" => premul(0x0B, 0x0F, 0x15, 0xE0), premul(0x12, 0x10, 0x0E, 0xE0);
    MenuPanelFill, Menu, "Panel fill" => premul(0x11, 0x16, 0x1D, 0xF7), premul(0x1A, 0x18, 0x14, 0xF7);
    HudText, Hud, "Text" => float(rgba(SLATE_TEXT, 1.0)), float(rgba(WHITE_SMOKE, 1.0));
    HudTextDim, Hud, "Text dim" => float(rgba(SLATE_DIM, 1.0)), float(rgba(SILVER, 1.0));
    HudTextFaint, Hud, "Text faint" => float(rgba(SLATE_FAINT, 1.0)), float(rgba(mix(SILVER, STONE_BROWN, 0.45), 1.0));
    HudAccent, Hud, "Accent" => float(rgba(SKY, 1.0)), float(rgba(CELADON, 1.0));
    HudRose, Hud, "Rose" => float(rgba(CORAL, 1.0)), float(rgba(SMOKY_ROSE, 1.0));
    HudRoseLight, Hud, "Rose light" => float(rgba(mix(CORAL, SLATE_TEXT, 0.35), 1.0)), float(rgba(mix(SMOKY_ROSE, WHITE_SMOKE, 0.35), 1.0));
    HudRule, Hud, "Rule" => float(rgba(SLATE_LINE, 1.0)), float(rgba(STONE_BROWN, 1.0));
    HudSlabTop, Hud, "Slab top" => float(rgba(mix(SLATE_INK, SLATE_LINE, 0.30), 0.94)), float(rgba(mix(INK, STONE_BROWN, 0.30), 0.94));
    HudSlabBottom, Hud, "Slab bottom" => float(rgba(SLATE_INK, 0.94)), float(rgba(INK, 0.94));
    HudStrip, Hud, "Strip" => float(rgba(SLATE_INK, 0.62)), float(rgba(INK, 0.62));
    HudShadow, Hud, "Shadow" => float([0.0, 0.0, 0.0, 0.32]), float([0.0, 0.0, 0.0, 0.32]);
    HudTeamRed, Hud, "Team red" => float(rgba([0xFF, 0x56, 0x4C], 1.0)), float(rgba(mix(SMOKY_ROSE, [0xE0, 0x4A, 0x3E], 0.6), 1.0));
    HudTeamBlue, Hud, "Team blue" => float(rgba([0x4C, 0x8C, 0xFF], 1.0)), float(rgba(mix([0x5A, 0x8C, 0xD8], WHITE_SMOKE, 0.12), 1.0));
    HudGold, Hud, "Gold" => float(rgba([0xFF, 0xB8, 0x3C], 1.0)), float(rgba([0xE6, 0xC2, 0x6E], 1.0));
    HudConsoleCyan, Console, "Console cyan" => float([0.28, 0.86, 0.95, 1.0]), float(rgba(CELADON, 1.0));
    HudConsoleMagenta, Console, "Console magenta" => float([1.0, 0.30, 0.56, 1.0]), float(rgba(mix(SMOKY_ROSE, WHITE_SMOKE, 0.35), 1.0));
    HudConsoleAmber, Console, "Console amber" => float([1.0, 0.72, 0.28, 1.0]), float(rgba([0xE6, 0xC2, 0x6E], 1.0));
    HudConsoleText, Console, "Console text" => float([0.80, 0.86, 0.93, 1.0]), float(rgba(mix(WHITE_SMOKE, SILVER, 0.35), 1.0));
    HudConsoleBright, Console, "Console bright" => float([0.95, 0.97, 1.0, 1.0]), float(rgba(WHITE_SMOKE, 1.0));
    HudConsoleDim, Console, "Console dim" => float([0.50, 0.60, 0.73, 1.0]), float(rgba(SILVER, 1.0));
    HudConsoleFaint, Console, "Console faint" => float([0.32, 0.40, 0.52, 1.0]), float(rgba(mix(SILVER, STONE_BROWN, 0.45), 1.0));
    HudConsoleBodyTop, Console, "Console body top" => float([0.012, 0.016, 0.036, 0.975]), float([0.062, 0.055, 0.047, 0.975]);
    HudConsoleBodyBottom, Console, "Console body bottom" => float([0.024, 0.030, 0.066, 0.965]), float([0.090, 0.081, 0.069, 0.965]);
    HudConsoleChip, Console, "Console chip" => float([0.04, 0.07, 0.13, 0.92]), float([0.11, 0.10, 0.085, 0.92]);
    HudConsoleField, Console, "Console field" => float([0.03, 0.05, 0.10, 0.98]), float([0.085, 0.077, 0.065, 0.98]);
    HudConsoleBar, Console, "Console bar" => float([0.045, 0.065, 0.125, 0.94]), float([0.12, 0.108, 0.092, 0.94]);
    HudConsoleCard, Console, "Console card" => float([0.020, 0.028, 0.056, 0.99]), float([0.075, 0.068, 0.058, 0.99]);
    HudConsoleSuggestCard, Console, "Console suggest card" => float([0.020, 0.028, 0.056, 0.985]), float([0.075, 0.068, 0.058, 0.985]);
    HudHudInkTop, Hud, "HUD ink top" => float(rgba(mix(SLATE_INK, SLATE_LINE, 0.22), 0.84)), float(rgba(mix(INK, STONE_BROWN, 0.22), 0.84));
    HudHudInkBottom, Hud, "HUD ink bottom" => float(rgba(SLATE_INK, 0.80)), float(rgba(INK, 0.80));
    HudHudLabel, Hud, "HUD label" => float(rgba(SLATE_DIM, 1.0)), float(rgba(SILVER, 1.0));
    HudHudValue, Hud, "HUD value" => float(rgba(SLATE_TEXT, 1.0)), float(rgba(WHITE_SMOKE, 1.0));
    HudParchment, Hud, "Parchment" => float(rgba(mix(SLATE_FAINT, SLATE_LINE, 0.55), 1.0)), float(rgba(mix(SILVER, STONE_BROWN, 0.55), 1.0));
    StudioChrome, Studio, "Chrome" => rgb(px(15, 18, 28)), rgb(mix(INK, [0, 0, 0], 0.15));
    StudioSurface, Studio, "Surface" => rgb(px(23, 27, 42)), rgb(mix(INK, STONE_BROWN, 0.14));
    StudioSurfaceAlt, Studio, "Alternate surface" => rgb(px(30, 35, 53)), rgb(mix(INK, STONE_BROWN, 0.26));
    StudioInset, Studio, "Inset" => rgb(px(17, 21, 34)), rgb(mix(INK, [0, 0, 0], 0.30));
    StudioControl, Studio, "Control" => rgb(px(35, 42, 64)), rgb(mix(INK, STONE_BROWN, 0.40));
    StudioControlHover, Studio, "Control hover" => rgb(px(46, 56, 82)), rgb(mix(INK, STONE_BROWN, 0.60));
    StudioControlSelected, Studio, "Control selected" => rgb(px(24, 76, 100)), rgb(mix(INK, CELADON, 0.30));
    StudioHairline, Studio, "Hairline" => rgb(px(39, 46, 66)), rgb(mix(INK, STONE_BROWN, 0.36));
    StudioLine, Studio, "Line" => rgb(px(48, 58, 86)), rgb(mix(INK, STONE_BROWN, 0.62));
    StudioLineStrong, Studio, "Line strong" => rgb(px(63, 76, 112)), rgb(STONE_BROWN);
    StudioAccent, Studio, "Accent" => rgb(px(71, 219, 242)), rgb(CELADON);
    StudioAccentDeep, Studio, "Accent deep" => rgb(px(13, 92, 116)), rgb(mix(CELADON, INK, 0.55));
    StudioAccentHover, Studio, "Accent hover" => rgb(px(19, 122, 150)), rgb(mix(CELADON, INK, 0.35));
    StudioMagenta, Studio, "Magenta" => rgb(px(255, 77, 143)), rgb(mix(SMOKY_ROSE, WHITE_SMOKE, 0.25));
    StudioText, Studio, "Text" => rgb(px(214, 226, 240)), rgb(mix(WHITE_SMOKE, SILVER, 0.25));
    StudioTextBright, Studio, "Text bright" => rgb(px(242, 247, 255)), rgb(WHITE_SMOKE);
    StudioTextDim, Studio, "Text dim" => rgb(px(140, 162, 192)), rgb(SILVER);
    StudioTextFaint, Studio, "Text faint" => rgb(px(108, 128, 160)), rgb(mix(SILVER, INK, 0.30));
    StudioTextDisabled, Studio, "Text disabled" => rgb(px(74, 85, 110)), rgb(mix(SILVER, INK, 0.55));
    StudioWarning, Studio, "Warning" => rgb(px(255, 184, 71)), rgb([0xE6, 0xC2, 0x6E]);
    StudioDanger, Studio, "Danger" => rgb(px(255, 84, 112)), rgb(mix(SMOKY_ROSE, WHITE_SMOKE, 0.30));
    StudioLaneA, Studio, "Lane A" => rgb(px(28, 33, 49)), rgb(px(0x2A, 0x26, 0x21));
    StudioLaneB, Studio, "Lane B" => rgb(px(23, 27, 43)), rgb(px(0x22, 0x1F, 0x1B));
}

// One atomic lookup per token; no heap allocation, lock or palette generation
// on native draw paths. RGB is 24 bits; bit 24 denotes an unedited token.
const INHERIT: u32 = 1 << 24;
static OVERRIDES: [AtomicU32; Token::ALL.len()] =
    [const { AtomicU32::new(INHERIT) }; Token::ALL.len()];

fn pack(rgb: [u8; 3]) -> u32 {
    u32::from_be_bytes([0, rgb[0], rgb[1], rgb[2]])
}
fn unpack(value: u32) -> [u8; 3] {
    let [_, r, g, b] = value.to_be_bytes();
    [r, g, b]
}

impl Token {
    #[inline]
    fn override_rgb(self) -> Option<[u8; 3]> {
        let value = OVERRIDES[self as usize].load(Ordering::Relaxed);
        (value != INHERIT).then(|| unpack(value))
    }

    pub(crate) fn preset_rgb(self, scheme: Scheme) -> [u8; 3] {
        match self.baseline(scheme) {
            PresetColor::Egui(c) => {
                let [r, g, b, _] = c.to_srgba_unmultiplied();
                [r, g, b]
            }
            PresetColor::Hud(c) => [c[0], c[1], c[2]].map(|v| (v * 255.0).round() as u8),
        }
    }

    pub(crate) fn current_rgb(self) -> [u8; 3] {
        self.override_rgb().unwrap_or_else(|| self.preset_rgb(active()))
    }

    pub(crate) fn set_rgb(self, rgb: [u8; 3]) {
        let value = if rgb == self.preset_rgb(active()) { INHERIT } else { pack(rgb) };
        OVERRIDES[self as usize].store(value, Ordering::Relaxed);
    }

    #[inline]
    pub(crate) fn egui(self) -> egui::Color32 {
        let PresetColor::Egui(base) = self.baseline(active()) else { unreachable!("egui palette token") };
        match self.override_rgb() {
            Some([r, g, b]) => egui::Color32::from_rgba_unmultiplied(r, g, b, base.a()),
            None => base,
        }
    }

    #[inline]
    pub(crate) fn hud(self) -> [f32; 4] {
        let PresetColor::Hud(base) = self.baseline(active()) else { unreachable!("native palette token") };
        match self.override_rgb() {
            Some(rgb) => rgba(rgb, base[3]),
            None => base,
        }
    }
}

/// An immutable-preset base plus independently edited RGB tokens. Used by
/// config snapshots and the named library (never consulted during drawing).
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct Profile {
    pub(crate) scheme: Scheme,
    pub(crate) colors: BTreeMap<Token, [u8; 3]>,
}

impl Profile {
    pub(crate) fn preset(scheme: Scheme) -> Self {
        Self { scheme, colors: BTreeMap::new() }
    }

    pub(crate) fn snapshot() -> Self {
        Self { scheme: active(), colors: Token::ALL.iter().filter_map(|&t| t.override_rgb().map(|c| (t, c))).collect() }
    }

    pub(crate) fn apply(&self) {
        set_scheme(self.scheme);
        for &token in Token::ALL {
            match self.colors.get(&token) {
                Some(&rgb) => token.set_rgb(rgb),
                None => OVERRIDES[token as usize].store(INHERIT, Ordering::Relaxed),
            }
        }
    }

    /// Quake cfg values cannot contain embedded quotes. Stable keys, ASCII hex
    /// and a separator (no positional dependence or JSON escaping).
    pub(crate) fn encode_colors(&self) -> String {
        if self.colors.is_empty() { return "none".to_owned(); }
        self.colors.iter().map(|(token, rgb)| format!("{}:{:06x}", token.key(), pack(*rgb)))
            .collect::<Vec<_>>().join(",")
    }

    pub(crate) fn decode_colors(text: &str) -> Result<BTreeMap<Token, [u8; 3]>, String> {
        let mut colors = BTreeMap::new();
        if text.is_empty() || text.eq_ignore_ascii_case("none") { return Ok(colors); }
        if text.len() > 8192 { return Err("Palette value is too long".into()); }
        for entry in text.split(',') {
            let (key, hex) = entry.split_once(':').ok_or("Expected palette token:RRGGBB")?;
            let token = Token::ALL.iter().copied().find(|t| t.key() == key)
                .ok_or_else(|| format!("Unknown palette token: {key}"))?;
            if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err(format!("Invalid RGB for {key}"));
            }
            let value = u32::from_str_radix(hex, 16).map_err(|_| "Invalid palette RGB")?;
            if colors.insert(token, unpack(value)).is_some() { return Err(format!("Duplicate palette token: {key}")); }
        }
        Ok(colors)
    }
}

pub(crate) fn is_custom() -> bool {
    OVERRIDES.iter().any(|slot| slot.load(Ordering::Relaxed) != INHERIT)
}

/// Gameplay UI compatibility wrappers. All consumers now read the same token
/// store as the menus and Studio; existing call sites and alpha are unchanged.
pub(crate) mod hud {
    use super::Token;
    macro_rules! shades {
        ($($name:ident => $token:ident),* $(,)?) => { $(
            #[allow(non_snake_case)]
            #[inline]
            pub(crate) fn $name() -> [f32; 4] { Token::$token.hud() }
        )* };
    }
    shades! {
        TEXT => HudText,
        TEXT_DIM => HudTextDim,
        TEXT_FAINT => HudTextFaint,
        ACCENT => HudAccent,
        ROSE => HudRose,
        ROSE_LIGHT => HudRoseLight,
        RULE => HudRule,
        SLAB_TOP => HudSlabTop,
        SLAB_BOTTOM => HudSlabBottom,
        STRIP => HudStrip,
        SHADOW => HudShadow,
        TEAM_RED => HudTeamRed,
        TEAM_BLUE => HudTeamBlue,
        GOLD => HudGold,
        CONSOLE_CYAN => HudConsoleCyan,
        CONSOLE_MAGENTA => HudConsoleMagenta,
        CONSOLE_AMBER => HudConsoleAmber,
        CONSOLE_TEXT => HudConsoleText,
        CONSOLE_BRIGHT => HudConsoleBright,
        CONSOLE_DIM => HudConsoleDim,
        CONSOLE_FAINT => HudConsoleFaint,
        CONSOLE_BODY_TOP => HudConsoleBodyTop,
        CONSOLE_BODY_BOTTOM => HudConsoleBodyBottom,
        CONSOLE_CHIP => HudConsoleChip,
        CONSOLE_FIELD => HudConsoleField,
        CONSOLE_BAR => HudConsoleBar,
        CONSOLE_CARD => HudConsoleCard,
        CONSOLE_SUGGEST_CARD => HudConsoleSuggestCard,
        HUD_INK_TOP => HudHudInkTop,
        HUD_INK_BOTTOM => HudHudInkBottom,
        HUD_LABEL => HudHudLabel,
        HUD_VALUE => HudHudValue,
        PARCHMENT => HudParchment,
    }

    /// `color` with its alpha multiplied by `alpha`.
    pub(crate) fn fade(color: [f32; 4], alpha: f32) -> [f32; 4] {
        [color[0], color[1], color[2], color[3] * alpha]
    }
}

pub(crate) mod library;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mix_hits_both_ends() {
        assert_eq!(mix(CELADON, INK, 0.0), CELADON);
        assert_eq!(mix(CELADON, INK, 1.0), INK);
    }

    #[test]
    fn profile_override_encoding_is_stable_and_rejects_invalid_values() {
        let mut profile = Profile::preset(Scheme::Celadon);
        profile.colors.insert(Token::MenuAccent, [0, 16, 255]);
        profile.colors.insert(Token::HudConsoleCyan, [255, 0, 0]);
        let encoded = profile.encode_colors();
        assert_eq!(Profile::decode_colors(&encoded).unwrap(), profile.colors);
        assert!(Profile::decode_colors("MenuAccent:zzzzzz").is_err());
        assert!(Profile::decode_colors("MenuAccent:ffffff,MenuAccent:000000").is_err());
        assert!(Profile::decode_colors("Unknown:123456").is_err());
        assert!(Profile::decode_colors("none").unwrap().is_empty());
        let json = serde_json::to_string(&profile).unwrap();
        assert_eq!(serde_json::from_str::<Profile>(&json).unwrap(), profile);
    }

    #[test]
    fn rgba_normalises_bytes() {
        assert_eq!(rgba([255, 0, 51], 0.5), [1.0, 0.0, 0.2, 0.5]);
    }
}
