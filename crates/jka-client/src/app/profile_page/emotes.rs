//! Profile -> Emotes: options, backdrop, search, wheel categories and the
//! emote grid. Favorites, categories, variants and the backdrop persist in
//! the emote wheel profile exactly as before.
use super::{cycle, Action, Build, FieldId, Frame, ListId, PopupKind};
use crate::app::emote_wheel::Category;
use crate::app::App;
use crate::ui::kit::Tone;
use crate::ui::profile_page::Widget;
use crate::ui::settings_page::approx_width;

fn is_favorite(favorites: &[String], emote: &crate::emotes::Emote) -> bool {
    favorites.contains(&emote.id)
        || emote.catalog_aliases.iter().any(|id| favorites.contains(id))
        || emote.variants.iter().any(|v| favorites.contains(&v.id))
}

fn audio_note(status: &str) -> &'static str {
    match status {
        "available" => "",
        "missing_source" => "Missing audio",
        "unmapped" => "Audio unmapped",
        "silent_mix" => "Silent audio",
        "partial" => "Partial audio",
        "foley_only" => "Effects only",
        _ => "No audio",
    }
}

impl App {
    /// Emote sounds use the CGame SoundPresenter in game; the menu owns one
    /// with the same Steam Audio settings otherwise.
    pub(super) fn profile_emote_sound_tick(&mut self) {
        if self.game_session.is_some() || self.menu_emote_sound.is_some() {
            return;
        }
        match jka_assets::pk3::AssetSearchPath::open_game(&self.base, self.game.as_deref()) {
            Ok(assets) => {
                self.menu_emote_sound = Some(crate::cgame::sound_presenter::SoundPresenter::new(
                    assets,
                    self.audio.mix_khz,
                    self.audio.may_use_steam(),
                    self.audio.steam_audio_binaural,
                    self.audio.steam_audio_environmental,
                ));
            }
            Err(error) => self.console_status = format!("Emote audio: {error}"),
        }
    }

    /// Stop the local player's emote sounds (the only channel Profile owns).
    pub(super) fn profile_stop_emote_audio(&mut self) {
        if let Some(session) = self.game_session.as_mut() {
            let entity = session.presented_player_state.as_ref()
                .and_then(|state| state.field_i32("clientNum"))
                .and_then(|id| u16::try_from(id).ok());
            if let Some(audio) = session.sound_presenter.as_mut() {
                audio.stop_emote_sound(None, None);
                if let Some(entity) = entity {
                    audio.stop_emote_sound(Some(entity), None);
                }
            }
        }
    }

    fn profile_backdrop_current(&self) -> Option<String> {
        let maps = self.profile_background_maps.as_ref()?;
        self.emote_wheel.profile_background.clone().filter(|name| maps.contains(name))
            .or_else(|| maps.iter().find(|name| name.as_str() == "mp/ffa3").cloned())
            .or_else(|| maps.first().cloned())
    }

    /// Without a live world the isolated preview shows a level shot.
    pub(super) fn profile_backdrop_tick(&mut self) {
        if self.profile_background_maps.is_none() {
            self.profile_background_maps = Some(Vec::new());
            self.ui_catalog.request(&self.base, self.game.as_deref(),
                crate::app::ui_catalog::CatalogRequest::ProfileBackgroundMaps);
        }
        let Some(selected) = self.profile_backdrop_current() else { return };
        if self.emote_wheel.profile_background.as_ref() != Some(&selected) {
            self.emote_wheel.profile_background = Some(selected.clone());
            self.save_emote_favorites();
        }
        if self.profile_background_requested.as_ref() != Some(&selected) {
            self.profile_background_requested = Some(selected.clone());
            self.profile_background_available = false;
            self.render_command(crate::renderer::RenderCommand::SetAssetPreviewBackground(None));
            self.ui_catalog.request(&self.base, self.game.as_deref(),
                crate::app::ui_catalog::CatalogRequest::ProfileBackground { map_name: selected });
        }
    }

