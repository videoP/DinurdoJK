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
/// `r_fogStrength` with the map's fog thinned to nothing.
pub const MIN_FOG_STRENGTH: f32 = -1.0;

pub const VIDEO_ROW_FILM_GRAIN: usize = 32;

pub const ENV_ROW_FOG_MODE: usize = 0;

pub const ENV_ROW_FOG_STRENGTH: usize = 1;

pub const ENV_ROW_CLOUDS: usize = 2;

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

