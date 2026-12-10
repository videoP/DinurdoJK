//! Setup > Video > Debug & tools > "Build shader cache".
//!
//! Loads every installed BSP through the ordinary menu-background path, one
//! map at a time, so each map's world PSOs, Slang/SPIR-V fragments and driver
//! pipeline binaries are compiled exactly as a real map load would compile
//! them for the current video settings, and land in the existing disk caches.
//! Map preparation uses the normal map-job pool, load-time PSOs the parallel
//! compiler (logical cores - 1, at most 16), and runtime jobs the loading
//! limit while a build runs. Nothing here is a second compile path.
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use super::display::MapLoadPurpose;
use super::App;
use crate::scene;
use crate::ui::kit::Tone;

/// Rendered frames a newly uploaded map gets before its queue counts as idle:
/// lazily compiled model/FX/sky pipelines are requested on first draw.
const SETTLE_AFTER_UPLOAD: Duration = Duration::from_millis(750);
/// The worker queue must stay empty this long before the next map starts.
const IDLE_HOLD: Duration = Duration::from_millis(400);
/// A map whose queue never drains (a job family that keeps re-requesting)
/// must not stall the whole build.
const MAX_WAIT_AFTER_UPLOAD: Duration = Duration::from_secs(180);
/// Preparation + upload of one map (the worker never reported back).
const MAX_WAIT_FOR_UPLOAD: Duration = Duration::from_secs(600);
const PUBLISH_EVERY: Duration = Duration::from_millis(250);

enum Phase {
    Scanning(JoinHandle<Result<Vec<String>, String>>),
    Running,
}

enum Step {
    Wait,
    Publish,
    Finish(Option<String>, bool),
    Request(String),
}

struct CurrentMap {
    name: String,
    request_id: u64,
    requested: Instant,
    uploaded_at: Option<Instant>,
    idle_since: Option<Instant>,
}

pub(in crate::app) struct ShaderCacheBuild {
    phase: Phase,
    maps: Vec<String>,
    next: usize,
    done: usize,
    current: Option<CurrentMap>,
    failed: Vec<String>,
    started: Instant,
    last_publish: Instant,
    last_trace: Instant,
}

#[derive(Default)]
pub(in crate::app) struct ShaderCacheBuilder {
    active: Option<ShaderCacheBuild>,
    /// Outcome of the last finished or cancelled build, shown on the page.
    summary: Option<(String, Tone)>,
}

impl ShaderCacheBuilder {
    pub(in crate::app) fn running(&self) -> bool {
        self.active.is_some()
    }
}

/// What the Debug & tools rows show.
pub(in crate::app) struct ShaderCacheStatus {
    pub running: bool,
    pub available: bool,
    pub text: String,
    pub tone: Tone,
    pub progress: Option<(f32, String)>,
}

fn format_duration(duration: Duration) -> String {
    let secs = duration.as_secs();
    if secs >= 3600 {
        format!("{}h {:02}m", secs / 3600, secs / 60 % 60)
    } else if secs >= 60 {
        format!("{}m {:02}s", secs / 60, secs % 60)
    } else {
        format!("{secs}s")
    }
}

impl App {
    /// Map loads are only free to run from the main menu: a session or a
    /// pending launch owns the map loader.
    fn shader_cache_build_possible(&self) -> bool {
        self.front_end
            && self.game_session.is_none()
            && self.net.is_none()
            && self.loading.is_none()
            && !self.pending_frontend_map_launch
    }

    pub(in crate::app) fn start_shader_cache_build(&mut self) {
        if self.shader_cache.running() {
            return;
        }
        if !self.shader_cache_build_possible() {
            self.shader_cache.summary =
                Some(("Available from the main menu only (disconnect first).".into(), Tone::Warning));
            self.publish_ui();
            return;
        }
        let base = self.base.clone();
        let game = self.game.clone();
        let scan = std::thread::Builder::new().name("shader-cache-scan".into()).spawn(move || {
            let assets = jka_assets::pk3::AssetSearchPath::open_game(&base, game.as_deref())
                .map_err(|error| error.to_string())?;
            Ok(super::frontend::scan_solo_maps(&assets)
                .into_iter()
                .map(|entry| entry.map_name)
                .filter(|name| scene::MapSource::from_map_argument(name).is_ok())
                .collect())
        });
        let scan = match scan {
            Ok(handle) => handle,
            Err(error) => {
                self.shader_cache.summary = Some((format!("Could not start: {error}"), Tone::Danger));
                self.publish_ui();
                return;
            }
        };
        let now = Instant::now();
        self.shader_cache.summary = None;
        self.shader_cache.active = Some(ShaderCacheBuild {
            phase: Phase::Scanning(scan),
            maps: Vec::new(),
            next: 0,
            done: 0,
            current: None,
            failed: Vec::new(),
            started: now,
            last_publish: now,
            last_trace: now,
        });
        self.push_console_line("[SHADER CACHE] build started: scanning maps".to_owned());
        self.publish_ui();
    }

