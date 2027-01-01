use crate::{
    scene::{BspMapStats, MapLoadTimings, PreparedMap},
    thread_activity::{Task, ThreadActivitySample},
    ui::VsyncMode,
};
use std::{path::PathBuf, sync::Arc, time::Instant};

#[derive(Clone, Debug, Default)]
pub struct LoadProgressState {
    pub label: String,
    pub completed: u64,
    pub total: u64,
}
#[derive(Default)]
pub struct LoadProgress(std::sync::Mutex<LoadProgressState>);
impl LoadProgress {
    pub fn set(&self, label: impl Into<String>, completed: u64, total: u64) {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = LoadProgressState { label: label.into(), completed, total };
    }
    pub fn snapshot(&self) -> LoadProgressState { self.0.lock().unwrap_or_else(|e| e.into_inner()).clone() }
}

#[derive(Debug, Clone)]
pub struct RenderStats {
    pub history: crate::performance::HudHistory,
    pub early_submit: bool,
    pub presentmon: crate::presentmon::Snapshot,
    /// Process dedicated VRAM use and OS budget, while the frame card is shown.
    pub vram: Option<[u64; 2]>,
    pub scene: crate::performance::SceneCounts,
    pub fps: f64,
    pub frame_ms: f64,
    pub cpu_prepare_ms: f64,
    pub cpu_acquire_ms: f64,
    pub cpu_encode_ms: f64,
    pub cpu_submit_ms: f64,
    pub cpu_present_ms: f64,
    pub dynamic_model_prepare_ms: f64,
    pub dynamic_model_surfaces: u32,
    pub dynamic_model_vertices: u64,
    pub dynamic_model_indices: u64,
    pub gpu_ms: Option<f64>,
    pub gpu_depth_ms: Option<f64>,
    pub gpu_hiz_ms: Option<f64>,
    pub gpu_cull_ms: Option<f64>,
    pub gpu_cluster_ms: Option<f64>,
    pub gpu_world_ms: Option<f64>,
    pub gpu_fx_sprites_ms: Option<f64>,
    pub gpu_post_ms: Option<f64>,
    pub gpu_ui_ms: Option<f64>,
    pub cull_visible: u32,
    pub cull_frustum_rejected: u32,
    pub cull_hiz_rejected: u32,
    pub cull_pvs_rejected: u32,
    pub cull_area_rejected: u32,
    /// Main world pass program binds last frame: specialized, general.
    pub world_program_binds: (u32, u32),
    pub world_shader_programs: WorldShaderPrograms,
    pub input_event_to_sim_ms: Option<f64>,
    pub input_sim_to_render_ms: Option<f64>,
    pub input_event_to_latch_ms: Option<f64>,
    pub input_latch_to_submit_ms: Option<f64>,
    pub input_latch_to_present_call_ms: Option<f64>,
    pub input_event_to_present_call_ms: Option<f64>,
    pub input_event_to_present_call_max_ms: Option<f64>,
    pub input_latency_samples: u32,
    pub msaa_samples: u32,
    pub vsync: VsyncMode,
    pub threads: Arc<[ThreadActivitySample]>,
}

/// Program binds are actual main-pass state changes, not estimated sort savings.
#[derive(Debug, Clone, Copy, Default)]
pub struct WorldShaderPrograms {
    pub requested: u8,
    pub active: u8,
    /// General, specialized, minimal, generated.
    pub binds: [u32; 5],
    /// A requested world variant is still compiling in the background.
    pub pending: bool,
}

