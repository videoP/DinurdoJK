//! Global, read-only Settings search. Results route to the existing controls;
//! changing a setting still goes through its original page and setter.
use super::*;

#[derive(Clone, Copy)]
struct SearchItem {
    tab: usize,
    section: Option<VideoSection>,
    subsection: Option<SetupSection>,
    label: &'static str,
    hint: &'static str,
    alias: &'static str,
}

include!(concat!(env!("OUT_DIR"), "/settings_search_index.rs"));

fn query_id() -> egui::Id { egui::Id::new("jka_settings_search_text") }

pub(in crate::app) fn clear_query(ctx: &egui::Context) {
    ctx.data_mut(|data| data.remove::<String>(query_id()));
}

pub(in crate::app) fn current_query(ctx: &egui::Context) -> String {
    ctx.data(|data| data.get_temp::<String>(query_id()).unwrap_or_default())
}

fn category(item: SearchItem) -> &'static str {
    if let Some(section) = item.section {
        match section {
            VideoSection::Display => "Display & graphics",
            VideoSection::Geometry => "Geometry",
            VideoSection::Lighting => "Lighting",
            VideoSection::Relighting => "Relighting",
            VideoSection::EnvironmentLooks => "Looks & profiles",
            VideoSection::AdvancedEnvironment => "Advanced environment",
            VideoSection::Materials => "Material rendering",
            VideoSection::Effects => "Effects",
            VideoSection::PostProcessing => "Post processing",
            VideoSection::Color => "Color & HDR",
            VideoSection::DebugTools => "Debug & tools",
            VideoSection::Physics => "Physics",
            VideoSection::Sun => "Sky",
            VideoSection::BlueWater | VideoSection::Water => "Ocean",
            VideoSection::River => "River",
            VideoSection::Lava => "Lava",
            VideoSection::Slime => "Slime",
            VideoSection::Clouds => "Clouds",
            VideoSection::Weather => "Weather",
            VideoSection::Surface => "Surface interaction",
            VideoSection::Glass => "Glass",
            VideoSection::Optimizations => "Optimizations",
        }
    } else if let Some(section) = item.subsection {
        section.label()
    } else {
        match item.tab {
            SETUP_TAB_GAME => "Game",
            SETUP_TAB_MOVEMENT => "Movement",
            SETUP_TAB_CAMERA => "Camera",
            SETUP_TAB_AUDIO => "Audio",
            SETUP_TAB_NETWORK => "Network",
            SETUP_TAB_INTERFACE => "Interface",
            SETUP_TAB_EXTENSIONS => "Extensions",
            SETUP_TAB_STREAMER => "Streamer mode",
            SETUP_TAB_PK3 => "Package Manager",
            SETUP_TAB_MOD => "JAPRO",
            _ => "Video",
        }
    }
}

fn path(item: SearchItem) -> String {
    if item.tab == SETUP_TAB_VIDEO {
        format!("VIDEO  /  {}", category(item))
    } else if item.subsection.is_some() {
        let tab = match item.tab {
            SETUP_TAB_GAME => "GAME",
            SETUP_TAB_AUDIO => "AUDIO",
            SETUP_TAB_INTERFACE => "INTERFACE",
            _ => "SETUP",
        };
        format!("{}  /  {}", tab, category(item))
    } else {
        category(item).to_ascii_uppercase()
    }
}

fn score(item: SearchItem, tokens: &[String], joined: &str) -> Option<i32> {
    let label = item.label.to_ascii_lowercase();
    let hint = item.hint.to_ascii_lowercase();
    let alias = item.alias.to_ascii_lowercase();
    let location = path(item).to_ascii_lowercase();
    if !tokens.iter().all(|token| label.contains(token) || hint.contains(token) || alias.contains(token) || location.contains(token)) {
        return None;
    }
    let mut score = 0;
    if label == joined { score += 1000; }
    else if label.starts_with(joined) { score += 650; }
    else if label.contains(joined) { score += 400; }
    for token in tokens {
        if label.split(|c: char| !c.is_alphanumeric()).any(|word| word == token) { score += 80; }
        else if label.contains(token) { score += 45; }
        else if alias.contains(token) { score += 35; }
        else if hint.contains(token) { score += 12; }
        else { score += 3; }
    }
    Some(score)
}

