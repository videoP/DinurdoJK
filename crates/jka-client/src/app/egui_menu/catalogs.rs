//! Catalogs.
use crate::app::egui_menu::{frontend, theme, ui_catalog, App, CatalogPayload, PathBuf};

impl App {
    pub(in crate::app) fn ensure_jk2_console_map_catalog(&mut self, version: u8) {
        if self.jk2_console_maps.contains_key(&version) { return; }
        self.jk2_console_maps.insert(version, Vec::new());
        // Same retail asset check as Solo Game and jk2_devmap launch.
        if jka_assets::pk3::missing_jk2_stock_archive(&self.base, &self.fs_roots, version).is_some() {
            return;
        }
        // Resolve the requested mod in the same namespace as launch_jk2_local_map.
        let mut roots = self.fs_roots.clone();
        roots.active_jk2 = Some(version);
        roots.jk2_pure = None;
        let game = match jka_assets::pk3::resolve_fs_game_directory_for_roots(
            &self.base, self.network.fs_game.as_bytes(), &roots,
        ) {
            Ok(game) => game,
            Err(error) => {
                eprintln!("Could not resolve JK2 map catalog game: {error}");
                return;
            }
        };
        self.ui_catalog.request_as(
            &self.base, game.as_deref(), Some(version),
            ui_catalog::CatalogRequest::SoloMaps { jk2: Some(version), console: true },
        );
    }

    pub(in crate::app) fn ensure_console_file_catalog(&mut self) {
        if self.console_file_catalog_loaded { return; }
        self.console_file_catalog_loaded = true;
        self.ui_catalog.pending.console_files = true;
        self.ui_catalog.request(&self.base, self.game.as_deref(), ui_catalog::CatalogRequest::ConsoleFiles);
    }

    pub(in crate::app) fn ensure_asset_viewer_catalog(&mut self) {
        if self.asset_viewer_catalog_loaded {
            return;
        }
        self.asset_viewer_catalog_loaded = true;
        self.asset_viewer_entries.clear();
        self.asset_viewer_catalog_error = None;
        self.ui_catalog.pending.asset_viewer = true;
        self.ui_catalog.request(
            &self.base,
            self.game.as_deref(),
            ui_catalog::CatalogRequest::AssetViewer,
        );
    }

    pub(in crate::app::egui_menu) fn ensure_screenshot_catalog(&mut self) {
        if self.screenshot_catalog_loaded || self.ui_catalog.pending.screenshots {
            return;
        }
        self.screenshot_catalog_loaded = true;
        self.screenshot_catalog_error = None;
        self.ui_catalog.pending.screenshots = true;
        self.ui_catalog.request(
            &self.base,
            self.game.as_deref(),
            ui_catalog::CatalogRequest::ScreenshotCatalog,
        );
    }

    pub(in crate::app::egui_menu) fn request_screenshot_preview(&mut self, path: PathBuf) {
        if self.screenshot_preview_path.as_ref() == Some(&path)
            || self.screenshot_preview_pending.as_ref() == Some(&path)
        {
            return;
        }
        self.screenshot_preview_pending = Some(path.clone());
        self.screenshot_preview_error = None;
        self.ui_catalog.request(
            &self.base,
            self.game.as_deref(),
            ui_catalog::CatalogRequest::ScreenshotImage { path },
        );
    }

