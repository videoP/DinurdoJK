//! Setup > Package Manager, natively. Enable or disable PK3/PK4 archives;
//! changes are staged until Apply, which goes through the same fs_restart /
//! fs_rebuild path as the console commands. Three panes like the old page:
//! Disabled and Enabled lists (filesystem precedence order) and an inspector
//! for the clicked package (`ui::settings_packages`).
use super::{Id, Rows, TextEditing, Value};
use crate::app::App;
use crate::ui::kit::{FieldEdit, FieldView};
use crate::ui::settings_packages::{InspectorView, PackagePane, PackageRow, PackagesHit, PackagesView};
use std::{collections::HashSet, fs::File, path::{Path, PathBuf}};

/// Archive members sent to the view past the first visible one.
const VIEW_ENTRIES: usize = 200;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::app) enum PackagesId {
    /// Stage package `k` (index into `pk3_manager_packages`) on or off.
    Toggle(usize),
    /// Show package `k` under Contents.
    Inspect(usize),
    Filter,
    EntriesFilter,
    Rescan,
    Revert,
    Apply,
}

impl From<PackagesId> for Id {
    fn from(id: PackagesId) -> Self {
        Id::Packages(id)
    }
}

/// A newly disabled archive can leave stale successful registrations alive;
/// enabling archives alone only affects future lookups and failed assets.
fn pk3_apply_needs_rebuild(applied: &HashSet<PathBuf>, staged: &HashSet<PathBuf>) -> bool {
    staged.difference(applied).next().is_some()
}

#[cfg(test)]
mod apply_tests {
    use super::*;

    #[test]
    fn enable_only_uses_fs_restart_but_any_disable_requires_fs_rebuild() {
        let original = HashSet::from([PathBuf::from("a.pk3")]);
        assert!(!pk3_apply_needs_rebuild(&original, &HashSet::new()));
        assert!(!pk3_apply_needs_rebuild(&original, &original));
        let changed = HashSet::from([PathBuf::from("b.pk3")]);
        assert!(pk3_apply_needs_rebuild(&original, &changed));
        assert!(pk3_apply_needs_rebuild(&HashSet::new(), &changed));
    }
}

fn file_name(path: &Path) -> String {
    path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default()
}

fn mib(bytes: u64) -> f64 {
    bytes as f64 / (1024.0 * 1024.0)
}

impl App {
    /// Load the installed archive list once (Rescan and Apply reload it).
    /// Returns whether it was reloaded.
    pub(super) fn pk3_manager_inventory(&mut self) -> bool {
        if self.pk3_manager_loaded {
            return false;
        }
        let previously_selected = self.pk3_manager_selected.take();
        self.pk3_manager_packages = jka_assets::pk3::installed_packages(&self.base, self.game.as_deref());
        self.pk3_manager_disabled = jka_assets::pk3::disabled_package_paths();
        self.pk3_manager_loaded = true;
        self.pk3_manager_entries.clear();
        self.pk3_manager_entries_error = None;
        self.pk3_manager_entries_search.clear();
        // Rescan/Apply keep the inspected package while it is still installed.
        if let Some(path) = previously_selected.filter(|path| {
            self.pk3_manager_packages.iter().any(|p| &p.path == path)
        }) {
            self.pk3_manager_select(&path);
        }
        true
    }

    fn pk3_manager_select(&mut self, path: &Path) {
        if self.pk3_manager_selected.as_deref() == Some(path) {
            return;
        }
        self.pk3_manager_selected = Some(path.to_owned());
        self.pk3_manager_entries.clear();
        self.pk3_manager_entries_error = None;
        self.pk3_manager_entries_search.clear();
        self.settings_page.pk3_first[2] = 0;
        let result = (|| -> Result<Vec<String>, String> {
            let archive = zip::ZipArchive::new(File::open(path).map_err(|e| e.to_string())?)
                .map_err(|e| e.to_string())?;
            let mut names = (0..archive.len()).filter_map(|i| archive.name_for_index(i))
                .map(str::to_owned).collect::<Vec<_>>();
            names.sort_unstable_by_key(|name| name.to_ascii_lowercase());
            Ok(names)
        })();
        match result {
            Ok(entries) => self.pk3_manager_entries = entries,
            Err(error) => self.pk3_manager_entries_error = Some(error),
        }
    }

