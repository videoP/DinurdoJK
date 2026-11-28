//! `s_positionalAudio` / `s_ealFallback`: which acoustics engine owns the
//! positional sounds of a level. Exactly one engine runs, so two reverbs,
//! two doppler shifts or two occlusion models never stack on one voice.
//! The Echofield soundscape (`s_echoFieldEnhancements`) is an add-on that
//! runs under any of them.

/// `s_positionalAudio`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PositionalAudio {
    /// OpenJK panning only.
    #[default]
    Off,
    /// The map's authored `.eal` reverb (TaystJK). Maps without one use
    /// `s_ealFallback`.
    Eal,
    /// Steam Audio: HRTF, occlusion, transmission, paths, room reflections.
    Steam,
    /// Echofield acoustics worked out from the map's walls, on every map
    /// (an authored `.eal` is ignored).
    Echofield,
}

impl PositionalAudio {
    pub const NAMES: [&'static str; 4] = ["Off", "EAL", "Steam", "Echofield"];

    pub fn from_index(index: i64) -> Option<Self> {
        Some(match index {
            0 => Self::Off,
            1 => Self::Eal,
            2 => Self::Steam,
            3 => Self::Echofield,
            _ => return None,
        })
    }

    pub fn index(self) -> u8 {
        match self {
            Self::Off => 0,
            Self::Eal => 1,
            Self::Steam => 2,
            Self::Echofield => 3,
        }
    }

    pub fn name(self) -> &'static str { Self::NAMES[usize::from(self.index())] }

    /// Steam Audio can own some level under this choice (its scene is worth
    /// preparing; whether it runs on a given level is [`Self::engines`]).
    pub fn may_use_steam(self, fallback: EalFallback) -> bool {
        self == Self::Steam || (self == Self::Eal && fallback == EalFallback::Steam)
    }

    /// The EAL/Echofield worker can own some level's reverb under this choice.
    /// (EAL needs the wall geometry too: the authored reverb uses it for
    /// filtering and diffraction.)
    pub fn may_use_echofield(self) -> bool {
        matches!(self, Self::Eal | Self::Echofield)
    }

    /// What runs on a level, given whether it has an authored `.eal`.
    pub fn engines(self, fallback: EalFallback, map_has_eal: bool) -> AcousticEngines {
        let steam = AcousticEngines { steam: true, ..AcousticEngines::default() };
        let echo = AcousticEngines { echofield_reverb: true, bsp_only: true, ..AcousticEngines::default() };
        match self {
            Self::Off => AcousticEngines::default(),
            Self::Steam => steam,
            Self::Echofield => echo,
            Self::Eal if map_has_eal => AcousticEngines { echofield_reverb: true, ..AcousticEngines::default() },
            Self::Eal => match fallback {
                EalFallback::Off => AcousticEngines::default(),
                EalFallback::Echofield => echo,
                EalFallback::Steam => steam,
            },
        }
    }
}

/// `s_ealFallback`: what `s_positionalAudio 1` (EAL) does on a level without
/// an authored `.eal` file.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EalFallback {
    /// No reverb: plain panning.
    Off,
    /// Echofield acoustics from the map's walls.
    #[default]
    Echofield,
    /// Steam Audio for that level.
    Steam,
}

impl EalFallback {
    pub const NAMES: [&'static str; 3] = ["Off", "Echofield", "Steam"];

    pub fn from_index(index: i64) -> Option<Self> {
        Some(match index {
            0 => Self::Off,
            1 => Self::Echofield,
            2 => Self::Steam,
            _ => return None,
        })
    }

    pub fn index(self) -> u8 {
        match self {
            Self::Off => 0,
            Self::Echofield => 1,
            Self::Steam => 2,
        }
    }
}

/// The engine resolved for one level.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AcousticEngines {
    /// Steam Audio voices, walls and room.
    pub steam: bool,
    /// Game voices are sent to the OpenAL Soft EAL/Echofield reverb.
    pub echofield_reverb: bool,
    /// The reverb comes from the map's walls even when a `.eal` exists.
    pub bsp_only: bool,
}

/// The VFS paths an authored `.eal` of `map` may have, in lookup order.
pub fn eal_map_candidates(map: &str) -> Result<[String; 5], String> {
    let map = map.replace('\\', "/").to_ascii_lowercase();
    if map.is_empty() || map.contains("..") ||
       !map.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'/' | b'_' | b'-' | b'.')) {
        return Err("unsafe EAL map name".into());
    }
    let basename = map.rsplit('/').next().unwrap_or(&map);
    Ok([
        // Retail Jedi Academy PK3 archives store EAGLE data here.
        format!("eagle/{basename}.eal"),
        format!("eagle/{map}.eal"),
        // Also allow mods using the other common conventions.
        format!("eal/{basename}.eal"),
        format!("maps/{basename}.eal"),
        format!("{basename}.eal"),
    ])
}

/// Whether `map` has an authored `.eal` on this search path (index lookup only).
pub fn map_has_eal(assets: &jka_assets::pk3::AssetSearchPath, map: &str) -> bool {
    eal_map_candidates(map).is_ok_and(|candidates| candidates.iter().any(|path| assets.contains_qpath(path)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eal_fallback_applies_only_without_an_eal() {
        let mode = PositionalAudio::Eal;
        assert_eq!(mode.engines(EalFallback::Steam, true), AcousticEngines { echofield_reverb: true, ..Default::default() });
        assert!(mode.engines(EalFallback::Steam, false).steam);
        assert_eq!(mode.engines(EalFallback::Off, false), AcousticEngines::default());
        assert!(PositionalAudio::Echofield.engines(EalFallback::Off, true).bsp_only);
    }
}
