//! Player model downloads from the repository named by `cl_modelRepository`.
//!
//! One worker thread owns all network, hashing and disk work; the main thread
//! only drains its events and publishes validated packs to
//! `jka_assets::downloaded`, which can never replace installed content. The
//! repository address comes from the user's config alone, never from a server.

use crate::{app::{App, RenderCommand}, ui::ModelOffer};
use std::io::Read;
use jka_assets::downloaded::{self, DownloadedPack};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashMap},
    fs,
    path::{Path, PathBuf},
    sync::{mpsc, Arc},
    time::{Duration, Instant},
};

const MAX_MANIFEST_BYTES: usize = 32 << 20;
const MAX_PACKAGE_BYTES: u64 = 128 << 20;
const SESSION_BYTE_CAP: u64 = 1 << 30;
const CACHE_BYTE_CAP: u64 = 4 << 30;
const MAX_ICON_BUNDLE: u64 = 32 << 20;
const MAX_ICON: u64 = 64 << 10;
const MAX_PENDING: usize = 32;
const MANIFEST_REFRESH: Duration = Duration::from_secs(300);
const SCAN_INTERVAL: Duration = Duration::from_secs(1);
const TIMEOUT_MS: i32 = 30_000;
const CLIENT_SLOTS: usize = 32;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app) struct RemoteModel {
    file: String,
    sha256: String,
    pub(in crate::app) size: u64,
    /// Display name (empty when the pack has none) and `jka`, `jk2`,
    /// `unreal` or `source`.
    pub(in crate::app) title: String,
    pub(in crate::app) kind: String,
}

/// One zip of menu icons named `<model>.jpg`.
#[derive(Clone, Debug, PartialEq, Eq)]
struct IconBundle {
    file: String,
    sha256: String,
    size: u64,
}

#[derive(Clone, Debug, Default)]
struct Catalog {
    models: BTreeMap<String, RemoteModel>,
    icons: Vec<IconBundle>,
}

