//! Overlay.
use super::ui_slang::UiShader;
use std::collections::BTreeSet;
use crate::renderer::{
    append_vignette_vertices, create_menu_backdrop_resources, create_screen_fx_pipeline,
    load_ui_key_atlas, pipeline_hash, try_load_texture_asset,
    try_load_texture_asset_from_search_path, try_load_ui_font_asset, ui, upload_texture, Arc,
    AssetSearchPath, EguiRenderData, FxBlend, GpuImage, HashMap, Instant, Mat4,
    MenuBackdropResources, Path, PathBuf, PipelineJobKey, Renderer, TextureData, UiSnapshot,
    UiVertex, Vec3, SCREEN_FX_BUFFER_BYTES, UI_BUFFER_BYTES, UI_DYNAMIC_BUFFER_BYTES,
    UI_TRANSIENT_BUFFER_BYTES, UI_ICON_SHADER_MAX_VERTICES, ENEMY_ICON_SHADER_MAX_VERTICES,
};

/// Shader source tags are sent through the existing UiVertex without adding
/// attributes or changing the native UI WGSL pipeline layout.
fn ui_shader_icon_index(source: f32) -> Option<usize> {
    let index = source - ui::ICON_SHADER_SOURCE_BASE;
    if index >= 0.0 && index < ui::ICON_NAMES.len() as f32 && index.fract() == 0.0 {
        Some(index as usize)
    } else { None }
}

/// Unified shader cache key: native icon indices first, then extension slots.
const MAX_UI_HUD_ATLAS_IMAGE_SLOTS: usize = 128; // script APIs remain capped at 32
const USER_SHADER_INDEX_BASE: usize = ui::ICON_NAMES.len() + MAX_UI_HUD_ATLAS_IMAGE_SLOTS;
// A changing player icon is not an atlas slot or extension command index.
const ENEMY_INFO_SHADER_INDEX: usize = usize::MAX;

fn ui_user_shader_draw_index(source: f32) -> Option<usize> {
    let index = source - ui::EXT_USER_SHADER_SOURCE_BASE;
    if index >= 0.0 && index < (64 * crate::extensions::MAX_HUD_COMMANDS) as f32
        && index.fract() == 0.0 { Some(index as usize) } else { None }
}

fn ui_shader_material_index(source: f32) -> Option<usize> {
    // Every shader tag is >= ENEMY_INFO_SHADER_SOURCE (512); ordinary texture
    // sources are small. Reject those first: this runs per UI triangle every
    // frame, and the fract() tests below are library calls on baseline x86-64.
    if !(source >= ui::ENEMY_INFO_SHADER_SOURCE) { return None; }
    if source == ui::ENEMY_INFO_SHADER_SOURCE { return Some(ENEMY_INFO_SHADER_INDEX); }
    if let Some(index) = ui_user_shader_draw_index(source) {
        return Some(USER_SHADER_INDEX_BASE + index);
    }
    if let Some(index) = ui_shader_icon_index(source) { return Some(index); }
    let index = source - ui::EXT_IMAGE_SHADER_SOURCE_BASE;
    if index >= 0.0 && index < MAX_UI_HUD_ATLAS_IMAGE_SLOTS as f32
        && index.fract() == 0.0
    { Some(ui::ICON_NAMES.len() + index as usize) } else { None }
}

const MAX_HUD_SHADED_DRAWS: usize = 128;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(in crate::renderer) struct HudShaderUniform {
    atlas_rect: [f32; 4],
    values: [f32; 4],
    clock: [f32; 4],
}

pub(in crate::renderer) struct HudShaderGpu {
    layout: wgpu::PipelineLayout,
    uniforms: wgpu::Buffer,
    group: wgpu::BindGroup,
    stride: usize,
    pending: Vec<u8>,
    // A shader can draw into either the native sRGB UI view or its encoded
    // UNORM alias (RGBA UNORM for the HDR UI canvas). Pipeline targets must
    // exactly match the active render-pass attachment's format.
    pipelines: HashMap<String, HashMap<wgpu::TextureFormat, wgpu::RenderPipeline>>,
    requested: HashMap<String, HashMap<wgpu::TextureFormat, u64>>,
}

impl HudShaderGpu {
    fn new(device: &wgpu::Device, atlas_layout: &wgpu::BindGroupLayout) -> Self {
        let stride = device.limits().min_uniform_buffer_offset_alignment.max(256) as usize;
        let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Extension HUD shader uniforms"),
            size: (stride * MAX_HUD_SHADED_DRAWS) as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let uniform_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Extension HUD shader params layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: true,
                    min_binding_size: std::num::NonZeroU64::new(std::mem::size_of::<HudShaderUniform>() as u64),
                },
                count: None,
            }],
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Extension HUD shader params"), layout: &uniform_layout,
            entries: &[wgpu::BindGroupEntry { binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &uniforms, offset: 0,
                    size: std::num::NonZeroU64::new(std::mem::size_of::<HudShaderUniform>() as u64),
                }),
            }],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Extension HUD shader pipeline layout"),
            bind_group_layouts: &[Some(atlas_layout), Some(&uniform_layout)],
            immediate_size: 0,
        });
        Self { layout, uniforms, group, stride, pending: Vec::new(), pipelines: HashMap::new(), requested: HashMap::new() }
    }

    fn append(&mut self, uniform: HudShaderUniform) -> Option<u32> {
        let slot = self.pending.len() / self.stride;
        if slot >= MAX_HUD_SHADED_DRAWS { return None; }
        self.pending.extend_from_slice(bytemuck::bytes_of(&uniform));
        self.pending.resize((slot + 1) * self.stride, 0);
        Some((slot * self.stride) as u32)
    }
}

pub(in crate::renderer) struct PendingUiLevelshot {
    pub(in crate::renderer) key: String,
    pub(in crate::renderer) map_name: String,
    pub(in crate::renderer) game: Option<PathBuf>,
}

pub(in crate::renderer) struct ScreenFxTexture {
    pub(in crate::renderer) _image: GpuImage,
    pub(in crate::renderer) bind_group: wgpu::BindGroup,
    pub(in crate::renderer) encoded_bind_group: wgpu::BindGroup,
}

/// Keep authored 2D stages and implicit atlas materials in the same encoded
/// sampling domain. The alternate view aliases the original texture allocation.
fn encoded_image_view(image: &GpuImage) -> wgpu::TextureView {
    if image._texture.format() == wgpu::TextureFormat::Rgba8UnormSrgb {
        image._texture.create_view(&wgpu::TextureViewDescriptor {
            format: Some(wgpu::TextureFormat::Rgba8Unorm),
            ..Default::default()
        })
    } else {
        image.view.clone()
    }
}

pub(in crate::renderer) fn create_ui_texture_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    sampler: &wgpu::Sampler,
    images: [&GpuImage; 12],
    encoded: bool,
) -> wgpu::BindGroup {
    let views: Vec<_> = images.iter().map(|image| {
        if encoded { encoded_image_view(image) } else { image.view.clone() }
    }).collect();
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some(if encoded { "JKA encoded UI textures" } else { "JKA UI textures" }),
        layout,
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&views[0]) },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(sampler) },
            wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&views[1]) },
            wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&views[2]) },
            wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(&views[3]) },
            wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::TextureView(&views[4]) },
            wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::TextureView(&views[5]) },
            wgpu::BindGroupEntry { binding: 7, resource: wgpu::BindingResource::TextureView(&views[6]) },
            wgpu::BindGroupEntry { binding: 8, resource: wgpu::BindingResource::TextureView(&views[7]) },
            wgpu::BindGroupEntry { binding: 9, resource: wgpu::BindingResource::TextureView(&views[8]) },
            wgpu::BindGroupEntry { binding: 10, resource: wgpu::BindingResource::TextureView(&views[9]) },
            wgpu::BindGroupEntry { binding: 11, resource: wgpu::BindingResource::TextureView(&views[10]) },
            wgpu::BindGroupEntry { binding: 12, resource: wgpu::BindingResource::TextureView(&views[11]) },
        ],
    })
}

/// Rhai HUD image jobs use the existing priority-based asset pool, never a
/// dedicated thread. Both caches are scoped to this renderer/game mount and
/// are dropped when the extension HUD or active game is reset.
pub(in crate::renderer) struct UiExtImageLoader {
    base: PathBuf,
    game: Option<PathBuf>,
    // Game-specific VFS identity, independent of fs_game's directory name.
    // JK2 and JKA reuse HUD qpaths (including gfx/hud/hudleft).
    jk2_version: Option<u8>,
    results_tx: std::sync::mpsc::Sender<UiExtImageResult>,
    results: std::sync::mpsc::Receiver<UiExtImageResult>,
    cache: Arc<std::sync::Mutex<UiExtImageCache>>,
    pending: bool,
}

#[derive(Default)]
struct UiExtImageCache {
    /// The shader library failed to load once; do not retry per image set.
    /// The library itself is not kept here: each image-set change borrows the
    /// process-wide shared one (`materials::shared_shader_library`), so a
    /// ~30 MiB menu library is not kept alive in game.
    shader_library_failed: bool,
    /// Previously decoded authored stages: do not reparse/redecode an icon.
    stages: HashMap<String, Vec<crate::fx::draw::FxMaterial>>,
}

struct UiExtImageResult {
    wanted: Vec<String>,
    // Variable-sized native-resolution artwork, packed on the asset worker.
    atlas: TextureData,
    uvs: Vec<([f32; 2], [f32; 2])>,
    source_dimensions: Vec<Option<[u32; 2]>>,
    shader_flags: Vec<bool>,
    shader_stages: Vec<(usize, Vec<crate::fx::draw::FxMaterial>)>,
    /// Names decoded for a `{name}.slang` override; see `UiSnapshot`.
    overrides: Vec<String>,
}

impl UiExtImageLoader {
    fn start(base: PathBuf, game: Option<PathBuf>, jk2_version: Option<u8>) -> Self {
        let (results_tx, results) = std::sync::mpsc::channel();
        Self {
            base, game, jk2_version, results_tx, results,
            cache: Arc::new(std::sync::Mutex::new(UiExtImageCache::default())),
            pending: false,
        }
    }

    /// Submit CPU-only work without waiting. If the queue is full, leave the
    /// request unmarked so the renderer can retry on its next UI update.
    fn enqueue(&mut self, wanted: Vec<String>, overrides: Vec<String>, max_texture_size: u32) -> bool {
        let Some(pool) = crate::asset_jobs::pool() else { return false; };
        let cache = Arc::downgrade(&self.cache);
        let base = self.base.clone();
        let game = self.game.clone();
        let jk2_version = self.jk2_version;
        let complete = self.results_tx.clone();
        let queued = pool.submit_task(crate::asset_jobs::AssetPriority::Medium, move || {
            // A HUD unload or game switch invalidates its cache and cancels
            // queued work before any costly shader-library parsing begins.
            let Some(cache) = cache.upgrade() else { return; };
            // Pin this job to its requested game: a live game switch must not
            // make an in-flight atlas read the other game's same-named art.
            let mut assets = match AssetSearchPath::open_game_as(&base, game.as_deref(), jk2_version) {
                Ok(assets) => assets,
                Err(err) => {
                    eprintln!("Extension HUD image asset search: {err}");
                    let count = wanted.len();
                    let (atlas, uvs) = assemble_native_icon_atlas(
                        vec![None; count], max_texture_size,
                    );
                    let _ = complete.send(UiExtImageResult {
                        wanted, atlas, uvs,
                        source_dimensions: vec![None; count],
                        shader_flags: vec![false; count],
                        shader_stages: Vec::new(),
                        overrides,
                    });
                    return;
                }
            };
            let mut cache = cache.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            let shaders = if cache.shader_library_failed { None } else {
                let started = Instant::now();
                let mut warnings = Vec::new();
                let shaders = match crate::materials::shared_shader_library(
                    &mut assets, &mut warnings, None, false,
                ) {
                    Ok((library, _)) => Some(library),
                    Err(err) => {
                        eprintln!("Extension HUD shader library: {err}");
                        cache.shader_library_failed = true;
                        None
                    }
                };
                rverbose!(1, "UI extension shader library ready on asset worker in {:.1} ms",
                    started.elapsed().as_secs_f64() * 1000.0);
                for warning in warnings {
                    rverbose!(3, "Extension HUD shader library: {warning}");
                }
                shaders
            };
            let (images, shader_flags, source_dimensions) = decode_ui_extension_images(
                &mut assets, shaders.as_deref(), &wanted, &overrides,
            );
            // Reuse the *same* native-res shelf packer/gutters/size budget as
            // ordinary JKA HUD icons. Nothing gets resampled to 256x256.
            // Packing is off-thread and only runs after the image set changes.
            let (atlas, uvs) = assemble_native_icon_atlas(images, max_texture_size);
            let mut shader_stages = Vec::new();
            let mut stage_resolver: Option<Box<dyn crate::fx::FxMaterialResolver>> = None;
            for (index, &authored) in shader_flags.iter().enumerate() {
                if !authored { continue; }
                let name = &wanted[index];
                if !cache.stages.contains_key(name) {
                    if stage_resolver.is_none() {
                        stage_resolver = AssetSearchPath::open_game_as(&base, game.as_deref(), jk2_version)
                            .ok().and_then(|assets|
                                crate::fx::new_fx_material_resolver(assets).ok());
                    }
                    let stages = stage_resolver.as_mut()
                        .and_then(|resolver| resolver.fx_material_stages_if_present(name))
                        .unwrap_or_default();
                    cache.stages.insert(name.clone(), stages);
                }
                shader_stages.push((
                    ui::ICON_NAMES.len() + index,
                    cache.stages.get(name).cloned().unwrap_or_default(),
                ));
            }
            drop(cache);
            let _ = complete.send(UiExtImageResult {
                wanted, atlas, uvs, source_dimensions, shader_flags, shader_stages, overrides,
            });
        });
        if queued { self.pending = true; }
        queued
    }
}

type NativeIconAtlas = (TextureData, Vec<([f32; 2], [f32; 2])>, Vec<bool>);

pub(in crate::renderer) struct NativeIconJob {
    scope: (Option<PathBuf>, Option<u8>),
    receiver: std::sync::mpsc::Receiver<NativeIconAtlas>,
    started: Instant,
}

impl Renderer {
    pub(in crate::renderer) fn set_ui(&mut self, mut ui_state: UiSnapshot) {
        let needs_key_atlas = !self.ui_keys_loaded && ui_state.movement_keys.mode != 0;
        // The app is not the owner of pipeline jobs; preserve the render-thread
        // status when a gameplay/menu UI snapshot arrives between samples.
        // The app never owns GPU atlas placement. Do not overwrite the UV
        // lookup after a scroll/HUD snapshot arrives on the render thread.
        ui_state.icon_atlas_uvs.clone_from(&self.ui_state.icon_atlas_uvs);
        ui_state.icon_shader_flags.clone_from(&self.ui_state.icon_shader_flags);
        ui_state.extension_shader_flags.clone_from(&self.ui_state.extension_shader_flags);
        ui_state.extension_image_dimensions.clone_from(&self.ui_state.extension_image_dimensions);
        ui_state.extension_image_uvs.clone_from(&self.ui_state.extension_image_uvs);
        // The app requests an atlas, but cannot publish new indices before its
        // GPU texture and UVs are ready. Keep the drawable names paired with
        // the committed atlas until sync_ui_extension_images() installs both.
        self.ui_ext_requested_images = std::mem::take(&mut ui_state.extension_images);
        ui_state.extension_images.clone_from(&self.ui_ext_image_key);
        // Keep the previous HUD chrome visible while the replacement atlas is
        // being decoded; switching to native must not show an empty HUD.
        self.ui_ext_requested_hud_style = ui_state.video.hud_style;
        if self.ui_ext_requested_images != self.ui_ext_image_key {
            ui_state.video.hud_style = self.ui_state.video.hud_style;
        }
        // Likewise the clean font: loaded once by the renderer, never by the app.
        ui_state.clean_font.clone_from(&self.ui_clean_font_metrics);
        ui_state.avatar_atlas.clone_from(&self.ui_avatar_atlas);
        ui_state.chat_emoji_atlas.clone_from(&self.ui_state.chat_emoji_atlas);
        ui_state.shader_compile_hud.clone_from(&self.ui_state.shader_compile_hud);
        ui_state.fluid_spawn_progress = self.ui_state.fluid_spawn_progress;
        ui_state.ponlai_sky_progress = self.ui_state.ponlai_sky_progress;
        ui_state.marine_fish_progress = self.ui_state.marine_fish_progress;
        ui_state.reef_progress = self.ui_state.reef_progress;
        ui_state.ocean_progress = self.ui_state.ocean_progress;
        ui_state.river_progress = self.ui_state.river_progress;
        self.ui_state = ui_state;
        if needs_key_atlas {
            self.load_ui_key_atlas_now();
        }
        self.load_ui_icons_if_needed();
        self.sync_ui_team_icons();
        self.sync_enemy_icon_shader();
        self.sync_ui_extension_images();
        self.sync_ui_chat_emojis();
        self.sync_ui_loading_background();
        // The download menu's icons change with the page, not with transient state.
        if self.ui_state.settings_page.as_ref().is_some_and(|page| page.downloads.is_some()) {
            self.sync_ui_avatars();
        }
        self.rebuild_ui();
    }

    /// Set rapidly changing scope/binocular/rocket state independently of
    /// SetUi and SetTransientUi. Vertices are late-latched at render time.
    pub(in crate::renderer) fn set_combat_ui(
        &mut self,
        zoom_scope: Option<ui::UiZoomScope>,
        rocket_lock: Option<ui::UiRocketLock>,
        hack_progress: Option<ui::UiHackProgress>,
    ) {
        // The crosshair sits in the cached transient HUD for fixed crosshairs
        // and in the late-latched tail for projected ones. Zoom only changes
        // static crosshair visibility on entry/exit; the use timer changes the
        // *bar geometry* every game tick while hacking is active.
        let zoom_was_active = self.ui_state.zoom_scope.is_some();
        let hack_was_active = self.ui_state.hack_progress.is_some();
        self.ui_state.zoom_scope = zoom_scope;
        self.ui_state.rocket_lock = rocket_lock;
        self.ui_state.hack_progress = hack_progress;
        self.load_ui_icons_if_needed();
        if (zoom_was_active != self.ui_state.zoom_scope.is_some()
                && self.ui_state.crosshair.scope_mode != 1)
            || hack_was_active || hack_progress.is_some()
        {
            self.rebuild_transient_ui();
        }
    }

    pub(in crate::renderer) fn set_extension_hud(
        &mut self,
        widgets: Vec<crate::extensions::PlacedHudWidget>,
        hidden: crate::extensions::NativeHudMask,
        images: Vec<String>,
        shaders: Vec<(String, String)>,
    ) {
        let shaders_changed = self.hud_shader_sources != shaders;
        if shaders_changed {
            self.hud_shader_sources = shaders;
            if self.hud_shader_sources.is_empty() {
                // Disabling extensions releases their shader GPU state.
                self.hud_shader_gpu = None;
            } else {
                let device = &self.device;
                let atlas_layout = &self.ui_texture_layout;
                let gpu = self.hud_shader_gpu.get_or_insert_with(||
                    HudShaderGpu::new(device, atlas_layout));
                gpu.pipelines.clear();
                gpu.requested.clear();
            }
        }
        if !shaders_changed
            && self.ui_state.extension_hud == widgets
            && self.ui_state.native_hidden == hidden
            && self.ui_ext_requested_images == images
        {
            return;
        }
        self.ui_state.extension_hud = widgets;
        self.ui_state.native_hidden = hidden;
        self.ui_ext_requested_images = images;
        self.sync_ui_extension_images();
        // HUD extensions may be the *only* consumers of the native icon atlas.
        // A stock selector need not be visible for native weapon/item/Force art.
        self.load_ui_icons_if_needed();
        // Uses the existing dynamic HUD buffer/pass. No new egui pass or pipeline.
        self.rebuild_dynamic_ui();
    }

