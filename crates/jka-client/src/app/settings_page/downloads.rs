//! The DOWNLOADS menu page: browse the model repository and fetch, use or remove
//! models without waiting for another player to wear them. The grid is
//! `ui::settings_downloads`; transfers belong to `app::model_downloads`.
use super::{Id, Rows, TextEditing, Value};
use crate::app::{App, OverlayMode};
use crate::app::egui_menu::TOP_DOWNLOADS;
use crate::ui::kit::{FieldEdit, FieldView};
use crate::ui::settings_downloads::{DownloadTile, DownloadsHit, DownloadsView, TileState, COLUMNS, KINDS, WINDOW};
use crate::ui::ModelOffer;
use std::collections::HashSet;
use std::time::{Duration, Instant};

/// How often the open page lets the renderer pick up finished icon work.
const ICON_POLL: Duration = Duration::from_millis(150);

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::app) enum DownloadsId {
    Search,
    Repository,
}

impl From<DownloadsId> for Id {
    fn from(id: DownloadsId) -> Self {
        Id::Downloads(id)
    }
}

/// What the filtered list was built from; it is only rebuilt when this changes.
#[derive(Clone, PartialEq, Default)]
struct ListKey {
    revision: u64,
    search: String,
    kind: usize,
    mine: bool,
    show_installed: bool,
    local: usize,
}

#[derive(Default)]
pub(in crate::app) struct DownloadsPage {
    search: String,
    kind: usize,
    mine: bool,
    /// Off by default: models the player already has, in their own files or
    /// downloaded, are left out.
    show_installed: bool,
    /// Matches left out for that reason.
    hidden: usize,
    /// Downloads started from this view. They stay listed, so the tile just
    /// clicked can still be used, until the filter changes.
    fetched: HashSet<String>,
    pub(super) first_row: usize,
    polled: Option<Instant>,
    key: Option<ListKey>,
    /// Matching model ids, in display-name order.
    list: Vec<String>,
    /// Models present in the player's own files.
    installed: HashSet<String>,
    /// Which entries of `KINDS` the repository has.
    kinds: [bool; 5],
}

fn kind_label(kind: &str) -> &'static str {
    match kind {
        "jka" => KINDS[1],
        "jk2" => KINDS[2],
        "unreal" => KINDS[3],
        "source" => KINDS[4],
        _ => "",
    }
}

impl App {
    pub(in crate::app) fn native_downloads_visible(&self) -> bool {
        !self.front_end
            && self.egui_display_overlay() == OverlayMode::Game
            && self.menu_selected == TOP_DOWNLOADS
            && self.native_menu_bar_visible()
    }

    pub(super) fn downloads_rows(&self, _rows: &mut Rows) -> (String, String) {
        ("Downloads".to_owned(), "Player models from your model repository.".to_owned())
    }

    /// Rebuild the filtered list when its inputs change. True when it did.
    pub(super) fn tick_downloads_page(&mut self) -> bool {
        self.ensure_profile_catalog();
        // Portrait atlases are built off-thread and collected on UI updates;
        // an otherwise idle menu would not send any.
        if self.downloads_page.polled.is_none_or(|at| at.elapsed() >= ICON_POLL) {
            self.downloads_page.polled = Some(Instant::now());
            self.publish_transient_ui();
        }
        let key = ListKey {
            revision: self.model_downloads.revision(),
            search: self.downloads_page.search.trim().to_ascii_lowercase(),
            kind: self.downloads_page.kind,
            mine: self.downloads_page.mine,
            show_installed: self.downloads_page.show_installed,
            local: self.profile_models.len(),
        };
        if self.downloads_page.key.as_ref() == Some(&key) {
            return false;
        }
        let moved = self.downloads_page.key.as_ref().is_some_and(|old| {
            (&old.search, old.kind, old.mine, old.show_installed) != (&key.search, key.kind, key.mine, key.show_installed)
        });
        if moved {
            self.downloads_page.fetched.clear();
        }
        let downloads = &self.model_downloads;
        let installed: HashSet<String> = self.profile_models.iter()
            .map(|entry| entry.model_name.to_ascii_lowercase())
            .filter(|id| !downloads.is_downloaded(id))
            .collect();
        let mut kinds = [true, false, false, false, false];
        let mut list: Vec<(String, &String)> = Vec::new();
        let mut hidden = 0;
        for (id, model) in downloads.catalog() {
            let label = kind_label(&model.kind);
            if let Some(k) = KINDS.iter().position(|name| *name == label) {
                kinds[k] = true;
            }
            if (key.kind != 0 && label != KINDS[key.kind]) || (key.mine && !downloads.is_downloaded(id)) {
                continue;
            }
            let name = if model.title.is_empty() { id.clone() } else { model.title.to_ascii_lowercase() };
            if key.search.is_empty() || name.contains(&key.search) || id.contains(&key.search) {
                // A cached model with an update waiting stays listed, and
                // "Downloaded only" asks for the cached ones.
                let held = installed.contains(id)
                    || (!key.mine && downloads.is_downloaded(id) && downloads.offer_for(id).is_none()
                        && !self.downloads_page.fetched.contains(id));
                if !key.show_installed && held {
                    hidden += 1;
                } else {
                    list.push((name, id));
                }
            }
        }
        list.sort_unstable();
        let list = list.into_iter().map(|(_, id)| id.clone()).collect::<Vec<_>>();
        let page = &mut self.downloads_page;
        page.first_row = if moved { 0 } else { page.first_row.min(list.len().saturating_sub(1) / COLUMNS) };
        page.installed = installed;
        page.hidden = hidden;
        page.kinds = kinds;
        page.list = list;
        page.key = Some(key);
        true
    }