fn valid_hash(sha256: &str) -> bool {
    sha256.len() == 64 && sha256.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

impl IconBundle {
    fn from_json(value: &serde_json::Value) -> Option<Self> {
        let file = value.get("file")?.as_str()?;
        let sha256 = value.get("sha256")?.as_str()?;
        let size = value.get("size")?.as_u64()?;
        let number = file.strip_prefix("icons")?.strip_suffix(".zip")?;
        (!number.is_empty() && number.len() <= 3 && number.bytes().all(|b| b.is_ascii_digit())
            && valid_hash(sha256) && (1..=MAX_ICON_BUNDLE).contains(&size)
            && value.get("url")?.as_str()? == format!("/v1/icons/{file}"))
            .then(|| Self { file: file.to_owned(), sha256: sha256.to_owned(), size })
    }
}

impl RemoteModel {
    fn url_path(&self) -> String {
        format!("/v1/models/{}", self.file)
    }

    fn from_json(id: &str, value: &serde_json::Value) -> Option<Self> {
        let file = value.get("file")?.as_str()?;
        let sha256 = value.get("sha256")?.as_str()?;
        let size = value.get("size")?.as_u64()?;
        let stem = file.strip_prefix("model")?;
        let stem = stem.strip_suffix(".pk3").or_else(|| stem.strip_suffix(".pk4"))?;
        (downloaded::valid_model_id(id)
            && stem.eq_ignore_ascii_case(id)
            && valid_hash(sha256)
            && size > 0)
            .then(|| {
                let text = |name: &str, limit: usize| -> String {
                    value.get(name).and_then(|v| v.as_str()).unwrap_or_default()
                        .chars().filter(|c| !c.is_control()).take(limit).collect()
                };
                Self { file: file.to_owned(), sha256: sha256.to_owned(), size,
                    title: text("title", 64), kind: text("type", 12) }
            })
    }

    fn to_json(&self) -> serde_json::Value {
        serde_json::json!({ "file": self.file, "sha256": self.sha256, "size": self.size,
            "title": self.title, "type": self.kind })
    }
}

fn parse_manifest(bytes: &[u8]) -> Result<Catalog, String> {
    let root: serde_json::Value = serde_json::from_slice(bytes).map_err(|e| format!("invalid manifest: {e}"))?;
    if root.get("schema_version").and_then(|v| v.as_u64()) != Some(2) {
        return Err("unsupported manifest version".into());
    }
    let models = root.get("models").and_then(|v| v.as_object()).ok_or("manifest has no model list")?;
    let models = models.iter().map(|(id, value)| {
        let model = RemoteModel::from_json(id, value)
            .filter(|model| value.get("url").and_then(|v| v.as_str()) == Some(model.url_path().as_str()))
            .ok_or_else(|| format!("invalid manifest entry {id:?}"))?;
        Ok::<_, String>((id.clone(), model))
    }).collect::<Result<_, _>>()?;
    let icons = root.get("icons").and_then(|v| v.as_array()).map_or(Ok(Vec::new()), |list| {
        list.iter().take(64).map(|value| IconBundle::from_json(value).ok_or("invalid icon bundle in manifest")).collect()
    })?;
    Ok(Catalog { models, icons })
}

/// HTTPS anywhere, plain HTTP only to this machine.
fn normalize_origin(value: &str) -> Result<String, String> {
    let value = value.trim().trim_end_matches('/');
    let local = ["http://127.0.0.1", "http://localhost"].iter().any(|prefix| {
        value.strip_prefix(prefix).is_some_and(|rest| rest.is_empty() || rest.starts_with([':', '/']))
    });
    if !(value.starts_with("https://") && value.len() > 8 || local)
        || value.contains(['?', '#', '@', '\\', ' ', '"'])
    {
        return Err("cl_modelRepository must be an https:// address (http:// only for 127.0.0.1/localhost)".into());
    }
    Ok(value.to_owned())
}

enum Job {
    Refresh,
    Fetch(String),
    Remove(String),
    /// Bring the menu icons up to date with the current list.
    Icons,
}

enum Event {
    Catalog(BTreeMap<String, RemoteModel>),
    Removed(String),
    Icons,
    Pack { pack: Arc<DownloadedPack>, sha256: String, downloaded: Option<u64> },
    Failed { model: String, error: String },
    Notice(String),
}

struct Worker {
    origin: String,
    directory: PathBuf,
    catalog: BTreeMap<String, RemoteModel>,
    icon_list: Vec<IconBundle>,
    /// The bundles behind the icons currently published, once any were asked for.
    icons_shown: Option<Vec<IconBundle>>,
    cached: BTreeMap<String, RemoteModel>,
    /// ETag of the manifest behind `catalog`: the quoted SHA-256 of its bytes.
    manifest_tag: Option<String>,
    session_bytes: u64,
    events: mpsc::Sender<Event>,
}

/// `None` means HTTP 304: the copy named by `if_none_match` is still current.
fn get(url: &str, if_none_match: Option<&str>, max_bytes: usize) -> Result<Option<Vec<u8>>, String> {
    use jka_client_services::chat_translation::http;
    let headers: Vec<(&str, &str)> = if_none_match.map(|tag| ("If-None-Match", tag)).into_iter().collect();
    let send = || http::request("GET", url, &headers, &[], TIMEOUT_MS, max_bytes);
    let mut response = send()?;
    // The server's Retry-After is 15 s. Blocking is fine: this is the only worker.
    for _ in 0..4 {
        if response.status != 429 {
            break;
        }
        std::thread::sleep(Duration::from_secs(15));
        response = send()?;
    }
    match response.status {
        200 => Ok(Some(response.body)),
        304 if if_none_match.is_some() => Ok(None),
        status => Err(format!("repository answered HTTP {status}")),
    }
}

/// Collect the `<model>.jpg` members of an icon bundle.
fn read_icons(bytes: &[u8], icons: &mut std::collections::HashMap<String, Arc<[u8]>>) -> Result<(), String> {
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|e| e.to_string())?;
    for index in 0..archive.len().min(20_000) {
        let entry = archive.by_index(index).map_err(|e| e.to_string())?;
        let Some(model) = entry.name().strip_suffix(".jpg").filter(|id| downloaded::valid_model_id(id)) else { continue };
        let model = model.to_owned();
        let mut data = Vec::new();
        entry.take(MAX_ICON + 1).read_to_end(&mut data).map_err(|e| e.to_string())?;
        if data.len() as u64 <= MAX_ICON {
            icons.insert(model, data.into());
        }
    }
    Ok(())
}

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|byte| format!("{byte:02x}")).collect()
}

