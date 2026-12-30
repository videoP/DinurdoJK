//! Build-time extraction of Settings controls. Source labels remain the single
//! authority; search never requires maintaining a second manual settings list.
use std::{collections::HashSet, fs, path::Path};

const SOURCES: &[(&str, usize, &str)] = &[
    ("src/app/settings_page/game.rs", 0, "None"),
    ("src/app/settings_page/movement.rs", 1, "None"),
    ("src/app/settings_page/camera.rs", 2, "None"),
    ("src/app/settings_page/network.rs", 5, "None"),
    ("src/app/settings_page/mod_tab.rs", 10, "None"),
    ("src/app/settings_page/video_display.rs", 3, "Display"),
    ("src/app/settings_page/video_geometry.rs", 3, "Geometry"),
    ("src/app/settings_page/video_lighting.rs", 3, "Lighting"),
    ("src/app/settings_page/video_materials.rs", 3, "Materials"),
    ("src/app/settings_page/video_effects.rs", 3, "Effects"),
    ("src/app/settings_page/video_post.rs", 3, "PostProcessing"),
    ("src/app/settings_page/video_color.rs", 3, "Color"),
    ("src/app/settings_page/video_debug.rs", 3, "DebugTools"),
    ("src/app/settings_page/video_physics.rs", 3, "Physics"),
    ("src/app/settings_page/video_sky.rs", 3, "Sun"),
    ("src/app/settings_page/video_relighting.rs", 3, "Sun"),
    ("src/app/settings_page/video_relighting.rs", 3, "Lighting"),
    ("src/app/settings_page/video_looks.rs", 3, "EnvironmentLooks"),
    ("src/app/settings_page/video_environment_quality.rs", 3, "EnvironmentQuality"),
    ("src/app/settings_page/video_conditions.rs", 3, "Weather"),
    ("src/app/settings_page/video_weather.rs", 3, "Weather"),
    ("src/app/settings_page/video_surface.rs", 3, "Surface"),
    ("src/app/settings_page/video_ocean.rs", 3, "Water"),
    ("src/app/settings_page/video_river.rs", 3, "River"),
    ("src/app/settings_page/video_lava.rs", 3, "Surface"),
    ("src/app/settings_page/video_glass.rs", 3, "Glass"),
    ("src/app/settings_page/video_optimizations.rs", 3, "Optimizations"),
    ("src/app/settings_page/audio.rs", 4, "None"),
    ("src/app/settings_page/interface.rs", 6, "None"),
    ("src/app/settings_page/streamer.rs", 8, "None"),
];
// Every item here is a setting-row constructor, not the UI's text display.
/// Native Setup page rows (`app::settings_page::Rows`): `rows.kind(id,
/// "label", "help", "cvar", ...)`. The label is the second argument and the
/// cvar (when literal) the fourth, which becomes the search alias.
const NATIVE_FUNCTIONS: &[&str] = &["rows.switch", "rows.choice", "rows.dropdown", "rows.slider", "rows.status", "rows.text", "rows.color"];
/// `rows.cvar_kind("label", "help", "cvar", ...)`: the row writes its cvar.
const NATIVE_CVAR_FUNCTIONS: &[&str] = &["rows.cvar_switch", "rows.cvar_choice", "rows.cvar_dropdown", "rows.cvar_slider"];
const FUNCTIONS: &[&str] = &[
    "theme::row", "theme::row_with_note", "segmented_row", "quality_row",
    "quality_table_row", "optional_quality_table_row", "mode_row", "color_row",
    "ocean_slider", "ocean_slider_d", "ocean_slider_dd", "ocean_slider_metres_d",
    "linked_ocean_slider", "audio_slider!", "camera_number!", "sky!", "baked!", "cloud!", "tuning!", "bw!", "lake!", "wave!", "linked!", "optic!", "river!",
    "self.egui_physics_toggle", "self.egui_physics_slider", "self.egui_physics_number",
    "self.egui_toggle_row", "self.egui_style_toggle", "self.egui_environment_toggle", "self.audio_choice_row",
    "self.cvar_choice_row", "self.cvar_switch_row", "self.baked_slider",
    "sky_slider", "locked_slider", "slider", "slider_with", "choice",
];