    /// `restore`: reload the normal menu scene. False when another load (a
    /// game launch) already superseded the build's map.
    fn finish_shader_cache_build(&mut self, cancelled: Option<&str>, restore: bool) {
        let Some(build) = self.shader_cache.active.take() else { return; };
        let elapsed = format_duration(build.started.elapsed());
        let failed = if build.failed.is_empty() {
            String::new()
        } else {
            format!(", {} failed", build.failed.len())
        };
        let (text, tone) = match cancelled {
            Some(reason) => (
                format!("Stopped ({reason}) after {} of {} maps in {elapsed}{failed}.",
                    build.done, build.maps.len()),
                Tone::Warning,
            ),
            None => (
                format!("Built {} maps in {elapsed}{failed}.", build.done),
                if build.failed.is_empty() { Tone::Accent } else { Tone::Warning },
            ),
        };
        self.push_console_line(format!("[SHADER CACHE] {text}"));
        if !build.failed.is_empty() {
            self.push_console_line(format!("[SHADER CACHE] failed maps: {}", build.failed.join(", ")));
        }
        self.shader_cache.summary = Some((text, tone));
        // Map-load PSOs are not worker bursts; persist them now rather than
        // at the next burst or at shutdown (no-op on the per-file cache).
        crate::pipeline_cache::save_in_background();
        if restore && self.shader_cache_build_possible() {
            self.request_frontend_background();
        }
        self.publish_ui();
    }

    pub(in crate::app) fn cancel_shader_cache_build(&mut self) {
        self.finish_shader_cache_build(Some("cancelled"), true);
    }

    /// Prepare options for a cache-build map: the gameplay options, so the
    /// same material/variant decisions are made, without gameplay-only
    /// collision, physics and acoustic work.
    pub(in crate::app) fn shader_cache_prepare_options(&self) -> Option<scene::MapPrepareOptions> {
        self.shader_cache.running().then(|| {
            let mut options = self.current_map_prepare_options();
            options.visual_only = true;
            options.client_physics = false;
            options.steam_audio = false;
            options.steam_audio_unless_eal = false;
            options.echo_acoustics = false;
            options.vercidium_solids = false;
            options
        })
    }