fn etag_of(bytes: &[u8]) -> String {
    format!("\"{}\"", sha256_hex(bytes))
}

/// Windows can refuse while the game happens to be reading the old file.
fn rename_over(from: &Path, to: &Path) -> Result<(), String> {
    let mut result = fs::rename(from, to);
    for _ in 0..20 {
        if result.is_ok() {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
        result = fs::rename(from, to);
    }
    result.map_err(|e| format!("{}: {e}", to.display()))
}

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    jka_assets::persistence::replace_bytes(path, bytes, true).map_err(|e| format!("{}: {e}", path.display()))
}

impl Worker {
    fn package_path(&self, model: &RemoteModel) -> PathBuf {
        self.directory.join(&model.file)
    }

    /// Cached packs stay usable offline, but only for the repository they came from.
    fn load_cache(&mut self) {
        let Ok(bytes) = fs::read(self.directory.join("index.json")) else { return };
        let Ok(index) = serde_json::from_slice::<serde_json::Value>(&bytes) else { return };
        if index.get("origin").and_then(|v| v.as_str()) != Some(self.origin.as_str()) {
            return;
        }
        let Some(packages) = index.get("packages").and_then(|v| v.as_object()) else { return };
        for (id, value) in packages {
            let Some(model) = RemoteModel::from_json(id, value) else { continue };
            let path = self.package_path(&model);
            let intact = fs::read(&path).is_ok_and(|bytes| {
                bytes.len() as u64 == model.size && sha256_hex(&bytes) == model.sha256
            });
            if !intact {
                continue;
            }
            match downloaded::inspect(&path, id) {
                Ok(pack) => {
                    let sha256 = model.sha256.clone();
                    self.cached.insert(id.clone(), model);
                    let _ = self.events.send(Event::Pack { pack: Arc::new(pack), sha256, downloaded: None });
                }
                Err(error) => {
                    let _ = self.events.send(Event::Notice(format!("ignoring cached {id}: {error}")));
                }
            }
        }
        if let Ok(bytes) = fs::read(self.directory.join("manifest.json")) {
            if let Ok(catalog) = parse_manifest(&bytes) {
                self.manifest_tag = Some(etag_of(&bytes));
                self.adopt(catalog);
            }
        }
    }

    fn adopt(&mut self, catalog: Catalog) {
        self.catalog = catalog.models;
        self.icon_list = catalog.icons;
        let _ = self.events.send(Event::Catalog(self.catalog.clone()));
    }

    /// Download the bundles we lack (kept between runs) and publish their icons.
    fn load_icons(&mut self) {
        if self.icons_shown.as_ref() == Some(&self.icon_list) {
            return;
        }
        let folder = self.directory.join("icons");
        let mut icons = std::collections::HashMap::new();
        let mut complete = true;
        for bundle in &self.icon_list {
            let path = folder.join(&bundle.file);
            let intact = |bytes: &[u8]| bytes.len() as u64 == bundle.size && sha256_hex(bytes) == bundle.sha256;
            let bytes = match fs::read(&path).ok().filter(|bytes| intact(bytes)) {
                Some(bytes) => Ok(bytes),
                None => get(&format!("{}/v1/icons/{}", self.origin, bundle.file), None, bundle.size as usize)
                    .and_then(|body| body.ok_or_else(|| "repository sent no content".to_owned()))
                    .and_then(|body| {
                        if !intact(&body) {
                            return Err("icons do not match the manifest checksum".into());
                        }
                        write_atomic(&path, &body)?;
                        Ok(body)
                    }),
            };
            if let Err(error) = bytes.and_then(|bytes| read_icons(&bytes, &mut icons)) {
                complete = false;
                let _ = self.events.send(Event::Notice(format!("icons {}: {error}", bundle.file)));
            }
        }
        downloaded::set_repository_icons(icons);
        // A failed bundle is retried the next time icons are asked for.
        self.icons_shown = complete.then(|| self.icon_list.clone());
        let _ = self.events.send(Event::Icons);
    }