    fn downloads_field(&self, id: DownloadsId, value: &str) -> FieldView {
        match self.settings_page.text.as_ref().filter(|e| e.id == Id::Downloads(id)) {
            Some(editing) if editing.focused => editing.edit.view(&editing.text),
            Some(editing) => FieldView { text: editing.text.clone(), ..Default::default() },
            None => FieldView { text: value.to_owned(), ..Default::default() },
        }
    }

    pub(super) fn downloads_view(&self) -> DownloadsView {
        let page = &self.downloads_page;
        let downloads = &self.model_downloads;
        let own = self.solo_client_info.model_cvar().to_ascii_lowercase();
        let own = own.split('/').next().unwrap_or_default();
        let first_row = page.first_row.min(page.list.len().saturating_sub(1) / COLUMNS);
        let tiles = page.list.iter().skip(first_row * COLUMNS).take(WINDOW).filter_map(|id| {
            let model = downloads.catalog().get(id)?;
            let state = match downloads.offer_for(id) {
                Some(ModelOffer::Downloading) => TileState::Downloading,
                // Your own copy wins over the repository's, so it is never offered.
                _ if page.installed.contains(id) => TileState::Installed,
                Some(ModelOffer::Update) => TileState::Update,
                Some(ModelOffer::Download) => TileState::Available,
                None => TileState::Downloaded,
            };
            let in_use = own == id;
            let size = model.size as f64 / 1_048_576.0;
            let detail = match state {
                TileState::Available => format!("Download  {size:.1} MB"),
                TileState::Update => format!("Update  {size:.1} MB"),
                TileState::Downloading => "Downloading...".to_owned(),
                _ if in_use => "In use".to_owned(),
                TileState::Downloaded => "Downloaded - use".to_owned(),
                TileState::Installed => "Installed - use".to_owned(),
            };
            Some(DownloadTile {
                name: if model.title.is_empty() { id.clone() } else { model.title.clone() },
                kind: kind_label(&model.kind),
                detail,
                state,
                in_use,
                icon: format!("@repo\t{id}"),
            })
        }).collect();
        let total = downloads.catalog().len();
        let empty = if self.network.model_repository.trim().is_empty() {
            "Enter your repository address above to list its models."
        } else if !downloads.configured() {
            "The repository address is not usable; see the console."
        } else if total == 0 {
            "Waiting for the model list..."
        } else {
            "No matching models."
        };
        DownloadsView {
            search: self.downloads_field(DownloadsId::Search, &page.search),
            repository: self.downloads_field(DownloadsId::Repository, &self.network.model_repository),
            kind: page.kind,
            kinds: page.kinds,
            mine: page.mine,
            hide_installed: !page.show_installed,
            auto: self.network.model_auto_download,
            summary: {
                let shown = if page.list.len() == total { format!("{total} models") }
                    else { format!("{} of {total} models", page.list.len()) };
                if page.hidden == 0 { shown } else { format!("{shown}  - {} installed hidden", page.hidden) }
            },
            status: Some(downloads.status().to_owned()).filter(|status| !status.is_empty()),
            empty: empty.to_owned(),
            tiles,
            first_row,
            total: page.list.len(),
        }
    }

