//! ui module facade. Implementations are grouped by responsibility.
// Retain the existing facade API, including entry points used by external callers or tests.
#[allow(unused_imports)]
pub use console::{
    console_help_rect, console_suggest_chip_rect, console_suggest_geometry, ConsoleSuggestGeometry,
};
use hud::draw::HUD_VALUE;
#[allow(unused_imports)]
pub use hud::layout::HudAnchor;
#[allow(unused_imports)]
pub use hud::movement::{FORCE_ICON_NAMES, FORCE_EXTENSION_ICON_NAMES, FORCE_POWER_INTERNAL_NAMES, FORCE_POWER_NAMES, FORCE_POWER_SIDES, FORCE_POWER_SORTED};
#[allow(unused_imports)]
pub use text::ProportionalGlyph;
pub use text::UnicodeFallbackScope;
pub use chat_emoji::{ChatEmojiAtlas, ChatEmojiCell, tayst_emoji_trigger};
pub use text::{color_code, console_character_cells, console_column_offset};
pub mod chat;
pub mod chat_emoji;
pub mod compose;
pub mod studio_race;
pub use studio_race::{StudioRaceUi,StudioRaceRunnerUi};
pub use hud::siege::{append_mp_timer_image, load_mp_timer};
pub use hud::scores::ImageEdgeMask;
/// Register only the stock artwork matching the active game protocol.
/// Never mount both JK2 and JKA HUD names in a single native image atlas.
pub use hud::jk2_retail::jk2_ammo_index;

/// Resolve a read-only native HUD atlas cell. Extensions reference category +
/// game ID, never duplicated qpaths or extension-image atlas slots. The JK2
/// atlas already resolves presented weapon/holdable IDs to native JK2 art.
pub fn native_hud_icon_index(category: &str, id: i64) -> Option<usize> {
    use hud::movement::{
        ICON_FORCE_BASE, ICON_INVENTORY_BASE, ICON_WEAPON_BASE,
        ICON_WEAPON_NO_AMMO_BASE, ICON_WEAPON_STAFF, ICON_WEAPON_DUAL,
        ICON_RAGE_RECOVERY, FORCE_ICON_NAMES, INVENTORY_ICON_NAMES,
        WEAPON_ICON_NAMES,
    };
    let id = usize::try_from(id).ok()?;
    match category {
        "force" if id < FORCE_ICON_NAMES.len() => Some(ICON_FORCE_BASE + id),
        "weapon" if id > 0 && id < WEAPON_ICON_NAMES.len() => Some(ICON_WEAPON_BASE + id),
        "weapon_no_ammo" if id > 0 && id < WEAPON_ICON_NAMES.len() => Some(ICON_WEAPON_NO_AMMO_BASE + id),
        "inventory" if id > 0 && id < INVENTORY_ICON_NAMES.len() => Some(ICON_INVENTORY_BASE + id),
        "saber_staff" if id == 3 => Some(ICON_WEAPON_STAFF),
        "saber_dual" if id == 3 => Some(ICON_WEAPON_DUAL),
        "rage_recovery" if id == 8 => Some(ICON_RAGE_RECOVERY),
        _ => None,
    }
}

pub fn append_jk2_ctf_images(images: &mut Vec<String>) {
    hud::jk2_retail::append_jk2_ctf_images(images);
}
pub fn append_flag_status_images(images: &mut Vec<String>) {
    hud::jk2_retail::append_flag_status_images(images);
}

pub use hud::powerups::append_powerup_images;

/// Shared Raven flag media, used by the native JK2 HUD, Siege scoreboard and
/// broadcast spectator player cards. These are real game shaders, not drawn art.
pub use hud::jk2_retail::{flag_carrier_icon, flag_status_icon};
pub use broadcast::append_broadcast_flag_images;