    fn remove(&mut self, id: &str) -> Result<(), String> {
        let Some(model) = self.cached.remove(id) else { return Ok(()) };
        self.save_index()?;
        let path = self.package_path(&model);
        match fs::remove_file(&path) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(format!("{}: {error}", path.display())),
            _ => Ok(()),
        }
    }

    fn save_index(&self) -> Result<(), String> {
        let packages: serde_json::Map<String, serde_json::Value> =
            self.cached.iter().map(|(id, model)| (id.clone(), model.to_json())).collect();
        let index = serde_json::json!({ "origin": self.origin, "packages": packages });
        write_atomic(&self.directory.join("index.json"), index.to_string().as_bytes())
    }

    fn refresh(&mut self) {
        let url = format!("{}/v1/manifest.json", self.origin);
        let result = get(&url, self.manifest_tag.as_deref(), MAX_MANIFEST_BYTES).and_then(|body| {
            body.map(|bytes| parse_manifest(&bytes).map(|catalog| (bytes, catalog))).transpose()
        });
        match result {
            Ok(None) => {}
            Ok(Some((bytes, catalog))) => {
                // Written with the index so a cached manifest always names its origin.
                if let Err(error) = write_atomic(&self.directory.join("manifest.json"), &bytes)
                    .and_then(|()| self.save_index())
                {
                    let _ = self.events.send(Event::Notice(error));
                }
                self.manifest_tag = Some(etag_of(&bytes));
                self.adopt(catalog);
                if self.icons_shown.is_some() {
                    self.load_icons();
                }
            }
            Err(error) => {
                let _ = self.events.send(Event::Notice(format!("repository unavailable: {error}")));
            }
        }
    }

    /// Our list may be older than the repository. If a download fails and the
    /// list has since changed for this model, try the new version.
    fn fetch_listed(&mut self, id: &str) -> Result<(DownloadedPack, String, u64), String> {
        let tried = self.catalog.get(id).map(|model| model.sha256.clone());
        self.fetch(id).or_else(|error| {
            self.refresh();
            if self.catalog.get(id).map(|model| &model.sha256) == tried.as_ref() {
                return Err(error);
            }
            self.fetch(id)
        })
    }

    /// Returns the new pack with its hash and size.
    fn fetch(&mut self, id: &str) -> Result<(DownloadedPack, String, u64), String> {
        let model = self.catalog.get(id).cloned().ok_or("not in the repository")?;
        if model.size > MAX_PACKAGE_BYTES {
            return Err("package is larger than the client accepts".into());
        }
        if self.session_bytes + model.size > SESSION_BYTE_CAP {
            return Err("download limit for this session reached".into());
        }
        let cached: u64 = self.cached.iter().filter(|(name, _)| name.as_str() != id).map(|(_, m)| m.size).sum();
        if cached + model.size > CACHE_BYTE_CAP {
            return Err(format!("model cache is full; clear {}", self.directory.display()));
        }
        self.session_bytes += model.size;
        let bytes = get(&format!("{}{}", self.origin, model.url_path()), None, model.size as usize)?
            .ok_or("repository sent no content")?;
        if bytes.len() as u64 != model.size || sha256_hex(&bytes) != model.sha256 {
            return Err("download does not match the manifest checksum".into());
        }
        let path = self.package_path(&model);
        // Validated beside the final name: an old copy stays until this passes.
        let staged = path.with_extension("part");
        write_atomic(&staged, &bytes)?;
        let installed = downloaded::inspect(&staged, id).and_then(|_| rename_over(&staged, &path));
        if installed.is_err() {
            let _ = fs::remove_file(&staged);
        }
        installed?;
        let pack = downloaded::inspect(&path, id)?;
        let (sha256, size) = (model.sha256.clone(), model.size);
        if let Some(old) = self.cached.insert(id.to_owned(), model) {
            // An update that changed the file name (pk3 <-> pk4) leaves no copy behind.
            if self.package_path(&old) != path {
                let _ = fs::remove_file(self.package_path(&old));
            }
        }
        self.save_index()?;
        Ok((pack, sha256, size))
    }

    fn run(mut self, jobs: mpsc::Receiver<Job>) {
        self.load_cache();
        self.refresh();
        while let Ok(job) = jobs.recv() {
            match job {
                Job::Refresh => self.refresh(),
                Job::Icons => self.load_icons(),
                Job::Remove(id) => {
                    let event = match self.remove(&id) {
                        Ok(()) => Event::Removed(id),
                        Err(error) => Event::Notice(error),
                    };
                    if self.events.send(event).is_err() {
                        break;
                    }
                }
                Job::Fetch(id) => {
                    let event = match self.fetch_listed(&id) {
                        Ok((pack, sha256, size)) => Event::Pack { pack: Arc::new(pack), sha256, downloaded: Some(size) },
                        Err(error) => Event::Failed { model: id, error },
                    };
                    if self.events.send(event).is_err() {
                        break;
                    }
                }
            }
        }
    }
}