    /// Install finished background catalog scans and image decodes.
    pub(in crate::app::egui_menu) fn poll_ui_catalog(&mut self) {
        let results = self.ui_catalog.drain();
        if results.is_empty() {
            return;
        }
        let ctx = self.egui_ctx.clone();
        let mut map_catalog_changed = false;
        for result in results {
            match result.payload {
                CatalogPayload::Jk2DemoFolders { token, folders } => {
                    if token != self.jk2_demo_browser.generation || !self.jk2_demo_browser.pending { continue; }
                    match folders {
                        Ok(folders) => {
                            self.jk2_demo_browser.folders = folders;
                            let folder_still_exists = self.jk2_demo_browser.folder.as_ref().is_some_and(|selected| {
                                self.jk2_demo_browser.folders.iter().any(|folder| folder.path == *selected)
                            });
                            if !folder_still_exists {
                                self.jk2_demo_browser.folder = self.jk2_demo_browser.folders.first().map(|folder| folder.path.clone());
                            }
                            if let Some(folder) = self.jk2_demo_browser.folder.clone() {
                                self.ui_catalog.request(&self.base, None,
                                    ui_catalog::CatalogRequest::Jk2DemoRecordings { token, folder });
                            } else {
                                self.jk2_demo_browser.pending = false;
                            }
                        }
                        Err(error) => {
                            self.jk2_demo_browser.pending = false;
                            self.jk2_demo_browser.error = Some(error);
                        }
                    }
                    if self.demo_browser_jk2 && self.frontend_page == crate::app::FrontendPage::PlayDemo { self.publish_ui(); }
                }
                CatalogPayload::Jk2DemoRecordings { token, folder, entries } => {
                    if token != self.jk2_demo_browser.generation || !self.jk2_demo_browser.pending
                        || self.jk2_demo_browser.folder.as_ref() != Some(&folder) { continue; }
                    self.jk2_demo_browser.pending = false;
                    match entries {
                        Ok(entries) => {
                            self.jk2_demo_browser.entries = entries;
                            self.jk2_demo_browser.selected = self.jk2_demo_browser.selected.min(self.jk2_demo_browser.entries.len().saturating_sub(1));
                        }
                        Err(error) => self.jk2_demo_browser.error = Some(error),
                    }
                    if self.demo_browser_jk2 && self.frontend_page == crate::app::FrontendPage::PlayDemo { self.publish_ui(); }
                }
                CatalogPayload::Jk2DemoDetails { token, path, details } => {
                    if token != self.jk2_demo_browser.generation { continue; }
                    if self.jk2_demo_browser.details_pending.as_ref() == Some(&path) {
                        self.jk2_demo_browser.details_pending = None;
                    }
                    self.jk2_demo_browser.details.insert(path, details);
                    if self.demo_browser_jk2 && self.frontend_page == crate::app::FrontendPage::PlayDemo { self.publish_ui(); }
                }
                CatalogPayload::DemoGames { token, games } => {
                    if token != self.demo_catalog_generation || !self.demo_catalog_pending {
                        continue;
                    }
                    match games {
                        Ok(games) => {
                            self.demo_game_choices = games;
                            let selected = if self.demo_game_filter.is_empty() { "base" }
                                else { self.demo_game_filter.as_str() };
                            if !self.demo_game_choices.iter().any(|g| g.eq_ignore_ascii_case(selected)) {
                                self.demo_game_filter = self.demo_game_choices.first()
                                    .map(|g| if g.eq_ignore_ascii_case("base") { String::new() } else { g.clone() })
                                    .unwrap_or_default();
                            }
                            if self.demo_game_choices.is_empty() {
                                self.demo_catalog_pending = false;
                            } else {
                                let game = self.demo_browser_game_path();
                                self.ui_catalog.request(&self.base, game.as_deref(),
                                    ui_catalog::CatalogRequest::Demos { token });
                            }
                        }
                        Err(error) => {
                            self.demo_catalog_pending = false;
                            self.demo_catalog_error = Some(error);
                        }
                    }
                }
                CatalogPayload::Demos { token, game, demos } => {
                    if token != self.demo_catalog_generation || !self.demo_catalog_pending
                        || game != self.demo_browser_game_path() {
                        continue;
                    }
                    self.demo_catalog_pending = false;
                    match demos {
                        Ok(entries) => {
                            self.demo_entries = entries;
                            self.demo_selected = self.demo_selected.min(self.demo_entries.len().saturating_sub(1));
                        }
                        Err(error) => self.demo_catalog_error = Some(error),
                    }
                    if self.frontend_page == crate::app::FrontendPage::PlayDemo {self.publish_ui();}
                }
                CatalogPayload::ConsoleFiles(result) => {
                    self.ui_catalog.pending.console_files = false;
                    if let Ok(files) = result { self.console_files = files; }
                }
                CatalogPayload::AssetViewer(result) => {
                    self.ui_catalog.pending.asset_viewer = false;
                    match result {
                        Ok(entries) => {
                            self.asset_viewer_entries = entries;
                            self.asset_viewer_cache = None;
                        },
                        Err(error) => {
                            eprintln!("Could not build Asset Viewer catalog: {error}");
                            self.asset_viewer_catalog_error = Some(error);
                        }
                    }
                }
                CatalogPayload::ChatLogs(result) => {
                    self.ui_catalog.pending.chat_logs = false;
                    match result {
                        Ok(entries) => {
                            self.chat_log_browser_entries = entries;
                            if self
                                .chat_log_browser_selected
                                .as_ref()
                                .is_some_and(|selected| {
                                    !self
                                        .chat_log_browser_entries
                                        .iter()
                                        .any(|entry| &entry.path == selected)
                                })
                            {
                                self.chat_log_browser_selected = None;
                                self.chat_log_browser_detail_path = None;
                                self.chat_log_browser_detail = None;
                            }
                        }
                        Err(error) => {
                            eprintln!("Could not build Chat Logs catalog: {error}");
                            self.chat_log_browser_catalog_error = Some(error);
                        }
                    }
                }
                CatalogPayload::MatchHistory(result) => {
                    let page = &mut self.match_history;
                    page.pending = false;
                    page.selected = None;
                    (page.records, page.error) = match result {
                        Ok(records) => (records, None),
                        Err(error) => (Vec::new(), Some(error)),
                    };
                    page.search_texts = page.records.iter().map(|record| record.search_text()).collect();
                }
                CatalogPayload::ChatLogDetail { path, detail } => {
                    // Selection can change while an older parse is in flight.
                    // Only the result for the currently requested path owns the
                    // pending flag or detail slot.
                    if self.chat_log_browser_detail_path.as_ref() == Some(&path) {
                        self.ui_catalog.pending.chat_log_detail = false;
                        self.chat_log_browser_detail = Some(detail);
                    }
                }
                CatalogPayload::ScreenshotCatalog(result) => {
                    self.ui_catalog.pending.screenshots = false;
                    match result {
                        Ok(entries) => {
                            self.screenshot_entries = entries;
                            self.screenshot_catalog_error = None;
                            if let Some(path) = self.startup_screenshot_select.take() {
                                if self
                                    .screenshot_entries
                                    .iter()
                                    .any(|entry| entry.path == path)
                                {
                                    self.screenshot_selected = Some(path);
                                }
                            }
                            if self.screenshot_selected.as_ref().is_none_or(|selected| {
                                !self
                                    .screenshot_entries
                                    .iter()
                                    .any(|entry| &entry.path == selected)
                            }) {
                                self.screenshot_selected = self
                                    .screenshot_entries
                                    .first()
                                    .map(|entry| entry.path.clone());
                            }
                            self.screenshot_preview_texture = None;
                            self.screenshot_preview_path = None;
                            self.screenshot_preview_pending = None;
                        }
                        Err(error) => {
                            eprintln!("Could not build Screenshot Browser catalog: {error}");
                            self.screenshot_catalog_error = Some(error);
                        }
                    }
                }
                CatalogPayload::ScreenshotImage { path, image } => {
                    if self.screenshot_preview_pending.as_ref() == Some(&path) {
                        self.screenshot_preview_pending = None;
                        match image {
                            Ok(image) => {
                                self.screenshot_preview_texture = Some(ctx.load_texture(
                                    format!("screenshot-preview:{}", path.display()),
                                    egui::ColorImage::from_rgba_unmultiplied(
                                        image.size,
                                        &image.rgba,
                                    ),
                                    egui::TextureOptions::LINEAR,
                                ));
                                self.screenshot_preview_path = Some(path);
                                self.screenshot_preview_error = None;
                            }
                            Err(error) => {
                                self.screenshot_preview_texture = None;
                                self.screenshot_preview_path = None;
                                self.screenshot_preview_error = Some(error);
                            }
                        }
                    }
                }
                CatalogPayload::Profile(result) => {
                    self.ui_catalog.pending.profile = false;
                    self.apply_profile_catalog(result);
                }
                CatalogPayload::SoloMaps { jk2, console: true, maps } => {
                    if let Some(version) = jk2 {
                        map_catalog_changed = true;
                        match maps {
                            Ok(maps) => { self.jk2_console_maps.insert(version, maps); }
                            Err(error) => eprintln!("Could not build JK2 map catalog: {error}"),
                        }
                    }
                }
                // A list for the previously picked game; its replacement is queued.
                CatalogPayload::SoloMaps { jk2, .. } if jk2 != self.solo_catalog_for => {}
                CatalogPayload::SoloMaps { maps: result, .. } => {
                    map_catalog_changed = true;
                    self.ui_catalog.pending.solo_maps = false;
                    match result {
                        Ok(maps) => self.solo_maps = maps,
                        Err(error) => {
                            eprintln!("Could not build Solo Game map catalog: {error}");
                            self.solo_catalog_error = Some(error);
                        }
                    }
                    self.solo_map_selected = self
                        .solo_map_selected
                        .min(self.solo_maps.len().saturating_sub(1));
                    self.solo_levelshot_texture = None;
                    self.solo_levelshot_texture_map = None;
                }
                CatalogPayload::SourceMaps(result) => {
                    map_catalog_changed = true;
                    self.ui_catalog.pending.source_maps = false;
                    match result {
                        Ok(maps) => self.source_maps = maps,
                        Err(error) => {
                            eprintln!("Could not build Map Viewer catalog: {error}");
                            self.source_map_catalog_error = Some(error);
                        }
                    }
                    self.source_map_selected = self
                        .source_map_selected
                        .min(self.source_maps.len().saturating_sub(1));
                    self.source_map_levelshot_texture = None;
                    self.source_map_levelshot_texture_map = None;
                }
                CatalogPayload::Levelshot {
                    source,
                    map_name,
                    image,
                } => {
                    let (wanted, slot, prefix) = if source {
                        (
                            &self.source_map_levelshot_texture_map,
                            &mut self.source_map_levelshot_texture,
                            "source-levelshot",
                        )
                    } else {
                        (
                            &self.solo_levelshot_texture_map,
                            &mut self.solo_levelshot_texture,
                            "levelshot",
                        )
                    };
                    // The selection may have moved on while this was decoding.
                    if wanted.as_deref() == Some(map_name.as_str()) {
                        *slot = image.map(|image| {
                            ctx.load_texture(
                                format!("{prefix}:{map_name}"),
                                egui::ColorImage::from_rgba_unmultiplied(image.size, &image.rgba),
                                egui::TextureOptions::LINEAR,
                            )
                        });
                    }
                }
                CatalogPayload::StudioBspMaps(maps)=>{
                    self.render_studio.bsp_maps=Some(maps);
                }
                CatalogPayload::ProfileBackgroundMaps(maps)=>{
                    self.profile_background_maps=Some(maps);
                }
                CatalogPayload::StudioCinematics {token,catalog}=>{
                    if token==self.render_studio.cinematics.token {
                        self.render_studio.cinematics.pending=false;
                        self.render_studio.cinematics.catalog=Some(catalog.map(std::sync::Arc::new));
                    }
                }
                CatalogPayload::ProfileBackground {map_name,image}=>{
                    if self.profile_background_requested.as_deref()==Some(map_name.as_str()){
                        self.profile_background_available=image.is_some();
                        self.render_command(crate::renderer::RenderCommand::SetAssetPreviewBackground(image.map(|image|([image.size[0] as u32,image.size[1] as u32],image.rgba))));
                    }
                }
                CatalogPayload::ProfileIcon { key, image } => self.install_profile_thumb(key, image),
                CatalogPayload::ShaderNames(names) => self.install_remap_shader_names(names),
                CatalogPayload::ModelThumbnail { qpath, image } => {
                    self.model_placement.thumbnails_pending.remove(&qpath);
                    if let Some(image) = image {
                        self.model_placement.thumbnails.insert(qpath.clone(), ctx.load_texture(
                            format!("md3-thumbnail:{qpath}"),
                            egui::ColorImage::from_rgba_unmultiplied(image.size, &image.rgba),
                            egui::TextureOptions::LINEAR,
                        ));
                    } else {
                        self.model_placement.thumbnails_missing.insert(qpath);
                    }
                }
                CatalogPayload::ShaderThumbnail { map_label, source, image } => {
                    self.install_remap_thumb(map_label, source, image);
                }
                CatalogPayload::ForceIcon { jk2, power, image } => {
                    let key = Self::force_icon_key(jk2, power);
                    self.ui_catalog.icons_inflight.remove(&key);
                    if let Some(image) = image {
                        let texture = ctx.load_texture(
                            key,
                            egui::ColorImage::from_rgba_unmultiplied(image.size, &image.rgba),
                            egui::TextureOptions::LINEAR,
                        );
                        self.force_icon_textures.insert((jk2, power), texture);
                    } else {
                        self.ui_catalog.icons_missing.insert(key);
                    }
                }
                CatalogPayload::CrosshairImage { index, image } => {
                    let key = Self::crosshair_image_key(index);
                    self.ui_catalog.icons_inflight.remove(&key);
                    match image {
                        Some(image) => {
                            let texture = ctx.load_texture(
                                key,
                                egui::ColorImage::from_rgba_unmultiplied(image.size, &image.rgba),
                                egui::TextureOptions::LINEAR,
                            );
                            self.crosshair_image_textures.insert(index, texture);
                        }
                        None => {
                            self.ui_catalog.icons_missing.insert(key);
                        }
                    }
                }
            }
        }
        *self.console_arg_suggest_cache.borrow_mut() = None;
        if map_catalog_changed {
            *self.console_map_suggest_cache.borrow_mut() = None;
        }
        if self.overlay == crate::app::OverlayMode::Console
            && crate::app::console_completion::arguments::context(&self.console_input, self.console_cursor).is_some()
        {
            self.console_suggest_index = 0;
            self.console_suggest_picked = false;
            self.publish_ui();
        }
        self.egui_repaint_requested = true;
    }