#[derive(Debug, Clone)]
pub struct SurfaceInspectorSection {
    pub title: String,
    pub lines: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct SurfaceInspectorInfo {
    /// Human-facing category shown in the trace panel (WORLD SURFACE, ENTITY, ...).
    pub kind: String,
    /// Primary identity: material name, entity/model label, etc.
    pub title: String,
    /// Small set of high-value fields rendered prominently as label/value rows.
    pub summary: Vec<(String, String)>,
    /// Human-oriented grouped details. The raw diagnostic dump stays in `lines`.
    pub sections: Vec<SurfaceInspectorSection>,
    /// Complete diagnostic dump exported by Ctrl+C from the Trace popup.
    pub lines: Vec<String>,
    /// Protocol entity hit by the trace, when applicable. App-side enrichment uses
    /// this to add classname/spawn vars/client state without moving game state to
    /// the render thread.
    pub hit_entity_num: Option<u16>,
    /// Inline BSP model number (`*N`) for brush-model hits.
    pub hit_inline_model: Option<u32>,
}

/// Consecutive wall-clock laps for diagnosing one long, serial piece of work
/// (map upload, first world frame). Each lap starts where the previous one
/// ended, so the laps cover the measured span without gaps. A recorder that
/// was not started never reads the clock or allocates.
#[derive(Debug, Clone, Default)]
pub struct LapRecorder {
    pub laps: Vec<(&'static str, f64)>,
    last: Option<Instant>,
}

impl LapRecorder {
    pub fn started() -> Self {
        Self { laps: Vec::with_capacity(64), last: Some(Instant::now()) }
    }

    pub fn started_if(enabled: bool) -> Self {
        if enabled { Self::started() } else { Self::default() }
    }

    pub fn lap(&mut self, name: &'static str) {
        if let Some(last) = self.last.as_mut() {
            let now = Instant::now();
            self.laps.push((name, now.duration_since(*last).as_secs_f64() * 1000.0));
            *last = now;
        }
    }

    pub fn total_ms(&self) -> f64 {
        self.laps.iter().map(|(_, ms)| ms).sum()
    }

    /// Costliest laps first; laps below `min_ms` are folded into one entry.
    pub fn summary(&self, min_ms: f64) -> String {
        let mut sorted = self.laps.clone();
        sorted.sort_by(|a, b| b.1.total_cmp(&a.1));
        let (shown, small): (Vec<_>, Vec<_>) = sorted.into_iter().partition(|(_, ms)| *ms >= min_ms);
        let mut parts = shown.iter().map(|(name, ms)| format!("{name} {ms:.1}")).collect::<Vec<_>>();
        if !small.is_empty() {
            let rest: f64 = small.iter().map(|(_, ms)| ms).sum();
            parts.push(format!("{} other(s) {rest:.1}", small.len()));
        }
        parts.join(" | ")
    }
}

/// Optional world content that is only built during a full world upload. The
/// app compares these with the requested settings, so a feature the resident
/// world lacks is always reported as pending instead of silently not drawing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct WorldBuiltFeatures {
    /// Promoted water pools (every r_oceanType except 0).
    pub ocean: bool,
    /// Coral reef (r_reef above 0).
    pub reef: bool,
    /// Simplified LODs of compiled BSP models (r_md3AutoLod).
    pub bsp_model_lod: bool,
}

/// Water pools built for a world that was uploaded without them.
pub struct OceanPrepared {
    pub promoted: Vec<crate::ocean::appearance::PromotedOcean>,
    /// The map's shore bake; None where no pool has a shore to bake.
    pub coastal: Option<Arc<crate::ocean::bathymetry::Job>>,
}

/// What the promoted water surface is doing right now.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum WaterSurfaceStatus {
    /// Stock water is selected, or no world is loaded.
    #[default]
    Off,
    Ready,
    /// The map was loaded without promoted water, and its surfaces are being built now.
    Preparing,
    /// Shaders are still compiling; stock water draws until they are ready.
    Compiling,
    /// The loaded map has no water the promoted renderers can replace.
    NoWater,
    /// The selected renderer could not be built; stock water stays.
    Failed,
}

