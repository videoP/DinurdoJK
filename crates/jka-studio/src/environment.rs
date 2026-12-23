//! Sparse environment overrides. Key times are local to the clip, in seconds.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Track {
    Lighting,
    Sky,
    Weather,
    Ocean,
    Atmosphere,
    Grade,
}
impl Track {
    pub const ALL: [Self; 6] = [
        Self::Lighting,
        Self::Sky,
        Self::Weather,
        Self::Ocean,
        Self::Atmosphere,
        Self::Grade,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Lighting => "Lighting",
            Self::Sky => "Sky",
            Self::Weather => "Weather",
            Self::Ocean => "Ocean",
            Self::Atmosphere => "Atmosphere",
            // The variant keeps its saved name; the track grew beyond grading.
            Self::Grade => "Post processing",
        }
    }
}

macro_rules! properties {
    ($($id:ident $track:ident $label:literal $min:literal $max:literal),+ $(,)?)=>{
        #[derive(Clone,Copy,Debug,PartialEq,Eq,Serialize,Deserialize)]
        pub enum Property {$($id),+}
        impl Property {
            pub const ALL:&'static [Self]=&[$(Self::$id),+];
            pub fn spec(self)->(Track,&'static str,f32,f32){ match self {
                $(Self::$id=>(Track::$track,$label,$min,$max)),+
            }}
        }
    }
}
properties! {
    Sun Lighting "Sun intensity" 0.0 16.0,
    Ambient Lighting "Ambient intensity" 0.0 16.0,
    SunR Lighting "Sun red" 0.0 1.0,
    SunG Lighting "Sun green" 0.0 1.0,
    SunB Lighting "Sun blue" 0.0 1.0,
    FillR Lighting "Fill red" 0.0 1.0,
    FillG Lighting "Fill green" 0.0 1.0,
    FillB Lighting "Fill blue" 0.0 1.0,
    SunX Lighting "Sun X" -1.0 1.0,
    SunY Lighting "Sun Y" -1.0 1.0,
    SunZ Lighting "Sun Z" -1.0 1.0,
    Shadow Lighting "Sun shadow strength" 0.0 1.0,
    Hour Sky "Time of day" 3.0 27.0,
    Cover Sky "Cloud coverage" 0.0 1.0,
    Moon Sky "Moon phase" 0.0 1.0,
    SunYaw Sky "Sun yaw" 0.0 360.0,
    SunPitch Sky "Sun pitch" -90.0 90.0,
    MoonElevation Sky "Moon elevation" -90.0 90.0,
    MoonAzimuth Sky "Moon azimuth" 0.0 360.0,
    SunSize Sky "Sun size" 0.25 30.0,
    MoonSize Sky "Moon size" 0.25 30.0,
    NightSky Sky "Night sky brightness" 0.0 1.0,
    Rain Weather "Weather type" 0.0 5.0,
    Wind Weather "Wind (m/s)" 0.0 40.0,
    RainGrade Weather "Rain grade" 0.0 1.0,
    Height Ocean "Wave height" 0.0 60.0,
    Chop Ocean "Choppiness" 0.0 4.0,
    Direction Ocean "Swell direction" -180.0 180.0,
    Length Ocean "Peak wavelength (m)" 2.0 512.0,
    Foam Ocean "Foam gain" 0.0 16.0,
    Gust Weather "Gust strength" 0.00 1.00,
    WindDirection Weather "Wind direction" 0.00 360.00,
    Scatter Weather "Scattered puddles" 0.00 1.00,
    Snow Weather "Snowflake density" 0.00 50.00,
    WindVisuals Weather "Wind visuals" 0.00 1.00,
    Spectrum Ocean "Spectrum wind speed" 0.10 40.00,
    Rayleigh Atmosphere "Blue scattering" 0.00 1.50,
    Mie Atmosphere "Sun glow" 0.00 2.00,
    ScatterAngle Atmosphere "Glow directionality" 0.00 0.95,
    Multiple Atmosphere "Multiple scattering" 0.00 3.00,
    Fog Atmosphere "Fog strength" 0.0 10.0,
    Haze Atmosphere "Turbidity" 1.0 10.0,
    EV Grade "Exposure (EV)" -4.0 4.0,
    Contrast Grade "Contrast" 0.0 2.0,
    Saturation Grade "Saturation" 0.0 2.0,
    Vibrance Grade "Vibrance" -1.0 1.0,
    Temperature Grade "Temperature (K)" 2000.0 11000.0,
    Tint Grade "Tint" -1.0 1.0,
    Shadows Grade "Shadows" -100.0 100.0,
    Highlights Grade "Highlights" -100.0 100.0,
    Exposure Grade "Auto exposure" 0.0 1.0,
    Gamma Grade "Gamma" 0.5 3.0,
    Tone Grade "Tone mapping" 0.0 1.0,
    Lut Grade "Color LUT" 0.0 255.0,
    LutStrength Grade "LUT strength" 0.0 1.0,
    SplitStrength Grade "Split toning" 0.0 1.0,
    SplitBalance Grade "Split toning balance" -1.0 1.0,
    ShadowHue Grade "Shadow tint hue" 0.0 360.0,
    ShadowSaturation Grade "Shadow tint saturation" 0.0 1.0,
    HighlightHue Grade "Highlight tint hue" 0.0 360.0,
    HighlightSaturation Grade "Highlight tint saturation" 0.0 1.0,
    Glow Grade "Glow" 0.0 3.0,
    MotionBlur Grade "Motion blur" 0.0 1.0,
    Halation Grade "Film halation" 0.0 1.0,
    Chromatic Grade "Chromatic aberration" 0.0 100.0,
    Vignette Grade "Vignette" 0.0 1.0,
    FilmGrain Grade "Film grain" 0.0 1.0,
    Infrared Grade "Infrared vision" 0.0 6.0,
    Crt Grade "CRT" 0.0 3.0,
    CrtStyle Grade "CRT style" 0.0 1.0,
    CrtReference Grade "CRT reference resolution" 0.0 3.0,
    CrtQuality Grade "CRT quality" 0.0 1.0,
    CrtMask Grade "CRT phosphor mask" 0.0 3.0,
    CrtScanline Grade "CRT scanline strength" 0.0 1.0,
    CrtSharpness Grade "CRT sharpness" 1.0 6.0,
    CrtMaskStrength Grade "CRT mask strength" 0.0 1.0,
    CrtCurvature Grade "CRT curvature" 0.0 0.25,
    CrtCorner Grade "CRT corner rounding" 0.0 11.0,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Ease {
    Linear,
    Smooth,
    Hold,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Curve {
    pub property: Property,
    pub value: f32,
    pub ease: Ease,
    pub keys: Vec<(f64, f32)>,
}
impl Property {
    pub const SUN_COLOR: [Self; 3] = [Self::SunR, Self::SunG, Self::SunB];
    pub const FILL_COLOR: [Self; 3] = [Self::FillR, Self::FillG, Self::FillB];
    pub const SUN_DIRECTION: [Self; 3] = [Self::SunX, Self::SunY, Self::SunZ];

    pub fn light_component(self) -> bool {
        Self::SUN_COLOR.contains(&self)
            || Self::FILL_COLOR.contains(&self)
            || Self::SUN_DIRECTION.contains(&self)
    }

    pub fn discrete(self) -> bool {
        self == Self::Lut || self.choices().is_some()
    }

    /// Option labels of a discrete property, in value order. The LUT's list
    /// depends on installed .cube files, so the client supplies it.
    pub fn choices(self) -> Option<&'static [&'static str]> {
        const OFF_ON: &[&str] = &["Off", "On"];
        Some(match self {
            Self::Rain => &["Clear", "Light rain", "Rain", "Heavy rain", "Snow", "Sand"],
            Self::Glow => &["Off", "JKA Authored", "Modern Bloom", "JKA + Bloom"],
            Self::Halation | Self::Vignette => OFF_ON,
            Self::Infrared => &["Off", "Predator", "White hot", "Black hot", "Ironbow", "Heat debug", "Photo IR"],
            Self::Crt => &["Off", "Scene", "Scene + HUD", "Everything"],
            Self::CrtStyle => &["Lottes Fast", "Lottes"],
            Self::CrtReference => &["480p", "600p", "720p", "Native"],
            Self::CrtQuality => &["Fast (2 tap)", "Quality (8 tap)"],
            Self::CrtMask => &["Off", "Grille lite", "Grille", "Shadow"],
            _ => return None,
        })
    }

    /// Drives the relit world (sun position, color, strength, ambient,
    /// shadows), so changing it over time needs Live relighting.
    pub fn relights(self) -> bool {
        matches!(self, Self::Hour | Self::Sun | Self::Ambient | Self::Shadow | Self::SunYaw | Self::SunPitch)
            || Self::SUN_COLOR.contains(&self)
            || Self::SUN_DIRECTION.contains(&self)
    }
}

impl Curve {
    pub fn new(property: Property, value: f32) -> Self {
        Self {
            property,
            value,
            ease: if property.discrete() {
                Ease::Hold
            } else {
                Ease::Linear
            },
            keys: vec![],
        }
    }
    pub fn sample(&self, t: f64) -> f32 {
        let i = self.keys.partition_point(|k| k.0 <= t);
        if i == 0 {
            return self.keys.first().map_or(self.value, |k| k.1);
        }
        let (a, x) = self.keys[i - 1];
        let Some(&(b, y)) = self.keys.get(i) else {
            return x;
        };
        let u = ((t - a) / (b - a)) as f32;
        let f = match self.ease {
            Ease::Linear => u,
            Ease::Smooth => u * u * (3. - 2. * u),
            Ease::Hold => 0.,
        };
        if self.property.discrete() {
            return x;
        }
        x + (y - x) * f
    }
    /// Keys that hold one value are constant, however many there are.
    pub fn changes(&self) -> bool {
        self.keys.windows(2).any(|w| (w[0].1 - w[1].1).abs() > 1e-6)
    }
    pub fn set_key(&mut self, t: f64, v: f32) {
        let i = self.keys.partition_point(|k| k.0 < t);
        if self.keys.get(i).is_some_and(|k| k.0 == t) {
            self.keys[i].1 = v
        } else if self.keys.len() < 4096 {
            self.keys.insert(i, (t, v))
        }
    }
}

/// How a Sky clip lights the map. Relit picks Baked or Live by itself: Baked
/// while the world lighting holds still across a clip, Live for any clip in
/// which it changes (see `Clip::animates_world`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum WorldLighting {
    #[default]
    Relit,
    /// The map's authored lightmaps; no relighting.
    Off,
}
impl WorldLighting {
    fn is_relit(&self) -> bool {
        *self == Self::Relit
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Clip {
    pub track: Track,
    pub name: String,
    pub start: f64,
    pub duration: f64,
    pub enabled: bool,
    pub fade_in: f64,
    pub fade_out: f64,
    #[serde(deserialize_with = "read_curves")]
    pub curves: Vec<Curve>,
    #[serde(default)]
    pub offset: f64,
    /// Sky clips only.
    #[serde(default, skip_serializing_if = "WorldLighting::is_relit")]
    pub world: WorldLighting,
}
// Ignore only the retired sky renderer selector in projects and saved looks.
// All other properties still go through normal curve decoding and validation.
fn read_curves<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Vec<Curve>, D::Error> {
    #[derive(Deserialize)]
    enum RetiredProperty {
        SkyMode,
    }
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum SavedCurve {
        Current(Curve),
        Retired {
            #[serde(rename = "property")]
            _property: RetiredProperty,
        },
    }
    Ok(Vec::<SavedCurve>::deserialize(deserializer)?
        .into_iter()
        .filter_map(|curve| match curve {
            SavedCurve::Current(curve) => Some(curve),
            SavedCurve::Retired { .. } => None,
        })
        .collect())
}

impl Clip {
    pub fn end(&self) -> f64 {
        self.start + self.duration
    }
    pub fn local(&self, t: f64) -> f64 {
        self.offset + (t - self.start).clamp(0., self.duration)
    }
    /// Whether this clip changes the relit world at any point in its span.
    /// A fade blends its relighting values in or out, so it counts too.
    pub fn animates_world(&self) -> bool {
        self.curves.iter().any(|c| c.property.relights()
            && (c.changes() || self.fade_in > 0. || self.fade_out > 0.))
    }
    pub fn weight(&self, t: f64) -> f32 {
        if !self.enabled || t < self.start || t >= self.end() {
            return 0.;
        }
        let mut w = 1.0_f64;
        if self.fade_in > 0. {
            w = w.min((t - self.start) / self.fade_in)
        }
        if self.fade_out > 0. {
            w = w.min((self.end() - t) / self.fade_out)
        }
        w as f32
    }
    pub fn valid(&self) -> bool {
        self.name.len() <= 256
            && self.start >= 0.
            && self.duration >= 0.009999
            && self.end() <= 36000.000001
            && [self.offset, self.fade_in, self.fade_out]
                .iter()
                .all(|v| (0.0..=36000.).contains(v))
            && self.curves.len() <= Property::ALL.len()
            && self.curves.iter().enumerate().all(|(i, c)| {
                let (track, _, lo, hi) = c.property.spec();
                self.track == track
                    && !self.curves[..i].iter().any(|p| p.property == c.property)
                    && (lo..=hi).contains(&c.value)
                    && c.keys.len() <= 4096
                    && c.keys.windows(2).all(|w| w[0].0 < w[1].0)
                    && c.keys
                        .iter()
                        .all(|(t, v)| (0.0..=72000.).contains(t) && (lo..=hi).contains(v))
            })
    }
}
