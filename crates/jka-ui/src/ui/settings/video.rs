//! Settings video.
use crate::ui::{
    AoModels,
    ColorLutPreset, CullDebugMode, DlssMode, DlssModel, DofMode, DofQuality,
    DynamicLightsMode, DynamicShadowsMode, EntityAmbientLightingMode, FogMode,
    FootprintMode, FullscreenMode, FxGeometryMode, Ghoul2BatchMode, Ghoul2SkinningMode,
    CrtMask, CrtQuality, CrtReferenceResolution, CrtScope, CrtStyle, PlanarReflectionDebugMode,
    GlowMode, PuddleQuality, PvsMode, RainIntensity, ReflectionQuality, RendererBackend, SaberMarkMode,
    SunVisibilityMode, TextureFilter, VsyncMode,
};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum RemoteBodyCustomization {
    Off = 0,
    #[default]
    AllExceptHeight = 1,
    All = 2,
}

impl RemoteBodyCustomization {
    pub fn from_cvar(value: i32) -> Option<Self> {
        match value {
            0 => Some(Self::Off),
            1 => Some(Self::AllExceptHeight),
            2 => Some(Self::All),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct PlayerBlobShadowSettings {
    pub enemy_ground_markers: bool,
    pub opacity: f32,
    pub contact: bool,
    /// 0 players only; 1 non-vehicle NPCs; 2 all NPCs including vehicles.
    pub npc_mode: u8,
}

/// Stock OpenJK `r_mode` indices from shared/sdl/sdl_window.cpp.
/// Keep these numeric IDs unchanged for compatibility with existing cfgs.
/// Added map-light strength steps (r_promoteShader*, r_emissiveAreaLights):
/// index 0 is off. Logarithmic, so a tiny glow fixture can reach lamp level.
pub const MAP_LIGHT_GAINS: [f32; 6] = [0.0, 1.0, 2.0, 5.0, 10.0, 25.0];
pub const MAP_LIGHT_GAIN_LABELS: [&str; 6] = ["Off", "1×", "2×", "5×", "10×", "25×"];
/// Highest valid strength index.
pub const MAP_LIGHT_GAIN_MAX: u8 = MAP_LIGHT_GAINS.len() as u8 - 1;

pub const OPENJK_R_MODES: [[u32; 2]; 13] = [
    [320, 240], [400, 300], [512, 384], [640, 480], [800, 600],
    [960, 720], [1024, 768], [1152, 864], [1280, 1024],
    [1600, 1200], [2048, 1536], [856, 480], [2400, 600],
];

/// Upper bound of `r_snowSlopeDrift` and `r_sandSlopeDrift`.
pub const SLOPE_DRIFT_MAX: f32 = 2.0;

/// Highest `r_groundFogDensity`.
pub const GROUND_FOG_MAX: f32 = 4.0;

/// The blowing smoke sprites of snow and sand weather.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SmokeDustLook {
    /// `r_dustDensity`, 1 = TaystJK's opacity, 0 none.
    pub density: f32,
}

impl SmokeDustLook {
    pub const DENSITY_MAX: f32 = 4.0;
}

impl Default for SmokeDustLook {
    fn default() -> Self { Self { density: 1.0 } }
}

/// Fluid Ninja Sand level in JKA sand weather (`r_sand*`): the same parts as
/// the `snow_*` settings of `VideoSettings`. Flake batching (`r_snowFlakeBatch`)
/// is shared.
#[derive(Debug, Clone, Copy)]
pub struct SandWeatherSettings {
    /// Exposed ground becomes MI_Sand_Composite (`r_sandGround`).
    pub ground: bool,
    /// `r_sandWeatherLight` 0..1, as `snow_weather_light`.
    pub weather_light: u8,
    /// `r_sandSkyContribution` 0..1, as `snow_sky_contribution`.
    pub sky_contribution: f32,
    /// `r_sandSlopeDrift`, as `snow_slope_drift`.
    pub slope_drift: f32,
    /// Sand colour, linear RGB (`r_sandColor`): the undisturbed ground, the ground
    /// fog, smoke and sand fog.
    pub color: [f32; 3],
    /// `r_sandFog`, as `snow_fog`, in the sand colour.
    pub fog: f32,
    /// Blowing sand particle count multiplier (`r_sandDensity`).
    pub density: f32,
    /// Sand weather light (`r_sandLightStrength` 0..1), as `snow_light_strength`.
    pub light_strength: f32,
    /// `r_sandSunColor`, linear RGB.
    pub sun_color: [f32; 3],
    /// `r_sandSunScale`.
    pub sun_scale: f32,
    /// `r_sandSkyColor`, linear RGB.
    pub sky_color: [f32; 3],
}

impl Default for SandWeatherSettings {
    fn default() -> Self {
        Self {
            ground: true, weather_light: 1, sky_contribution: 1.0, slope_drift: 1.0, color: SAND_COLOR_DEFAULT,
            fog: 1.0, density: 1.0,
            light_strength: 1.0, sun_color: SAND_SUN_COLOR_DEFAULT, sun_scale: 1.0, sky_color: SAND_SKY_COLOR_DEFAULT,
        }
    }
}

/// Drawn look over the finished scene (`r_stylize`).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StylizeLook {
    #[default]
    Off,
    Pixelated,
    UkiyoE,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StylizeSettings {
    /// 0 off, 1 pixelated, 2 ukiyo-e.
    pub look: u8,
    /// Side of a square in pixels at 1080p.
    pub pixel_size: f32,
    pub palette: f32,
    pub dither: f32,
    pub outline: f32,
    pub brush: f32,
    pub paper: f32,
}

impl Default for StylizeSettings {
    fn default() -> Self {
        Self { look: 0, pixel_size: 5.0, palette: 1.0, dither: 0.2, outline: 1.0, brush: 1.0, paper: 1.0 }
    }
}

impl StylizeSettings {
    pub fn look(&self) -> StylizeLook {
        match self.look {
            0 => StylizeLook::Off,
            1 => StylizeLook::Pixelated,
            _ => StylizeLook::UkiyoE,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct VideoSettings {
    pub photo: crate::renderer::PhotoOptions,
    pub view_projection: u8,
    pub view_projection_strength: f32,
    pub stylize: StylizeSettings,
    pub patch_subdivisions: f32,
    pub patch_stitching: bool,
    pub lod_curve_error: f32,
    pub no_curves: bool,
    pub speeds: i32,
    pub fullscreen: FullscreenMode,
    pub renderer_backend: RendererBackend,
    /// 0 Auto, 1 discrete, 2 integrated, 3 CPU/software (if WGPU exposes it).
    pub gpu_adapter: u8,
    pub vsync: VsyncMode,
    /// Maximum number of frames the WGPU presentation surface may keep in flight.
    /// Lower values favor latency; higher values favor throughput.
    pub max_frame_latency: u32,
    /// Render the frame offscreen and submit it before acquiring the swapchain
    /// image, then copy (r_earlySubmit). Session-only.
    pub early_submit: bool,
    /// Render offscreen and copy into the swapchain image (r_presentCopy). Session-only.
    pub present_copy: bool,
    /// r_ext_compress_textures: 0 off, 1 BC1/BC3 like jamp, 2 also lightmaps.
    /// Latched to the next map load.
    pub texture_compression: u8,
    pub msaa_samples: u32,
    /// Desktop uses the monitor desktop mode at startup, not a fixed pixel size.
    /// resolution always holds the resolved dimensions used by the renderer.
    pub resolution_desktop: bool,
    /// -2 desktop, -1 custom dimensions, 0..12 stock OpenJK presets.
    /// This is separate from `resolution` so a custom size equal to a preset
    /// can still round-trip as r_mode -1.
    pub resolution_mode: i32,
    pub resolution: [u32; 2],
    pub window_position: Option<[i32; 2]>,
    pub window_maximized: bool,
    pub texture_filter: TextureFilter,
    /// Classic `r_picmip`: number of highest map-texture mip levels omitted
    /// when the texture is uploaded. TaystJK defaults to 0.
    pub picmip: u32,
    pub detail_textures: bool,
    /// Port of the standard distance-based detail fade: blend the detail contribution
    /// back to its neutral identity as camera distance approaches the configured range.
    pub detail_texture_fade: bool,
    pub detail_texture_fade_distance: f32,
    pub wireframe_mask: u32,
    /// Opt-in BSP material cost heatmap. No work while disabled.
    pub shader_complexity: bool,
    pub skip_ui: bool,
    /// TaystJK cg_draw2D: main gameplay 2D (HUD, scoreboards, overlays).
    /// Engine console, chat input and menus remain usable when disabled.
    pub draw_2d: bool,
    pub draw_screen_tints: bool,
    /// TaystJK cg_drawHud: core health/shield/ammo/force HUD, not movement tools.
    pub draw_hud: bool,
    /// TaystJK cg_tintHud: tint native status-HUD chrome red/blue in team games.
    pub tint_hud: bool,
    /// Bucky MVSDK cg_drawInventory: owned JK2 items at upper right.
    pub jk2_draw_inventory: bool,
    /// Enhanced JK2/JKA CTF flag status: 0 off, 1 carrier, 2 carrier + time.
    pub jk2_enhanced_flag_status: u8,
    /// 0: DinurdoJK panels; 1: Native multiplayer HUD from active JK2/JKA protocol.
    pub hud_style: u8,
    pub pvs_mode: PvsMode,
    pub face_plane_cull: bool,
    pub fps_cap: u32,
    /// Continuous projectile FX sampling rate. `0` preserves legacy JKA's
    /// render-frame-driven behavior; non-zero values are fixed Hz.
    pub fx_fps: u32,
    /// 0 both games, 1 JKA only, 2 JK2 only.
    pub fx_fps_game: u32,
    /// `cg_fxFPSScope`: 0 continuous EFX only, 1 also stock frame-driven FX.
    pub fx_fps_scope: u32,
    /// `fx_physics`: 0 off, 2 authored expensivePhysics (default), 3 force all.
    pub fx_physics: u32,
    /// `fx_lod`: 0 stock, 1 authored cullRange, 2 adaptive screen-size density.
    pub fx_lod: u32,
    /// Stock `fx_countScale` (0..1).
    pub fx_count_scale: f32,
    /// `r_fxLodScale`: multiplies authored EFX cullRange (default 5, like r_lodscale).
    pub fx_lod_scale: f32,
    /// `r_fxSmokeDurationScale`: promoted EFX smoke lifetime multiplier.
    pub fx_smoke_duration_scale: f32,
    /// TaystJK r_markcount: maximum live authored EFX decals (100 default).
    pub mark_count: u32,
    /// `r_lodScale`: Ghoul2 and MD3 projected-size LOD scale (OpenJK default 5).
    pub lod_scale: f32,
    /// View-dependent EFX geometry expansion path. FX simulation itself already
    /// runs on the dedicated `jka-fx` worker; this controls the later sprite/line
    /// tessellation step against the final camera.
    pub fx_geometry: FxGeometryMode,
    /// Opt-in GPU-resident EFX sprite motion; requires r_fxGeometry gpu.
    pub fx_particle_simulation: bool,
    /// A/B diagnostic for GPU-instanced EFX sprites. When enabled, fragments
    /// whose final source alpha is exactly zero are discarded before fog/blend.
    /// This preserves non-zero-alpha edges and is intentionally limited to
    /// source-alpha sprite blend modes.
    pub fx_zero_alpha_discard: bool,
    /// Session-only A/B: force the uploaded BSP world vertex alpha to 1.
    pub debug_world_vertex_alpha_one: bool,
    /// Server-placed MD3 map props (misc_model_* / func_static models). Inline
    /// BSP brush models and geometry compiled into the BSP are unaffected.
    pub draw_map_models: bool,
    /// Draw inline BSP mover instances (func_rotating, doors, lifts).
    pub draw_inline_models: bool,
    /// CPU, CPU workers, or GPU compute transforms for inline BSP movers.
    pub inline_transform_mode: crate::ui::InlineTransformMode,
    /// r_fragmentShaderMode: 0 general, 5 specialized per material (default),
    /// 7 ubershader, 8 specialized with the ubershader until compiled.
    pub fragment_shader_mode: u8,
    /// Archived, device-creation-latched Vulkan binary experiment.
    pub encoded_world_specialization: bool,
    /// Session-only world submission ordering: 0 authored-sort baseline, 1 safe pipeline-first.
    pub world_sort_mode: u8,
    /// r_postSpecialize: full post runs a pipeline built for the enabled effects.
    pub post_specialize: bool,
    /// r_colorClearMode: 0 always clear, 1 skip under authored sky, 2 never clear the main world color.
    pub color_clear_mode: u8,
    /// Render-only heuristic: keep BSP-authored stages whose shader qpath starts with models/.
    pub draw_bsp_model_surfaces: bool,
    /// Session diagnostic. 0 full, 1 opaque+masked only, 2 transparent only (no opaque depth).
    pub world_stage_probe: u8,
    /// Experimental competitive renderer, archived like other quality cvars.
    pub competitive_ab: u32,
    /// Shitter/throughput A/B values; persisted individually, never as a preset ID.
    pub igpu_ab: u8,
    pub igpu_memory_ab: u8,
    pub rgb565: u8,
    pub collision_world: bool,
    pub shitter_precompute: bool,
    /// `r_shitterSort`: Shitter draws map pieces nearest first.
    pub shitter_sort: bool,
    /// `r_fastsky`: 0 normal textured sky, 1 pale sky blue, 2..9 TaystJK palette, 10 red.
    pub fast_sky: u8,
    /// Debug overlays for trigger volumes, clip brushes and slick faces.
    /// Session-only: never written to the config.
    pub draw_triggers: bool,
    pub draw_clip_brushes: bool,
    pub draw_slicks: bool,
    /// `r_drawEntities`: NetRadiant-style colored boxes, classname labels and
    /// target/targetname link lines for every map entity. Session-only.
    pub draw_entities: bool,
    pub draw_fps: u16,
    /// Zero-based page of the complete live-thread CPU list.
    pub perf_thread_page: u32,
    /// `cg_drawTimer`: classic elapsed level timer (M:SS only).
    pub draw_timer: bool,
    /// `developer`: 0 quiet, 1 basic diagnostics, 2 verbose, 3 trace.
    /// `developer_tools` remains the derived compatibility gate used by
    /// inspector/overlay code: it is always `developer_level != 0`.
    pub developer_level: u8,
    pub developer_tools: bool,
    /// Classic renderer-only verbose spew level (`r_verbose`).
    pub renderer_verbose: u8,
    /// Session-only: log queued jobs and in-flight native BSP/RT PSOs.
    pub pipeline_trace: bool,
    pub perf_trace: bool,
    /// r_mergeTest, session-only measuring switch.
    pub merge_test: bool,
    /// Session-only GPU profiler switch; always starts disabled.
    pub gpu_timings: bool,
    pub ghoul2_skinning: Ghoul2SkinningMode,
    pub ghoul2_early_cull: bool,
    pub ghoul2_lod_bias: i32,
    pub ghoul2_batch_draws: Ghoul2BatchMode,
    /// Session-only command-encoding A/B controls; preserve baseline by default.
    pub model_state_cache: bool,
    pub dynamic_batch_draws: bool,
    /// Minimum visible members for CPU world compaction (1 baseline, 2 experimental).
    pub world_compact_min_draws: u32,
    pub model_prepare_threads: u32,
    pub md3_geometry_cache: bool,
    /// A/B GPU-resident instancing for repeated client-only static MD3 props.
    pub static_md3_instances: bool,
    /// Placed static MD3 props stay lit in a resident GPU buffer.
    pub static_md3_buffer: bool,
    /// Live, session-only A/B: 0 original static MD3 scan; 1 conservative BVH broad phase.
    pub static_md3_bvh: bool,
    /// Live, session-only toggle for BSP misc_model_static PVS fallback.
    /// 0 = original R_inPVS static-prop behavior, 1 = cached bounds-center fallback.
    pub static_md3_pvs_fallback: bool,
    /// Live, session-only A/B: 0 ordinary FX raster; 1 stationary map-runner rear-plane culling.
    /// GPU Hi-Z mode 2 is not available until the renderer dispatches queries.
    pub fx_occlusion: u8,
    /// Reserved for future *real* GPU MD3 Hi-Z. Remains zero until integrated.
    pub md3_occlusion: u8,
    /// Print representative per-frame CPU MD3/FX candidate stats once per second.
    pub occlusion_stats: bool,
    /// Resident GPU instances for native vegetation surfaceSprites; false is
    /// the original per-frame CPU generation.
    pub surface_sprites_gpu: bool,
    /// r_surfaceSprites: draw the map's native JKA surfaceSprites at all.
    pub surface_sprites: bool,
    /// Shared-wind sway for automatically promoted world foliage cards.
    pub foliage_wind: bool,
    /// r_lavaPromotion: Fluid Ninja lava replaces authored `surfaceparm lava` sheets.
    pub lava_promotion: bool,
    /// Use authored MD3 variants (always); optionally generate missing LODs in background.
    pub md3_auto_lod: bool,
    /// Developer A/B override for baked models. The shared r_md3AutoLod gate
    /// remains authoritative; this only disables the BSP subset.
    pub bsp_model_lod: bool,
    pub md3_lod_debug: bool,
    pub model_render_bundles: bool,
    pub encoder_finish_threads: u32,
    pub model_index_upload_cache: bool,
    pub ghoul2_batch_key_cache: bool,
    /// `r_ghoul2animsmooth`: jaPRO `CBoneCache::SmoothLow` renderer bone-history
    /// filter factor. Matches jaPRO's own default of 0.3; only active strictly
    /// between 0 and 1 (0 or >=1 disables it).
    pub ghoul2_anim_smooth: f32,
    /// Baked Niagara particle effects on emotes (`cg_emoteEffects`).
    pub emote_effects: bool,
    /// Request a 1 ms Windows multimedia timer period for timeout/sleep waits.
    /// Raw mouse events already wake the event loop independently.
    pub timer_resolution_1ms: bool,
    /// Experimental render-thread late latch. Subframe input is always enabled;
    /// the renderer resamples the newest real view orientation at its last
    /// coherent camera point for the active path.
    pub input_latelatch: bool,
    // Client-side visual physics (Rapier integration target). These never replace
    // authoritative JKA/OpenJK player movement or server entity state.
    pub client_physics: bool,
    pub client_physics_hz: u32,
    pub client_physics_max_substeps: u32,
    pub client_physics_ccd: bool,
    pub client_physics_sleeping: bool,
    pub ragdolls: bool,
    pub ragdoll_max: u32,
    pub ragdoll_lifetime: f32,
    pub ragdoll_self_collision: bool,
    /// 0 classic hard limits, 1 anatomical soft limits with neutral posture tension.
    pub ragdoll_joint_model: u8,
    /// Profile-driven post-Ghoul2 soft-tissue secondary motion.
    /// Bits by reported player sex: 1 female breasts, 2 male breasts,
    /// 4/8 female/male glutes, 16/32 female/male stomach.
    pub jiggle_physics: u8,
    /// Other players: 0 no jiggle, 1 the `who` settings only, 2 those with
    /// strength and firmness.
    pub jiggle_others: u8,
    pub remote_body_customization: RemoteBodyCustomization,
    /// 0 = off; 1 = authored Source jigglebones only; 2 = authored plus native GLM hair* springs;
    /// 3 = authored springs plus native GLM hair* as CPU cloth (falls back to 2 without it).
    pub hair_physics: u8,
    /// cg_hairSelfCollision: cg_hairPhysics 3 hair strands/cards collide with each other.
    pub hair_self_collision: bool,
    /// How far each part moves, 0..2; 1 is natural.
    pub jiggle_breast_amount: f32,
    pub jiggle_glute_amount: f32,
    pub jiggle_stomach_amount: f32,
    /// Added to the softness that body fat and muscle give, -1..1.
    pub jiggle_breast_softness: f32,
    pub jiggle_glute_softness: f32,
    pub jiggle_stomach_softness: f32,
    /// Our additions to KawaiiPhysics; 0 is upstream behaviour.
    pub jiggle_swirl: f32,
    pub jiggle_move_kick: f32,
    /// Body sliders, baked into the player model when it loads. Size and
    /// crease 0 and breast shape 0.5 keep the authored body.
    pub jiggle_breast_size: f32,
    pub jiggle_glute_size: f32,
    pub jiggle_glute_crease: f32,
    pub jiggle_breast_shape: f32,
    pub body_muscle: f32,
    pub body_weight: f32,
    pub body_height: f32,
    /// Belly starts from the authored body at 0.
    pub body_belly: f32,
    pub body_waist: f32,
    pub body_hips: f32,
    pub body_thighs: f32,
    pub body_shoulders: f32,
    pub body_torso: f32,
    pub body_arms: f32,
    pub body_hands: f32,
    pub body_calves: f32,
    pub body_feet: f32,
    pub body_head: f32,
    pub face_shape: [f32; 8],
    pub body_age: f32,
    /// OpenJK cg_dismember: 0 off, 1 limbs only, 2 full.
    pub dismemberment: u8,
    /// cg_dismemberStyle: 0 authored seams (server limbs), 1 dynamic saber cuts.
    pub dismember_style: u8,
    pub dismember_max: u32,
    pub dismember_lifetime: f32,
    /// Experimental Ghoul2 cape/cloak/robe presentation cloth.
    pub cloth_physics: bool,
    pub cloth_body_collision: bool,
    /// r_clothSelfCollision: CPU solver garment self contacts.
    pub cloth_self_collision: bool,
    pub cloth_body_clearance: f32,
    pub cloth_air_resistance: f32,
    pub cloth_turn_response: f32,
    pub cloth_animation_influence: f32,
    pub cloth_wind: bool,
    /// Bending stiffness multiplier (r_clothStiffness).
    pub cloth_stiffness: f32,
    /// Velocity damping per second (r_clothDamping).
    pub cloth_damping: f32,
    /// Bend stiffening with fold size (r_clothStiffening).
    pub cloth_stiffening: f32,
    /// r_clothSolver: 0 CPU XPBD, 1 Godot GPU PBD, 2 Unified GPU XPBD.
    pub cloth_solver: u8,
    pub cloth_unified: crate::renderer::UnifiedClothSettings,
    pub physics_props: bool,
    pub physics_prop_max: u32,
    pub physics_debris: bool,
    /// Server-authored EV_DEBRIS / EV_GLASS_SHATTER presentation only.
    /// False = TaystJK legacy, true = Rapier fragments retained 15 seconds.
    pub breakables_enhanced: bool,
    pub physics_debris_max: u32,
    pub physics_debris_lifetime: f32,
    pub physics_player_push: bool,
    pub physics_weapon_impulses: bool,
    pub physics_explosion_impulses: bool,
    pub physics_force_impulses: bool,
    pub physics_debug_draw: bool,
    pub physics_stats: bool,
    pub gamma: f32,
    /// 2 = automatic: JK2 server -> 1, JKA/local/menu -> 0.
    /// 0 / 1 force the corresponding OpenJK overbright bit count.
    pub overbright_bits: u8,
    pub map_overbright_bits: u8,
    pub gamma_method: crate::gamma::GammaMethod,
    /// Model lighting brightness on the same scale as `gamma`. While
    /// `model_brightness_locked` it tracks the master slider and adds nothing.
    pub model_brightness: f32,
    pub model_brightness_locked: bool,
    /// Dynamic (runtime) light brightness, same scale and lock rules.
    pub dynamic_light_brightness: f32,
    pub dynamic_light_brightness_locked: bool,
    /// HDR math is enabled for both Math Only and Full modes.
    pub hdr: bool,
    /// Internal swapchain request (0 SDR, 1 Auto, 2 PQ, 3 scRGB).
    /// Derived from r_hdr and r_hdrStyle, never configured independently.
    pub hdr_output: u32,
    /// 0 Auto, 1 HDR10/PQ, 2 scRGB (r_hdrStyle).
    pub hdr_style: u32,
    pub hdr_paper_white: f32,
    /// Zero uses the display's reported peak, falling back to 1000 nits.
    pub hdr_peak: f32,
    pub float_lightmap: bool,
    pub tone_mapping: f32,
    /// r_tonemapCurve: 0 ACES fit, 1 Unreal film curve.
    pub tone_curve: u8,
    pub auto_exposure: f32,
    pub glow: GlowMode,
    pub halation: bool,
    pub ssao: bool,
    pub ao_fields: bool,
    pub ao_models: AoModels,
    /// Realtime AO and AO fields at half the width and height, upsampled by depth.
    pub ao_half_res: bool,
    /// Realistic character shadow tile resolution (32..1024) for the nearest characters.
    pub character_shadow_map_size: u16,
    /// Sun cascade (CSM) array edge in texels, power of two 512..4096.
    pub shadow_map_size: u32,
    /// Realistic character shadow penumbra width multiplier; 0 is hard.
    pub character_shadow_softness: f32,
    /// Realistic character shadow tile budget (1..64); also sizes the atlas.
    pub character_shadow_max_tiles: u8,
    /// Realistic character shadow gather taps: 0 low, 1 medium, 2 high.
    pub character_shadow_blur_quality: u8,
    pub capsule_shadow_max_lights: u8,
    pub capsule_shadow_direct_strength: f32,
    /// 0 = half-resolution realtime AO, 1 = full-resolution realtime AO.
    pub static_bsp_ao: bool,
    /// World units per atlas AO texel (STATIC_BSP_AO_TEXELS).
    pub static_bsp_ao_texel: u32,
    pub static_bsp_ao_samples: u32,
    /// Baked AO distance scale, percentage of the 32/128/512-unit defaults.
    pub static_bsp_ao_range: u32,
    /// Debug/testing mode: bake only the nearest AO lightmap tile to the camera.
    pub static_bsp_ao_current_cell: bool,
    pub fxaa: bool,
    pub smaa: bool,
    pub taa: bool,
    pub dlss: bool,
    pub dlss_mode: DlssMode,
    pub dlss_model: DlssModel,
    /// 0 off, 1 regional temporal resolve, 2 influence-mask debug. Retains MSAA.
    pub rt_taa: u32,
    pub contact_shadows: bool,
    pub fog_mode: FogMode,
    pub fog_strength: f32,
    /// `r_fogColorMode`: false keeps the map's fog colours, true uses `fog_color`.
    pub fog_color_custom: bool,
    /// `r_fogColor`, display-space RGB as in a shader's `fogparms`.
    pub fog_color: [f32; 3],
    /// Master Relight map gate (r_relightMap).
    /// False preserves authored illumination and retains saved relighting edits.
    pub sun_override: bool,
    /// 0/1 retain the legacy Off/On meaning; 2 selects realtime sky lighting.
    /// sun_override remains the master gate for legacy callers.
    pub relighting_mode: u8,
    /// Shared sky/world processing preference: 0 Baked, 1 Realtime.
    /// Kept while Relight world is disabled.
    pub environment_mode: u8,
    /// Visual sun can be edited without altering authored BSP illumination.
    pub sky_sun_custom: bool,
    /// Independent Time-of-Day locks: yaw=1, pitch=2, intensity=4.
    /// Cleared bits are persistent absolute user overrides.
    pub sun_time_locks: u8,
    /// User's manual Relighting time, 3 AM through the following 3 AM (3..27).
    pub relight_time: f32,
    /// Use the OS local clock. Realtime follows it; Baked samples only at map upload.
    pub relight_match_system_time: bool,
    /// q3map azimuth in degrees: 0=east, 90=north.
    pub sun_yaw: f32,
    /// q3map elevation in degrees above the horizon.
    pub sun_pitch: f32,
    pub sun_intensity: f32,
    pub sun_shadow_strength: f32,
    /// Multiplier on the relit direct sunlight (r_sunLighting); 0 turns it off.
    pub sun_lighting: f32,
    /// Unnormalized RGB chosen by the user; renderer normalizes it like q3map.
    pub sun_color: [f32; 3],
    /// Controls whether direct shader-sun light requires an authored sky portal.
    pub sun_visibility: SunVisibilityMode,
    /// 0..1: estimate and replace baked map sunlight on BSP lightmapped surfaces.
    pub baked_sun_removal: f32,
    /// Estimate removal from contrasts across the original baked sun shadows.
    pub baked_sun_removal_auto: bool,
    /// Separate contour-guided direct + conservative bounce removal mode.
    pub baked_sun_removal_contour: bool,
    pub baked_sun_cache: bool,
    /// Static direct lighting AA. 0=single, 1=filter, 2=2x2, 3=adaptive tiles,
    /// 4=resolved 2x density/4x4 edge AA, 5=resolved 8x target/8x8 edge AA.
    pub baked_sun_aa: u8,
    /// Apparent full angular diameters in degrees, cached sun/moon only;
    /// negative follows the body's size.
    pub baked_sun_angular_diameter: f32,
    pub baked_moon_angular_diameter: f32,
    /// Session-only r_lightmapSignal: composed-lightmap signal debug view 0..11.
    pub lightmap_signal: u8,
    /// Session-only r_bakedSunNormals: 0 authored, 1 shared-edge, 2 auto-smooth.
    pub sun_receiver_normals: u8,
    /// Session-only r_bakedSunTerminator: curved-surface sun ray origins.
    pub sun_terminator: bool,
    /// A/B: 0 original sky tint (including enclosed authored light), 1 use
    /// traced sky exposure to protect enclosed/locally lit surfaces. In
    /// Realtime the static BSP contribution uses the cached exposure bake.
    pub sky_world_light_isolation: bool,
    /// Blue Water world-gain calibration: 0 A original absolute gain, 1 B daylight
    /// fades to the authored lightmap, 2 C ratio to the map's authored time of day.
    pub sky_world_gain_mode: u8,
    /// Shared sky-world adjustment: 0 off, 1 full, delivered by the active mode.
    pub sky_world_lighting_strength: f32,
    /// Sun color source: 0 Automatic (sky-driven), 1 Authored (q3map_sun), 2 Custom (r_sunColor).
    pub relight_sun_color_mode: u8,
    pub relight_sky_color_mode: u8,
    pub relight_sky_color: [f32; 3],
    /// Baked: Realistic also draws world shadows live within the cascade range (150 m).
    pub baked_live_world_shadows: bool,
    pub baked_sun_shadow_map: bool,
    pub baked_sun_edge_softness: f32,
    pub baked_sun_direct_limit: f32,
    pub baked_indirect_scale: f32,
    pub relight_ambient_auto: bool,
    pub relight_ambient: f32,
    pub baked_indirect_saturation: f32,
    /// Nonlinear dimming of low irradiance: 1.0 = disabled.
    pub baked_indirect_power: f32,
    /// Keep high-luminance baked pools bright (heuristic; no light-source separation).
    pub baked_indirect_highlight_preserve: f32,
    /// 0 = map/default distanceCull; otherwise multiplier applied to that base.
    pub distance_cull_scale: f32,
    /// Experimental Star Nest procedural override of map-authored sky faces.
    pub sky_fractal_override: bool,
    /// Aurora layer over any sky.
    pub aurora: crate::aurora::Settings,
    pub sky_backend: u8,
    pub blue_water_environment: crate::blue_water_environment::Settings,
    /// `r_clouds` 2: Ponlai's cached clouds. Resolved from the weather while `clouds_auto`.
    pub ponlai_clouds: bool,
    /// `r_clouds` auto: `follow_weather` keeps `ponlai_clouds` and `ponlai_weather`.
    pub clouds_auto: bool,
    /// One authoritative atmospheric wind shared by clouds, precipitation, grass, and ocean.
    pub weather_wind: crate::ocean::AtmosphericWind,
    pub weather_wind_source: WindSource,
    /// `r_windVisuals`: camera-centred dust, gust wisps and flying grass that make the shared atmospheric wind visible.
    pub wind_visuals: f32,
    /// Archived weather choice (`r_we`), independent of server world effects.
    /// Weather type choice (`r_we`); `None` is "Map authored".
    pub weather_type: Option<crate::world_effects::WeatherType>,
    pub rain: bool,
    pub rain_intensity: RainIntensity,
    /// Rain on the camera's own lens: the RainyGlass droplet/rivulet refraction
    /// pass over the finished scene (`weather/rain_glass.rs`).
    pub rain_glass: bool,
    /// Rain on opaque walls. 0 off, 1 procedural, 2 tiled normal map.
    pub rain_surface_beads: u8,
    /// Rain impacts, off or on.
    pub rain_splash: u8,
    /// Map water, Lakes and Tidewater rain normals: off, capillary, damped waves, spring.
    pub rain_water_ripples: u8,
    /// Where the ground fog and smoke of snow weather lie (`r_snowDrift`): 0 off, 1 BSP snow
    /// surfaces, 2 ground open to the sky while snowing.
    pub snow_drift: u8,
    /// `r_snowFog`: strength of the volumetric fog in the snow's colour that replaces map
    /// fog while it snows; 0 keeps the map's.
    pub snow_fog: f32,
    /// Exposed ground becomes MI_Snow_Composite while snowing (`r_snowGround`).
    pub snow_ground: u8,
    /// Snow with real depth (`r_deepSnowMaterial`): 0 the map's texture, 1 Fluid Ninja's color and drifts with wobble-fx's crust.
    pub deep_snow_material: u8,
    /// Map light while it snows (`r_snowWeatherLight`): 0 as authored, 1 weather light
    /// (the sky's color, the sun dimmed by the snow amount).
    pub snow_weather_light: u8,
    /// How far weather light follows the sky light a surface receives (`r_snowSkyContribution`):
    /// 0 the whole map alike, 1 rooms keep the map's light.
    pub snow_sky_contribution: f32,
    /// Undisturbed snow albedo, linear RGB (`r_snowGroundColor`); flakes take it at
    /// full brightness. The snow layer keeps UE's density blend as a gain over MI_Snow_Composite Color 1.
    pub snow_ground_color: [f32; 3],
    /// How far slopes push the Fluid Ninja snow downhill (`r_snowSlopeDrift`): 0 wind only,
    /// 1 as strongly as the UE Snow level's first stage.
    pub snow_slope_drift: f32,
    /// Heat (lava, light emitters, lit sabers) and the snow ground (`r_snowMelt`): 0 ignore,
    /// 1 clear the snow, 2 clear it and leave slush and meltwater.
    pub snow_melt: u8,
    /// Snow smoke and ground fog colour, linear RGB (`r_snowCloudColor`).
    pub snow_cloud_color: [f32; 3],
    /// `r_acidRainColor`: acid rain's drops, fumes and water on the lens.
    pub acid_rain_color: [f32; 3],
    /// `r_rainWeatherLight`: rain clouds dim the sun and grey the sky.
    pub rain_weather_light: bool,
    /// `r_rainLightGrid`: drops and splashes take the map's light around them.
    pub rain_light_grid: bool,
    /// `r_rainStreaks` 0..2: length of the reflection streaks on wet ground.
    pub rain_streaks: f32,
    /// Shared outdoor fog override for light, regular and heavy rain.
    pub rain_fog: f32,
    /// `r_acidRainFog`: as `snow_fog`, in the acid rain colour.
    pub acid_rain_fog: f32,
    /// `r_acidRainFumes`: the blowing smoke sprites in the acid colour.
    pub acid_rain_fumes: bool,
    /// `r_tornadoQuality`: off, periodic bakes or realtime.
    pub tornado_quality: jka_client_core::tornado::TornadoQuality,
    /// `r_tornadoWidth` and the rest of its shape.
    pub tornado_look: jka_client_core::tornado::TornadoLook,
    /// `r_thunderstorm`: lightning and thunder in any rain.
    pub thunderstorm: bool,
    /// `r_lightningRate`: how often it strikes, 1 = about every 3.5 seconds.
    pub lightning_rate: f32,
    /// `r_lightningDistance`: how far off it strikes, 1 = 2.5 to 14 km.
    pub lightning_distance: f32,
    /// `r_lightningFlash`: its light on the map and in the clouds; the bolts stay.
    pub lightning_flash: f32,
    /// `s_thunderVolume`, on top of the effects volume.
    pub thunder_volume: f32,
    /// `r_groundFogDensity`: the ground fog of snow and sand weather, 0 off,
    /// 1 = the ground still shows through seen from above.
    pub ground_fog: f32,
    pub smoke_dust: SmokeDustLook,
    /// Falling snowflake count multiplier, 0..50 (`r_snowFlakeDensity`).
    pub snow_flake_density: f32,
    /// Blizzard flakes drawn per simulated flake (`r_snowFlakeBatch`), 1 = off.
    pub snow_flake_batch: u32,
    /// Snow weather light (`r_snowLightStrength` 0..1): how far the sun and sky
    /// move toward the snow colours below while JKA snow weather is on. Every
    /// snow part reads the result; with relighting on, so does the map.
    pub snow_light_strength: f32,
    /// Sun colour while it snows, linear RGB (`r_snowSunColor`).
    pub snow_sun_color: [f32; 3],
    /// Sun intensity multiplier while it snows (`r_snowSunScale`).
    pub snow_sun_scale: f32,
    /// Sky light colour while it snows, linear RGB (`r_snowSkyColor`).
    pub snow_sky_color: [f32; 3],
    /// Sand weather's own settings (`r_sand*`).
    pub sand: SandWeatherSettings,
    pub puddle_quality: PuddleQuality,
    /// How readily rain collects in scattered puddles on large flat ground, 0..1.
    pub puddle_scatter: f32,
    /// Strength of the wet-weather colour grade (cool shadows, warm highlights,
    /// richer neon) while it rains, 0..1.
    pub rain_grade: f32,
    /// Runtime A/B: omit rain's full spatial post requirement.
    /// Rain particles and wet world shading remain; rain grading and the final puddle treatment are omitted.
    pub rain_fast_post: bool,
    /// Runtime A/B: use a prebaked map-space water-height field in the rain compute shader
    /// instead of scanning promoted-water volumes/outline triangles per drop.
    pub rain_water_field: bool,
    /// Runtime A/B: cheap radius math plus early center-point clip rejection in rain VS.
    pub rain_fast_vertex: bool,
    /// Rain-only prepass writes only linear depth instead of motion/reflection MRTs. On by default.
    pub rain_lean_depth: bool,
    /// Runtime A/B: skip dynamic models in a rain-only depth prepass.
    pub rain_static_depth: bool,
    /// Runtime A/B: skip alpha-tested BSP in a rain-only depth prepass.
    pub rain_opaque_depth: bool,
    /// Runtime A/B: keep dynamic models in lean rain depth using R32-only entity pipelines.
    pub rain_lean_models: bool,
    /// Runtime A/B: use a rain-only specialized fullscreen post shader.
    pub rain_lean_post: bool,
    pub footprints: FootprintMode,
    pub grass: bool,
    /// Runtime A/B diagnostic: hoist root wind/clump work to a compute pass.
    pub grass_precompute: bool,
    /// `r_grassStyle 1`: Godot blades with the Fluid Ninja texture and shading.
    pub grass_hybrid_style: bool,
    pub grass_tesseract_style: bool,
    /// `r_grassStyle 3`: Fluid Ninja "Grass" level clumps.
    pub grass_clump_style: bool,
    /// `r_grassQuality`, 0 to `grass::MAX_QUALITY`: LOD distances of the Fluid Ninja and Hybrid grass.
    pub grass_quality: u8,
    pub grass_burning: bool,
    /// Runtime A/B diagnostic: use the 5-triangle middle blade LOD.
    pub grass_mid_lod: bool,
    /// Runtime A/B diagnostic: order opaque grass near-to-far for early-Z.
    pub grass_front_to_back: bool,
    pub contact_shadow_debug: u8,
    /// `r_ssrDebug`: isolates the screen-space reflection pass. Runtime only.
    pub ssr_debug: u8,
    pub ocean: bool,
    /// cg_waterwake: 0 off, 1 animated legacy quad, 2 normal-only vanilla wake plus promoted interaction.
    pub water_wake: u8,
    /// cg_waterImpactStrength: scale on bullet/explosion water and lava ripples (1 = japro).
    pub water_impact_strength: f32,
    /// r_vehicleVortices: condensation trails off the wingtips of flying vehicles, 0 off.
    pub vehicle_vortices: f32,
    /// r_vehicleVortexSmoke: draw them as smoke that Fluid Ninja moves.
    pub vehicle_vortex_smoke: bool,
    /// r_vehicleWingVapor: vapor over the wings of flying vehicles in hard turns.
    pub vehicle_wing_vapor: bool,
    pub ocean_settings: crate::ocean::OceanSettings,
    pub river_settings: crate::river_settings::Settings,
    /// Player-facing source of truth for reflection technique budgets.
    pub reflection_quality: ReflectionQuality,
    /// Development overlay showing the resolver result per visible surface/pixel.
    pub reflection_debug: bool,
    pub chromatic_aberration: f32,
    pub vignette: bool,
    pub film_grain_strength: f32,
    /// 0 off, 1 Geeks3D Predator, 2 white-hot, 3 black-hot, 4 ironbow, 5 heat diagnostics.
    pub thermal_vision: u8,
    pub motion_blur_strength: f32,
    pub depth_of_field_strength: f32,
    pub dof_mode: DofMode,
    /// Native WGPU port of Timothy Lottes' crt-lottes-fast filter.
    pub crt_scope: CrtScope,
    pub crt_style: CrtStyle,
    pub crt_quality: CrtQuality,
    pub crt_reference: CrtReferenceResolution,
    pub crt_mask: CrtMask,
    pub crt_scanline: f32,
    pub crt_sharpness: f32,
    pub crt_mask_intensity: f32,
    pub crt_curvature: f32,
    pub crt_corner: f32,
    /// Crosshair-surface autofocus for DOF. When off, the last focus distance is held.
    pub dof_autofocus: bool,
    pub dof_quality: DofQuality,
    pub color_lut: ColorLutPreset,
    pub color_lut_strength: f32,
    pub color_grade: crate::color_grading::ColorGradeSettings,
    pub split_toning: crate::color_grading::SplitToningSettings,
    pub gpu_driven: bool,
    pub hiz_occlusion: bool,
    pub entity_ambient_lighting: EntityAmbientLightingMode,
    pub dynamic_lights: DynamicLightsMode,
    /// Diagnostic receiver view: neutral dark BSP surfaces plus runtime dynamic-light contribution only.
    pub dynamic_light_debug: bool,
    /// Infer transient lights from emissive legacy EFX that omit Light{} stages.
    pub promote_fx_lights: u8,
    pub baked_local_sources: u32,
    pub promote_shader_glow: u8,
    pub promote_shader_additive: u8,
    pub promote_shader_emissive: u8,
    /// r_glowLightEstimate: how a promoted lamp's strength is estimated.
    /// 0 texture stats, 1 area floor, 2 lightgrid fit, 3 lightmap fit.
    pub glow_light_estimate: u8,
    pub rt_samples: u32,
    /// 0 = stock JKA 1 - d^2/r^2, 1 = windowed inverse-square.
    pub dynamic_light_falloff: u32,
    /// Solari RT ray-budget divisor: 1 = Full, 2 = Half, 4 = Quarter.
    pub rt_trace_rate: u32,
    /// Source `.map` only: approximate a compiled lighting pass from authored light entities.
    pub map_light_simulation: bool,
    /// Classic world-lighting master. False corresponds to vanilla r_fullbright 1.
    pub world_lighting: bool,
    /// Use BSP vertex colors instead of baked lightmaps for world static lighting.
    pub vertex_lighting: bool,
    /// Debug view equivalent to vanilla r_lightmap: show baked lighting without diffuse textures.
    pub lightmap_only: bool,
    /// Emissive-beam sabers: 1.. picks a look from `fx::system::SABER_STYLES`. 0 keeps the
    /// OpenJK-style RT_SABER_GLOW sprite chain + RT_LINE core.
    pub modern_sabers: u8,
    /// Legacy saber core selection (0 original, 1 thin sbak, 2 both, 3 glow only).
    /// Has no effect on the modern saber presentation.
    pub saber_core_mode: u32,
    /// World flare presentation: 0 Off, 1 OpenJK/TaystJK Legacy, 2 lens Enhanced.
    /// Old r_flares 0/1 configs retain their meaning.
    pub flares: u8,
    /// Enhanced-only additive lens contribution multiplier, 0..1 (default 0.12).
    /// Legacy BSP sprites and saber flares remain unaffected.
    pub flare_enhanced_intensity: f32,
    /// Multiplies the narrow f0 peak only, independently of its screen wash.
    /// 1.0 is the unmodified source peak; default 3.0 preserves a visible core
    /// even when the broad screen wash is disabled.
    pub flare_enhanced_core: f32,
    /// Enhanced-only broad screen-wash multiplier, 0..1 (default 0.10).
    /// 0 keeps only the localized lens features; 1 preserves the source wash.
    pub flare_enhanced_wash: f32,
    /// Enhanced-only screen-distance localization, 0..1 (default 0.70).
    /// Higher values confine the lens effect closer to the authored source.
    pub flare_enhanced_locality: f32,
    /// Experiment: permit conservative reverse-lightmap pair fusion when the
    /// CPU world-material recipe is rebuilt from its retained baseline.
    pub stage_collapse_extra: bool,
    /// Reversible CPU-prepared composite of compatible consecutive additive world stages.
    /// Disable for exact authored multi-draw A/B comparisons (cold GPU world reupload).
    pub additive_stage_fusion: bool,
    /// Static BSP lightingDiffuse: 0 previous black, 1 legacy RGBA, 2 baked vertex RGB.
    pub bsp_diffuse_lighting: u8,
    /// Older r_worldFlares toggle. Effective flare mode falls back to Legacy when enabled.
    pub world_flares: bool,
    /// Screen-space saber clash flare overlay, separate from authored hit EFX.
    pub saber_flares: bool,
    /// Authored saber-hit/block EFX presentation. The FX system retains tagged
    /// live primitives so this can be A/B toggled on a paused demo frame.
    pub saber_impact_fx: bool,
    /// Saber/world contact presentation. Legacy mirrors OpenJK's sparks, burn/glow
    /// marks and contact sound; Enhanced adds a hotter molten pass and drips.
    pub saber_marks: SaberMarkMode,
    /// Master switch for the complete Rend2-style PBR material profile.
    pub pbr: bool,
    /// Session-only view: 1 normal maps, 2 height maps, 3 surface normals with the maps applied.
    pub material_map_debug: u8,
    pub pbr_cubemaps: bool,
    /// Scope base-color replacements owned by PBR-enhanced MTR materials to
    /// PBR map preparation instead of letting them override classic rendering.
    pub allow_asset_overrides: bool,
    /// `fs_allowAssetOverrides 1`: ordinary overrides stay off,
    /// but an addon may replace a retail texture when it also ships PBR maps
    /// for it. Only with `pbr` on; never set together with `allow_asset_overrides`.
    pub asset_overrides_pbr_only: bool,
    /// Generate a fallback normal map from diffuse luminance when no authored normal map exists:
    /// 0 off, 1 Rend2, 2 VisionJK.
    pub gen_normal_maps: u8,
    /// `r_relief`: texture relief method. 0 off, 1 parallax, 2 mesh (HMM).
    pub relief: u8,
    /// `r_reliefSource`: 0 authored height maps, 1 also heights generated from textures.
    pub relief_source: u8,
    /// Live `r_parallaxScale`: multiplies the depth of parallax relief.
    pub parallax_scale: f32,
    /// Live `r_hmmGlobalScale` (upstream `hmmglobalscale`): multiplies the height of mesh relief.
    pub hmm_scale: f32,
    /// Mesh relief preparation. `mode` follows `relief` and `relief_source` (`sync_relief_mode`).
    pub hmm: crate::scene::HmmSettings,
    /// Live `r_hmmDistance` (upstream `hmmdistance`): relief draw distance; 0 draws none.
    pub hmm_distance: f32,
    /// Live `r_hmmFadeDistance` (upstream `hmmfadedistance`): linear fade length.
    pub hmm_fade_distance: f32,
    /// Use q3map2/Rend2 directional lightmaps when available; falls back to the BSP lightgrid.
    pub deluxe_mapping: bool,
    /// Scale the specular response produced by directional baked lighting.
    pub deluxe_specular: f32,
    /// `r_microShadows`: how far material AO shadows direct light; 0 is off.
    pub micro_shadows: f32,
    pub emissive_area_lights: u8,
    pub dynamic_shadows: DynamicShadowsMode,
    pub enemy_ground_markers: bool,
    pub local_light_shadows: bool,
    /// Experimental RGB glass throughput for hardware RT local lights. Default OFF.
    pub tinted_glass: bool,
    /// 0=off, 1=affected receiver overlay, 2=transmitted/blocked RGB debug.
    pub tinted_glass_debug: u32,
    pub cascaded_shadows: bool,
    pub cull_debug: CullDebugMode,
    pub planar_reflection_debug: PlanarReflectionDebugMode,
}

impl VideoSettings {
    /// Call after changing `relief` or `relief_source`.
    pub fn sync_relief_mode(&mut self) {
        self.hmm.mode = if self.relief == 2 { 1 + self.relief_source } else { 0 };
    }

    pub fn parallax_relief(&self) -> bool {
        self.relief == 1
    }

    /// `MapPrepareOptions::relief_heights` for the current method and source.
    pub fn relief_heights(&self) -> u8 {
        if self.parallax_relief() { 1 + self.relief_source } else { 0 }
    }

    /// The renderer's live mesh relief values: draw distance (0 draws none), fade
    /// distance and strength.
    pub fn hmm_relief(&self) -> [f32; 3] {
        let distance = if self.relief == 2 { self.hmm_distance } else { 0.0 };
        [distance, self.hmm_fade_distance, self.hmm_scale]
    }

    /// Automatic clouds take the condition of the weather on screen. True when that changed them.
    pub fn follow_weather(&mut self, weather: crate::world_effects::WeatherType) -> bool {
        let clouds = weather.automatic_clouds();
        if !self.clouds_auto || (self.ponlai_clouds && self.blue_water_environment.ponlai_weather == clouds) {
            return false;
        }
        self.ponlai_clouds = true;
        self.blue_water_environment.ponlai_weather = clouds;
        true
    }

    /// `fs_allowAssetOverrides`: 0 off, 1 only for PBR, 2 on.
    pub fn asset_override_mode(&self) -> u8 {
        if self.allow_asset_overrides { 2 } else if self.asset_overrides_pbr_only { 1 } else { 0 }
    }

    pub fn set_asset_override_mode(&mut self, mode: u8) {
        self.allow_asset_overrides = mode == 2;
        self.asset_overrides_pbr_only = mode == 1;
    }

    /// Parse `fs_allowAssetOverrides`: 0/off, 1/pbr, 2/on.
    pub fn parse_asset_override_mode(value: &str) -> Option<u8> {
        match value.trim().to_ascii_lowercase().as_str() {
            "0" | "off" | "false" | "no" => Some(0),
            "1" | "pbr" => Some(1),
            "2" | "on" | "true" | "yes" => Some(2),
            _ => None,
        }
    }
}

impl VideoSettings {
    pub fn set_body_shape_params(&mut self, body: jka_assets::body_shape::BodyShapeParams) {
        self.body_muscle = body.muscle;
        self.body_weight = body.weight;
        self.body_height = body.height;
        self.body_belly = body.belly;
        self.body_waist = body.waist;
        self.body_hips = body.hips;
        self.body_thighs = body.thighs;
        self.body_shoulders = body.shoulders;
        self.body_torso = body.torso;
        self.body_arms = body.arms;
        self.body_hands = body.hands;
        self.body_calves = body.calves;
        self.body_feet = body.feet;
        self.body_head = body.head;
        self.face_shape = body.face;
        self.body_age = body.age;
    }

    pub fn body_shape_params(&self) -> jka_assets::body_shape::BodyShapeParams {
        jka_assets::body_shape::BodyShapeParams {
            muscle: self.body_muscle,
            weight: self.body_weight,
            height: self.body_height,
            belly: self.body_belly,
            waist: self.body_waist,
            hips: self.body_hips,
            thighs: self.body_thighs,
            shoulders: self.body_shoulders,
            torso: self.body_torso,
            arms: self.body_arms,
            hands: self.body_hands,
            calves: self.body_calves,
            feet: self.body_feet,
            head: self.body_head,
            face: self.face_shape,
            age: self.body_age,
        }
    }

    /// r_jigglePhysics, the 0..63 bits of `jiggle_physics`.
    pub fn parse_jiggle_mask(value: &str) -> Option<u8> {
        value.trim().parse::<u8>().ok().filter(|&mask| mask <= 63)
    }

    /// Extra linear multiplier for model lighting. Locked (the default) leaves the
    /// master gamma as the only brightness control; unlocked, the slider value is
    /// expressed on the master's scale, so unlocking never changes the picture.
    pub fn effective_model_brightness(&self) -> f32 {
        Self::relative_brightness(
            self.model_brightness_locked,
            self.model_brightness,
            self.gamma,
        )
    }

    /// Same rule as [`Self::effective_model_brightness`] for runtime dynamic lights.
    pub fn effective_dynamic_light_brightness(&self) -> f32 {
        Self::relative_brightness(
            self.dynamic_light_brightness_locked,
            self.dynamic_light_brightness,
            self.gamma,
        )
    }

    pub(in crate::ui) fn relative_brightness(locked: bool, value: f32, gamma: f32) -> f32 {
        if locked {
            1.0
        } else {
            (value / gamma.max(0.01)).clamp(0.0, 6.0)
        }
    }

    /// Master slider moved: linked brightness sliders follow it.
    pub fn sync_linked_brightness(&mut self) {
        if self.model_brightness_locked {
            self.model_brightness = self.gamma;
        }
        if self.dynamic_light_brightness_locked {
            self.dynamic_light_brightness = self.gamma;
        }
    }
}

impl VideoSettings {
    /// Legacy r_worldFlares remains a fallback when r_flares is 0. The menu
    /// clears that override when explicitly choosing a mode so Off stays Off.
    pub fn world_flare_mode(&self) -> u8 {
        if self.flares == 0 && self.world_flares { 1 } else { self.flares.min(2) }
    }

    pub fn world_flares_active(&self) -> bool {
        self.world_flare_mode() != 0
    }

    pub fn world_flare_mode_label(&self) -> &'static str {
        match self.world_flare_mode() {
            0 => "OFF",
            2 => "ENHANCED",
            _ => "LEGACY",
        }
    }
}

#[cfg(test)]
mod flare_cvar_tests {
    use super::VideoSettings;

    #[test]
    fn world_flares_are_enabled_by_either_cvar_without_affecting_saber_flares() {
        let mut settings = VideoSettings::default();
        assert!(settings.world_flares_active());
        assert!(settings.saber_flares);

        settings.flares = 0;
        settings.world_flares = false;
        assert!(!settings.world_flares_active());

        settings.world_flares = true;
        assert!(settings.world_flares_active());
        settings.saber_flares = false;
        assert!(settings.world_flares_active());

        settings.world_flares = false;
        settings.flares = 1;
        assert!(settings.world_flares_active());
        settings.flares = 2;
        assert_eq!(settings.world_flare_mode(), 2);
        settings.flares = 0;
        assert!(!settings.world_flares_active());
        assert!(!settings.saber_flares);
    }
}

impl VideoSettings {
    /// Automatically follow the currently connected server, never a BSP filename.
    pub fn effective_overbright_bits(&self, jk2_server: bool) -> u8 {
        if self.overbright_bits <= 1 { self.overbright_bits } else { u8::from(jk2_server) }
    }

    pub fn effective_map_overbright_bits(&self, jk2_server: bool) -> u8 {
        if self.map_overbright_bits <= 1 {
            // An explicit map-range override keeps the OpenJK behavior.
            return self.map_overbright_bits;
        }
        if jk2_server {
            // JK2MV's R_ColorShiftLightingBytes uses shift = 1 - overbrightBits
            // only when overbrightBits != 0. Since JK2MV clamps output bits to
            // 0..1, the original lightmap, vertex, and lightgrid bytes are
            // unchanged in both cases. Match that without modifying the
            // general OpenJK converter or losing the explicit map override.
            return self.effective_overbright_bits(true);
        }
        0
    }
}

/// `r_weatherWindSource`, in cvar and menu order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WindSource {
    /// The map's constant wind under its own weather, else picked from the precipitation on screen.
    #[default]
    Automatic = 0,
    /// The player's own `r_weatherWind`.
    Custom = 2,
}

impl WindSource {
    pub fn from_index(index: i32) -> Self {
        match index { 2 => Self::Custom, _ => Self::Automatic }
    }
}

impl VideoSettings {
    /// Wind where the map authors none: 3 knots.
    pub const DEFAULT_WEATHER_WIND: crate::ocean::AtmosphericWind =
        crate::world_effects::WeatherType::Clear.automatic_wind();

    /// The wind before any map or server state is known.
    pub fn startup_weather_wind(&self) -> crate::ocean::AtmosphericWind {
        match self.weather_wind_source {
            WindSource::Automatic => self.weather_type.unwrap_or_default().automatic_wind(),
            WindSource::Custom => self.weather_wind,
        }
    }
}

impl VideoSettings {
    /// `r_grassStyle` value.
    pub fn grass_style(&self) -> u8 {
        if self.grass_clump_style { 3 } else if self.grass_tesseract_style { 2 } else { u8::from(self.grass_hybrid_style) }
    }
    pub fn set_grass_style(&mut self, style: u8) {
        self.grass_hybrid_style = style == 1;
        self.grass_tesseract_style = style == 2;
        self.grass_clump_style = style == 3;
    }
}

impl Default for VideoSettings {
    fn default() -> Self {
        let mut settings = Self {
            photo: crate::renderer::PhotoOptions::default(),
            view_projection: 0,
            view_projection_strength: 0.5,
            stylize: StylizeSettings::default(),
            patch_subdivisions: 4.0,
            patch_stitching: true,
            lod_curve_error: 250.0,
            no_curves: false,
            speeds: 0,
            fullscreen: FullscreenMode::Exclusive,
            renderer_backend: RendererBackend::default(),
            gpu_adapter: 0,
            vsync: VsyncMode::Fast,
            max_frame_latency: 3,
            early_submit: false,
            present_copy: false,
            texture_compression: 0,
            msaa_samples: 1,
            resolution_desktop: true,
            resolution_mode: -2,
            resolution: [1280, 800], // Safe pre-monitor fallback; resolved on window creation.
            window_position: None,
            window_maximized: false,
            texture_filter: TextureFilter::Trilinear,
            picmip: 0,
            detail_textures: false,
            detail_texture_fade: false,
            detail_texture_fade_distance: 512.0,
            wireframe_mask: 0,
            shader_complexity: false,
            skip_ui: false,
            draw_2d: true,
            draw_screen_tints: true,
            draw_hud: true,
            tint_hud: true,
            jk2_draw_inventory: true,
            jk2_enhanced_flag_status: 2,
            hud_style: 0,
            pvs_mode: PvsMode::Auto,
            face_plane_cull: false,
            fps_cap: 0,
            fx_fps: crate::fx::FX_FPS_DEFAULT,
            fx_fps_game: crate::fx::FX_FPS_GAME_BOTH,
            fx_fps_scope: crate::fx::FX_FPS_SCOPE_DEFAULT,
            fx_physics: crate::fx::FX_PHYSICS_DEFAULT,
            fx_lod: crate::fx::FX_LOD_DEFAULT,
            fx_count_scale: 1.0,
            fx_lod_scale: crate::fx::LOD_SCALE_DEFAULT,
            fx_smoke_duration_scale: crate::fx::SMOKE_DURATION_SCALE_DEFAULT,
            mark_count: 100,
            lod_scale: crate::fx::LOD_SCALE_DEFAULT,
            fx_geometry: FxGeometryMode::Gpu,
            fx_particle_simulation: true,
            fx_zero_alpha_discard: false,
            debug_world_vertex_alpha_one: false,
            draw_map_models: true,
            draw_inline_models: true,
            inline_transform_mode: crate::ui::InlineTransformMode::Gpu,
            fragment_shader_mode: 5,
            encoded_world_specialization: false,
            world_sort_mode: 0,
            post_specialize: true,
            color_clear_mode: 1,
            draw_bsp_model_surfaces: true,
            world_stage_probe: 0,
            competitive_ab: 0,
            igpu_ab: 0,
            igpu_memory_ab: 0,
            rgb565: 0,
            collision_world: false,
            shitter_precompute: false,
            shitter_sort: false,
            fast_sky: 0,
            draw_triggers: false,
            draw_clip_brushes: false,
            draw_slicks: false,
            draw_entities: false,
            draw_fps: Default::default(),
            perf_thread_page: 0,
            draw_timer: Default::default(),
            developer_level: 0,
            developer_tools: false,
            renderer_verbose: 0,
            pipeline_trace: false,
            perf_trace: false,
            merge_test: false,
            gpu_timings: false,
            ghoul2_skinning: Ghoul2SkinningMode::Gpu,
            ghoul2_early_cull: true,
            ghoul2_lod_bias: 0,
            ghoul2_batch_draws: Ghoul2BatchMode::Adaptive,
            model_state_cache: false,
            dynamic_batch_draws: true,
            world_compact_min_draws: 1,
            model_prepare_threads: 0,
            md3_geometry_cache: true,
            static_md3_instances: false,
            static_md3_buffer: true,
            static_md3_bvh: false,
            static_md3_pvs_fallback: true,
            fx_occlusion: 0,
            md3_occlusion: 0,
            occlusion_stats: false,
            surface_sprites_gpu: true,
            surface_sprites: true,
            foliage_wind: true,
            lava_promotion: false,
            md3_auto_lod: false,
            bsp_model_lod: true,
            md3_lod_debug: false,
            model_render_bundles: false,
            encoder_finish_threads: 2,
            model_index_upload_cache: true,
            ghoul2_batch_key_cache: true,
            ghoul2_anim_smooth: 0.3,
            emote_effects: true,
            timer_resolution_1ms: false,
            input_latelatch: false,
            client_physics: false,
            client_physics_hz: 60,
            client_physics_max_substeps: 4,
            client_physics_ccd: true,
            client_physics_sleeping: true,
            ragdolls: true,
            ragdoll_max: 8,
            ragdoll_lifetime: 20.0,
            ragdoll_self_collision: false,
            ragdoll_joint_model: 0,
            jiggle_physics: 0,
            jiggle_others: 1,
            remote_body_customization: RemoteBodyCustomization::default(),
            hair_physics: 2,
            hair_self_collision: false,
            jiggle_breast_amount: 1.0,
            jiggle_glute_amount: 1.0,
            jiggle_stomach_amount: 1.0,
            jiggle_breast_softness: 0.0,
            jiggle_glute_softness: 0.0,
            jiggle_stomach_softness: 0.0,
            jiggle_swirl: 0.35,
            jiggle_move_kick: 1.0,
            jiggle_breast_size: 0.0,
            jiggle_glute_size: 0.0,
            jiggle_glute_crease: 0.4,
            jiggle_breast_shape: 0.5,
            body_muscle: 0.5,
            body_weight: 0.5,
            body_height: 0.5,
            body_belly: 0.0,
            body_waist: 0.5,
            body_hips: 0.5,
            body_thighs: 0.5,
            body_shoulders: 0.5,
            body_torso: 0.5,
            body_arms: 0.5,
            body_hands: 0.5,
            body_calves: 0.5,
            body_feet: 0.5,
            body_head: 0.5,
            face_shape: [0.5; 8],
            body_age: 0.5,
            dismemberment: 0,
            dismember_style: 0,
            dismember_max: 24,
            dismember_lifetime: 16.0,
            cloth_physics: false,
            cloth_body_collision: true,
            cloth_self_collision: false,
            cloth_body_clearance: 1.0,
            cloth_air_resistance: 1.0,
            cloth_turn_response: 1.8,
            cloth_animation_influence: 0.35,
            cloth_wind: false,
            cloth_stiffness: 2.0,
            cloth_damping: 8.0,
            cloth_stiffening: 3.0,
            cloth_solver: 0,
            cloth_unified: Default::default(),
            physics_props: true,
            physics_prop_max: 96,
            physics_debris: true,
            breakables_enhanced: false,
            physics_debris_max: 192,
            physics_debris_lifetime: 10.0,
            physics_player_push: true,
            physics_weapon_impulses: true,
            physics_explosion_impulses: true,
            physics_force_impulses: true,
            physics_debug_draw: false,
            physics_stats: false,
            gamma: 1.0,
            overbright_bits: 2,
            map_overbright_bits: 2,
            gamma_method: crate::gamma::GammaMethod::Shader,
            model_brightness: 1.0,
            model_brightness_locked: true,
            dynamic_light_brightness: 1.0,
            dynamic_light_brightness_locked: true,
            hdr: false,
            hdr_output: 0,
            hdr_style: 0,
            hdr_paper_white: 200.0,
            hdr_peak: 0.0,
            float_lightmap: false,
            tone_mapping: 0.0,
            tone_curve: 1,
            auto_exposure: 0.0,
            glow: GlowMode::Off,
            halation: false,
            ssao: false,
            ao_fields: false,
            ao_models: AoModels::Full,
            ao_half_res: true,
            character_shadow_map_size: 256,
            shadow_map_size: 2048,
            character_shadow_softness: 1.0,
            character_shadow_max_tiles: 64,
            character_shadow_blur_quality: 0,
            capsule_shadow_max_lights: 2,
            capsule_shadow_direct_strength: 1.25,
            static_bsp_ao: false,
            static_bsp_ao_texel: 1,
            static_bsp_ao_samples: 32,
            static_bsp_ao_range: 100,
            static_bsp_ao_current_cell: false,
            fxaa: false,
            smaa: false,
            taa: false,
            dlss: false,
            dlss_mode: DlssMode::Dlaa,
            dlss_model: DlssModel::Transformer,
            rt_taa: 1,
            contact_shadows: false,
            fog_mode: FogMode::Off,
            fog_strength: 0.0,
            fog_color_custom: false,
            fog_color: FOG_COLOR_DEFAULT,
            sun_override: false,
            relighting_mode: 0,
            environment_mode: 0,
            sky_sun_custom: false,
            sun_time_locks: 7,
            relight_time: 15.0,
            relight_match_system_time: false,
            // Matches the renderer's legacy fallback direction when a map has no authored sun.
            sun_yaw: 314.25595,
            sun_pitch: 57.04725,
            sun_intensity: 250.0,
            sun_shadow_strength: 0.6,
            sun_lighting: 1.0,
            sun_color: [1.0, 1.0, 1.0],
            sun_visibility: SunVisibilityMode::SkyPortals,
            baked_sun_removal: 0.0,
            baked_sun_removal_auto: true,
            baked_sun_removal_contour: false,
            baked_sun_cache: true,
            baked_sun_angular_diameter: -1.0,
            baked_moon_angular_diameter: -1.0,
            baked_sun_aa: 3,
            lightmap_signal: 0,
            sun_receiver_normals: 1,
            sun_terminator: false,
            sky_world_light_isolation: true,
            sky_world_gain_mode: 2,
            sky_world_lighting_strength: 1.0,
            relight_sun_color_mode: 1,
            relight_sky_color_mode: 0,
            relight_sky_color: [1.0; 3],
            baked_live_world_shadows: false,
            baked_sun_shadow_map: true,
            baked_sun_edge_softness: 2.5,
            baked_sun_direct_limit: 0.48,
            baked_indirect_scale: 0.0,
            relight_ambient_auto: true,
            relight_ambient: 0.025,
            baked_indirect_saturation: 1.0,
            baked_indirect_power: 1.0,
            baked_indirect_highlight_preserve: 1.0,
            distance_cull_scale: 0.0,
            sky_fractal_override: false,
            aurora: crate::aurora::Settings::default(),
            sky_backend: 0,
            blue_water_environment: crate::blue_water_environment::Settings::default(),
            ponlai_clouds: false,
            clouds_auto: true,
            weather_wind: Self::DEFAULT_WEATHER_WIND,
            weather_wind_source: WindSource::Automatic,
            wind_visuals: 0.5,
            weather_type: None,
            rain: false,
            rain_intensity: RainIntensity::Rain,
            rain_glass: true,
            rain_surface_beads: 0,
            rain_splash: 1,
            rain_water_ripples: 1,
            snow_drift: 2,
            snow_fog: 1.0,
            snow_ground: 1,
            deep_snow_material: 1,
            snow_weather_light: 1,
            snow_sky_contribution: 1.0,
            snow_ground_color: SNOW_GROUND_COLOR_DEFAULT,
            snow_slope_drift: 1.0,
            snow_melt: 2,
            snow_cloud_color: SNOW_CLOUD_COLOR_DEFAULT,
            acid_rain_color: ACID_RAIN_COLOR_DEFAULT,
            rain_weather_light: true,
            rain_light_grid: true,
            rain_streaks: 1.0,
            rain_fog: 1.0,
            acid_rain_fog: 0.0,
            acid_rain_fumes: true,
            tornado_quality: Default::default(),
            tornado_look: Default::default(),
            thunderstorm: false,
            lightning_rate: 1.0,
            lightning_distance: 0.35,
            lightning_flash: 1.0,
            thunder_volume: 1.0,
            ground_fog: 1.0,
            smoke_dust: SmokeDustLook::default(),
            snow_flake_density: 1.0,
            snow_flake_batch: 1,
            snow_light_strength: 1.0,
            snow_sun_color: SNOW_SUN_COLOR_DEFAULT,
            snow_sun_scale: 1.0,
            snow_sky_color: SNOW_SKY_COLOR_DEFAULT,
            sand: SandWeatherSettings::default(),
            puddle_quality: PuddleQuality::High,
            puddle_scatter: 0.8,
            rain_grade: 0.5,
            rain_fast_post: false,
            rain_water_field: false,
            rain_fast_vertex: false,
            rain_lean_depth: true,
            rain_static_depth: false,
            rain_opaque_depth: false,
            rain_lean_models: false,
            rain_lean_post: false,
            footprints: FootprintMode::ThreeD,
            grass: true,
            grass_precompute: true,
            grass_hybrid_style: false,
            grass_tesseract_style: false,
            grass_clump_style: false,
            grass_quality: crate::grass::MAX_QUALITY,
            grass_burning: true,
            grass_mid_lod: true,
            grass_front_to_back: true,
            contact_shadow_debug: 0,
            ssr_debug: 0,
            ocean: true,
            water_wake: 1,
            water_impact_strength: 1.0,
            vehicle_vortices: 1.0,
            vehicle_vortex_smoke: true,
            vehicle_wing_vapor: false,
            river_settings: crate::river_settings::Settings::default(),
            ocean_settings: crate::ocean::OceanSettings {
                // New promoted water uses lakes.
                backend: 3,
                ..crate::ocean::OceanSettings::default()
            },
            reflection_quality: ReflectionQuality::High,
            reflection_debug: false,
            chromatic_aberration: 0.0,
            vignette: false,
            film_grain_strength: 0.0,
            thermal_vision: 0,
            motion_blur_strength: 0.0,
            depth_of_field_strength: 0.0,
            dof_mode: DofMode::default(),
            crt_scope: CrtScope::Off,
            crt_style: CrtStyle::LottesFast,
            crt_quality: CrtQuality::Fast,
            crt_reference: CrtReferenceResolution::P480,
            crt_mask: CrtMask::GrilleLite,
            crt_scanline: 0.5,
            crt_sharpness: 2.5,
            crt_mask_intensity: 0.5,
            crt_curvature: 0.02,
            crt_corner: 3.0,
            dof_autofocus: true,
            dof_quality: DofQuality::Adaptive,
            color_lut: ColorLutPreset::Off,
            color_lut_strength: 1.0,
            color_grade: Default::default(),
            split_toning: Default::default(),
            gpu_driven: false,
            hiz_occlusion: false,
            entity_ambient_lighting: EntityAmbientLightingMode::default(),
            dynamic_lights: DynamicLightsMode::Off,
            dynamic_light_debug: false,
            promote_fx_lights: 0,
            // No inferred lamp shadows until a source is explicitly selected.
            baked_local_sources: 1,
            promote_shader_glow: 0,
            promote_shader_additive: 0,
            promote_shader_emissive: 0,
            glow_light_estimate: 0,
            rt_samples: 2,
            dynamic_light_falloff: 0,
            rt_trace_rate: 2,
            map_light_simulation: true,
            world_lighting: true,
            vertex_lighting: false,
            lightmap_only: false,
            modern_sabers: 0,
            saber_core_mode: 0,
            flares: 1,
            flare_enhanced_intensity: 0.12,
            flare_enhanced_core: 3.0,
            flare_enhanced_wash: 0.10,
            flare_enhanced_locality: 0.70,
            stage_collapse_extra: false,
            additive_stage_fusion: true,
            bsp_diffuse_lighting: 2,
            world_flares: false,
            saber_flares: true,
            saber_impact_fx: true,
            saber_marks: SaberMarkMode::Legacy,
            pbr: true,
            material_map_debug: 0,
            allow_asset_overrides: false,
            asset_overrides_pbr_only: true,
            gen_normal_maps: 0,
            relief: 1,
            relief_source: 0,
            parallax_scale: 1.0,
            hmm_scale: 1.0,
            hmm: Default::default(),
            hmm_distance: 256.0,
            hmm_fade_distance: 192.0,
            pbr_cubemaps: true,
            deluxe_mapping: true,
            deluxe_specular: 1.0,
            micro_shadows: 0.0,
            emissive_area_lights: 0,
            dynamic_shadows: DynamicShadowsMode::Off,
            enemy_ground_markers: false,
            local_light_shadows: false,
            tinted_glass: false,
            tinted_glass_debug: 0,
            cascaded_shadows: false,
            cull_debug: CullDebugMode::Off,
            planar_reflection_debug: PlanarReflectionDebugMode::Off,
        };
        // The cvar table lives in jka-client-game; it installs the hook that applies
        // every registered video default.
        if let Some(apply) = VIDEO_DEFAULTS_HOOK.get() {
            apply(&mut settings);
        }
        settings
    }
}

// One external HDR setting; the underlying boolean and swapchain request are
// only implementation details. Do not add separately archived cvars for them.
impl VideoSettings {
    pub fn hdr_mode(&self) -> u32 {
        if self.hdr_output != 0 { 2 } else { u32::from(self.hdr) }
    }

    pub fn set_hdr_mode(&mut self, mode: u32) {
        self.hdr = mode != 0;
        self.hdr_output = if mode == 2 { self.hdr_style.min(2) + 1 } else { 0 };
    }

    pub fn set_hdr_style(&mut self, style: u32) {
        self.hdr_style = style.min(2);
        if self.hdr_output != 0 {
            self.hdr_output = self.hdr_style + 1;
        }
    }
}

#[cfg(test)]
mod hdr_mode_tests {
    use super::VideoSettings;
    #[test]
    fn output_is_only_requested_by_full_mode() {
        let mut settings = VideoSettings::default();
        settings.set_hdr_style(2);
        assert_eq!(settings.hdr_output, 0);
        settings.set_hdr_mode(1);
        assert!(settings.hdr);
        assert_eq!(settings.hdr_output, 0);
        settings.set_hdr_mode(2);
        assert_eq!(settings.hdr_output, 3);
        settings.set_hdr_mode(0);
        assert!(!settings.hdr);
        assert_eq!(settings.hdr_output, 0);
    }
}

/// Realistic player foot-contact mark opacity (formerly r_playerContactShadows).
const PLAYER_CONTACT_SHADOW_OPACITY: f32 = 3.0;
/// Blob/contact shadow casters: players, scaled NPCs and scaled vehicles.
const BLOB_SHADOW_NPC_MODE: u8 = 2;

impl VideoSettings {
    /// Reuse the classic mark projector for a smaller ambient-contact shadow.
    /// Keep the contact footprint separate from opacity so multipliers above
    /// one retain the short airborne fade instead of selecting classic Blob mode.
    /// No sun or inferred lamp is needed for this contribution.
    pub fn player_blob_shadow_settings(&self) -> PlayerBlobShadowSettings {
        if self.dynamic_shadows == DynamicShadowsMode::Blob {
            PlayerBlobShadowSettings { opacity: 1.0, contact: false, npc_mode: BLOB_SHADOW_NPC_MODE, enemy_ground_markers: self.enemy_ground_markers }
        } else {
            PlayerBlobShadowSettings {
                // Realistic uses the smaller adaptive contact mark; Off
                // remains completely shadow-free. The render thread weights
                // each mark using the same independent skeletal light list.
                opacity: if self.dynamic_shadows.menu_mode() == DynamicShadowsMode::Realistic {
                    PLAYER_CONTACT_SHADOW_OPACITY
                } else { 0.0 },
                contact: true,
                npc_mode: BLOB_SHADOW_NPC_MODE,
                enemy_ground_markers: self.enemy_ground_markers,
            }
        }
    }
}

impl VideoSettings {
    pub const SUN_LOCK_YAW: u8 = 1;
    pub const SUN_LOCK_PITCH: u8 = 2;
    pub const SUN_LOCK_INTENSITY: u8 = 4;

    /// Baked sun or moon angular diameter in degrees for a stored override (negative: follow size).
    pub fn shadow_diameter(stored: f32, size: f32) -> f32 {
        if stored < 0.0 { (0.53 * size).clamp(0.0, 4.0) } else { stored.min(4.0) }
    }

    /// Sky page position padlock open: the sun and moon are placed by hand.
    pub fn sun_position_unlocked(&self) -> bool {
        let follow = Self::SUN_LOCK_YAW | Self::SUN_LOCK_PITCH;
        self.sun_time_locks & follow != follow || self.blue_water_environment.moon_custom
    }

    /// Sky page time padlock open: the time of day (or the followed clock)
    /// drives the sun and moon. Never open together with the position one;
    /// with both closed the map's sun and moon are used.
    pub fn sun_time_unlocked(&self) -> bool {
        !self.sun_position_unlocked() && self.sky_sun_custom && self.relight_sun_color_mode != 1
    }

    /// 0 Off, 1 Baked (cached), 2 Live.
    pub fn active_relighting_mode(&self) -> u8 {
        if !self.sun_override { 0 } else { self.relighting_mode.clamp(1, 2) }
    }

    /// The relighting mode implied by the shared Baked/Live environment
    /// choice: Baked -> 1, Live -> 2.
    pub fn enabled_relighting_mode(&self) -> u8 {
        if self.environment_mode == 0 { 1 } else { 2 }
    }

    pub fn parse_relighting_mode(value: &str) -> Option<u8> {
        match value.trim().to_ascii_lowercase().as_str() {
            "0" | "off" | "false" => Some(0),
            "1" | "baked" | "on" | "true" => Some(1),
            "2" | "live" | "realtime" | "full" | "fully" | "fullrealtime" | "fullyrealtime" => Some(2),
            _ => None,
        }
    }

    /// Canonical archived AO selection; renderer receives derived flags.
    pub fn ambient_occlusion_mode(&self) -> u8 {
        if self.ssao { return 6; }
        if !self.static_bsp_ao { return 0; }
        if !self.ao_fields { return 1; }
        match self.ao_models {
            AoModels::Full => 2,
            AoModels::CleanProps => 3,
            AoModels::Clean => 4,
            AoModels::LowerLegs => 5,
        }
    }

    pub fn set_ambient_occlusion_mode(&mut self, mode: u8) {
        self.ssao = mode == 6;
        self.static_bsp_ao = matches!(mode, 1..=5);
        self.ao_fields = matches!(mode, 2..=5);
        self.ao_models = match mode {
            3 => AoModels::CleanProps,
            4 => AoModels::Clean,
            5 => AoModels::LowerLegs,
            _ => AoModels::Full,
        };
    }

    /// Baked uses entity cascades plus the static lightmap compositor unless
    /// nearby world casters were explicitly requested; Realtime needs world CSM.
    /// Off/Blob do not force live cascades: the composed baked sun does not
    /// need them since the receiver gates zero-split shadow uniforms.
    pub fn effective_shadow_mode(&self) -> DynamicShadowsMode {
        let baked = self.sun_override && self.active_relighting_mode() < 2;
        if self.dynamic_shadows.menu_mode() == DynamicShadowsMode::Realistic
            && (!baked || self.baked_live_world_shadows) {
            DynamicShadowsMode::Realistic
        } else if self.sun_override {
            if self.active_relighting_mode() >= 2 {
                DynamicShadowsMode::CascadedShadowMaps
            } else if self.dynamic_shadows.menu_mode() != DynamicShadowsMode::Realistic {
                self.dynamic_shadows
            } else {
                DynamicShadowsMode::CascadedShadowMapsEntities
            }
        } else {
            self.dynamic_shadows
        }
    }

    /// Which exact map surface types may add light. The shadow-source mask is
    /// intentionally NOT consulted here: it only selects moving lamp shadows.
    pub fn added_map_light_strengths(&self) -> [u8; 4] {
        if !self.sun_override { return [0; 4]; }
        [self.promote_shader_glow, self.promote_shader_additive,
            self.promote_shader_emissive, self.emissive_area_lights].map(|v| v.min(MAP_LIGHT_GAIN_MAX))
    }

    pub fn added_map_light_sources(&self) -> u32 {
        if !self.sun_override { return 0; }
        let mut mask = 0_u32;
        if self.promote_shader_glow != 0 { mask |= crate::materials::SHADER_LIGHT_GLOW; }
        if self.promote_shader_additive != 0 { mask |= crate::materials::SHADER_LIGHT_ADDITIVE; }
        if self.promote_shader_emissive != 0 { mask |= crate::materials::SHADER_LIGHT_EMISSIVE_COMPANION; }
        if self.emissive_area_lights != 0 { mask |= crate::materials::ADDED_MAP_LIGHT_AUTHORED; }
        mask
    }

    /// Rendering-facing copy: disabling relighting preserves saved edits and
    /// leaves shadow quality, inferred lamp shadow sources and ordinary FX alone.
    /// Runtime sun replacement in the entity lightgrid: on in Realtime modes,
    /// off in Original and Cached relighting.
    pub fn effective_entity_sun_lighting(&self) -> bool {
        self.active_relighting_mode() >= 2
    }

    /// Static sky receiver preparation serves both relit modes.
    /// Live caches only sky visibility/diffuse, not authored or direct lighting.
    pub fn effective_sky_world_bake(&self) -> u8 {
        u8::from(matches!(self.active_relighting_mode(), 1 | 2))
    }

    pub fn effective_relighting(&self) -> Self {
        let mut effective = *self;
        // Baked is the existing rendering path: preserve every saved sun,
        // sky-bake, filtering and nearby-shadow preference. Realtime uses
        // independent sky diffuse with live direct lighting.
        effective.sky_world_lighting_strength = if self.sun_override {
            self.sky_world_lighting_strength.clamp(0.0, 1.0)
        } else { 0.0 };
        if self.active_relighting_mode() == 2 {
            // Do not bake/remove authored sun or lamps. Sky visibility
            // is independent of those controls.
            effective.baked_sun_cache = false;
            effective.baked_sun_removal = 0.0;
            effective.baked_sun_removal_auto = false;
            effective.baked_sun_removal_contour = false;
        }
        if !self.sun_override {
            effective.baked_sun_cache = false;
            effective.sun_lighting = 0.0;
            effective.baked_sun_removal = 0.0;
            effective.baked_sun_removal_auto = false;
            effective.baked_sun_removal_contour = false;
            effective.emissive_area_lights = 0;
        }
        // Residual baked-light grading belongs to Baked only. Render with
        // neutral values in Off/Realtime without overwriting saved edits.
        if self.active_relighting_mode() != 1 {
            effective.baked_indirect_scale = 1.0;
            effective.baked_indirect_saturation = 1.0;
            effective.baked_indirect_power = 1.0;
            effective.baked_indirect_highlight_preserve = 0.0;
        }
        effective
    }
}

#[cfg(test)]
mod relighting_tests {
    use super::*;

    #[test]
    fn environment_mode_is_preserved_when_relighting_is_off() {
        let mut video = VideoSettings::default();
        video.environment_mode = 1;
        assert_eq!(video.active_relighting_mode(), 0);
        assert_eq!(video.environment_mode, 1);
        video.sun_override = true;
        video.relighting_mode = video.enabled_relighting_mode();
        assert_eq!(video.active_relighting_mode(), 2);
        video.sun_override = false;
        assert_eq!(video.active_relighting_mode(), 0);
        assert_eq!(video.environment_mode, 1);
    }

    #[test]
    fn baked_forces_entity_csm_and_live_retains_world_csm() {
        let mut video = VideoSettings::default();
        video.dynamic_shadows = DynamicShadowsMode::Off; // Minimal preset.
        video.sun_override = true;
        video.relighting_mode = 1;
        assert_eq!(video.effective_shadow_mode(), DynamicShadowsMode::Off);
        video.dynamic_shadows = DynamicShadowsMode::Blob;
        assert_eq!(video.effective_shadow_mode(), DynamicShadowsMode::Blob);
        video.dynamic_shadows = DynamicShadowsMode::Realistic;
        assert_eq!(video.effective_shadow_mode(), DynamicShadowsMode::CascadedShadowMapsEntities);
        video.baked_live_world_shadows = true;
        assert_eq!(video.effective_shadow_mode(), DynamicShadowsMode::Realistic);
        video.baked_live_world_shadows = false;
        video.dynamic_shadows = DynamicShadowsMode::Off;
        video.relighting_mode = 2;
        assert_eq!(video.effective_shadow_mode(), DynamicShadowsMode::CascadedShadowMaps);
        video.sun_override = false;
        assert_eq!(video.effective_shadow_mode(), DynamicShadowsMode::Off);
        assert_eq!(video.dynamic_shadows, DynamicShadowsMode::Off);
    }

    #[test]
    fn sky_display_preserves_baked_and_realtime_lighting() {
        for mode in [1, 2] {
            for isolation in [false, true] {
                for cache in [false, true] {
                    let mut video = VideoSettings::default();
                    video.sun_override = true;
                    video.relighting_mode = mode;
                    video.sky_world_light_isolation = isolation;
                    video.baked_sun_cache = cache;
                    video.sky_backend = 2;
                    let reference = video.effective_relighting();
                    let shadows = video.effective_shadow_mode();
                    for backend in [0, 2] {
                        for fast_sky in [0, 1, 7] {
                            video.sky_backend = backend;
                            video.fast_sky = fast_sky;
                            let actual = video.effective_relighting();
                            assert_eq!(actual.baked_sun_cache, reference.baked_sun_cache);
                            assert_eq!(video.effective_sky_world_bake(), reference.effective_sky_world_bake());
                            assert_eq!(actual.sky_world_lighting_strength, reference.sky_world_lighting_strength);
                            assert_eq!(actual.sun_lighting, reference.sun_lighting);
                            assert_eq!(video.effective_entity_sun_lighting(), reference.effective_entity_sun_lighting());
                            assert_eq!(video.effective_shadow_mode(), shadows);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn sources_are_independent_of_lamp_shadow_selection() {
        let mut video = VideoSettings::default();
        video.sun_override = true;
        video.baked_local_sources = 31; // Lamp-shadow sources cannot add illumination.
        assert_eq!(video.added_map_light_sources(), 0);
        video.promote_shader_glow = 1;
        assert_eq!(video.added_map_light_sources(), crate::materials::SHADER_LIGHT_GLOW);
        video.promote_shader_glow = 3;
        assert_eq!(video.added_map_light_sources(), crate::materials::SHADER_LIGHT_GLOW);
        assert_eq!(video.added_map_light_strengths(), [3, 0, 0, 0]);
        video.promote_shader_glow = 0;
        video.emissive_area_lights = 1;
        assert_eq!(video.added_map_light_sources(), crate::materials::ADDED_MAP_LIGHT_AUTHORED);
        video.sun_override = false;
        assert_eq!(video.added_map_light_sources(), 0);
        assert!(video.effective_relighting().map_light_simulation);
    }

    #[test]
    fn relighting_gate_preserves_edits_and_original_shadow_sources() {
        let mut saved = VideoSettings::default();
        saved.sun_lighting = 1.0;
        saved.baked_sun_removal = 0.8;
        saved.baked_indirect_scale = 0.4;
        saved.baked_indirect_saturation = 0.3;
        saved.baked_indirect_power = 2.5;
        saved.baked_indirect_highlight_preserve = 0.7;
        saved.promote_shader_glow = 1;
        saved.emissive_area_lights = 1;
        saved.map_light_simulation = true;
        saved.baked_local_sources = 31;
        saved.dynamic_shadows = DynamicShadowsMode::CascadedShadowMapsEntities;
        assert_eq!(saved.effective_shadow_mode(), DynamicShadowsMode::Realistic);
        let off = saved.effective_relighting();
        assert!(off.sun_lighting == 0.0 && !saved.effective_entity_sun_lighting());
        assert_eq!(off.baked_sun_removal, 0.0);
        assert_eq!((off.baked_indirect_scale, off.baked_indirect_saturation, off.baked_indirect_power), (1.0, 1.0, 1.0));
        assert_eq!(off.baked_indirect_highlight_preserve, 0.0);
        assert_eq!(off.emissive_area_lights, 0);
        assert_eq!(off.added_map_light_sources(), 0);
        assert!(off.map_light_simulation, "source .map previews must not depend on relighting");
        assert_eq!(off.baked_local_sources, 31);
        assert_eq!(off.dynamic_shadows, saved.dynamic_shadows);
        assert_eq!(off.promote_fx_lights, saved.promote_fx_lights);
        saved.sun_override = true;
        assert_eq!(saved.effective_shadow_mode(), DynamicShadowsMode::Realistic);
        let on = saved.effective_relighting();
        assert!(on.sun_lighting > 0.0 && on.emissive_area_lights != 0 && on.map_light_simulation);
        assert_eq!(on.added_map_light_sources(), crate::materials::SHADER_LIGHT_GLOW | crate::materials::ADDED_MAP_LIGHT_AUTHORED);
        assert_eq!(on.baked_sun_removal, 0.8);
        assert_eq!((on.baked_indirect_scale, on.baked_indirect_saturation, on.baked_indirect_power), (0.4, 0.3, 2.5));
        assert_eq!(on.baked_indirect_highlight_preserve, 0.7);
    }
}

#[cfg(test)]
mod jk2mv_overbright_tests {
    use super::VideoSettings;

    #[test]
    fn auto_jk2_preserves_bsp_lighting_bytes_at_both_output_bit_values() {
        let mut settings = VideoSettings::default();
        settings.map_overbright_bits = 2; // auto
        settings.overbright_bits = 0;
        assert_eq!(settings.effective_map_overbright_bits(true), 0);
        settings.overbright_bits = 1;
        assert_eq!(settings.effective_map_overbright_bits(true), 1);
        settings.overbright_bits = 2; // auto (JK2)
        assert_eq!(settings.effective_map_overbright_bits(true), 1);
        assert_eq!(settings.effective_map_overbright_bits(false), 0);
    }

    #[test]
    fn user_map_override_still_uses_openjk_range() {
        let mut settings = VideoSettings::default();
        settings.map_overbright_bits = 1;
        settings.overbright_bits = 0;
        assert_eq!(settings.effective_map_overbright_bits(true), 1);
    }
}

/// Supported r_staticBspAoTexel values (world units per AO atlas texel).
pub const STATIC_BSP_AO_TEXELS: [u32; 4] = [1, 2, 4, 8];

/// Nearest supported AO atlas texel size.
pub fn static_bsp_ao_texel_value(value: u32) -> u32 {
    *STATIC_BSP_AO_TEXELS.iter().min_by_key(|&&v| v.abs_diff(value)).unwrap_or(&4)
}

/// `r_snowGroundColor` default: white with a little blue.
/// The neutral fog a map without its own fog gets.
pub const FOG_COLOR_DEFAULT: [f32; 3] = [0.767, 0.809, 0.854];
pub const SNOW_GROUND_COLOR_DEFAULT: [f32; 3] = [0.62, 0.66, 0.72];
/// MI_Snow_Composite Color 1, the UE snow color (`r_snowGroundColor` preset).
pub const SNOW_GROUND_COLOR_UE: [f32; 3] = [0.330083, 0.578744, 0.708333];
/// `r_acidRainColor` default: a yellow-green, brighter than the stock drops.
pub const ACID_RAIN_COLOR_DEFAULT: [f32; 3] = [0.45, 0.85, 0.12];
/// The retail `acidrain` cloud colour (`r_acidRainColor` preset).
pub const ACID_RAIN_COLOR_STOCK: [f32; 3] = [0.34, 0.70, 0.34];
/// `r_snowCloudColor` default: the snow ground default's hue at full brightness.
pub const SNOW_CLOUD_COLOR_DEFAULT: [f32; 3] = [0.86, 0.92, 1.0];
/// MI_HVOL_SIM_trail4_gray Albedo after HV SampleAlbedo saturation: the UE cyan
/// (`r_snowCloudColor` preset).
pub const SNOW_CLOUD_COLOR_UE: [f32; 3] = [0.727633, 1.0, 1.0];
/// `r_snowSunColor` default: the Snow level's "Light Source" DirectionalLight
/// colour 203/231/255, linear.
pub const SNOW_SUN_COLOR_DEFAULT: [f32; 3] = [0.597, 0.799, 1.0];
/// `r_snowSkyColor` default: the UE Snow level's blue sky light (the Sky page preset).
pub const SNOW_SKY_COLOR_DEFAULT: [f32; 3] = [0.5, 0.75, 1.0];
/// `r_sandColor` default: MI_Sand_Composite's undisturbed sand colour.
pub const SAND_COLOR_DEFAULT: [f32; 3] = [0.46, 0.253, 0.127];
/// `r_sandSunColor` default: the Sand level's white DirectionalLight.
pub const SAND_SUN_COLOR_DEFAULT: [f32; 3] = [1.0; 3];
/// `r_sandSkyColor` default: the snow sky color with red and blue swapped, a sandy tint
/// for Weather light (user choice; the UE level's sky light is bluish).
pub const SAND_SKY_COLOR_DEFAULT: [f32; 3] = [1.0, 0.75, 0.5];

/// Applies the registered cvar defaults to a fresh `VideoSettings`. Installed once at startup.
pub static VIDEO_DEFAULTS_HOOK: std::sync::OnceLock<fn(&mut VideoSettings)> = std::sync::OnceLock::new();