#[derive(Debug, Clone, Default)]
pub struct WorldUploadTimings {
    /// Set by a full world upload; `None` when only materials were updated.
    pub built: Option<WorldBuiltFeatures>,
    /// Gap-free laps through `load_map`/`build_world`, for locating the cost
    /// of the single blocking render-thread upload.
    pub segments: LapRecorder,
    /// A Render Studio world swap reused resident geometry and textures.
    pub studio_world_reused: bool,
    /// A remap requested new geometry and required the compatibility full-world path.
    pub remap_full_fallback: bool,
    pub vertex_buffer_ms: f64,
    /// Indexed-geometry CPU preparation and patch LOD generation.
    pub vertex_cpu_ms: f64,
    /// WGPU buffer creation and queue submission on the calling thread.
    pub vertex_gpu_calls_ms: f64,
    /// Material-usage classification before world upload (small CPU cost).
    pub texture_classify_ms: f64,
    /// Skybox image CPU averaging, before texture WGPU calls.
    pub skybox_average_ms: f64,
    /// Number of primary skybox face slots sampled (0 or 6, never PVS-dependent).
    pub skybox_face_references: usize,
    /// Number of distinct skybox texture indices averaged/cached.
    pub skybox_unique_images: usize,
    /// Worker compute time; can overlap the vertex stage, not additive to load time.
    pub texture_encode_cpu_ms: f64,
    /// Actual render-thread time awaiting the colour/companion BC worker.
    pub texture_encode_wait_ms: f64,
    /// WGPU image creation/queue API time; NOT measured GPU execution.
    pub texture_gpu_calls_ms: f64,
    pub lightmap_encode_cpu_ms: f64,
    pub lightmap_encode_wait_ms: f64,
    pub lightmap_gpu_calls_ms: f64,
    pub texture_upload_ms: f64,
    pub lightmap_upload_ms: f64,
    pub reflection_probe_upload_ms: f64,
    pub batch_bind_groups_ms: f64,
    pub cull_resources_ms: f64,
    pub lighting_resources_ms: f64,
    pub pipeline_create_ms: f64,
    pub visibility_tables_ms: f64,
    pub grass_upload_ms: f64,
    pub finalize_ms: f64,
    /// `load_map` work before `build_world` (fog install, detail textures).
    pub pre_build_ms: f64,
    /// Snow-shell mesh build at the top of `build_world`.
    pub snow_shell_ms: f64,
    /// CPU-side copies for the inspector and static AO, before the vertex upload.
    pub prelude_ms: f64,
    /// Cull and froxel bind groups created after `build_world` returns.
    pub post_bind_groups_ms: f64,
    /// Videos, light buffer, static AO request, weather and fog sync.
    pub post_misc_ms: f64,
    /// Planar reflection resources and `rebuild_frame_plan`.
    pub frame_plan_ms: f64,
    /// `activate_world_pipeline_variant`.
    pub variant_ms: f64,
    /// Upward water faces eligible for the ocean modes.
    pub ocean_water_batches: u32,
    pub promoted_oceans: Vec<crate::ocean::appearance::PromotedOcean>,
}

#[derive(Debug)]
pub enum ScreenshotOutput {
    Saved(PathBuf),
    FrontendSceneSaved(PathBuf),
    Clipboard,
    VideoFrame {
        frame_index: u64,
        width: u32,
        height: u32,
        bgra: Vec<u8>,
        depth_f32le: Option<Vec<u8>>,
        timing: VideoFrameTiming,
    },
}

/// Recycled byte buffers for video-frame readbacks (Render Studio export).
/// The FFmpeg writer hands each frame back after its pipe write, so the next
/// readback copies into resident pages instead of faulting in a fresh one.
static VIDEO_FRAME_POOL: std::sync::Mutex<Vec<Vec<u8>>> = std::sync::Mutex::new(Vec::new());

/// An empty buffer with at least `len` bytes of capacity, recycled if possible.
pub fn take_video_frame_buffer(len: usize) -> Vec<u8> {
    let mut pool = VIDEO_FRAME_POOL.lock().unwrap_or_else(|error| error.into_inner());
    match pool.iter().position(|buffer| buffer.capacity() >= len) {
        Some(index) => {
            let mut buffer = pool.swap_remove(index);
            buffer.clear();
            buffer
        }
        None => Vec::with_capacity(len),
    }
}

