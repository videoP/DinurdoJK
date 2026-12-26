//! Settings environment.

pub use crate::environment_settings::*;
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SaberMarkMode {
    Off,
    #[default]
    Legacy,
    Enhanced,
}

impl SaberMarkMode {
    pub const ALL: [Self; 3] = [Self::Off, Self::Legacy, Self::Enhanced];

    pub fn config_value(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Legacy => "legacy",
            Self::Enhanced => "enhanced",
        }
    }

    pub fn from_config(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "off" | "0" | "false" => Some(Self::Off),
            "legacy" | "1" | "openjk" | "classic" | "on" | "true" => Some(Self::Legacy),
            "enhanced" | "2" | "modern" | "molten" => Some(Self::Enhanced),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Legacy => "Legacy (OpenJK)",
            Self::Enhanced => "Enhanced molten",
        }
    }
}

pub const MAX_FOG_STRENGTH: f32 = 10.0;

pub const CLOUD_HEIGHT_MIN: f32 = -8192.0;

pub const CLOUD_HEIGHT_MAX: f32 = 8192.0;

pub const CLOUD_THICKNESS_MIN: f32 = 256.0;

pub const CLOUD_THICKNESS_MAX: f32 = 4096.0;

pub const VIDEO_ROW_FILM_GRAIN: usize = 32;

pub const ENV_ROW_FOG_MODE: usize = 0;

pub const ENV_ROW_FOG_STRENGTH: usize = 1;

/// Fog-adjacent Blue Water geometry haze, distinct from authored map fog.
pub const ENV_ROW_BLUE_SKY_AERIAL: usize = 43;

pub const ENV_ROW_CLOUDS: usize = 2;

pub const ENV_ROW_CLOUD_TYPE: usize = 3;

pub const ENV_ROW_CLOUD_QUALITY: usize = 4;

pub const ENV_ROW_CLOUD_COVERAGE: usize = 5;

pub const ENV_ROW_CLOUD_HEIGHT: usize = 6;

pub const ENV_ROW_CLOUD_THICKNESS: usize = 7;

pub const ENV_ROW_CLOUD_SHADOWS: usize = 10;

pub const ENV_ROW_CLOUD_RENDER_RESOLUTION: usize = 11;

pub const ENV_ROW_CLOUD_TEMPORAL: usize = 12;

pub const ENV_ROW_CLOUD_TUNING: usize = 13;

pub const ENV_ROW_RAIN: usize = 14;

pub const ENV_ROW_RAIN_INTENSITY: usize = 15;

pub const ENV_ROW_FOOTPRINTS: usize = 16;

pub const ENV_ROW_PUDDLE_WATER: usize = 29;

pub const ENV_ROW_PUDDLE_SCATTER: usize = 30;

pub const ENV_ROW_RAIN_GRADE: usize = 31;

pub const ENV_ROW_RAIN_GLASS: usize = 33;

pub const ENV_ROW_WIND_VISUALS: usize = 34;

pub const ENV_ROW_RAIN_FAST_POST: usize = 35;

pub const ENV_ROW_RAIN_WATER_FIELD: usize = 36;

pub const ENV_ROW_RAIN_FAST_VERTEX: usize = 37;

pub const ENV_ROW_RAIN_LEAN_DEPTH: usize = 38;

pub const ENV_ROW_RAIN_STATIC_DEPTH: usize = 39;

pub const ENV_ROW_RAIN_OPAQUE_DEPTH: usize = 40;

pub const ENV_ROW_RAIN_LEAN_MODELS: usize = 41;

pub const ENV_ROW_RAIN_LEAN_POST: usize = 42;

pub const CLOUD_ROW_TEMPORAL_DEPTH_FIX: usize = 0;

pub const CLOUD_ROW_SHEAR: usize = 1;

pub const CLOUD_ROW_BASE_VARIATION: usize = 2;

pub const CLOUD_ROW_AERIAL: usize = 3;

pub const CLOUD_ROW_SKY_AMBIENT: usize = 4;

pub const CLOUD_ROW_HISTORY_BLEND: usize = 5;

pub const CLOUD_ROW_MOTION_REJECT: usize = 6;

pub const CLOUD_ROW_HISTORY_DEPTH_REJECT: usize = 7;

pub const CLOUD_ROW_THICKNESS_VARIATION: usize = 8;

pub const CLOUD_ROW_SIZE: usize = 9;

pub const CLOUD_ROW_SHAPE_EVOLUTION: usize = 11;

pub const CLOUD_ROW_TERRAIN_INTERACTION: usize = 12;

pub const CLOUD_ROW_EMPTY_SKIP: usize = 13;