pub fn append_vehicle_hud_images(images: &mut Vec<String>, hud: Option<&VehicleHudState>) {
    hud::vehicle::append_vehicle_hud_images(images, hud);
}
pub fn append_native_hud_images(images: &mut Vec<String>, style: u8, jk2_mode: bool) {
    if jk2_mode {
        hud::jk2_retail::append_jk2_hud_images(images, style);
    } else {
        hud::retail::append_retail_hud_images(images, style);
    }
}
pub use studio_race::leaderboard_bounds;
pub mod ttf_font;
pub use ttf_font::{
    system_font_dirs, list_system_fonts, rasterize as rasterize_ttf_font, UnicodeFallbackFont,
    UnicodeGlyphBitmap, rasterize_unicode_glyph, studio_default_system_fonts, STUDIO_FONT_CLASSIC,
    STUDIO_PACKAGED_FONTS, load_unicode_font, is_emoji_candidate,
};
pub use studio_race::draw_labels as draw_studio_labels;
pub mod studio_race_map;
pub use studio_race_map::{StudioRaceMap, MAX_MAP_TRIANGLES};
pub mod console;
pub mod demo;
pub mod demo_browser;
pub mod servers;
pub mod kit;
pub mod color_picker;
pub mod shader_remap;
pub mod settings_page;
pub mod profile_page;
pub mod settings_downloads;
pub mod settings_packages;
pub mod menu_bar;
pub mod asset_mapping;
pub mod frametime_graph;
pub use frametime_graph::{build_frame_time_graph_vertices, frame_graph_columns, FrameGraphSummary, SceneOverdraw};
pub mod perf_overlay;
pub use perf_overlay::ColumnInputs;
use perf_overlay::{build_perf_column, perf_column_rect};
pub mod tile_cost;
pub use tile_cost::{build_tile_cost_vertices, TileCostView};
pub mod diagnostics;
pub mod geometry;
pub mod combat_effects;
pub use combat_effects::{build_combat_hud_vertices, build_lead_indicator_vertices, UiZoomScope, UiRocketLock};
pub mod hud;
pub mod movement_components;
pub mod inspector;
pub mod loading;
pub mod update_notice;
pub mod fishing;
pub mod loading_layout;
pub mod scoreboard;
pub mod broadcast;
pub use broadcast::strip_colors as strip_legacy_label_colors;
pub mod broadcast_map;
pub use broadcast_map::{BroadcastMinimap, MinimapHandle, MAX_RADAR_EDGES, MAX_RADAR_TRIANGLES};
pub mod flex;
pub mod glyphs;
pub mod killfeed;
pub mod chat_dock;
pub use chat_dock::{composer_field as dock_chat_composer_field, tab_row as chat_tab_row};
pub use hud::layout::chat_hud_point;
pub use killfeed::{KillfeedSettings, KillfeedStyle, UiKillfeed, UiKillfeedEntry};
pub mod settings;
pub mod text;
use chat::{
    build_chat_history, build_chat_input, build_console_notify, KEY_ATLAS_ROWS, KEY_TEXTURE_SOURCE,
};
pub use chat::{KEY_ART_SIZE, KEY_ATLAS_COLUMNS, MOVEMENT_KEY_ART};
pub use compose::{gameplay_hud_visible, build_depth_meter_vertices};
pub use compose::{
    build_dynamic_static_vertices, build_movement_vertices, build_perf_overlay_vertices, build_transient_vertices,
    build_vertices,
};
pub use console::console_scrollbar;
use console::{build_console, rect_gradient, with_alpha, CONSOLE_CHAR_HEIGHT, CONSOLE_CHAR_WIDTH};
pub use console::{
    console_help_hit, console_input_hit, console_input_x_to_column,
    console_suggest_chip_hit, console_suggest_detail_line_count,
    console_suggest_first_visible,
    console_suggest_hit, console_text_hit, console_visible_line_capacity, console_wrap_columns,
};
use demo::build_demo_timeline;
use diagnostics::{build_fps_simple, build_reflection_debug_legend};
use geometry::{disc, glyph_quad, glyph_quad_sized, rect, rect_outline, textured_rect_with_source};
#[cfg(test)]
use hud::crosshair::build_crosshair;
pub use hud::crosshair::build_crosshair_vertices;
use hud::crosshair::{build_crosshair_name, build_force_select, hud_line};
use hud::weapons::build_weapon_select;
use hud::inventory::build_inventory_select;
use hud::draw::{
    build_hud, lighten, CHATBOX_CUTOFF, CHATBOX_FONT_HEIGHT, CHATBOX_FONT_SCALE, CHATBOX_Y,
};
use hud::layout::draw_placed;
use hud::extensions::build_extension_hud;
pub use hud::extensions::hud_element_replaced;
pub use hud::extensions::{EXT_IMAGE_TEXTURE_SOURCE, EXT_IMAGE_SHADER_SOURCE_BASE, EXT_USER_SHADER_SOURCE_BASE};
pub use hud::layout::{
    hud_element_rect, HudElementId, HudElementLayout, HudLayout, HudRect, HudRectContext,
};
pub use hud::layout::{enemy_info_icon_rect, hud_stock_rect, hud_offset_to_pixels, hud_pixel_delta_to_offset, snap_hud_neighbor_size, snap_hud_rect_position, snap_hud_scale_to_grid, snap_hud_dimensions_scale};
pub use hud::movement::visible_jka_chars;
use hud::movement::{
    build_lagometer, build_movement_keys, build_race_timer, build_speedometer, build_strafe_helper,
    center_print_layout, icon_cell_uv, movement_keys_origin, ICON_CROSSHAIR_BASE, ICON_FORCE_BASE,
    TEAM_ICON_TEXTURE_SOURCE,
};
pub use hud::movement::{icon_name, ICON_NAMES, TEAM_ICON_CELL, TEAM_ICON_COLUMNS};
pub(in crate::ui) use hud::movement::{ICON_TEXTURE_SOURCE, ICON_WEAPON_BASE};
/// Native-resolution enemy model icon; resolved at its HUD painter position.
pub const ENEMY_INFO_SHADER_SOURCE: f32 = 512.0;
pub const ICON_SHADER_SOURCE_BASE: f32 = hud::movement::ICON_SHADER_SOURCE_BASE;
pub use hud::movement::{ICON_WEAPON_NO_AMMO_BASE, ICON_WEAPON_STAFF, ICON_INVENTORY_BASE};
use hud::notices::{build_center_print, build_follow_indicator, build_vote};
use hud::scores::{build_enemy_info, build_game_timer, build_hud_score, build_mini_scores};
use hud::siege::build_siege_hud;
use hud::team::{build_prediction_debug, build_team_overlay, player_icon_atlas_cell};
use inspector::surface_inspector_frame;
use loading::{build_loading_modal, build_loading_screen, build_progress_hud, build_splash_background};
use scoreboard::build_scoreboard;
pub use scoreboard::{
    grab_scrollbar as scoreboard_grab_scrollbar, hit_test as scoreboard_hit_test,
    max_scroll as scoreboard_max_scroll,
};
pub use settings::environment::{
    CloudRenderResolution, CloudType, FogMode, FootprintMode, PuddleQuality, RainIntensity,
    SaberMarkMode, CLOUD_HEIGHT_MAX, CLOUD_HEIGHT_MIN, CLOUD_ROW_AERIAL, CLOUD_ROW_BASE_VARIATION,
    CLOUD_ROW_EMPTY_SKIP, CLOUD_ROW_HISTORY_BLEND, CLOUD_ROW_HISTORY_DEPTH_REJECT,
    CLOUD_ROW_MOTION_REJECT, CLOUD_ROW_SHAPE_EVOLUTION, CLOUD_ROW_SHEAR, CLOUD_ROW_SIZE,
    CLOUD_ROW_SKY_AMBIENT, CLOUD_ROW_TEMPORAL_DEPTH_FIX, CLOUD_ROW_TERRAIN_INTERACTION,
    CLOUD_ROW_THICKNESS_VARIATION, CLOUD_THICKNESS_MAX, CLOUD_THICKNESS_MIN, ENV_ROW_CLOUDS,
    ENV_ROW_CLOUD_COVERAGE, ENV_ROW_CLOUD_HEIGHT, ENV_ROW_CLOUD_QUALITY,
    ENV_ROW_CLOUD_RENDER_RESOLUTION, ENV_ROW_CLOUD_SHADOWS, ENV_ROW_CLOUD_TEMPORAL,
    ENV_ROW_CLOUD_THICKNESS, ENV_ROW_CLOUD_TUNING, ENV_ROW_CLOUD_TYPE, ENV_ROW_FOG_MODE,
    ENV_ROW_FOG_STRENGTH, ENV_ROW_BLUE_SKY_AERIAL, ENV_ROW_FOOTPRINTS, ENV_ROW_PUDDLE_SCATTER, ENV_ROW_PUDDLE_WATER,
    ENV_ROW_RAIN, ENV_ROW_RAIN_FAST_POST, ENV_ROW_RAIN_FAST_VERTEX, ENV_ROW_RAIN_GLASS,
    ENV_ROW_RAIN_GRADE, ENV_ROW_RAIN_INTENSITY, ENV_ROW_RAIN_LEAN_DEPTH,
    ENV_ROW_RAIN_LEAN_MODELS, ENV_ROW_RAIN_LEAN_POST, ENV_ROW_RAIN_OPAQUE_DEPTH,
    ENV_ROW_RAIN_STATIC_DEPTH, ENV_ROW_RAIN_WATER_FIELD,
    ENV_ROW_WIND_VISUALS,
    MAX_FOG_STRENGTH,
    VIDEO_ROW_FILM_GRAIN,
};
pub use settings::rendering::{
    VIDEO_ROW_PATCH_SUBDIVISIONS, VIDEO_ROW_PATCH_LOD_ERROR,
    VIDEO_ROW_DRAW_CURVES, VIDEO_ROW_MODEL_LOD_SCALE,
    ColorLutPreset, CrtMask, CrtQuality, CrtReferenceResolution, CrtScope, CrtStyle, CullDebugMode,
    DlssMode, DlssModel, DofMode, DofQuality, DynamicLightsMode, AoModels, GlowMode,
    DynamicShadowsMode, EntityAmbientLightingMode, FullscreenMode,
    FxGeometryMode, Ghoul2BatchMode, Ghoul2SkinningMode, InlineTransformMode, PlanarReflectionDebugMode,
    PlanarReflectionMode, PvsMode, ReflectionQuality, RendererBackend, SunVisibilityMode,
    TextureFilter, VsyncMode, ENV_ROW_BAKED_SUN_REMOVAL, ENV_ROW_GRASS, ENV_ROW_OCEAN,
    ENV_ROW_OCEAN_SETTINGS, ENV_ROW_SUN_COLOR, ENV_ROW_SUN_INTENSITY, ENV_ROW_SUN_PITCH,
    ENV_ROW_SUN_SOURCE, ENV_ROW_SUN_VISIBILITY, ENV_ROW_SUN_YAW, ENV_ROW_VID_RESTART,
    ENV_ROW_WEATHER_DIRECTION_VARIATION, ENV_ROW_WEATHER_GUST_STRENGTH,
    ENV_ROW_WEATHER_WIND_DIRECTION, ENV_ROW_WEATHER_WIND_SPEED, MAX_DISTANCE_CULL_SCALE,
    SUN_INTENSITY_MAX, VIDEO_ROW_AMBIENT_OCCLUSION, VIDEO_ROW_ANTI_ALIASING,
    VIDEO_ROW_ASSET_OVERRIDES, VIDEO_ROW_AUTO_EXPOSURE, VIDEO_ROW_BAKED_AO_CURRENT_CELL,
    VIDEO_ROW_BAKED_AO_RANGE, VIDEO_ROW_BAKED_AO_RESOLUTION, VIDEO_ROW_BAKED_AO_SAMPLES,
    VIDEO_ROW_GLOW, VIDEO_ROW_BRIGHTNESS,
    VIDEO_ROW_CHROMATIC_ABERRATION, VIDEO_ROW_COLOR_LUT, VIDEO_ROW_CONTACT_SHADOWS,
    VIDEO_ROW_CULL_DEBUG, VIDEO_ROW_DELUXE_MAPPING, VIDEO_ROW_DELUXE_SPECULAR,
    VIDEO_ROW_DEPTH_OF_FIELD, VIDEO_ROW_DETAIL_TEXTURES, VIDEO_ROW_DEVELOPER_TOOLS,
    VIDEO_ROW_DISTANCE_CULL, VIDEO_ROW_DLIGHT_BRIGHTNESS, VIDEO_ROW_DOF_AUTOFOCUS,
    VIDEO_ROW_DOF_QUALITY, VIDEO_ROW_DOF_MODE, VIDEO_ROW_DRAW_CLIP_BRUSHES, VIDEO_ROW_DRAW_ENTITIES,
    VIDEO_ROW_DRAW_FPS, VIDEO_ROW_DRAW_MAP_MODELS, VIDEO_ROW_DRAW_SLICKS, VIDEO_ROW_DRAW_TRIGGERS,
    VIDEO_ROW_DYNAMIC_LIGHTS, VIDEO_ROW_DYNAMIC_LIGHT_DEBUG, VIDEO_ROW_DYNAMIC_SHADOWS,
    VIDEO_ROW_EMISSIVE_AREA_LIGHTS, VIDEO_ROW_PROMOTE_FX_LIGHTS,
    VIDEO_ROW_PROMOTE_SHADER_ADDITIVE, VIDEO_ROW_PROMOTE_SHADER_EMISSIVE, VIDEO_ROW_GLOW_LIGHT_ESTIMATE,
    VIDEO_ROW_PROMOTE_SHADER_GLOW,
    VIDEO_ROW_BAKED_LOCAL_GLOW, VIDEO_ROW_BAKED_LOCAL_ADDITIVE, VIDEO_ROW_BAKED_LOCAL_EMISSIVE, VIDEO_ROW_BAKED_LOCAL_SURFACELIGHT, VIDEO_ROW_BAKED_LOCAL_FX, VIDEO_ROW_BAKED_LOCAL_FLARES,
    VIDEO_ROW_ENTITY_AMBIENT_LIGHTING, VIDEO_ROW_FLARES,
    VIDEO_ROW_FLOAT_LIGHTMAP, VIDEO_ROW_FPS_CAP, VIDEO_ROW_FULLSCREEN, VIDEO_ROW_FX_FPS,
    VIDEO_ROW_FX_FPS_SCOPE, VIDEO_ROW_FX_FPS_GAME, VIDEO_ROW_FX_GEOMETRY, VIDEO_ROW_FX_LOD, VIDEO_ROW_FX_PHYSICS,
    VIDEO_ROW_FX_ZERO_ALPHA_DISCARD, VIDEO_ROW_GEN_NORMAL_MAPS, VIDEO_ROW_GHOUL2_BATCH_DRAWS,
    VIDEO_ROW_GHOUL2_EARLY_CULL, VIDEO_ROW_GHOUL2_LOD_BIAS, VIDEO_ROW_GHOUL2_SKINNING,
    VIDEO_ROW_GPU_DRIVEN, VIDEO_ROW_GPU_TIMINGS, VIDEO_ROW_HALATION, VIDEO_ROW_HDR, VIDEO_ROW_HIZ,
    VIDEO_ROW_LIGHTMAP_ONLY, VIDEO_ROW_LOCAL_LIGHT_SHADOWS, VIDEO_ROW_LUT_STRENGTH,
    VIDEO_ROW_MAP_LIGHT_SIMULATION, VIDEO_ROW_MAX_FRAME_LATENCY, VIDEO_ROW_MODEL_BRIGHTNESS,
    VIDEO_ROW_MODERN_SABERS, VIDEO_ROW_SABER_CORE_MODE, VIDEO_ROW_MOTION_BLUR, VIDEO_ROW_PBR, VIDEO_ROW_PBR_CUBEMAPS, VIDEO_ROW_POM, VIDEO_ROW_PERF_TRACE,
    VIDEO_ROW_PICMIP, VIDEO_ROW_PLANAR_REFLECTIONS,
    VIDEO_ROW_PLANAR_REFLECTION_DEBUG, VIDEO_ROW_PVS, VIDEO_ROW_QUALITY_PRESET,
    VIDEO_ROW_RENDERER_VERBOSE, VIDEO_ROW_RENDER_BACKEND, VIDEO_ROW_GPU_ADAPTER, VIDEO_ROW_RESOLUTION,
    VIDEO_ROW_SABER_FLARES, VIDEO_ROW_SABER_IMPACT_FX, VIDEO_ROW_SABER_MARKS, VIDEO_ROW_SSR, VIDEO_ROW_TEXTURE_COMPRESSION, VIDEO_ROW_TEXTURE_FILTER,
    VIDEO_ROW_TONE_MAPPING, VIDEO_ROW_VERTEX_LIGHTING, VIDEO_ROW_VID_RESTART, VIDEO_ROW_VIGNETTE,
    VIDEO_ROW_CRT_SCOPE, VIDEO_ROW_CRT_STYLE, VIDEO_ROW_CRT_QUALITY, VIDEO_ROW_CRT_REFERENCE, VIDEO_ROW_CRT_MASK,
    VIDEO_ROW_CRT_SCANLINE, VIDEO_ROW_CRT_SHARPNESS, VIDEO_ROW_CRT_MASK_INTENSITY,
    VIDEO_ROW_CRT_CURVATURE, VIDEO_ROW_CRT_CORNER,
    VIDEO_ROW_VSYNC, VIDEO_ROW_WIREFRAME, VIDEO_ROW_WORLD_LIGHTING,
};
pub use settings::video::{
    static_bsp_ao_texel_value, PlayerBlobShadowSettings, VideoSettings, STATIC_BSP_AO_TEXELS,
};
pub use settings::video::{ACID_RAIN_COLOR_DEFAULT, ACID_RAIN_COLOR_STOCK, FOG_COLOR_DEFAULT, MAP_LIGHT_GAINS, MAP_LIGHT_GAIN_LABELS, OPENJK_R_MODES, SNOW_CLOUD_COLOR_DEFAULT, SNOW_CLOUD_COLOR_UE, SNOW_SKY_COLOR_DEFAULT, SNOW_SUN_COLOR_DEFAULT, SNOW_GROUND_COLOR_DEFAULT, SNOW_GROUND_COLOR_UE, SAND_COLOR_DEFAULT, SAND_SKY_COLOR_DEFAULT, SAND_SUN_COLOR_DEFAULT, SLOPE_DRIFT_MAX, GROUND_FOG_MAX, SandWeatherSettings, SmokeDustLook};
pub use text::{
    build_world_player_label_vertices, fallback_font_rgba, parse_fontdat, ProportionalFont,
    UiVertex,
};
use text::{
    color_escape, console_text, fixed_charset_text, proportional_text_uniform, text,
    truncate_jka_text, wrap_proportional_text,
};

use bytemuck::{Pod, Zeroable};

pub use jka_render_core::draw::wireframe;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlayMode {
    None,
    Chat,
    Console,
    Video,
    Game,
    Vgs,
    HudEdit,
    /// The in-game third-person camera editor (Setup -> Camera -> Adjust).
    CameraEdit,
    MapEdit,
    EntityGraph,
    /// The `/trace` results menu: a clickable list of everything traced this
    /// session, with a full-info inspector and solo-server actions.
    Trace,
    /// `/dev`: mouse-driven wheel for developer tooling, rendered over the live scene.
    DevRadial,
    /// The asset picker for the client-only world MD3 placement tool.
    ModelPicker,
    /// Picker for BSP inline submodels (`*N`) in the loaded world.
    BmodelPicker,
    /// Import/export full BSP entity replacement .ent files.
    MapMods,
    /// `/emote`: two-tier relative-mouse wheel for taunts and mod emotes.
    EmoteRadial,
    /// `/forcewheel`: release-to-pick Force power wheel.
    ForceRadial,
    /// Searchable map-material remap editor, also linked from Trace.
    ShaderRemap,
    /// Loaded/live jaPRO strafe trails and asynchronous trail-file browser.
    StrafeTrails,
    /// Remote/local race demo browser and synchronized visual ghosts.
    RaceGhosts,
    /// Persistent map-scoped teleport bookmarks.
    Telemarks,
    /// Session-only fishing catch and sling management.
    FishInventory,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ChatMode {
    #[default]
    Global,
    Team,
    /// A recipient captured when `messagemode3` is opened (TaystJK chat_playerNum).
    Direct(u8),
}

/// `cg_chat*` presentation settings for the DinurdoJK chat box.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ChatFont {
    Classic = 0,
    Jura = 1,
    Modern = 2,
}