    /// Lazily build only active shader variants on the existing background PSO
    /// worker. No shader-module compilation occurs in normal render frames.
    fn ensure_hud_shader_pipeline(&mut self, name: &str, format: wgpu::TextureFormat) {
        if self.hud_shader_gpu.as_ref().is_none_or(|gpu|
            gpu.pipelines.get(name).is_some_and(|variants| variants.contains_key(&format))) {
            return;
        }
        let Some((_, source)) = self.hud_shader_sources.iter().find(|(key, _)| key == name) else { return };
        let id = crate::renderer::pipeline_hash(&(name, source, format));
        // Each (shader, attachment format) pair needs its own job slot. The
        // worker replaces pending jobs sharing a slot, even if their hashes
        // differ, so the UNORM variant must not evict its sRGB counterpart.
        let slot = crate::renderer::pipeline_hash(&(name, format)) as u32;
        let key = crate::renderer::PipelineJobKey::new("hud-user-shader", slot, id);
        if let Some(built) = self.pipeline_jobs.take_ready::<Option<wgpu::RenderPipeline>>(key) {
            if let (Some(gpu), Some(pipeline)) = (self.hud_shader_gpu.as_mut(), built) {
                gpu.pipelines.entry(name.to_string()).or_default().insert(format, pipeline);
            }
            return;
        }
        // Poll only the job state after the initial request. Avoid source or
        // WGPU handle cloning on the render thread while it compiles.
        let Some(gpu) = self.hud_shader_gpu.as_ref() else { return };
        if gpu.requested.get(name).and_then(|variants| variants.get(&format)) == Some(&id) {
            return;
        }
        let device = self.device.clone();
        let layout = gpu.layout.clone();
        let shader_body = source.clone();
        let asset = name.to_string();
        if self.pipeline_jobs.request(key, "Rhai extension HUD shader", move || {
            let spirv = match crate::extensions::compile_hud_shader(&asset, &shader_body) {
                Ok(spirv) => spirv,
                Err(error) => {
                    eprintln!("Extension HUD shader: {error}");
                    return None;
                }
            };
            let module = |words: Vec<u32>| device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("Rhai extension HUD shader"),
                source: wgpu::ShaderSource::SpirV(words.into()),
            });
            let (vertex, fragment) = (module(spirv.vertex), module(spirv.fragment));
            Some(crate::renderer::create_hud_extension_pipeline(&device, &layout, &vertex, &fragment, format))
        }) {
            if let Some(gpu) = self.hud_shader_gpu.as_mut() {
                gpu.requested.entry(name.to_string()).or_default().insert(format, id);
            }
        }
    }

    /// Poll background shader jobs at UI cadence, not at render frame rate.
    /// Upload only the small retained HUD batch when the integer count changes.
    pub(in crate::renderer) fn refresh_shader_compile_progress(&mut self) {
        let status = self.pipeline_jobs.hud_snapshot();
        // Persist even very short bursts that never become visible in the HUD.
        if self.pipeline_jobs.take_cache_save_request() {
            crate::pipeline_cache::save_in_background();
        }
        let sky = if self.ponlai_shadow_pending.is_some(){Some(("Frozen BSP shadow / readback",0,0))}else{self.ponlai_host.as_ref().and_then(|host| host.hud_progress())};
        let old_sky = self.ui_state.ponlai_sky_progress.map(|p| (p.label,p.completed,p.total));
        let fish = self.marine_fish.hud_progress();
        let old_fish = self.ui_state.marine_fish_progress.map(|p| (p.label, p.completed, p.total));
        let reef = self.world.as_ref().and_then(|world| world.reef_live.as_ref()).and_then(|live| live.hud_progress());
        let old_reef = self.ui_state.reef_progress.map(|p| (p.label, p.completed, p.total));
        let ocean = self.world.as_ref().and_then(|world| world.ocean_live.as_ref()).and_then(|live| live.hud_progress());
        let old_ocean = self.ui_state.ocean_progress.map(|p| (p.label, p.completed, p.total));
        // All rivers of the map together.
        let river = self.live_rivers.iter().filter_map(|river| river.promotion_progress())
            .reduce(|a, b| (a.0 + b.0, a.1 + b.1)).filter(|(completed, total)| completed < total)
            .map(|(completed, total)| ("Waiting for steady flow", completed, total));
        let old_river = self.ui_state.river_progress.map(|p| (p.label, p.completed, p.total));
        if self.ui_state.shader_compile_hud != status || old_sky != sky || old_fish != fish || old_reef != reef || old_ocean != ocean || old_river != river {
            self.ui_state.river_progress = river.map(|(label, completed, total)| crate::ui::MapLoadingBar {
                phase: crate::ui::MapLoadingPhase::Gpu, label, completed, total, skipped: false, no_work: false,
            });
            self.ui_state.ocean_progress = ocean.map(|(label, completed, total)| crate::ui::MapLoadingBar {
                phase: crate::ui::MapLoadingPhase::Build, label, completed, total, skipped: false, no_work: false,
            });
            self.ui_state.reef_progress = reef.map(|(label, completed, total)| crate::ui::MapLoadingBar {
                phase: crate::ui::MapLoadingPhase::Build, label, completed, total, skipped: false, no_work: false,
            });
            self.ui_state.marine_fish_progress = fish.map(|(label, completed, total)| crate::ui::MapLoadingBar {
                phase: crate::ui::MapLoadingPhase::Build, label, completed, total, skipped: false, no_work: false,
            });
            self.ui_state.shader_compile_hud = status;
            self.ui_state.ponlai_sky_progress = sky.map(|(label, completed, total)| crate::ui::MapLoadingBar {
                phase: crate::ui::MapLoadingPhase::Gpu, label, completed, total, skipped: false, no_work: false,
            });
            self.rebuild_retained_ui();
        }
    }

    pub(in crate::renderer) fn set_player_names(
        &mut self,
        player_names: Option<ui::UiWorldPlayerNames>,
    ) {
        self.player_names = player_names;
    }

    /// Rebuild the UI bind group from the current font/splash/key textures.
    pub(in crate::renderer) fn rebuild_ui_bind_group(&mut self) {
        let splash = if self.ui_binding_is_unknown_map {
            &self._ui_unknown_map
        } else {
            &self._ui_splash
        };
        let images = [
            &self._ui_font, &self._ui_small_font, splash, &self._ui_keys,
            &self._ui_icons, &self._ui_team_icons, &self._ui_ext_images,
            &self._ui_clean_font, &self._ui_avatars, &self._ui_remap_thumbs,
            &self._ui_jura_font, &self._ui_chat_emojis,
        ];
        self.ui_bind_group = create_ui_texture_group(
            &self.device, &self.ui_texture_layout, &self._ui_font_sampler, images, false);
        self.ui_encoded_bind_group = create_ui_texture_group(
            &self.device, &self.ui_texture_layout, &self._ui_font_sampler, images, true);
    }

    /// Bind the icon atlas the first time a draw list wants it: the lagometer's
    /// own frame / phone jack, the old speed graph's frame, an image crosshair,
    /// or a weapon / Force selection strip.
    pub(in crate::renderer) fn load_ui_icons_if_needed(&mut self) {
        if let Err(error) = self.load_ui_icons(false) { log::warn!("UI icon atlas: {error}"); }
    }

    /// True only after the native atlas is installed for the current scope.
    pub(in crate::renderer) fn load_ui_icons(&mut self, force: bool) -> Result<bool, String> {
        // The native icon atlas used to live for the whole renderer lifetime.
        // JK2 and JKA share weapon-icon qpaths, but they resolve to different
        // source bytes. An extension-atlas reload alone cannot replace the
        // native weapon atlas, leaving JKA's pistol invisible after JK2.
        let scope = (
            self.detail_texture_game.clone(),
            jka_assets::pk3::configured_filesystem_roots(&self.base).active_jk2,
        );
        if self.ui_icons_loaded && self.ui_icon_scope.as_ref() != Some(&scope) {
            self.ui_icons_loaded = false;
            self.ui_icon_scope = None;
            self.ui_state.icon_atlas_uvs.clear();
            self.ui_state.icon_shader_flags.clear();
            self.ui_icon_shader_resolver = None;
            self.ui_icon_shader_materials.retain(|&index, _| index >= ui::ICON_NAMES.len());
            self._ui_icons = upload_texture(
                &self.device, &self.queue, &blank_ui_extension_atlas(),
            );
            self.rebuild_ui_bind_group();
            rverbose!(1, "UI native icons: reset on game/JK2 asset namespace switch");
        }
        if self.ui_icon_job.as_ref().is_some_and(|job| job.scope != scope) {
            self.ui_icon_job = None;
        }
        if self.ui_icons_loaded { return Ok(true); }
        if let Some(job) = self.ui_icon_job.as_ref() {
            match job.receiver.try_recv() {
                Ok((data, uvs, flags)) => {
                    let started = job.started;
                    self.ui_icon_job = None;
                    self._ui_icons = upload_texture(&self.device, &self.queue, &data);
                    self.ui_state.icon_atlas_uvs = uvs;
                    self.ui_state.icon_shader_flags = flags;
                    self.ui_icon_shader_resolver = None;
                    self.ui_icon_shader_materials.retain(|&index, _| index >= ui::ICON_NAMES.len());
                    self.ui_icons_loaded = true;
                    self.ui_icon_scope = Some(scope);
                    self.rebuild_ui_bind_group();
                    self.rebuild_ui();
                    rverbose!(1, "UI icon atlas: prepared in {:.1} ms", started.elapsed().as_secs_f64() * 1000.0);
                    return Ok(true);
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => return Ok(false),
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.ui_icon_job = None;
                    return Err("native icon worker exited".into());
                }
            }
        }
        let wanted = self
            .ui_state
            .lagometer
            .as_ref()
            .is_some_and(|ui| !ui.pics.is_empty())
            || self
                .ui_state
                .speedometer
                .as_ref()
                .is_some_and(|ui| !ui.graph_pics.is_empty())
            || self.ui_state.crosshair.image_index().is_some()
            || self.ui_state.force_select.is_some()
            || self.ui_state.weapon_select.is_some()
            || self.ui_state.inventory_select.is_some()
            || self.ui_state.extension_hud.iter().any(|widget|
                widget.widget.commands.iter().any(|command|
                    matches!(command, crate::extensions::HudCommand::NativeIcon { .. })))
            || self.ui_state.zoom_scope.is_some()
            || self.ui_state.rocket_lock.is_some()
            || self.ui_state.hack_progress.is_some()
            // cg_specHud broadcast cards draw weapon icons from the atlas.
            || self.ui_state.spectator_broadcast.as_ref().is_some_and(|broadcast|
                broadcast.players.iter().any(|player| player.weapon.is_some()))
            || self.ui_state.hud.is_some_and(|hud| {
                hud.force_powers_active != 0 || hud.rage_recovery_until_ms > hud.time_ms
            });
        if !force && !wanted { return Ok(false); }
        let started = Instant::now();
        // Capture icon names and game identity before crossing threads (JK2
        // item IDs differ). Open the independent VFS and decode on the worker.
        let names: Vec<String> = (0..ui::ICON_NAMES.len()).map(|index| ui::icon_name(index).into_owned()).collect();
        let base = self.base.clone();
        let game = scope.0.clone();
        let jk2 = scope.1;
        let max_size = self.device.limits().max_texture_dimension_2d;
        let (reply, receiver) = std::sync::mpsc::sync_channel(1);
        std::thread::Builder::new().name("native-icon-atlas".into()).spawn(move || {
            let _ = reply.send(load_ui_icon_atlas(&base, game.as_deref(), jk2, &names, max_size));
        }).map_err(|error| error.to_string())?;
        self.ui_icon_job = Some(NativeIconJob { scope, receiver, started });
        Ok(false)
    }

    /// Repack only when the tinfo/model/item icon set changes. The UI snapshot
    /// carries qpath candidate lists, so all VFS/image work stays on the render
    /// thread and the normal disabled-overlay path remains a 1x1 placeholder.
    pub(in crate::renderer) fn sync_ui_team_icons(&mut self) {
        // One atlas backs every player/class/powerup icon consumer. Keep all
        // active lists in deterministic order so the retained scoreboard and
        // transient team/duel HUD can coexist without rebinding source 6 to a
        // different layout between batches.
        let wanted = ui::shared_player_icon_paths(&self.ui_state);
        if wanted == self.ui_team_icon_key {
            return;
        }
        self.ui_team_icon_key = wanted.clone();
        let data = if wanted.is_empty() {
            empty_ui_font_texture("JKA UI team overlay atlas (not loaded)")
        } else {
            load_ui_team_icon_atlas(&self.base, self.detail_texture_game.as_deref(), &wanted)
        };
        self._ui_team_icons = upload_texture(&self.device, &self.queue, &data);
        self.rebuild_ui_bind_group();
    }


    /// Resolve the ONE enemy-info icon via the ordinary CGame FX shader parser,
    /// not the 64px model-icon atlas. This path understands implicit images,
    /// shader remaps, animMap, ordered stages, blendFuncs, waves and tcMods.
    /// Only an icon *change* does VFS/material work; the presentation clock
    /// selects the already-loaded animation frames thereafter.
    pub(in crate::renderer) fn sync_enemy_icon_shader(&mut self) {
        self.resolve_enemy_icon_shader();
        // `set_ui` replaces the snapshot wholesale; re-apply the cached mask.
        self.ui_state.enemy_icon_edges = self.enemy_icon_edges;
    }

    fn resolve_enemy_icon_shader(&mut self) {
        let wanted = self.ui_state.enemy_info.as_ref()
            .and_then(|enemy| enemy.icon_paths.first()).cloned();
        if self.enemy_icon_key == wanted { return; }
        self.enemy_icon_key = wanted.clone();
        self.enemy_icon_materials.clear();
        self.enemy_icon_edges = None;
        let Some(key) = wanted else { return; };
        if self.enemy_icon_resolver.is_none() {
            let Ok(assets) = AssetSearchPath::open_game(
                &self.base, self.detail_texture_game.as_deref(),
            ) else { return; };
            match crate::fx::new_fx_material_resolver(assets) {
                Ok(resolver) => self.enemy_icon_resolver = Some(resolver),
                Err(error) => {
                    eprintln!("Enemy icon shader library: {error}");
                    return;
                }
            }
        }
        let mut candidates = Vec::new();
        for name in key.split('\n').filter(|name| !name.is_empty()) {
            if let Some(spec) = name.strip_prefix("@team-model-icon\t") {
                let mut fields = spec.splitn(5, '\t');
                let (Some(model), Some(skin), Some(team), Some(gametype), Some(jedi_v_merc)) =
                    (fields.next(), fields.next(), fields.next(), fields.next(), fields.next())
                else { continue; };
                let (Ok(team), Ok(gametype)) =
                    (team.parse::<i32>(), gametype.parse::<i32>()) else { continue; };
                let mut final_skin = skin.to_owned();
                if gametype >= crate::cgame_shared::GT_TEAM
                    && gametype != crate::cgame_shared::GT_SIEGE && jedi_v_merc != "1"
                {
                    if let Ok(assets) = AssetSearchPath::open_game(
                        &self.base, self.detail_texture_game.as_deref(),
                    ) {
                        let _ = crate::cgame_shared::validate_skin_for_team(
                            model, &mut final_skin, team,
                            |path| assets.contains_qpath(path),
                        );
                    }
                }
                // CG_LoadClientInfo: full skin first, then composite head.
                candidates.push(format!("models/players/{model}/icon_{final_skin}"));
                if let Some((head, _)) = final_skin.split_once('|') {
                    candidates.push(format!("models/players/{model}/icon_{head}"));
                }
            } else {
                candidates.push(name.to_owned());
            }
        }
        let Some(resolver) = self.enemy_icon_resolver.as_mut() else { return; };
        for candidate in candidates {
            if let Some(materials) = resolver.fx_material_stages_if_present(&candidate) {
                // The portrait frame follows the base image's opaque edges.
                // Measured once here, per icon change, from the CPU pixels.
                self.enemy_icon_edges = materials.iter()
                    .find_map(|stage| stage.texture_at_time(0.0))
                    .and_then(|texture| ui::ImageEdgeMask::from_rgba(texture.width, texture.height, &texture.rgba));
                self.enemy_icon_materials = materials;
                rverbose!(2, "Enemy-info shader: {candidate} ({} stages, native resolution)",
                    self.enemy_icon_materials.len());
                break;
            }
        }
    }

    /// Scoreboard and cg_specHud card avatars: on the first board (or
    /// broadcast HUD), pack every model's
    /// `icon_default` into one atlas on a worker thread; when it lands, upload
    /// it to binding 9. Returns true on the frame the atlas becomes ready.
    /// Write one decoded Shader Remaps thumbnail into its atlas slot. The
    /// atlas is allocated on first use; the app owns slot assignment/LRU and
    /// only references a slot after sending its pixels.
    pub(in crate::renderer) fn set_remap_thumb(&mut self, slot: usize, size: [u32; 2], rgba: Vec<u8>) {
        use crate::ui::shader_remap as remap;
        if slot >= remap::SLOTS || size[0] == 0 || size[1] == 0
            || size[0] > remap::slot_max_px(slot) || size[1] > remap::slot_max_px(slot)
            || rgba.len() != (size[0] * size[1] * 4) as usize
        {
            return;
        }
        if !self.ui_remap_thumbs_live {
            let blank = TextureData {
                label: "Shader Remaps thumbnail atlas".into(),
                source: None,
                width: remap::ATLAS_W,
                height: remap::ATLAS_H,
                rgba: vec![0u8; (remap::ATLAS_W * remap::ATLAS_H * 4) as usize].into(),
                rgba16f: None, mip_level_count: 1, clamp: true, srgb: true,
            };
            self._ui_remap_thumbs = upload_texture(&self.device, &self.queue, &blank);
            self.ui_remap_thumbs_live = true;
            self.rebuild_ui_bind_group();
        }
        let [x, y] = remap::slot_origin(slot);
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self._ui_remap_thumbs._texture,
                mip_level: 0,
                origin: wgpu::Origin3d { x, y, z: 0 },
                aspect: wgpu::TextureAspect::All,
            },
            &rgba,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(size[0] * 4),
                rows_per_image: Some(size[1]),
            },
            wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
        );
    }

    /// Free the ~31 MB thumbnail atlas when the page's state is discarded.
    pub(in crate::renderer) fn release_remap_thumbs(&mut self) {
        if !self.ui_remap_thumbs_live { return; }
        self._ui_remap_thumbs = upload_texture(&self.device, &self.queue,
            &empty_ui_font_texture("Shader Remaps thumbnails (not loaded)"));
        self.ui_remap_thumbs_live = false;
        self.rebuild_ui_bind_group();
    }

    /// The enemy-info resolver holds the shader library it was built with, so a
    /// model downloaded since would show its icon without its shader.
    pub(in crate::renderer) fn reload_enemy_icon_shaders(&mut self) {
        self.enemy_icon_resolver = None;
        self.enemy_icon_key = None;
        self.sync_enemy_icon_shader();
    }

    pub(in crate::renderer) fn reload_ui_avatars(&mut self) {
        self.invalidate_ui_avatars();
        self.rebuild_ui_bind_group();
        self.rebuild_dynamic_ui();
    }

    pub(in crate::renderer) fn invalidate_ui_avatars(&mut self) {
        self.ui_avatar_job = None;
        self.ui_avatar_loaded_keys.clear();
        self.ui_avatar_scope = None;
        self.ui_avatar_cache = Arc::new(std::sync::Mutex::new(Default::default()));
        self.ui_avatar_atlas = None;
        self.ui_state.avatar_atlas = None;
        self._ui_avatars = upload_texture(
            &self.device, &self.queue,
            &crate::renderer::empty_ui_font_texture("JKA UI avatars (not loaded)"),
        );
        self.rebuild_ui_bind_group();
    }

    pub(in crate::renderer) fn sync_ui_avatars(&mut self) -> bool {
        let wanted = wanted_ui_avatar_icons(&self.ui_state);
        if wanted.is_empty() && self.ui_avatar_atlas.is_none() && self.ui_avatar_job.is_none() {
            return false;
        }
        let scope = (
            self.detail_texture_game.clone(),
            jka_assets::pk3::configured_filesystem_roots(&self.base).active_jk2,
        );
        let mut invalidated = false;
        if self.ui_avatar_scope.as_ref() != Some(&scope) {
            if self.ui_avatar_scope.is_some() {
                self.invalidate_ui_avatars();
                invalidated = true;
            }
            self.ui_avatar_scope = Some(scope.clone());
        }
        if let Some(job) = self.ui_avatar_job.as_ref() {
            match job.try_recv() {
                Ok(result) => {
                    self.ui_avatar_job = None;
                    if result.keys == wanted {
                        self._ui_avatars = upload_texture(&self.device, &self.queue, &result.data);
                        let atlas = Arc::new(result.atlas);
                        self.ui_state.avatar_atlas = Some(atlas.clone());
                        self.ui_avatar_atlas = Some(atlas);
                        self.ui_avatar_loaded_keys = result.keys;
                        self.rebuild_ui_bind_group();
                        return true;
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => return invalidated,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.ui_avatar_job = None,
            }
        }
        if wanted.is_empty() || (self.ui_avatar_atlas.is_some() && self.ui_avatar_loaded_keys == wanted) {
            return invalidated;
        }
        let (sender, receiver) = std::sync::mpsc::channel();
        let base = self.base.clone();
        let game = scope.0;
        let jk2 = scope.1;
        let cache = self.ui_avatar_cache.clone();
        let spawned = std::thread::Builder::new().name("ui-avatars".into()).spawn(move || {
            let started = Instant::now();
            let mut cache = cache.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            let (data, atlas) = load_ui_avatar_atlas(&base, game.as_deref(), jk2, &wanted, &mut cache);
            eprintln!("UI AVATARS: {} player icons in {:.0} ms ({} requested)",
                atlas.cells.len(), started.elapsed().as_secs_f64() * 1000.0, wanted.len());
            let _ = sender.send(UiAvatarBuild { keys: wanted, data, atlas });
        });
        if spawned.is_ok() {
            self.ui_avatar_job = Some(receiver);
        }
        invalidated
    }

    /// Resolve extension and native HUD art off-thread with source-size packing.
    /// This does NOT touch the per-present path or the native icon atlas.
    pub(in crate::renderer) fn sync_ui_extension_images(&mut self) {
        // A JK2/JKA transition may leave fs_game unchanged (both can be
        // "base"). The requested image names are not a sufficient cache key:
        // the shader library and same-named TGA files belong to different
        // asset namespaces. Drop both the old atlas and its worker cache.
        let jk2_version = jka_assets::pk3::configured_filesystem_roots(&self.base).active_jk2;
        if self.ui_ext_image_loader.as_ref().is_some_and(|loader|
            loader.jk2_version != jk2_version)
        {
            self.ui_ext_image_loader = None;
            self.ui_ext_image_key.clear();
            self.ui_ext_image_overrides.clear();
            self.ui_state.extension_images.clear();
            self.ui_state.extension_shader_flags.clear();
            self.ui_state.extension_image_dimensions.clear();
            self.ui_state.extension_image_uvs.clear();
            self.ui_icon_shader_materials.retain(|&key, _| key < ui::ICON_NAMES.len());
            self._ui_ext_images = upload_texture(
                &self.device, &self.queue, &blank_ui_extension_atlas(),
            );
            self.rebuild_ui_bind_group();
            rverbose!(1, "UI extension images: reset on JK2/JKA asset namespace switch");
        }
        let wanted = self.ui_ext_requested_images.clone();
        if wanted.is_empty() {
            self.ui_ext_image_loader = None;
            if !self.ui_ext_image_key.is_empty() {
                self._ui_ext_images = upload_texture(
                    &self.device, &self.queue, &blank_ui_extension_atlas(),
                );
                self.ui_ext_image_key.clear();
                self.ui_ext_image_overrides.clear();
                self.ui_state.extension_images.clear();
                self.ui_state.extension_shader_flags.clear();
                self.ui_state.extension_image_dimensions.clear();
                self.ui_state.extension_image_uvs.clear();
                self.ui_icon_shader_materials.retain(|&key, _| key < ui::ICON_NAMES.len());
                self.rebuild_ui_bind_group();
                self.ui_state.video.hud_style = self.ui_ext_requested_hud_style;
                self.rebuild_dynamic_ui();
            }
            return;
        }

        // Overridden images are decoded differently, so a changed override
        // set rebuilds the atlas even when the image names did not change.
        let overrides: Vec<String> = self.hud_shader_sources.iter()
            .map(|(name, _)| name.clone()).collect();
        if wanted == self.ui_ext_image_key && overrides == self.ui_ext_image_overrides { return; }
        if self.ui_ext_image_loader.is_none() {
            self.ui_ext_image_loader = Some(UiExtImageLoader::start(
                self.base.clone(), self.detail_texture_game.clone(), jk2_version,
            ));
        }
        // Keep drawing only the *committed* image names against the previous
        // atlas. New names/indices must not sample old slots while the worker
        // prepares their matching texture, UVs and authored shader materials.
        let completed = self.ui_ext_image_loader.as_mut().and_then(|loader| {
            match loader.results.try_recv() {
                Ok(batch) => { loader.pending = false; Some(batch) }
                Err(std::sync::mpsc::TryRecvError::Empty) => None,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    loader.pending = false;
                    None
                }
            }
        });
        if let Some(batch) = completed {
            // A reload may change the wanted image set while a job is running.
            // Discard stale results without disturbing the live GPU atlas.
            if batch.wanted == wanted && batch.overrides == overrides {
                let started = Instant::now();
                self._ui_ext_images = upload_texture(
                    &self.device, &self.queue, &batch.atlas,
                );
                self.ui_state.extension_shader_flags = batch.shader_flags;
                self.ui_state.extension_image_dimensions = batch.source_dimensions;
                self.ui_state.extension_image_uvs = batch.uvs;
                self.ui_icon_shader_materials.retain(|&key, _| key < ui::ICON_NAMES.len());
                for (index, stages) in batch.shader_stages {
                    self.ui_icon_shader_materials.insert(index, stages);
                }
                self.ui_ext_image_key = batch.wanted;
                self.ui_ext_image_overrides = batch.overrides;
                // Publish names only after the atlas, UVs and shader flags have
                // all been installed; the next HUD rebuild sees one generation.
                self.ui_state.extension_images.clone_from(&self.ui_ext_image_key);
                self.ui_state.video.hud_style = self.ui_ext_requested_hud_style;
                self.rebuild_ui_bind_group();
                self.rebuild_dynamic_ui();
                rverbose!(1, "UI extension images: {} native-size artwork entries, packed {}x{}, upload {:.2} ms",
                    self.ui_ext_image_key.len(), batch.atlas.width, batch.atlas.height,
                    started.elapsed().as_secs_f64() * 1000.0);
                return;
            }
        }
        let Some(loader) = self.ui_ext_image_loader.as_mut() else { return; };
        if !loader.pending && !loader.enqueue(wanted, overrides, self.device.limits().max_texture_dimension_2d) {
            rverbose!(2, "Extension HUD asset pool unavailable; retrying");
        }
    }

    /// Read the movement key images and bind them. Runs once, the first time the
    /// movement keys are switched on, instead of at every startup.
    pub(in crate::renderer) fn load_ui_key_atlas_now(&mut self) {
        let started = Instant::now();
        let data = load_ui_key_atlas(&self.base, self.detail_texture_game.as_deref());
        self._ui_keys = upload_texture(&self.device, &self.queue, &data);
        self.ui_keys_loaded = true;
        self.rebuild_ui_bind_group();
        rverbose!(
            1,
            "UI movement keys: atlas loaded on first use in {:.1} ms",
            started.elapsed().as_secs_f64() * 1000.0
        );
    }

    pub(in crate::renderer) fn sync_ui_loading_background(&mut self) {
        let request = self.ui_state.loading.as_ref().and_then(|loading| {
            let stem = loading_levelshot_stem(&loading.map_name)?;
            Some((stem, loading.active_game_dir.as_ref().map(PathBuf::from)))
        });
        let desired_key = request.as_ref().map(|(stem, game)| {
            format!(
                "{}\n{}",
                game.as_ref()
                    .map(|path| path.display().to_string())
                    .unwrap_or_default(),
                stem
            )
        });
        if self.ui_loading_image_key == desired_key {
            return;
        }

        self.ui_loading_image_key = desired_key.clone();
        self.ui_pending_levelshot = None;

        let Some((map_name, game)) = request else {
            // Binding 3 is not drawn outside the retained loading screen. Avoid
            // hitting the VFS just to restore menu/splash when loading ends.
            return;
        };
        let key = desired_key.expect("loading request must have a key");

        // First present the already-resident OpenJK MP unknown-map art. The real
        // levelshot is deliberately resolved only after this frame reaches present().
        self.ui_splash_size = self.ui_unknown_map_size;
        self.ui_binding_is_unknown_map = true;
        self.rebuild_ui_bind_group();
        self.ui_pending_levelshot = Some(PendingUiLevelshot {
            key,
            map_name,
            game,
        });
    }

    /// Resolve the real map levelshot only after at least one fallback frame has
    /// already reached `present()`. If disk/decode is slow, the compositor keeps
    /// showing `unknownmap_mp` instead of exposing the renderer clear color.
    pub(in crate::renderer) fn resolve_pending_ui_levelshot(&mut self) {
        // The startup splash deliberately owns the very first presented frame.
        // Do not consume a queued map levelshot until the actual loading UI
        // (and therefore unknownmap_mp) has itself reached present() once.
        if self.ui_state.startup_splash || self.ui_state.loading.is_none() {
            return;
        }
        let Some(pending) = self.ui_pending_levelshot.take() else {
            return;
        };
        if self.ui_loading_image_key.as_deref() != Some(pending.key.as_str()) {
            return;
        }
        // Before infoResponse the join screen is named after the server address
        // ("host:port"), which is never a map qpath. Keep the unknown-map art
        // without eight failed VFS lookups.
        if pending.map_name.contains(':') {
            return;
        }

        // TaystJK supports dedicated 16:9 levelshots. Prefer them when the
        // viewport is wide, then fall back to the stock 4:3 qpath. Neither
        // image is ever cover-cropped by the native loading renderer.
        let path = format!("levelshots/{}", pending.map_name);
        let wide = format!("levelshots_16_9/{}", pending.map_name);
        let prefer_wide = self.config.width as f32 / self.config.height.max(1) as f32 >= 1.5;
        let data = (if prefer_wide {
            try_load_texture_asset(&self.base,pending.game.as_deref(),&wide,
                true,false,true,"UI widescreen levelshot")
        } else {None}).or_else(||try_load_texture_asset(
            &self.base,pending.game.as_deref(),&path,
            true,false,true,"UI levelshot"));
        let Some(data) = data else {
            eprintln!("UI levelshot: no image resolved for {path}; keeping unknown-map art");
            return;
        };

        let size = [data.width, data.height];
        let image = upload_texture(&self.device, &self.queue, &data);
        self.ui_splash_size = Some(size);
        self._ui_splash = image;
        self.ui_binding_is_unknown_map = false;
        self.rebuild_ui_bind_group();
        // Rebuild the retained UI after changing the bound artwork.
        self.rebuild_retained_ui();
    }

    /// The legacy 2D material uses the encoded component values of an SDR
    /// target. Swapchain aliases need surface support; owned offscreen textures
    /// explicitly advertise the matching UNORM view without allocating pixels.
    /// Native HDR's existing Rgba8Unorm UI canvas is also an encoded target;
    /// its established compositor decodes the complete premultiplied UI layer.
    pub(in crate::renderer) fn native_2d_encoded_surface_eligible(&self) -> bool {
        self.hdr_output.is_some() || (self.config.format.is_srgb()
            && (self.surface_unorm_alias_supported || self.offscreen_output.is_some()))
    }

    /// Prepare both ordinary and authored shader stages together. Until all
    /// required lazy PSOs are ready, draw the *whole* overlay with the normal
    /// sRGB pipeline so no mixed-space stages or pipeline validation errors occur.
    pub(in crate::renderer) fn ensure_encoded_2d_pipelines(&mut self) -> bool {
        self.ensure_encoded_2d_pipelines_with_extra(&[])
    }

    /// Spout may show shader-backed quads that are absent from the local UI.
    /// Prepare only the required additional blend variants, without touching
    /// the normal native HUD path or eagerly compiling unused PSOs.
    pub(in crate::renderer) fn ensure_encoded_2d_pipelines_with_extra(
        &mut self, extra_batches: &[UiIconShaderBatch],
    ) -> bool {
        let format = if self.hdr_output.is_some() {
            wgpu::TextureFormat::Rgba8Unorm
        } else {
            self.config.format.remove_srgb_suffix()
        };
        if self.ui_encoded_format != Some(format) {
            // HDR switching changes the output format (BGRA to RGBA).
            // Keep no stale PSOs around; each async job is keyed by its format.
            self.ui_encoded_pipeline = None;
            self.screen_fx_encoded_pipelines.clear();
            if let Some(gamma) = self.ui_gamma_native.as_mut() {
                gamma.encoded_pipeline = None;
                gamma.encoded_fx_pipelines.clear();
            }
            self.ui_encoded_format = Some(format);
        }
        // HardwareSceneOnly must not disable the encoded 2D target. Prepare a
        // gamma-aware variant of BOTH the implicit HUD material and authored
        // screen-FX stages, all targeting the same UNORM view without a copy.
        let gamma_active = self.ui_gamma_active();
        if gamma_active {
            self.ensure_native_ui_gamma();
        }
        if gamma_active {
            let gamma = self.ui_gamma_native.as_mut().expect("native UI gamma resources");
            if gamma.encoded_pipeline.is_none() {
                let key = PipelineJobKey::new("ui-encoded-hw-gamma", 0, pipeline_hash(&format));
                if let Some(pipeline) = self.pipeline_jobs.take_ready(key) {
                    gamma.encoded_pipeline = Some(pipeline);
                } else {
                    let device = self.device.clone();
                    let layout = gamma.pipeline_layout.clone();
                    let shader = gamma.shader.clone();
                    self.pipeline_jobs.request(key, "native encoded UI + hardware gamma", move || {
                        crate::renderer::create_ui_pipeline(&device, &layout, &shader, format,
                            UiShader::UiSceneGamma)
                    });
                }
            }
            let mut needed = [None; 32];
            for batch in self.screen_fx_batches.iter() {
                if let Some(slot) = needed.get_mut(batch.blend as usize) { *slot = Some(batch.blend); }
            }
            for batch in self.ui_icon_shader_batches.iter().chain(extra_batches) {
                if let Some(slot) = needed.get_mut(batch.stage.blend as usize) { *slot = Some(batch.stage.blend); }
            }
            let mut all_ready = gamma.encoded_pipeline.is_some();
            for blend in needed.into_iter().flatten() {
                if gamma.encoded_fx_pipelines.contains_key(&blend) { continue; }
                let key = PipelineJobKey::new("screen-fx-encoded-hw-gamma", blend as u32,
                    pipeline_hash(&(format, blend)));
                if let Some(pipeline) = self.pipeline_jobs.take_ready(key) {
                    gamma.encoded_fx_pipelines.insert(blend, pipeline);
                } else {
                    let device = self.device.clone();
                    let layout = gamma.fx_pipeline_layout.clone();
                    let shader = gamma.fx_shader.clone();
                    self.pipeline_jobs.request(key, "authored 2D stages + hardware gamma", move || {
                        create_screen_fx_pipeline(&device, &layout, &shader, format, blend,
                            UiShader::ScreenFxSceneGamma)
                    });
                    all_ready = false;
                }
            }
            return all_ready;
        }
        if self.ui_encoded_pipeline.is_none() {
            let key = PipelineJobKey::new("ui-encoded", 0, pipeline_hash(&format));
            if let Some(pipeline) = self.pipeline_jobs.take_ready(key) {
                self.ui_encoded_pipeline = Some(pipeline);
            } else {
                let device = self.device.clone();
                let layout = self.ui_pipeline_layout.clone();
                let shader = self.ui_shader.clone();
                self.pipeline_jobs.request(key, "native UI legacy 2D blend", move || {
                    crate::renderer::create_ui_pipeline(&device, &layout, &shader, format,
                        UiShader::Ui)
                });
            }
        }
        // Keep this allocation-free at competitive frame rates. Discover
        // every blend variant requested by the authored materials, including
        // variants added by future shader parsers (e.g. SCREEN blending).
        let mut needed = [None; 32];
        for batch in self.screen_fx_batches.iter() {
            if let Some(slot) = needed.get_mut(batch.blend as usize) { *slot = Some(batch.blend); }
        }
        for batch in self.ui_icon_shader_batches.iter().chain(extra_batches) {
            if let Some(slot) = needed.get_mut(batch.stage.blend as usize) { *slot = Some(batch.stage.blend); }
        }
        let mut all_ready = self.ui_encoded_pipeline.is_some();
        for blend in needed.into_iter().flatten() {
            if self.screen_fx_encoded_pipelines.contains_key(&blend) { continue; }
            let key = PipelineJobKey::new("screen-fx-encoded", blend as u32,
                pipeline_hash(&(format, blend)));
            if let Some(pipeline) = self.pipeline_jobs.take_ready(key) {
                self.screen_fx_encoded_pipelines.insert(blend, pipeline);
            } else {
                let device = self.device.clone();
                let layout = self.screen_fx_pipeline_layout.clone();
                let shader = self.screen_fx_shader.clone();
                self.pipeline_jobs.request(key, "authored HUD legacy 2D blend", move || {
                    create_screen_fx_pipeline(&device, &layout, &shader, format, blend,
                        UiShader::ScreenFx)
                });
                all_ready = false;
            }
        }
        all_ready
    }

    pub(in crate::renderer) fn ensure_screen_fx_pipeline(&mut self, blend: FxBlend) {
        if self.screen_fx_pipelines.contains_key(&blend) {
            return;
        }
        let key = PipelineJobKey::new(
            "screen-fx",
            blend as u32,
            pipeline_hash(&(self.config.format, blend)),
        );
        if let Some(pipeline) = self.pipeline_jobs.take_ready(key) {
            self.screen_fx_pipelines.insert(blend, pipeline);
            return;
        }
        let device = self.device.clone();
        let layout = self.screen_fx_pipeline_layout.clone();
        let shader = self.screen_fx_shader.clone();
        let format = self.config.format;
        self.pipeline_jobs
            .request(key, "screen FX blend variant", move || {
                create_screen_fx_pipeline(&device, &layout, &shader, format, blend,
                    UiShader::ScreenFx)
            });
    }

    pub(in crate::renderer) fn ensure_screen_fx_texture(
        &mut self,
        texture: &Arc<TextureData>,
    ) -> String {
        let key = format!(
            "{}|{}|{}x{}|{}|clamp={}",
            texture.label,
            texture
                .source
                .as_ref()
                .map_or_else(String::new, |path| path.display().to_string()),
            texture.width,
            texture.height,
            texture.mip_level_count,
            texture.clamp,
        );
        if !self.screen_fx_textures.contains_key(&key) {
            let image = upload_texture(&self.device, &self.queue, texture);
            self.baked_brightness.register(&image._texture);
            let sampler = if texture.clamp { &self.screen_fx_sampler } else { &self.screen_fx_repeat_sampler };
            let make_group = |view: &wgpu::TextureView| {
                self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("JKA CGame screen FX bind group"),
                    layout: &self.screen_fx_texture_layout,
                    entries: &[
                        wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(view) },
                        wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(sampler) },
                    ],
                })
            };
            let bind_group = make_group(&image.view);
            let encoded_view = encoded_image_view(&image);
            let encoded_bind_group = make_group(&encoded_view);
            self.screen_fx_textures.insert(key.clone(), ScreenFxTexture {
                _image: image, bind_group, encoded_bind_group,
            });
        }
        key
    }

    pub(in crate::renderer) fn set_screen_fx(&mut self, draws: &[crate::fx::draw::ScreenFxDraw]) {
        self.screen_fx_source.clear();
        self.screen_fx_source.extend_from_slice(draws);
        self.rebuild_screen_fx();
    }

    pub(in crate::renderer) fn set_vanilla_water_tint(&mut self, tint: Option<[f32; 4]>) {
        if tint != self.vanilla_water_tint {
            self.vanilla_water_tint = tint;
            self.rebuild_screen_fx();
        }
    }

    fn rebuild_screen_fx(&mut self) {
        use crate::fx::draw::{FxBlend, FxMaterial, ScreenFxAnchor, ScreenFxDraw};
        let tint = self.vanilla_water_tint.map(|color| ScreenFxDraw {
            rect: [0.0, 0.0, 640.0, 480.0],
            uv_rect: [0.0, 0.0, 1.0, 1.0],
            color,
            anchor: ScreenFxAnchor::Stretch,
            material: FxMaterial {
                texture: None, animation: None, blend: FxBlend::Alpha,
                rgb_vertex: true, rgb_identity_light: false, alpha_vertex: true,
                rgb_const: [1.0; 3], alpha_const: 1.0,
                rgb_wave: None, alpha_wave: None, rgb_one_minus_vertex: false,
                alpha_one_minus_vertex: false, tc_mods: Vec::new(), shader_time_offset: 0.0,
                shader_clamp_time: None, authored_glow: false, alpha_test: 0.0,
            },
        });
        // Take the list out temporarily so pipeline/texture creation can mutably
        // borrow the renderer without cloning the authored draws on every tint update.
        let draws = std::mem::take(&mut self.screen_fx_source);
        self.rebuild_screen_fx_from(&draws, tint.as_ref());
        self.screen_fx_source = draws;
    }

    fn rebuild_screen_fx_from(&mut self, draws: &[crate::fx::draw::ScreenFxDraw], tint: Option<&crate::fx::draw::ScreenFxDraw>) {
        self.screen_fx_batches.clear();
        self.screen_fx_vertex_count = 0;
        if draws.is_empty() && tint.is_none() {
            return;
        }

        let max_vertices = SCREEN_FX_BUFFER_BYTES as usize / std::mem::size_of::<UiVertex>();
        let mut vertices = Vec::with_capacity(((draws.len() + usize::from(tint.is_some())) * 6).min(max_vertices));
        // Screen tint precedes gameplay HUD art, never tints the UI itself.
        for draw in tint.into_iter().chain(draws) {
            if vertices.len().saturating_add(6) > max_vertices {
                break;
            }
            self.ensure_screen_fx_pipeline(draw.material.blend);
            let texture_key = draw
                .material
                .texture
                .as_ref()
                .map(|texture| self.ensure_screen_fx_texture(texture));

            let [mut x, y, mut w, h] = draw.rect;
            if draw.anchor != crate::fx::draw::ScreenFxAnchor::Stretch {
                // widthRatioCoef = (640 * height) / (480 * width)
                let coef =
                    (640.0 * self.config.height as f32) / (480.0 * self.config.width.max(1) as f32);
                match draw.anchor {
                    crate::fx::draw::ScreenFxAnchor::Center => x = 320.0 + (x - 320.0) * coef,
                    crate::fx::draw::ScreenFxAnchor::Right => x = 640.0 - (640.0 - x) * coef,
                    crate::fx::draw::ScreenFxAnchor::Stretch => {}
                }
                w *= coef;
            }
            let x0 = x / 640.0 * 2.0 - 1.0;
            let x1 = (x + w) / 640.0 * 2.0 - 1.0;
            let y0 = 1.0 - y / 480.0 * 2.0;
            let y1 = 1.0 - (y + h) / 480.0 * 2.0;
            let color = UiVertex::pack_color(draw.material.float_vertex_color(draw.color));
            let [u0, v0, u1, v1] = draw.uv_rect;
            let vertex = |position, uv| UiVertex {
                position,
                uv,
                color,
                textured: 1.0,
            };
            let start = vertices.len() as u32;
            vertices.extend_from_slice(&[
                vertex([x0, y0], [u0, v0]),
                vertex([x0, y1], [u0, v1]),
                vertex([x1, y1], [u1, v1]),
                vertex([x0, y0], [u0, v0]),
                vertex([x1, y1], [u1, v1]),
                vertex([x1, y0], [u1, v0]),
            ]);
            self.screen_fx_batches.push(ScreenFxBatch {
                range: start..start + 6,
                blend: draw.material.blend,
                texture_key,
            });
        }
        self.screen_fx_vertex_count = vertices.len() as u32;
        if !vertices.is_empty() {
            self.queue.write_buffer(
                &self.screen_fx_vertex_buffer,
                0,
                bytemuck::cast_slice(&vertices),
            );
        }
    }

    pub(in crate::renderer) fn set_dynamic_hud(
        &mut self,
        hud: Option<ui::HudState>,
        vehicle_hud: Option<&ui::VehicleHudState>,
        movement_hud: ui::MovementHudState,
    ) {
        let sight_before = self.ui_state.hud.as_ref().is_some_and(|hud|
            hud.force_powers_active & (1 << 14) != 0);
        let sight_after = hud.as_ref().is_some_and(|hud|
            hud.force_powers_active & (1 << 14) != 0);
        // The vehicle HUD lives in the same stable batch as the status HUD.
        let vehicle_changed = self.ui_state.vehicle_hud.as_ref() != vehicle_hud;
        // `time_ms` advances with every snapshot. The stable prefix reads it
        // only as flash phases (retail armor blink /400, JK2 tics /100), so
        // compare it by 100 ms bucket; every 400 ms phase change is also a
        // bucket change. The combat tail reads `ui_state.hud` each frame.
        let prefix_key = |hud: Option<ui::HudState>| hud.map(|mut hud| { hud.time_ms /= 100; hud });
        let hud_changed = prefix_key(self.ui_state.hud) != prefix_key(hud) || vehicle_changed;
        let movement_changed = self.ui_state.movement_hud != movement_hud;
        if !hud_changed && !movement_changed {
            self.ui_state.hud = hud;
            return;
        }
        if vehicle_changed {
            self.ui_state.vehicle_hud = vehicle_hud.cloned();
        }
        self.ui_state.hud = hud;
        self.ui_state.movement_hud = movement_hud;
        if sight_before != sight_after {
            // PVS selection may be unchanged, but GPU visibility must update
            // immediately when Force Seeing starts or stops.
            self.update_gpu_cull_settings();
            // Cached static sun caster layers were built with the old scene
            // visibility. Rebuild once after a Force Seeing transition.
            self.shadow_resources.static_cascades = [None; crate::renderer::SHADOW_CASCADES];
        }
        if hud_changed {
            // HUD text/geometry can change size, so rebuild the stable prefix and
            // then append the current movement tail.
            self.rebuild_dynamic_ui();
        } else {
            // The common path: only velocity/input/view state changed. Preserve
            // the stable prefix and rewrite the tiny movement tail in place.
            self.rebuild_movement_ui();
        }
    }

    pub(in crate::renderer) fn set_transient_ui(
        &mut self,
        falling_death_fade: f32,
        falling_death_active: bool,
        chat_lines: Vec<ui::UiChatLine>,
        console_notify_lines: Vec<ui::UiConsoleNotifyLine>,
        center_print: Option<ui::UiCenterPrint>,
        fishing: Option<ui::fishing::View>,
        demo_timeline: Option<ui::DemoTimelineUi>,
        prediction_debug: Option<ui::PredictionDebugUi>,
        crosshair_target: ui::UiCrosshairTarget,
        force_select: Option<ui::UiForceSelect>,
        weapon_select: Option<ui::UiWeaponSelect>,
        inventory_select: Option<ui::UiInventorySelect>,
        jk2_flags: Vec<ui::Jk2FlagUi>,
        jk2_inventory: Option<ui::Jk2InventoryUi>,
        powerups: Vec<ui::UiPowerup>,
        follow_name: Option<String>,
        game_timer: Option<String>,
        mini_scores: Option<ui::UiMiniScores>,
        hud_score: Option<ui::UiHudScore>,
        enemy_info: Option<ui::UiEnemyInfo>,
        race_timer: Option<crate::japro_cg::RaceTimerUi>,
        vote_line: Option<String>,
        siege_hud: Option<ui::UiSiegeHud>,
        scoreboard: Option<ui::UiScoreboard>,
        scoreboard_focus_client: Option<i32>,
        killfeed: Option<ui::UiKillfeed>,
        chat_anim: ui::UiChatAnim,
        speedometer: Option<crate::speedometer::Ui>,
        lagometer: Option<crate::lagometer::Ui>,
        team_overlay: Option<ui::TeamOverlayUi>,
        spectator_broadcast: Option<ui::SpectatorBroadcastUi>,
    ) {
        self.ui_state.falling_death_fade = falling_death_fade;
        self.ui_state.falling_death_active = falling_death_active;
        self.ui_state.chat_lines = chat_lines;
        self.ui_state.console_notify_lines = console_notify_lines;
        self.ui_state.center_print = center_print;
        self.ui_state.fishing = fishing;
        self.ui_state.demo_timeline = demo_timeline;
        self.ui_state.prediction_debug = prediction_debug;
        self.ui_state.crosshair_target = crosshair_target;
        self.ui_state.force_select = force_select;
        self.ui_state.weapon_select = weapon_select;
        self.ui_state.inventory_select = inventory_select;
        self.ui_state.jk2_flags = jk2_flags;
        self.ui_state.jk2_inventory = jk2_inventory;
        self.ui_state.powerups = powerups;
        self.ui_state.follow_name = follow_name;
        self.ui_state.game_timer = game_timer;
        self.ui_state.mini_scores = mini_scores;
        self.ui_state.hud_score = hud_score;
        self.ui_state.enemy_info = enemy_info;
        self.ui_state.race_timer = race_timer;
        self.ui_state.vote_line = vote_line;
        self.ui_state.siege_hud = siege_hud;
        let scoreboard_changed = self.ui_state.scoreboard != scoreboard
            || self.ui_state.scoreboard_focus_client != scoreboard_focus_client;
        self.ui_state.scoreboard = scoreboard;
        self.ui_state.scoreboard_focus_client = scoreboard_focus_client;
        self.ui_state.killfeed = killfeed;
        self.ui_state.chat_anim = chat_anim;
        self.ui_state.speedometer = speedometer;
        self.ui_state.lagometer = lagometer;
        self.ui_state.team_overlay = team_overlay;
        let replaced_native = |state: &Option<ui::SpectatorBroadcastUi>| {
            state.as_ref().is_some_and(|b| b.replaces_native_vitals())
        };
        let native_vitals_changed =
            replaced_native(&self.ui_state.spectator_broadcast) != replaced_native(&spectator_broadcast);
        self.ui_state.spectator_broadcast = spectator_broadcast;
        let avatars_ready = self.sync_ui_avatars();
        self.sync_ui_chat_emojis();
        if native_vitals_changed {
            // The native health/force meters live in the stable dynamic batch.
            self.rebuild_dynamic_ui();
        }
        self.load_ui_icons_if_needed();
        self.sync_ui_team_icons();
        self.sync_enemy_icon_shader();
        self.sync_ui_extension_images();
        if avatars_ready && self.ui_state.settings_page.as_ref().is_some_and(|page| page.downloads.is_some()) {
            self.rebuild_ui();
        } else if scoreboard_changed || avatars_ready {
            // Scoreboard visibility and focus are transient state. Rebuild its
            // retained batch only when either input changes.
            self.rebuild_retained_ui();
        }
        self.rebuild_transient_ui();
    }

    pub(in crate::renderer) fn set_ui_telemetry(
        &mut self,
        perf: ui::PerfStats,
        threads: std::sync::Arc<[ui::ThreadPerfStats]>,
    ) {
        self.ui_state.perf = perf;
        self.ui_state.threads = threads;
        // Telemetry is part of the small volatile overlay batch. Rebuilding it
        // never touches retained console/menu/scoreboard geometry.
        if crate::performance::overlay::corner(self.ui_state.video.draw_fps) != 0 {
            self.rebuild_transient_ui();
        }
    }

    pub(in crate::renderer) fn set_egui(&mut self, frame: Option<EguiRenderData>) {
        let Some(mut frame) = frame else {
            self.egui_active = false;
            self.egui_present_token = None;
            self.egui_paint_jobs.clear();
            for texture_id in self.egui_pending_free.drain(..) {
                self.egui_renderer.free_texture(&texture_id);
            }
            return;
        };

        for (texture_id, image_deltas) in &frame.textures_delta.set {
            for image_delta in image_deltas {
                self.egui_renderer
                    .update_texture(&self.device, &self.queue, *texture_id, image_delta);
            }
        }
        self.egui_pending_free.extend(frame.textures_delta.free.iter().copied());
        frame.textures_delta.clear();
        self.egui_paint_jobs = std::mem::take(&mut frame.paint_jobs);
        self.egui_pixels_per_point = frame.pixels_per_point.max(0.25);
        self.egui_active = true;
        self.egui_present_token = frame.present_token;
    }

    pub(in crate::renderer) fn submit_egui(&mut self, frame_view: &wgpu::TextureView) {
        self.submit_egui_impl(frame_view, false, false);
    }

    pub(in crate::renderer) fn submit_egui_deferred_hdr(&mut self, frame_view: &wgpu::TextureView) {
        self.submit_egui_impl(frame_view, true, false);
    }

    /// Loading dialogs are painted over the native loading screen. In encoded
    /// HDR mode that screen and egui share the same UI texture: don't clear
    /// the native bars before painting the dialog over them.
    pub(in crate::renderer) fn submit_egui_deferred_hdr_over_native(&mut self, frame_view: &wgpu::TextureView) {
        self.submit_egui_impl(frame_view, true, true);
    }

    fn submit_egui_impl(&mut self, frame_view: &wgpu::TextureView, defer_hdr_composite: bool,
        preserve_native_hdr_ui: bool) {
        if !self.egui_active || (self.egui_paint_jobs.is_empty() && !self.neon_chrome_wanted()) {
            return;
        }

        // This allocation and extra overlay pass are never used during normal
        // gameplay. Unlike CPU texture baking, this also handles text and
        // egui user textures, including material preview thumbnails.
        let compensate_ui = self.ui_gamma_active() && self.hdr_output.is_none();
        if compensate_ui { self.ensure_egui_ui_gamma(); }
        let screen = egui_wgpu::ScreenDescriptor {
            size_in_pixels: [self.config.width.max(1), self.config.height.max(1)],
            pixels_per_point: self.egui_pixels_per_point,
        };
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("JKA egui overlay encoder"),
            });
        let callback_command_buffers = self.egui_renderer.update_buffers(
            &self.device,
            &self.queue,
            &mut encoder,
            &self.egui_paint_jobs,
            &screen,
        );
        // The footer and submenu typography are actual WGPU neon tubes.
        // Composite into egui's UI target *before* widgets. For the gamma/HDR
        // intermediates both passes must share the same transparent layer.
        let chrome_target = if compensate_ui {
            &self.ui_gamma_egui.as_ref().expect("egui gamma target").view
        } else {
            self.hdr_output.as_ref().map_or(frame_view, |output| &output.ui_view)
        }.clone();
        let chrome_format = if self.hdr_output.is_some() { wgpu::TextureFormat::Rgba8Unorm }
            else { self.config.format };
        let chrome_drawn = self.encode_neon_chrome(&mut encoder, &chrome_target,
            chrome_format, compensate_ui || self.hdr_output.is_some());
        {
            let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("JKA egui overlay"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: if compensate_ui {
                        &self.ui_gamma_egui.as_ref().expect("egui gamma target").view
                    } else {
                        self.hdr_output.as_ref().map_or(frame_view, |output| &output.ui_view)
                    },
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: if (self.hdr_output.is_some() || compensate_ui)
                            && !chrome_drawn && !preserve_native_hdr_ui {
                            wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT)
                        } else {
                            wgpu::LoadOp::Load
                        },
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            let mut pass = pass.forget_lifetime();
            self.egui_renderer
                .render(&mut pass, &self.egui_paint_jobs, &screen);
        }
        if compensate_ui {
            let resources = self.ui_gamma_egui.as_ref().expect("egui gamma compositor");
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("HW scene-only egui overlay composite"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: frame_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None, timestamp_writes: None, occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&resources.pipeline);
            pass.set_bind_group(0, &resources.group, &[]);
            pass.draw(0..3, 0..1);
        }
        if !defer_hdr_composite {
            if let Some(output) = &self.hdr_output {
                output.composite_ui(&mut encoder, frame_view);
            }
        }
        let egui_command_buffer = encoder.finish();
        self.queue.submit(
            callback_command_buffers
                .into_iter()
                .chain(std::iter::once(egui_command_buffer)),
        );

        for texture_id in self.egui_pending_free.drain(..) {
            self.egui_renderer.free_texture(&texture_id);
        }
    }

    pub(in crate::renderer) fn menu_backdrop_requested(&self) -> bool {
        // In Studio the recorded world is composited separately; blurring its
        // fullscreen backing image would defeat viewport isolation.
        if self.studio_world_viewport.is_some() { return false; }
        // The frontend Main scene is artwork, not a page that needs a blurred
        // and desaturated background. Avoid both the grading and its extra pass.
        // It does use the same lazily allocated scene capture as the source of
        // the renderer-drawn main page (neon_menu.rs).
        self.neon_menu_wanted()
            || (!self.ui_state.frontend_main_scene
                // Profile shows the character in the sharp live world.
                && self.ui_state.profile_page.is_none()
                && !self.ui_state.video.skip_ui
                && self.ui_state.loading.is_none()
                && (self.ui_state.mode == ui::OverlayMode::Game
                    || (self.ui_state.mode == ui::OverlayMode::Video
                        && self.ui_state.setup_selected != 1)))
    }

    /// The scene may render into the backdrop source this frame. The main page
    /// waits for its own pipelines too, rendering straight to the frame until then.
    pub(in crate::renderer) fn menu_backdrop_ready(&self) -> bool {
        self.menu_backdrop.is_some() && (!self.neon_menu_wanted() || self.neon_menu_ready())
    }

    pub(in crate::renderer) fn ensure_menu_backdrop_resources(&mut self) {
        let width = self.config.width.max(1);
        let height = self.config.height.max(1);
        let format = self.config.format;
        if self
            .menu_backdrop
            .as_ref()
            .is_some_and(|resources| resources.width == width && resources.height == height)
        {
            return;
        }
        // Never use an old-size backdrop while its replacement is compiling.
        self.menu_backdrop = None;
        let key = PipelineJobKey::new("menu-backdrop", 0, pipeline_hash(&(width, height, format)));
        if let Some(resources) = self.pipeline_jobs.take_ready::<MenuBackdropResources>(key) {
            self.menu_backdrop = Some(resources);
            return;
        }
        let device = self.device.clone();
        let sampler = self.post_sampler.clone();
        self.pipeline_jobs.request(key, "menu backdrop", move || {
            create_menu_backdrop_resources(&device, &sampler, width, height, format)
        });
    }

    /// `plain_scene`: the frame of a cached-scene capture, which must not
    /// contain the main page's overlays.
    pub(in crate::renderer) fn submit_menu_backdrop(&self, frame_view: &wgpu::TextureView, plain_scene: bool) {
        if self.neon_menu_wanted() && self.submit_neon_menu(frame_view, plain_scene) {
            return;
        }
        let Some(backdrop) = &self.menu_backdrop else {
            return;
        };
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("JKA menu backdrop encoder"),
            });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("JKA menu Gaussian backdrop"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: frame_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&backdrop.pipeline);
            pass.set_bind_group(0, &backdrop.bind_group, &[]);
            pass.draw(0..3, 0..1);
        }
        self.queue.submit([encoder.finish()]);
    }

    /// Resolve only visible authored HUD shaders, then evaluate their stages at
    /// presentation time. The source UI vertex stream stays intact, and the
    /// painter-order splitter below removes authored quads from the atlas pass.
    pub(in crate::renderer) fn prepare_ui_icon_shaders(&mut self) {
        self.ui_icon_shader_batches.clear();
        self.ui_icon_shader_vertices.clear();
        if let Some(gpu) = self.hud_shader_gpu.as_mut() { gpu.pending.clear(); }
        if self.ui_state.video.skip_ui ||
            !(self.ui_icons_loaded && self.ui_state.icon_shader_flags.iter().any(|&flag| flag)
              || self.ui_state.extension_shader_flags.iter().any(|&flag| flag)
              || !self.hud_shader_sources.is_empty()
              || self.ui_state.enemy_info.is_some())
        { return; }
        let segments = Self::collect_ui_shader_segments(&[
            self.ui_dynamic_vertices.as_slice(),
            self.ui_transient_vertices.as_slice(),
            self.ui_retained_vertices.as_slice(),
        ]);
        if segments.is_empty() { return; }
        // Move only the scratch vectors, not the source HUD. The local and
        // stream compositor each get their own painter-order batch offsets.
        let mut vertices = std::mem::take(&mut self.ui_icon_shader_vertices);
        let mut batches = std::mem::take(&mut self.ui_icon_shader_batches);
        self.prepare_ui_icon_shader_segments(segments, None, &mut vertices, &mut batches);
        if !vertices.is_empty() {
            self.queue.write_buffer(&self.ui_icon_shader_buffer, 0, bytemuck::cast_slice(&vertices));
        }
        self.ui_icon_shader_vertices = vertices;
        self.ui_icon_shader_batches = batches;
    }

    /// Build authored HUD stages from the *redacted stream* vertices, rather
    /// than using the original game's shader draw offsets or unfiltered UI.
    /// The caller owns a separate GPU vertex buffer for these stages.
    pub(in crate::renderer) fn prepare_stream_ui_icon_shaders(
        &mut self, snapshot: &UiSnapshot, vertices: &[UiVertex],
    ) -> (Vec<UiVertex>, Vec<UiIconShaderBatch>) {
        if snapshot.video.skip_ui || vertices.is_empty() ||
            !(self.ui_icons_loaded && snapshot.icon_shader_flags.iter().any(|&flag| flag)
              || snapshot.extension_shader_flags.iter().any(|&flag| flag)
              || !self.hud_shader_sources.is_empty()
              || snapshot.enemy_info.is_some())
        { return (Vec::new(), Vec::new()); }
        let segments = Self::collect_ui_shader_segments(&[vertices]);
        let mut shader_vertices = Vec::new();
        let mut batches = Vec::new();
        if !segments.is_empty() {
            // Do NOT clear the local HUD uniforms here. Both streams may draw
            // in the same frame; append stream uniforms after local offsets.
            self.prepare_ui_icon_shader_segments(segments, Some(snapshot),
                &mut shader_vertices, &mut batches);
        }
        (shader_vertices, batches)
    }

    /// Each input slice is a separate painter layer. A stream passes its
    /// flattened filtered HUD as layer 0, so offsets refer to that buffer.
    fn collect_ui_shader_segments(sources: &[&[UiVertex]]) -> Vec<(u8, u32, usize, Vec<UiVertex>)> {
        let mut segments = Vec::new();
        for (layer, source) in sources.iter().enumerate() {
            let mut i = 0;
            while i + 3 <= source.len() {
                let mark = source[i].textured;
                if let Some(index) = ui_shader_material_index(mark) {
                    let start = i;
                    i += 3;
                    while i + 3 <= source.len()
                        && ui_shader_material_index(source[i].textured) == Some(index)
                    { i += 3; }
                    segments.push((layer as u8, start as u32, index, source[start..i].to_vec()));
                } else { i += 3; }
            }
        }
        segments
    }

    fn prepare_ui_icon_shader_segments(
        &mut self,
        segments: Vec<(u8, u32, usize, Vec<UiVertex>)>,
        stream_snapshot: Option<&UiSnapshot>,
        shader_vertices: &mut Vec<UiVertex>,
        shader_batches: &mut Vec<UiIconShaderBatch>,
    ) {
        // Native authored icons use the existing cached/on-demand resolver;
        // extension stages arrive pre-resolved from the HUD image worker.
        let seconds = self.frame_time();
        let gamma_active = self.ui_gamma_active();
        let srgb_output = self.config.format.is_srgb();
        // Fold the old dedicated icon capacity into the shared buffer without
        // allowing either workload to consume the other's vertex budget.
        let mut enemy_stage_vertices = 0;
        for (layer, original_start, index, quad) in segments {
            let original_end = original_start + quad.len() as u32;
            let is_enemy = index == ENEMY_INFO_SHADER_INDEX;
            if !is_enemy && index >= USER_SHADER_INDEX_BASE {
                let command_index = index - USER_SHADER_INDEX_BASE;
                let widget_index = command_index / crate::extensions::MAX_HUD_COMMANDS;
                let command_index = command_index % crate::extensions::MAX_HUD_COMMANDS;
                let ui_state = stream_snapshot.unwrap_or(&self.ui_state);
                let command = ui_state.extension_hud.get(widget_index)
                    .and_then(|w| w.widget.commands.get(command_index));
                if let Some(crate::extensions::HudCommand::ShaderImage {
                    name, params, ..
                }) = command {
                    let found = self.hud_shader_sources.iter().any(|(key, _)| key == name);
                    let source_index = ui_state.extension_images.iter().position(|v| v == name);
                    if found {
                        if let (Some(source_index), Some(gpu)) = (source_index, self.hud_shader_gpu.as_mut()) {
                            let (uv0, uv1) = ui_state.extension_uv(source_index);
                            let uniform = HudShaderUniform {
                                atlas_rect: [uv0[0], uv0[1], uv1[0]-uv0[0], uv1[1]-uv0[1]],
                                values: *params,
                                clock: [seconds, self.gamma,
                                    if gamma_active { 1.0 } else { 0.0 },
                                    if srgb_output { 1.0 } else { 0.0 }],
                            };
                            if let Some(offset) = gpu.append(uniform) {
                                if shader_vertices.len() - enemy_stage_vertices + quad.len() <= UI_ICON_SHADER_MAX_VERTICES {
                                    let start = shader_vertices.len() as u32;
                                    shader_vertices.extend(quad.iter().map(|v| {
                                        let mut v = *v;
                                        v.textured = ui::EXT_IMAGE_TEXTURE_SOURCE;
                                        v
                                    }));
                                    shader_batches.push(UiIconShaderBatch {
                                        layer, original_start, original_end,
                                        stage: ScreenFxBatch {
                                            range: start..shader_vertices.len() as u32,
                                            blend: FxBlend::Alpha, texture_key: None,
                                        },
                                        user: Some((name.clone(), offset)),
                                    });
                                    continue;
                                }
                            }
                        }
                    }
                }
                // Missing shader, image, or budget: suppress the custom tag.
                // The shader is optional and cannot corrupt the stock pipeline.
                continue;
            }
            // Every shader-tagged span must be excluded from the native UI
            // pipeline even if its authored material is missing/unrenderable.
            shader_batches.push(UiIconShaderBatch {
                layer, original_start, original_end,
                stage: ScreenFxBatch {
                    range: 0..0, blend: FxBlend::Alpha, texture_key: None,
                },
                user: None,
            });
            if !is_enemy && !self.ui_icon_shader_materials.contains_key(&index) {
                if self.ui_icon_shader_resolver.is_none() {
                    let Ok(assets) = AssetSearchPath::open_game(
                        &self.base, self.detail_texture_game.as_deref(),
                    ) else { continue; };
                    match crate::fx::new_fx_material_resolver(assets) {
                        Ok(resolver) => self.ui_icon_shader_resolver = Some(resolver),
                        Err(error) => { eprintln!("HUD shader resolver: {error}"); continue; }
                    }
                }
                let is_extension = index >= ui::ICON_NAMES.len();
                let name = if is_extension {
                    stream_snapshot.unwrap_or(&self.ui_state)
                        .extension_images.get(index - ui::ICON_NAMES.len()).cloned()
                } else {
                    Some(ui::icon_name(index).into_owned()).filter(|name| !name.is_empty())
                };
                let Some(name) = name else { continue; };
                let name = name.as_str();
                let requested = if !is_extension &&
                    (ui::ICON_WEAPON_NO_AMMO_BASE..ui::ICON_WEAPON_STAFF).contains(&index)
                { format!("{name}_na") } else { name.to_owned() };
                let Some(resolver) = self.ui_icon_shader_resolver.as_mut() else { continue; };
                let fallback = if !is_extension &&
                    (ui::ICON_WEAPON_NO_AMMO_BASE..ui::ICON_INVENTORY_BASE).contains(&index) {
                    Some((if index >= ui::ICON_WEAPON_STAFF {
                        "gfx/hud/w_icon_lightsaber"
                    } else { name }).to_owned())
                } else { None };
                let materials = resolver.fx_material_stages_if_present(&requested)
                    .or_else(|| fallback.as_deref()
                        .and_then(|path| resolver.fx_material_stages_if_present(path)));
                let Some(stages) = materials else {
                    eprintln!("HUD shader {requested}: unable to resolve authored material");
                    // Avoid repeating VFS lookups/log spam at 2000 FPS.
                    self.ui_icon_shader_materials.insert(index, Vec::new());
                    continue;
                };
                self.ui_icon_shader_materials.insert(index, stages);
            }
            // Temporarily move the cached stage list to avoid borrowing self
            // while lazy-created FX pipelines and texture bind groups are built.
            let stages = if is_enemy {
                // The stream builds its own geometry from a redacted snapshot;
                // never use a local material if its icon identity differs.
                let wanted = stream_snapshot.unwrap_or(&self.ui_state).enemy_info.as_ref()
                    .and_then(|enemy| enemy.icon_paths.first());
                if wanted != self.enemy_icon_key.as_ref() { continue; }
                std::mem::take(&mut self.enemy_icon_materials)
            } else {
                let Some(stages) = self.ui_icon_shader_materials.remove(&index) else { continue; };
                stages
            };
            let shader_start = shader_vertices.len();
            for stage in stages.iter().take(64) {
                let (used, limit) = if is_enemy {
                    (enemy_stage_vertices, ENEMY_ICON_SHADER_MAX_VERTICES)
                } else {
                    (shader_vertices.len() - enemy_stage_vertices, UI_ICON_SHADER_MAX_VERTICES)
                };
                if used + quad.len() > limit { break; }
                self.ensure_screen_fx_pipeline(stage.blend);
                let texture_key = stage.texture_at_time(seconds)
                    .map(|texture| self.ensure_screen_fx_texture(&texture));
                let time = jka_assets::shader::shader_time(
                    seconds, stage.shader_time_offset, stage.shader_clamp_time,
                );
                let start = shader_vertices.len() as u32;
                for mut v in quad.iter().copied() {
                    // The extension's atlas UVs encode clipping and mirroring.
                    // Remap them into the original image's 0..1 UV domain
                    // before applying authored tcMods and sampling stage maps.
                    if !is_enemy && index >= ui::ICON_NAMES.len() {
                        let (uv0, uv1) = stream_snapshot.unwrap_or(&self.ui_state)
                            .extension_uv(index - ui::ICON_NAMES.len());
                        v.uv = [
                            (v.uv[0] - uv0[0]) / (uv1[0] - uv0[0]),
                            (v.uv[1] - uv0[1]) / (uv1[1] - uv0[1]),
                        ];
                    }
                    v.uv = stage.tc_mods.iter().fold(v.uv, |uv, &modifier|
                        crate::fx::draw::modified_uv(uv, [0.0; 3], modifier, time));
                    v.color = UiVertex::pack_color(stage.float_vertex_color_at_time(
                        UiVertex::unpack_color(v.color), seconds));
                    let cut = stage.alpha_test;
                    v.textured = if cut >= 0.74 { 3.0 } else if cut >= 0.49 { 2.0 }
                        else if cut > 0.0 { 4.0 } else if cut < 0.0 { 5.0 } else { 1.0 };
                    shader_vertices.push(v);
                }
                shader_batches.push(UiIconShaderBatch {
                    layer,
                    original_start,
                    original_end,
                    stage: ScreenFxBatch {
                        range: start..shader_vertices.len() as u32,
                        blend: stage.blend,
                        texture_key,
                    },
                    user: None,
                });
            }
            if !is_enemy && shader_start == shader_vertices.len() {
                rverbose!(1, "HUD shader icon {index}: no renderable stages");
            }
            if is_enemy {
                enemy_stage_vertices += shader_vertices.len() - shader_start;
                self.enemy_icon_materials = stages;
            } else {
                self.ui_icon_shader_materials.insert(index, stages);
            }
        }
        if let Some(gpu) = self.hud_shader_gpu.as_ref() {
            if !gpu.pending.is_empty() {
                self.queue.write_buffer(&gpu.uniforms, 0, &gpu.pending);
            }
        }
        // Render with the already compiled pipeline, or display the original
        // image while a first-use shader PSO is being prepared asynchronously.
        let names: Vec<_> = shader_batches.iter()
            .filter_map(|batch| batch.user.as_ref().map(|(name, _)| name.clone()))
            .collect();
        // Prepare the native and encoded attachment variants independently.
        // Both remain cold until this extension actually draws an image shader.
        // The encoded target can be BGRA UNORM or HDR's RGBA UNORM UI canvas.
        let native_format = self.config.format;
        let encoded_format = self.native_2d_encoded_surface_eligible().then(|| {
            if self.hdr_output.is_some() {
                wgpu::TextureFormat::Rgba8Unorm
            } else {
                native_format.remove_srgb_suffix()
            }
        }).filter(|&format| format != native_format);
        for name in names {
            self.ensure_hud_shader_pipeline(&name, native_format);
            if let Some(format) = encoded_format {
                self.ensure_hud_shader_pipeline(&name, format);
            }
        }
    }

    pub(in crate::renderer) fn draw_ui_batches<'a>(
        pass: &mut wgpu::RenderPass<'a>,
        ui_pipeline: &'a wgpu::RenderPipeline,
        ui_bind_group: &'a wgpu::BindGroup,
        dynamic_buffer: &'a wgpu::Buffer,
        dynamic_vertex_count: u32,
        transient_buffer: &'a wgpu::Buffer,
        transient_vertex_count: u32,
        retained_buffer: &'a wgpu::Buffer,
        retained_vertex_count: u32,
    ) {
        pass.set_pipeline(ui_pipeline);
        pass.set_bind_group(0, ui_bind_group, &[]);
        // Draw the gameplay HUD, transient chat/center-print and telemetry, then
        // retained foreground UI such as the scoreboard, console, and inspector.
        if dynamic_vertex_count != 0 {
            pass.set_vertex_buffer(0, dynamic_buffer.slice(..));
            pass.draw(0..dynamic_vertex_count, 0..1);
        }
        if transient_vertex_count != 0 {
            pass.set_vertex_buffer(0, transient_buffer.slice(..));
            pass.draw(0..transient_vertex_count, 0..1);
        }
        if retained_vertex_count != 0 {
            pass.set_vertex_buffer(0, retained_buffer.slice(..));
            pass.draw(0..retained_vertex_count, 0..1);
        }
    }

    /// Preserve painter order for mixed native atlas quads and authored FX
    /// stages. In the common case (no shader-tagged UI), call the old fast
    /// batcher directly: zero extra draws and no per-frame texture work.
    #[allow(clippy::too_many_arguments)]
    pub(in crate::renderer) fn draw_ui_batches_shadered<'a>(
        pass: &mut wgpu::RenderPass<'a>,
        ui_pipeline: &'a wgpu::RenderPipeline,
        ui_group: &'a wgpu::BindGroup,
        ui_gamma_group: Option<&'a wgpu::BindGroup>,
        dynamic_buffer: &'a wgpu::Buffer,
        dynamic_count: u32,
        transient_buffer: &'a wgpu::Buffer,
        transient_count: u32,
        retained_buffer: &'a wgpu::Buffer,
        retained_count: u32,
        shader_buffer: &'a wgpu::Buffer,
        shader_batches: &'a [UiIconShaderBatch],
        shaders: &'a HashMap<FxBlend, wgpu::RenderPipeline>,
        textures: &'a HashMap<String, ScreenFxTexture>,
        white: &'a wgpu::BindGroup,
        encoded: bool,
        shader_target_format: wgpu::TextureFormat,
        user_gpu: Option<&'a HudShaderGpu>,
    ) {
        if shader_batches.is_empty() {
            Self::draw_ui_batches(pass, ui_pipeline, ui_group,
                dynamic_buffer, dynamic_count, transient_buffer,
                transient_count, retained_buffer, retained_count);
            return;
        }
        for (layer, (buffer, total)) in [
            (dynamic_buffer, dynamic_count),
            (transient_buffer, transient_count),
            (retained_buffer, retained_count),
        ].into_iter().enumerate() {
            let mut cursor = 0;
            let mut index = 0;
            while index < shader_batches.len() {
                let item = &shader_batches[index];
                if item.layer as usize != layer { index += 1; continue; }
                let start = item.original_start.min(total);
                let end = item.original_end.min(total);
                if start > cursor {
                    pass.set_pipeline(ui_pipeline);
                    pass.set_bind_group(0, ui_group, &[]);
                    if let Some(gamma) = ui_gamma_group {
                        pass.set_bind_group(1, gamma, &[]);
                    }
                    pass.set_vertex_buffer(0, buffer.slice(..));
                    pass.draw(cursor..start, 0..1);
                }
                // All stages for this original span are emitted sequentially,
                // before the next native HUD element is drawn.
                pass.set_vertex_buffer(0, shader_buffer.slice(..));
                while index < shader_batches.len()
                    && shader_batches[index].layer as usize == layer
                    && shader_batches[index].original_start == item.original_start
                {
                    let batch = &shader_batches[index].stage;
                    if !batch.range.is_empty() {
                        if let Some((name, offset)) = &shader_batches[index].user {
                            // Do not draw the shader's source noise atlas
                            // image as a rectangular placeholder before its
                            // first-use PSO is ready. The extension's ordinary
                            // images, frame and text remain visible meanwhile.
                            if let Some(gpu) = user_gpu {
                                if let Some(pipeline) = gpu.pipelines.get(name)
                                    .and_then(|variants| variants.get(&shader_target_format)) {
                                    pass.set_pipeline(pipeline);
                                    pass.set_bind_group(0, ui_group, &[]);
                                    pass.set_bind_group(1, &gpu.group, &[*offset]);
                                    pass.draw(batch.range.clone(), 0..1);
                                }
                            }
                        } else if let Some(pipeline) = shaders.get(&batch.blend) {
                            let group = batch.texture_key.as_ref()
                                .and_then(|key| textures.get(key))
                                .map_or(white, |texture| if encoded { &texture.encoded_bind_group } else { &texture.bind_group });
                            pass.set_pipeline(pipeline);
                            pass.set_bind_group(0, group, &[]);
                            if encoded {
                                if let Some(gamma) = ui_gamma_group { pass.set_bind_group(1, gamma, &[]); }
                            }
                            pass.draw(batch.range.clone(), 0..1);
                        }
                    }
                    index += 1;
                }
                cursor = end;
            }
            if cursor < total {
                pass.set_pipeline(ui_pipeline);
                pass.set_bind_group(0, ui_group, &[]);
                if let Some(gamma) = ui_gamma_group {
                    pass.set_bind_group(1, gamma, &[]);
                }
                pass.set_vertex_buffer(0, buffer.slice(..));
                pass.draw(cursor..total, 0..1);
            }
        }
    }

    pub(in crate::renderer) fn draw_screen_fx_batches<'a>(
        pass: &mut wgpu::RenderPass<'a>,
        vertex_buffer: &'a wgpu::Buffer,
        vertex_count: u32,
        batches: &'a [ScreenFxBatch],
        pipelines: &'a HashMap<FxBlend, wgpu::RenderPipeline>,
        textures: &'a HashMap<String, ScreenFxTexture>,
        white_bind_group: &'a wgpu::BindGroup,
        encoded: bool,
        encoded_gamma_group: Option<&'a wgpu::BindGroup>,
    ) {
        if vertex_count == 0 {
            return;
        }
        pass.set_vertex_buffer(0, vertex_buffer.slice(..));
        for batch in batches {
            let Some(pipeline) = pipelines.get(&batch.blend) else {
                continue;
            };
            let bind_group = batch
                .texture_key
                .as_ref()
                .and_then(|key| textures.get(key))
                .map_or(white_bind_group, |texture| if encoded { &texture.encoded_bind_group } else { &texture.bind_group });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, bind_group, &[]);
            if let Some(gamma) = encoded_gamma_group { pass.set_bind_group(1, gamma, &[]); }
            pass.draw(batch.range.clone(), 0..1);
        }
    }

    /// With a menu open this runs *after* egui so the readout stays on top of
    /// the menu instead of being covered by it: these are status displays the
    /// player is usually watching while changing a setting.
    pub(in crate::renderer) fn submit_ui_overlay(&mut self, frame_view: &wgpu::TextureView, encoded_surface: Option<&wgpu::TextureView>) {
        if self.screen_fx_vertex_count == 0
            && self.ui_vertex_count == 0
            && self.ui_dynamic_vertex_count == 0
            && self.ui_transient_vertex_count == 0
            && !self.frame_time_graph.draw_ready(self.egui_active)
        {
            return;
        }
        let gamma_active = self.ui_gamma_active();
        let encoded = encoded_surface.is_some();
        let ui_gamma = if gamma_active { self.ui_gamma_native.as_ref() } else { None };
        let encoded_gamma = if encoded { ui_gamma } else { None };
        let encoded_gamma_group = encoded_gamma.map(|r| &r.encoded_group);
        let ui_view = encoded_surface.unwrap_or(frame_view);
        let ui_pipelines = if let Some(gamma) = encoded_gamma { &gamma.encoded_fx_pipelines }
            else if encoded { &self.screen_fx_encoded_pipelines } else { &self.screen_fx_pipelines };
        let ui_group = if encoded { &self.ui_encoded_bind_group } else { &self.ui_bind_group };
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("JKA UI overlay encoder"),
            });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("JKA UI overlay"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: ui_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: if encoded && self.hdr_output.is_some()
                            && (!self.egui_active || (self.egui_paint_jobs.is_empty() && !self.neon_chrome_wanted())) {
                            wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT)
                        } else {
                            wgpu::LoadOp::Load
                        },
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            // OpenJK draws CG_SaberClashFlare in CG_Draw2D before the ordinary
            // HUD status elements. Keep that ordering and its authored shader
            // blend, while leaving retained UI/console on top.
            Self::draw_screen_fx_batches(
                &mut pass,
                &self.screen_fx_vertex_buffer,
                self.screen_fx_vertex_count,
                &self.screen_fx_batches,
                ui_pipelines,
                &self.screen_fx_textures,
                &self.screen_fx_white_bind_group, encoded, encoded_gamma_group,
            );

            // No extra scene pass: only the native UI pixels are counter-adjusted.
            let ui_pipeline = if let Some(gamma) = encoded_gamma {
                gamma.encoded_pipeline.as_ref().expect("ready encoded gamma UI pipeline")
            } else if encoded {
                self.ui_encoded_pipeline.as_ref().expect("ready encoded UI pipeline")
            } else {
                ui_gamma.map_or(&self.ui_pipeline, |r| &r.pipeline)
            };
            if let Some(group) = encoded_gamma_group.or_else(|| ui_gamma.map(|r| &r.group)) {
                pass.set_bind_group(1, group, &[]);
            }
            Self::draw_ui_batches_shadered(
                &mut pass,
                ui_pipeline,
                ui_group,
                encoded_gamma_group.or_else(|| ui_gamma.map(|r| &r.group)),
                &self.ui_dynamic_vertex_buffer,
                self.ui_dynamic_vertex_count,
                &self.ui_transient_vertex_buffer,
                self.ui_transient_vertex_count,
                &self.ui_vertex_buffer,
                self.ui_vertex_count,
                &self.ui_icon_shader_buffer,
                &self.ui_icon_shader_batches,
                ui_pipelines,
                &self.screen_fx_textures,
                &self.screen_fx_white_bind_group, encoded,
                if encoded {
                    self.ui_encoded_format.expect("encoded 2D UI pipeline initialized")
                } else {
                    self.config.format
                },
                self.hud_shader_gpu.as_ref(),
            );
            self.frame_time_graph.draw(&mut pass, ui_pipeline, ui_group, self.egui_active);
        }
        // Native Settings page titles: main-menu HDR neon tubes over the card.
        let ui_format = if encoded {
            self.ui_encoded_format.unwrap_or(self.config.format)
        } else {
            self.config.format
        };
        self.encode_settings_neon(&mut encoder, ui_view, ui_format);
        self.queue.submit([encoder.finish()]);
    }

    pub(in crate::renderer) fn rebuild_ui(&mut self) {
        self.rebuild_retained_ui();
        self.rebuild_dynamic_ui();
        self.rebuild_transient_ui();
    }

    pub(in crate::renderer) fn rebuild_retained_ui(&mut self) {
        let _unicode_scope = ui::UnicodeFallbackScope::enter_with_requests(
            self.ui_jura_metrics.clone(), Some(self.ui_unicode_worker.requests.clone()));
        let trace_started = self.ui_trace.then(Instant::now);
        if self.ui_state.video.skip_ui {
            self.ui_vertex_count = 0;
            self.ui_retained_vertices.clear();
            return;
        }
        let mut vertices = ui::build_vertices(
            &self.ui_state,
            self.config.width,
            self.config.height,
            self.ui_small_font_metrics.as_ref(),
            self.ui_splash_size,
        );
        let max_vertices = UI_BUFFER_BYTES as usize / std::mem::size_of::<UiVertex>();
        if vertices.len() > max_vertices {
            vertices.truncate(max_vertices - (max_vertices % 3));
        }
        self.ui_vertex_count = u32::try_from(vertices.len()).unwrap_or(u32::MAX);
        if self.ui_vertex_count != 0 {
            self.queue
                .write_buffer(&self.ui_vertex_buffer, 0, bytemuck::cast_slice(&vertices));
        }
        if self.ui_state.icon_shader_flags.iter().any(|&authored| authored) {
            self.ui_retained_vertices = vertices;
        } else {
            self.ui_retained_vertices.clear();
        }
        if let Some(started) = trace_started {
            rverbose!(
                2,
                "[JKA UI] retained rebuild {:.3} ms, {} vertices ({} triangles)",
                started.elapsed().as_secs_f64() * 1000.0,
                self.ui_vertex_count,
                self.ui_vertex_count / 3
            );
        }
    }

    pub(in crate::renderer) fn rebuild_dynamic_ui(&mut self) {
        let _unicode_scope = ui::UnicodeFallbackScope::enter_with_requests(
            self.ui_jura_metrics.clone(), Some(self.ui_unicode_worker.requests.clone()));
        let trace_started = self.ui_trace.then(Instant::now);
        self.ui_dynamic_vertices.clear();
        self.ui_dynamic_stable_vertex_count = 0;
        if self.ui_state.video.skip_ui {
            self.ui_dynamic_vertex_count = 0;
            return;
        }

        // Vignette-only mode is a few quads in the same gameplay batch. Keeping
        // it in the stable prefix preserves the original painter order.
        if self.vignette_enabled && !self.frame_plan.use_post {
            append_vignette_vertices(&mut self.ui_dynamic_vertices);
        }
        ui::build_dynamic_static_vertices(
            &mut self.ui_dynamic_vertices,
            &self.ui_state,
            self.config.width,
            self.config.height,
        );
        let max_vertices = UI_DYNAMIC_BUFFER_BYTES as usize / std::mem::size_of::<UiVertex>();
        if self.ui_dynamic_vertices.len() > max_vertices {
            self.ui_dynamic_vertices
                .truncate(max_vertices - (max_vertices % 3));
        }
        self.ui_dynamic_stable_vertex_count = self.ui_dynamic_vertices.len();
        ui::build_movement_vertices(
            &mut self.ui_dynamic_vertices,
            &self.ui_state,
            self.config.width,
            self.config.height,
        );
        if self.ui_dynamic_vertices.len() > max_vertices {
            self.ui_dynamic_vertices
                .truncate(max_vertices - (max_vertices % 3));
        }
        self.ui_dynamic_vertex_count =
            u32::try_from(self.ui_dynamic_vertices.len()).unwrap_or(u32::MAX);
        if self.ui_dynamic_vertex_count != 0 {
            self.queue.write_buffer(
                &self.ui_dynamic_vertex_buffer,
                0,
                bytemuck::cast_slice(&self.ui_dynamic_vertices),
            );
        }
        if let Some(started) = trace_started {
            rverbose!(
                2,
                "[JKA UI] gameplay rebuild {:.3} ms, {} stable + {} hot vertices",
                started.elapsed().as_secs_f64() * 1000.0,
                self.ui_dynamic_stable_vertex_count,
                self.ui_dynamic_vertices
                    .len()
                    .saturating_sub(self.ui_dynamic_stable_vertex_count)
            );
        }
    }

    pub(in crate::renderer) fn rebuild_movement_ui(&mut self) {
        let _unicode_scope = ui::UnicodeFallbackScope::enter_with_requests(
            self.ui_jura_metrics.clone(), Some(self.ui_unicode_worker.requests.clone()));
        let trace_started = self.ui_trace.then(Instant::now);
        if self.ui_state.video.skip_ui {
            self.ui_dynamic_vertex_count = 0;
            return;
        }
        let max_vertices = UI_DYNAMIC_BUFFER_BYTES as usize / std::mem::size_of::<UiVertex>();
        let stable = self
            .ui_dynamic_stable_vertex_count
            .min(self.ui_dynamic_vertices.len())
            .min(max_vertices);
        self.ui_dynamic_vertices.truncate(stable);
        ui::build_movement_vertices(
            &mut self.ui_dynamic_vertices,
            &self.ui_state,
            self.config.width,
            self.config.height,
        );
        if self.ui_dynamic_vertices.len() > max_vertices {
            self.ui_dynamic_vertices
                .truncate(max_vertices - (max_vertices % 3));
        }
        self.ui_dynamic_vertex_count =
            u32::try_from(self.ui_dynamic_vertices.len()).unwrap_or(u32::MAX);

        // The stable prefix is already resident on the GPU. Upload only the tail
        // that changed with this input/simulation snapshot.
        let tail = &self.ui_dynamic_vertices[stable..];
        if !tail.is_empty() {
            let byte_offset = (stable * std::mem::size_of::<UiVertex>()) as u64;
            self.queue.write_buffer(
                &self.ui_dynamic_vertex_buffer,
                byte_offset,
                bytemuck::cast_slice(tail),
            );
        }
        if let Some(started) = trace_started {
            rverbose!(
                2,
                "[JKA UI] movement tail {:.3} ms, {} vertices / {} bytes",
                started.elapsed().as_secs_f64() * 1000.0,
                tail.len(),
                tail.len() * std::mem::size_of::<UiVertex>()
            );
        }
    }

    pub(in crate::renderer) fn rebuild_transient_ui(&mut self) {
        let _unicode_scope = ui::UnicodeFallbackScope::enter_with_requests(
            self.ui_jura_metrics.clone(), Some(self.ui_unicode_worker.requests.clone()));
        let trace_started = self.ui_trace.then(Instant::now);
        // cg_drawFPS card column: same cadence and snapshot as the transient
        // HUD, separate buffer drawn after every HUD layer.
        self.frame_time_graph.rebuild_column(&self.ui_state, &self.device, &self.queue,
            self.config.width, self.config.height);
        self.ui_transient_vertices.clear();
        if self.ui_state.video.skip_ui {
            self.ui_transient_vertex_count = 0;
            self.ui_transient_stable_vertex_count = 0;
            return;
        }
        ui::build_transient_vertices(
            &mut self.ui_transient_vertices,
            &self.ui_state,
            self.ui_small_font_metrics.as_ref(),
            self.config.width,
            self.config.height,
        );
        let max_vertices = UI_TRANSIENT_BUFFER_BYTES as usize / std::mem::size_of::<UiVertex>();
        if self.ui_transient_vertices.len() > max_vertices {
            self.ui_transient_vertices
                .truncate(max_vertices - (max_vertices % 3));
        }
        self.ui_transient_stable_vertex_count = self.ui_transient_vertices.len();
        self.ui_transient_vertex_count =
            u32::try_from(self.ui_transient_vertices.len()).unwrap_or(u32::MAX);
        // The stable part changed, so the tail's resident copy is no longer known.
        self.ui_transient_tail_uploaded = None;
        if self.ui_transient_vertex_count != 0 {
            self.queue.write_buffer(
                &self.ui_transient_vertex_buffer,
                0,
                bytemuck::cast_slice(&self.ui_transient_vertices),
            );
        }
        if let Some(started) = trace_started {
            rverbose!(
                2,
                "[JKA UI] transient rebuild {:.3} ms, {} vertices",
                started.elapsed().as_secs_f64() * 1000.0,
                self.ui_transient_vertex_count
            );
        }
    }

    pub(in crate::renderer) fn rebuild_player_name_tail(
        &mut self,
        view_proj: Mat4,
        dynamic_crosshair_world: Option<[f32; 3]>,
        projection: Option<super::view_projection::Lens>,
        depth_m: Option<f32>,
    ) {
        let _unicode_scope = ui::UnicodeFallbackScope::enter_with_requests(
            self.ui_jura_metrics.clone(), Some(self.ui_unicode_worker.requests.clone()));
        self.ui_transient_vertices
            .truncate(self.ui_transient_stable_vertex_count);
        if self.ui_state.video.skip_ui {
            self.ui_transient_vertex_count = 0;
            return;
        }

        // TaystJK keeps the crosshair hit in world space until draw time. Do the
        // same here, after the renderer samples the newest subframe view. The endpoint
        // and aim angles arrive as one LatestViewState sample, so this projection uses
        // the exact camera that produced that hit rather than a previous-frame point.
        let tail_start = self.ui_transient_vertices.len();
        ui::build_depth_meter_vertices(&mut self.ui_transient_vertices, &self.ui_state,
            depth_m, self.config.width, self.config.height);
        let remap = |ndc: Vec3| projection.map_or(ndc, |lens| {
            let p = lens.forward([ndc.x, ndc.y]);
            Vec3::new(p[0], p[1], ndc.z)
        });
        // Projected player names and the late-latched crosshair are screen-space
        // CG_Draw2D, even though their vertices are appended after HUD publishing.
        // Check the snapshot boolean once; no cvar lookup in the render loop.
        if self.ui_state.video.draw_2d {
            // Both effects are cg_draw.c 2D output; the rocket target must be
            // projected with the final late-latched view, not an earlier pose.
            let rocket_screen = self.ui_state.rocket_lock.and_then(|lock| {
                let clip = view_proj * Vec3::from_array(crate::scene::render_position(lock.target)).extend(1.0);
                if clip.w <= 0.001 { return None; }
                let ndc = remap(clip.truncate() / clip.w);
                ((0.0..=1.0).contains(&ndc.z) && ndc.x.abs() <= 1.15 && ndc.y.abs() <= 1.15)
                    .then(|| [(ndc.x * 0.5 + 0.5) * self.config.width.max(1) as f32,
                              (0.5 - ndc.y * 0.5) * self.config.height.max(1) as f32])
            });
            ui::build_combat_hud_vertices(
                &mut self.ui_transient_vertices, &self.ui_state, rocket_screen,
                self.config.width, self.config.height,
            );
            if ui::gameplay_hud_visible(&self.ui_state, self.config.width, self.config.height) {
                if let Some(anchor) = dynamic_crosshair_world
                    .filter(|_| self.ui_state.crosshair.effective_dynamic_mode() != 0) {
                    let clip = view_proj * Vec3::from_array(anchor).extend(1.0);
                    if clip.w > 0.001 {
                        let ndc = remap(clip.truncate() / clip.w);
                        if (0.0..=1.0).contains(&ndc.z) && ndc.x.abs() <= 1.15 && ndc.y.abs() <= 1.15 {
                            let x = (ndc.x * 0.5 + 0.5) * self.config.width.max(1) as f32;
                            let y = (0.5 - ndc.y * 0.5) * self.config.height.max(1) as f32;
                            ui::build_crosshair_vertices(
                                &mut self.ui_transient_vertices,
                                &self.ui_state,
                                Some([x, y]),
                                self.config.width,
                                self.config.height,
                            );
                        }
                    }
                }
            }

            if ui::gameplay_hud_visible(&self.ui_state, self.config.width, self.config.height) {
                if let Some(hud) = self.ui_state.vehicle_hud.as_ref() {
                    let project = |position: [f32; 3]| {
                        let clip = view_proj * Vec3::from_array(position).extend(1.0);
                        if clip.w <= 0.001 { return None; }
                        let ndc = remap(clip.truncate() / clip.w);
                        if !ndc.is_finite() { return None; }
                        Some([(ndc.x * 0.5 + 0.5) * self.config.width.max(1) as f32,
                              (0.5 - ndc.y * 0.5) * self.config.height.max(1) as f32])
                    };
                    for bracket in &hud.brackets {
                        let Some(current) = project(bracket.origin) else { continue; };
                        let lead = bracket.lead.and_then(project);
                        ui::build_bracket(&mut self.ui_transient_vertices, &self.ui_state, bracket,
                            current, lead, self.config.width, self.config.height);
                    }
                }
            }

            if let Some(player_names) = self.player_names.as_ref() {
                // Unlike the legacy 640x480 projection, these markers follow
                // the same late-latched, aspect-correct view used by the models.
                // Off/restricted: leads is empty; no extra per-frame work.
                for lead in player_names.leads.iter() {
                    let project = |position: [f32; 3]| {
                        let clip = view_proj * Vec3::from_array(position).extend(1.0);
                        if clip.w <= 0.001 { return None; }
                        let ndc = remap(clip.truncate() / clip.w);
                        if !(0.0..=1.0).contains(&ndc.z) { return None; }
                        Some([(ndc.x * 0.5 + 0.5) * self.config.width.max(1) as f32,
                              (0.5 - ndc.y * 0.5) * self.config.height.max(1) as f32])
                    };
                    let Some(current) = project(lead.current) else { continue; };
                    if current[0] < 0.0 || current[0] >= self.config.width as f32
                        || current[1] < 0.0 || current[1] >= self.config.height as f32 { continue; }
                    let Some(predicted) = project(lead.predicted) else { continue; };
                    ui::build_lead_indicator_vertices(&mut self.ui_transient_vertices,
                        current, predicted, self.config.width, self.config.height);
                }
                for label in player_names.labels.iter() {
                    let clip = view_proj * Vec3::from_array(label.anchor).extend(1.0);
                    if clip.w <= 0.001 {
                        continue;
                    }
                    let ndc = remap(clip.truncate() / clip.w);
                    if !(0.0..=1.0).contains(&ndc.z) || ndc.x.abs() > 1.15 || ndc.y.abs() > 1.15 {
                        continue;
                    }
                    let x = (ndc.x * 0.5 + 0.5) * self.config.width.max(1) as f32;
                    let y = (0.5 - ndc.y * 0.5) * self.config.height.max(1) as f32;
                    ui::build_world_player_label_vertices(
                        &mut self.ui_transient_vertices,
                        label,
                        x,
                        y,
                        player_names.scale,
                        self.ui_small_font_metrics.as_ref(),
                        self.config.width,
                        self.config.height,
                        self.ui_state.jk2_mode && self.ui_state.nwh_hex_colors,
                    );
                }
            }
        }

        let max_vertices = UI_TRANSIENT_BUFFER_BYTES as usize / std::mem::size_of::<UiVertex>();
        if self.ui_transient_vertices.len() > max_vertices {
            self.ui_transient_vertices
                .truncate(max_vertices - (max_vertices % 3));
        }
        self.ui_transient_vertex_count =
            u32::try_from(self.ui_transient_vertices.len()).unwrap_or(u32::MAX);
        self.prepare_ui_icon_shaders();
        let tail = &self.ui_transient_vertices[tail_start.min(self.ui_transient_vertices.len())..];
        if !tail.is_empty() {
            let byte_offset = (tail_start * std::mem::size_of::<UiVertex>()) as u64;
            let bytes: &[u8] = bytemuck::cast_slice(tail);
            // A static crosshair re-sends the same vertices every frame; each
            // queue write is its own GPU copy (~9 us on a UHD 630).
            let unchanged = self.ui_transient_tail_uploaded.as_ref()
                .is_some_and(|(offset, uploaded)| *offset == byte_offset && uploaded.as_slice() == bytes);
            if !unchanged {
                self.queue.write_buffer(&self.ui_transient_vertex_buffer, byte_offset, bytes);
                let (offset, uploaded) = self.ui_transient_tail_uploaded
                    .get_or_insert_with(|| (byte_offset, Vec::new()));
                *offset = byte_offset;
                uploaded.clear();
                uploaded.extend_from_slice(bytes);
            }
        }
    }
}

