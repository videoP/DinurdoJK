//! Background worker for frontend catalog scans and image decodes.
//!
//! The egui menu lives on the main thread, so anything that opens the VFS,
//! reads package data or decodes an image must not run inside a page build. The
//! worker owns one long-lived `AssetSearchPath` (reopened when the game
//! directories or the app-side generation change) and answers requests in FIFO
//! order. The main thread only installs results.

use super::jk2_demo_browser;
use super::frontend::{
    self, AssetEntry, ProfileModelEntry, ProfileSaberEntry, SoloMapEntry,
};
use crate::{
    chat_log::{BrowserDetail as ChatLogDetail, BrowserIndexEntry as ChatLogIndexEntry},
    thread_activity::{self, Task, ThreadSlot},
};
use jka_assets::pk3::AssetSearchPath;
use std::{
    collections::HashSet,
    path::PathBuf,
    sync::mpsc::{self, Receiver, Sender},
    thread,
    time::Instant,
};

/// An image decoded off-thread; the main thread only uploads it.
pub(super) struct DecodedImage {
    pub size: [usize; 2],
    pub rgba: Vec<u8>,
}

pub(super) enum CatalogRequest {
    AssetViewer,
    ModelThumbnail { qpath: String },
    ConsoleFiles,
    DemoGames { token: u64 },
    Jk2DemoFolders { token: u64, local_base: PathBuf, home_base: Option<PathBuf>, root: Option<PathBuf> },
    Jk2DemoRecordings { token: u64, folder: PathBuf },
    Jk2DemoDetails { token: u64, path: PathBuf },
    Demos { token: u64 },
    ChatLogs,
    ChatLogDetail { path: PathBuf },
    MatchHistory,
    Profile,
    /// Tagged with the asset game it was listed for (`None` = JKA).
    SoloMaps { jk2: Option<u8>, console: bool },
    SourceMaps,
    Levelshot { source: bool, map_name: String },
    ProfileBackground { map_name: String },
    ProfileBackgroundMaps,
    StudioBspMaps,
    StudioCinematics {token:u64,allow_overrides:bool},
    ProfileIcon { key: String, model: String, skin: String },
    /// `gfx/2d/crosshair*` thumbnail for the settings picker, by letter (1 = `a`).
    CrosshairImage { index: u8 },
    /// `gfx/mp/f_icon_*` for the Force wheel; sent with `request_as(jk2)`.
    ForceIcon { jk2: Option<u8>, power: u8 },
    ShaderNames,
    /// `source` is the cache key echoed back; `max_px` bounds the decode.
    ShaderThumbnail { map_label: String, source: String, image_path: String, max_px: u32 },
    ScreenshotCatalog,
    ScreenshotImage { path: PathBuf },
}

type ProfileCatalog = (Vec<ProfileModelEntry>, Vec<ProfileSaberEntry>);

pub(super) enum CatalogPayload {
    AssetViewer(Result<Vec<AssetEntry>, String>),
    ModelThumbnail { qpath: String, image: Option<DecodedImage> },
    ConsoleFiles(Result<frontend::ConsoleFileCatalog, String>),
    DemoGames { token: u64, games: Result<Vec<String>, String> },
    Jk2DemoFolders { token: u64, folders: Result<Vec<jk2_demo_browser::Folder>, String> },
    Jk2DemoRecordings { token: u64, folder: PathBuf, entries: Result<Vec<jk2_demo_browser::Recording>, String> },
    Jk2DemoDetails { token: u64, path: PathBuf, details: Result<jk2_demo_browser::Details, String> },
    Demos { token: u64, game: Option<PathBuf>, demos: Result<Vec<frontend::DemoEntry>, String> },
    ChatLogs(Result<Vec<ChatLogIndexEntry>, String>),
    MatchHistory(Result<Vec<super::match_history::MatchRecord>, String>),
    ChatLogDetail { path: PathBuf, detail: Result<ChatLogDetail, String> },
    Profile(Result<ProfileCatalog, String>),
    SoloMaps { jk2: Option<u8>, console: bool, maps: Result<Vec<SoloMapEntry>, String> },
    SourceMaps(Result<Vec<SoloMapEntry>, String>),
    Levelshot { source: bool, map_name: String, image: Option<DecodedImage> },
    ProfileBackground { map_name: String, image: Option<DecodedImage> },
    ProfileBackgroundMaps(Vec<String>),
    StudioBspMaps(Vec<String>),
    StudioCinematics {token:u64,catalog:Result<super::render_studio_cinematics::StudioCinematicCatalog,String>},
    ProfileIcon { key: String, image: Option<DecodedImage> },
    CrosshairImage { index: u8, image: Option<DecodedImage> },
    ForceIcon { jk2: Option<u8>, power: u8, image: Option<DecodedImage> },
    ShaderNames(Vec<String>),
    ShaderThumbnail { map_label: String, source: String, image: Option<DecodedImage> },
    ScreenshotCatalog(Result<Vec<crate::screenshot::ScreenshotEntry>, String>),
    ScreenshotImage { path: PathBuf, image: Result<DecodedImage, String> },
}