/// Always visible while Setup is open. On the Video tab this lives inside the
/// existing pinned preset toolbar; elsewhere it is pinned above each page.
pub(in crate::app) fn search_bar(ui: &mut egui::Ui) -> bool {
    let mut query = current_query(ui.ctx());
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new("SEARCH SETTINGS").size(11.5).color(theme::TEXT_DIM()));
        let width = (ui.available_width() - 58.0).max(100.0);
        let response = ui.add_sized(
            [width, 27.0],
            egui::TextEdit::singleline(&mut query)
                .id_salt("jka_settings_search_field")
                .hint_text("Name, feature, or cvar (e.g. r_fragmentShaderMode)"),
        );
        if ui.input(|input| input.modifiers.ctrl && input.key_pressed(egui::Key::F)) {
            response.request_focus();
        }
        if ui.small_button("CLEAR").clicked() {
            query.clear();
            ui.memory_mut(|memory| memory.surrender_focus(response.id));
        }
        if response.has_focus() && ui.input(|input| input.key_pressed(egui::Key::Escape)) {
            query.clear();
            ui.memory_mut(|memory| memory.surrender_focus(response.id));
        }
    });
    let active = !query.trim().is_empty();
    ui.ctx().data_mut(|data| data.insert_temp(query_id(), query));
    active
}

/// One ranked Settings search match, for the native Setup page.
pub(in crate::app) struct SearchHit {
    pub label: &'static str,
    pub hint: &'static str,
    pub alias: &'static str,
    pub path: String,
    pub preview: String,
}