    pub(in crate::app::egui_menu) fn ensure_chat_log_browser_catalog(&mut self) {
        if self.chat_log_browser_catalog_loaded {
            return;
        }
        self.chat_log_browser_catalog_loaded = true;
        self.chat_log_browser_entries.clear();
        self.chat_log_browser_catalog_error = None;
        self.ui_catalog.pending.chat_logs = true;
        self.ui_catalog.request(
            &self.base,
            self.game.as_deref(),
            ui_catalog::CatalogRequest::ChatLogs,
        );
    }

    pub(in crate::app::egui_menu) fn refresh_chat_log_browser_catalog(&mut self) {
        self.chat_log_browser_catalog_loaded = false;
        self.chat_log_browser_catalog_error = None;
        self.chat_log_browser_detail_path = None;
        self.chat_log_browser_detail = None;
        self.ensure_chat_log_browser_catalog();
    }

    pub(in crate::app::egui_menu) fn ensure_chat_log_browser_detail(&mut self) {
        let Some(path) = self.chat_log_browser_selected.clone() else {
            self.chat_log_browser_detail_path = None;
            self.chat_log_browser_detail = None;
            return;
        };
        if self.chat_log_browser_detail_path.as_ref() == Some(&path) {
            return;
        }
        self.chat_log_browser_detail_path = Some(path.clone());
        self.chat_log_browser_detail = None;
        self.ui_catalog.pending.chat_log_detail = true;
        self.ui_catalog.request(
            &self.base,
            self.game.as_deref(),
            ui_catalog::CatalogRequest::ChatLogDetail { path },
        );
    }