pub(super) struct CatalogResult {
    pub generation: u64,
    pub payload: CatalogPayload,
}

struct Job {
    generation: u64,
    base: PathBuf,
    game: Option<PathBuf>,
    /// `Some(jk2)` reads that asset game instead of the installed filesystem.
    asset_game: Option<Option<u8>>,
    request: CatalogRequest,
}

/// Which catalog scans are currently in flight.
#[derive(Default, Clone, Copy)]
pub(super) struct PendingCatalogs {
    pub asset_viewer: bool,
    pub console_files: bool,
    pub chat_logs: bool,
    pub chat_log_detail: bool,
    pub profile: bool,
    pub solo_maps: bool,
    pub source_maps: bool,
    pub screenshots: bool,
}

pub(super) struct UiCatalog {
    tx: Sender<Job>,
    rx: Receiver<CatalogResult>,
    generation: u64,
    pub pending: PendingCatalogs,
    /// Profile icon keys requested but not yet answered.
    pub icons_inflight: HashSet<String>,
    /// Profile icon keys that resolved to no usable image.
    pub icons_missing: HashSet<String>,
}

impl UiCatalog {
    pub fn generation(&self)->u64 {self.generation}
    pub fn spawn() -> Result<Self, String> {
        let (job_tx, job_rx) = mpsc::channel::<Job>();
        let (result_tx, result_rx) = mpsc::channel::<CatalogResult>();
        thread::Builder::new()
            .name("ui-catalog".to_owned())
            .spawn(move || worker_main(job_rx, result_tx))
            .map_err(|error| format!("could not start UI catalog worker: {error}"))?;
        Ok(Self {
            tx: job_tx,
            rx: result_rx,
            generation: 0,
            pending: PendingCatalogs::default(),
            icons_inflight: HashSet::new(),
            icons_missing: HashSet::new(),
        })
    }

    /// Invalidate everything in flight, e.g. after the game directory changed.
    /// Results from older generations are dropped on arrival and the worker
    /// reopens its VFS for the next request.
    pub fn reset(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        self.pending = PendingCatalogs::default();
        self.icons_inflight.clear();
        self.icons_missing.clear();
    }

    pub fn request(&mut self, base: &std::path::Path, game: Option<&std::path::Path>, request: CatalogRequest) {
        self.send(base, game, None, request);
    }

    /// [`Self::request`] against a specific asset game (`None` = JKA, `Some(2|4)`
    /// = JK2 1.02/1.04) without switching the process-wide filesystem.
    pub fn request_as(&mut self, base: &std::path::Path, game: Option<&std::path::Path>, jk2: Option<u8>, request: CatalogRequest) {
        self.send(base, game, Some(jk2), request);
    }

    fn send(&mut self, base: &std::path::Path, game: Option<&std::path::Path>, asset_game: Option<Option<u8>>, request: CatalogRequest) {
        let job = Job {
            generation: self.generation,
            base: base.to_path_buf(),
            game: game.map(std::path::Path::to_path_buf),
            asset_game,
            request,
        };
        if self.tx.send(job).is_err() {
            eprintln!("UI catalog worker is not running; request dropped");
        }
    }