/// Place images on shelves, largest-first. Each icon gets a one-texel
/// extruded border, which gives linear filtering the same edge clamp as a
/// standalone GL texture. No fixed 64/256 cell or resampling is involved.
fn pack_native_icon_shelves(
    images: &[Option<image::RgbaImage>],
    width: u32,
    max_height: u32,
) -> Option<(u32, Vec<(u32, u32)>)> {
    let mut order: Vec<usize> = (0..images.len())
        .filter(|&i| images[i].is_some())
        .collect();
    order.sort_unstable_by_key(|&i| {
        let im = images[i].as_ref().unwrap();
        (std::cmp::Reverse(im.height()), std::cmp::Reverse(im.width()), i)
    });
    let mut coords = vec![(0, 0); images.len()];
    let mut x: u32 = 2;
    let mut y: u32 = 2;
    let mut row_height: u32 = 0;
    for i in order {
        let image = images[i].as_ref().unwrap();
        let (rw, rh) = (image.width() + 2, image.height() + 2);
        if rw + 4 > width || rh + 4 > max_height { return None; }
        if x + rw + 2 > width {
            y += row_height;
            x = 2;
            row_height = 0;
        }
        if y + rh + 2 > max_height { return None; }
        coords[i] = (x + 1, y + 1);
        x += rw;
        row_height = row_height.max(rh);
    }
    Some(((y + row_height + 2).max(4), coords))
}

