//! Hud layout.
use crate::ui::{
    movement_keys_origin, perf_column_rect, surface_inspector_frame, CullDebugMode,
    MovementKeysSettings, PerfStats, UiSnapshot, UiVertex, VideoSettings, CHATBOX_CUTOFF,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HudElementId {
    Health,
    Shield,
    Ammo,
    Force,
    Score,
    MiniScores,
    FlagStatus,
    EnemyInfo,
    /// `cg_drawPowerUpIcons`.
    Powerups,
    MovementKeys,
    Fps,
    Chat,
    CenterPrint,
    CrosshairName,
    Follow,
    Vote,
    RaceTimer,
    RaceStart,
    Lagometer,
    SurfaceInspector,
    Speedometer,
    SpeedometerJumps,
    SpeedGraph,
    StrafeGuide,
    AccelMeter,
    VelocityCompass,
    GroundSpeed,
    JumpHeight,
    JumpDistance,
    VerticalSpeed,
    YawSpeed,
    /// DinurdoJK `cg_killfeed`: top-right obituary list.
    KillFeed,
    DepthMeter,
}

impl HudElementId {
    // SurfaceInspector is intentionally excluded: the trace panel it used to
    // position is now the clickable `OverlayMode::Trace` egui menu, which
    // isn't a draggable HUD element. The variant, its cvar prefix and its
    // offset field stay (see `element`/`element_mut`) so old configs still load.
    pub const ALL: [Self; 32] = [
        Self::Health,
        Self::Shield,
        Self::Ammo,
        Self::Force,
        Self::Score,
        Self::MiniScores,
        Self::FlagStatus,
        Self::EnemyInfo,
        Self::Powerups,
        Self::MovementKeys,
        Self::Fps,
        Self::Chat,
        Self::CenterPrint,
        Self::CrosshairName,
        Self::Follow,
        Self::Vote,
        Self::RaceTimer,
        Self::RaceStart,
        Self::Lagometer,
        Self::Speedometer,
        Self::SpeedometerJumps,
        Self::SpeedGraph,
        Self::StrafeGuide,
        Self::AccelMeter,
        Self::VelocityCompass,
        Self::GroundSpeed,
        Self::JumpHeight,
        Self::JumpDistance,
        Self::VerticalSpeed,
        Self::YawSpeed,
        Self::KillFeed,
        Self::DepthMeter,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Health => "HEALTH",
            Self::Shield => "SHIELD",
            Self::Ammo => "AMMO / STYLE",
            Self::Force => "FORCE",
            Self::Score => "HUD SCORE",
            Self::MiniScores => "TEAM / DUEL SCORES",
            Self::FlagStatus => "FLAG STATUS",
            Self::EnemyInfo => "ENEMY INFO",
            Self::Powerups => "POWERUP TIMERS",
            Self::MovementKeys => "MOVEMENT KEYS",
            Self::Fps => "FPS / PERF",
            Self::Chat => "CHAT",
            Self::CenterPrint => "CENTER PRINT",
            Self::CrosshairName => "CROSSHAIR NAME",
            Self::Follow => "FOLLOW NAME",
            Self::Vote => "VOTE",
            Self::RaceTimer => "RACE TIMER",
            Self::RaceStart => "RACE START SPEED",
            Self::Lagometer => "LAGOMETER",
            Self::SurfaceInspector => "TRACE INSPECTOR",
            Self::Speedometer => "SPEEDOMETER",
            Self::SpeedometerJumps => "SPEEDOMETER JUMPS",
            Self::SpeedGraph => "SPEED GRAPH",
            Self::StrafeGuide => "STRAFE GUIDE",
            Self::AccelMeter => "ACCELERATION METER",
            Self::VelocityCompass => "VELOCITY COMPASS",
            Self::GroundSpeed => "PRE-SPEED",
            Self::JumpHeight => "JUMP HEIGHT",
            Self::JumpDistance => "JUMP DISTANCE",
            Self::VerticalSpeed => "VERTICAL SPEED",
            Self::YawSpeed => "YAW SPEED",
            Self::KillFeed => "KILL FEED",
            Self::DepthMeter => "DEPTH METER",

        }
    }

    pub fn cvar_name(self) -> &'static str {
        match self {
            Self::Health => "cg_hudHealth",
            Self::Shield => "cg_hudShield",
            Self::Ammo => "cg_hudAmmo",
            Self::Force => "cg_hudForce",
            Self::Score => "cg_hudScore",
            Self::MiniScores => "cg_hudMiniScores",
            Self::FlagStatus => "cg_hudFlagStatus",
            Self::EnemyInfo => "cg_hudEnemyInfo",
            Self::Powerups => "cg_hudPowerups",
            Self::MovementKeys => "cg_hudMovementKeys",
            Self::Fps => "cg_hudFps",
            Self::Chat => "cg_hudChat",
            Self::CenterPrint => "cg_hudCenterPrint",
            Self::CrosshairName => "cg_hudCrosshairName",
            Self::Follow => "cg_hudFollow",
            Self::Vote => "cg_hudVote",
            Self::RaceTimer => "cg_hudRaceTimer",
            Self::RaceStart => "cg_hudRaceStart",
            Self::Lagometer => "cg_hudLagometer",
            Self::SurfaceInspector => "cg_hudSurfaceInspector",
            Self::Speedometer => "cg_hudSpeedometer",
            Self::SpeedometerJumps => "cg_hudSpeedometerJumps",
            Self::SpeedGraph => "cg_hudSpeedGraph",
            Self::StrafeGuide => "cg_hudStrafeGuide",
            Self::AccelMeter => "cg_hudAccelMeter",
            Self::VelocityCompass => "cg_hudVelocityCompass",
            Self::GroundSpeed => "cg_hudGroundSpeed",
            Self::JumpHeight => "cg_hudJumpHeight",
            Self::JumpDistance => "cg_hudJumpDistance",
            Self::VerticalSpeed => "cg_hudVerticalSpeed",
            Self::YawSpeed => "cg_hudYawSpeed",
            Self::KillFeed => "cg_hudKillFeed",
            Self::DepthMeter => "cg_hudDepthMeter",

        }
    }

    pub fn from_cvar(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|id| id.cvar_name().eq_ignore_ascii_case(name))
    }

    /// The original four panels position themselves from a screen anchor. Every
    /// other element keeps its own stock layout (cvar-driven 640x480 positions,
    /// text flow, ...) and its layout is an offset/scale applied on top of it.
    pub fn is_anchored(self) -> bool {
        matches!(self, Self::Health | Self::Shield | Self::Ammo | Self::Force)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HudAnchor {
    TopLeft,
    TopCenter,
    TopRight,
    CenterLeft,
    Center,
    CenterRight,
    BottomLeft,
    BottomCenter,
    BottomRight,
}

impl HudAnchor {
    pub fn short_name(self) -> &'static str {
        match self {
            Self::TopLeft => "tl",
            Self::TopCenter => "tc",
            Self::TopRight => "tr",
            Self::CenterLeft => "cl",
            Self::Center => "c",
            Self::CenterRight => "cr",
            Self::BottomLeft => "bl",
            Self::BottomCenter => "bc",
            Self::BottomRight => "br",
        }
    }

    pub fn from_config(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "tl" | "topleft" => Some(Self::TopLeft),
            "tc" | "topcenter" => Some(Self::TopCenter),
            "tr" | "topright" => Some(Self::TopRight),
            "cl" | "centerleft" => Some(Self::CenterLeft),
            "c" | "center" => Some(Self::Center),
            "cr" | "centerright" => Some(Self::CenterRight),
            "bl" | "bottomleft" => Some(Self::BottomLeft),
            "bc" | "bottomcenter" => Some(Self::BottomCenter),
            "br" | "bottomright" => Some(Self::BottomRight),
            _ => None,
        }
    }

    pub(in crate::ui) fn screen_fraction(self) -> [f32; 2] {
        match self {
            Self::TopLeft => [0.0, 0.0],
            Self::TopCenter => [0.5, 0.0],
            Self::TopRight => [1.0, 0.0],
            Self::CenterLeft => [0.0, 0.5],
            Self::Center => [0.5, 0.5],
            Self::CenterRight => [1.0, 0.5],
            Self::BottomLeft => [0.0, 1.0],
            Self::BottomCenter => [0.5, 1.0],
            Self::BottomRight => [1.0, 1.0],
        }
    }

    pub(in crate::ui) fn element_fraction(self) -> [f32; 2] {
        self.screen_fraction()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HudElementLayout {
    pub anchor: HudAnchor,
    /// X/Y offset in fixed 1280x720 HUD reference units, independent of the
    /// framebuffer resolution. Positive X is right, positive Y is down.
    /// The cvar stores these units directly: no viewport or migration metadata.
    pub offset: [f32; 2],
    pub scale: f32,
    /// Independent bounds size. Currently used by the chat box so resizing its
    /// area changes wrapping/capacity without stretching the glyphs.
    pub extent: [f32; 2],
}

impl HudElementLayout {
    pub fn to_config(self) -> String {
        format!(
            "{} {:.3} {:.3} {:.3} {:.3} {:.3}",
            self.anchor.short_name(),
            self.offset[0],
            self.offset[1],
            self.scale,
            self.extent[0],
            self.extent[1]
        )
    }

    pub fn from_config(value: &str) -> Option<Self> {
        let mut words = value.split_whitespace();
        let anchor = HudAnchor::from_config(words.next()?)?;
        let x = words.next()?.parse::<f32>().ok()?;
        let y = words.next()?.parse::<f32>().ok()?;
        let scale = words.next()?.parse::<f32>().ok()?;
        let extent_x = words
            .next()
            .map(str::parse::<f32>)
            .transpose()
            .ok()?
            .unwrap_or(1.0);
        let extent_y = words
            .next()
            .map(str::parse::<f32>)
            .transpose()
            .ok()?
            .unwrap_or(1.0);
        if words.next().is_some()
            || !x.is_finite()
            || !y.is_finite()
            || !scale.is_finite()
            || !extent_x.is_finite()
            || !extent_y.is_finite()
        {
            return None;
        }
        Some(Self {
            anchor,
            offset: [x.clamp(-16384.0, 16384.0), y.clamp(-16384.0, 16384.0)],
            scale: scale.clamp(0.5, 2.0),
            extent: [extent_x.clamp(0.25, 4.0), extent_y.clamp(0.25, 8.0)],
        })
    }
}


/// All gameplay HUD position cvars use this fixed virtual reference space.
/// Only convert at pixel-based render/editor boundaries; never modify saved
/// values in response to resizing, fullscreen changes, or renderer restarts.
const HUD_REFERENCE_WIDTH: f32 = 1280.0;
const HUD_REFERENCE_HEIGHT: f32 = 720.0;

pub fn hud_offset_to_pixels(offset: [f32; 2], w: u32, h: u32) -> [f32; 2] {
    [offset[0] * w as f32 / HUD_REFERENCE_WIDTH,
     offset[1] * h as f32 / HUD_REFERENCE_HEIGHT]
}

pub fn hud_pixel_delta_to_offset(delta: [f32; 2], w: u32, h: u32) -> [f32; 2] {
    [delta[0] * HUD_REFERENCE_WIDTH / w.max(1) as f32,
     delta[1] * HUD_REFERENCE_HEIGHT / h.max(1) as f32]
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HudLayout {
    pub health: HudElementLayout,
    pub shield: HudElementLayout,
    pub ammo: HudElementLayout,
    pub force: HudElementLayout,
    pub score: HudElementLayout,
    pub mini_scores: HudElementLayout,
    pub flag_status: HudElementLayout,
    pub enemy_info: HudElementLayout,
    pub powerups: HudElementLayout,
    pub movement_keys: HudElementLayout,
    pub fps: HudElementLayout,
    pub chat: HudElementLayout,
    pub center_print: HudElementLayout,
    pub crosshair_name: HudElementLayout,
    pub follow: HudElementLayout,
    pub vote: HudElementLayout,
    pub race_timer: HudElementLayout,
    pub race_start: HudElementLayout,
    pub lagometer: HudElementLayout,
    pub surface_inspector: HudElementLayout,
    pub speedometer: HudElementLayout,
    pub speedometer_jumps: HudElementLayout,
    pub speed_graph: HudElementLayout,
    pub strafe_guide: HudElementLayout,
    pub accel_meter: HudElementLayout,
    pub velocity_compass: HudElementLayout,
    pub ground_speed: HudElementLayout,
    pub jump_height: HudElementLayout,
    pub jump_distance: HudElementLayout,
    pub vertical_speed: HudElementLayout,
    pub yaw_speed: HudElementLayout,
    pub kill_feed: HudElementLayout,
    pub depth_meter: HudElementLayout,
    pub depth_meter_enabled: bool,
    pub depth_meter_color: [f32; 3],

    pub snap_to_grid: bool,
    pub grid_size: f32,
}

/// Layout of an element that has no anchor of its own: no offset, stock scale.
pub(in crate::ui) const HUD_UNMOVED: HudElementLayout = HudElementLayout {
    anchor: HudAnchor::TopLeft,
    offset: [0.0, 0.0],
    scale: 1.0,
    extent: [1.0, 1.0],
};

impl Default for HudLayout {
    fn default() -> Self {
        Self {
            score: HudElementLayout { offset: [-0.49, 37.91], scale: 0.991, ..HUD_UNMOVED },
            mini_scores: HudElementLayout { offset: [2.825, 1.946], scale: 0.996, ..HUD_UNMOVED },
            flag_status: HUD_UNMOVED,
            enemy_info: HudElementLayout { offset: [-3.937, 0.0], scale: 1.007, ..HUD_UNMOVED },
            powerups: HUD_UNMOVED,
            movement_keys: HudElementLayout { offset: [-2.0, 0.0], ..HUD_UNMOVED },
            fps: HudElementLayout { offset: [-2.232, 3.89], scale: 0.983, ..HUD_UNMOVED },
            chat: HudElementLayout { offset: [30.0, -213.176], scale: 1.599, extent: [0.408, 1.15], ..HUD_UNMOVED },
            center_print: HUD_UNMOVED,
            crosshair_name: HudElementLayout { offset: [0.1, -2.099], scale: 0.996, ..HUD_UNMOVED },
            follow: HudElementLayout { offset: [4.0, 0.5], ..HUD_UNMOVED },
            vote: HudElementLayout { offset: [-2.47, -3.365], scale: 1.004, ..HUD_UNMOVED },
            race_timer: HudElementLayout { offset: [-7.0, -150.0], ..HUD_UNMOVED },
            race_start: HUD_UNMOVED,
            lagometer: HudElementLayout { offset: [-1.364, -31.528], scale: 1.007, ..HUD_UNMOVED },
            surface_inspector: HUD_UNMOVED,
            speedometer: HudElementLayout { offset: [-72.0, 25.833], ..HUD_UNMOVED },
            speedometer_jumps: HudElementLayout { offset: [-1.537, -2.775], scale: 1.005, ..HUD_UNMOVED },
            speed_graph: HudElementLayout { offset: [0.325, 3.901], scale: 0.996, ..HUD_UNMOVED },
            strafe_guide: HudElementLayout { offset: [0.0, 4.0], ..HUD_UNMOVED },
            accel_meter: HudElementLayout { offset: [-388.0, 183.0], ..HUD_UNMOVED },
            velocity_compass: HUD_UNMOVED,
            ground_speed: HudElementLayout { offset: [-209.333, 204.333], ..HUD_UNMOVED },
            jump_height: HudElementLayout { offset: [-121.333, 174.333], ..HUD_UNMOVED },
            jump_distance: HUD_UNMOVED,
            vertical_speed: HudElementLayout { offset: [-3.05, -2.725], scale: 0.99, ..HUD_UNMOVED },
            yaw_speed: HudElementLayout { offset: [2.95, -2.725], scale: 0.99, ..HUD_UNMOVED },
            kill_feed: HudElementLayout { offset: [0.0, -3.0], ..HUD_UNMOVED },
            depth_meter: HUD_UNMOVED,
            depth_meter_enabled: true,
            depth_meter_color: [1.0; 3],

            // Authored default placements, taken from Bucky.cfg.
            health: HudElementLayout {
                anchor: HudAnchor::BottomLeft,
                offset: [24.0, -52.0],
                scale: 1.0,
                extent: [1.0, 1.0],
            },
            shield: HudElementLayout {
                anchor: HudAnchor::BottomLeft,
                offset: [24.0, -24.0],
                scale: 1.0,
                extent: [1.0, 1.0],
            },
            ammo: HudElementLayout {
                anchor: HudAnchor::BottomRight,
                offset: [-20.0, -52.0],
                scale: 1.0,
                extent: [1.0, 1.0],
            },
            force: HudElementLayout {
                anchor: HudAnchor::BottomRight,
                offset: [-24.0, -24.0],
                scale: 1.0,
                extent: [1.0, 1.0],
            },
            snap_to_grid: true,
            grid_size: 8.0,
        }
    }
}

impl HudLayout {
    pub fn element(self, id: HudElementId) -> HudElementLayout {
        match id {
            HudElementId::Health => self.health,
            HudElementId::Shield => self.shield,
            HudElementId::Ammo => self.ammo,
            HudElementId::Force => self.force,
            HudElementId::Score => self.score,
            HudElementId::MiniScores => self.mini_scores,
            HudElementId::FlagStatus => self.flag_status,
            HudElementId::EnemyInfo => self.enemy_info,
            HudElementId::Powerups => self.powerups,
            HudElementId::MovementKeys => self.movement_keys,
            HudElementId::Fps => self.fps,
            HudElementId::Chat => self.chat,
            HudElementId::CenterPrint => self.center_print,
            HudElementId::CrosshairName => self.crosshair_name,
            HudElementId::Follow => self.follow,
            HudElementId::Vote => self.vote,
            HudElementId::RaceTimer => self.race_timer,
            HudElementId::RaceStart => self.race_start,
            HudElementId::Lagometer => self.lagometer,
            HudElementId::SurfaceInspector => self.surface_inspector,
            HudElementId::Speedometer => self.speedometer,
            HudElementId::SpeedometerJumps => self.speedometer_jumps,
            HudElementId::SpeedGraph => self.speed_graph,
            HudElementId::StrafeGuide => self.strafe_guide,
            HudElementId::AccelMeter => self.accel_meter,
            HudElementId::VelocityCompass => self.velocity_compass,
            HudElementId::GroundSpeed => self.ground_speed,
            HudElementId::JumpHeight => self.jump_height,
            HudElementId::JumpDistance => self.jump_distance,
            HudElementId::VerticalSpeed => self.vertical_speed,
            HudElementId::YawSpeed => self.yaw_speed,
            HudElementId::KillFeed => self.kill_feed,
            HudElementId::DepthMeter => self.depth_meter,

        }
    }

    pub fn element_mut(&mut self, id: HudElementId) -> &mut HudElementLayout {
        match id {
            HudElementId::Health => &mut self.health,
            HudElementId::Shield => &mut self.shield,
            HudElementId::Ammo => &mut self.ammo,
            HudElementId::Force => &mut self.force,
            HudElementId::Score => &mut self.score,
            HudElementId::MiniScores => &mut self.mini_scores,
            HudElementId::FlagStatus => &mut self.flag_status,
            HudElementId::EnemyInfo => &mut self.enemy_info,
            HudElementId::Powerups => &mut self.powerups,
            HudElementId::MovementKeys => &mut self.movement_keys,
            HudElementId::Fps => &mut self.fps,
            HudElementId::Chat => &mut self.chat,
            HudElementId::CenterPrint => &mut self.center_print,
            HudElementId::CrosshairName => &mut self.crosshair_name,
            HudElementId::Follow => &mut self.follow,
            HudElementId::Vote => &mut self.vote,
            HudElementId::RaceTimer => &mut self.race_timer,
            HudElementId::RaceStart => &mut self.race_start,
            HudElementId::Lagometer => &mut self.lagometer,
            HudElementId::SurfaceInspector => &mut self.surface_inspector,
            HudElementId::Speedometer => &mut self.speedometer,
            HudElementId::SpeedometerJumps => &mut self.speedometer_jumps,
            HudElementId::SpeedGraph => &mut self.speed_graph,
            HudElementId::StrafeGuide => &mut self.strafe_guide,
            HudElementId::AccelMeter => &mut self.accel_meter,
            HudElementId::VelocityCompass => &mut self.velocity_compass,
            HudElementId::GroundSpeed => &mut self.ground_speed,
            HudElementId::JumpHeight => &mut self.jump_height,
            HudElementId::JumpDistance => &mut self.jump_distance,
            HudElementId::VerticalSpeed => &mut self.vertical_speed,
            HudElementId::YawSpeed => &mut self.yaw_speed,
            HudElementId::KillFeed => &mut self.kill_feed,
            HudElementId::DepthMeter => &mut self.depth_meter,

        }
    }

    pub fn reset_element(&mut self, id: HudElementId) {
        *self.element_mut(id) = HudLayout::default().element(id);
    }

}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HudRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// The settings that decide where the non-anchored HUD elements sit on screen,
/// so the renderer and the HUD editor agree on each element's stock rectangle.
#[derive(Debug, Clone, Copy)]
pub struct HudRectContext {
    pub movement_keys: MovementKeysSettings,
    pub draw_fps: u16,
    pub hud_style: u8,
    /// Whether Native HUD uses the 80x80 JK2 panels (versus JKA 128x124).
    pub jk2_mode: bool,
    /// Two normal CTF flags, or three for MVSDK opt-in JK2 CTF3.
    pub flag_status_rows: u8,
    pub draw_timer: bool,
    /// The independently placed cg_drawScores display (Tayst mode 1/2 vs 3).
    pub mini_scores_mode: i32,
    pub score_offset: [f32; 2],
    pub gpu_enabled: bool,
    pub cull_debug: bool,
    pub thread_count: usize,
    /// `cg_raceTimer` x, y (640x480) and text size.
    pub race_timer: [f32; 3],
    /// `cg_raceStart` x, y (640x480).
    pub race_start: [f32; 2],
    pub lagometer: crate::lagometer::Settings,
    pub speedometer: crate::speedometer::Settings,
    pub strafe_helper: crate::ui::StrafeHelperSettings,
    /// The duel Enemy Info panel is up; the kill feed steps left of it.
    pub enemy_info: bool,
    /// That panel's height in 640x480 units; the score line sits under it.
    enemy_info_height: f32,
    /// How many powerup icons hang below it. The kill feed steps left of them too.
    pub powerups: u8,
    /// Approximate score line width in 640x480 units, for the editor outline.
    mini_scores_width: f32,
    /// The score line of cg_drawScores 1 and 2 is shown.
    mini_scores_line: bool,
    /// Text rows stacked in the top-right corner; the kill feed hangs below.
    pub corner_rows: u8,
}

impl HudRectContext {
    pub fn new(
        movement_keys: MovementKeysSettings,
        video: &VideoSettings,
        perf: &PerfStats,
        thread_count: usize,
        race: &crate::japro_cg::JaproCgame,
        strafe_helper: crate::ui::StrafeHelperSettings,
        draw_timer: bool,
        score_offset: [f32; 2],
        mini_scores_mode: i32,
    ) -> Self {
        Self {
            movement_keys,
            draw_fps: video.draw_fps,
            hud_style: video.hud_style,
            jk2_mode: false,
            flag_status_rows: 2,
            draw_timer,
            mini_scores_mode,
            score_offset,
            gpu_enabled: perf.gpu_ms.is_some(),
            cull_debug: video.cull_debug != CullDebugMode::Off,
            thread_count,
            race_timer: [race.race_timer_x, race.race_timer_y, race.race_timer_size],
            race_start: [race.race_start_x, race.race_start_y],
            lagometer: race.lagometer,
            speedometer: race.speedometer,
            strafe_helper,
            enemy_info: false,
            enemy_info_height: 101.0,
            powerups: 0,
            mini_scores_width: 59.0,
            mini_scores_line: false,
            corner_rows: u8::from(crate::performance::overlay::corner(video.draw_fps) != 0) + u8::from(draw_timer),
        }
    }

    pub fn from_snapshot(ui: &UiSnapshot) -> Self {
        let mut race = crate::japro_cg::JaproCgame::default();
        if let Some(live) = ui.race_timer.as_ref() {
            race.race_timer_x = live.timer_x;
            race.race_timer_y = live.timer_y;
            race.race_timer_size = live.size;
            race.race_start_x = live.start_x;
            race.race_start_y = live.start_y;
        }
        race.speedometer = ui.speedometer_settings;
        race.lagometer = ui.lagometer_settings;
        let mut context = Self::new(
            ui.movement_keys,
            &ui.video,
            &ui.perf,
            super::super::ThreadPerfStats::listed_count(&ui.threads),
            &race,
            ui.strafe_helper,
            ui.game_timer.is_some(),
            ui.hud_score.as_ref().map_or([0.0; 2], |score| score.offset),
            1,
        );
        context.jk2_mode = ui.jk2_mode;
        context.flag_status_rows = ui.jk2_flags.len().clamp(2, 3) as u8;
        context.set_corner_content(ui.mini_scores.as_ref(), ui.enemy_info.as_ref());
        context.powerups = ui.powerups.len().min(16) as u8;
        context
    }

    /// What is drawn in the upper-right stack. The score line, enemy panel and
    /// kill feed outlines all depend on it.
    pub fn set_corner_content(
        &mut self,
        scores: Option<&crate::ui::UiMiniScores>,
        enemy: Option<&crate::ui::UiEnemyInfo>,
    ) {
        self.enemy_info = enemy.is_some();
        if let Some(enemy) = enemy {
            self.enemy_info_height = super::scores::enemy_info_extent(enemy);
        }
        let mut corner_line = false;
        match scores {
            Some(crate::ui::UiMiniScores::Team { mode, red, blue }) => {
                self.mini_scores_mode = *mode;
                corner_line = *mode != 3;
                let label = super::scores::mini_scores_label(*mode, *red, *blue);
                self.mini_scores_width = crate::ui::visible_jka_chars(&label) as f32 * 3.9;
            }
            Some(crate::ui::UiMiniScores::Duel { .. }) => self.mini_scores_mode = 3,
            None => {}
        }
        self.mini_scores_line = corner_line;
        self.corner_rows = u8::from(crate::performance::overlay::corner(self.draw_fps) != 0)
            + u8::from(self.draw_timer)
            + u8::from(corner_line);
    }
}

/// Shared portrait geometry for the native shader, text stack and HUD editor.
pub fn enemy_info_icon_rect(draw_fps: u16, draw_timer: bool, w: u32, h: u32) -> HudRect {
    let sy = h as f32 / 480.0;
    // `draw_fps` is the cg_drawFPS mask; only what sits in the corner counts.
    let draw_fps = crate::performance::overlay::corner(draw_fps);
    // DinJK's FPS/timer are screen-pixel text. Keep TaystJK's visible gap
    // (8 virtual units) below them, rather than reserving full legacy rows.
    let bottom = if draw_timer {
        if draw_fps == 1 { 47.0 } else { 25.0 }
    } else if draw_fps != 0 { 25.0 } else { 0.0 };
    HudRect {
        x: w as f32 - 65.0 * sy,
        y: bottom + if bottom > 0.0 { 8.0 * sy } else { 5.0 * sy },
        width: 60.0 * sy,
        height: 60.0 * sy,
    }
}

/// Stock bounds the editor outlines; text elements are sized for typical content.
pub fn hud_stock_rect(
    id: HudElementId,
    ctx: &HudRectContext,
    w: u32,
    h: u32,
) -> HudRect {
    let (sx, sy) = (w as f32 / 640.0, h as f32 / 480.0);
    let virtual_rect = |x: f32, y: f32, width: f32, height: f32| HudRect {
        x: x * sx,
        y: y * sy,
        width: width * sx,
        height: height * sy,
    };
    match id {
        HudElementId::MovementKeys => {
            let mut settings = ctx.movement_keys;
            settings.mode = settings.mode.clamp(1, 4);
            let Some((tile, x, y)) = movement_keys_origin(&settings, w, h) else {
                return HudRect {
                    x: 0.0,
                    y: 0.0,
                    width: 0.0,
                    height: 0.0,
                };
            };
            let first_col = if settings.walk { -1.0 } else { 0.0 };
            let last_col = if settings.mode == 2 { 4.0 } else { 3.0 };
            let rows = if settings.mode >= 3 { 3.0 } else { 2.0 };
            HudRect {
                x: x + first_col * tile,
                y,
                width: (last_col - first_col) * tile,
                height: rows * tile,
            }
        }
        HudElementId::Fps if crate::performance::overlay::corner(ctx.draw_fps) == 2 => {
            let [x, y, width, height] = perf_column_rect(w, h, crate::ui::ColumnInputs {
                flags: ctx.draw_fps, gpu: ctx.gpu_enabled,
                cull: ctx.cull_debug, threads: ctx.thread_count,
            });
            HudRect { x, y, width, height }
        }
        HudElementId::Fps => {
            // Stable editor bounds; the live text is right-aligned within them.
            let width = 8.0 * 6.0 * 1.55;
            HudRect {
                x: (w as f32 - 12.0 - width).max(12.0),
                y: 12.0,
                width,
                height: 13.0,
            }
        }
        HudElementId::Score => {
            // TaystJK's score is right-aligned to the left side of the right
            // player HUD. Keep this stock location separate from the editable
            // Force panel so either HUD element can move independently.
            let force = hud_element_rect(HudElementId::Force, HudLayout::default().force, ctx, w, h);
            let ratio = crate::lagometer::width_ratio_coef(w, h);
            let right = force.x - 8.0 * sy + ctx.score_offset[0] * sy * ratio;
            let bottom = force.y + force.height - (7.0 + ctx.score_offset[1]) * sy;
            HudRect { x: right - 122.0*sy, y: bottom - 38.0*sy,
                      width: 122.0*sy, height: 38.0*sy }
        }
        HudElementId::MiniScores => {
            // Match the actual cg_drawScores drawing origin in hud/scores.rs.
            // A separate layout leaves cg_drawScore's Force-adjacent readout alone.
            if ctx.mini_scores_mode == 3 {
                // The centred 2-box and duel layouts are symmetric about x=320.
                virtual_rect(265.0, 8.0, 110.0, 30.0)
            } else {
                let rows = (crate::performance::overlay::corner(ctx.draw_fps) != 0) as u8 as f32
                    + ctx.draw_timer as u8 as f32;
                // The upper-right stack uses square HUD glyphs, not a stretched
                // full-screen width.
                let width = ctx.mini_scores_width * sy;
                HudRect {
                    x: (w as f32 - 10.0 - width).max(8.0),
                    y: if ctx.enemy_info {
                        enemy_info_icon_rect(ctx.draw_fps, ctx.draw_timer, w, h).y
                            + ctx.enemy_info_height * sy
                    } else { (12.0 + rows * 22.0) * sy },
                    width,
                    height: 12.0 * sy,
                }
            }
        }
        // Match build_enhanced_flag_status: both icon and carrier text use
        // the 640x480 vertical unit, including on widescreen displays.
        HudElementId::FlagStatus => HudRect {
            x: 3.0 * sy, y: 66.0 * sy, width: 310.0 * sy,
            height: (32.0 + 38.0 * (ctx.flag_status_rows.clamp(2, 3) - 1) as f32) * sy,
        },
        HudElementId::EnemyInfo => {
            let icon = enemy_info_icon_rect(ctx.draw_fps, ctx.draw_timer, w, h);
            // Same right edge and square projection as the native icon/text.
            HudRect { x: w as f32 - 140.0 * sy, y: icon.y,
                width: 135.0 * sy, height: 127.0 * sy }
        }
        // CG_DrawUpperRight: 16 units below the enemy panel and the mini score line.
        HudElementId::Powerups => {
            use super::powerups::{FROM_RIGHT, STEP, WIDTH};
            let score_line = f32::from(u8::from(ctx.mini_scores_line)) * 15.0 * sy;
            let above = if ctx.enemy_info {
                enemy_info_icon_rect(ctx.draw_fps, ctx.draw_timer, w, h).y + ctx.enemy_info_height * sy
            } else {
                // The FPS and timer rows are screen-pixel text.
                (enemy_info_icon_rect(ctx.draw_fps, ctx.draw_timer, w, h).y - 5.0 * sy).max(0.0)
            };
            HudRect {
                x: w as f32 - FROM_RIGHT * sy, y: above + score_line + 16.0 * sy,
                width: WIDTH * sy, height: STEP * f32::from(ctx.powerups.max(1)) * sy,
            }
        }
        HudElementId::Chat => HudRect {
            x: 30.0 * sx, y: 373.0 * sy, width: CHATBOX_CUTOFF * sy, height: 52.0 * sy,
        },
        HudElementId::CenterPrint => HudRect {
            x: (w as f32 - 300.0 * sy) * 0.5, y: 126.0 * sy, width: 300.0 * sy, height: 36.0 * sy,
        },
        HudElementId::CrosshairName => HudRect {
            x: (w as f32 - 200.0 * sy) * 0.5, y: 168.0 * sy, width: 200.0 * sy, height: 22.0 * sy,
        },
        HudElementId::Follow => HudRect {
            x: 4.0 * sx, y: 14.0 * sy, width: 160.0 * sy, height: 16.0 * sy,
        },
        HudElementId::Vote => HudRect {
            x: 4.0 * sx, y: 62.0 * sy, width: 340.0 * sy, height: 30.0 * sy,
        },
        HudElementId::RaceTimer => {
            let k = ctx.race_timer[2] / 0.75;
            virtual_rect(ctx.race_timer[0], ctx.race_timer[1], 80.0 * k, 60.0 * k)
        }
        HudElementId::RaceStart => {
            let k = ctx.race_timer[2] / 0.75;
            virtual_rect(ctx.race_start[0], ctx.race_start[1], 80.0 * k, 20.0 * k)
        }
        HudElementId::Lagometer => {
            let lag = ctx.lagometer;
            let coef = crate::lagometer::width_ratio_coef(w, h);
            let x = 640.0 - lag.x as f32 * coef;
            let y = 480.0 - lag.y as f32 - 16.0;
            let height = if lag.mode == 4 { 60.0 } else { 48.0 };
            virtual_rect(x - coef, y, 49.0 * coef, height)
        }
        HudElementId::Speedometer => {
            // The actual speedometer configuration is authored in 640x480
            // coordinates (jaPRO defaults: x=132, y=459). Do not force the
            // HUD editor and both render providers into the screen center.
            let speed = ctx.speedometer;
            HudRect {
                x: speed.x * sx,
                // The numeric speed line uses the same 20-unit, centred
                // text row as pre-speed, vertical speed, yaw and jump history.
                y: (speed.y - 14.0) * sy,
                width: 124.0 * sy,
                height: 20.0 * sy,
            }
        }
        HudElementId::SpeedometerJumps => {
            let s = &ctx.speedometer;
            let rows = ((s.jumps.clamp(1, 511) + 4) / 5) as f32;
            HudRect { x: s.jumps_x * sx, y: (s.jumps_y + 96.0) * sy,
                      width: 260.0 * sy, height: 20.0 * rows * sy }
        }
        HudElementId::SpeedGraph => {
            use crate::speedometer::flag;
            let flags = ctx.speedometer.flags;
            if flags & flag::SPEEDGRAPHOLD != 0 && flags & flag::SPEEDGRAPH == 0 {
                let coef = crate::lagometer::width_ratio_coef(w, h);
                let (x, y) = crate::lagometer::speed_graph_origin(&ctx.lagometer, coef);
                let framed = matches!(ctx.lagometer.mode, 1 | 2);
                virtual_rect(x - coef, if framed {y} else {y-96.0}, 49.0*coef, if framed {48.0} else {144.0})
            } else {
                HudRect { x: 245.0 * sx, y: 368.0 * sy,
                          width: 150.0 * sy, height: 22.0 * sy }
            }
        }
        HudElementId::StrafeGuide => {
            let flags = ctx.strafe_helper.flags;
            if flags & crate::ui::SHELPER_WARSOW_HUD != 0 { virtual_rect(80.0, 168.0, 480.0, 20.0) }
            else if flags & crate::ui::SHELPER_XONOTIC != 0 { virtual_rect(192.0, 260.0, 256.0, 26.0) }
            else if flags & crate::ui::SHELPER_Q3DF != 0 { virtual_rect(0.0, 268.0, 640.0, 12.0) }
            else { virtual_rect(0.0, 240.0, 640.0, 240.0) }
        }
        HudElementId::VelocityCompass => virtual_rect(0.0, 288.0, 640.0, 32.0),
        HudElementId::DepthMeter => {
            // Match the text line box; keep the handle and text aligned at any aspect.
            let line = 14.0 * sy;
            HudRect { x: w as f32 * 0.5 - 5.0 * line, y: 82.0 * sy,
                width: 10.0 * line, height: line }
        }
        // Same column `killfeed::build_killfeed` draws into, six rows tall.
        HudElementId::KillFeed => {
            let [x, y, width, height] =
                crate::ui::killfeed::column_bounds(w, h, ctx.corner_rows, ctx.enemy_info || ctx.powerups != 0);
            HudRect { x, y, width, height }
        }
        HudElementId::AccelMeter if ctx.strafe_helper.flags & crate::ui::SHELPER_Q3DF_ACCEL != 0 => virtual_rect(210.0, 232.0, 220.0, 16.0),
        HudElementId::AccelMeter | HudElementId::GroundSpeed | HudElementId::JumpHeight
        | HudElementId::JumpDistance | HudElementId::VerticalSpeed | HudElementId::YawSpeed => {
            let [x,y] = crate::speedometer::component_origin(id, &ctx.speedometer);
            virtual_rect(x-2.0, y-14.0, if id == HudElementId::AccelMeter {42.0} else {70.0}, 20.0)
        }
        HudElementId::SurfaceInspector => {
            let (x, y, width) = surface_inspector_frame(w);
            HudRect {
                x,
                y,
                width,
                height: 300.0_f32.min((h as f32 - y - 18.0).max(0.0)),
            }
        }
        HudElementId::Health | HudElementId::Shield | HudElementId::Ammo | HudElementId::Force => {
            HudRect {
                x: 0.0,
                y: 0.0,
                width: 0.0,
                height: 0.0,
            }
        }
    }
}


/// Convert a freeform scale to a scale that makes the displayed rectangle's
/// width OR height an exact grid multiple. These HUD elements use uniform scale
/// (nonuniform scaling would distort fonts/icons), so both dimensions cannot
/// always be multiples simultaneously. Pick the closest achievable scale.
pub fn snap_hud_scale_to_grid(
    id: HudElementId, mut layout: HudElementLayout, requested: f32,
    ctx: &HudRectContext, w: u32, h: u32, grid: f32,
) -> f32 {
    layout.scale = 1.0;
    let base = hud_element_rect(id, layout, ctx, w, h);
    snap_hud_dimensions_scale([base.width, base.height], requested, grid)
}

/// The scale quantizer shared by gameplay and Studio (whose grid is expressed
/// in its 1280x720 reference coordinates rather than the output framebuffer).
pub fn snap_hud_dimensions_scale(dimensions: [f32; 2], requested: f32, grid: f32) -> f32 {
    let mut best = requested.clamp(0.5, 2.0);
    let mut error = f32::INFINITY;
    for dimension in dimensions {
        if dimension < 1.0 || !dimension.is_finite() { continue; }
        let candidate = ((dimension * requested / grid).round().max(1.0) * grid
            / dimension).clamp(0.5, 2.0);
        let candidate_error = (candidate - requested).abs();
        if candidate_error < error {
            error = candidate_error;
            best = candidate;
        }
    }
    best
}

/// Snap the *actual screen rectangle*, not the stored offset. Offsets are
/// relative to different stock positions/anchors and cannot be snapped to a
/// screen-wide grid directly. Neighbor candidates include aligned near edges,
/// matched opposite edges, and touching edges, with each axis independent.
/// Position is returned in the same coordinates as `moving`.
pub fn snap_hud_rect_position(
    moving: HudRect, neighbors: impl IntoIterator<Item = HudRect>,
    grid: f32, threshold: f32, nearby: f32,
) -> ([f32; 2], [bool; 2]) {
    let mut position = [
        (moving.x / grid).round() * grid,
        (moving.y / grid).round() * grid,
    ];
    let mut distances = [threshold, threshold];
    let mut matched = [false, false];
    for neighbor in neighbors {
        if neighbor.width <= 0.0 || neighbor.height <= 0.0 { continue; }
        let gap_x = (neighbor.x - (moving.x + moving.width))
            .max(moving.x - (neighbor.x + neighbor.width)).max(0.0);
        let gap_y = (neighbor.y - (moving.y + moving.height))
            .max(moving.y - (neighbor.y + neighbor.height)).max(0.0);
        // Compare X edges for horizontally adjacent or stacked panels, and Y
        // edges for vertically adjacent or side-by-side panels.
        if gap_y <= nearby {
            for x in [neighbor.x, neighbor.x + neighbor.width - moving.width,
                      neighbor.x - moving.width, neighbor.x + neighbor.width] {
                let diff = (moving.x - x).abs();
                if diff < distances[0] { distances[0] = diff; position[0] = x; matched[0] = true; }
            }
        }
        if gap_x <= nearby {
            for y in [neighbor.y, neighbor.y + neighbor.height - moving.height,
                      neighbor.y - moving.height, neighbor.y + neighbor.height] {
                let diff = (moving.y - y).abs();
                if diff < distances[1] { distances[1] = diff; position[1] = y; matched[1] = true; }
            }
        }
    }
    (position, matched)
}

/// Quantize default scales and align HUD rectangles when the user explicitly
/// resets the layout. The editor grid is measured in screen pixels, while
/// persistent offsets stay in 1280x720 reference units.
impl HudLayout {
    pub fn align_default_elements_to_grid(
        &mut self, ctx: &HudRectContext, w: u32, h: u32,
    ) -> bool {
        if !self.snap_to_grid || w == 0 || h == 0 { return false; }
        let defaults = Self::default();
        let grid = self.grid_size.clamp(1.0, 64.0);
        let mut changed = false;
        for id in HudElementId::ALL {
            let original = self.element(id);
            if original != defaults.element(id) { continue; }
            let mut layout = original;
            layout.scale = snap_hud_scale_to_grid(id, layout, layout.scale, ctx, w, h, grid);
            let rect = hud_element_rect(id, layout, ctx, w, h);
            let (position, _) = snap_hud_rect_position(rect, [], grid, 0.0, 0.0);
            let delta = hud_pixel_delta_to_offset(
                [position[0] - rect.x, position[1] - rect.y], w, h);
            layout.offset[0] += delta[0];
            layout.offset[1] += delta[1];
            if layout != original {
                *self.element_mut(id) = layout;
                changed = true;
            }
        }
        changed |= self.align_all_positions_to_grid(ctx, w, h);
        changed
    }

    /// Align displayed rectangles on an explicit Reset All. Keep the snapping
    /// deltas in screen pixels, then convert before storing the HUD offsets.
    pub fn align_all_positions_to_grid(
        &mut self, ctx: &HudRectContext, w: u32, h: u32,
    ) -> bool {
        if !self.snap_to_grid || w == 0 || h == 0 { return false; }
        let grid = self.grid_size.clamp(1.0, 64.0);
        let mut changed = false;
        for id in HudElementId::ALL {
            let original = self.element(id);
            let rect = hud_element_rect(id, original, ctx, w, h);
            if rect.width <= 0.0 || rect.height <= 0.0 { continue; }
            // The grid is screen-origin anchored. Match the upper-left edge,
            // not the anchor-relative offset (which differs per HUD element).
            let dx = (rect.x / grid).round() * grid - rect.x;
            let dy = (rect.y / grid).round() * grid - rect.y;
            if dx.abs() > 0.0001 || dy.abs() > 0.0001 {
                let target = self.element_mut(id);
                let delta = hud_pixel_delta_to_offset([dx, dy], w, h);
                target.offset[0] += delta[0];
                target.offset[1] += delta[1];
                changed = true;
            }
        }
        changed
    }

    pub fn align_reset_element_to_grid(
        &mut self, id: HudElementId, ctx: &HudRectContext, w: u32, h: u32,
    ) {
        if !self.snap_to_grid { return; }
        let grid = self.grid_size.clamp(1.0, 64.0);
        let mut layout = self.element(id);
        layout.scale = snap_hud_scale_to_grid(id, layout, layout.scale, ctx, w, h, grid);
        let rect = hud_element_rect(id, layout, ctx, w, h);
        let (position, _) = snap_hud_rect_position(rect, [], grid, 0.0, 0.0);
        let delta = hud_pixel_delta_to_offset(
            [position[0] - rect.x, position[1] - rect.y], w, h);
        layout.offset[0] += delta[0];
        layout.offset[1] += delta[1];
        *self.element_mut(id) = layout;
    }
}

/// Snaps a resize to the dimensions of nearby, currently visible HUD items.
/// Operates in *screen pixels* (or preview points when passed preview bounds),
/// never grid coordinates, so it also works with non-grid-sized neighbors.
/// Axes are independent: e.g. a chat box can match the width of one adjacent
/// item and the height of another. The caller keeps the opposite drag edges fixed.
/// Returns the snapped width/height and whether each axis matched.
pub fn snap_hud_neighbor_size(
    moving: HudRect,
    neighbors: impl IntoIterator<Item = HudRect>,
    threshold: f32,
    nearby: f32,
) -> ([f32; 2], [bool; 2]) {
    let mut result = [moving.width, moving.height];
    let mut distances = [threshold, threshold];
    let mut matched = [false, false];
    for neighbor in neighbors {
        if neighbor.width <= 0.0 || neighbor.height <= 0.0 { continue; }
        // Gaps are zero when the two screen intervals overlap. Only compare
        // sizes of actual neighbors, not arbitrary HUD items far across screen.
        let gap_x = (neighbor.x - moving.x - moving.width)
            .max(moving.x - neighbor.x - neighbor.width).max(0.0);
        let gap_y = (neighbor.y - moving.y - moving.height)
            .max(moving.y - neighbor.y - neighbor.height).max(0.0);
        if gap_x > nearby || gap_y > nearby { continue; }
        for (axis, target) in [neighbor.width, neighbor.height].into_iter().enumerate() {
            // Compare against the unmodified proposed size, so iteration order
            // never determines which of several nearby items wins.
            let proposed = if axis == 0 { moving.width } else { moving.height };
            let diff = (proposed - target).abs();
            if diff < distances[axis] {
                result[axis] = target;
                distances[axis] = diff;
                matched[axis] = true;
            }
        }
    }
    (result, matched)
}

/// The corner score line is right-aligned, so it resizes from its right edge;
/// scaling from the centre would push it off screen.
fn scales_from_right(id: HudElementId, ctx: &HudRectContext) -> bool {
    id == HudElementId::MiniScores && ctx.mini_scores_mode != 3
}

fn chat_hud_anchor(w: u32, h: u32) -> [f32; 2] {
    let sy = h as f32 / 480.0;
    [30.0 * (w as f32 / 640.0), 373.0 * sy + 52.0 * sy]
}

/// Chat is scaled about the bottom-left of its stock rectangle. Keep the
/// native vertices and egui composer actions on exactly the same transform.
pub fn chat_hud_point(point: [f32; 2], layout: HudElementLayout, w: u32, h: u32) -> [f32; 2] {
    let anchor = chat_hud_anchor(w, h);
    let offset = hud_offset_to_pixels(layout.offset, w, h);
    let scale = layout.scale.clamp(0.5, 2.0);
    [anchor[0] + (point[0] - anchor[0]) * scale + offset[0],
     anchor[1] + (point[1] - anchor[1]) * scale + offset[1]]
}

/// Scale a drawn element about the centre of its stock rectangle, then shift it.
pub fn apply_hud_layout(
    vertices: &mut [UiVertex],
    id: HudElementId,
    layout: HudElementLayout,
    ctx: &HudRectContext,
    w: u32,
    h: u32,
) {
    let scale = layout.scale.clamp(0.5, 2.0);
    if (scale == 1.0 && layout.offset == [0.0, 0.0]) || w == 0 || h == 0 {
        return;
    }
    let stock = hud_stock_rect(id, ctx, w, h);
    let offset_px = hud_offset_to_pixels(layout.offset, w, h);
    // Chat's authored rectangle is bottom-left anchored: history grows upward from
    // CHATBOX_Y. Its editor rectangle uses the same anchor so scaling the chat
    // cannot visually drift outside the selected bounds. Other HUD elements keep
    // their historical centre-based scale behavior.
    let (anchor_x, anchor_y) = if id == HudElementId::Chat {
        let [x, y] = chat_hud_anchor(w, h);
        (x, y)
    } else if scales_from_right(id, ctx) {
        (stock.x + stock.width, stock.y + stock.height * 0.5)
    } else {
        (stock.x + stock.width * 0.5, stock.y + stock.height * 0.5)
    };
    let (wf, hf) = (w as f32, h as f32);
    for vertex in vertices {
        let px = (vertex.position[0] + 1.0) * 0.5 * wf;
        let py = (1.0 - vertex.position[1]) * 0.5 * hf;
        let px = anchor_x + (px - anchor_x) * scale + offset_px[0];
        let py = anchor_y + (py - anchor_y) * scale + offset_px[1];
        vertex.position = [px / wf * 2.0 - 1.0, 1.0 - py / hf * 2.0];
    }
}

/// Run `draw` and position whatever it emitted according to element `id`'s layout.
pub(in crate::ui) fn draw_placed(
    out: &mut Vec<UiVertex>,
    ui: &UiSnapshot,
    id: HudElementId,
    w: u32,
    h: u32,
    draw: impl FnOnce(&mut Vec<UiVertex>),
) {
    let start = out.len();
    draw(out);
    if out.len() > start {
        let ctx = HudRectContext::from_snapshot(ui);
        apply_hud_layout(&mut out[start..], id, ui.hud_layout.element(id), &ctx, w, h);
    }
}

/// Convert a 640x480 HUD artwork unit to physical pixels without aspect stretch.
/// Reuses the width-ratio correction already applied by other HUD components.
/// Screen positions can still be anchored independently to the left or right.
pub(in crate::ui) fn hud_art_scale(w: u32, h: u32) -> f32 {
    if w == 0 || h == 0 { return 0.0; }
    (w as f32 / 640.0) * crate::lagometer::width_ratio_coef(w, h)
}

pub fn hud_element_rect(
    id: HudElementId,
    layout: HudElementLayout,
    ctx: &HudRectContext,
    w: u32,
    h: u32,
) -> HudRect {
    let scale = layout.scale.clamp(0.5, 2.0);
    let offset_px = hud_offset_to_pixels(layout.offset, w, h);
    if !id.is_anchored() {
        let stock = hud_stock_rect(id, ctx, w, h);
        let extent = if id == HudElementId::Chat {
            layout.extent
        } else {
            [1.0, 1.0]
        };
        let (width, height) = (
            stock.width * scale * extent[0],
            stock.height * scale * extent[1],
        );
        if id == HudElementId::Chat {
            return HudRect {
                x: stock.x + offset_px[0],
                y: stock.y + stock.height + offset_px[1] - height,
                width,
                height,
            };
        }
        // Fraction of the width left of the point the element scales from.
        let pivot = if scales_from_right(id, ctx) { 1.0 } else { 0.5 };
        return HudRect {
            x: stock.x + stock.width * pivot + offset_px[0] - width * pivot,
            y: stock.y + stock.height * 0.5 + offset_px[1] - height * 0.5,
            width,
            height,
        };
    }
    // In classic mode Health and Ammo are *clusters*, not four separate bars.
    // Use the fixed retail reference, not the configurable default layout.
    // Otherwise changing defaults would cancel their movement in classic mode.
    if ctx.hud_style == 1 && matches!(id, HudElementId::Health | HudElementId::Ammo) {
        let unit = hud_art_scale(w, h);
        // Uniform size for both native games; anchoring, not artwork, takes
        // care of widescreen extra width. HUD Edit must match drawn bounds.
        let width = (if ctx.jk2_mode { 80.0 } else { 128.0 }) * unit * scale;
        let height = if ctx.jk2_mode { 80.0 } else { 124.0 } * unit * scale;
        let reference = if id == HudElementId::Health {
            HudElementLayout { anchor: HudAnchor::BottomLeft, offset: [24.0, -56.0], ..HUD_UNMOVED }
        } else {
            HudElementLayout { anchor: HudAnchor::BottomRight, offset: [-24.0, -56.0], ..HUD_UNMOVED }
        };
        let place = |entry: HudElementLayout| {
            let screen = entry.anchor.screen_fraction();
            let align = entry.anchor.element_fraction();
            let position = hud_offset_to_pixels(entry.offset, w, h);
            [screen[0] * w as f32 + position[0] - align[0] * width,
             screen[1] * h as f32 + position[1] - align[1] * height]
        };
        let actual = place(layout);
        let original = place(reference);
        return HudRect {
            x: if id == HudElementId::Health { 0.0 } else { w as f32 - width }
                + actual[0] - original[0],
            y: h as f32 - height + actual[1] - original[1],
            width, height,
        };
    }
    let base_panel_w = 216.0_f32.min((w as f32 * 0.30).max(160.0));
    let base_size = [base_panel_w, 24.0];
    let width = base_size[0] * scale;
    let height = base_size[1] * scale;
    let screen = layout.anchor.screen_fraction();
    let align = layout.anchor.element_fraction();
    let anchor_x = screen[0] * w as f32 + offset_px[0];
    let anchor_y = screen[1] * h as f32 + offset_px[1];
    HudRect {
        x: anchor_x - align[0] * width,
        y: anchor_y - align[1] * height,
        width,
        height,
    }
}

#[cfg(test)]
mod neighbor_resize_tests {
    use super::{snap_hud_neighbor_size, snap_hud_rect_position, HudRect};

    #[test]
    fn enemy_info_matches_tayst_portrait_and_keeps_native_fps_gap() {
        use super::{enemy_info_icon_rect, hud_stock_rect, hud_element_rect,
            HudElementId, HudRectContext, HUD_UNMOVED};
        for (w, h) in [(640, 480), (1920, 1080), (2560, 1440), (3440, 1440)] {
            let sy = h as f32 / 480.0;
            let mut ctx = HudRectContext::new(
                Default::default(), &Default::default(), &Default::default(),
                1, &Default::default(), Default::default(), false, [0.0; 2], 0,
            );
            ctx.draw_fps = 1;
            let icon = enemy_info_icon_rect(1, false, w, h);
            assert_eq!(icon.width, 60.0 * sy);
            assert_eq!(icon.height, icon.width);
            assert_eq!(icon.x + icon.width, w as f32 - 5.0 * sy);
            assert_eq!(icon.y - 25.0, 8.0 * sy);
            let stock = hud_stock_rect(HudElementId::EnemyInfo, &ctx, w, h);
            assert_eq!(stock.y, icon.y);
            assert_eq!(stock.x + stock.width, icon.x + icon.width);
            let mut edited = HUD_UNMOVED;
            edited.offset = [-48.0, 32.0];
            let moved = hud_element_rect(HudElementId::EnemyInfo, edited, &ctx, w, h);
            assert_eq!(moved.x, stock.x - 48.0);
            assert_eq!(moved.y, stock.y + 32.0);
            assert!(enemy_info_icon_rect(1, true, w, h).y > icon.y);
            assert_eq!(enemy_info_icon_rect(0, false, w, h).y, 5.0 * sy);
        }
    }


    #[test]
    fn bucky_hud_defaults_and_reset_match_saved_layout() {
        use super::{HudElementId, HudElementLayout, HudLayout};
        let defaults = HudLayout::default();
        let mut edited = defaults;
        for (name, value) in [
            ("cg_hudHealth", "bl 24.000 -52.000 1.000 1.000 1.000"),
            ("cg_hudShield", "bl 24.000 -24.000 1.000 1.000 1.000"),
            ("cg_hudAmmo", "br -20.000 -52.000 1.000 1.000 1.000"),
            ("cg_hudForce", "br -24.000 -24.000 1.000 1.000 1.000"),
            ("cg_hudMovementKeys", "tl -2.000 0.000 1.000 1.000 1.000"),
            ("cg_hudFps", "tl -2.232 3.890 0.983 1.000 1.000"),
            ("cg_hudChat", "tl 30.000 -213.176 1.599 0.408 1.150"),
            ("cg_hudCenterPrint", "tl 0.000 0.000 1.000 1.000 1.000"),
            ("cg_hudCrosshairName", "tl 0.100 -2.099 0.996 1.000 1.000"),
            ("cg_hudFollow", "tl 4.000 0.500 1.000 1.000 1.000"),
            ("cg_hudVote", "tl -2.470 -3.365 1.004 1.000 1.000"),
            ("cg_hudRaceTimer", "tl -7.000 -150.000 1.000 1.000 1.000"),
            ("cg_hudRaceStart", "tl 0.000 0.000 1.000 1.000 1.000"),
            ("cg_hudLagometer", "tl -1.364 -31.528 1.007 1.000 1.000"),
            ("cg_hudSpeedometer", "tl -72.000 25.833 1.000 1.000 1.000"),
            ("cg_hudSpeedometerJumps", "tl -1.537 -2.775 1.005 1.000 1.000"),
            ("cg_hudSpeedGraph", "tl 0.325 3.901 0.996 1.000 1.000"),
            ("cg_hudStrafeGuide", "tl 0.000 4.000 1.000 1.000 1.000"),
            ("cg_hudAccelMeter", "tl -388.000 183.000 1.000 1.000 1.000"),
            ("cg_hudVelocityCompass", "tl 0.000 0.000 1.000 1.000 1.000"),
            ("cg_hudGroundSpeed", "tl -209.333 204.333 1.000 1.000 1.000"),
            ("cg_hudJumpHeight", "tl -121.333 174.333 1.000 1.000 1.000"),
            ("cg_hudJumpDistance", "tl 0.000 0.000 1.000 1.000 1.000"),
            ("cg_hudVerticalSpeed", "tl -3.050 -2.725 0.990 1.000 1.000"),
            ("cg_hudYawSpeed", "tl 2.950 -2.725 0.990 1.000 1.000"),
            ("cg_hudScore", "tl -0.490 37.910 0.991 1.000 1.000"),
            ("cg_hudEnemyInfo", "tl -3.937 0.000 1.007 1.000 1.000"),
            ("cg_hudPowerups", "tl 0.000 0.000 1.000 1.000 1.000"),
            ("cg_hudMiniScores", "tl 2.825 1.946 0.996 1.000 1.000"),
            ("cg_hudKillFeed", "tl 0.000 -3.000 1.000 1.000 1.000"),
            ("cg_hudDepthMeter", "tl 0.000 0.000 1.000 1.000 1.000"),
            ("cg_hudFlagStatus", "tl 0.000 0.000 1.000 1.000 1.000"),
        ] {
            let id = HudElementId::from_cvar(name).unwrap();
            assert_eq!(defaults.element(id).to_config(), value, "{name}");
            *edited.element_mut(id) = HudElementLayout::from_config("tl 10 20 1").unwrap();
            edited.reset_element(id);
            assert_eq!(edited.element(id), defaults.element(id), "{name}");
        }
    }

    #[test]
    fn hud_cvar_offset_is_resolution_independent() {
        use super::{hud_element_rect, HudElementId, HudElementLayout, HudLayout, HudRectContext};
        let ctx = HudRectContext::new(
            Default::default(), &Default::default(), &Default::default(),
            1, &Default::default(), Default::default(), false, [0.0; 2], 0,
        );
        // The same value parsed at a new resolution must render at the same
        // relative position, and no config write or viewport rebase is needed.
        let saved = "tl 160.000 -48.000 1.000 1.000 1.000";
        let saved_layout = HudElementLayout::from_config(saved).unwrap();
        assert_eq!(saved_layout.to_config(), saved);
        let mut layout = HudLayout::default();
        layout.speedometer = saved_layout;
        let low = hud_element_rect(HudElementId::Speedometer,
            layout.speedometer, &ctx, 640, 480);
        let high = hud_element_rect(HudElementId::Speedometer,
            layout.speedometer, &ctx, 1920, 1080);
        assert!((high.x / 1920.0 - low.x / 640.0).abs() < 0.0001);
        assert!((high.y / 1080.0 - low.y / 480.0).abs() < 0.0001);
        assert_eq!(layout.speedometer.to_config(), saved);
    }

    #[test]
    fn hud_studio_and_gameplay_offsets_share_1280x720_units() {
        use super::{hud_offset_to_pixels, hud_pixel_delta_to_offset};
        let saved = [320.0, -72.0];
        assert_eq!(hud_offset_to_pixels(saved, 1280, 720), saved);
        for (w, h) in [(640,480), (1280,720), (1920,1080), (2560,1440)] {
            let projected = hud_offset_to_pixels(saved, w, h);
            let restored = hud_pixel_delta_to_offset(projected, w, h);
            assert!((restored[0] - saved[0]).abs() < 0.0001);
            assert!((restored[1] - saved[1]).abs() < 0.0001);
        }
    }

    #[test]
    fn hud_anchor_offsets_use_the_same_virtual_space() {
        use super::{hud_element_rect, HudElementId, HudLayout, HudRectContext};
        let ctx = HudRectContext::new(
            Default::default(), &Default::default(), &Default::default(),
            1, &Default::default(), Default::default(), false, [0.0; 2], 0,
        );
        let mut changed = HudLayout::default();
        changed.health.offset[0] += 20.0;
        changed.health.offset[1] -= 12.0;
        let defaults = HudLayout::default();
        for (w,h) in [(640,480),(1280,720),(2560,1440)] {
            let origin = hud_element_rect(HudElementId::Health,defaults.health,&ctx,w,h);
            let moved = hud_element_rect(HudElementId::Health,changed.health,&ctx,w,h);
            assert!(((moved.x-origin.x) * 1280.0 / w as f32 - 20.0).abs()<0.01);
            assert!(((moved.y-origin.y) * 720.0 / h as f32 + 12.0).abs()<0.01);
        }
    }

    #[test]
    fn flag_status_has_independent_archived_layout_and_stock_bounds() {
        use super::{hud_element_rect, HudElementId, HudElementLayout, HudLayout, HudRectContext};
        let id = HudElementId::from_cvar("CG_HUDFLAGSTATUS").unwrap();
        assert_eq!(id, HudElementId::FlagStatus);
        let mut layout = HudLayout::default();
        assert_eq!(layout.element(id).to_config(), "tl 0.000 0.000 1.000 1.000 1.000");
        let saved = HudElementLayout::from_config("tl 28 16 1.25").unwrap();
        *layout.element_mut(id) = saved;
        assert_eq!(layout.element(id).to_config(), saved.to_config());

        let mut ctx = HudRectContext::new(
            Default::default(), &Default::default(), &Default::default(),
            1, &Default::default(), Default::default(), false, [0.0; 2], 0,
        );
        let stock = hud_element_rect(id, super::HUD_UNMOVED, &ctx, 1280, 720);
        assert_eq!([stock.x, stock.y], [4.5, 99.0]);
        assert_eq!([stock.width, stock.height], [465.0, 105.0]);
        ctx.flag_status_rows = 3;
        let triple = hud_element_rect(id, super::HUD_UNMOVED, &ctx, 1280, 720);
        assert_eq!(triple.height, 162.0);
    }

    #[test]
    fn snaps_real_edges_to_grid_not_a_stock_relative_offset() {
        let moving=HudRect{x:237.0,y:49.0,width:233.0,height:41.0};
        let (position,matched)=snap_hud_rect_position(moving,[],8.0,12.0,32.0);
        assert_eq!(position,[240.0,48.0]);
        assert_eq!(matched,[false,false]);
    }

    #[test]
    fn touching_neighbors_override_grid_and_align_independent_axes() {
        let moving=HudRect{x:238.0,y:55.0,width:220.0,height:24.0};
        let neighbor=HudRect{x:20.0,y:56.0,width:216.0,height:24.0};
        let (position,matched)=snap_hud_rect_position(moving,[neighbor],8.0,12.0,32.0);
        assert_eq!(position,[236.0,56.0]);
        assert_eq!(matched,[true,true]);
    }

    #[test]
    fn distant_neighbors_cannot_pull_placement_off_grid() {
        let moving=HudRect{x:238.0,y:55.0,width:220.0,height:24.0};
        let neighbor=HudRect{x:20.0,y:480.0,width:216.0,height:24.0};
        assert_eq!(snap_hud_rect_position(moving,[neighbor],8.0,12.0,32.0).0,
                   [240.0,56.0]);
    }

    #[test]
    fn matches_both_dimensions_of_touching_neighbors() {
        let moving=HudRect{x:100.0,y:100.0,width:197.0,height:49.0};
        let matching=HudRect{x:300.0,y:95.0,width:200.0,height:50.0};
        assert_eq!(snap_hud_neighbor_size(moving,[matching],8.0,32.0),
            ([200.0,50.0],[true,true]));
    }

    #[test]
    fn does_not_snap_to_distant_matching_panel() {
        let moving=HudRect{x:100.0,y:100.0,width:197.0,height:49.0};
        let far=HudRect{x:1000.0,y:700.0,width:200.0,height:50.0};
        assert_eq!(snap_hud_neighbor_size(moving,[far],8.0,32.0),
            ([197.0,49.0],[false,false]));
    }

    #[test]
    fn each_axis_chooses_closest_eligible_size_independently() {
        let moving=HudRect{x:100.0,y:100.0,width:197.0,height:49.0};
        let a=HudRect{x:298.0,y:100.0,width:200.0,height:55.0};
        let b=HudRect{x:99.0,y:151.0,width:210.0,height:50.0};
        assert_eq!(snap_hud_neighbor_size(moving,[a,b],12.0,32.0),
            ([200.0,50.0],[true,true]));
    }
}