    /// Drain finished results belonging to the current generation.
    pub fn drain(&mut self) -> Vec<CatalogResult> {
        let mut done = Vec::new();
        while let Ok(result) = self.rx.try_recv() {
            if result.generation == self.generation {
                done.push(result);
            }
        }
        done
    }
}

fn decode(asset: frontend::LevelshotAsset, what: &str) -> Option<DecodedImage> {
    match image::load_from_memory_with_format(&asset.bytes, asset.format) {
        Ok(image) => {
            let rgba = image.into_rgba8();
            Some(DecodedImage {
                size: [rgba.width() as usize, rgba.height() as usize],
                rgba: rgba.into_raw(),
            })
        }
        Err(error) => {
            eprintln!("{what} decode failed: {error}");
            None
        }
    }
}

struct OpenVfs {
    generation: u64,
    base: PathBuf,
    game: Option<PathBuf>,
    asset_game: Option<Option<u8>>,
    assets: AssetSearchPath,
}

fn worker_main(jobs: Receiver<Job>, results: Sender<CatalogResult>) {
    let mut vfs: Option<OpenVfs> = None;
    while let Ok(job) = jobs.recv() {
        let _activity = thread_activity::activity(ThreadSlot::UiCatalog, Task::UiCatalog);
        let started = Instant::now();

        // Chat logs are ordinary writable files, not VFS assets. Keep their
        // potentially large recursive scan/parsing on this worker, but do not
        // pay for opening/reopening the game PK3 search path.
        match &job.request {
            CatalogRequest::Jk2DemoFolders { token, local_base, home_base, root } => {
                let payload = CatalogPayload::Jk2DemoFolders {
                    token: *token,
                    folders: jk2_demo_browser::scan_folders(local_base, home_base.as_deref(), root.as_deref()),
                };
                let _ = results.send(CatalogResult { generation: job.generation, payload });
                continue;
            }
            CatalogRequest::Jk2DemoRecordings { token, folder } => {
                let payload = CatalogPayload::Jk2DemoRecordings {
                    token: *token,
                    folder: folder.clone(),
                    entries: jk2_demo_browser::scan_recordings(folder),
                };
                let _ = results.send(CatalogResult { generation: job.generation, payload });
                continue;
            }
            CatalogRequest::Jk2DemoDetails { token, path } => {
                let payload = CatalogPayload::Jk2DemoDetails {
                    token: *token,
                    path: path.clone(),
                    details: jk2_demo_browser::inspect_recording(path),
                };
                let _ = results.send(CatalogResult { generation: job.generation, payload });
                continue;
            }
            CatalogRequest::DemoGames { token } => {
                let payload = CatalogPayload::DemoGames {
                    token: *token,
                    games: frontend::scan_demo_game_directories(&job.base),
                };
                let _ = results.send(CatalogResult { generation: job.generation, payload });
                continue;
            }
            CatalogRequest::Demos { token } => {
                let payload = CatalogPayload::Demos {
                    token: *token,
                    game: job.game.clone(),
                    demos: frontend::scan_demos(&job.base, job.game.as_deref()),
                };
                let _ = results.send(CatalogResult { generation: job.generation, payload });
                continue;
            }
            CatalogRequest::ChatLogs => {
                let payload = CatalogPayload::ChatLogs(crate::chat_log::scan_browser_index(&job.base));
                devprintln!(
                    2,
                    "UI catalog: chat log scan took {:.1} ms",
                    started.elapsed().as_secs_f64() * 1000.0
                );
                let _ = results.send(CatalogResult { generation: job.generation, payload });
                continue;
            }
            CatalogRequest::MatchHistory => {
                let payload = CatalogPayload::MatchHistory(super::match_history::read_history(&job.base));
                let _ = results.send(CatalogResult { generation: job.generation, payload });
                continue;
            }
            CatalogRequest::ChatLogDetail { path } => {
                let path = path.clone();
                let detail = crate::chat_log::read_browser_detail(&path);
                let payload = CatalogPayload::ChatLogDetail { path, detail };
                let _ = results.send(CatalogResult { generation: job.generation, payload });
                continue;
            }
            _ => {}
        }

        // Screenshot browsing is a loose-filesystem job, not a JKA VFS job.
        // Handle it before opening/reopening AssetSearchPath so visiting the
        // browser cannot trigger package work that it does not need.
        match &job.request {
            CatalogRequest::ScreenshotCatalog => {
                let payload = CatalogPayload::ScreenshotCatalog(
                    crate::screenshot::scan_screenshots(&job.base)
                );
                let _ = results.send(CatalogResult { generation: job.generation, payload });
                continue;
            }
            CatalogRequest::ScreenshotImage { path } => {
                let image = crate::screenshot::read_image_rgba(path).map(|(size, rgba)| DecodedImage { size, rgba });
                let payload = CatalogPayload::ScreenshotImage { path: path.clone(), image };
                let _ = results.send(CatalogResult { generation: job.generation, payload });
                continue;
            }
            _ => {}
        }

        let reusable = vfs.as_ref().is_some_and(|open| {
            open.generation == job.generation && open.base == job.base && open.game == job.game
                && open.asset_game == job.asset_game
        });
        if !reusable {
            let opened = match job.asset_game {
                Some(jk2) => AssetSearchPath::open_game_as(&job.base, job.game.as_deref(), jk2),
                None => AssetSearchPath::open_game(&job.base, job.game.as_deref()),
            };
            vfs = match opened {
                Ok(assets) => Some(OpenVfs {
                    generation: job.generation,
                    asset_game: job.asset_game,
                    base: job.base.clone(),
                    game: job.game.clone(),
                    assets,
                }),
                Err(error) => {
                    let error = error.to_string();
                    let payload = match job.request {
                        CatalogRequest::AssetViewer => Some(CatalogPayload::AssetViewer(Err(error.clone()))),
                        CatalogRequest::ModelThumbnail { qpath } => Some(CatalogPayload::ModelThumbnail { qpath, image: None }),
                        CatalogRequest::ConsoleFiles => Some(CatalogPayload::ConsoleFiles(Err(error))),
                        CatalogRequest::DemoGames { .. } | CatalogRequest::Demos { .. } | CatalogRequest::Jk2DemoFolders { .. } | CatalogRequest::Jk2DemoRecordings { .. } | CatalogRequest::Jk2DemoDetails { .. } => unreachable!("demo requests handled before VFS"),
                        // Handled before VFS open above.
                        CatalogRequest::ChatLogs | CatalogRequest::ChatLogDetail { .. } | CatalogRequest::MatchHistory => None,
                        CatalogRequest::Profile => Some(CatalogPayload::Profile(Err(error))),
                        CatalogRequest::SoloMaps { jk2, console } => Some(CatalogPayload::SoloMaps { jk2, console, maps: Err(error) }),
                        CatalogRequest::SourceMaps => Some(CatalogPayload::SourceMaps(Err(error))),
                        CatalogRequest::Levelshot { source, map_name } => {
                            Some(CatalogPayload::Levelshot { source, map_name, image: None })
                        }
                        CatalogRequest::ProfileBackground {map_name}=>Some(CatalogPayload::ProfileBackground{map_name,image:None}),
                        CatalogRequest::ProfileBackgroundMaps=>Some(CatalogPayload::ProfileBackgroundMaps(Vec::new())),
                        CatalogRequest::StudioBspMaps=>Some(CatalogPayload::StudioBspMaps(Vec::new())),
                        CatalogRequest::StudioCinematics {token,..}=>Some(CatalogPayload::StudioCinematics {token,catalog:Err(error)}),
                        CatalogRequest::ProfileIcon { key, .. } => {
                            Some(CatalogPayload::ProfileIcon { key, image: None })
                        }
                        CatalogRequest::CrosshairImage { index } => {
                            Some(CatalogPayload::CrosshairImage { index, image: None })
                        }
                        CatalogRequest::ForceIcon { jk2, power } => {
                            Some(CatalogPayload::ForceIcon { jk2, power, image: None })
                        }
                        CatalogRequest::ShaderNames => Some(CatalogPayload::ShaderNames(Vec::new())),
                        CatalogRequest::ShaderThumbnail { map_label, source, .. } => {
                            Some(CatalogPayload::ShaderThumbnail { map_label, source, image: None })
                        }
                        CatalogRequest::ScreenshotCatalog | CatalogRequest::ScreenshotImage { .. } => unreachable!("filesystem-only screenshot request reached VFS open"),
                    };
                    if let Some(payload) = payload {
                        let _ = results.send(CatalogResult { generation: job.generation, payload });
                    }
                    continue;
                }
            };
            devprintln!(2, "UI catalog: VFS opened in {:.1} ms", started.elapsed().as_secs_f64() * 1000.0);
        }
        let assets = &mut vfs.as_mut().expect("VFS opened above").assets;

        let scan_started = Instant::now();
        let (label, payload) = match job.request {
            CatalogRequest::DemoGames { .. } | CatalogRequest::Demos { .. } | CatalogRequest::Jk2DemoFolders { .. } | CatalogRequest::Jk2DemoRecordings { .. } | CatalogRequest::Jk2DemoDetails { .. } => unreachable!("demo requests handled before VFS"),
            CatalogRequest::ConsoleFiles => (
                "console files",
                CatalogPayload::ConsoleFiles(Ok(frontend::scan_console_files(assets))),
            ),
            CatalogRequest::ModelThumbnail { qpath } => {
                let image = assets.read(&qpath, 32 * 1024 * 1024).ok().flatten()
                    .and_then(|file| jka_assets::md3::parse(&file.bytes).ok())
                    .and_then(|model| raster_md3_thumbnail(&model, |shader| {
                        // MD3 shader names often reference image assets directly.
                        // Keep the worker responsible for all VFS/decode work;
                        // scripted/multipass shaders still use the live renderer.
                        let stem = shader.replace('\\', "/");
                        let stem = stem.trim_end_matches(".tga")
                            .trim_end_matches(".jpg").trim_end_matches(".jpeg")
                            .trim_end_matches(".png");
                        for ext in ["tga", "png", "jpg", "jpeg"] {
                            let path = format!("{stem}.{ext}");
                            let Ok(Some(file)) = assets.read(&path, 8 * 1024 * 1024) else { continue; };
                            let format = match ext {
                                "tga" => image::ImageFormat::Tga,
                                "png" => image::ImageFormat::Png,
                                _ => image::ImageFormat::Jpeg,
                            };
                            if let Ok(image) = image::load_from_memory_with_format(&file.bytes, format) {
                                let image = image.thumbnail(256, 256).to_rgba8();
                                return Some(DecodedImage {
                                    size: [image.width() as usize, image.height() as usize],
                                    rgba: image.into_raw(),
                                });
                            }
                        }
                        None
                    }));
                ("model thumbnail", CatalogPayload::ModelThumbnail { qpath, image })
            }
            CatalogRequest::AssetViewer => (
                "asset viewer",
                CatalogPayload::AssetViewer(frontend::scan_asset_viewer_assets(assets)),
            ),
            CatalogRequest::ChatLogs | CatalogRequest::ChatLogDetail { .. } | CatalogRequest::MatchHistory => {
                unreachable!("history requests are handled before VFS open")
            }
            CatalogRequest::Profile => (
                "profile",
                CatalogPayload::Profile(frontend::scan_profile_catalog(assets)),
            ),
            CatalogRequest::StudioCinematics {token,allow_overrides}=>{
                let mut reader=assets.fork();reader.set_allow_asset_overrides(allow_overrides);
                ("studio cinematics",CatalogPayload::StudioCinematics {token,catalog:super::render_studio_cinematics::scan(&mut reader)})
            }
            CatalogRequest::SoloMaps { jk2, console } => (
                "solo maps",
                CatalogPayload::SoloMaps { jk2, console, maps: Ok(frontend::scan_solo_maps(assets)) },
            ),
            CatalogRequest::SourceMaps => (
                "source maps",
                CatalogPayload::SourceMaps(Ok(frontend::scan_source_maps(assets))),
            ),
            CatalogRequest::Levelshot { source, map_name } => {
                let image = frontend::read_levelshot(assets, &map_name)
                    .and_then(|asset| decode(asset, &format!("Levelshot {map_name}")));
                ("levelshot", CatalogPayload::Levelshot { source, map_name, image })
            }
            CatalogRequest::ProfileIcon { key, model, skin } => {
                // Fit the shared thumbnail atlas cell (`ui::shader_remap::CELL`).
                let image = frontend::read_profile_icon(assets, &model, &skin)
                    .and_then(|asset| decode(asset, &format!("Profile icon {key}")))
                    .map(|image| {
                        let cell = crate::ui::shader_remap::CELL as usize;
                        if image.size[0] <= cell && image.size[1] <= cell { return image; }
                        let raw = image::RgbaImage::from_raw(image.size[0] as u32, image.size[1] as u32, image.rgba)
                            .expect("decoded RGBA size");
                        let small = image::DynamicImage::ImageRgba8(raw).thumbnail(cell as u32, cell as u32).into_rgba8();
                        DecodedImage { size: [small.width() as usize, small.height() as usize], rgba: small.into_raw() }
                    });
                ("profile icon", CatalogPayload::ProfileIcon { key, image })
            }
            CatalogRequest::ProfileBackground{map_name}=>{
                let image=frontend::read_levelshot(assets,&map_name).and_then(|asset|decode(asset,&format!("Profile background {map_name}")))
                    .map(|image|{
                        if image.size[0]<=2048&&image.size[1]<=2048{return image;}
                        let raw=image::RgbaImage::from_raw(image.size[0] as u32,image.size[1] as u32,image.rgba).expect("decoded RGBA size");
                        let resized=image::DynamicImage::ImageRgba8(raw).thumbnail(2048,2048).into_rgba8();
                        DecodedImage{size:[resized.width() as usize,resized.height() as usize],rgba:resized.into_raw()}
                    });
                ("profile background",CatalogPayload::ProfileBackground{map_name,image})
            }
            CatalogRequest::StudioBspMaps => (
                "studio BSP maps",
                CatalogPayload::StudioBspMaps(frontend::scan_solo_maps(assets).into_iter()
                    .map(|entry|entry.map_name).collect()),
            ),
            CatalogRequest::ProfileBackgroundMaps=>{
                let names:HashSet<_>=assets.names().map(|n|n.to_ascii_lowercase()).collect();
                let maps=frontend::scan_solo_maps(assets).into_iter().map(|m|m.map_name).filter(|name|{
                    [name.as_str(),name.rsplit('/').next().unwrap_or(name)].iter().any(|stem|
                        ["jpg","jpeg","png","tga"].iter().any(|ext|names.contains(&format!("levelshots/{stem}.{ext}"))))
                }).collect();
                ("profile map images",CatalogPayload::ProfileBackgroundMaps(maps))
            }
            CatalogRequest::CrosshairImage { index } => {
                let image = frontend::read_crosshair_image(assets, index)
                    .and_then(|asset| decode(asset, &format!("Crosshair image {index}")));
                ("crosshair image", CatalogPayload::CrosshairImage { index, image })
            }
            CatalogRequest::ForceIcon { jk2, power } => {
                let image = frontend::read_force_icon(assets, power)
                    .and_then(|asset| decode(asset, &format!("Force icon {power}")));
                ("force icon", CatalogPayload::ForceIcon { jk2, power, image })
            }
            CatalogRequest::ShaderNames => {
                let mut names: Vec<String> = assets.names().filter_map(|name| {
                    let lower = name.to_ascii_lowercase();
                    [".tga", ".jpg", ".jpeg", ".png"]
                        .iter().find_map(|ext| lower.strip_suffix(ext))
                        .map(str::to_owned)
                }).collect();
                names.sort_unstable();
                names.dedup();
                ("shader names", CatalogPayload::ShaderNames(names))
            }
            CatalogRequest::ShaderThumbnail { map_label, source, image_path, max_px } => {
                // The UI worker owns VFS reads and decoding. Grid tiles ask
                // for 128px and the inspector for 320px; the editor caps
                // in-flight requests and evicts least-recently-used textures.
                // `image_path` lists candidates (editor image, stage maps,
                // the name itself) one per line; the first decodable wins.
                let mut decoded = None;
                'candidates: for candidate in image_path.lines() {
                    let stem = crate::scene::canonical_shader_name(candidate);
                    if stem.is_empty() { continue; }
                    for ext in ["tga", "png", "jpg", "jpeg"] {
                        if let Ok(Some(asset)) = assets.read(&format!("{stem}.{ext}"), 8 * 1024 * 1024) {
                            if let Ok(raw) = image::load_from_memory(&asset.bytes) {
                                let preview = raw.thumbnail(max_px, max_px).to_rgba8();
                                decoded = Some(DecodedImage {
                                    size: [preview.width() as usize, preview.height() as usize],
                                    rgba: preview.into_raw(),
                                });
                                break 'candidates;
                            }
                        }
                    }
                }
                ("shader thumbnail", CatalogPayload::ShaderThumbnail { map_label, source, image: decoded })
            }
            CatalogRequest::ScreenshotCatalog | CatalogRequest::ScreenshotImage { .. } => unreachable!("filesystem-only screenshot request reached VFS scan"),
        };
        // Bulk scans are the interesting ones; per-image jobs are too chatty.
        if !matches!(
            payload,
            CatalogPayload::Levelshot { .. }
                | CatalogPayload::ProfileBackground { .. }
                | CatalogPayload::ProfileIcon { .. }
                | CatalogPayload::CrosshairImage { .. }
                | CatalogPayload::ForceIcon { .. }
                | CatalogPayload::ShaderThumbnail { .. }
        ) {
            devprintln!(
                2,
                "UI catalog: {label} scan took {:.1} ms",
                scan_started.elapsed().as_secs_f64() * 1000.0
            );
        }
        let _ = results.send(CatalogResult { generation: job.generation, payload });
    }
}