    pub(super) fn packages_rows(&self, _rows: &mut Rows) -> (String, String) {
        ("Package Manager".to_owned(),
            "Move packages between Disabled and Enabled. Changes are staged until Apply.".to_owned())
    }

    /// Indices into `pk3_manager_packages` shown in pane 0 (disabled) or 1
    /// (enabled), in filesystem precedence order, after the filter.
    pub(super) fn package_pane(&self, pane: usize) -> Vec<usize> {
        let want_disabled = pane == 0;
        let search = self.pk3_manager_search.trim().to_ascii_lowercase();
        self.pk3_manager_packages.iter().enumerate()
            .filter(|(_, p)| self.pk3_manager_disabled.contains(&p.path) == want_disabled)
            .filter(|(_, p)| search.is_empty()
                || file_name(&p.path).to_ascii_lowercase().contains(&search)
                || p.directory.to_string_lossy().to_ascii_lowercase().contains(&search))
            .map(|(k, _)| k)
            .collect()
    }

    /// Package archive members matching the entry filter.
    fn package_entries(&self) -> impl Iterator<Item = &String> {
        let search = self.pk3_manager_entries_search.trim().to_ascii_lowercase();
        self.pk3_manager_entries.iter()
            .filter(move |entry| search.is_empty() || entry.to_ascii_lowercase().contains(&search))
    }

    pub(super) fn package_entry_count(&self) -> usize {
        self.package_entries().count()
    }

    /// The field view of filter `id`: the edit buffer while it is edited.
    fn package_field(&self, id: PackagesId, value: &str) -> FieldView {
        match self.settings_page.text.as_ref().filter(|e| e.id == Id::Packages(id)) {
            Some(editing) if editing.focused => editing.edit.view(&editing.text),
            Some(editing) => FieldView { text: editing.text.clone(), ..Default::default() },
            None => FieldView { text: value.to_owned(), ..Default::default() },
        }
    }