/// Keep image-only HUD icons at their decoded native width and height. Authored
/// shader materials bypass this atlas entirely, preserving their live stages.
/// Only shrink an
/// exceptional oversized image when GPU texture-size or memory limits force it;
/// unlike the old fixed-cell atlas, ordinary 32px, 128px, 512px and HD art
/// are copied byte-for-byte into this texture. Returns both pixels and per-icon
/// UVs so weapons, Force icons, crosshairs and the lagometer share one binding.
pub(in crate::renderer) fn assemble_native_icon_atlas(
    mut images: Vec<Option<image::RgbaImage>>,
    max_texture_size: u32,
) -> (TextureData, Vec<([f32; 2], [f32; 2])>) {
    // Cap to a broadly supported size and to 128MiB of uncompressed atlas
    // memory. Individual images remain native unless packing cannot fit.
    let limit = max_texture_size.min(8192).max(8);
    const MAX_PIXELS: u64 = 32 * 1024 * 1024;
    let mut reductions = 0;
    for (i, opt) in images.iter_mut().enumerate() {
        let Some(image) = opt.as_mut() else { continue; };
        let (w, h) = image.dimensions();
        if w + 6 <= limit && h + 6 <= limit { continue; }
        let factor = ((limit - 6) as f64 / w as f64)
            .min((limit - 6) as f64 / h as f64)
            .min(1.0);
        let (nw, nh) = (((w as f64 * factor).floor() as u32).max(1),
                        ((h as f64 * factor).floor() as u32).max(1));
        eprintln!("UI icon {}: {}x{} exceeds GPU atlas limit, shrinking to {}x{}", i, w, h, nw, nh);
        *image = image::imageops::resize(&*image, nw, nh, image::imageops::FilterType::Lanczos3);
        reductions += 1;
    }
    let (width, height, positions) = loop {
        let image_area = images.iter().flatten().map(|im| {
            u64::from(im.width() + 2) * u64::from(im.height() + 2)
        }).sum::<u64>();
        let widest = images.iter().flatten().map(|im| im.width() + 6).max().unwrap_or(4);
        let desired = (image_area as f64).sqrt().ceil() as u32;
        let mut width = desired.max(widest).max(4).next_power_of_two().min(limit);
        let mut packed = None;
        loop {
            if let Some((height, positions)) = pack_native_icon_shelves(&images, width, limit) {
                if u64::from(width) * u64::from(height) <= MAX_PIXELS {
                    packed = Some((width, height, positions));
                    break;
                }
            }
            if width == limit { break; }
            width = width.saturating_mul(2).min(limit);
        }
        if let Some(layout) = packed { break layout; }
        // Real texture constraints, not an arbitrary icon-size target, are the
        // only reason we ever resample. Reduce the largest icon first.
        let Some((i, _)) = images.iter().enumerate().filter_map(|(i, im)| {
            im.as_ref().map(|im| (i, u64::from(im.width()) * u64::from(im.height())))
        }).filter(|&(_, area)| area > 1).max_by_key(|&(_, area)| area) else {
            eprintln!("UI icon atlas: cannot pack icons within texture limits; using transparent placeholder");
            break (4, 4, vec![(0, 0); images.len()]);
        };
        let im = images[i].as_ref().unwrap();
        let (w, h) = im.dimensions();
        let (nw, nh) = ((w * 3 / 4).max(1), (h * 3 / 4).max(1));
        eprintln!("UI icon {}: atlas capacity exceeded, shrinking {}x{} to {}x{}", i, w, h, nw, nh);
        images[i] = Some(image::imageops::resize(im, nw, nh, image::imageops::FilterType::Lanczos3));
        reductions += 1;
    };

    let mut rgba = vec![0u8; width as usize * height as usize * 4];
    let mut uvs = vec![([0.5 / width as f32, 0.5 / height as f32],
                        [0.5 / width as f32, 0.5 / height as f32]); images.len()];
    for (i, opt) in images.iter().enumerate() {
        let Some(im) = opt.as_ref() else { continue; };
        let (x, y) = positions[i];
        if x == 0 || y == 0 { continue; }
        let (w, h) = im.dimensions();
        // Duplicate the outside texel into a one-pixel gutter on all four
        // sides. Bilinear filtering can't bleed from neighbouring artwork.
        for dy in 0..(h + 2) {
            for dx in 0..(w + 2) {
                let src_x = dx.saturating_sub(1).min(w - 1);
                let src_y = dy.saturating_sub(1).min(h - 1);
                let px = im.get_pixel(src_x, src_y);
                let offset = (((y - 1 + dy) * width + (x - 1 + dx)) * 4) as usize;
                rgba[offset..offset + 4].copy_from_slice(&px.0);
            }
        }
        uvs[i] = ([x as f32 / width as f32, y as f32 / height as f32],
                  [(x + w) as f32 / width as f32, (y + h) as f32 / height as f32]);
    }
    rverbose!(1, "UI icon atlas: {}x{}, {} native-size icons, {} GPU-limit reductions",
        width, height, images.iter().flatten().count(), reductions);
    (TextureData {
        label: "JKA UI native-resolution icon atlas".into(),
        source: None, width, height, rgba: (rgba).into(), rgba16f: None,
        mip_level_count: 1, clamp: true, srgb: true,
    }, uvs)
}

