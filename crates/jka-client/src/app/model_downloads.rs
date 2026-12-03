//! Player model downloads from the repository named by `cl_modelRepository`.
//!
//! One worker thread owns all network, hashing and disk work; the main thread
//! only drains its events and publishes validated packs to
//! `jka_assets::downloaded`, which can never replace installed content. The
//! repository address comes from the user's config alone, never from a server.

use crate::app::{App, RenderCommand};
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
const SESSION_BYTE_CAP: u64 = 256 << 20;
const CACHE_BYTE_CAP: u64 = 2 << 30;
const MAX_PENDING: usize = 32;
const MANIFEST_REFRESH: Duration = Duration::from_secs(300);
const SCAN_INTERVAL: Duration = Duration::from_secs(1);
const TIMEOUT_MS: i32 = 30_000;
const CLIENT_SLOTS: usize = 32;

#[derive(Clone, Debug, PartialEq, Eq)]
struct RemoteModel {
    file: String,
    sha256: String,
    size: u64,
}

impl RemoteModel {
    fn url_path(&self) -> String {
        format!("/v1/models/{}/{}", self.sha256, self.file)
    }

    fn from_json(id: &str, value: &serde_json::Value) -> Option<Self> {
        let file = value.get("file")?.as_str()?;
        let sha256 = value.get("sha256")?.as_str()?;
        let size = value.get("size")?.as_u64()?;
        let stem = file.strip_prefix("model")?.strip_suffix(".pk3")?;
        (downloaded::valid_model_id(id)
            && stem.eq_ignore_ascii_case(id)
            && sha256.len() == 64
            && sha256.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
            && size > 0)
            .then(|| Self { file: file.to_owned(), sha256: sha256.to_owned(), size })
    }

    fn to_json(&self) -> serde_json::Value {
        serde_json::json!({ "file": self.file, "sha256": self.sha256, "size": self.size })
    }
}

fn parse_manifest(bytes: &[u8]) -> Result<BTreeMap<String, RemoteModel>, String> {
    let root: serde_json::Value = serde_json::from_slice(bytes).map_err(|e| format!("invalid manifest: {e}"))?;
    if root.get("schema_version").and_then(|v| v.as_u64()) != Some(1) {
        return Err("unsupported manifest version".into());
    }
    let models = root.get("models").and_then(|v| v.as_object()).ok_or("manifest has no model list")?;
    models.iter().map(|(id, value)| {
        let model = RemoteModel::from_json(id, value)
            .filter(|model| value.get("url").and_then(|v| v.as_str()) == Some(model.url_path().as_str()))
            .ok_or_else(|| format!("invalid manifest entry {id:?}"))?;
        Ok((id.clone(), model))
    }).collect()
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
}

enum Event {
    Catalog(BTreeMap<String, RemoteModel>),
    Pack { pack: Arc<DownloadedPack>, downloaded: Option<u64> },
    Failed { model: String, error: String },
    Notice(String),
}

struct Worker {
    origin: String,
    directory: PathBuf,
    catalog: BTreeMap<String, RemoteModel>,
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

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|byte| format!("{byte:02x}")).collect()
}

fn etag_of(bytes: &[u8]) -> String {
    format!("\"{}\"", sha256_hex(bytes))
}

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    jka_assets::persistence::replace_bytes(path, bytes, true).map_err(|e| format!("{}: {e}", path.display()))
}