    pub(super) fn packages_view(&self) -> PackagesView {
        let applied = jka_assets::pk3::disabled_package_paths();
        let disabled = &self.pk3_manager_disabled;
        let enabled_count = self.pk3_manager_packages.iter().filter(|p| !disabled.contains(&p.path)).count();
        let disabled_count = self.pk3_manager_packages.len() - enabled_count;
        let staged = self.pk3_manager_packages.iter()
            .filter(|p| disabled.contains(&p.path) != applied.contains(&p.path)).count();
        let filtering = !self.pk3_manager_search.trim().is_empty();
        let panes = [0, 1].map(|pane| {
            let indices = self.package_pane(pane);
            let rows: Vec<PackageRow> = indices.iter().map(|&k| {
                let package = &self.pk3_manager_packages[k];
                let source = package.directory.file_name().map(|s| s.to_string_lossy()).unwrap_or_default();
                PackageRow {
                    name: file_name(&package.path),
                    caption: format!("{:.1} MiB  \u{b7}  {source}", mib(package.bytes)),
                    selected: self.pk3_manager_selected.as_deref() == Some(package.path.as_path()),
                    pending: disabled.contains(&package.path) != applied.contains(&package.path),
                    locked: package.stock,
                }
            }).collect();
            PackagePane {
                first: self.settings_page.pk3_first[pane].min(rows.len().saturating_sub(1)),
                rows,
                count: if pane == 0 { disabled_count } else { enabled_count },
                empty: if filtering { "No matching packages." }
                    else if pane == 0 { "No disabled packages." } else { "No enabled packages." }.to_owned(),
            }
        });
        let inspector = self.pk3_manager_selected.as_ref().and_then(|path| {
            self.pk3_manager_packages.iter().enumerate().find(|(_, package)| &package.path == path)
        }).map(|(k, package)| {
            let matched = self.package_entry_count();
            let first = self.settings_page.pk3_first[2].min(matched.saturating_sub(1));
            InspectorView {
                name: file_name(&package.path),
                enabled: !disabled.contains(&package.path),
                pending: disabled.contains(&package.path) != applied.contains(&package.path),
                stock: package.stock,
                info: format!("{:.1} MiB  \u{b7}  priority #{}  \u{b7}  {}", mib(package.bytes), k + 1,
                    package.directory.display()),
                path: package.path.display().to_string(),
                total: self.pk3_manager_entries.len(),
                matched,
                entries: self.package_entries().skip(first).take(VIEW_ENTRIES).cloned().collect(),
                first,
                filter: self.package_field(PackagesId::EntriesFilter, &self.pk3_manager_entries_search),
                error: self.pk3_manager_entries_error.clone(),
            }
        });
        let changed = *disabled != applied;
        PackagesView {
            filter: self.package_field(PackagesId::Filter, &self.pk3_manager_search),
            panes,
            summary: format!("{enabled_count} enabled  \u{b7}  {disabled_count} disabled  \u{b7}  {staged} pending change{}",
                if staged == 1 { "" } else { "s" }),
            status: self.pk3_manager_status.clone(),
            note: (self.game_session.is_some() || self.live_cgame_prepared.is_some()).then(|| {
                "Connected: the full rebuild keeps your session, but pure servers may require a reconnect.".to_owned()
            }),
            changed,
            apply_label: if pk3_apply_needs_rebuild(&applied, disabled) { "Apply (fs_rebuild)" }
                else { "Apply (fs_restart)" }.to_owned(),
            inspector,
        }
    }

    /// Pointer input on the panes.
    pub(super) fn packages_hit(&mut self, hit: PackagesHit) {
        match hit {
            PackagesHit::Filter => self.package_edit(PackagesId::Filter),
            PackagesHit::EntryFilter => self.package_edit(PackagesId::EntriesFilter),
            PackagesHit::FilterClear => self.apply_packages_text(PackagesId::Filter, ""),
            PackagesHit::EntryFilterClear => self.apply_packages_text(PackagesId::EntriesFilter, ""),
            PackagesHit::Tool(0) => self.apply_packages_setting(PackagesId::Rescan, Value::Press),
            PackagesHit::Tool(1) => self.apply_packages_setting(PackagesId::Revert, Value::Press),
            PackagesHit::Tool(_) => self.apply_packages_setting(PackagesId::Apply, Value::Press),
            PackagesHit::Row(pane, r) => {
                if let Some(&k) = self.package_pane(pane).get(r) {
                    self.apply_packages_setting(PackagesId::Inspect(k), Value::Press);
                }
            }
            PackagesHit::Move(pane, r) => {
                if let Some(&k) = self.package_pane(pane).get(r) {
                    self.apply_packages_setting(PackagesId::Toggle(k), Value::Press);
                }
            }
            PackagesHit::List(_) => {}
        }
    }

    /// Focus a filter field; it applies as you type.
    fn package_edit(&mut self, id: PackagesId) {
        let value = match id {
            PackagesId::EntriesFilter => self.pk3_manager_entries_search.clone(),
            _ => self.pk3_manager_search.clone(),
        };
        let ui = &mut self.settings_page;
        ui.focus = false;
        match ui.text.as_mut().filter(|e| e.id == Id::Packages(id)) {
            Some(editing) => editing.focused = true,
            None => {
                ui.text = Some(TextEditing {
                    id: Id::Packages(id), edit: FieldEdit::at_end(&value), text: value, focused: true,
                    multiline: false, commit_on_blur: true, live: true,
                });
            }
        }
    }