    pub(in crate::app::egui_menu) fn ensure_asset_viewer_detail(&mut self) {
        let Some(selected_id) = self.asset_viewer_selected.clone() else {
            self.asset_viewer_detail_path = None;
            self.asset_viewer_detail = None;
            self.asset_viewer_shader_name = None;
            self.clear_asset_preview_runtime();
            return;
        };
        if self.asset_viewer_detail_path.as_deref() == Some(selected_id.as_str()) {
            self.update_asset_preview_content();
            return;
        }
        let Some(entry) = self
            .asset_viewer_entries
            .iter()
            .find(|entry| entry.id == selected_id)
            .cloned()
        else {
            self.asset_viewer_detail_path = None;
            self.asset_viewer_detail = None;
            self.asset_viewer_shader_name = None;
            self.clear_asset_preview_runtime();
            return;
        };
        self.asset_viewer_detail_path = Some(selected_id);
        let selected_shader = entry.shader_name.clone();
        let detail = frontend::inspect_asset(&self.base, self.game.as_deref(), &entry);
        self.asset_viewer_shader_name = selected_shader.or_else(|| {
            detail
                .as_ref()
                .ok()
                .and_then(|detail| detail.shader_names.first().cloned())
        });
        self.asset_viewer_detail = Some(detail);
        self.clear_asset_preview_runtime();
        self.update_asset_preview_content();
    }