impl App {
    /// Matches for `query`, best first, plus how many were hidden because
    /// they cannot be opened from the current context.
    fn ranked_settings_search(&self, query: &str) -> (Vec<(i32, SearchItem)>, usize) {
        let joined = query.trim().to_ascii_lowercase();
        let tokens: Vec<String> = joined.split_whitespace().map(str::to_owned).collect();
        if tokens.is_empty() { return (Vec::new(), 0); }
        let mut results: Vec<(i32, SearchItem)> = SEARCH_ITEMS.iter().copied()
            .filter_map(|item| score(item, &tokens, &joined).map(|score| (score, item)))
            .filter(|(_, item)| item.tab != SETUP_TAB_MOD || self.ui_mod() == Some(crate::net::mod_support::ServerMod::Japro))
            .collect();
        // Inside Render Studio the search runs in the Studio graphics window,
        // which shows graphics pages only: other matches can't be opened there.
        let hidden = if self.render_studio.graphics_gameplay.is_some() {
            let before = results.len();
            results.retain(|(_, item)| item.tab == SETUP_TAB_VIDEO);
            before - results.len()
        } else { 0 };
        results.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.label.cmp(b.1.label)));
        (results, hidden)
    }

    pub(in crate::app) fn settings_search_hits(&self, query: &str) -> Vec<SearchHit> {
        self.ranked_settings_search(query).0.into_iter().map(|(_, item)| SearchHit {
            label: item.label,
            hint: item.hint,
            alias: item.alias,
            path: path(item),
            preview: item.hint.split('.').next().unwrap_or("").trim().chars().take(90).collect(),
        }).collect()
    }

    /// Go to match `index` for `query`; returns its label.
    pub(in crate::app) fn open_settings_search_hit(&mut self, query: &str, index: usize) -> Option<&'static str> {
        let (results, _) = self.ranked_settings_search(query);
        let &(_, item) = results.get(index)?;
        self.open_search_item(item);
        Some(item.label)
    }

    fn open_search_item(&mut self, item: SearchItem) {
        self.setup_selected = item.tab;
        if let Some(section) = item.section { self.video_section = section; }
        if let Some(section) = item.subsection { select_setup_section(&self.egui_ctx, section); }
        clear_query(&self.egui_ctx);
        theme::jump_to_setting(&self.egui_ctx, item.label);
        self.egui_repaint_requested = true;
        self.publish_ui();
    }

    /// Search is a temporary all-pages view, not a replacement settings editor.
    pub(in crate::app) fn egui_settings_search_results(&mut self, ui: &mut egui::Ui) {
        let query = current_query(ui.ctx());
        if query.trim().is_empty() { return; }
        let (results, hidden) = self.ranked_settings_search(&query);
        theme::page_title(ui, "SEARCH RESULTS", &format!("{} matching settings across Setup", results.len()));
        if hidden > 0 {
            theme::hint(ui, &format!("{hidden} gameplay / interface setting(s) also match. They live in Setup, outside \
                Render Studio. The Studio camera (third person, FOV) is set on camera keys and Director shots."), theme::WARNING());
        }
        let mut chosen = None;
        egui::ScrollArea::vertical()
            .id_salt("jka_settings_search_results")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if results.is_empty() {
                    ui.add_space(12.0);
                    ui.label(egui::RichText::new("No matching settings. Try a shorter name or a cvar.").color(theme::TEXT_DIM()));
                }
                for &(_, item) in results.iter().take(150) {
                    let description = item.hint.split('.').next().unwrap_or("").trim();
                    let preview = description.chars().take(115).collect::<String>();
                    let preview = if item.alias.is_empty() { preview } else { format!("{}  ({})", preview, item.alias) };
                    let response = ui.add_sized(
                        [ui.available_width(), 54.0],
                        egui::Button::new(format!("{}\n{}  ·  {}", item.label, path(item), preview))
                            .fill(theme::CONTROL()),
                    );
                    if response.clicked() { chosen = Some(item); }
                    ui.add_space(2.0);
                }
                if results.len() > 150 {
                    ui.label(egui::RichText::new("Showing the first 150 matches. Type more to narrow the search.").color(theme::TEXT_FAINT()));
                }
            });
        if let Some(item) = chosen {
            self.open_search_item(item);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names_and_cvars_are_searchable() {
        let items = SEARCH_ITEMS;
        assert!(items.len() > 100, "index should cover the actual Settings pages");
        assert!(items.iter().any(|item| item.label == "Anti-aliasing"));
        assert!(items.iter().any(|item| item.label == "Player movement rate"));
        assert!(items.iter().any(|item| item.label == "Dynamic crosshair"
            && item.subsection == Some(SetupSection::InterfaceHud)));
        assert!(items.iter().any(|item| item.label == "HL2-style console"
            && item.subsection == Some(SetupSection::InterfaceChat)));
        assert!(items.iter().any(|item| item.label == "Effects / game"
            && item.subsection == Some(SetupSection::AudioGeneral)));
        for label in ["BSP", "EAL", "Echofield Effects", "Acoustic Engine"] {
            assert!(items.iter().any(|item| item.label == label
                && item.subsection == Some(SetupSection::AudioPositional)));
        }
        assert!(items.iter().any(|item| item.label == "Steam binaural HRTF"
            && item.subsection == Some(SetupSection::AudioPositional)));
        for label in ["Hide duelers", "Translucent duelers", "Duel glow shell", "Hide non-duelers while dueling", "Disable breathing effects", "Hide cosmetics"] {
            assert!(items.iter().any(|item| item.label == label
                && item.tab == SETUP_TAB_GAME && item.subsection == Some(SetupSection::GamePlayerVisibility)));
            assert!(!items.iter().any(|item| item.label == label && item.tab == SETUP_TAB_MOD));
        }
        assert!(items.iter().any(|item| item.label == "Follow the fastest player"
            && item.subsection == Some(SetupSection::GamePresentation)));
        for label in ["Blood effects", "Dismemberment", "Sever style", "Legacy burn marks"] {
            let matches: Vec<_> = items.iter().filter(|item| item.label == label).collect();
            assert_eq!(matches.len(), 1, "{label} should have a single search destination");
            assert_eq!(matches[0].tab, SETUP_TAB_VIDEO);
            assert!(matches[0].section == Some(VideoSection::Effects));
        }
        for label in ["Detached limb budget", "Detached limb lifetime"] {
            assert!(items.iter().any(|item| item.label == label
                && item.section == Some(VideoSection::Physics)));
        }
        for label in ["Score numbers", "Screen shake"] {
            assert!(items.iter().any(|item| item.label == label
                && item.subsection == Some(SetupSection::GameGameplay)));
        }
        assert!(items.iter().any(|item| item.label == "Hide racers in FFA" && item.tab == SETUP_TAB_MOD));
        assert!(items.iter().any(|item| item.label == "Simulate projectiles"
            && item.subsection == Some(SetupSection::GameGameplay)));
        assert!(items.iter().any(|item| {
            item.alias == "r_fragmentShaderMode" && score(*item, &["r_fragmentshadermode".to_owned()], "r_fragmentshadermode").is_some()
        }));
    }
}