    pub(super) fn downloads_hit(&mut self, hit: DownloadsHit) {
        match hit {
            DownloadsHit::Search => self.downloads_edit(DownloadsId::Search),
            DownloadsHit::SearchClear => self.apply_downloads_text(DownloadsId::Search, ""),
            DownloadsHit::Repository => self.downloads_edit(DownloadsId::Repository),
            DownloadsHit::Kind(k) => self.downloads_page.kind = k.min(KINDS.len() - 1),
            DownloadsHit::Mine => self.downloads_page.mine = !self.downloads_page.mine,
            DownloadsHit::HideInstalled => self.downloads_page.show_installed = !self.downloads_page.show_installed,
            DownloadsHit::Auto => {
                let value = if self.network.model_auto_download { "0" } else { "1" };
                if let Err(error) = self.set_console_cvar("cl_modelAutoDownload", value) {
                    self.console_status = error;
                }
            }
            DownloadsHit::Refresh => self.refresh_model_catalog(),
            DownloadsHit::Tile(index) => self.use_or_download(index),
            DownloadsHit::Remove(index) => {
                if let Some(id) = self.downloads_page.list.get(index).cloned() {
                    self.remove_downloaded_model(&id);
                }
            }
            DownloadsHit::Grid => {}
        }
        self.tick_downloads_page();
        self.publish_ui();
    }

    fn use_or_download(&mut self, index: usize) {
        let Some(id) = self.downloads_page.list.get(index).cloned() else { return };
        let installed = self.downloads_page.installed.contains(&id);
        match self.model_downloads.offer_for(&id) {
            Some(ModelOffer::Downloading) => {}
            Some(ModelOffer::Download | ModelOffer::Update) if !installed => {
                self.downloads_page.fetched.insert(id.clone());
                self.request_model_download(id);
            }
            _ => {
                if let Err(error) = self.set_console_cvar("model", &id) {
                    self.console_status = error;
                }
            }
        }
    }

    /// Focus a field. Search applies as you type; the address when you leave it.
    fn downloads_edit(&mut self, id: DownloadsId) {
        let value = match id {
            DownloadsId::Search => self.downloads_page.search.clone(),
            DownloadsId::Repository => self.network.model_repository.clone(),
        };
        let ui = &mut self.settings_page;
        ui.focus = false;
        match ui.text.as_mut().filter(|e| e.id == Id::Downloads(id)) {
            Some(editing) => editing.focused = true,
            None => {
                ui.text = Some(TextEditing {
                    id: Id::Downloads(id), edit: FieldEdit::at_end(&value), text: value, focused: true,
                    multiline: false, commit_on_blur: true, live: id == DownloadsId::Search,
                });
            }
        }
    }

    /// Wheel over the grid: scroll by rows.
    pub(super) fn downloads_wheel(&mut self, notches: f32, visible: usize) {
        let rows = self.downloads_page.list.len().div_ceil(COLUMNS);
        let max = rows.saturating_sub(visible);
        let first = &mut self.downloads_page.first_row;
        let step = if notches > 0.0 { notches.ceil() } else { notches.floor() };
        *first = (*first as isize - step as isize).clamp(0, max as isize) as usize;
        self.publish_ui();
    }

    pub(super) fn apply_downloads_setting(&mut self, _id: DownloadsId, _value: Value) {}

    pub(super) fn apply_downloads_text(&mut self, id: DownloadsId, text: &str) {
        match id {
            DownloadsId::Search => {
                self.downloads_page.search = text.to_owned();
                if let Some(editing) = self.settings_page.text.as_mut().filter(|e| e.id == Id::Downloads(id)) {
                    if editing.text != text {
                        editing.text = text.to_owned();
                        editing.edit = FieldEdit::at_end(text);
                    }
                }
            }
            DownloadsId::Repository => {
                if let Err(error) = self.set_console_cvar("cl_modelRepository", text.trim()) {
                    self.console_status = error;
                }
            }
        }
        self.tick_downloads_page();
        self.publish_ui();
    }
}