/// An explicitly declared shader is authoritative even if a texture with
/// exactly the same qpath also exists (R_RegisterShader semantics).
fn ui_icon_has_authored_shader(
    shaders: &std::collections::BTreeMap<String, jka_assets::shader::Shader>,
    qpath: &str,
) -> bool {
    jka_assets::shader::find_shader(shaders, qpath).is_some()
}

pub(in crate::renderer) fn load_ui_icon_atlas(
    base: &Path,
    game: Option<&Path>,
    jk2: Option<u8>,
    names: &[String],
    max_texture_size: u32,
) -> NativeIconAtlas {
    let mut images = vec![None; ui::ICON_NAMES.len()];
    let mut shaders = vec![false; ui::ICON_NAMES.len()];
    match AssetSearchPath::open_game_as(base, game, jk2) {
        Ok(mut assets) => {
            // Use the same shader-library parsing/override precedence as the
            // world and model loader (including .oshader), not a filename-only
            // atlas lookup. Resolve once per atlas creation, never per frame.
            let mut shader_warnings = Vec::new();
            let shader_library = match crate::materials::shared_shader_library(
                &mut assets, &mut shader_warnings, None, false,
            ) {
                Ok((library, _diagnostics)) => library,
                Err(error) => {
                    eprintln!("UI icon shader library: {error}");
                    let (texture, uvs) = assemble_native_icon_atlas(images, max_texture_size);
                    return (texture, uvs, shaders);
                }
            };
            for warning in shader_warnings {
                rverbose!(2, "UI icon shader library: {warning}");
            }
            for index in 0..ui::ICON_NAMES.len() {
                let name = names[index].as_str();
                if name.is_empty() { continue; }
                let requested = if (ui::ICON_WEAPON_NO_AMMO_BASE..ui::ICON_WEAPON_STAFF).contains(&index) {
                    format!("{name}_na")
                } else {
                    (*name).to_owned()
                };
                let has_authored_shader = ui_icon_has_authored_shader(&shader_library, &requested);
                shaders[index] = has_authored_shader;
                // Authored shader definitions ALWAYS win, and all their stages
                // are rendered standalone. Only implicit images enter the atlas.
                let mut image = if has_authored_shader { None } else {
                    try_load_texture_asset_from_search_path(
                        &mut assets, &requested, true, false, true, "UI icon",
                    )
                };
                // TaystJK's missing no-ammo icons can fall back to the normal
                // weapon artwork, but never override a *found* authored shader.
                if image.is_none() && !has_authored_shader
                    && (ui::ICON_WEAPON_NO_AMMO_BASE..ui::ICON_INVENTORY_BASE).contains(&index)
                {
                    let fallback = if index >= ui::ICON_WEAPON_STAFF {
                        "gfx/hud/w_icon_lightsaber"
                    } else { name };
                    if jka_assets::shader::find_shader(&shader_library, fallback).is_some() {
                        shaders[index] = true;
                    } else {
                        image = try_load_texture_asset_from_search_path(
                            &mut assets, fallback, true, false, true, "UI icon fallback",
                        );
                    }
                }

                let Some(image) = image else {
                    if !shaders[index] { eprintln!("UI icon {requested}: not found"); }
                    continue;
                };
                images[index] = image::RgbaImage::from_raw(image.width, image.height, image.rgba.into_vec());
                if images[index].is_none() {
                    eprintln!("UI icon {requested}: unexpected pixel format");
                }
            }
        }
        Err(error) => eprintln!("UI icon asset search: {error}"),
    }
    let (texture, uvs) = assemble_native_icon_atlas(images, max_texture_size);
    (texture, uvs, shaders)
}