    pub(in crate::app) fn tick_shader_cache_build(&mut self, now: Instant) {
        if !self.shader_cache.running() {
            return;
        }
        let possible = self.shader_cache_build_possible();
        let latest = self.latest_request_id;
        let loading_id = self.frontend_background_request_id;
        let mut notes = Vec::new();
        let step = 'step: {
            let Some(build) = self.shader_cache.active.as_mut() else { return; };
            if let Phase::Scanning(handle) = &build.phase {
                if !handle.is_finished() {
                    return;
                }
                let Phase::Scanning(handle) = std::mem::replace(&mut build.phase, Phase::Running) else {
                    unreachable!()
                };
                match handle.join().unwrap_or_else(|_| Err("map scan panicked".into())) {
                    Ok(maps) if !maps.is_empty() => {
                        notes.push(format!("[SHADER CACHE] {} maps to build", maps.len()));
                        build.maps = maps;
                    }
                    Ok(_) => break 'step Step::Finish(Some("no maps found".into()), false),
                    Err(error) => break 'step Step::Finish(Some(error), false),
                }
            }
            // A launch, connection or any other map request owns the loader now.
            if !possible || build.current.as_ref().is_some_and(|current| current.request_id != latest) {
                break 'step Step::Finish(Some("another map load started".into()), false);
            }
            let mut publish = now.duration_since(build.last_publish) >= PUBLISH_EVERY;
            if let Some(current) = build.current.as_ref()
                .filter(|_| now.duration_since(build.last_trace) >= Duration::from_secs(10)) {
                build.last_trace = now;
                notes.push(format!("[SHADER CACHE] {}: {:.0}s, {} ({} jobs queued, {} compiling)",
                    current.name, now.duration_since(current.requested).as_secs_f64(),
                    if loading_id == Some(current.request_id) { "waiting for upload" } else { "waiting for idle" },
                    crate::pipeline_jobs::pending_jobs(), crate::pipeline_jobs::active_compiles()));
            }
            if let Some(current) = build.current.as_mut() {
                if loading_id == Some(current.request_id) {
                    // Still preparing/uploading on the map worker and render thread.
                    if now.duration_since(current.requested) >= MAX_WAIT_FOR_UPLOAD {
                        notes.push(format!("[SHADER CACHE] {}: no upload after {}s; skipping",
                            current.name, MAX_WAIT_FOR_UPLOAD.as_secs()));
                        build.failed.push(current.name.clone());
                        build.done += 1;
                        build.current = None;
                    }
                } else {
                    let uploaded = *current.uploaded_at.get_or_insert(now);
                    let idle = crate::pipeline_jobs::pending_jobs() == 0
                        && crate::pipeline_jobs::active_compiles() == 0;
                    current.idle_since = if idle { Some(current.idle_since.unwrap_or(now)) } else { None };
                    let settled = now.duration_since(uploaded) >= SETTLE_AFTER_UPLOAD
                        && current.idle_since.is_some_and(|since| now.duration_since(since) >= IDLE_HOLD);
                    let timed_out = now.duration_since(uploaded) >= MAX_WAIT_AFTER_UPLOAD;
                    if settled || timed_out {
                        notes.push(format!("[SHADER CACHE] {} done in {:.1}s ({}/{})", current.name,
                            now.duration_since(current.requested).as_secs_f64(), build.done + 1, build.maps.len()));
                        if !settled {
                            notes.push(format!("[SHADER CACHE] {}: pipeline queue still busy after {}s; moving on",
                                current.name, MAX_WAIT_AFTER_UPLOAD.as_secs()));
                        }
                        build.done += 1;
                        build.current = None;
                        publish = true;
                    }
                }
            }
            if build.current.is_none() {
                // A failed load is recorded by shader_cache_map_failed, which
                // also clears `current`; the build simply moves on.
                if build.next >= build.maps.len() {
                    break 'step Step::Finish(None, true);
                }
                let name = build.maps[build.next].clone();
                build.next += 1;
                build.last_publish = now;
                break 'step Step::Request(name);
            }
            if publish {
                build.last_publish = now;
                Step::Publish
            } else {
                Step::Wait
            }
        };
        for note in notes {
            self.push_console_line(note);
        }
        match step {
            Step::Wait => {}
            Step::Publish => self.publish_ui(),
            Step::Finish(reason, restore) => self.finish_shader_cache_build(reason.as_deref(), restore),
            Step::Request(name) => {
                // Like select_frontend_scene: do not animate the new BSP with
                // the previous map's cinematic while it loads.
                self.frontend_cinematic = None;
                self.request_map_internal(scene::MapSource::Bsp(name.clone()), MapLoadPurpose::FrontendBackground);
                let request_id = self.latest_request_id;
                let accepted = self.frontend_background_request_id == Some(request_id);
                if let Some(build) = self.shader_cache.active.as_mut() {
                    if accepted {
                        build.current = Some(CurrentMap {
                            name, request_id, requested: now, uploaded_at: None, idle_since: None,
                        });
                    } else {
                        // The loader refused synchronously (bad sub-BSP list).
                        build.failed.push(name);
                        build.done += 1;
                    }
                }
                self.publish_ui();
            }
        }
    }

    /// Record a load failure for the map being built (MapLoadFailed handler).
    pub(in crate::app) fn shader_cache_map_failed(&mut self, request_id: u64) {
        if let Some(build) = self.shader_cache.active.as_mut() {
            if let Some(current) = build.current.as_ref().filter(|current| current.request_id == request_id) {
                build.failed.push(current.name.clone());
                build.done += 1;
                build.current = None;
            }
        }
    }

    pub(in crate::app) fn shader_cache_status(&self) -> ShaderCacheStatus {
        let available = self.shader_cache_build_possible();
        let Some(build) = self.shader_cache.active.as_ref() else {
            let (text, tone) = self.shader_cache.summary.clone().unwrap_or_else(|| if available {
                ("Idle".to_owned(), Tone::Dim)
            } else {
                ("Available from the main menu only".to_owned(), Tone::Faint)
            });
            return ShaderCacheStatus { running: false, available, text, tone, progress: None };
        };
        if matches!(build.phase, Phase::Scanning(_)) {
            return ShaderCacheStatus {
                running: true, available, text: "Scanning installed maps...".into(), tone: Tone::Warning,
                progress: Some((0.0, "Scanning".into())),
            };
        }
        let total = build.maps.len().max(1);
        let (stage, part) = match build.current.as_ref() {
            Some(current) if current.uploaded_at.is_none() => (format!("{}: preparing", current.name), 0.25),
            Some(current) => {
                let queued = crate::pipeline_jobs::pending_jobs() + crate::pipeline_jobs::active_compiles();
                (if queued > 0 {
                    format!("{}: compiling ({queued} queued)", current.name)
                } else {
                    format!("{}: settling", current.name)
                }, 0.75)
            }
            None => ("starting".to_owned(), 0.0),
        };
        let fraction = ((build.done as f32 + part) / total as f32).clamp(0.0, 1.0);
        let elapsed = build.started.elapsed();
        let eta = (build.done > 0).then(|| {
            let per_map = elapsed.as_secs_f64() / build.done as f64;
            let remaining = build.maps.len().saturating_sub(build.done) as f64 * per_map;
            format!(" \u{b7} ETA {}", format_duration(Duration::from_secs_f64(remaining)))
        }).unwrap_or_default();
        let failed = if build.failed.is_empty() { String::new() } else { format!(" \u{b7} {} failed", build.failed.len()) };
        ShaderCacheStatus {
            running: true,
            available,
            text: stage,
            tone: Tone::Warning,
            progress: Some((fraction, format!("{} / {} maps \u{b7} {:.0}% \u{b7} {}{eta}{failed}",
                build.done, build.maps.len(), fraction * 100.0, format_duration(elapsed)))),
        }
    }
}
