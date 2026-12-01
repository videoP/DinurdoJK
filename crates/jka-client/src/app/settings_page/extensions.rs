//! Setup > Extensions, natively: explicitly enable local Rhai extensions and
//! create new ones. Scripts are edited outside the game; enabled scripts
//! reload automatically. Neither the UI nor this module runs extension code.
use super::{Id, Rows, Value};
use crate::app::App;
use crate::ui::kit::Tone;
use std::hash::{Hash, Hasher};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::app) enum ExtensionsId {
    NewId,
    Rescan,
    /// Turn extension `k` (index into `extensions.entries`) on or off.
    Enable(usize),
}

impl From<ExtensionsId> for Id {
    fn from(id: ExtensionsId) -> Self {
        Id::Extensions(id)
    }
}

impl App {
    pub(super) fn extensions_rows(&self, rows: &mut Rows) -> (String, String) {
        self.extension_list_rows(rows);
        ("Extensions".to_owned(),
            "Local Rhai scripts that add HUD widgets and game hooks. They are disabled until explicitly enabled; \
             enabled scripts reload automatically when edited."
                .to_owned())
    }

    fn extension_list_rows(&self, rows: &mut Rows) {
        let ext = &self.extensions;
        rows.section("Library");
        rows.status(Id::None, "Local scripts",
            "Loose extension files installed for this client. Game/mod and server-downloaded packages cannot provide extension code.",
            &ext.root().display().to_string(), Tone::Dim);
        rows.status(Id::None, "Local packages",
            "Only PK3 assets in this client-local directory can supply extension code or HUD shaders.",
            &ext.root().parent().unwrap_or(ext.root()).display().to_string(), Tone::Dim);
        rows.status(Id::None, "Enabled list", "Only IDs explicitly enabled here may execute. Stored once per installation.",
            &jka_assets::pk3::dinurdojk_directory(&self.base).join("extensions.json").display().to_string(), Tone::Dim);
        rows.text(ExtensionsId::NewId, "New extension",
            "Create a script folder with this ID. 1 to 48 letters, digits, _ or -.", "",
            &ext.new_id, "my-extension", Some("Create"), false);
        rows.action(ExtensionsId::Rescan, "Rescan",
            "Look for added or removed extensions. Edits to existing files are picked up automatically.",
            "Rescan", false, true);
        if !ext.diagnostic.is_empty() {
            rows.note(&format!("Last message: {}", ext.diagnostic), Tone::Warning);
        }

        rows.section(&format!("Installed  \u{b7}  {}", ext.entries.len()));
        if ext.entries.is_empty() {
            rows.note("No extensions found. Create one above.", Tone::Faint);
        }
        for (k, entry) in ext.entries.iter().enumerate() {
            let state = match &entry.error {
                Some(error) => format!("Error: {}", error.lines().next().unwrap_or_default()),
                None if !entry.enabled => "Disabled".to_owned(),
                None if entry.running => format!("Active, revision {}", entry.revision),
                None => "Enabled".to_owned(),
            };
            let mut help = format!("{state}. ID: {}. Toggle grants or removes permission for this local extension to execute.", entry.id);
            if !entry.hides.is_empty() {
                help.push_str(&format!(" Replaces native HUD: {}.", entry.hides.names().join(", ")));
            }
            if !entry.editable {
                help.push_str(" Packaged script (read-only).");
            }
            rows.switch(ExtensionsId::Enable(k), &entry.name, &help, "", entry.enabled);
        }
    }

    pub(super) fn apply_extensions_setting(&mut self, id: ExtensionsId, value: Value) {
        match (id, value) {
            (ExtensionsId::Rescan, Value::Press) => self.extensions.refresh(),
            (ExtensionsId::Enable(k), Value::Bool(on)) => {
                if let Some(entry) = self.extensions.entries.get(k) {
                    let id = entry.id.clone();
                    self.extensions.enable(&id, on);
                }
            }
            _ => {}
        }
        self.publish_ui();
    }

    pub(super) fn apply_extensions_text(&mut self, id: ExtensionsId, text: &str) {
        if id == ExtensionsId::NewId {
            self.extensions.new_id = text.to_owned();
            self.extensions.create();
            self.publish_ui();
        }
    }

    /// Per frame on the Extensions tab: republish when the worker changed
    /// what the page shows.
    pub(super) fn tick_extensions_page(&mut self) {
        let ext = &self.extensions;
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        for entry in &ext.entries {
            (&entry.id, entry.enabled, entry.running, entry.revision, &entry.error).hash(&mut hasher);
        }
        (&ext.diagnostic, &ext.new_id).hash(&mut hasher);
        let signature = hasher.finish();
        if signature != self.settings_page.ext_signature {
            self.settings_page.ext_signature = signature;
            self.publish_ui();
        }
    }
}
