//! Setup > Video > Looks & profiles, natively: saved environment looks and
//! per-map defaults (egui `egui_environment_looks`).
use super::video::{act, act_text};
use super::{Rows, Value};
use crate::app::App;
use crate::ui::kit::Tone;

impl App {
    /// Profiles sorted as the egui picker shows them: this map's first, then
    /// by name. (id, name, origin map)
    fn sorted_relighting_profiles(&self) -> Vec<(u64, String, Option<String>)> {
        let state = &self.relighting_profiles;
        let Some(library) = state.library.as_ref() else { return Vec::new() };
        let mut profiles: Vec<_> = library.profiles.iter()
            .map(|(id, profile)| (*id, profile.name.clone(), profile.map.clone()))
            .collect();
        profiles.sort_by(|a, b| {
            let local_a = a.2.is_some() && a.2 == state.map;
            let local_b = b.2.is_some() && b.2 == state.map;
            local_b.cmp(&local_a).then_with(|| a.1.to_lowercase().cmp(&b.1.to_lowercase()))
        });
        profiles
    }

    /// Run a profile action; failures go to the page's status line.
    fn relighting_profile_action(&mut self, action: impl FnOnce(&mut App) -> Result<(), String>) {
        if let Err(error) = action(self) {
            self.relighting_profiles.status = error;
        }
    }

    /// Per-frame upkeep the egui page did while drawing: the profile
    /// library is read lazily.
    pub(super) fn tick_environment_looks(&mut self) {
        if self.render_studio.graphics_gameplay.is_none() && self.relighting_profiles.read_error.is_none() {
            self.ensure_relighting_profiles();
        }
    }