#[cfg(test)]
mod native_icon_atlas_tests {
    use super::*;

    #[test]
    fn authored_shader_ignores_colliding_image_and_marks_full_uvs() {
        let dir = std::env::temp_dir().join(format!("djk_ui_shader_{}", std::process::id()));
        let image_dir = dir.join("gfx/2d");
        std::fs::create_dir_all(&image_dir).unwrap();
        image::RgbaImage::from_pixel(2, 2, image::Rgba([255, 0, 0, 255]))
            .save(image_dir.join("binocularWindow.png")).unwrap();
        let mut assets = AssetSearchPath::open(&dir).unwrap();
        assert!(try_load_texture_asset_from_search_path(
            &mut assets, "gfx/2d/binocularWindow", true, false, true, "test"
        ).is_some());
        let scripts = jka_assets::shader::parse(
            "gfx/2d/binocularWindow {\n{\nanimMap 5 gfx/2d/first gfx/2d/second\nblendFunc blend\n}\n}\n"
        ).unwrap();
        assert!(ui_icon_has_authored_shader(&scripts, "gfx/2d/binocularWindow"));
        let mut ui = ui::UiSnapshot::default();
        ui.icon_atlas_uvs = vec![([0.1, 0.1], [0.8, 0.8]); ui::ICON_NAMES.len()];
        ui.icon_shader_flags = vec![false; ui::ICON_NAMES.len()];
        let index = ui::ICON_NAMES.iter().position(|name| *name == "gfx/2d/binocularWindow").unwrap();
        ui.icon_shader_flags[index] = ui_icon_has_authored_shader(&scripts, "gfx/2d/binocularWindow");
        assert_eq!(ui.icon_uv(index), ([0.0, 0.0], [1.0, 1.0]));
        assert_eq!(ui_shader_icon_index(ui.icon_texture_source(index)), Some(index));
        assert_eq!(ui.icon_texture_source(0), 5.0);
        drop(assets);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn different_resolution_icons_are_copied_exactly_without_resampling() {
        let sizes = [(32, 16), (512, 256), (93, 71), (64, 64)];
        let mut icons = vec![None; sizes.len() + 1];
        for (i, (w, h)) in sizes.iter().copied().enumerate() {
            icons[i] = Some(image::RgbaImage::from_fn(w, h, |x, y| {
                image::Rgba([i as u8 * 13 + (x % 37) as u8,
                             (y % 251) as u8, (x % 253) as u8, 255])
            }));
        }
        let (atlas, uvs) = assemble_native_icon_atlas(icons.clone(), 2048);
        assert_eq!(uvs.len(), icons.len());
        assert_eq!(atlas.mip_level_count, 1);
        assert!(atlas.width <= 2048 && atlas.height <= 2048);
        for (i, icon) in icons.iter().enumerate() {
            let Some(im) = icon.as_ref() else { continue; };
            let (uv0, uv1) = uvs[i];
            let (x, y) = ((uv0[0] * atlas.width as f32).round() as u32,
                          (uv0[1] * atlas.height as f32).round() as u32);
            assert_eq!(((uv1[0] - uv0[0]) * atlas.width as f32).round() as u32, im.width());
            assert_eq!(((uv1[1] - uv0[1]) * atlas.height as f32).round() as u32, im.height());
            for yy in 0..im.height() {
                for xx in 0..im.width() {
                    let o = (((y + yy) * atlas.width + x + xx) * 4) as usize;
                    assert_eq!(&atlas.rgba[o..o + 4], &im.get_pixel(xx, yy).0[..]);
                }
            }
            // The extruded border is an exact copy of the first texel.
            let gutter = (((y - 1) * atlas.width + x - 1) * 4) as usize;
            assert_eq!(&atlas.rgba[gutter..gutter + 4], &im.get_pixel(0, 0).0[..]);
        }
        assert_eq!(uvs[icons.len() - 1].0, uvs[icons.len() - 1].1);
    }

    #[test]
    fn scales_only_when_hardware_constraints_prevent_native_packing() {
        let images = vec![Some(image::RgbaImage::new(256, 128))];
        let (atlas, uvs) = assemble_native_icon_atlas(images, 128);
        let size = ((uvs[0].1[0] - uvs[0].0[0]) * atlas.width as f32).round() as u32;
        assert!(size < 256);
        assert!(atlas.width <= 128 && atlas.height <= 128);
    }
}

/// Atlas capacity in rows, with the 32-image Rhai budget unchanged.
/// Startup/unload placeholder; the asynchronous native-size packer replaces
/// this with an exactly fitted atlas (with per-image UVs) on first use.
pub(in crate::renderer) fn blank_ui_extension_atlas() -> TextureData {
    TextureData {
        label: "JKA UI extension image atlas (not loaded)".into(),
        source: None, width: 4, height: 4,
        rgba: vec![0u8; 4 * 4 * 4].into(),
        rgba16f: None, mip_level_count: 1, clamp: true, srgb: true,
    }
}

/// Pure CPU image decode. Original pixel width, height and RGBA samples survive
/// into the native-size atlas; only genuine GPU constraints may resize them.
fn decode_ui_extension_images(
    assets: &mut AssetSearchPath,
    library: Option<&std::collections::BTreeMap<String, jka_assets::shader::Shader>>,
    names: &[String],
    overrides: &[String],
) -> (Vec<Option<image::RgbaImage>>, Vec<bool>, Vec<Option<[u32; 2]>>) {
    // A `{name}.slang` override replaces any authored stages and samples the
    // image of the same name from the atlas.
    let flags: Vec<bool> = names.iter().map(|name| !overrides.contains(name)
        && library.is_some_and(|library| ui_icon_has_authored_shader(library, name))).collect();
    let decoded: Vec<_> = names.iter().zip(flags.iter()).map(|(name, &authored)| {
        if authored { return (None, None); } // Authored FX stages use their own textures.
        let Some(image) = try_load_texture_asset_from_search_path(
            assets, name, true, false, true, "extension HUD image",
        ) else {
            if overrides.contains(name) {
                // A procedural override needs a cell for its 0..1 UVs.
                return (Some(image::RgbaImage::from_pixel(1, 1, image::Rgba([255; 4]))), Some([1, 1]));
            }
            eprintln!("Extension HUD image {name}: not found");
            return (None, None);
        };
        let dimensions = [image.width, image.height];
        let source = image::RgbaImage::from_raw(image.width, image.height, image.rgba.into_vec());
        if source.is_none() { eprintln!("Extension HUD image {name}: unexpected pixel format"); }
        (source, Some(dimensions))
    }).collect();
    let (images, dimensions) = decoded.into_iter().unzip();
    (images, flags, dimensions)
}

/// Cached 48x48 RGBA cells, including misses. The map is only accessed by
/// the avatar worker; it is pruned to the active request on each build.
pub(in crate::renderer) type UiAvatarIconCache = HashMap<String, Option<Vec<u8>>>;

pub(in crate::renderer) struct UiAvatarBuild {
    pub keys: Vec<String>,
    pub data: TextureData,
    pub atlas: ui::AvatarAtlas,
}

/// Parse the same VFS-aware icon request used by the team-overlay portrait.
/// Keep the originating team in the key: two players with the same requested
/// `model/blue` may legitimately need different icon files on RED and BLUE.
fn parse_team_avatar_icon_key(key: &str) -> Option<(&str, &str, i32, i32, bool)> {
    let spec = key.strip_prefix("@team-model-icon\t")?;
    let mut fields = spec.split('\t');
    let (model, skin, team, gametype, jedi) =
        (fields.next()?, fields.next()?, fields.next()?, fields.next()?, fields.next()?);
    if fields.next().is_some()
        || model.is_empty() || model.contains(&['/', '\\', ':'][..]) || model.contains("..")
        || skin.is_empty() || skin.contains(&['/', '\\', ':'][..]) || skin.contains("..")
    {
        return None;
    }
    let jedi = match jedi { "0" => false, "1" => true, _ => return None };
    Some((model, skin, team.parse().ok()?, gametype.parse().ok()?, jedi))
}

/// Resolve the same BG_ValidateSkinForTeam policy as the 3D player and the
/// @team-model-icon team-overlay path, but on the existing avatar worker.
/// Only the resolved skin (or its composite head) can contribute portrait art.
fn ui_avatar_icon_qpaths<F>(key: &str, mut file_exists: F) -> Vec<String>
where
    F: FnMut(&str) -> bool,
{
    if key.starts_with("@team-model-icon\t") {
        let Some((model, raw_skin, team, gametype, jedi)) =
            parse_team_avatar_icon_key(key) else { return Vec::new(); };
        let mut skin = raw_skin.to_owned();
        if gametype >= crate::cgame_shared::GT_TEAM
            && gametype != crate::cgame_shared::GT_SIEGE && !jedi
        {
            let _ = crate::cgame_shared::validate_skin_for_team(
                model, &mut skin, team, &mut file_exists,
            );
        }
        let mut paths = vec![format!("models/players/{model}/icon_{skin}")];
        if let Some((head, _)) = skin.split_once('|') {
            paths.push(format!("models/players/{model}/icon_{head}"));
        }
        paths
    } else {
        let (model, skin) = key.split_once('/').unwrap_or((key, "default"));
        vec![format!("models/players/{model}/icon_{skin}")]
    }
}

/// Convert avatar requests into only the icon candidates this HUD may use.
/// Team-mode requests remain distinct until the worker validates their skins;
/// ordinary `model/skin` keys retain their existing default fallback.
fn add_ui_avatar_candidates(keys: &mut BTreeSet<String>, key: &str) {
    let key = key.trim().to_ascii_lowercase();
    if key.starts_with("@team-model-icon\t") {
        if parse_team_avatar_icon_key(&key).is_some() {
            keys.insert(key);
        }
        return;
    }
    let (model, skin) = key.split_once('/').unwrap_or((key.as_str(), "default"));
    if model.is_empty() || model.contains("..") || model.contains('\\') || model.contains(':') {
        return;
    }
    let skin = skin.split('|').next().unwrap_or("default");
    if skin.is_empty() || skin.contains('/') || skin.contains("..") || skin.contains('\\') {
        return;
    }
    keys.insert(format!("{model}/{skin}"));
    keys.insert(format!("{model}/default"));
}

/// Requested icons from the latest UI snapshot. Model changes are visible
/// through these fields even if score/ping values do not change. There is no
/// asset enumeration and no per-model work for players not on this HUD.
fn wanted_ui_avatar_icons(state: &ui::UiSnapshot) -> Vec<String> {
    let mut keys = BTreeSet::new();
    if let Some(board) = state.scoreboard.as_ref().filter(|board|
        board.chrome.avatars && !board.chrome.stats_open
    ) {
        for entry in &board.entries {
            add_ui_avatar_candidates(&mut keys, &entry.model);
            add_ui_avatar_candidates(&mut keys, &entry.model_fallback);
        }
    }
    if let Some(broadcast) = state.spectator_broadcast.as_ref() {
        for player in &broadcast.players {
            add_ui_avatar_candidates(&mut keys, &player.model);
            add_ui_avatar_candidates(&mut keys, &player.model_fallback);
        }
    }
    if let Some(downloads) = state.settings_page.as_ref().and_then(|page| page.downloads.as_ref()) {
        keys.extend(downloads.tiles.iter().map(|tile| tile.icon.clone()));
    }
    // Defensive limit against untrusted model strings, not an eagerly
    // preallocated atlas. Real multiplayer sessions are far below this.
    keys.into_iter().take(1024).collect()
}

/// On-demand scoreboard/spectator player-icon atlas, with a CPU cell cache
/// across model changes. Only `wanted` qpaths are read; no `assets.names()`
/// walk, no scan of all installed models, and no synchronous disk work.
pub(in crate::renderer) fn load_ui_avatar_atlas(
    base: &Path,
    game: Option<&Path>,
    jk2: Option<u8>,
    wanted: &[String],
    cache: &mut UiAvatarIconCache,
) -> (TextureData, ui::AvatarAtlas) {
    // The repository's menu icons are 64 pixels.
    const CELL: u32 = 64;
    const MAX_COLUMNS: u32 = 8;
    cache.retain(|key, _| wanted.binary_search(key).is_ok());
    // A texture for two players is two cells, not 128 columns by 8192px.
    let columns = (wanted.len() as u32).clamp(1, MAX_COLUMNS);
    let rows = (wanted.len() as u32).div_ceil(columns).max(1);
    let (width, height) = (columns * CELL, rows * CELL);
    let mut rgba = vec![0u8; (width * height * 4) as usize];
    let mut atlas = ui::AvatarAtlas { columns, rows, cells: Default::default() };
    let mut assets: Option<AssetSearchPath> = None;
    for key in wanted {
        // Download-menu icons come from memory, not the search path.
        if let Some(model) = key.strip_prefix("@repo\t").filter(|_| !cache.contains_key(key)) {
            let cell = jka_assets::downloaded::repository_icon(model)
                .and_then(|bytes| image::load_from_memory(&bytes).ok())
                .map(|image| image::imageops::resize(&image.to_rgba8(), CELL, CELL,
                    image::imageops::FilterType::Triangle).into_raw());
            cache.insert(key.clone(), cell);
        }
        if !cache.contains_key(key) {
            if assets.is_none() {
                assets = AssetSearchPath::open_game_as(base, game, jk2).ok();
            }
            let cell = assets.as_mut().and_then(|assets| {
                // VFS checks happen only for a new requested portrait key,
                // never for every frame or even on a cached atlas rebuild.
                let paths = ui_avatar_icon_qpaths(key, |path| assets.contains_qpath(path));
                let image = paths.iter().find_map(|qpath| try_load_texture_asset_from_search_path(
                    assets, qpath, true, false, true, "avatar",
                ))?;
                let source = image::RgbaImage::from_raw(image.width, image.height, image.rgba.into_vec())?;
                let cell = if source.width() == CELL && source.height() == CELL {
                    source
                } else {
                    image::imageops::resize(&source, CELL, CELL, image::imageops::FilterType::Triangle)
                };
                Some(cell.into_raw())
            });
            cache.insert(key.clone(), cell);
        }
        let Some(Some(cell)) = cache.get(key) else { continue };
        let index = atlas.cells.len() as u32;
        let (col, row) = (index % columns, index / columns);
        let row_bytes = (CELL * 4) as usize;
        for y in 0..CELL {
            let src = y as usize * row_bytes;
            let dst = ((((row * CELL + y) * width) + col * CELL) * 4) as usize;
            rgba[dst..dst + row_bytes].copy_from_slice(&cell[src..src + row_bytes]);
        }
        atlas.cells.insert(key.clone(), index);
    }
    let data = TextureData {
        label: "JKA UI avatar atlas".into(),
        source: None,
        width,
        height,
        rgba: rgba.into(),
        rgba16f: None,
        mip_level_count: 1,
        clamp: true,
        srgb: true,
    };
    (data, atlas)
}

#[cfg(test)]
mod on_demand_avatar_tests {
    use super::*;