    pub(super) fn profile_emote_category_items(&self, id: &str, items: &mut Vec<(String, String, bool, Action)>) {
        let Ok(catalog) = crate::emotes::catalog(&self.base, self.game.as_deref()) else { return };
        let Some(emote) = catalog.iter().find(|e| e.id == id) else { return };
        let current = self.emote_wheel.category_for(emote);
        for category in &self.emote_wheel.categories {
            items.push((category.name.clone(), String::new(), category.id == current,
                Action::EmoteCategorySet(id.to_owned(), category.id.clone())));
        }
    }

    /// The emote now previewing, and its chosen variation.
    fn profile_active_emote(&self) -> Option<(crate::emotes::Emote, usize)> {
        let active = crate::emotes::active_preview().map(|a| a.emote.id)?;
        let catalog = crate::emotes::catalog(&self.base, self.game.as_deref()).ok()?;
        let emote = catalog.iter().find(|e| e.id == active || e.variants.iter().any(|v| v.id == active))?.clone();
        let variant = self.emote_wheel.variants.get(&emote.id).copied().filter(|i| *i < emote.variants.len())
            .unwrap_or_else(|| crate::emotes::default_variant_index(&emote));
        Some((emote, variant))
    }

    pub(super) fn profile_emote_variant_items(&self, items: &mut Vec<(String, String, bool, Action)>) {
        let Some((emote, variant)) = self.profile_active_emote() else { return };
        for (index, v) in emote.variants.iter().enumerate() {
            items.push((format!("Variation {}", index + 1), crate::emotes::audio_status_label(v).to_owned(),
                index == variant, Action::EmoteVariantSet(index)));
        }
    }