    /// Wheel over pane list `k` (2 = contents): scroll by rows.
    pub(super) fn packages_wheel(&mut self, k: usize, notches: f32, visible: usize) {
        let total = match k {
            0 | 1 => self.package_pane(k).len(),
            _ => self.package_entry_count(),
        };
        let step = if k == 2 { 5.0 } else { 3.0 };
        let first = &mut self.settings_page.pk3_first[k];
        let max = total.saturating_sub(visible);
        *first = (*first as isize - (notches * step).round() as isize).clamp(0, max as isize) as usize;
        self.publish_ui();
    }

    pub(super) fn apply_packages_setting(&mut self, id: PackagesId, value: Value) {
        match (id, value) {
            (PackagesId::Toggle(k), Value::Press) => {
                let Some(package) = self.pk3_manager_packages.get(k) else { return };
                let path = package.path.clone();
                if !self.pk3_manager_disabled.remove(&path) && !package.stock {
                    self.pk3_manager_disabled.insert(path);
                }
            }
            (PackagesId::Inspect(k), Value::Press) => {
                if let Some(path) = self.pk3_manager_packages.get(k).map(|p| p.path.clone()) {
                    self.pk3_manager_select(&path);
                }
            }
            (PackagesId::Rescan, Value::Press) => {
                self.pk3_manager_loaded = false;
                self.pk3_manager_inventory();
            }
            (PackagesId::Revert, Value::Press) => {
                self.pk3_manager_disabled = jka_assets::pk3::disabled_package_paths();
            }
            (PackagesId::Apply, Value::Press) => self.apply_package_changes(),
            _ => {}
        }
        self.publish_ui();
    }

    pub(super) fn apply_packages_text(&mut self, id: PackagesId, text: &str) {
        match id {
            PackagesId::Filter => {
                self.pk3_manager_search = text.to_owned();
                self.settings_page.pk3_first[0] = 0;
                self.settings_page.pk3_first[1] = 0;
            }
            PackagesId::EntriesFilter => {
                self.pk3_manager_entries_search = text.to_owned();
                self.settings_page.pk3_first[2] = 0;
            }
            _ => {}
        }
        if let Some(editing) = self.settings_page.text.as_mut().filter(|e| e.id == Id::Packages(id)) {
            if editing.text != text {
                editing.text = text.to_owned();
                editing.edit = FieldEdit::at_end(text);
            }
        }
        self.publish_ui();
    }

    /// Write the staged package list, then fs_rebuild (any package newly
    /// disabled) or fs_restart. A failed rebuild restores the applied list.
    fn apply_package_changes(&mut self) {
        let applied = jka_assets::pk3::disabled_package_paths();
        if self.pk3_manager_disabled == applied {
            return;
        }
        let needs_rebuild = pk3_apply_needs_rebuild(&applied, &self.pk3_manager_disabled);
        let pending = self.pk3_manager_disabled.clone();
        match jka_assets::pk3::apply_disabled_packages(&self.base, self.game.as_deref(), &pending) {
            Ok(()) => {
                let refresh = if needs_rebuild {
                    self.rebuild_filesystem()
                } else {
                    self.restart_filesystem();
                    Ok(())
                };
                self.pk3_manager_status = Some(match refresh {
                    Ok(()) if needs_rebuild => {
                        "Applied. Full CGame, sound, world and GPU rebuild requested; network session preserved.".into()
                    }
                    Ok(()) => "Applied. Additive package mounts re-indexed (fs_restart); existing assets retained.".into(),
                    Err(error) => {
                        let rollback = jka_assets::pk3::apply_disabled_packages(&self.base, self.game.as_deref(), &applied);
                        self.restart_filesystem();
                        match rollback {
                            Ok(()) => format!("Could not rebuild; package changes reverted: {error}"),
                            Err(rollback_error) => {
                                format!("Could not rebuild: {error}; also failed to restore package choices: {rollback_error}")
                            }
                        }
                    }
                });
                self.pk3_manager_loaded = false;
                self.pk3_manager_inventory();
            }
            Err(error) => self.pk3_manager_status = Some(format!("Could not apply: {error}")),
        }
    }
}