impl Worker {
    fn package_path(&self, model: &RemoteModel) -> PathBuf {
        self.directory.join("packages").join(&model.sha256).join(&model.file)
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
                    self.cached.insert(id.clone(), model);
                    let _ = self.events.send(Event::Pack { pack: Arc::new(pack), downloaded: None });
                }
                Err(error) => {
                    let _ = self.events.send(Event::Notice(format!("ignoring cached {id}: {error}")));
                }
            }
        }
        if let Ok(bytes) = fs::read(self.directory.join("manifest.json")) {
            if let Ok(catalog) = parse_manifest(&bytes) {
                self.manifest_tag = Some(etag_of(&bytes));
                self.catalog = catalog;
                let _ = self.events.send(Event::Catalog(self.catalog.clone()));
            }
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
                self.catalog = catalog;
                let _ = self.events.send(Event::Catalog(self.catalog.clone()));
            }
            Err(error) => {
                let _ = self.events.send(Event::Notice(format!("repository unavailable: {error}")));
            }
        }
    }

    fn fetch(&mut self, id: &str) -> Result<(DownloadedPack, u64), String> {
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
        write_atomic(&path, &bytes)?;
        let pack = downloaded::inspect(&path, id).inspect_err(|_| {
            let _ = fs::remove_file(&path);
        })?;
        let size = model.size;
        self.cached.insert(id.to_owned(), model);
        self.save_index()?;
        Ok((pack, size))
    }

    fn run(mut self, jobs: mpsc::Receiver<Job>) {
        self.load_cache();
        self.refresh();
        while let Ok(job) = jobs.recv() {
            match job {
                Job::Refresh => self.refresh(),
                Job::Fetch(id) => {
                    let event = match self.fetch(&id) {
                        Ok((pack, size)) => Event::Pack { pack: Arc::new(pack), downloaded: Some(size) },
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
    packs: BTreeMap<String, Arc<DownloadedPack>>,
    /// Requested model -> still in flight (`false` once it failed).
    requests: HashMap<String, bool>,
    last_refresh: Option<Instant>,
    next_scan: Option<Instant>,
}

impl ModelDownloads {
    fn publish_layer(&self) {
        downloaded::set_active(self.packs.values().cloned().collect());
    }

    /// Whether the repository offers `id` and it is not already here or queued.
    fn offers(&self, id: &str) -> bool {
        self.catalog.contains_key(id) && !self.packs.contains_key(id) && self.requests.get(id) != Some(&true)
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

    /// Scoreboard state for one row: `Some(false)` offered, `Some(true)` downloading.
    pub(in crate::app) fn model_download_state(&self, client: i32) -> Option<bool> {
        if self.model_downloads.worker.is_none() {
            return None;
        }
        let id = self.missing_model_of(client)?;
        if self.model_downloads.pending(&id) {
            Some(true)
        } else {
            self.model_downloads.offers(&id).then_some(false)
        }
    }

    pub(in crate::app) fn download_model_of(&mut self, client: i32) {
        if let Some(id) = self.missing_model_of(client) {
            self.request_model_download(id);
        }
    }

    fn request_model_download(&mut self, id: String) {
        let downloads = &mut self.model_downloads;
        if !downloads.offers(&id) || downloads.requests.values().filter(|busy| **busy).count() >= MAX_PENDING {
            return;
        }
        let Some((jobs, _)) = downloads.worker.as_ref() else { return };
        if jobs.send(Job::Fetch(id.clone())).is_ok() {
            let size = downloads.catalog.get(&id).map_or(0, |model| model.size);
            downloads.requests.insert(id.clone(), true);
            self.push_console_line(format!("^5Models:^7 downloading {id} ({:.1} MB)", size as f64 / 1_048_576.0));
        }
    }

    fn configure_model_downloads(&mut self) {
        let configured = self.network.model_repository.clone();
        let had_packs = !self.model_downloads.packs.is_empty();
        self.model_downloads = ModelDownloads { configured: configured.clone(), ..ModelDownloads::default() };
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
        let Some((_, events)) = self.model_downloads.worker.as_ref() else { return false };
        let events: Vec<Event> = events.try_iter().take(16).collect();
        let changed = !events.is_empty();
        let mut new_packs = false;
        for event in events {
            match event {
                Event::Catalog(catalog) => self.model_downloads.catalog = catalog,
                Event::Pack { pack, downloaded } => {
                    let id = pack.model.clone();
                    self.model_downloads.requests.remove(&id);
                    self.model_downloads.packs.insert(id.clone(), pack);
                    new_packs = true;
                    if downloaded.is_some() {
                        self.push_console_line(format!("^2Models:^7 {id} is ready"));
                    }
                }
                Event::Failed { model, error } => {
                    self.push_console_line(format!("^3Models:^7 {model}: {error}"));
                    self.model_downloads.requests.insert(model, false);
                }
                Event::Notice(message) => self.push_console_line(format!("^3Models:^7 {message}")),
            }
        }
        if new_packs {
            self.model_downloads.publish_layer();
            self.adopt_downloaded_models();
        }
        if self.model_downloads.next_scan.is_none_or(|due| now >= due) {
            self.model_downloads.next_scan = Some(now + SCAN_INTERVAL);
            let wanted = self.network.model_auto_download || self.scoreboard_cursor_active();
            if wanted && self.model_downloads.last_refresh.is_none_or(|at| now.duration_since(at) >= MANIFEST_REFRESH) {
                if let Some((jobs, _)) = self.model_downloads.worker.as_ref() {
                    let _ = jobs.send(Job::Refresh);
                    self.model_downloads.last_refresh = Some(now);
                }
            }
            if self.network.model_auto_download {
                for client in 0..CLIENT_SLOTS as i32 {
                    let Some(id) = self.missing_model_of(client) else { continue };
                    // A failure is only retried when the player asks from the scoreboard.
                    if !self.model_downloads.requests.contains_key(&id) {
                        self.request_model_download(id);
                    }
                }
            }
        }
        changed
    }

    /// Retry registrations that failed before the packs arrived, without
    /// touching the renderer, the map or the session.
    fn adopt_downloaded_models(&mut self) {
        let mut errors = Vec::new();
        if let Some(presenter) = self.local_player_presenter.as_mut() {
            presenter.adopt_downloaded_models();
        }
        if let Some(session) = self.game_session.as_mut() {
            session.player_presenter.adopt_downloaded_models();
            if let Some(sound) = session.sound_presenter.as_mut() {
                if let Err(error) = sound.retry_failed_assets() {
                    errors.push(error);
                }
            }
        }
        if let Some(prepared) = self.live_cgame_prepared.as_mut() {
            prepared.player_presenter.adopt_downloaded_models();
        }
        for error in errors {
            self.push_console_line(format!("^3Models:^7 {error}"));
        }
        self.render_command(RenderCommand::ReloadAvatars);
    }
}