/// Material-aware software thumbnail of MD3 frame-zero mesh geometry. This is
/// only for the scroll list: hovering renders the *actual* CGame material path
/// in the map, including scripted textures and blending. VFS and decoding run
/// exclusively on the catalog worker, never on the egui paint thread.
fn raster_md3_thumbnail(model: &jka_assets::md3::Model,
    mut read_texture: impl FnMut(&str) -> Option<DecodedImage>) -> Option<DecodedImage> {
    const W: usize = 144;
    const H: usize = 144;
    let (yaw, elevation) = (0.65_f32, 0.43_f32);
    let (sy,cy) = yaw.sin_cos();
    let (sp,cp) = elevation.sin_cos();
    let project = |p: [f32; 3]| -> [f32; 3] {
        let sideways = sy*p[0] + cy*p[1];
        [cy*p[0] - sy*p[1], -sp*sideways + cp*p[2], cp*sideways + sp*p[2]]
    };
    let mut range_min = [f32::MAX; 2];
    let mut range_max = [f32::MIN; 2];
    let mut any = false;
    for surface in &model.surfaces {
        for vertex in &surface.vertices {
            let p = project(vertex.position);
            if !p.iter().all(|v| v.is_finite()) { continue; }
            for a in 0..2 {
                range_min[a] = range_min[a].min(p[a]);
                range_max[a] = range_max[a].max(p[a]);
            }
            any = true;
        }
    }
    if !any { return None; }
    let center = [(range_min[0]+range_max[0])*0.5, (range_min[1]+range_max[1])*0.5];
    let width = (range_max[0]-range_min[0]).max(0.01);
    let height = (range_max[1]-range_min[1]).max(0.01);
    let scale = (W as f32 - 16.0) / width.max(height);
    let screen = |p: [f32; 3]| -> [f32; 3] {
        let v = project(p);
        [W as f32 * 0.5+(v[0]-center[0])*scale,
         H as f32 * 0.5-(v[1]-center[1])*scale, v[2]]
    };
    let mut rgba = vec![0u8; W*H*4];
    for pixel in rgba.chunks_exact_mut(4) { pixel.copy_from_slice(&[25,34,46,255]); }
    let mut depth = vec![f32::NEG_INFINITY; W*H];
    let mut textures = std::collections::HashMap::new();
    for surface in &model.surfaces {
        let material = textures.entry(surface.shader.clone())
            .or_insert_with(|| read_texture(&surface.shader));
        let vertices: Vec<_> = surface.vertices.iter().map(|v| screen(v.position)).collect();
        for face in surface.indices.chunks_exact(3) {
            let (Some(a),Some(b),Some(c)) = (
                vertices.get(face[0] as usize),
                vertices.get(face[1] as usize),
                vertices.get(face[2] as usize)
            ) else { continue; };
            let area = (b[0]-a[0])*(c[1]-a[1])-(b[1]-a[1])*(c[0]-a[0]);
            if area.abs() < 0.001 { continue; }
            let lo_x = a[0].min(b[0]).min(c[0]).floor().max(0.0) as usize;
            let hi_x = a[0].max(b[0]).max(c[0]).ceil().min((W-1) as f32) as usize;
            let lo_y = a[1].min(b[1]).min(c[1]).floor().max(0.0) as usize;
            let hi_y = a[1].max(b[1]).max(c[1]).ceil().min((H-1) as f32) as usize;
            let brightness = (105.0 + area.abs().sqrt().min(90.0)*0.33).round() as u8;
            let (ua,ub,uc) = (
                surface.vertices.get(face[0] as usize).map(|v|v.uv).unwrap_or([0.0;2]),
                surface.vertices.get(face[1] as usize).map(|v|v.uv).unwrap_or([0.0;2]),
                surface.vertices.get(face[2] as usize).map(|v|v.uv).unwrap_or([0.0;2]),
            );
            for y in lo_y..=hi_y {
                for x in lo_x..=hi_x {
                    let px = x as f32 + 0.5;
                    let py = y as f32 + 0.5;
                    let u = ((b[0]-px)*(c[1]-py)-(b[1]-py)*(c[0]-px))/area;
                    let v = ((c[0]-px)*(a[1]-py)-(c[1]-py)*(a[0]-px))/area;
                    let w = 1.0-u-v;
                    if u < -0.001 || v < -0.001 || w < -0.001 { continue; }
                    let z = u*a[2]+v*b[2]+w*c[2];
                    let i = y*W+x;
                    if z <= depth[i] { continue; }
                    depth[i] = z;
                    let color = if let Some(image) = material.as_ref() {
                        // JKA repeats MD3 texture coordinates outside 0..1.
                        let tx = (u*ua[0] + v*ub[0] + w*uc[0]).rem_euclid(1.0);
                        let ty = (u*ua[1] + v*ub[1] + w*uc[1]).rem_euclid(1.0);
                        let xx = ((tx * image.size[0] as f32) as usize).min(image.size[0]-1);
                        let yy = ((ty * image.size[1] as f32) as usize).min(image.size[1]-1);
                        let index = (yy * image.size[0] + xx) * 4;
                        let light = 0.72 + brightness as f32 / 600.0;
                        [
                            (image.rgba[index] as f32 * light).min(255.0) as u8,
                            (image.rgba[index+1] as f32 * light).min(255.0) as u8,
                            (image.rgba[index+2] as f32 * light).min(255.0) as u8,
                            255,
                        ]
                    } else {
                        [brightness.saturating_sub(18), brightness,
                         brightness.saturating_add(24), 255]
                    };
                    rgba[i*4..i*4+4].copy_from_slice(&color);
                }
            }
        }
    }
    Some(DecodedImage { size:[W,H], rgba })
}