    /// Update the request key and invalidate the old preview only on selection changes.
    /// A missing levelshot remains cached as missing until the selection is reset.
    pub(super) fn prepare_map_levelshot(
        entry: Option<&frontend::SoloMapEntry>,
        texture: &mut Option<egui::TextureHandle>,
        requested_map: &mut Option<String>,
    ) -> Option<String> {
        let Some(entry) = entry else {
            *texture = None;
            *requested_map = None;
            return None;
        };
        if requested_map.as_deref() == Some(entry.map_name.as_str()) {
            return None;
        }
        *texture = None;
        *requested_map = Some(entry.map_name.clone());
        Some(entry.map_name.clone())
    }

    pub(super) fn draw_map_catalog_list(
        ui: &mut egui::Ui,
        entries: &[frontend::SoloMapEntry],
        selected: &mut usize,
        scroll_id: &str,
    ) {
        egui::ScrollArea::vertical()
            .id_salt(scroll_id)
            .auto_shrink([false, false])
            .max_height(ui.available_height().max(1.0))
            .show(ui, |ui| {
                for (index, entry) in entries.iter().enumerate() {
                    if super::rail_item(ui, &entry.map_name, index == *selected).clicked() {
                        *selected = index;
                    }
                }
            });
    }

    pub(super) fn draw_map_levelshot(ui: &mut egui::Ui, texture: Option<&egui::TextureHandle>) {
        let preview_w = ui.available_width().max(1.0);
        let preview_box = egui::vec2(preview_w, 360.0);
        if let Some(texture) = texture {
            let source = texture.size_vec2();
            let scale = (preview_box.x / source.x.max(1.0))
                .min(preview_box.y / source.y.max(1.0));
            ui.add(egui::Image::new(texture).fit_to_exact_size(source * scale));
        } else {
            let placeholder = egui::vec2(preview_w, (preview_w * 0.5).min(360.0));
            let (rect, _) = ui.allocate_exact_size(placeholder, egui::Sense::hover());
            ui.painter().rect_filled(rect, egui::CornerRadius::ZERO, theme::CONTROL());
            ui.painter().rect_stroke(
                rect,
                egui::CornerRadius::ZERO,
                egui::Stroke::new(1.0_f32, theme::LINE()),
                egui::StrokeKind::Inside,
            );
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                "NO LEVELSHOT",
                egui::FontId::proportional(13.0),
                theme::TEXT_DISABLED(),
            );
        }
    }

    /// Shared chrome only; the browsers retain their own dimensions, IDs and filters.
    pub(super) fn browser_rail_frame(margin: egui::Margin) -> egui::Frame {
        egui::Frame::new()
            .fill(theme::RAIL_FILL())
            .stroke(egui::Stroke::new(1.0_f32, theme::LINE()))
            .inner_margin(margin)
    }

    pub(in crate::app::egui_menu) fn browser_workspace_widths(total_width: f32) -> (f32, f32, f32) {
        let gap = 8.0_f32;
        let browser_width = (total_width * 0.21)
            .clamp(250.0, 320.0)
            .min(total_width * 0.30);
        let inspector_width = (total_width * 0.25)
            .clamp(280.0, 380.0)
            .min(total_width * 0.32);
        let preview_width = (total_width - browser_width - inspector_width - gap * 2.0).max(1.0);
        (browser_width, preview_width, inspector_width)
    }

    pub(in crate::app::egui_menu) fn screenshot_metadata_row(
        ui: &mut egui::Ui,
        label: &str,
        value: impl AsRef<str>,
    ) {
        ui.horizontal_wrapped(|ui| {
            theme::label(ui, theme::plain(label, 8.5, theme::TEXT_FAINT()));
            theme::label(ui, theme::plain(value.as_ref(), 9.5, theme::TEXT()));
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn map_levelshot_requests_only_follow_selection_changes() {
        let first = frontend::SoloMapEntry { map_name: "mp/ffa3".to_owned() };
        let second = frontend::SoloMapEntry { map_name: "mp/duel3".to_owned() };
        let mut texture = None;
        let mut requested_map = None;
        assert_eq!(App::prepare_map_levelshot(Some(&first), &mut texture, &mut requested_map).as_deref(), Some("mp/ffa3"));
        assert_eq!(requested_map.as_deref(), Some("mp/ffa3"));
        // A pending or missing image is not retried on every UI frame.
        assert_eq!(App::prepare_map_levelshot(Some(&first), &mut texture, &mut requested_map), None);
        assert_eq!(App::prepare_map_levelshot(Some(&second), &mut texture, &mut requested_map).as_deref(), Some("mp/duel3"));
        assert_eq!(requested_map.as_deref(), Some("mp/duel3"));
        assert_eq!(App::prepare_map_levelshot(None, &mut texture, &mut requested_map), None);
        assert!(requested_map.is_none());
        assert!(texture.is_none());
        assert_eq!(App::prepare_map_levelshot(Some(&second), &mut texture, &mut requested_map).as_deref(), Some("mp/duel3"));
    }
}