impl ChatFont {
    pub fn from_index(value: i32) -> Self {
        match value { 1 => Self::Jura, 2 => Self::Modern, _ => Self::Classic }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChatSettings {
    /// 0 = classic top bar; 1 = docked. 2 is retained for old saved configs.
    pub style: u8,
    /// None migrates the font from an old combined style setting.
    pub font_override: Option<ChatFont>,
    /// Messages shown at full strength while typing.
    pub history_lines: u8,
    /// TaystJK gfx/emoji PNG named/symbolic shortcuts; Unicode remains independent.
    pub emojis: bool,
    /// Seconds a message stays on screen before it fades.
    pub fade_time: f32,
    /// Seconds a message is kept for the typing view.
    pub history_time: f32,
    /// Silence chat sounds this many seconds after you attack (0 = never).
    pub mute_after_attack: f32,
}

impl ChatSettings {
    pub fn docked(&self) -> bool { self.style != 0 }
    pub fn font(&self) -> ChatFont {
        self.font_override.unwrap_or(if self.style == 1 { ChatFont::Modern } else { ChatFont::Classic })
    }
    pub fn set_style(&mut self, style: u8) {
        self.font_override = Some(if style == 2 { ChatFont::Classic } else { self.font() });
        self.style = u8::from(style != 0);
    }
}

impl Default for ChatSettings {
    fn default() -> Self {
        Self { style: 2, font_override: None, history_lines: 8, emojis: true, fade_time: 10.0, history_time: 120.0, mute_after_attack: 2.0 }
    }
}

/// Animation state of the docked typing field, recomputed while it moves.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct UiChatAnim {
    /// 0 closed .. 1 fully open (eased).
    pub open: f32,
    /// Milliseconds since the last text edit or caret movement.
    pub idle_ms: u32,
    /// Caret blink phase.
    pub caret: bool,
    /// Free mouse cursor in physical pixels: a marked chat line under it
    /// shows its received text. Local presentation only; the stream
    /// snapshot never carries it (`streamer::strip_local_only`).
    pub pointer: Option<[f32; 2]>,
}

/// `UiChatLine::flags`: the chat filter changed or withheld this message.
pub const CHAT_FLAG_CENSORED: u8 = 1;
/// `UiChatLine::flags`: this line shows a translation.
pub const CHAT_FLAG_TRANSLATED: u8 = 2;

#[derive(Debug, Clone, Default)]
pub struct UiChatLine {
    pub text: String,
    pub alpha: f32,
    /// 0 just arrived .. 1 settled; drives the slide-in.
    pub enter: f32,
    /// Received as `tchat` / `ltchat`, not guessed from the rendered text.
    pub team: bool,
    /// `CHAT_FLAG_*` marks drawn before the sender's name.
    pub flags: u8,
    /// The line as received, shown while the cursor rests on it. Local
    /// presentation only: removed from the stream snapshot before drawing.
    pub original: Option<String>,
}

/// Classic idTech/OpenJK console notify line: a recent console print promoted
/// temporarily over the top-left of gameplay (TaystJK `Con_DrawNotify`).
#[derive(Debug, Clone)]
pub struct UiConsoleNotifyLine {
    pub text: String,
    pub team: bool,
}

#[derive(Debug, Clone)]
pub struct UiCenterPrint {
    pub text: String,
    pub alpha: f32,
    /// Legacy CGame virtual-screen Y as a 0..1 screen-height fraction.
    pub y_fraction: f32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UiScoreEntry {
    pub client: i32,
    pub name: String,
    pub score: i32,
    /// `score_t.powerups`; CTF and Siege use the flag bits for the carrier marker.
    pub powerups: i32,
    pub captures: i32,
    pub assists: i32,
    pub defends: i32,
    pub deaths: Option<i32>,
    pub ping: i32,
    pub time: i32,
    pub team: i32,
    /// Current CS_PLAYERS `siegeclass` for native Siege scoreboard presentation.
    pub siege_class: String,
    /// Local cell within `UiScoreboard::icon_paths`. In Siege this is
    /// the carried flag icon first, otherwise the authored class_shader.
    pub siege_icon: Option<u16>,
    /// Client-side heuristic: this spectator has mirrored the local player's
    /// changing ping for three consecutive distinct samples, which is how
    /// legacy JKA follow spectators can reveal their likely target.
    pub spectating_you: bool,
    /// DinurdoJK client-side mute: chat from this client is dropped locally.
    pub muted: bool,
    /// Effective auto-translation state; None hides the checkbox (own player,
    /// translation disabled, or non-live scoreboard).
    pub translate_checked: Option<bool>,
    /// User-selected source-language hint (ISO 639-1), not detected language.
    /// None means Auto-detect and has no scoreboard label.
    pub translate_source: Option<&'static str>,
    /// Current score leader; gets the crown over their name.
    pub crowned: bool,
    /// `model/skin`, for the avatar (`AvatarAtlas`).
    pub model: String,
    /// What the game draws when `model` is not installed (kyle or jan), whose
    /// icon stands in, dimmed, as CG_LoadClientInfo's fallback does.
    pub model_fallback: String,
    /// Viewer's head-to-head against this player: (you killed them, they killed you).
    pub h2h: Option<(u16, u16)>,
    /// Server-counted `scores` fields: accuracy percent, Excellent awards
    /// (two kills within three seconds) and stun-baton kills.
    pub accuracy: i32,
    pub excellent: i32,
    pub gauntlet: i32,
    /// Server-reported perfect award (rank 0 without a death).
    pub perfect: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BroadcastVitals {
    pub health: Option<i32>,
    /// `STAT_MAX_HEALTH`; the health fill is scaled against it.
    pub max_health: Option<i32>,
    pub armor: Option<i32>,
    pub force: Option<i32>,
    /// Age of the last observed playerState, NOT a prediction.
    pub age_ms: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BroadcastPlayerUi {
    pub client: i32,
    pub team: i32,
    pub name: String,
    pub score: Option<i32>,
    pub deaths: Option<i32>,
    pub weapon: Option<i32>,
    /// Ammo of `weapon`, from an observed playerState of that same weapon.
    pub ammo: Option<i32>,
    /// Horizontal movement speed in game units/second. None while unobserved.
    pub speed: Option<i32>,
    /// A sampled speed retained after the player left our view.
    pub speed_stale: bool,
    pub alive: Option<bool>,
    pub vitals: Option<BroadcastVitals>,
    /// `model/skin` and its missing-model stand-in, for the card avatar
    /// (`AvatarAtlas`, as the scoreboard draws it).
    pub model: String,
    pub model_fallback: String,
    /// Radar position (world units) and yaw (degrees); None while unknown.
    pub position: Option<[i32; 3]>,
    pub yaw: i16,
    /// The position is a last-known one, no longer presented.
    pub position_stale: bool,
    /// Team whose flag this player carries (CTF/CTY).
    pub carrying_flag: Option<i32>,
    /// Animated bar fills as per-mille (shown fill, damage-trail end); the
    /// numbers stay exact. None hides the bar.
    pub health_bar: Option<(u16, u16)>,
    pub force_bar: Option<(u16, u16)>,
}

/// The player the camera is presenting (CS2 bottom-centre observer card).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BroadcastObservedUi {
    pub client: i32,
    /// Ammo of the current weapon; None for the saber or unknown.
    pub ammo: Option<i32>,
    /// `fd.saberDrawAnimLevel` while the saber is out.
    pub saber_style: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpectatorBroadcastUi {
    pub team_scores: [i32; 2],
    pub game_type: i32,
    /// Match clock: remaining time under a timelimit, elapsed otherwise.
    pub clock: Option<String>,
    /// Capture/frag limit shown under the clock ("FIRST TO N").
    pub score_limit: Option<i32>,
    pub players: Vec<BroadcastPlayerUi>,
    pub observed: Option<BroadcastObservedUi>,
    pub scanning: bool,
    /// cg_specHudMap: 0 off, 1 whole-map radar, 2 radar following the view.
    pub map_mode: u8,
    /// Floor plan of the current map, once built.
    pub minimap: Option<MinimapHandle>,
    /// Free camera (no observed player): world position and yaw.
    pub camera: Option<([i32; 3], i16)>,
}

impl SpectatorBroadcastUi {
    /// Broadcast mode owns the status area for its entire lifetime, even
    /// during a follow-cycle probe, a free camera, or missing playerState.
    /// Telemetry availability must never make the stock meters flash back.
    pub fn replaces_native_vitals(&self) -> bool {
        true
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UiScoreboard {
    pub team_scores: [i32; 2],
    /// TaystJK `cg.snap->ps.stats[STAT_CLIENTS_READY]`: low 16 bits are a
    /// client-number bitmask used by the intermission scoreboard.
    pub ready_clients: u16,
    pub team_game: bool,
    /// TaystJK GT_CTF scoreboard layout (score/captures/assists/defends/ping/time).
    pub ctf: bool,
    pub siege: bool,
    /// CS_SIEGE_WINTEAM; zero while no round winner is being displayed.
    pub siege_win_team: i32,
    /// Duel and power duel keep a win/loss score for the spectators waiting in line;
    /// every other mode shows only ping and time for them, like jaPRO's scoreboard.
    pub spectator_scores: bool,
    /// Whether this scoreboard mode has a usable deaths value to display.
    pub show_deaths: bool,
    /// Siege class/carrier cells following the team overlay and duel icons in the atlas.
    pub icon_paths: Vec<String>,
    pub entries: Vec<UiScoreEntry>,
    /// DinurdoJK header/footer text and pointer state around the board.
    pub chrome: ScoreboardChrome,
}

/// Everything the DinurdoJK scoreboard draws that the TaystJK board did not:
/// the server banner, session clock and the clickable player menu.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ScoreboardChrome {
    /// Clients whose model the repository can supply or refresh.
    pub model_downloads: Vec<(i32, ModelOffer)>,
    /// `sv_hostname`, colour codes intact.
    pub server_name: String,
    /// Game type and map, e.g. "FREE FOR ALL  ·  mp/ffa3".
    pub subtitle: String,
    /// Local wall-clock time this session joined, "21:04".
    pub joined: Option<String>,
    /// Time in this session, "12:34" or "1:02:03".
    pub playtime: Option<String>,
    /// The open vote's summary; shows YES/NO buttons in the footer.
    pub vote: Option<String>,
    /// Present while the scoreboard owns a mouse cursor (+altattack on the board).
    pub cursor: Option<ScoreboardCursorUi>,
    /// jaPRO servers also accept `callvote forcespec`.
    pub japro: bool,
    /// First visible line of a board too long for the screen.
    pub scroll: u16,
    /// `cg_scoreboardAvatars` / `cg_scoreboardHeadToHead`.
    pub avatars: bool,
    pub head_to_head: bool,
    /// Personal match statistics; shown instead of the player list while
    /// `stats_open` (always at intermission).
    pub stats: Option<UiMatchStats>,
    pub stats_open: bool,
}

/// `cg_scoreboard*` presentation switches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScoreboardSettings {
    /// Player avatars beside the centre divider.
    pub avatars: bool,
    /// Your kills/deaths against each player, by the divider.
    pub head_to_head: bool,
}

impl Default for ScoreboardSettings {
    fn default() -> Self {
        Self { avatars: true, head_to_head: true }
    }
}

/// One opponent in the personal match breakdown.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UiMatchup {
    pub name: String,
    pub team: i32,
    pub kills: u16,
    pub deaths: u16,
    pub damage_taken: u32,
}

/// What this client measured about its own match (see `app::match_stats`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UiMatchStats {
    pub kills: u32,
    pub deaths: u32,
    pub suicides: u32,
    pub aerial_kills: u32,
    pub saber_kills: u32,
    pub best_streak: u32,
    pub hits: u32,
    pub damage_taken: u32,
    pub avg_force_per_kill: Option<u32>,
    pub avg_ttk_ms: Option<u32>,
    pub avg_damage_per_death: Option<u32>,
    /// Red, blue.
    pub team_kills: [u32; 2],
    pub team_deaths: [u32; 2],
    pub best: Option<String>,
    pub nemesis: Option<String>,
    pub matchups: Vec<UiMatchup>,
    /// From the server's `scores` row for us, when it reports them.
    pub accuracy: Option<i32>,
    pub excellent: i32,
    pub gauntlet: i32,
}

/// Currently requested scoreboard/spectator model icons in one small
/// texture (binding 9). The renderer updates the atlas when players change
/// models or skins; it never scans the entire installed model collection.
#[derive(Debug, Clone, Default)]
pub struct AvatarAtlas {
    pub columns: u32,
    pub rows: u32,
    /// Lower-case raw `model/skin` or team-validated portrait key -> cell index.
    pub cells: std::collections::HashMap<String, u32>,
}

impl AvatarAtlas {
    /// The cell for `model/skin`, falling back to the model's default skin.
    pub fn cell(&self, key: &str) -> Option<u32> {
        let key = key.to_ascii_lowercase();
        if let Some(&cell) = self.cells.get(&key) {
            return Some(cell);
        }
        // A team-aware key has already been resolved to its validated skin
        // (and composite head, if applicable). Never fall back to a raw
        // opposite-team or default icon when that specific key is absent.
        if key.starts_with("@team-model-icon\t") {
            return None;
        }
        // Composite skins ("head|torso|legs") use the head's icon, as cgame does.
        let (model, skin) = key.split_once('/').unwrap_or((key.as_str(), "default"));
        let head = skin.split('|').next().unwrap_or("default");
        self.cells.get(&format!("{model}/{head}")).or_else(|| self.cells.get(&format!("{model}/default"))).copied()
    }