    #[test]
    fn requests_skin_head_and_default_without_enumerating_installed_models() {
        let mut keys = BTreeSet::new();
        add_ui_avatar_candidates(&mut keys, "Jan/BLUE");
        add_ui_avatar_candidates(&mut keys, "Custom/red|torso|legs");
        add_ui_avatar_candidates(&mut keys, "../invalid");
        add_ui_avatar_candidates(&mut keys, "");
        assert_eq!(keys.iter().map(String::as_str).collect::<Vec<_>>(), vec![
            "custom/default", "custom/red", "jan/blue", "jan/default",
        ]);
    }

    #[test]
    fn team_avatar_resolves_the_rendered_team_skin_not_the_raw_configstring() {
        // The user's JK2 configstring requests night elf/blue, while the
        // actual player belongs to RED. BG_ValidateSkinForTeam forces red.
        let red = "@team-model-icon\tnight elf\tblue\t1\t8\t0";
        let blue = "@team-model-icon\tnight elf\tblue\t2\t8\t0";
        assert_eq!(ui_avatar_icon_qpaths(red, |_| false), vec![
            "models/players/night elf/icon_red",
        ]);
        assert_eq!(ui_avatar_icon_qpaths(blue, |_| false), vec![
            "models/players/night elf/icon_blue",
        ]);
        // Missing-model fallback must also use RED; never load Kyle/blue.
        assert_eq!(ui_avatar_icon_qpaths(
            "@team-model-icon\tkyle\tblue\t1\t8\t0", |_| false,
        ), vec!["models/players/kyle/icon_red"]);
        let custom = "@team-model-icon\tjan\tcustom\t1\t8\t0";
        assert_eq!(ui_avatar_icon_qpaths(custom, |path| path ==
            "models/players/jan/model_custom_red.skin"), vec![
            "models/players/jan/icon_custom_red",
        ]);
        let mut keys = BTreeSet::new();
        add_ui_avatar_candidates(&mut keys, red);
        add_ui_avatar_candidates(&mut keys, blue);
        assert_eq!(keys.len(), 2, "opposing teams may not alias one raw skin key");
        let mut atlas = ui::AvatarAtlas::default();
        atlas.cells.insert("night elf/blue".to_owned(), 0);
        assert_eq!(atlas.cell(red), None, "do not recover an opposite-team icon");
        assert_eq!(ui_avatar_icon_qpaths(
            "@team-model-icon\tnight elf\tblue\t1\t7\t0", |_| false,
        ), vec!["models/players/night elf/icon_blue"], "siege is exempt");
        assert!(ui_avatar_icon_qpaths("@team-model-icon\t../bad\tblue\t1\t8\t0", |_| false).is_empty());
    }