#[derive(Default)]
pub(in crate::app) struct ModelDownloads {
    /// The `cl_modelRepository` text this state was built from.
    configured: String,
    worker: Option<(mpsc::Sender<Job>, mpsc::Receiver<Event>)>,
    catalog: BTreeMap<String, RemoteModel>,
    /// Bumped when the list or what we hold of it changes.
    revision: u64,
    /// The download menu is open and wants icons and a current list.
    browsing: bool,
    /// Last message from the worker, shown in the download menu.
    status: String,
    packs: BTreeMap<String, Arc<DownloadedPack>>,
    /// Hash of the package behind each entry of `packs`.
    versions: HashMap<String, String>,
    /// Requested model -> still in flight (`false` once it failed).
    requests: HashMap<String, bool>,
    last_refresh: Option<Instant>,
    next_scan: Option<Instant>,
}

impl ModelDownloads {
    fn publish_layer(&self) {
        downloaded::set_active(self.packs.values().cloned().collect());
    }

    /// What the repository holds for `id`: a model we lack, a newer version of
    /// a cached one, or a transfer already under way.
    fn offer(&self, id: &str) -> Option<ModelOffer> {
        if self.pending(id) {
            return Some(ModelOffer::Downloading);
        }
        let remote = self.catalog.get(id)?;
        match self.versions.get(id) {
            None => Some(ModelOffer::Download),
            Some(cached) => (*cached != remote.sha256).then_some(ModelOffer::Update),
        }
    }

    pub(in crate::app) fn catalog(&self) -> &BTreeMap<String, RemoteModel> {
        &self.catalog
    }

    pub(in crate::app) fn revision(&self) -> u64 {
        self.revision
    }

    pub(in crate::app) fn status(&self) -> &str {
        &self.status
    }

    pub(in crate::app) fn configured(&self) -> bool {
        self.worker.is_some()
    }

    /// Whether `id` is served from the download cache, and the size of that.
    pub(in crate::app) fn is_downloaded(&self, id: &str) -> bool {
        self.packs.contains_key(id)
    }

    pub(in crate::app) fn offer_for(&self, id: &str) -> Option<ModelOffer> {
        self.offer(id)
    }

    fn pending(&self, id: &str) -> bool {
        self.requests.get(id) == Some(&true)
    }
}

impl App {
    /// Repository id of the model `client` asks for, when it is not installed.
    fn missing_model_of(&self, client: i32) -> Option<String> {
        let session = self.game_session.as_ref()?;
        let info = session.client_game.client_info(usize::try_from(client).ok()?, &session.siege_classes)?;
        let id = info.model_name.to_ascii_lowercase();
        (downloaded::valid_model_id(&id) && !session.player_presenter.model_installed(&id)).then_some(id)
    }

    /// Scoreboard state for one row. Models served from the cache are still
    /// "missing", which is how their updates are offered.
    pub(in crate::app) fn model_download_state(&self, client: i32) -> Option<ModelOffer> {
        if self.model_downloads.worker.is_none() {
            return None;
        }
        self.model_downloads.offer(&self.missing_model_of(client)?)
    }

    pub(in crate::app) fn download_model_of(&mut self, client: i32) {
        if let Some(id) = self.missing_model_of(client) {
            self.request_model_download(id);
        }
    }

