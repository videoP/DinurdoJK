//! Small, named, versioned library next to DinurdoJK.cfg. Only explicit Save
//! or Reload touches the filesystem; drawing the selector reads cached names.
use super::Profile;
use std::{collections::BTreeMap, fs, io::{self, Read}, path::PathBuf};

const MAX_PROFILES: usize = 64;
const MAX_BYTES: u64 = 512 * 1024;

#[derive(serde::Serialize, serde::Deserialize)]
struct File {
    version: u32,
    palettes: BTreeMap<String, Profile>,
}

pub(crate) struct Library {
    path: PathBuf,
    palettes: BTreeMap<String, Profile>,
    status: Option<(String, bool)>,
    // Never overwrite a malformed/unreadable existing library.
    writable: bool,
}

fn valid_name(name: &str) -> bool {
    !name.is_empty() && name.chars().count() <= 40 && !name.chars().any(char::is_control)
        && !["Classic", "Celadon"].iter().any(|p| name.eq_ignore_ascii_case(p))
}

impl Library {
    pub(crate) fn load(path: PathBuf) -> Self {
        let mut library = Self { path, palettes: BTreeMap::new(), status: None, writable: false };
        library.reload();
        library
    }

    fn read(&self) -> Result<BTreeMap<String, Profile>, String> {
        let file = match fs::File::open(&self.path) {
            Ok(file) => file,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(BTreeMap::new()),
            Err(e) => return Err(e.to_string()),
        };
        let mut bytes = Vec::new();
        file.take(MAX_BYTES + 1).read_to_end(&mut bytes).map_err(|e| e.to_string())?;
        if bytes.len() as u64 > MAX_BYTES { return Err("Palette library exceeds 512 KiB".into()); }
        let file: File = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
        if file.version != 1 { return Err(format!("Unsupported palette library version {}", file.version)); }
        if file.palettes.len() > MAX_PROFILES || file.palettes.keys().any(|name| !valid_name(name)) {
            return Err("Invalid palette names or too many saved palettes".into());
        }
        Ok(file.palettes)
    }

    pub(crate) fn reload(&mut self) {
        match self.read() {
            Ok(palettes) => {
                self.palettes = palettes;
                self.writable = true;
                self.status = None;
            }
            Err(error) => {
                self.writable = false;
                self.status = Some((format!("Cannot read palette library: {error}. Fix the file and reload before saving."), true));
            }
        }
    }

    pub(crate) fn names(&self) -> impl Iterator<Item = &str> {
        self.palettes.keys().map(String::as_str)
    }

    pub(crate) fn status(&self) -> Option<(&str, bool)> {
        self.status.as_ref().map(|(message, error)| (message.as_str(), *error))
    }

    pub(crate) fn select(&mut self, index: usize) -> Option<Profile> {
        let (name, profile) = self.palettes.iter().nth(index)?;
        self.status = Some((format!("Loaded {name}"), false));
        Some(profile.clone())
    }

    pub(crate) fn save(&mut self, name: &str, profile: Profile) {
        let name = name.trim();
        let result = self.save_inner(name, profile);
        self.status = Some(match result {
            Ok(()) => (format!("Saved {name}"), false),
            Err(error) => (error, true),
        });
    }

    fn save_inner(&mut self, name: &str, profile: Profile) -> Result<(), String> {
        if !self.writable { return Err("Palette library is unreadable. Fix it and reload before saving.".into()); }
        if !valid_name(name) { return Err("Enter a name of 1–40 characters (not Classic or Celadon).".into()); }
        if self.palettes.len() >= MAX_PROFILES && !self.palettes.contains_key(name) {
            return Err("Maximum of 64 saved palettes reached.".into());
        }
        // Save only commits the cached map after successful atomic replacement.
        let mut palettes = self.palettes.clone();
        palettes.insert(name.to_owned(), profile);
        let file = File { version: 1, palettes };
        let bytes = serde_json::to_vec_pretty(&file).map_err(|e| e.to_string())?;
        if bytes.len() as u64 > MAX_BYTES { return Err("Palette library exceeds 512 KiB".into()); }
        if let Some(parent) = self.path.parent() { fs::create_dir_all(parent).map_err(|e| e.to_string())?; }
        jka_assets::persistence::replace_bytes(&self.path, &bytes, true).map_err(|e| format!("Could not save palette library: {e}"))?;
        self.palettes = file.palettes;
        Ok(())
    }
}