    pub(super) fn looks_rows(&self, rows: &mut Rows) -> (String, String) {
        let title = ("Looks & profiles".to_owned(),
            "Save and load complete sky, atmosphere and lighting looks, with optional per-map defaults.".to_owned());
        rows.section("Saved environment looks");
        rows.note("Sky, sun/moon, clouds and relighting together, including the Baked/Realtime choice and sun time locks.", Tone::Faint);
        rows.note("Stored in DinurdoJK/light_profiles; per-map defaults work across mods. Other video settings are untouched.", Tone::Dim);
        if self.render_studio.graphics_gameplay.is_some() {
            rows.note("Render Studio uses its own graphics profiles. Leave the workspace to manage gameplay relighting profiles.", Tone::Dim);
            return title;
        }
        let state = &self.relighting_profiles;
        if let Some(error) = &state.read_error {
            rows.note(error, Tone::Warning);
            rows.buttons("", &[(act(|app, _| {
                app.relighting_profiles.read_error = None;
                app.ensure_relighting_profiles();
            }).into(), "Retry reading profiles", false)]);
            return title;
        }
        if state.library.is_none() {
            rows.note("Reading profiles...", Tone::Dim);
            return title;
        }
        let profiles = self.sorted_relighting_profiles();
        let map = state.map.clone();
        let labels: Vec<String> = profiles.iter().map(|(_, name, origin)| match origin {
            Some(origin) if Some(origin) == map.as_ref() => format!("{name}  ·  this map"),
            Some(origin) => format!("{name}  ·  {origin}"),
            None => format!("{name}  ·  any map"),
        }).collect();
        let label_refs: Vec<&str> = labels.iter().map(String::as_str).collect();
        let selected = state.selected;
        let active = state.active;
        let default = map.as_ref().and_then(|map| state.library.as_ref()?.map_defaults.get(map)).copied();
        rows.dropdown(act(|app, value| if let Value::Index(k) = value {
                if let Some((id, name, _)) = app.sorted_relighting_profiles().into_iter().nth(k) {
                    let state = &mut app.relighting_profiles;
                    state.selected = Some(id);
                    state.delete_pending = false;
                    state.name_input = name;
                }
            }),
            "Profile", "The look to load, save, rename or delete.",
            "", &label_refs, profiles.iter().position(|p| Some(p.0) == selected).unwrap_or(usize::MAX));
        rows.buttons("Load the selected look, save over the active one, or revert to its saved settings.", &[
            (act(|app, _| if let Some(id) = app.relighting_profiles.selected {
                app.relighting_profile_action(|app| app.load_relighting_profile(id));
            }).into(), "Load", true),
            (act(|app, _| app.relighting_profile_action(|app| app.save_relighting_profile(false))).into(), "Save", false),
            (act(|app, _| if let Some(id) = app.relighting_profiles.active {
                app.relighting_profile_action(|app| app.load_relighting_profile(id));
            }).into(), "Revert", false),
        ]);
        rows.button_enabled(0, selected.is_some());
        rows.button_enabled(1, active.is_some() && active == selected);
        rows.button_enabled(2, active.is_some());
        if let Some((_, name, _)) = profiles.iter().find(|p| Some(p.0) == active) {
            let modified = if self.relighting_profile_modified() { " · Modified" } else { "" };
            rows.note(&format!("Active: {name}{modified}"), Tone::Dim);
        }
        rows.text(act_text(|app, text| {
                app.relighting_profiles.name_input = text.chars().take(80).collect();
            }),
            "Name", "Name for Save as and Rename. Up to 80 characters.",
            "", &state.name_input, "Warm sunset", None, false);
        rows.current_last(&state.name_input);
        rows.buttons("Save the current look as a new profile, rename the selected one, or delete it.", &[
            (act(|app, _| app.relighting_profile_action(|app| app.save_relighting_profile(true))).into(), "Save as", false),
            (act(|app, _| if let Some(id) = app.relighting_profiles.selected {
                app.relighting_profile_action(|app| app.rename_relighting_profile(id));
            }).into(), "Rename", false),
            (act(|app, _| app.relighting_profiles.delete_pending = true).into(), "Delete", false),
        ]);
        rows.button_enabled(1, selected.is_some());
        rows.button_enabled(2, selected.is_some());
        if state.delete_pending {
            rows.buttons("Delete this profile and its map defaults?", &[
                (act(|app, _| if let Some(id) = app.relighting_profiles.selected {
                    app.relighting_profile_action(|app| app.delete_relighting_profile(id));
                }).into(), "Confirm delete", true),
                (act(|app, _| app.relighting_profiles.delete_pending = false).into(), "Cancel", false),
            ]);
        }
        if let Some(map) = &map {
            rows.note(&format!("Map: {map}"), Tone::Dim);
            rows.switch(act(|app, value| if let Value::Bool(on) = value {
                    let selected = app.relighting_profiles.selected;
                    app.relighting_profile_action(|app| app.set_relighting_map_default(if on { selected } else { None }));
                }),
                "Load automatically on this map", "Loads the selected profile whenever this map starts.",
                "", selected.is_some() && default == selected);
            rows.disable_last(selected.is_none());
            if let Some((_, name, _)) = profiles.iter().find(|p| Some(p.0) == default) {
                rows.note(&format!("Map default: {name}"), Tone::Dim);
            }
            if default.is_some() && default != selected {
                rows.buttons("", &[(act(|app, _| app.relighting_profile_action(|app| app.set_relighting_map_default(None))).into(),
                    "Clear map default", false)]);
            }
        } else {
            rows.note("Load a map to assign an automatic profile; profiles can still be saved and loaded manually.", Tone::Dim);
        }
        if self.has_relighting_overlay() {
            rows.buttons("", &[(act(|app, _| app.relighting_profile_action(|app| app.restore_normal_relighting())).into(),
                "Use normal lighting", false)]);
        }
        if !state.status.is_empty() {
            rows.note(&state.status, Tone::Dim);
        }
        rows.note("Looks exclude temporary diagnostics and session-only experiments. Unsaved edits are replaced when you load another look or leave the map.", Tone::Faint);
        title
    }
}