    pub(in crate::app) fn request_model_download(&mut self, id: String) {
        let downloads = &mut self.model_downloads;
        if !matches!(downloads.offer(&id), Some(ModelOffer::Download | ModelOffer::Update))
            || downloads.requests.values().filter(|busy| **busy).count() >= MAX_PENDING {
            return;
        }
        let Some((jobs, _)) = downloads.worker.as_ref() else { return };
        if jobs.send(Job::Fetch(id.clone())).is_ok() {
            let size = downloads.catalog.get(&id).map_or(0, |model| model.size);
            downloads.requests.insert(id.clone(), true);
            downloads.revision += 1;
            self.push_console_line(format!("^5Models:^7 downloading {id} ({:.1} MB)", size as f64 / 1_048_576.0));
        }
    }

    pub(in crate::app) fn remove_downloaded_model(&mut self, id: &str) {
        if let Some((jobs, _)) = self.model_downloads.worker.as_ref() {
            let _ = jobs.send(Job::Remove(id.to_owned()));
        }
    }

    /// The download menu opened or closed.
    pub(in crate::app) fn set_model_browsing(&mut self, browsing: bool) {
        if self.model_downloads.browsing == browsing {
            return;
        }
        self.model_downloads.browsing = browsing;
        if browsing {
            if let Some((jobs, _)) = self.model_downloads.worker.as_ref() {
                let _ = jobs.send(Job::Refresh);
                let _ = jobs.send(Job::Icons);
                self.model_downloads.last_refresh = Some(Instant::now());
            }
        }
    }

    /// Ask again for a current list and any missing icons.
    pub(in crate::app) fn refresh_model_catalog(&mut self) {
        self.model_downloads.browsing = false;
        self.model_downloads.requests.retain(|_, busy| *busy);
        self.model_downloads.status.clear();
        self.set_model_browsing(true);
    }

    fn configure_model_downloads(&mut self) {
        let configured = self.network.model_repository.clone();
        let had_packs = !self.model_downloads.packs.is_empty();
        let revision = self.model_downloads.revision + 1;
        self.model_downloads = ModelDownloads { configured: configured.clone(), revision, ..ModelDownloads::default() };
        downloaded::set_repository_icons(HashMap::new());
        if had_packs {
            self.model_downloads.publish_layer();
        }
        if configured.trim().is_empty() {
            return;
        }
        let origin = match normalize_origin(&configured) {
            Ok(origin) => origin,
            Err(error) => {
                self.push_console_line(format!("^3Models:^7 {error}"));
                return;
            }
        };
        let (jobs, job_receiver) = mpsc::channel();
        let (events, event_receiver) = mpsc::channel();
        let worker = Worker {
            origin,
            directory: jka_assets::pk3::dinurdojk_directory(&self.base).join("downloaded_models"),
            catalog: BTreeMap::new(),
            icon_list: Vec::new(),
            icons_shown: None,
            cached: BTreeMap::new(),
            manifest_tag: None,
            session_bytes: 0,
            events,
        };
        match std::thread::Builder::new().name("jka-model-download".into()).spawn(move || worker.run(job_receiver)) {
            Ok(_) => {
                self.model_downloads.worker = Some((jobs, event_receiver));
                self.model_downloads.last_refresh = Some(Instant::now());
            }
            Err(error) => self.push_console_line(format!("^3Models:^7 cannot start the download worker: {error}")),
        }
    }

