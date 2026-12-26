#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum FogMode {
    #[default]
    Off,
    LegacyDrawFog1,
    LegacyDrawFog2,
    Volumetric,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum CloudType {
    #[default]
    Cumulus,
    Stratus,
    Storm,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum CloudRenderResolution {
    Full,
    ThreeQuarter,
    #[default]
    Half,
    Quarter,
}

impl CloudRenderResolution {
    pub const ALL: [Self; 4] = [Self::Full, Self::ThreeQuarter, Self::Half, Self::Quarter];

    pub fn config_value(self) -> &'static str {
        match self {
            Self::Full => "full",
            Self::ThreeQuarter => "75",
            Self::Half => "half",
            Self::Quarter => "quarter",
        }
    }

    pub fn from_config(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "full" | "1" | "100" => Some(Self::Full),
            "75" | "0.75" | "threequarter" | "three-quarter" => Some(Self::ThreeQuarter),
            "half" | "2" | "50" => Some(Self::Half),
            "quarter" | "4" | "25" => Some(Self::Quarter),
            _ => None,
        }
    }

    pub fn scale(self) -> f32 {
        match self {
            Self::Full => 1.0,
            Self::ThreeQuarter => 0.75,
            Self::Half => 0.5,
            Self::Quarter => 0.25,
        }
    }
}

impl CloudType {
    pub const ALL: [Self; 3] = [Self::Cumulus, Self::Stratus, Self::Storm];

    pub fn config_value(self) -> &'static str {
        match self {
            Self::Cumulus => "cumulus",
            Self::Stratus => "stratus",
            Self::Storm => "storm",
        }
    }

    pub fn from_config(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "cumulus" | "0" => Some(Self::Cumulus),
            "stratus" | "1" => Some(Self::Stratus),
            "storm" | "2" | "cumulonimbus" => Some(Self::Storm),
            _ => None,
        }
    }

    pub fn shader_value(self) -> f32 {
        match self {
            Self::Cumulus => 0.0,
            Self::Stratus => 1.0,
            Self::Storm => 2.0,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum RainIntensity {
    Light,
    #[default]
    Rain,
    Heavy,
}

impl RainIntensity {
    pub const ALL: [Self; 3] = [Self::Light, Self::Rain, Self::Heavy];

    pub fn config_value(self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::Rain => "rain",
            Self::Heavy => "heavy",
        }
    }

    pub fn from_config(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "light" | "lightrain" | "0" => Some(Self::Light),
            "rain" | "normal" | "1" => Some(Self::Rain),
            "heavy" | "heavyrain" | "2" => Some(Self::Heavy),
            _ => None,
        }
    }

    pub fn shader_value(self) -> f32 {
        match self {
            Self::Light => 0.35,
            Self::Rain => 0.68,
            Self::Heavy => 1.0,
        }
    }

    pub fn particle_count(self) -> u32 {
        // V6 particles are persistent GPU simulation records shared by the
        // compute update, falling-streak render, and impact/splash render.
        match self {
            Self::Light => 6_000,
            Self::Rain => 14_000,
            Self::Heavy => 28_000,
        }
    }

    pub fn splash_particle_count(self) -> u32 {
        match self {
            Self::Light => 1_500,
            Self::Rain => 3_500,
            Self::Heavy => 6_000,
        }
    }

}

/// How puddles and wet ground are shaded. `High` reuses the GodotOcean water
/// response (roughness-aware Fresnel, GGX sun and light glints) and traces
/// longer, streaked screen-space reflections; `Standard` keeps the cheaper film
/// response. Either way the cost is only paid on wet pixels.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum PuddleQuality {
    Standard,
    #[default]
    High,
}

impl PuddleQuality {
    pub const ALL: [Self; 2] = [Self::Standard, Self::High];

    pub fn config_value(self) -> &'static str {
        match self {
            Self::Standard => "standard",
            Self::High => "high",
        }
    }

    pub fn from_config(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "standard" | "normal" | "low" | "0" => Some(Self::Standard),
            "high" | "ocean" | "1" => Some(Self::High),
            _ => None,
        }
    }

    pub fn is_high(self) -> bool {
        self == Self::High
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum FootprintMode {
    Off,
    TwoD,
    #[default]
    ThreeD,
    Ninja,
    NinjaComposite,
}

impl FootprintMode {
    pub const ALL: [Self; 5] = [Self::Off, Self::TwoD, Self::ThreeD, Self::Ninja, Self::NinjaComposite];
    pub fn config_value(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::TwoD => "2d",
            Self::ThreeD => "3d",
            Self::Ninja => "ninja",
            Self::NinjaComposite => "ninja_composite",
        }
    }
    pub fn from_config(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "off" | "0" | "false" => Some(Self::Off),
            "2d" | "2" | "legacy" | "mark" | "decal" => Some(Self::TwoD),
            "3d" | "3" | "deform" | "deformation" | "true" | "on" | "1" => Some(Self::ThreeD),
            "ninja" => Some(Self::Ninja),
            "ninja_composite" => Some(Self::NinjaComposite),
            _ => None,
        }
    }
    pub fn shader_value(self) -> u32 {
        match self {
            Self::Off => 0,
            Self::TwoD => 1,
            Self::ThreeD => 2,
            Self::Ninja => 3,
            Self::NinjaComposite => 4,
        }
    }

    pub fn ninja_profile(self) -> Option<jka_ninja::SnowProfile> {
        match self {
            Self::Ninja => Some(jka_ninja::SnowProfile::Minimal),
            Self::NinjaComposite => Some(jka_ninja::SnowProfile::Composite),
            _ => None,
        }
    }
}

impl FogMode {
    pub fn is_legacy(self) -> bool {
        matches!(self, Self::LegacyDrawFog1 | Self::LegacyDrawFog2)
    }

    /// `r_drawfog`: OpenJK's 0/1/2, plus 3 for DinurdoJK's volumetric fog.
    pub fn drawfog_value(self) -> u8 {
        match self {
            Self::Off => 0,
            Self::LegacyDrawFog1 => 1,
            Self::LegacyDrawFog2 => 2,
            Self::Volumetric => 3,
        }
    }

    pub fn from_drawfog(value: &str) -> Option<Self> {
        match value.trim() {
            "0" => Some(Self::Off),
            "1" => Some(Self::LegacyDrawFog1),
            "2" => Some(Self::LegacyDrawFog2),
            "3" => Some(Self::Volumetric),
            _ => None,
        }
    }
}