    pub fn uv(&self, key: &str) -> Option<([f32; 2], [f32; 2])> {
        let cell = self.cell(key)?;
        let (columns, rows) = (self.columns.max(1) as f32, self.rows.max(1) as f32);
        let (col, row) = ((cell % self.columns.max(1)) as f32, (cell / self.columns.max(1)) as f32);
        let inset = 0.5 / 48.0;
        Some((
            [(col + inset) / columns, (row + inset) / rows],
            [(col + 1.0 - inset) / columns, (row + 1.0 - inset) / rows],
        ))
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ScoreboardCursorUi {
    /// Pointer in physical pixels.
    pub pointer: Option<[i32; 2]>,
    pub hovered: Option<ScoreboardHit>,
    pub menu: Option<ScoreboardMenuUi>,
}

/// The per-player action popup opened by clicking a row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScoreboardMenuUi {
    pub client: i32,
    pub name: String,
    /// Where the click landed, physical pixels; the popup is clamped on screen.
    pub anchor: [i32; 2],
    pub actions: Vec<ScoreAction>,
    /// Confirmation replaces the regular actions; a kick vote cannot be sent
    /// directly from the first click.
    pub confirm_kick: bool,
    /// Heading in place of the player name (translation submenus).
    pub title: Option<String>,
    /// Secondary status line, kept separate so rule and language are never
    /// clipped by a long player name.
    pub detail: Option<String>,
}

/// Source languages offered by the scoreboard picker (index 0 is auto).
/// The console picker offers every supported source language.
pub static SCOREBOARD_TRANSLATE_LANGUAGES: [(&str, &str); 12] = [
    ("", "AUTO-DETECT"),
    ("ru", "RUSSIAN"),
    ("uk", "UKRAINIAN"),
    ("es", "SPANISH"),
    ("pt", "PORTUGUESE"),
    ("fr", "FRENCH"),
    ("de", "GERMAN"),
    ("pl", "POLISH"),
    ("tr", "TURKISH"),
    ("it", "ITALIAN"),
    ("zh", "CHINESE"),
    ("en", "ENGLISH"),
];

/// What the model repository can do for one scoreboard row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModelOffer {
    Download,
    /// The cached copy is older than the repository's.
    Update,
    Downloading,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScoreAction {
    /// Fetch this player's missing model from the model repository.
    DownloadModel,
    /// Replace the cached copy of this player's model with the newer one.
    UpdateModel,
    Follow,
    Mute,
    Unmute,
    VoteKick,
    ConfirmVoteKick,
    CancelVoteKick,
    ForceSpectate,
    /// Inline checkbox: direct per-player automatic translation toggle.
    Translate(bool),
    /// Clear an explicit rule and follow the global setting again.
    TranslateDefault,
    /// Direct language picker, showing the current source language.
    TranslateLanguages(Option<&'static str>),
    /// Index into [`SCOREBOARD_TRANSLATE_LANGUAGES`] and whether the
    /// option is the player's currently selected source language.
    TranslateHint(u8, bool),
}

impl ScoreAction {
    pub fn label(self) -> &'static str {
        match self {
            Self::DownloadModel => "DOWNLOAD MODEL",
            Self::UpdateModel => "UPDATE MODEL",
            Self::Follow => "FOLLOW",
            Self::Mute => "MUTE",
            Self::Unmute => "UNMUTE",
            Self::VoteKick => "VOTE KICK",
            Self::ConfirmVoteKick => "YES, CALL KICK VOTE",
            Self::CancelVoteKick => "CANCEL",
            Self::ForceSpectate => "VOTE SPECTATE",
            Self::Translate(_) => "TRANSLATE",
            Self::TranslateDefault => "USE GLOBAL CHAT SETTING",
            Self::TranslateLanguages(source) => source.map_or("AUTO-DETECT", crate::chat_translation::lang::name),
            Self::TranslateHint(index, _) => SCOREBOARD_TRANSLATE_LANGUAGES
                .get(usize::from(index))
                .map_or("AUTO-DETECT", |&(_, label)| label),
        }
    }
}

/// What the scoreboard pointer is over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScoreboardHit {
    /// A player row, by client number.
    Row(i32),
    /// Opens the translation + language popup from a player row or spectator chip.
    TranslateMenu(i32),
    /// An entry in the open player menu, by index into its `actions`.
    Action(usize),
    VoteYes,
    VoteNo,
    /// Footer button switching between players and personal stats.
    StatsToggle,
}

pub(in crate::ui) fn shared_player_icon_count(ui: &UiSnapshot) -> usize {
    shared_player_icon_paths(ui).len()
}

pub fn shared_player_icon_paths(ui: &UiSnapshot) -> Vec<String> {
    let mut paths = Vec::new();
    if let Some(overlay) = ui.team_overlay.as_ref() {
        paths.extend(overlay.icon_paths.iter().cloned());
    }
    if let Some(UiMiniScores::Duel { icon_paths, .. }) = ui.mini_scores.as_ref() {
        paths.extend(icon_paths.iter().cloned());
    }
    if let Some(board) = ui.scoreboard.as_ref() {
        paths.extend(board.icon_paths.iter().cloned());
    }
    paths
}

pub(in crate::ui) fn duel_icon_atlas_offset(ui: &UiSnapshot) -> usize {
    ui.team_overlay.as_ref().map_or(0, |overlay| overlay.icon_paths.len())
}

pub(in crate::ui) fn enemy_icon_atlas_offset(ui: &UiSnapshot) -> usize {
    duel_icon_atlas_offset(ui)
        + match ui.mini_scores.as_ref() {
            Some(UiMiniScores::Duel { icon_paths, .. }) => icon_paths.len(),
            _ => 0,
        }
}

pub(in crate::ui) fn scoreboard_icon_atlas_offset(ui: &UiSnapshot) -> usize {
    enemy_icon_atlas_offset(ui)
}

#[derive(Debug, Clone, Copy)]
pub struct DemoKillMarkerUi {
    /// Normalized 0..1 position on the complete demo timeline.
    pub fraction: f32,
    /// TEAM_RED=1 / TEAM_BLUE=2 when known, otherwise neutral.
    pub attacker_team: i32,
    pub followed_kill: bool,
    pub followed_death: bool,
}

#[derive(Debug, Clone)]
pub struct DemoPlayerUi {
    pub client: i32,
    pub name: String,
    pub recorded: bool,
    pub active: bool,
}

#[derive(Debug, Clone)]
pub struct DemoTimelineUi {
    pub elapsed_ms: f64,
    pub duration_ms: i32,
    pub playback_rate: f64,
    pub paused: bool,
    /// While dragging, render the thumb at the pending seek position.
    pub scrub_fraction: Option<f32>,
    pub kill_markers: Vec<DemoKillMarkerUi>,
    pub camera_label: String,
    pub outside_authoritative_view: bool,
    /// Only exposed while the +speed cursor modifier is held.
    pub hover_point: Option<[f32; 2]>,
    pub players: Vec<DemoPlayerUi>,
    pub free_view: bool,
    pub player_scroll: usize,
    pub player_open: bool,
}

/// Taffy is the single source of truth for both the draw pass and hit testing.
/// Bounds are physical pixels, including window scaling, and never guessed by
/// the input code independently of the renderer.
#[derive(Debug, Clone)]
pub struct DemoTimelineLayout {
    pub panel: [f32; 4],
    pub title: [f32; 4],
    pub camera: [f32; 4],
    pub current: [f32; 4],
    pub total: [f32; 4],
    pub track: [f32; 4],
    pub back: [f32; 4],
    pub play: [f32; 4],
    pub forward: [f32; 4],
    pub recorded: [f32; 4],
    /// Draggable 0.25x..4x timescale slider with 1x at the center.
    pub speed: [f32; 4],
    pub player_panel: Option<[f32; 4]>,
    pub player_header: Option<[f32; 4]>,
    pub player_footer: Option<[f32; 4]>,
    pub player_rows: Vec<[f32; 4]>,
    pub player_start: usize,
}

/// Compact Render Studio-inspired browser and transport. The Taffy geometry
/// is also consumed by hit testing (including the header collapse target).
pub fn demo_timeline_layout(
    width: u32, height: u32, player_count: usize, scroll: usize, player_open: bool,
) -> Option<DemoTimelineLayout> {
    use self::flex::{Container, Flex};
    let (w, h) = (width as f32, height as f32);
    if w < 740.0 || h < 300.0 { return None; }
    let s = (h / 900.0).clamp(0.85, 1.08).min((w / 950.0).clamp(0.78, 1.08));
    let margin = 8.0 * s;
    let panel_h = 92.0 * s;
    let panel_w = w - margin * 2.0;
    let panel_y = h - margin - panel_h;
    let pad_x = 11.0 * s;
    let inner_w = panel_w - 2.0 * pad_x;
    let mut flex = Flex::new();

    let title = flex.leaf(78.0 * s, 23.0 * s);
    let camera = flex.leaf(0.0, 23.0 * s);
    flex.set_grow(camera, 1.0);
    let current = flex.leaf(72.0 * s, 23.0 * s);
    let total = flex.leaf(79.0 * s, 23.0 * s);
    let header = flex.node(Container::row().width(inner_w).height(23.0 * s).gap(7.0 * s),
        &[title, camera, current, total]);

    let track = flex.leaf(0.0, 18.0 * s);
    flex.set_grow(track, 1.0);
    let track_row = flex.node(Container::row().width(inner_w).height(18.0 * s), &[track]);

    let back = flex.leaf(48.0 * s, 30.0 * s);
    let play = flex.leaf(80.0 * s, 30.0 * s);
    let forward = flex.leaf(48.0 * s, 30.0 * s);
    let spring = flex.spring();
    let recorded = flex.leaf(111.0 * s, 30.0 * s);
    let speed = flex.leaf(215.0 * s, 30.0 * s);
    let controls = flex.node(Container::row().width(inner_w).height(30.0 * s).gap(5.0 * s),
        &[back, play, forward, spring, recorded, speed]);
    let timeline = flex.absolute(
        Container::column().width(panel_w).height(panel_h).pad(pad_x, 6.5 * s).gap(3.5 * s),
        margin, panel_y, &[header, track_row, controls],
    );

    // Render Studio's thin pane header + flat 28-pixel browser rows. The roster
    // is deliberately capped; more clients are accessible by mouse wheel.
    let mut list_node = None;
    let mut player_header = None;
    let mut player_footer = None;
    let mut player_rows = Vec::new();
    let mut list = None;
    let mut player_start = 0;
    if player_count > 0 {
        let left = 12.0 * s;
        let top = 51.0 * s;
        let list_w = (264.0 * s).min(w - 2.0 * left);
        let header_h = 30.0 * s;
        let row_h = 28.0 * s;
        let footer_h = 22.0 * s;
        let max_rows = ((panel_y - top - header_h - footer_h - 12.0 * s) / row_h)
            .floor().max(0.0) as usize;
        let shown = if player_open { player_count.min(max_rows.min(9)) } else { 0 };
        player_start = scroll.min(player_count.saturating_sub(shown));
        let list_h = header_h + if player_open { shown as f32 * row_h + footer_h + 4.0 * s } else { 0.0 };
        let header_node = flex.leaf(list_w, header_h);
        let mut children = vec![header_node];
        let mut rows = Vec::with_capacity(shown);
        for _ in 0..shown {
            let row = flex.leaf(list_w, row_h);
            children.push(row);
            rows.push(row);
        }
        let footer_node = if player_open {
            let foot = flex.leaf(list_w, footer_h);
            children.push(foot);
            Some(foot)
        } else { None };
        let panel = flex.absolute(
            Container::column().width(list_w).height(list_h), left, top, &children,
        );
        list_node = Some((panel, header_node, rows, footer_node));
    }
    let mut children = vec![timeline];
    if let Some((node, _, _, _)) = &list_node { children.push(*node); }
    let root = flex.node(Container::column().width(w).height(h), &children);
    flex.compute(root, w, h);
    if let Some((node, head, rows, foot)) = list_node {
        list = Some(flex.bounds(node));
        player_header = Some(flex.bounds(head));
        player_footer = foot.map(|node| flex.bounds(node));
        player_rows = rows.into_iter().map(|node| flex.bounds(node)).collect();
    }
    Some(DemoTimelineLayout {
        panel: flex.bounds(timeline), title: flex.bounds(title), camera: flex.bounds(camera),
        current: flex.bounds(current), total: flex.bounds(total), track: flex.bounds(track),
        back: flex.bounds(back), play: flex.bounds(play), forward: flex.bounds(forward),
        recorded: flex.bounds(recorded), speed: flex.bounds(speed),
        player_panel: list, player_header, player_footer, player_rows, player_start,
    })
}

/// A logarithmic (base-2) timescale makes 1x exactly the slider midpoint,
/// with equal travel from 1x to 0.25x and from 1x to 4x. Keep these helpers
/// shared by renderer and input; changing the visual rail must not break hits.
pub const DEMO_SPEED_MIN: f64 = 0.25;
pub const DEMO_SPEED_MAX: f64 = 4.0;

pub fn demo_speed_fraction(rate: f64) -> f32 {
    if !rate.is_finite() { return 0.5; }
    ((rate.clamp(DEMO_SPEED_MIN, DEMO_SPEED_MAX).log2() + 2.0) / 4.0) as f32
}

pub fn demo_speed_from_fraction(fraction: f32) -> f64 {
    let fraction = if fraction.is_finite() { fraction.clamp(0.0, 1.0) } else { 0.5 };
    2.0_f64.powf(f64::from(fraction) * 4.0 - 2.0)
}

/// Rail geometry inside the Taffy speed cell; used by both hit-testing and paint.
pub fn demo_speed_rail(bounds: [f32; 4]) -> [f32; 4] {
    let [x, y, w, h] = bounds;
    let scale = h / 30.0;
    let left = 66.0 * scale;
    let right = 67.0 * scale;
    [x + left, y + 6.0 * scale, (w - left - right).max(1.0), (h - 12.0 * scale).max(1.0)]
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TeamOverlaySettings {
    /// TaystJK cg_drawTeamOverlay: 0 off; 1/2 classic, 3/4 cards, 5/6 bars.
    /// Even modes omit the local player.
    pub mode: i32,
    pub x: i32,
    pub y: i32,
    pub weapons: bool,
    pub scale: f32,
    pub max_hp: f32,
    pub force: bool,
}

impl Default for TeamOverlaySettings {
    fn default() -> Self {
        Self {
            mode: 0,
            x: 640,
            y: 0,
            weapons: true,
            scale: 1.0,
            max_hp: 150.0,
            force: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TeamOverlayEntry {
    pub client: u16,
    pub name: String,
    pub location: String,
    pub health: i32,
    pub armor: i32,
    pub force: i32,
    pub model_icon: Option<u16>,
    pub weapon_icon: Option<u16>,
    pub powerup_icons: Vec<u16>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TeamOverlayUi {
    pub settings: TeamOverlaySettings,
    pub team: i32,
    /// TaystJK scans every CS_LOCATIONS string, not only teammates' current locations.
    pub location_width: usize,
    pub has_locations: bool,
    /// Dynamic atlas cells. Each string contains one or more qpath candidates
    /// separated by `\n`; the renderer registers the first asset that exists.
    /// This mirrors CG_LoadClientInfo's model-icon fallback without doing VFS I/O
    /// on the main/app thread every snapshot.
    pub icon_paths: Vec<String>,
    pub entries: Vec<TeamOverlayEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Jk2FlagUi {
    /// Flag team 1 red / 2 blue / 0 yellow. Server says taken or dropped.
    pub team: i32,
    pub status: i32,
    /// Only available if the carrier can be resolved from an observed powerup.
    pub carrier_client: Option<i32>,
    pub carrier: Option<String>,
    pub carrier_team: Option<i32>,
    /// Only use team info for friendly carriers; never invent enemy vitals.
    pub health_armor: Option<(i32, i32)>,
    pub held_ms: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Jk2InventoryUi {
    /// Source-native JK2 holdable_t, not JKA's presentation tag numbers.
    pub owned_bits: u32,
    pub trip_mines: i32,
}

/// What TaystJK `CG_DrawVehicleHud` reads while riding (cg.predictedVehicleState,
/// the vehicle_t timers and its vehicleInfo_t).
#[derive(Debug, Clone, PartialEq)]
pub struct VehicleHudState {
    /// cg.time.
    pub time_ms: i32,
    pub turbo_time: i32,
    pub grav_time: i32,
    pub turbo_recharge: i32,
    /// jaPRO racemode: CG_DrawVehicleGravRecharge replaces the link light.
    pub gravity_bar: bool,
    pub weapons_linked: bool,
    /// STAT_HEALTH over vehicleInfo armor (shield_tic row).
    pub health: i32,
    pub armor_max: i32,
    /// STAT_ARMOR over vehicleInfo shields (armor_tic row).
    pub shields: i32,
    pub shields_max: i32,
    pub speed: f32,
    pub speed_max: f32,
    /// cg.VHUDTurboFlag while m_iTurboTime is in the future.
    pub turbo_flash: bool,
    pub weapon_ids: [i32; 2],
    pub ammo: [i32; 2],
    pub ammo_max: [i32; 2],
    /// cg_vehicleAmmoWarning while cg_vehicleAmmoWarningTime is running.
    pub ammo_warning: Option<i32>,
    /// hideRider: the own damage indicator (and no player HUD).
    pub damage: Option<VehicleDamageHud>,
    /// CG_CheckTargetVehicle: the targeted fighter's damage indicator.
    pub target: Option<VehicleDamageHud>,
    /// Authored crosshairShader in the ridden .veh, resolved via the HUD atlas.
    pub crosshair_shader: Option<String>,
    pub brackets: Vec<VehicleBracket>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VehicleBracket {
    pub origin: [f32; 3], // render space, for late-latched projection
    pub lead: Option<[f32; 3]>,
    pub size: f32, // virtual HUD units
    pub color: [f32; 4],
}

pub use hud::vehicle::build_bracket;

#[derive(Debug, Clone, PartialEq)]
pub struct VehicleDamageHud {
    pub broken_limbs: i32,
    pub shield_fraction: f32,
    pub alpha: f32,
    /// `1 - (damageTime - cg.time) / 2000` while a shield hit flashes.
    pub hit_fraction: Option<f32>,
    /// dmgIndicBackground, dmgIndicFrame, dmgIndicShield, icon_front,
    /// icon_back, icon_left, icon_right.
    pub images: [Option<String>; 7],
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HudState {
    pub health: i32,
    pub max_health: i32,
    pub armor: i32,
    /// Remapped to JKA gametype numbering even in JK2 mode (JK2 TFFA -> 6).
    /// TaystJK applies the native HUD tint only in team modes other than Siege.
    pub gametype: i32,
    /// `PERS_TEAM` for the retail HUD's red/blue backing tint.
    pub team: i32,
    /// Current weapon ammo slot, for the stock four-tic ammo meter.
    pub ammo_index: usize,
    /// Retail status HUD is hidden for spectator/intermission cameras.
    pub spectating: bool,
    /// None when a reconstructed demo POV has no recorded force value.
    pub force_power: Option<i32>,
    pub force_power_max: i32,
    pub ammo: Option<i32>,
    /// Selected weapon (`weapon_t`); WP_SABER swaps the ammo panel for the saber style.
    pub weapon: i32,
    /// `fd.saberDrawAnimLevel` (`saber_styles_t`: 1 fast .. 7 staff), 0 when unknown.
    pub saber_style: i32,
    /// `fd.saberAnimLevel`: the style that is actually active right now. When this
    /// differs from `saber_style`, EternalJK has a style queued and the HUD can
    /// present the requested style as pending instead of pretending it is active.
    pub saber_active_style: i32,
    /// The force bar is in the red half of its "no force / out of ammo" flash.
    pub force_flash: bool,
    /// Snapshot fd.forcePowersActive; not force-energy (fd.forcePower).
    pub force_powers_active: i32,
    /// Server timestamp at which Force Rage recovery ends.
    pub rage_recovery_until_ms: i32,
    /// Current client game/snapshot time in server milliseconds.
    pub time_ms: i32,
    /// Force icons are suppressed for zoomed and spectator POVs (TaystJK).
    pub force_icons_hidden: bool,
    /// JK2 native health tick turns blue if HI_MEDPAC is held.
    pub jk2_has_bacta: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrosshairSettings {
    /// `cg_drawCrosshair`. 0 is off; 1..=10 draw the stock image
    /// `CG_DrawCrosshair` picks (`value % 10`: 1 = `crosshairb` .. 9 =
    /// `crosshairj`, 10 = `crosshaira`); 11..=17 are DinurdoJK's drawn shapes
    /// (`CROSSHAIR_STYLE_LINE` is jaPRO's strafehelper line crosshair).
    pub style: u8,
    /// TaystJK `cg_crossHairScope`: 0 classic Disruptor mask + insert,
    /// 1 no mask (show the normal crosshair), 2 full-screen mask without insert.
    /// The scope's ammo ticks and charge bar remain visible in all three modes.
    pub scope_mode: u8,
    /// JKA-compatible cg_crosshairSize value. 24 preserves the stock default.
    pub size: f32,
    /// cg_crosshairSizeScale: 640x480 HUD units instead of physical pixels.
    pub size_scale: bool,
    pub vehicle_lead_indicator: bool,
    /// RGBA, matching TaystJK's cg_crosshairColor 0..255 convention.
    pub color: [u8; 4],
    /// Visibility, 0..=2, 1 = as authored. Below 1 fades the crosshair; above 1
    /// strengthens the faint stock images by layering them (shapes are already opaque).
    pub strength: f32,
    /// TaystJK `cg_dynamicCrosshair`: 0 static, 1 always dynamic, 2 dynamic with
    /// the reference melee/racemode/strafehelper static overrides.
    pub dynamic: u8,
    /// jaPRO `cg_crosshairIdentifyTarget`: colour the crosshair by what it is on.
    pub identify_target: bool,
    /// jaPRO `cg_drawCrosshairNames`: 0 off, > 0 seconds a name lingers after
    /// aiming away, < 0 only while aimed at.
    pub names: f32,
    /// jaPRO `cg_drawCrosshairNamesColours`: 1 keeps the name's own colour codes
    /// (white base), 0 strips them and colours by friend/foe.
    pub names_colours: bool,
    /// jaPRO `cg_drawCrosshairNamesOpacity`, 0..=1.
    pub names_opacity: f32,
}

impl CrosshairSettings {
    /// Index into `CROSSHAIR_IMAGE_NAMES` of the stock image `style` draws.
    pub fn image_index(&self) -> Option<usize> {
        (1..=CROSSHAIR_IMAGE_COUNT)
            .contains(&self.style)
            .then(|| usize::from(self.style % CROSSHAIR_IMAGE_COUNT))
    }

    /// The jaPRO line is a fixed screen-center strafehelper reference, not a
    /// muzzle-projected aiming crosshair.
    pub fn is_line_shape(&self) -> bool {
        self.style == CROSSHAIR_STYLE_LINE
    }

    /// Effective placement only; keep the archived cg_dynamicCrosshair setting
    /// so changing away from Line restores the user's preference.
    pub fn effective_dynamic_mode(&self) -> u8 {
        if self.is_line_shape() { 0 } else { self.dynamic }
    }
}

/// Drawn shape `n` is `cg_drawCrosshair` `CROSSHAIR_SHAPE_BASE + n`, above the
/// stock images.
pub const CROSSHAIR_SHAPE_BASE: u8 = CROSSHAIR_IMAGE_COUNT;
/// Highest shape: the jaPRO strafehelper line (`SHELPER_CROSSHAIR`).
pub const CROSSHAIR_STYLE_LINE: u8 = CROSSHAIR_SHAPE_BASE + 7;
/// Highest value `cg_drawCrosshair` accepts.
pub const CROSSHAIR_STYLE_MAX: u8 = CROSSHAIR_STYLE_LINE;
/// Largest `cg_crosshairStrength`: 200%.
pub const CROSSHAIR_STRENGTH_MAX: f32 = 2.0;
/// Stock image crosshairs, `gfx/2d/crosshaira` .. `crosshairj` (jaPRO adds `j`).
pub const CROSSHAIR_IMAGE_COUNT: u8 = 10;
/// Largest TaystJK `cg_crossHairScope` value (full-screen mask).
pub const CROSSHAIR_SCOPE_MAX: u8 = 2;
/// `gfx/2d` names of the image crosshairs, `a` first.
pub const CROSSHAIR_IMAGE_NAMES: [&str; CROSSHAIR_IMAGE_COUNT as usize] = [
    "gfx/2d/crosshaira",
    "gfx/2d/crosshairb",
    "gfx/2d/crosshairc",
    "gfx/2d/crosshaird",
    "gfx/2d/crosshaire",
    "gfx/2d/crosshairf",
    "gfx/2d/crosshairg",
    "gfx/2d/crosshairh",
    "gfx/2d/crosshairi",
    "gfx/2d/crosshairj",
];

/// What the crosshair is currently on, resolved by the app each aim scan.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct UiCrosshairTarget {
    /// RGB (0..=1) the crosshair takes; `None` keeps its configured colour.
    pub color: Option<[f32; 3]>,
    /// Whether the current TaystJK policy uses muzzle/world-point placement.
    /// The high-rate endpoint itself rides the render/subframe mailbox, not UI commands.
    pub dynamic: bool,
    pub name: Option<UiCrosshairName>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct UiCrosshairName {
    pub text: String,
    pub color: [f32; 3],
    pub alpha: f32,
}

impl Default for CrosshairSettings {
    fn default() -> Self {
        Self {
            style: 1,
            scope_mode: 0,
            size: 24.0,
            size_scale: true, // TaystJK default
            vehicle_lead_indicator: true,
            // Keep DinurdoJK's existing white crosshair by default while using
            // TaystJK's four-component cg_crosshairColor storage convention.
            color: [255, 255, 255, 230],
            strength: 1.0,
            // OpenJK/TaystJK default.
            dynamic: 1,
            // jaPRO defaults.
            identify_target: true,
            names: 1.0,
            names_colours: true,
            names_opacity: 1.0,
        }
    }
}

/// TaystJK `cg_drawPlayerNames` settings. 0 disables labels, 1 draws names,
/// and values above 1 also draw the target's health bar.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlayerNameSettings {
    pub mode: i32,
    pub scale: f32,
}

impl Default for PlayerNameSettings {
    fn default() -> Self {
        Self {
            mode: 0,
            scale: 0.5,
        }
    }
}

/// World-space input for the render-thread player-label pass. Visibility is
/// decided by CGame/app traces; projection is deliberately deferred until the
/// final render camera so late-latched mouse motion keeps labels glued to heads.
#[derive(Debug, Clone, PartialEq)]
pub struct UiWorldPlayerLabel {
    pub anchor: [f32; 3],
    pub text: String,
    pub health_fraction: Option<f32>,
    pub health_color: [f32; 4],
    /// Score leader: draw the crown above the name.
    pub crowned: bool,
}

/// A Render Studio player name, already projected through the shot camera:
/// `pos` in 0..1 of the output frame (x right, y down).
#[derive(Debug, Clone, PartialEq)]
pub struct UiStudioLabel {
    pub color: [f32; 4],
    pub pos: [f32; 2],
    pub text: String,
    pub alpha: f32,
    pub scale: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct UiWorldPlayerNames {
    pub scale: f32,
    pub labels: std::sync::Arc<Vec<UiWorldPlayerLabel>>,
    /// Render-thread projected red dotted projectile lead lines, independent of player labels.
    pub leads: std::sync::Arc<Vec<UiLeadIndicator>>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UiLeadIndicator {
    /// Both points are in render-world coordinates; never screen coordinates.
    pub current: [f32; 3],
    pub predicted: [f32; 3],
}

/// TaystJK-compatible movement-key HUD controls. `mode` matches cg_movementKeys:
/// 0 off, 1 original, 2 original + attack, 3 compact centered, 4 compact movable.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MovementKeysSettings {
    pub mode: u8,
    pub x: f32,
    pub y: f32,
    pub size: f32,
    pub walk: bool,
}

impl Default for MovementKeysSettings {
    fn default() -> Self {
        Self {
            mode: 0,
            x: 0.0,
            y: 0.0,
            size: 1.0,
            walk: false,
        }
    }
}

pub const SHELPER_ORIGINAL: u32 = 1 << 0;
pub const SHELPER_UPDATED: u32 = 1 << 1;
pub const SHELPER_CGAZ: u32 = 1 << 2;
/// DinurdoJK-only world-space presentation. TaystJK currently occupies
/// bits 0..=20 (`SHELPER_ACCELZONES` is bit 20), so keep this extension next.
pub const SHELPER_CINEMATIC: u32 = 1 << 21;
/// Xonotic StrafeHUD and Q3 DeFRaG 1.91.26 CGaz are independent 2D modes.
/// Bits below 21 retain their original TaystJK meaning.
pub const SHELPER_XONOTIC: u32 = 1 << 22;
pub const SHELPER_Q3DF: u32 = 1 << 23;
/// Extras persisted in the same cg_strafeHelper bitmask, not another config.
pub const SHELPER_XONOTIC_VELOCITY: u32 = 1 << 24;
pub const SHELPER_XONOTIC_PERSPECTIVE: u32 = 1 << 25;
pub const SHELPER_XONOTIC_PANORAMIC: u32 = 1 << 26;
pub const SHELPER_Q3DF_SPEED: u32 = 1 << 27;
pub const SHELPER_Q3DF_COMPASS: u32 = 1 << 28;
pub const SHELPER_Q3DF_ACCEL: u32 = 1 << 29;
/// Warsow / Warfork cg_strafeHUD-style *triangular* strafe zones. Do not
/// confuse this with TaystJK's old Warsow-style red error bar (bit 3).
/// Bit 30 leaves all previous saved strafehelper bitmasks unchanged.
pub const SHELPER_WARSOW_HUD: u32 = 1 << 30;
pub const SHELPER_W: u32 = 1 << 5;
pub const SHELPER_WA: u32 = 1 << 6;
pub const SHELPER_WD: u32 = 1 << 7;
pub const SHELPER_A: u32 = 1 << 8;
pub const SHELPER_D: u32 = 1 << 9;
pub const SHELPER_REAR: u32 = 1 << 10;
pub const SHELPER_CENTER: u32 = 1 << 11;
/// jaPRO's own static, screen-centered 10-unit line crosshair (replaces normal crosshair).
pub const SHELPER_CROSSHAIR: u32 = 1 << 14;
pub const SHELPER_S: u32 = 1 << 15;
pub const SHELPER_SA: u32 = 1 << 16;
pub const SHELPER_SD: u32 = 1 << 17;
pub const SHELPER_TINY: u32 = 1 << 18;
pub const SHELPER_ACCELMETER: u32 = 1 << 12;
pub const SHELPER_MAX: u32 = 1 << 19;
pub const SHELPER_STYLE_MASK: u32 =
    SHELPER_ORIGINAL | SHELPER_UPDATED | SHELPER_CGAZ | SHELPER_CINEMATIC | SHELPER_XONOTIC | SHELPER_Q3DF | SHELPER_WARSOW_HUD;
/// Independent readouts, usable with any guide or with the guide switched off.
/// Reuse the archived bits so existing configurations keep their selections.
pub const SHELPER_COMPONENT_MASK: u32 =
    SHELPER_Q3DF_SPEED | SHELPER_Q3DF_COMPASS | SHELPER_Q3DF_ACCEL;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StrafeHelperSettings {
    pub flags: u32,
    pub fps: f32,
    pub offset: f32,
    pub line_width: f32,
    pub precision: u32,
    pub cutoff: f32,
    pub active_color: [u8; 4],
    pub inactive_alpha: u8,
}

impl Default for StrafeHelperSettings {
    fn default() -> Self {
        Self {
            // TaystJK default: WA|WD|A|D|CENTER, with no visual style bit.
            flags: 3008,
            fps: 0.0,
            offset: 75.0,
            line_width: 1.0,
            precision: 256,
            cutoff: 0.0,
            active_color: [0, 255, 0, 200],
            inactive_alpha: 200,
        }
    }
}

/// Everything the movement HUD (strafehelper, movement keys) reads per frame.
/// Angles are q3 degrees (pitch positive looks down), positions q3 units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MovementHudState {
    pub forward_move: i8,
    pub right_move: i8,
    pub up_move: i8,
    pub buttons: i32,
    pub velocity: [f32; 3],
    /// Player origin in JKA world coordinates. Cinematic strafehelper rays are
    /// anchored from this point; 2D styles ignore it.
    pub origin: [f32; 3],
    /// Rendered view orientation; the strafehelper projects through it.
    pub view_yaw: f32,
    pub view_pitch: f32,
    pub view_roll: f32,
    pub player_speed: f32,
    /// On the ground now, and on the previous pmove step (friction needs both).
    pub grounded: bool,
    pub was_grounded: bool,
    /// Q3 DeFRaG acceleration bar samples commandTime, not render frames.
    pub q3df_accel_bar_width: f32,
    /// Movement interval for the new HUDs, independent of presentation FPS.
    /// Fixed-Pmove servers supply pmove_msec; otherwise use command cadence.
    pub physics_frame_time: f32,
    /// Crosshair clearance for the independently selected Q3DF accel bar.
    pub crosshair_size: f32,
    pub fov_x: f32,
    /// jaPRO `STAT_MOVEMENTSTYLE` (`MV_JKA` off jaPRO servers).
    pub move_style: i32,
    pub knockback: bool,
    /// `pm_type == PM_JETPACK` and `EF_JETPACK_ACTIVE`.
    pub jetpack_pm_type: bool,
    pub jetpack_active: bool,
    pub in_vehicle: bool,
    /// True only while the local view is a free-roaming spectator. TaystJK's
    /// strafehelper describes player movement, not PM_SPECTATOR fly movement;
    /// followed spectators remain eligible because PMF_FOLLOW supplies a real
    /// movement subject.
    pub spectator_free_roam: bool,
    pub third_person: bool,
    /// Player origin minus the rendered eye position.
    pub eye_to_origin: [f32; 3],
}

impl Default for MovementHudState {
    fn default() -> Self {
        Self {
            forward_move: 0,
            right_move: 0,
            up_move: 0,
            buttons: 0,
            velocity: [0.0; 3],
            origin: [0.0; 3],
            view_yaw: 0.0,
            view_pitch: 0.0,
            view_roll: 0.0,
            player_speed: 250.0,
            grounded: false,
            was_grounded: false,
            q3df_accel_bar_width: 0.0,
            physics_frame_time: 0.008,
            crosshair_size: 24.0,
            fov_x: 90.0,
            move_style: crate::strafehelper::mv::JKA,
            knockback: false,
            jetpack_pm_type: false,
            jetpack_active: false,
            in_vehicle: false,
            spectator_free_roam: false,
            third_person: false,
            eye_to_origin: [0.0; 3],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConsoleSelection {
    pub start_line: usize,
    pub start_col: usize,
    pub end_line: usize,
    pub end_col: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConsoleSearchMatch {
    pub line: usize,
    pub start_col: usize,
    pub end_col: usize,
}

/// Render-only span for an engine-authored clickable local filesystem path.
/// The actual target path remains on the app side and is revalidated on click.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConsolePathLinkUi {
    pub line: usize,
    pub start_col: usize,
    pub end_col: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConsoleSuggestKind {
    Cvar,
    Command,
    Server,
    Map,
    Argument,
}

/// One row of the console's live command/cvar filter popup.
#[derive(Debug, Clone)]
pub struct ConsoleSuggestion {
    pub name: String,
    pub kind: ConsoleSuggestKind,
    /// Bit `i` set = byte `i` of `name` matched what was typed.
    pub mask: u64,
    /// Current cvar value (empty for commands or unknown values).
    pub value: String,
    /// The value differs from the registered default.
    pub modified: bool,
    pub default_value: &'static str,
    pub range: &'static str,
    pub description: &'static str,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ConsoleSize {
    #[default]
    Normal,
    Half,
    Full,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct PerfStats {
    pub history: crate::performance::HudHistory,
    pub early_submit: bool,
    pub presentmon: crate::presentmon::Snapshot,
    /// Process dedicated VRAM use and OS budget in bytes.
    pub vram: Option<[u64; 2]>,
    /// Process working set and installed RAM in bytes, while the card is shown.
    pub ram: Option<[u64; 2]>,
    /// Mean main thread time per tick by `MAIN_STAGES`, with the breakdown.
    pub main_stages_ms: [f32; 6],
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
    pub client_total_ms: f64,
    pub client_snapshot_ms: f64,
    pub client_audio_ms: f64,
    pub client_events_ms: f64,
    pub client_event_prepare_ms: f64,
    pub client_event_worker_jobs: u32,
    pub client_event_worker_threads: u32,
    pub client_event_worker_parallel: bool,
    pub client_event_sound_decode_ms: f64,
    pub client_event_sound_decode_jobs: u32,
    pub client_event_sound_decode_parallel: bool,
    pub client_entity_present_ms: f64,
    pub client_player_present_ms: f64,
    pub client_followed_player_ms: f64,
    pub client_fx_ms: f64,
    pub client_fx_tessellate_ms: f64,
    pub client_fx_draws: u32,
    pub client_fx_sprites: u32,
    pub client_fx_oriented_quads: u32,
    pub client_fx_lines: u32,
    pub client_fx_quads: u32,
    pub client_fx_meshes: u32,
    pub client_fx_cylinders: u32,
    pub client_fx_render_surfaces: u32,
    pub client_fx_cpu_geom_surfaces: u32,
    pub client_fx_cpu_vertices: u64,
    pub client_fx_cpu_indices: u64,
    pub client_fx_gpu_sprite_batches: u32,
    pub client_fx_gpu_sprite_instances: u32,
    pub ghoul2_pose_ms: f64,
    pub ghoul2_motion_pose_ms: f64,
    pub ghoul2_skin_ms: f64,
    pub ghoul2_bolt_ms: f64,
    pub ghoul2_pose_evals: u32,
    pub ghoul2_motion_pose_evals: u32,
    pub ghoul2_bolt_queries: u32,
    pub ghoul2_surfaces: u32,
    pub ghoul2_vertices: u64,
    pub ghoul2_frustum_tests: u32,
    pub ghoul2_frustum_culled: u32,
    pub ghoul2_lod_counts: [u32; 4],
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
    pub input_event_to_sim_ms: Option<f64>,
    pub input_sim_to_render_ms: Option<f64>,
    pub input_event_to_latch_ms: Option<f64>,
    pub input_latch_to_submit_ms: Option<f64>,
    pub input_latch_to_present_call_ms: Option<f64>,
    pub input_event_to_present_call_ms: Option<f64>,
    pub input_event_to_present_call_max_ms: Option<f64>,
    pub input_latency_samples: u32,
}

#[derive(Debug, Clone)]
pub struct ThreadPerfStats {
    pub id: u32,
    pub name: std::sync::Arc<str>,
    pub task: &'static str,
    pub active: bool,
    pub busy_percent: f32,
    /// 2 Hz updates since the thread last read above 0%.
    pub idle_updates: u8,
}

impl ThreadPerfStats {
    /// Five seconds, so short bursts do not make rows blink in and out.
    pub const HOLD_UPDATES: u8 = 10;

    /// `previous` is the same thread's count in the last update.
    pub fn next_idle_updates(busy_percent: f32, previous: Option<u8>) -> u8 {
        if busy_percent >= 0.5 { 0 } else { previous.map_or(Self::HOLD_UPDATES, |n| n.saturating_add(1)) }
    }

    /// Whether the overlay lists this thread.
    pub fn listed(&self) -> bool { self.idle_updates < Self::HOLD_UPDATES }

    pub fn listed_count(threads: &[Self]) -> usize { threads.iter().filter(|t| t.listed()).count() }
}

impl Default for ThreadPerfStats {
    fn default() -> Self {
        Self {
            name: "THREAD".into(),
            id: 0,
            task: "IDLE",
            active: false,
            busy_percent: 0.0,
            idle_updates: 0,
        }
    }
}

/// Real loading dependency groups, independent of worker/thread identity.
/// Parallel jobs can progress within a group; completed prerequisites allow
/// later groups to run without forcing an artificial execution barrier.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MapLoadingPhase {
    Assets,
    Build,
    Gpu,
    Ready,
}

impl MapLoadingPhase {
    pub const ALL: [Self; 4] = [Self::Assets, Self::Build, Self::Gpu, Self::Ready];

    pub const fn title(self) -> &'static str {
        match self {
            Self::Assets => "ASSETS",
            Self::Build => "BUILD",
            Self::Gpu => "GPU",
            Self::Ready => "READY",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct MapLoadingBar {
    pub phase: MapLoadingPhase,
    pub label: &'static str,
    pub completed: u32,
    pub total: u32,
    pub skipped: bool,
    /// This row is enabled by settings, but the current map has no such work.
    pub no_work: bool,
}

pub type ShaderCompileHud = crate::pipeline_jobs::PipelineHudProgress;

#[derive(Debug, Clone)]
pub struct MapLoadingUi {
    pub map_name: String,
    /// Active fs_game/search directory for this load, if any. The renderer uses
    /// it to resolve mod-provided levelshots after first presenting OpenJK MP's
    /// resident `menu/art/unknownmap_mp` fallback.
    pub active_game_dir: Option<String>,
    pub preparation_finished: bool,
    pub bars: Vec<MapLoadingBar>,
    /// Multiplayer join progress uses the same native panel as map loading.
    pub joining_server: bool,
    /// Monotonic origin for the current join/map, not a time-based progress estimate.
    pub started_at: Option<std::time::Instant>,
    /// Actual current operation, never a made-up overall phase percentage.
    pub status_line: Option<String>,
    /// During autodownload, the SERVER CONTENT row shows this file rather than
    /// the queue label; the row stays in place when the next PK3 begins.
    pub download_file_name: Option<String>,
    /// Preserve queue-wide progress for the header while the file row starts
    /// again at zero for every new PK3.
    pub download_overall_fraction: Option<f32>,
    /// A native Taffy modal shown over the loading image; egui does not paint it.
    pub connection_prompt: Option<loading_layout::ConnectionPromptUi>,
    /// Mouse position for native/Taffy hover feedback; egui does not draw or hit-test it.
    pub pointer: Option<[f32; 2]>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PredictionDebugUi {
    /// True while cg_predictionDebug is enabled. The HUD panel is shown even
    /// before the first miss so a tester can verify instrumentation is active.
    pub show_panel: bool,
    /// Flash the screen edge for a recent miss above the configured threshold.
    pub flash: bool,
    pub threshold: f32,
    pub last_miss: Option<f32>,
    pub lines: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UiForceSelect {
    pub selected: u8,
    pub known_bits: u32,
    /// Milliseconds to the end of the JK2 130 ms closing animation.
    pub remaining_ms: u32,
}

/// Temporary TaystJK `CG_DrawWeaponSelect` HUD. This is client-local input
/// state plus the predicted inventory, not the server's equipped weapon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UiInventorySelect {
    /// HI_* holdable tag, not a bg_itemlist index.
    pub selected: u8,
    /// STAT_HOLDABLE_ITEMS bitmask indexed by HI_* tags.
    pub owned_bits: u32,
    pub remaining_ms: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UiWeaponSelect {
    pub selected: u8,
    pub owned_bits: u32,
    /// `CG_WeaponSelectable`: used to omit depleted thermals and trip mines.
    pub selectable_bits: u32,
    /// `CG_WeaponCheck`: distinct from selectable for planted detpacks.
    pub ammo_available_bits: u32,
    /// `fd.saberDrawAnimLevel`: 6 = dual, 7 = staff.
    pub saber_style: i32,
    pub remaining_ms: u32,
}

/// TaystJK `cg_drawScore` content, independent of `cg_drawScores`.
#[derive(Debug, Clone, PartialEq)]
pub struct UiHudScore {
    pub lines: Vec<String>,
    pub offset: [f32; 2],
}

/// One powerup that the viewed player holds (`cg_drawPowerUpIcons`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UiPowerup {
    pub icon: String,
    /// None for a carried flag and for anything without an end.
    pub seconds: Option<i32>,
}

/// TaystJK `CG_DrawEnemyInfo` upper-right player icon/text and duel health.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UiEnemyInfo {
    pub icon_paths: Vec<String>,
    pub title: String,
    pub name: Option<String>,
    pub detail: Option<String>,
    pub health: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UiDuelMiniScore {
    pub name: String,
    pub score: Option<i32>,
    /// Cell in the shared lazy player-icon atlas, matching clientInfo.modelIcon.
    pub model_icon: Option<u16>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UiMiniScores {
    Team {
        mode: i32,
        red: Option<i32>,
        blue: Option<i32>,
    },
    Duel {
        icon_paths: Vec<String>,
        blue: UiDuelMiniScore,
        red: UiDuelMiniScore,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UiSiegeStatViewer {
    pub name: String,
    pub health: i32,
    pub max_health: i32,
    pub ammo: i32,
    pub ammo_max: i32,
}

/// Authored `mp_timer` layout from the active JKA `ui/hud.menu`.
/// Matches TaystJK's CG_DrawSiegeDeathTimer: `frame` shader/rect and
/// `deathtimer` text origin/color, never a synthetic substitute.
#[derive(Debug, Clone, PartialEq)]
pub struct UiSiegeTimerMenu {
    pub frame_rect: [f32; 4],
    pub frame_shader: String,
    pub frame_color: [f32; 4],
    pub text_rect: [f32; 4],
    pub text_color: [f32; 4],
}

#[derive(Debug, Clone, PartialEq)]
pub struct UiSiegeHud {
    /// jaPRO reuses the Siege death timer for passed-vote execution delays.
    pub vote_delay: bool,
    pub mp_timer: Option<UiSiegeTimerMenu>,
    pub banner: Option<String>,
    pub timer: Option<String>,
    pub timer_color: [f32; 4],
    pub respawn: Option<String>,
    pub stat_viewer: Option<UiSiegeStatViewer>,
}

/// Server-owned use-button hacking timer. Both values are transmitted in
/// JKA playerState; only `time` advances on the client between snapshots.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UiHackProgress {
    pub end_time: i32,
    pub base_time: i32,
    pub time: i32,
}

#[derive(Debug, Clone)]
pub struct UiSnapshot {
    /// Active multiplayer protocol controls which game the Native HUD recreates.
    pub jk2_mode: bool,
    /// True only for a live JK2 1.02 server that sent NWH's verification challenge.
    pub nwh_hex_colors: bool,
    /// TaystJK CG_Draw2D fallingToDeath black fade (transient, 0..1).
    pub falling_death_fade: f32,
    pub falling_death_active: bool,
    pub studio_race: Option<studio_race::StudioRaceUi>,
    /// The live frontend Main page: render it at its original color and contrast.
    pub frontend_main_scene: bool,
    /// Front end without a menu world (`ui_simpleMainMenu`): clear to black.
    pub frontend_blank: bool,
    /// A native loading frame requested by vid_restart, acknowledged after present.
    pub video_restart_loading: bool,
    pub settings_update_present: Option<u64>,
    /// Map load whose loading screen is gone in this snapshot; the renderer
    /// answers with `UserEvent::MapVisible` once it has presented the world.
    pub map_visible_request: Option<u64>,
    pub settings_update_active: bool,
    pub setup_selected: usize,
    pub mode: OverlayMode,
    pub console_input: String,
    /// UTF-8 byte offset of the editable caret in `console_input`.
    pub console_cursor: usize,
    /// Selected UTF-8 byte range in the editable command prompt, if any.
    pub console_input_selection: Option<(usize, usize)>,
    pub console_status: String,
    pub console_lines: Vec<String>,
    pub console_line_kinds: Vec<crate::logging::ConsoleLineKind>,
    /// True for indexed demo transcript rows (reversible on seek).
    pub console_demo_rows: Vec<bool>,
    /// Inline translation checkboxes aligned with the visible wrapped rows.
    pub console_translate_checked: Vec<Option<bool>>,
    pub console_scroll: usize,
    pub console_size: ConsoleSize,
    pub console_hl2: bool,
    /// An egui chat popup must render above the native classic console.
    pub classic_console_chat_menu_open: bool,
    /// Character scale for console log and prompt; independent of HUD and popup UI.
    pub console_scale: f32,
    pub console_selection: Option<ConsoleSelection>,
    pub console_search_open: bool,
    pub console_search_query: String,
    pub console_search_total: usize,
    pub console_search_index: Option<usize>,
    pub console_search_matches: Vec<ConsoleSearchMatch>,
    pub console_search_active: Option<ConsoleSearchMatch>,
    /// Every visible piece of an active search hit spanning multiple rows.
    pub console_search_active_spans: Vec<ConsoleSearchMatch>,
    pub console_path_links: Vec<ConsolePathLinkUi>,
    /// Total retained log lines and how many the view is scrolled up from the newest.
    pub console_total_lines: usize,
    pub console_scrolled: usize,
    pub console_suggest_enabled: bool,
    pub console_suggestions: Vec<ConsoleSuggestion>,
    pub console_suggest_total: usize,
    /// Highlighted row (row 0 while nothing has been explicitly picked).
    pub console_suggest_selected: usize,
    /// Single-entry argument hint shown while typing after a complete name.
    pub console_suggest_hint: bool,
    /// Pointer is over the header `?` button.
    pub console_help_hover: bool,
    pub chat_mode: ChatMode,
    /// Recipient of a private message being typed; empty when unknown.
    pub chat_tell_name: String,
    pub chat_input: String,
    pub chat_cursor: usize,
    pub chat_input_selected: bool,
    /// The chat composer has a usable emoji picker button.
    pub chat_emoji_picker_available: bool,
    pub chat_translate_outgoing_available: bool,
    pub chat_lines: Vec<UiChatLine>,
    pub chat_settings: ChatSettings,
    /// Renderer-owned atlas of TaystJK named PNG emotes; not transmitted in chat.
    pub chat_emoji_atlas: Option<std::sync::Arc<ChatEmojiAtlas>>,
    pub chat_anim: UiChatAnim,
    pub console_notify_lines: Vec<UiConsoleNotifyLine>,
    pub center_print: Option<UiCenterPrint>,
    pub fishing: Option<fishing::View>,
    pub follow_name: Option<String>,
    /// TaystJK/OpenJK `cg_drawTimer` elapsed level time, preformatted as M:SS.
    pub game_timer: Option<String>,
    /// TaystJK `cg_drawScores` compact score HUD.
    pub mini_scores: Option<UiMiniScores>,
    pub hud_score: Option<UiHudScore>,
    pub enemy_info: Option<UiEnemyInfo>,
    /// TaystJK/OpenJK Siege round/timed/respawn/stat-viewer presentation.
    pub siege_hud: Option<UiSiegeHud>,
    /// jaPRO `cg_raceTimer` / `cg_raceStart` readout (updates every frame of a run).
    pub race_timer: Option<crate::japro_cg::RaceTimerUi>,
    pub race_components: [bool; 2],
    /// `CG_DrawVote`: the open vote's summary line (colour codes included).
    pub vote_line: Option<String>,
    pub scoreboard: Option<UiScoreboard>,
    /// DinurdoJK kill feed (top right), newest line first.
    pub killfeed: Option<UiKillfeed>,
    /// TaystJK scoreboard ownership: `cg.snap->ps.clientNum`. While following
    /// another player this is the followed client, so their row is highlighted
    /// instead of the spectator's own row.
    pub scoreboard_focus_client: Option<i32>,
    pub demo_timeline: Option<DemoTimelineUi>,
    pub demo_browser: Option<demo_browser::DemoBrowserUi>,
    /// Native Taffy/WGPU Shader Remaps page (visible tiles only).
    pub shader_remap: Option<shader_remap::ShaderRemapView>,
    /// Native Setup page (`ui::settings_page`); egui draws no Setup chrome while set.
    pub settings_page: Option<settings_page::SettingsView>,
    /// Native Profile page (`ui::profile_page`); egui draws no Profile body while set.
    pub profile_page: Option<profile_page::ProfileView>,
    /// Native in-game menu bar (`ui::menu_bar`); egui draws no top bar while set.
    pub menu_bar: Option<menu_bar::MenuBarView>,
    /// Native Servers page (`ui::servers`), main menu or in game.
    pub server_browser: Option<servers::ServerBrowserView>,
    /// Taffy/WGPU asset path recovery, independent of mounted game archives.
    pub asset_mapping: Option<asset_mapping::AssetMappingUi>,
    pub prediction_debug: Option<PredictionDebugUi>,
    pub hud: Option<HudState>,
    pub vehicle_hud: Option<VehicleHudState>,
    pub jk2_flags: Vec<Jk2FlagUi>,
    pub jk2_inventory: Option<Jk2InventoryUi>,
    pub powerups: Vec<UiPowerup>,
    pub team_overlay: Option<TeamOverlayUi>,
    pub spectator_broadcast: Option<SpectatorBroadcastUi>,
    pub hud_layout: HudLayout,
    /// Studio layouts are stored as 1280x720-relative offsets. The render
    /// source applies them at its actual offscreen dimensions (preview/export).
    pub studio_hud_virtual_layout: bool,
    /// Render Studio player names (projected), and whether the crosshair name
    /// shows without the crosshair itself.
    pub studio_world_labels: Vec<UiStudioLabel>,
    pub studio_crosshair_name: bool,
    /// Cached draw list from the extension worker (no per-render-frame scripting).
    pub extension_hud: Vec<crate::extensions::PlacedHudWidget>,
    /// Native elements the running extensions replace. Read through `native_hidden()`.
    pub native_hidden: crate::extensions::NativeHudMask,
    /// Extension image atlas slots, in cell order (see `Manager::hud_images`).
    pub extension_images: Vec<String>,
    /// Renderer-owned: which extension images have authored .shader/.oshader
    /// materials. Such images bypass the atlas and execute their shader stages.
    pub extension_shader_flags: Vec<bool>,
    /// Renderer-owned original pixel dimensions for the atlas slots above.
    /// Never supplied by Rhai or the app, only by the async decoder.
    pub extension_image_dimensions: Vec<Option<[u32; 2]>>,
    /// Source-native packed RGBA atlas UVs, returned by the async image loader.
    pub extension_image_uvs: Vec<([f32; 2], [f32; 2])>,
    pub crosshair: CrosshairSettings,
    pub crosshair_target: UiCrosshairTarget,
    /// OpenJK/TaystJK force-power selector shown briefly after forcenext/forceprev.
    pub force_select: Option<UiForceSelect>,
    pub weapon_select: Option<UiWeaponSelect>,
    pub inventory_select: Option<UiInventorySelect>,
    /// TaystJK CG_DrawZoomMask (zoomMode from predicted playerState).
    pub zoom_scope: Option<UiZoomScope>,
    /// TaystJK CG_DrawRocketLocking (server-authoritative rocketLockIndex).
    pub rocket_lock: Option<UiRocketLock>,
    /// TaystJK CG_DrawHaqrBar: use-button hackingTime/hackingBaseTime.
    pub hack_progress: Option<UiHackProgress>,
    /// Render-thread-owned UV coordinates for native-resolution icons. Kept
    /// across incoming app snapshots; empty until the atlas is lazily loaded.
    pub icon_atlas_uvs: Vec<([f32; 2], [f32; 2])>,
    /// Renderer-owned: explicit .shader/.oshader icon names bypass the bitmap
    /// atlas and are submitted as authored, time-varying material stages.
    pub icon_shader_flags: Vec<bool>,
    /// Render-thread-owned clean TrueType font (texture binding 8), kept
    /// across app snapshots like `icon_atlas_uvs`.
    pub clean_font: Option<std::sync::Arc<ProportionalFont>>,
    /// Opaque stretches of the enemy/leader portrait's edges, for its frame.
    /// Renderer-owned and cached per portrait image, like `clean_font`.
    pub enemy_icon_edges: Option<ImageEdgeMask>,
    /// Render-thread-owned avatar atlas (texture binding 9).
    pub avatar_atlas: Option<std::sync::Arc<AvatarAtlas>>,
    pub movement_keys: MovementKeysSettings,
    pub strafe_helper: StrafeHelperSettings,
    pub movement_hud: MovementHudState,
    /// jaPRO `cg_speedometer` draw list for this frame.
    pub speedometer: Option<crate::speedometer::Ui>,
    pub speedometer_settings: crate::speedometer::Settings,
    /// jaPRO `CG_DrawLagometer` draw list for this frame (graph and connection warning).
    pub lagometer: Option<crate::lagometer::Ui>,
    pub lagometer_settings: crate::lagometer::Settings,
    pub video: VideoSettings,
    pub perf: PerfStats,
    /// Map shown by the overlay's system section.
    pub perf_map: String,
    pub threads: std::sync::Arc<[ThreadPerfStats]>,
    pub surface_inspector: Option<crate::runtime::SurfaceInspectorInfo>,
    /// One deliberately presented frame of the preloaded static splash before
    /// startup kicks the first map request. This prevents the first visible WGPU
    /// frame from being an empty/no-world clear.
    pub startup_splash: bool,
    /// Draw the `menu/splash` artwork on that frame. Menu launches leave it off
    /// so the first presented frame is plain black, matching the start of the
    /// menu stage fade (cached scene photograph) instead of a different image.
    pub startup_splash_art: bool,
    pub loading: Option<MapLoadingUi>,
    /// Signed GitHub release prompt, composed by native Taffy/WGPU only.
    pub update_notice: Option<update_notice::UpdateNoticeUi>,
    pub fluid_spawn_progress: Option<MapLoadingBar>,
    pub ponlai_sky_progress: Option<MapLoadingBar>,
    pub marine_fish_progress: Option<MapLoadingBar>,
    pub reef_progress: Option<MapLoadingBar>,
    pub ocean_progress: Option<MapLoadingBar>,
    pub river_progress: Option<MapLoadingBar>,
    pub static_ao_progress: Option<MapLoadingBar>,
    pub world_gi_progress: Option<MapLoadingBar>,
    pub sun_bake_progress: Option<MapLoadingBar>,
    /// Renderer-owned status of background pipeline builds and resident reuse.
    pub shader_compile_hud: Option<ShaderCompileHud>,
}
impl Default for UiSnapshot {
    fn default() -> Self {
        Self {
            jk2_mode: false,
            nwh_hex_colors: false,
            falling_death_fade: 0.0,
            falling_death_active: false,
            frontend_main_scene: false,
            frontend_blank: false,
            video_restart_loading: false,
            settings_update_present: None,
            map_visible_request: None,
            settings_update_active: false,
            setup_selected: 1,
            mode: OverlayMode::None,
            console_input: String::new(),
            console_cursor: 0,
            console_input_selection: None,
            console_status: String::new(),
            console_lines: Vec::new(),
            console_line_kinds: Vec::new(),
            console_demo_rows: Vec::new(),
            console_translate_checked: Vec::new(),
            console_scroll: 0,
            console_size: ConsoleSize::Normal,
            console_hl2: false,
            classic_console_chat_menu_open: false,
            console_scale: 1.0,
            console_selection: None,
            console_search_open: false,
            console_search_query: String::new(),
            console_search_total: 0,
            console_search_index: None,
            console_search_matches: Vec::new(),
            console_search_active: None,
            console_search_active_spans: Vec::new(),
            console_path_links: Vec::new(),
            console_total_lines: 0,
            console_scrolled: 0,
            console_suggest_enabled: true,
            console_suggestions: Vec::new(),
            console_suggest_total: 0,
            console_suggest_selected: 0,
            console_suggest_hint: false,
            console_help_hover: false,
            chat_mode: ChatMode::Global,
            chat_tell_name: String::new(),
            chat_input: String::new(),
            chat_cursor: 0,
            chat_input_selected: false,
            chat_emoji_picker_available: false,
            chat_translate_outgoing_available: false,
            chat_lines: Vec::new(),
            chat_settings: ChatSettings::default(),
            chat_emoji_atlas: None,
            chat_anim: UiChatAnim::default(),
            console_notify_lines: Vec::new(),
            center_print: None,
            fishing: None,
            follow_name: None,
            game_timer: None,
            mini_scores: None,
            hud_score: None,
            enemy_info: None,
            siege_hud: None,
            race_timer: None,
            race_components: [false; 2],
            vote_line: None,
            scoreboard: None,
            killfeed: None,
            scoreboard_focus_client: None,
            demo_timeline: None,
            demo_browser: None,
            shader_remap: None,
            settings_page: None,
            profile_page: None,
            menu_bar: None,
            server_browser: None,
            asset_mapping: None,
            prediction_debug: None,
            hud: None,
            vehicle_hud: None,
            jk2_flags: Vec::new(),
            jk2_inventory: None,
            powerups: Vec::new(),
            team_overlay: None,
            spectator_broadcast: None,
            hud_layout: HudLayout::default(),
            studio_hud_virtual_layout: false,
            studio_race: None,
            studio_world_labels: Vec::new(),
            studio_crosshair_name: false,
            extension_hud: Vec::new(),
            native_hidden: crate::extensions::NativeHudMask::default(),
            extension_images: Vec::new(),
            extension_shader_flags: Vec::new(),
            extension_image_dimensions: Vec::new(),
            extension_image_uvs: Vec::new(),
            crosshair: CrosshairSettings::default(),
            crosshair_target: UiCrosshairTarget::default(),
            force_select: None,
            weapon_select: None,
            inventory_select: None,
            zoom_scope: None,
            rocket_lock: None,
            hack_progress: None,
            icon_atlas_uvs: Vec::new(),
            icon_shader_flags: Vec::new(),
            clean_font: None,
            enemy_icon_edges: None,
            avatar_atlas: None,
            movement_keys: MovementKeysSettings::default(),
            strafe_helper: StrafeHelperSettings::default(),
            movement_hud: MovementHudState::default(),
            speedometer: None,
            speedometer_settings: crate::speedometer::Settings::default(),
            lagometer: None,
            lagometer_settings: crate::lagometer::Settings::default(),
            video: VideoSettings::default(),
            perf: PerfStats::default(),
            perf_map: String::new(),
            threads: std::sync::Arc::from([]),
            surface_inspector: None,
            startup_splash: false,
            startup_splash_art: true,
            loading: None,
            update_notice: None,
            fluid_spawn_progress: None,
            ponlai_sky_progress: None,
            marine_fish_progress: None,
            reef_progress: None,
            ocean_progress: None,
            river_progress: None,
            static_ao_progress: None,
            world_gi_progress: None,
            sun_bake_progress: None,
            shader_compile_hud: None,
        }
    }
}

#[cfg(test)]
#[path = "ui/tests/crosshair_tests.rs"]
pub mod crosshair_tests;

#[cfg(test)]
#[path = "ui/tests/shadow_mode_tests.rs"]
pub mod shadow_mode_tests;

#[cfg(test)]
#[path = "ui/tests/siege_tests.rs"]
pub mod siege_tests;

impl UiSnapshot {
    /// Extension/native HUD art shares the renderer-owned, native-size atlas.
    /// Missing/unloaded images never accidentally sample unrelated artwork.
    pub fn extension_uv(&self, index: usize) -> ([f32; 2], [f32; 2]) {
        if self.extension_shader_flags.get(index).copied().unwrap_or(false) {
            return ([0.0, 0.0], [1.0, 1.0]);
        }
        self.extension_image_uvs.get(index).copied()
            .unwrap_or(([0.0, 0.0], [0.0, 0.0]))
    }

    /// Resolve atlas UVs from the renderer's packing result. The legacy
    /// fixed-grid fallback supports builds/tests before the lazy atlas loads.
    pub fn icon_uv(&self, index: usize) -> ([f32; 2], [f32; 2]) {
        if self.icon_shader_flags.get(index).copied().unwrap_or(false) {
            // Standalone material stages always use the full authored UV range.
            return ([0.0, 0.0], [1.0, 1.0]);
        }
        self.icon_atlas_uvs.get(index).copied()
            .unwrap_or_else(|| hud::movement::icon_cell_uv(index))
    }

    pub fn icon_texture_source(&self, index: usize) -> f32 {
        if self.icon_shader_flags.get(index).copied().unwrap_or(false) {
            // Distinct and exactly representable in f32. The native UI pass
            // never draws these vertices; the screen-FX shader stages do.
            hud::movement::ICON_SHADER_SOURCE_BASE + index as f32
        } else {
            hud::movement::ICON_TEXTURE_SOURCE
        }
    }
}

pub use studio_race::draw as draw_studio_race;