    /// Per tick: apply worker results and, when enabled, queue missing models.
    /// True when the visible scoreboard should be republished.
    pub(in crate::app) fn tick_model_downloads(&mut self, now: Instant) -> bool {
        if self.model_downloads.configured != self.network.model_repository {
            self.configure_model_downloads();
        }
        let browsing = self.native_downloads_visible() && self.native_settings_visible();
        self.set_model_browsing(browsing);
        let Some((_, events)) = self.model_downloads.worker.as_ref() else { return false };
        let events: Vec<Event> = events.try_iter().take(16).collect();
        let changed = !events.is_empty();
        let mut new_packs = false;
        let mut replaced = false;
        let mut new_icons = false;
        for event in events {
            match event {
                Event::Catalog(catalog) => {
                    self.model_downloads.catalog = catalog;
                    self.model_downloads.status.clear();
                }
                Event::Icons => new_icons = true,
                Event::Removed(id) => {
                    if self.model_downloads.packs.remove(&id).is_some() {
                        self.model_downloads.versions.remove(&id);
                        self.model_downloads.requests.remove(&id);
                        (new_packs, replaced) = (true, true);
                        self.push_console_line(format!("^2Models:^7 removed {id}"));
                    }
                }
                Event::Pack { pack, sha256, downloaded } => {
                    let id = pack.model.clone();
                    self.model_downloads.requests.remove(&id);
                    self.model_downloads.versions.insert(id.clone(), sha256);
                    let update = self.model_downloads.packs.insert(id.clone(), pack).is_some();
                    new_packs = true;
                    replaced |= update;
                    if downloaded.is_some() {
                        let state = if update { "was updated" } else { "is ready" };
                        self.push_console_line(format!("^2Models:^7 {id} {state}"));
                    }
                }
                Event::Failed { model, error } => {
                    self.model_downloads.status = format!("{model}: {error}");
                    self.push_console_line(format!("^3Models:^7 {model}: {error}"));
                    self.model_downloads.requests.insert(model, false);
                }
                Event::Notice(message) => {
                    self.model_downloads.status = message.clone();
                    self.push_console_line(format!("^3Models:^7 {message}"));
                }
            }
        }
        if changed {
            self.model_downloads.revision += 1;
        }
        if new_packs {
            self.model_downloads.publish_layer();
            self.adopt_downloaded_models(replaced);
            // The profile page lists downloaded models too.
            self.profile_catalog_loaded = false;
        }
        if new_icons && !new_packs {
            self.render_command(RenderCommand::ReloadAvatars);
        }
        if self.model_downloads.next_scan.is_none_or(|due| now >= due) {
            self.model_downloads.next_scan = Some(now + SCAN_INTERVAL);
            // With cached models, keep checking so the scoreboard can flag updates.
            let wanted = self.network.model_auto_download
                || !self.model_downloads.packs.is_empty()
                || self.model_downloads.browsing
                || self.scoreboard_cursor_active();
            // Never in the middle of play: an overdue check waits for a menu.
            let in_menu = self.front_end
                || matches!(self.egui_display_overlay(), crate::app::OverlayMode::Game | crate::app::OverlayMode::Video)
                || self.scoreboard_cursor_active();
            if wanted && in_menu && self.model_downloads.last_refresh.is_none_or(|at| now.duration_since(at) >= MANIFEST_REFRESH) {
                if let Some((jobs, _)) = self.model_downloads.worker.as_ref() {
                    let _ = jobs.send(Job::Refresh);
                    self.model_downloads.last_refresh = Some(now);
                }
            }
            if self.network.model_auto_download {
                for client in 0..CLIENT_SLOTS as i32 {
                    let Some(id) = self.missing_model_of(client) else { continue };
                    // Only missing models: updates and retries are the player's
                    // choice, made on the scoreboard.
                    if !self.model_downloads.packs.contains_key(&id)
                        && !self.model_downloads.requests.contains_key(&id)
                    {
                        self.request_model_download(id);
                    }
                }
            }
        }
        changed
    }

    /// Retry registrations that failed before the packs arrived, and rebuild
    /// player models if a pack `replaced` an older one, without touching the
    /// renderer, the map or the session.
    fn adopt_downloaded_models(&mut self, replaced: bool) {
        let mut errors = Vec::new();
        if let Some(presenter) = self.local_player_presenter.as_mut() {
            errors.extend(presenter.adopt_downloaded_models(replaced).err());
        }
        if let Some(presenter) = self.asset_preview_entity_presenter.as_mut() {
            errors.extend(presenter.adopt_downloaded_models(replaced).err());
        }
        if let Some(session) = self.game_session.as_mut() {
            errors.extend(session.player_presenter.adopt_downloaded_models(replaced).err());
            errors.extend(session.entity_presenter.adopt_downloaded_models(replaced).err());
            if let Some(sound) = session.sound_presenter.as_mut() {
                errors.extend(sound.retry_failed_assets().err());
            }
        }
        self.local_cgame_prep = None;
        if let Some(prepared) = self.live_cgame_prepared.as_mut() {
            errors.extend(prepared.player_presenter.adopt_downloaded_models(replaced).err());
            errors.extend(prepared.entity_presenter.adopt_downloaded_models(replaced).err());
        }
        for error in errors {
            self.push_console_line(format!("^3Models:^7 {error}"));
        }
        self.render_command(RenderCommand::ReloadEnemyIconShaders);
        self.render_command(RenderCommand::ReloadAvatars);
    }
}