    pub(super) fn profile_emotes_page(&mut self, b: &mut Build, f: &Frame) {
        let s = f.s;
        let a = f.content;
        let bottom = f.card[1] + f.card[3] - 18.0 * s;
        let mut y = a[1];
        b.check([a[0], y, 180.0 * s, 30.0 * s], "Smooth emotes", self.video.emote_cubic, Action::EmoteCubic);
        b.check([a[0] + 186.0 * s, y, 130.0 * s, 30.0 * s], "Effects", self.video.emote_effects, Action::EmoteEffects);
        b.tip([a[0] + 186.0 * s, y, 130.0 * s, 30.0 * s], &["Particles, smoke, sparkles and lights", "Compiled from the emote's Niagara systems"]);
        let bw = 96.0 * s;
        b.button([a[0] + a[2] - 2.0 * bw - 8.0 * s, y, bw, 30.0 * s], "Stop", false, true, Action::EmoteStop);
        b.button([a[0] + a[2] - bw, y, bw, 30.0 * s], "Refresh", false, true, Action::EmoteRefresh);
        y += 42.0 * s;
        let search = self.profile_page.emote_search.clone();
        self.profile_field_widget(b, [a[0], y, a[2], 32.0 * s], FieldId::EmoteSearch, &search, "Search emotes");
        y += 42.0 * s;

        // Category filter chips, wrapped.
        let filter = self.profile_page.emote_filter.clone();
        if !filter.is_empty() && !self.emote_wheel.categories.iter().any(|c| c.id == filter) {
            self.profile_page.emote_filter.clear();
        }
        let favorites_only = self.profile_page.emote_favorites;
        let editing = self.profile_page.editing_categories;
        let mut chips: Vec<(String, bool, Action)> = vec![
            ("All".to_owned(), filter.is_empty() && !favorites_only, Action::EmoteFilter(String::new(), false)),
            ("Favorites".to_owned(), favorites_only, Action::EmoteFilter(String::new(), true)),
        ];
        for c in &self.emote_wheel.categories {
            chips.push((c.name.clone(), !favorites_only && filter == c.id, Action::EmoteFilter(c.id.clone(), false)));
        }
        chips.push((if editing { "Done editing".to_owned() } else { "Edit categories".to_owned() }, editing, Action::EditCategories));
        let mut x = a[0];
        let ch = 28.0 * s;
        for (label, selected, action) in chips {
            let w = approx_width(&label, 11.0, s) + 26.0 * s;
            if x + w > a[0] + a[2] && x > a[0] {
                x = a[0];
                y += ch + 6.0 * s;
            }
            b.chip([x, y, w, ch], &label, selected, action);
            x += w + 6.0 * s;
        }
        y += ch + 12.0 * s;

        if editing {
            self.profile_category_editor(b, f, y, bottom);
            return;
        }
        let catalog = match crate::emotes::catalog(&self.base, self.game.as_deref()) {
            Ok(catalog) => catalog,
            Err(message) => {
                b.text([a[0], y, a[2], 24.0 * s], message, 11.5, Tone::Dim);
                return;
            }
        };
        let query = search.trim().to_lowercase();
        let favorites = &self.emote_wheel.favorites;
        let rows: Vec<&crate::emotes::Emote> = catalog.iter().filter(|e| {
            (query.is_empty() || crate::emotes::display_title(e).to_lowercase().contains(&query) || e.id.to_lowercase().contains(&query))
                && (self.profile_page.emote_filter.is_empty() || self.emote_wheel.category_for(e) == self.profile_page.emote_filter)
                && (!favorites_only || is_favorite(favorites, e))
        }).collect();
        let info = if catalog.is_empty() {
            "No emote packages are installed.".to_owned()
        } else {
            format!("{} emotes \u{b7} {} starred for the emote wheel \u{b7} hold {}", rows.len(), favorites.len(),
                self.bindings.display_for_command("emote"))
        };
        b.text([a[0], y, a[2], 22.0 * s], info, 11.0, Tone::Dim);
        y += 28.0 * s;

        let active = crate::emotes::active_preview().map(|a| a.emote.id);
        if let Some((emote, variant)) = self.profile_active_emote() {
            let v = emote.variants.get(variant).unwrap_or(&emote);
            b.text([a[0], y, 150.0 * s, 30.0 * s], crate::emotes::display_title(&emote), 12.0, Tone::Text);
            if emote.variants.len() > 1 {
                let open = self.profile_popup_open(&PopupKind::EmoteVariant);
                let n = emote.variants.len() as i32;
                let prev = ((variant as i32 - 1).rem_euclid(n)) as usize;
                let next = ((variant as i32 + 1).rem_euclid(n)) as usize;
                b.select([a[0] + 156.0 * s, y, 220.0 * s, 30.0 * s], &format!("Variation {}", variant + 1), open, true,
                    PopupKind::EmoteVariant, Action::EmoteVariantSet(prev), Action::EmoteVariantSet(next));
            }
            if !v.presentation_detail.is_empty() {
                let nb = [a[0] + 390.0 * s, y, (a[2] - 390.0 * s).max(0.0), 30.0 * s];
                b.text(nb, "Some props/effects need conversion", 10.5, Tone::Warning);
                b.tip(nb, &["Not converted yet", &v.presentation_detail]);
            }
            y += 38.0 * s;
        }

        let gap = 8.0 * s;
        let cols = (((a[2] + gap) / (158.0 * s)).floor() as usize).max(1);
        let tw = (a[2] - (cols - 1) as f32 * gap) / cols as f32;
        let th = 112.0 * s;
        let grid_h = (bottom - y).max(th);
        let visible_rows = (((grid_h + gap) / (th + gap)).floor() as usize).max(1);
        let total_rows = rows.len().div_ceil(cols);
        let first = self.profile_page.emote_first.min(total_rows.saturating_sub(visible_rows));
        self.profile_page.emote_first = first;
        for (k, emote) in rows.iter().enumerate().skip(first * cols).take(visible_rows * cols) {
            let r = (k / cols - first) as f32;
            let c = (k % cols) as f32;
            let tb = [a[0] + c * (tw + gap), y + r * (th + gap), tw, th];
            let variant = self.emote_wheel.variants.get(&emote.id).copied()
                .unwrap_or_else(|| crate::emotes::default_variant_index(emote));
            let v = emote.variants.get(variant).unwrap_or(emote);
            // The number is the permanent taunt wire ID, as /djk_emote takes it.
            let wire = crate::emotes::network::wire_id(v);
            let id_label = wire.map_or_else(|| "LOCAL".to_owned(), |id| format!("#{id}"));
            let command = wire.map_or_else(|| format!("djk_emote {}", v.id), |id| format!("djk_emote {id}"));
            let selected = active.as_deref() == Some(&emote.id) || emote.variants.iter().any(|v| active.as_deref() == Some(&v.id));
            let mut lines = vec![(id_label, Tone::Faint)];
            let note = audio_note(&v.audio_status);
            if !note.is_empty() {
                lines.push((note.to_owned(), Tone::Warning));
            }
            let hit = b.act(Action::EmotePlay(emote.id.clone()));
            b.add(Widget::Card2 { b: tb, title: crate::emotes::display_title(emote).to_owned(), lines, selected, hit });
            b.tip(tb, &[&v.id, &format!("Variation: {}", v.variant_name), &command]);
            let star = [tb[0] + tb[2] - 30.0 * s, tb[1] + 4.0 * s, 26.0 * s, 26.0 * s];
            let hit = b.act(Action::EmoteStar(emote.id.clone()));
            b.add(Widget::Star { b: star, on: is_favorite(favorites, emote), hit });
            let category = self.emote_wheel.category_for(emote);
            let name = self.emote_wheel.categories.iter().find(|c| c.id == category).map(|c| c.name.clone()).unwrap_or_default();
            let open = self.profile_popup_open(&PopupKind::EmoteCategory(emote.id.clone()));
            b.select([tb[0] + 6.0 * s, tb[1] + th - 32.0 * s, tw - 12.0 * s, 26.0 * s], &name, open, true,
                PopupKind::EmoteCategory(emote.id.clone()),
                Action::EmoteCategoryStep(emote.id.clone(), -1), Action::EmoteCategoryStep(emote.id.clone(), 1));
        }
        let grid = [a[0], y, a[2] + 14.0 * s, grid_h];
        b.list(grid, ListId::Emotes);
        b.add(Widget::Scroll { b: grid, first, total: total_rows, visible: visible_rows });
    }