    #[test]
    fn rebuild_uses_cached_cells_and_only_allocates_requested_columns() {
        let mut cache = UiAvatarIconCache::new();
        let bytes = |color| vec![color; 48 * 48 * 4];
        cache.insert("jan/blue".into(), Some(bytes(25)));
        cache.insert("jan/default".into(), Some(bytes(50)));
        cache.insert("kyle/default".into(), Some(bytes(100)));
        cache.insert("unused/default".into(), Some(bytes(200)));
        let wanted = vec!["jan/blue".into(), "kyle/default".into()];
        // All requested icons are cached; no asset search is necessary.
        let (data, atlas) = load_ui_avatar_atlas(
            Path::new("not-used"), None, None, &wanted, &mut cache,
        );
        assert_eq!((data.width, data.height), (96, 48));
        assert_eq!(atlas.cells.len(), 2);
        assert_eq!(atlas.cell("Jan/blue"), Some(0));
        assert_eq!(atlas.cell("kyle/red"), Some(1));
        assert_eq!(data.rgba[0], 25);
        assert_eq!(data.rgba[48 * 4], 100);
        assert_eq!(cache.len(), 2); // discarded unused cached models
    }
}

pub(in crate::renderer) fn load_ui_team_icon_atlas(
    base: &Path,
    game: Option<&Path>,
    keys: &[String],
) -> TextureData {
    let cell = ui::TEAM_ICON_CELL;
    let columns = ui::TEAM_ICON_COLUMNS.max(1);
    let rows = ((keys.len() as u32 + columns - 1) / columns).max(1);
    let (width, height) = (columns * cell, rows * cell);
    let mut rgba = vec![0u8; (width * height * 4) as usize];

    match AssetSearchPath::open_game(base, game) {
        Ok(mut assets) => {
            for (index, key) in keys.iter().enumerate() {
                let mut loaded = None;
                for name in key.split('\n').filter(|name| !name.is_empty()) {
                    let resolved;
                    let qpath = if let Some(spec) = name.strip_prefix("@team-model-icon\t") {
                        let mut fields = spec.splitn(5, '\t');
                        let (
                            Some(model),
                            Some(skin),
                            Some(team),
                            Some(gametype),
                            Some(jedi_v_merc),
                        ) = (
                            fields.next(),
                            fields.next(),
                            fields.next(),
                            fields.next(),
                            fields.next(),
                        )
                        else {
                            continue;
                        };
                        let (Ok(team), Ok(gametype)) =
                            (team.parse::<i32>(), gametype.parse::<i32>())
                        else {
                            continue;
                        };
                        let mut final_skin = skin.to_owned();
                        if gametype >= crate::cgame_shared::GT_TEAM
                            && gametype != crate::cgame_shared::GT_SIEGE
                            && jedi_v_merc != "1"
                        {
                            let _ = crate::cgame_shared::validate_skin_for_team(
                                model,
                                &mut final_skin,
                                team,
                                |candidate| assets.contains_qpath(candidate),
                            );
                        }
                        // TaystJK CG_LoadClientInfo registers the exact skin icon
                        // first. Only a composite (head|torso|legs) skin gets a
                        // second chance with the head icon. Do not invent a
                        // placeholder for CG_DrawEnemyInfo when neither exists.
                        let full_icon = format!("models/players/{model}/icon_{final_skin}");
                        if let Some(image) = try_load_texture_asset_from_search_path(
                            &mut assets,
                            &full_icon,
                            true,
                            false,
                            true,
                            "team overlay icon",
                        ) {
                            loaded = Some(image);
                            break;
                        }
                        if let Some((head, _)) = final_skin.split_once('|') {
                            resolved = format!("models/players/{model}/icon_{head}");
                            resolved.as_str()
                        } else {
                            continue;
                        }
                    } else {
                        name
                    };
                    if let Some(image) = try_load_texture_asset_from_search_path(
                        &mut assets,
                        qpath,
                        true,
                        false,
                        true,
                        "team overlay icon",
                    ) {
                        loaded = Some(image);
                        break;
                    }
                }
                let Some(image) = loaded else { continue };
                let (source_w, source_h) = (image.width, image.height);
                let Some(source) = image::RgbaImage::from_raw(source_w, source_h, image.rgba.into_vec())
                else {
                    continue;
                };
                let cell_image = if source_w == cell && source_h == cell {
                    source
                } else {
                    image::imageops::resize(
                        &source,
                        cell,
                        cell,
                        image::imageops::FilterType::Triangle,
                    )
                };
                let col = index as u32 % columns;
                let row = index as u32 / columns;
                let pixels = cell_image.as_raw();
                let row_bytes = (cell * 4) as usize;
                for y in 0..cell {
                    let src = y as usize * row_bytes;
                    let dst = ((((row * cell + y) * width) + col * cell) * 4) as usize;
                    rgba[dst..dst + row_bytes].copy_from_slice(&pixels[src..src + row_bytes]);
                }
            }
        }
        Err(error) => eprintln!("UI team overlay asset search: {error}"),
    }
    TextureData {
        label: "JKA UI team overlay atlas".into(),
        source: None,
        width,
        height,
        rgba: (rgba).into(),
        rgba16f: None,
        mip_level_count: 1,
        clamp: true,
        srgb: true,
    }
}

pub(in crate::renderer) fn load_ui_font_texture(base: &Path, game: Option<&Path>) -> TextureData {
    match AssetSearchPath::open_game(base, game) {
        Ok(mut assets) => {
            // Jedi Academy's native fixed charset. It is a 16x16 logical grid,
            // but OpenJK samples only the left half of each horizontal slot
            // (8x16 glyphs on a 16x16 pitch); ui::glyph_quad mirrors that layout.
            if let Some(data) = try_load_ui_font_asset(&mut assets, "gfx/2d/charsgrid_med") {
                return data;
            }
        }
        Err(error) => eprintln!("UI font asset search: {error}"),
    }

    let (width, height, rgba) = ui::fallback_font_rgba();
    rverbose!(1, "UI font: using built-in fallback charset");
    TextureData {
        label: "JKA UI fallback charset".into(),
        source: None,
        width,
        height,
        rgba: (rgba).into(),
        rgba16f: None,
        mip_level_count: 1,
        clamp: true,
        srgb: false,
    }
}

pub(in crate::renderer) fn loading_levelshot_stem(map_name: &str) -> Option<String> {
    let trimmed = map_name.trim();
    if trimmed.is_empty() {
        return None;
    }
    // Keep map subdirectories intact (e.g. mp/ffa3 -> levelshots/mp/ffa3).
    // Only remove the map-source extension; Path::file_stem would incorrectly
    // collapse mp/ffa3.bsp to just ffa3.
    let lower = trimmed.to_ascii_lowercase();
    let qpath = if lower.ends_with(".bsp") || lower.ends_with(".map") {
        &trimmed[..trimmed.len().saturating_sub(4)]
    } else {
        trimmed
    };
    Some(qpath.replace('\\', "/"))
}

pub(in crate::renderer) fn load_ui_loading_texture(
    base: &Path,
    game: Option<&Path>,
    levelshot_map_name: Option<&str>,
    prefer_wide: bool,
) -> (TextureData, Option<[u32; 2]>) {
    if let Some(map_name) = levelshot_map_name {
        // Use the renderer's normal VFS/image resolver. Passing an extensionless
        // qpath intentionally gives levelshots the same format fallback rules as
        // every other generic texture load instead of maintaining a private list.
        let path = format!("levelshots/{map_name}");
        let wide = format!("levelshots_16_9/{map_name}");
        let data = (if prefer_wide {
            try_load_texture_asset(base, game, &wide, true, false, true, "UI widescreen levelshot")
        } else {None}).or_else(||try_load_texture_asset(base, game, &path, true, false, true, "UI levelshot"));
        if let Some(data) = data {
            let size = [data.width, data.height];
            return (data, Some(size));
        }
        eprintln!(
            "UI levelshot: no image resolved for {path}; falling back to menu/art/unknownmap_mp"
        );
        return load_ui_unknown_map_texture(base, game, prefer_wide);
    }

    let splash = (if prefer_wide {
        try_load_texture_asset(base, game, "menu/splash_16_9", true, false, true, "UI widescreen splash")
    } else { None }).or_else(||try_load_texture_asset(base, game, "menu/splash", true, false, true, "UI splash"));
    if let Some(data) = splash {
        let size = [data.width, data.height];
        return (data, Some(size));
    }

    (
        TextureData {
            label: "JKA missing splash".into(),
            source: None,
            width: 1,
            height: 1,
            rgba: (vec![0, 0, 0, 255]).into(),
            rgba16f: None,
            mip_level_count: 1,
            clamp: true,
            srgb: true,
        },
        None,
    )
}

pub(in crate::renderer) fn load_ui_unknown_map_texture(
    base: &Path,
    game: Option<&Path>,
    prefer_wide: bool,
) -> (TextureData, Option<[u32; 2]>) {
    // Prefer the author-provided widescreen variant, as TaystJK does.
    if prefer_wide {
        if let Some(data) = try_load_texture_asset(base,game,"menu/art/unknownmap_mp_16_9",
            true,false,true,"UI widescreen unknown map") {
            let size=[data.width,data.height];
            return (data,Some(size));
        }
    }
    if let Some(data) = try_load_texture_asset(
        base,
        game,
        "menu/art/unknownmap_mp",
        true,
        false,
        true,
        "UI unknown map",
    ) {
        let size = [data.width, data.height];
        return (data, Some(size));
    }

    // Last-resort compatibility for incomplete/custom data installs.
    if let Some(data) = try_load_texture_asset(
        base,
        game,
        "menu/splash",
        true,
        false,
        true,
        "UI splash fallback",
    ) {
        let size = [data.width, data.height];
        return (data, Some(size));
    }

    (
        TextureData {
            label: "JKA missing unknown-map fallback".into(),
            source: None,
            width: 1,
            height: 1,
            rgba: (vec![0, 0, 0, 255]).into(),
            rgba16f: None,
            mip_level_count: 1,
            clamp: true,
            srgb: true,
        },
        None,
    )
}

pub(in crate::renderer) fn empty_ui_font_texture(label: &str) -> TextureData {
    TextureData {
        label: label.into(),
        source: None,
        width: 1,
        height: 1,
        rgba: (vec![255, 255, 255, 0]).into(),
        rgba16f: None,
        mip_level_count: 1,
        clamp: true,
        srgb: false,
    }
}

pub(in crate::renderer) fn load_ui_proportional_font(
    base: &Path,
    game: Option<&Path>,
    name: &str,
) -> (TextureData, Option<ui::ProportionalFont>) {
    let mut assets = match AssetSearchPath::open_game(base, game) {
        Ok(assets) => assets,
        Err(error) => {
            eprintln!("UI proportional font asset search: {error}");
            return (empty_ui_font_texture("JKA missing proportional font"), None);
        }
    };

    let texture_path = format!("fonts/{name}");
    let texture = try_load_ui_font_asset(&mut assets, &texture_path)
        .unwrap_or_else(|| empty_ui_font_texture("JKA missing proportional font"));

    let metrics_path = format!("fonts/{name}.fontdat");
    let metrics = match assets.read(&metrics_path, 64 * 1024) {
        Ok(Some(asset)) => match ui::parse_fontdat(&asset.bytes) {
            Ok(font) => {
                if crate::logging::renderer_verbose_enabled(3) {
                    crate::logging::write_line_with_path(
                        crate::logging::Level::Info,
                        format_args!(
                            "UI proportional font: {} point / {} px, {} from {}",
                            font.point_size,
                            font.height,
                            metrics_path,
                            asset.source.display()
                        ),
                        asset.source.clone(),
                    );
                }
                Some(font)
            }
            Err(error) => {
                eprintln!("UI proportional font {metrics_path}: {error}");
                None
            }
        },
        Ok(None) => {
            eprintln!("UI proportional font: {metrics_path} not found");
            None
        }
        Err(error) => {
            eprintln!("UI proportional font {metrics_path}: {error}");
            None
        }
    };

    (texture, metrics)
}

/// Clean UI font for the menus, scoreboard and kill feed: the Noto Sans that
/// dinurdo-assets.pk4 ships. Without that pack: Segoe UI Semibold, Segoe UI or
/// Arial from the system. `None` keeps those surfaces on the JKA font.
pub(in crate::renderer) fn load_ui_clean_font(
    base: &Path,
    game: Option<&Path>,
) -> (TextureData, Option<ui::ProportionalFont>) {
    const MAX_FONT_BYTES: usize = 64 * 1024 * 1024;
    let mut assets = AssetSearchPath::open_game(base, game).ok();
    let packaged = ["fonts/NotoSans-Regular.ttf"].into_iter().filter_map(|path| {
        let bytes = assets.as_mut()?.read(path, MAX_FONT_BYTES).ok().flatten()?.bytes;
        Some((path.to_owned(), bytes))
    });
    let system = ui::system_font_dirs().into_iter().flat_map(|dir| {
        ["seguisb.ttf", "segoeui.ttf", "arial.ttf"].map(|name| dir.join(name))
    });
    let candidates = packaged.collect::<Vec<_>>().into_iter().chain(
        system.filter_map(|path| Some((path.display().to_string(), std::fs::read(&path).ok()?))),
    );
    for (label, bytes) in candidates {
        match ui::rasterize_ttf_font(&bytes) {
            Ok(font) => {
                let texture = TextureData {
                    label: format!("UI clean font {label}"),
                    source: None,
                    width: font.width,
                    height: font.height,
                    rgba: font.rgba.into(),
                    rgba16f: None,
                    mip_level_count: font.mip_level_count,
                    clamp: true,
                    srgb: false,
                };
                return (texture, Some(font.font));
            }
            Err(error) => eprintln!("UI clean font {label}: {error}"),
        }
    }
    (empty_ui_font_texture("JKA missing clean UI font"), None)
}

/// Studio overlay font for `choice`: `ui::STUDIO_FONT_CLASSIC` is JKA's
/// ergoec; a path is a font file on disk or in the game filesystem; empty
/// picks a packaged `fonts/studio_overlay.ttf`, else a system UI font. Any
/// failure falls back down that chain to ergoec.
pub(in crate::renderer) fn load_studio_overlay_font(
    base: &Path,
    game: Option<&Path>,
    choice: &str,
) -> (TextureData, Option<ui::ProportionalFont>) {
    const MAX_FONT_BYTES: usize = 64 * 1024 * 1024;
    if choice == ui::STUDIO_FONT_CLASSIC {
        return load_ui_proportional_font(base, game, "ergoec");
    }
    let mut assets = AssetSearchPath::open_game(base, game).ok();
    let mut read_game = |path: &str| {
        assets.as_mut()?.read(path, MAX_FONT_BYTES).ok().flatten().map(|a| a.bytes)
    };
    // (label, read from the game filesystem rather than disk)
    let mut sources: Vec<(String, bool)> = Vec::new();
    if !choice.is_empty() {
        sources.push((choice.to_owned(), !Path::new(choice).is_absolute()));
    }
    sources.extend(ui::STUDIO_PACKAGED_FONTS.iter().map(|p| ((*p).to_owned(), true)));
    sources.extend(ui::studio_default_system_fonts().into_iter().map(|p| (p.display().to_string(), false)));
    for (label, in_game) in sources {
        let bytes = if in_game { read_game(&label) } else { std::fs::read(&label).ok() };
        let Some(bytes) = bytes else { continue };
        match ui::rasterize_ttf_font(&bytes) {
            Ok(font) => {
                let texture = TextureData {
                    label: format!("Studio overlay font {label}"),
                    source: None,
                    width: font.width,
                    height: font.height,
                    rgba: font.rgba.into(),
                    rgba16f: None,
                    mip_level_count: font.mip_level_count,
                    clamp: true,
                    srgb: false,
                };
                return (texture, Some(font.font));
            }
            Err(error) => eprintln!("Studio overlay font {label}: {error}"),
        }
    }
    load_ui_proportional_font(base, game, "ergoec")
}

/// A single authored shader stage inserted at its original painter-order
/// position inside the native UI stream. No extra render pass is required.
#[derive(Clone)]
pub(in crate::renderer) struct UiIconShaderBatch {
    pub(in crate::renderer) layer: u8, // 0 dynamic, 1 transient, 2 retained
    pub(in crate::renderer) original_start: u32,
    pub(in crate::renderer) original_end: u32,
    pub(in crate::renderer) stage: ScreenFxBatch,
    /// Script-owned shader key and dynamic uniform byte offset, or stock FX.
    pub(in crate::renderer) user: Option<(String, u32)>,
}

#[derive(Clone)]
pub(in crate::renderer) struct ScreenFxBatch {
    pub(in crate::renderer) range: std::ops::Range<u32>,
    pub(in crate::renderer) blend: FxBlend,
    pub(in crate::renderer) texture_key: Option<String>,
}

#[cfg(test)]
mod streamed_ui_shader_span_tests {
    use super::*;

    #[test]
    fn stream_uses_filtered_vertex_offsets_not_local_offsets() {
        let plain = UiVertex { position: [0.0; 2], uv: [0.0; 2],
            color: [255; 4], textured: 1.0 };
        let authored = UiVertex { textured: ui::EXT_IMAGE_SHADER_SOURCE_BASE, ..plain };
        // The stream may omit redacted quads preceding a shader-backed HUD
        // image. Its offsets must refer to the newly built stream buffer.
        let local = [vec![plain; 3], vec![authored; 6]].concat();
        let filtered = [vec![authored; 6], vec![plain; 3]].concat();
        let local_spans = Renderer::collect_ui_shader_segments(&[&local]);
        let stream_spans = Renderer::collect_ui_shader_segments(&[&filtered]);
        assert_eq!(local_spans.len(), 1);
        assert_eq!(stream_spans.len(), 1);
        assert_eq!((local_spans[0].0, local_spans[0].1, local_spans[0].3.len()), (0, 3, 6));
        assert_eq!((stream_spans[0].0, stream_spans[0].1, stream_spans[0].3.len()), (0, 0, 6));
    }

    #[test]
    fn enemy_icon_is_a_tagged_transient_span_not_a_foreground_layer() {
        let plain = UiVertex { position: [0.0; 2], uv: [0.0; 2],
            color: [255; 4], textured: 1.0 };
        let enemy = UiVertex { textured: ui::ENEMY_INFO_SHADER_SOURCE, ..plain };
        let dynamic = vec![plain; 6];
        let transient = [vec![plain; 3], vec![enemy; 6], vec![plain; 3]].concat();
        let retained = vec![plain; 6];
        let spans = Renderer::collect_ui_shader_segments(&[&dynamic, &transient, &retained]);
        assert_eq!(spans.len(), 1);
        assert_eq!((spans[0].0, spans[0].1, spans[0].2, spans[0].3.len()),
            (1, 3, ENEMY_INFO_SHADER_INDEX, 6));
        let stream = [dynamic, transient, retained].concat();
        let spans = Renderer::collect_ui_shader_segments(&[&stream]);
        assert_eq!((spans[0].0, spans[0].1, spans[0].2, spans[0].3.len()),
            (0, 9, ENEMY_INFO_SHADER_INDEX, 6));
    }

    #[test]
    fn local_shader_stages_retain_separate_painter_layers() {
        let authored = UiVertex { position: [0.0; 2], uv: [0.0; 2],
            color: [255; 4], textured: ui::EXT_IMAGE_SHADER_SOURCE_BASE };
        let dynamic = vec![authored; 3];
        let transient = vec![authored; 6];
        let segments = Renderer::collect_ui_shader_segments(&[&dynamic, &transient]);
        assert_eq!(segments.iter().map(|(layer, offset, _, quad)|
            (*layer, *offset, quad.len())).collect::<Vec<_>>(),
            vec![(0, 0, 3), (1, 0, 6)]);
    }
}

#[cfg(test)]
mod extension_image_atlas_tests {
    use super::*;

    #[test]
    fn extension_art_keeps_original_dimensions_and_uses_individual_uvs() {
        let tall = image::RgbaImage::new(35, 512);
        let wide = image::RgbaImage::new(384, 17);
        let (atlas, uvs) = assemble_native_icon_atlas(vec![Some(tall), Some(wide)], 8192);
        assert!(atlas.width >= 384 && atlas.height >= 512);
        let a = uvs[0];
        let b = uvs[1];
        let aw = (a.1[0] - a.0[0]) * atlas.width as f32;
        let ah = (a.1[1] - a.0[1]) * atlas.height as f32;
        let bw = (b.1[0] - b.0[0]) * atlas.width as f32;
        let bh = (b.1[1] - b.0[1]) * atlas.height as f32;
        assert!((aw - 35.0).abs() < 0.01 && (ah - 512.0).abs() < 0.01);
        assert!((bw - 384.0).abs() < 0.01 && (bh - 17.0).abs() < 0.01);
    }

    #[test]
    fn blank_extension_atlas_does_not_preallocate_fixed_256_cells() {
        let atlas = blank_ui_extension_atlas();
        assert_eq!((atlas.width, atlas.height), (4, 4));
        assert!(atlas.rgba.iter().all(|&b| b == 0));
    }
}

#[cfg(test)]
mod jk2_hud_asset_identity_tests {
    use super::*;

    #[test]
    fn extension_image_worker_records_which_games_assets_it_can_read() {
        let base = PathBuf::from("test-game-root/base");
        let jka = UiExtImageLoader::start(base.clone(), None, None);
        let jk2_102 = UiExtImageLoader::start(base.clone(), None, Some(2));
        let jk2_104 = UiExtImageLoader::start(base, None, Some(4));
        assert_ne!(jka.jk2_version, jk2_102.jk2_version);
        assert_ne!(jk2_102.jk2_version, jk2_104.jk2_version);
    }
}