/// Assign a search result to the subsection that actually renders the
/// control. Match ranges in the source rather than maintaining a second
/// table of individual cvars and labels. The markers are existing sections
/// and function names: they fail visibly if a page is reorganized.
fn subsection_for(path: &str, source: &str, pos: usize) -> &'static str {
    if path.ends_with("settings_page/game.rs") {
        if pos < source.find("fn gameplay_rows(").unwrap() { "Some(SetupSection::GameSystem)" }
        else if pos < source.find("fn visibility_rows(").unwrap() { "Some(SetupSection::GameGameplay)" }
        else if pos < source.find("fn spectating_rows(").unwrap() { "Some(SetupSection::GamePlayerVisibility)" }
        else { "Some(SetupSection::GamePresentation)" }
    } else if path.ends_with("settings_page/audio.rs") {
        if pos < source.find("fn positional_rows(").unwrap() { "Some(SetupSection::AudioGeneral)" }
        else { "Some(SetupSection::AudioPositional)" }
    } else if path.ends_with("settings_page/interface.rs") {
        if pos < source.find("fn palette_rows(").unwrap() { "Some(SetupSection::InterfaceHud)" }
        else if pos < source.find("fn movement_hud_rows(").unwrap() { "Some(SetupSection::InterfacePalette)" }
        else if pos < source.find("fn overlay_rows(").unwrap() { "Some(SetupSection::InterfaceMovement)" }
        else if pos < source.find("fn chat_rows(").unwrap() { "Some(SetupSection::InterfaceOverlays)" }
        else { "Some(SetupSection::InterfaceChat)" }
    } else { "None" }
}

fn literal(s: &str) -> Option<&str> {
    let trimmed = s.trim();
    if !trimmed.starts_with('"') { return None; }
    let mut escaped = false;
    for (index, &byte) in trimmed.as_bytes().iter().enumerate().skip(1) {
        if escaped { escaped = false; }
        else if byte == b'\\' { escaped = true; }
        else if byte == b'"' {
            return (index == trimmed.len() - 1).then_some(trimmed);
        }
    }
    None
}

/// Split only the leading arguments of a Rust call; skip nested expressions and
/// whitespace inside string literals. No third-party parser/build dependency.
fn leading_args(s: &str, needed: usize) -> Vec<String> {
    let bytes = s.as_bytes();
    let mut out = Vec::new();
    let mut start = 0;
    let (mut paren, mut square, mut curly) = (0i32, 0i32, 0i32);
    let (mut in_string, mut escape) = (false, false);
    for (i, &b) in bytes.iter().enumerate() {
        if in_string {
            if escape { escape = false; }
            else if b == b'\\' { escape = true; }
            else if b == b'"' { in_string = false; }
            continue;
        }
        match b {
            b'"' => in_string = true,
            b'(' => paren += 1,
            b')' if paren == 0 && square == 0 && curly == 0 => break,
            b')' => paren -= 1,
            b'[' => square += 1,
            b']' => square -= 1,
            b'{' => curly += 1,
            b'}' => curly -= 1,
            b',' if paren == 0 && square == 0 && curly == 0 => {
                out.push(s[start..i].trim().to_owned());
                if out.len() == needed { break; }
                start = i + 1;
            }
            _ => {}
        }
    }
    out
}