    fn profile_category_editor(&mut self, b: &mut Build, f: &Frame, mut y: f32, bottom: f32) {
        let s = f.s;
        let a = f.content;
        b.text([a[0], y, a[2], 22.0 * s],
            "Hold the wheel key and click a category. Click an emote to play; right-click goes back.", 11.0, Tone::Dim);
        y += 30.0 * s;
        let row = 38.0 * s;
        let list_h = (bottom - y - 48.0 * s).max(row);
        let visible = ((list_h / row).floor() as usize).max(1);
        let count = self.emote_wheel.categories.len();
        let first = self.profile_page.category_first.min(count.saturating_sub(visible));
        self.profile_page.category_first = first;
        let can_remove = count > 1;
        let categories: Vec<(usize, String, String)> = self.emote_wheel.categories.iter().enumerate()
            .map(|(k, c)| (k, c.id.clone(), c.name.clone())).collect();
        for (k, id, name) in categories.into_iter().skip(first).take(visible) {
            let ry = y + (k - first) as f32 * row;
            self.profile_field_widget(b, [a[0], ry, a[2] - 48.0 * s, 32.0 * s], FieldId::Category(k), &name, "Category");
            b.button([a[0] + a[2] - 40.0 * s, ry, 40.0 * s, 32.0 * s], "\u{d7}", false, can_remove, Action::CategoryRemove(id));
        }
        let list = [a[0], y, a[2] + 14.0 * s, visible as f32 * row];
        b.list(list, ListId::Categories);
        b.add(Widget::Scroll { b: list, first, total: count, visible });
        let by = y + visible.min(count) as f32 * row + 8.0 * s;
        b.button([a[0], by, 180.0 * s, 32.0 * s], "+ Add category", false, count < 32, Action::CategoryAdd);
    }