pub fn recycle_video_frame_buffer(buffer: Vec<u8>) {
    let mut pool = VIDEO_FRAME_POOL.lock().unwrap_or_else(|error| error.into_inner());
    if pool.len() < 8 { pool.push(buffer); }
}

/// Release pooled frame memory once an export ends.
pub fn clear_video_frame_pool() {
    VIDEO_FRAME_POOL.lock().unwrap_or_else(|error| error.into_inner()).clear();
}

pub use jka_studio::render_studio_profile::VideoFrameTiming;

#[derive(Clone, Debug)]
pub struct PhotoProgress {
    pub status: String,
    pub completed: u64,
    pub total: u64,
    pub eta_seconds: Option<u64>,
}

pub enum UserEvent {
    FishingWave(crate::ocean::FishingWaveSample),
    /// The visible fish that answers a `RenderSnapshot::fish_claims` entry.
    FishPicked(crate::renderer::FishPick),
    MarineCall(crate::renderer::MarineSound),
    Update(crate::updater::Event),
    /// Credential Manager enumeration completes on a separate thread; the main
    /// window must not wait for it to show its first interactive frame.
    SavedAccountsReady(Result<Vec<crate::credential_store::SavedAccount>, String>),
    ConsoleCommand(String, Option<std::sync::mpsc::Sender<()>>),
    GammaPrepared(u64),
    HardwareGamma(crate::display_gamma::Status),
    ScreenshotFinished(Result<ScreenshotOutput, String>),
    PhotoCaptureProgress(PhotoProgress),
    PhotoCaptureFinished(Result<Vec<ScreenshotOutput>, String>),
    /// `vram` is process dedicated-VRAM (usage, OS budget) after the scene
    /// settled; `scenes` counts the retained Studio scenes at that point.
    StudioSourceReady { id: u64, error: Option<String>, vram: Option<(u64, u64)>, scenes: usize },
    #[cfg(test)]
    StudioTestScenePresented { overlap: bool },
    HdrOutputChanged { status: String, active: bool, available_modes: u8 },
    RendererReady {
        supported_msaa: Vec<u32>,
        wireframe_supported: bool,
        hdr_output_status: String,
        hdr_output_active: bool,
        hdr_available_modes: u8,
        adapter_name: String,
        adapter_type: String,
    },
    CompanionReady { id: u32 },
    CompanionError { id: u32, error: String },
    RendererFirstFrame,
    /// Live display resize acknowledged by a successfully presented frame.
    VideoDisplayPresented(u64),
    /// No frame has presented yet and the window has been unfocused/hidden for
    /// a while (Alt+Tab during launch): startup continues without one.
    RendererStartupUnpresented,
    /// The outgoing renderer has presented the restart loading screen, so its
    /// swapchain can now be retired without exposing a stale gameplay frame.
    RendererRestartLoadingPresented,
    SettingsUpdatePresented(u64),
    /// First presented frame that draws the world with no loading screen over
    /// it, for the load named by `UiSnapshot::map_visible_request`.
    MapVisible { request_id: u64, at: std::time::Instant },
    SettingsUpdateFinished(u64),
    /// Emitted only after a frame with egui has successfully presented.
    RendererFirstMenuFrame,
    /// The renderer presented a frame whose egui paint data carried this token.
    /// Sent once per distinct token; drives the menu stage fade clock.
    FrontendStagePresented(u64),
    /// A successful present of the authored menu camera and its scene draws.
    FrontendScenePresented(crate::renderer::FrontendSceneToken),
    /// WGPU main-menu effects are compositing (egui can stop painting its fallback still).
    NeonMenuCompositorReady,
    /// An asynchronously decoded placeholder (not the live 3D scene).
    FrontendSceneCacheReady { path: PathBuf, generation: u64, image: Option<egui::ColorImage> },
    /// Footsteps and landings the renderer found in standing water; the game
    /// thread plays the engine's own splash effects for them.
    WaterSplashes(Vec<crate::weather::wake::WaterSplash>),
    /// Vehicles the renderer's wake simulation has hitting, leaving or skimming the sea.
    VehicleWaterSounds(Vec<crate::vehicle_fx::WaterSound>),
    RenderStats(RenderStats),
    RendererError(String),
    RiverUpdated {id:crate::river_authoring::Id,result:Result<crate::river_runtime::LocalSource,String>},
    RiverSourceUpdated {
        id: crate::river_authoring::Id,
        controls: crate::river_authoring::LiveControls,
        source: crate::river_runtime::LocalSource,
        error: Option<String>,
    },
    SurfaceInspected(Option<SurfaceInspectorInfo>),
    MapLoadProgress {
        request_id: u64,
        task: Task,
        completed: u32,
        total: u32,
    },
    WorldGiProgress { progress: Option<(u32, &'static str)> },
    StaticAoProgress {
        completed: u32,
        total: u32,
    },
    SunBakeProgress {
        completed: u32,
        stage: crate::renderer::SunBakeStage,
    },
    /// Original authored-sun removal calibration result (not static-sun relighting progress).
    BakedSunAutoStatus(crate::renderer::BakedSunAutoStatus),
    WaterSurfaceStatus(WaterSurfaceStatus),
    /// Answer to `RenderCommand::PrepareOcean`. An error leaves stock water until the map is loaded again.
    OceanPrepared { map_hash: u64, result: Result<OceanPrepared, String> },
    BakedSunDirectionStatus(crate::renderer::BakedSunDirectionStatus),
    /// Targeted current-BSP acoustic preparation requested by `snd_restart`.
    /// This does not rebuild or upload the rendered world.
    SteamAudioScenePrepared {
        request_id: u64,
        map_name: String,
        result: Result<crate::scene::PreparedSteamAudioScene, String>,
    },
    SteamAudioBakeProgress {
        request_id: u64,
        map_name: String,
        progress: f32,
    },
    SteamAudioBakeFinished {
        request_id: u64,
        map_name: String,
        result: Result<crate::steam_audio::SteamAudioBakeData, String>,
        elapsed_ms: f64,
    },
    /// A worker-resolved remap stage plan. Not a map load: no BSP, collision,
    /// or texture source allocations were cloned while preparing this message.
    ShaderRemapPrepared {
        request_id: u64,
        started: Instant,
        name: String,
        base_texture_count: usize,
        result: Result<Box<crate::scene::PreparedRemapPlan>, String>,
    },
    /// CPU-only vote prewarm result. Never touches the live renderer or CGame.
    VoteMapPrewarmed {
        token: u64,
        result: Result<Box<PreparedMap>, String>,
        elapsed_ms: f64,
    },
    MapPrepared {
        request_id: u64,
        started: Instant,
        name: String,
        map: Box<PreparedMap>,
        fx_light_promotion: Arc<crate::fx::light_promotion::FxLightPromotionCatalog>,
    },
    /// Rapier static-world mesh built on a worker after client physics was
    /// enabled on an already-loaded map.
    PhysicsMeshReady {
        label: String,
        result: Result<crate::cgame_shared::PhysicsMapMesh, String>,
    },
    MapFailed {
        request_id: u64,
        started: Instant,
        name: String,
        error: String,
    },
    WorldFirstPresentedAfterBackground { request_id: u64, name: String },
    WorldUploaded {
        presented: bool,
        rc_hit_table_needs_upload: bool,
        request_id: u64,
        name: String,
        triangles: usize,
        batches: usize,
        upload_ms: f64,
        upload_timings: WorldUploadTimings,
        first_frame_ms: f64,
        timings: MapLoadTimings,
        bsp_stats: Option<BspMapStats>,
    },
}