pub fn generate(manifest: &Path, out: &Path) -> std::io::Result<()> {
    let mut rows = Vec::new();
    let mut seen = HashSet::new();
    for (source, &(path, tab, section)) in SOURCES.iter().enumerate() {
        println!("cargo:rerun-if-changed={path}");
        let text = fs::read_to_string(manifest.join(path))?;
        // Shared impl files contain multiple pages. Bound each extraction to
        // the actual page to avoid misleading category/search destinations.
        let text: &str = if path.ends_with("egui_settings/native_environment.rs") {
            let clouds = text.find("fn egui_native_clouds(").unwrap();
            let moon = text.find("fn egui_native_moon(").unwrap();
            let weather = text.find("fn egui_native_weather(").unwrap();
            match section {
                "Clouds" => &text[clouds..moon],
                "Sun" => &text[moon..weather],
                "Weather" => &text[weather..],
                _ => "",
            }
        } else if path.ends_with("egui_settings/water.rs") {
            let surface = text.find("fn egui_surface(").unwrap();
            let water = text.find("fn egui_water(").unwrap();
            if section == "Surface" { &text[surface..water] } else { &text[water..] }
        } else if path.ends_with("egui_settings/image.rs") {
            let visibility = text.find("fn egui_visibility(").unwrap();
            if section == "Display" { &text[..visibility] } else { &text[visibility..] }
        } else if path.ends_with("settings_page/video_relighting.rs") {
            let lighting = text.find("fn world_lighting_rows(").unwrap();
            if section == "Sun" { &text[..lighting] } else { &text[lighting..] }
        } else if path.ends_with("egui_settings/debug.rs") {
            let baked = text.find("fn egui_baked_ao(").unwrap();
            if section == "DebugTools" { &text[..baked] } else { &text[baked..] }
        } else { &text };
        // Where a row is built, and the function building it: a match hidden
        // by the current settings opens at its nearest visible neighbour.
        let place = |at: usize| {
            let group = text[..at].rfind(" fn ").unwrap_or(0);
            format!("order: {}, group: {}", source * 1_000_000 + at, source * 1_000_000 + group)
        };
        for &function in FUNCTIONS {
            let needle = format!("{function}(");
            for (start, _) in text.match_indices(&needle) {
                // Avoid matching a suffix of another method's name.
                if start > 0 && (text.as_bytes()[start - 1].is_ascii_alphanumeric()
                    || text.as_bytes()[start - 1] == b'_') { continue; }
                let args = leading_args(&text[start + needle.len()..], 4);
                if args.len() < 3 { continue; }
                let label_index = if function.ends_with('!') { 0 } else { 1 };
                if label_index == 1 && args[0] != "ui" { continue; }
                let Some(label) = literal(&args[label_index]) else { continue; };
                let hint = literal(&args[label_index + 1]).unwrap_or("\"\"");
                let alias = if matches!(function, "self.cvar_choice_row" | "self.cvar_switch_row") {
                    args.get(3).and_then(|s| literal(s)).unwrap_or("\"\"")
                } else { "\"\"" };
                if seen.insert((tab, section, label.to_owned())) {
                    let section = if section == "None" { "None".to_owned() }
                                  else { format!("Some(VideoSection::{section})") };
                    let subsection = subsection_for(path, text, start);
                    let place = place(start);
                    rows.push(format!("    SearchItem {{ tab: {tab}, section: {section}, subsection: {subsection}, label: {label}, hint: {hint}, alias: {alias}, {place} }},\n"));
                }
            }
        }
        for (&function, first) in NATIVE_FUNCTIONS.iter().map(|f| (f, 1)).chain(NATIVE_CVAR_FUNCTIONS.iter().map(|f| (f, 0))) {
            let needle = format!("{function}(");
            for (start, _) in text.match_indices(&needle) {
                if start > 0 && (text.as_bytes()[start - 1].is_ascii_alphanumeric()
                    || text.as_bytes()[start - 1] == b'_') { continue; }
                let args = leading_args(&text[start + needle.len()..], 4);
                if args.len() < 3 { continue; }
                let Some(label) = literal(&args[first]) else { continue; };
                let hint = literal(&args[first + 1]).unwrap_or("\"\"");
                let alias = args.get(first + 2).and_then(|s| literal(s)).unwrap_or("\"\"");
                if seen.insert((tab, section, label.to_owned())) {
                    let section = if section == "None" { "None".to_owned() }
                                  else { format!("Some(VideoSection::{section})") };
                    let subsection = subsection_for(path, text, start);
                    let place = place(start);
                    rows.push(format!("    SearchItem {{ tab: {tab}, section: {section}, subsection: {subsection}, label: {label}, hint: {hint}, alias: {alias}, {place} }},
"));
                }
            }
        }
        // Some pages draw rows from inline (label, tooltip, field, ...) tables
        // instead of invoking the row helper once per literal. Those entries
        // are just as searchable and jump to the same runtime theme::row.
        for (pos, _) in text.match_indices("for (label, tip,") {
            let rest = &text[pos..];
            let Some(table_start) = rest.find(" in [") else { continue };
            let rest = &rest[table_start + " in [".len()..];
            let Some(table_end) = rest.find("] {") else { continue };
            let table = &rest[..table_end];
            for (start, _) in table.match_indices("(\"") {
                let args = leading_args(&table[start + 1..], 3);
                if args.len() < 3 { continue; }
                let (Some(label), Some(hint)) = (literal(&args[0]), literal(&args[1])) else { continue; };
                if seen.insert((tab, section, label.to_owned())) {
                    let section = if section == "None" { "None".to_owned() }
                                  else { format!("Some(VideoSection::{section})") };
                    let at = pos + table_start + " in [".len() + start;
                    let subsection = subsection_for(path, text, at);
                    let place = place(at);
                    rows.push(format!("    SearchItem {{ tab: {tab}, section: {section}, subsection: {subsection}, label: {label}, hint: {hint}, alias: \"\", {place} }},\n"));
                }
            }
        }
    }
    let mut output = String::from("// Generated at build-time from settings row labels. Do not edit.\nconst SEARCH_ITEMS: &[SearchItem] = &[\n");
    for row in rows { output.push_str(&row); }
    output.push_str("];\n");
    fs::write(out, output)
}