    pub(super) fn profile_emote_action(&mut self, action: Action) {
        match action {
            Action::EmoteCubic => {
                let on = !self.video.emote_cubic;
                let _ = self.profile_set_cvar("cg_emoteCubic", if on { "1" } else { "0" });
            }
            Action::EmoteEffects => {
                let on = !self.video.emote_effects;
                let _ = self.profile_set_cvar("cg_emoteEffects", if on { "1" } else { "0" });
            }
            Action::EmoteStop => {
                crate::emotes::stop();
                self.profile_stop_emote_audio();
                self.profile_preview_key = None;
            }
            Action::EmoteRefresh => {
                crate::emotes::stop();
                crate::emotes::refresh_catalog();
            }
            Action::EmoteFilter(category, favorites) => {
                self.profile_page.emote_filter = category;
                self.profile_page.emote_favorites = favorites;
                self.profile_page.editing_categories = false;
                self.profile_page.emote_first = 0;
            }
            Action::EditCategories => self.profile_page.editing_categories = !self.profile_page.editing_categories,
            Action::CategoryRemove(id) => {
                if self.emote_wheel.categories.len() > 1 {
                    // The emotes keep their favorites; they fall back to automatic categories.
                    self.emote_wheel.categories.retain(|c| c.id != id);
                    self.emote_wheel.assignments.retain(|_, c| *c != id);
                    self.save_emote_favorites();
                }
            }
            Action::CategoryAdd => {
                if self.emote_wheel.categories.len() < 32 {
                    let mut n = 1;
                    while self.emote_wheel.categories.iter().any(|c| c.id == format!("category-{n}")) {
                        n += 1;
                    }
                    self.emote_wheel.categories.push(Category { id: format!("category-{n}"), name: format!("Category {n}") });
                    self.save_emote_favorites();
                }
            }
            Action::EmotePlay(id) => {
                let Ok(catalog) = crate::emotes::catalog(&self.base, self.game.as_deref()) else { return };
                let Some(emote) = catalog.iter().find(|e| e.id == id) else { return };
                let variant = self.emote_wheel.variants.get(&emote.id).copied()
                    .unwrap_or_else(|| crate::emotes::default_variant_index(emote));
                let v = emote.variants.get(variant).unwrap_or(emote).clone();
                crate::emotes::play(v);
                self.profile_preview_key = None;
                self.profile_stop_emote_audio();
            }
            Action::EmoteStar(id) => {
                let Ok(catalog) = crate::emotes::catalog(&self.base, self.game.as_deref()) else { return };
                let Some(emote) = catalog.iter().find(|e| e.id == id) else { return };
                let on = is_favorite(&self.emote_wheel.favorites, emote);
                self.emote_wheel.favorites.retain(|f| {
                    f != &emote.id && !emote.catalog_aliases.contains(f) && !emote.variants.iter().any(|v| &v.id == f)
                });
                if !on {
                    self.emote_wheel.favorites.push(emote.id.clone());
                }
                self.save_emote_favorites();
            }
            Action::EmoteCategoryStep(id, step) => {
                let Ok(catalog) = crate::emotes::catalog(&self.base, self.game.as_deref()) else { return };
                let Some(emote) = catalog.iter().find(|e| e.id == id) else { return };
                let current = self.emote_wheel.category_for(emote);
                let ids: Vec<&str> = self.emote_wheel.categories.iter().map(|c| c.id.as_str()).collect();
                if let Some(next) = cycle(&ids, &current, step).map(str::to_owned) {
                    self.profile_emote_action(Action::EmoteCategorySet(id, next));
                }
            }
            Action::EmoteCategorySet(id, category) => {
                self.emote_wheel.assignments.insert(id, category);
                self.save_emote_favorites();
            }
            Action::EmoteVariantSet(index) => {
                let Some((emote, variant)) = self.profile_active_emote() else { return };
                if index != variant && index < emote.variants.len() {
                    self.emote_wheel.variants.insert(emote.id.clone(), index);
                    self.save_emote_favorites();
                    crate::emotes::play(emote.variants[index].clone());
                    self.profile_preview_key = None;
                }
            }
            _ => {}
        }
    }
}
