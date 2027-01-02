//! `r_oceanType 5`: the Tidewater open ocean (dgreenheck/Tidewater, WebGPU),
//! ported to Slang (`shader_modules/slang/tidewater`, see
//! `Development Docs/Tidewater`). The 4-cascade FFT, foam pattern, sea detail,
//! water query and CDLOD water material run in Tidewater's own space: metres,
//! Y up, each pool's plane at y = 0 (`native_surface::surface_camera`).
//! ShoreBreak follows the camera pool's BSP coast. Caustics and lighting maps are optional.
//! The waterline on the lens (water mask, lens medium, meniscus) is Tidewater's
//! (M2); WP13 adds the Tidewater participating medium, the view below every water.

// WP3 ports kept whole: named query slots and the spectrum controls are used
// once the sea-state cvars land.
#[allow(dead_code)]
#[allow(dead_code)]
pub mod spectrum;
#[allow(dead_code)]
pub mod water_query;

use super::{sky_extend, OceanGpu, OceanPvsTileMask, OCEAN_MAX_SURFACES, OCEAN_UNITS_PER_METER};
use blue_water_gpu::{
    cdlod,
    surface_inputs::SurfaceCamera,
    scene_copy::{SceneCopy, SceneCopyPipelines},
};
use bytemuck::{Pod, Zeroable};
use glam::{DVec3, Mat4, Vec3};
use jka_render_core::frame_scheduler::{FrameScheduler, System, Work};
use jka_render_core::source_water::SourceWater;
use wgpu::util::DeviceExt;

/// Highest crest above the mean plane at the default sea state (7 m/s wind
/// sea plus the 1200 km swell), metres, with margin.
pub const CREST_METRES: f32 = 4.0;
/// The same for the sea the settings ask for: a random sea's highest crests are about 1.1
/// times its significant height.
pub fn crest_metres(ocean: &super::OceanSettings) -> f32 { (1.2 * ocean.waves.height).max(CREST_METRES) }
// Frame.js:50-52, AppUI.js:83-84. UI colors are normalized linear RGB,
// not baked radiance or gamma-encoded coefficients.
const BASE_SCATTERING: [f64; 3] = [0.012, 0.018, 0.024];
// Upstream's transmission through five metres at clarity 1: exp(-5 * [0.42, 0.075, 0.035]).
const UPSTREAM_WATER_COLOR: [f32; 3] = [0.12245643, 0.6872893, 0.83945704];
/// Share of the upstream or source-shader saturation that the water and crest colors keep.
const COLOR_SATURATION: f32 = 0.4;
const DEFAULT_WATER_COLOR: [f32; 3] = soften(UPSTREAM_WATER_COLOR);
const DEFAULT_SCATTERING_COLOR: [f32; 3] = [0.12, 0.18, 0.24];
// WaterMaterial.js:523 (the 0.06 multiplier remains in the shader).
const DEFAULT_CREST_COLOR: [f32; 3] = soften([0.12, 0.55, 0.45]);

/// Pull the lower channels toward the peak: same hue and brightness, less saturated.
const fn soften(color: [f32; 3]) -> [f32; 3] {
    let [r, g, b] = color;
    let peak = if r > g { r } else { g };
    let peak = if peak > b { peak } else { b };
    [peak - (peak - r) * COLOR_SATURATION, peak - (peak - g) * COLOR_SATURATION, peak - (peak - b) * COLOR_SATURATION]
}

/// Scattering and crest follow the water color: each keeps its default's ratio to it.
fn follow_water(water: [f32; 3], at_default: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|i| if water[i] == DEFAULT_WATER_COLOR[i] { at_default[i] } else {
        (water[i] * at_default[i] / DEFAULT_WATER_COLOR[i]).min(1.0)
    })
}

/// The same optical coefficients feed every Frame and the CPU depth cutoff.
fn optical_coefficients(clarity: f32, water_color: [f32; 3], scattering_color: [f32; 3]) -> ([f32; 3], [f32; 3]) {
    let k = 1.0 / f64::from(clarity).max(0.2);
    let absorption = std::array::from_fn(|i| {
        // Black maps to 1/m absorption rather than log(0).
        let base = -f64::from(water_color[i]).max((-5.0f64).exp()).ln() / 5.0;
        (base * (0.6 + 0.4 * k)) as f32
    });
    let scattering = std::array::from_fn(|i| {
        let base = if scattering_color[i] == DEFAULT_SCATTERING_COLOR[i] {
            BASE_SCATTERING[i]
        } else {
            f64::from(scattering_color[i]) * 0.1
        };
        (base * k * k) as f32
    });
    (absorption, scattering)
}

/// `source_medium` of one promoted pool (r_tidewaterSourceHints).
pub fn pool_medium(ocean: &super::OceanSettings, source: &super::appearance::PromotedOcean, submerged: bool) -> ([f32; 3], [f32; 3]) {
    let medium = source_medium(ocean, source.water.filter(|_| ocean.tidewater.source_hints), submerged);
    if source.kind == super::water_kind::WaterKind::Fresh { fresh_medium(ocean, medium) } else { medium }
}

/// What a lake or a river has in it over the sea, per metre: peat and algae take the blue, silt scatters green. Little
/// enough that the map's own colour still leads; a custom water color stays as the player set it.
pub fn fresh_medium(ocean: &super::OceanSettings, (absorption, scattering): ([f32; 3], [f32; 3])) -> ([f32; 3], [f32; 3]) {
    const STAIN: [f32; 3] = [0.01, 0.01, 0.06];
    const SILT: [f32; 3] = [1.2, 1.3, 0.9];
    if ocean.tidewater.water_color != DEFAULT_WATER_COLOR { return (absorption, scattering); }
    (std::array::from_fn(|i| absorption[i] + STAIN[i]), std::array::from_fn(|i| scattering[i] * SILT[i]))
}

/// The most that water with a map's clarity takes per metre from an eye inside it: swimmers keep some sight in
/// water that is painted opaque.
const DIVE_EXTINCTION: f32 = 0.2;

/// Absorption and scattering per metre of a promoted water: the colour and clarity of the map's own shader, else the
/// player's. A custom water color overrides the map's. `submerged`: for an eye inside it.
pub fn source_medium(ocean: &super::OceanSettings, water: Option<SourceWater>, submerged: bool) -> ([f32; 3], [f32; 3]) {
    let Some(water) = water.filter(|_| ocean.tidewater.water_color == DEFAULT_WATER_COLOR) else { return medium(ocean) };
    let found = water.medium(clarity(ocean));
    let share = if submerged { (DIVE_EXTINCTION / least_extinction(found)).min(1.0) } else { 1.0 };
    (found.0.map(|a| a * share), found.1.map(|s| s * share))
}

/// Absorption and scattering per metre of the player's Tidewater settings, for the river's Tidewater underwater view.
pub fn medium(ocean: &super::OceanSettings) -> ([f32; 3], [f32; 3]) {
    optical_coefficients(clarity(ocean), ocean.tidewater.water_color, ocean.tidewater.scattering_color())
}

/// Least-extinguished channel per metre, matching the active optical uniforms.
pub fn min_extinction(ocean: &super::OceanSettings) -> f32 {
    least_extinction(medium(ocean))
}

/// Least-extinguished channel of one absorption and scattering pair.
pub fn least_extinction((absorption, scattering): ([f32; 3], [f32; 3])) -> f32 {
    (0..3).map(|i| absorption[i] + scattering[i]).fold(f32::INFINITY, f32::min)
}

/// Tidewater clarity resolved from the shared transparency control.
pub fn clarity(ocean: &super::OceanSettings) -> f32 {
    ocean.hybrid_transparency.clamp(0.3, 2.0)
}

const JOB_FAMILY: &str = "tidewater-ocean";
/// Horizon rings past the CDLOD roots (`Cdlod::add_horizon_rings`): the sea
/// reaches about 660 km, the horizon within a pixel from a few hundred metres up.
const HORIZON_RINGS: usize = 3;

macro_rules! source {
    ($name:literal) => {
        include_str!(concat!(env!("OUT_DIR"), "/djk_slang/tidewater/", $name, ".slang"))
    };
}

// Shared sea-state controls live in OceanSettings (wave height/direction,
// chop, transparency, SSR) and the global AtmosphericWind, not here.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TidewaterSettings {
    pub shore_break: bool,
    pub shore_strength: f32,
    pub shore_full_sea: bool,
    pub fetch: f32,
    pub whitecaps: f32,
    /// r_tidewaterSlicks: calm streaks, the wind-aligned lanes of damped ripples.
    /// 0 off (TW_SLICKS compiled out), 1 = upstream.
    pub slicks: f32,
    /// r_tidewaterWindFoam: long lines of foam drawn by the wind. 0 off (TW_WIND_FOAM compiled out).
    pub wind_foam: f32,
    /// r_tidewaterSpray: amount of sea spray, drops and mist, 0 off (`wind_spray`).
    pub spray: f32,
    /// r_tidewaterVehicleWake: spray, foam and waves of vehicles in the water, 0 off (`vehicle_wake`).
    pub vehicle_wake: f32,
    /// r_tidewaterAutoSea: swell heading, wave height, chop, fetch and whitecaps follow the wind
    /// (`follow_wind`).
    pub auto_sea: bool,
    pub map_authoring: bool,
    /// Use promoted JKA shader hue for default color pickers, per pool.
    pub source_hints: bool,
    /// r_tidewaterAB diagnostic bits (0 = everything on): 1 caustic / light-map
    /// producers off, 2 horizon extension off, 4 seabed refraction trace off,
    /// 8 waterline off (every water), 16 caustics unsorted in high waves (`AB_PLAIN_CAUSTICS`), 32 no shafts,
    /// 64 no marine snow, 128 unused, 256 no lens droplets (every water).
    pub ab: u16,
    pub lod_range_factor: f32,
    /// r_tidewaterLodWaveHeight: coarser mesh for lower waves (`Cdlod::set_lod`).
    pub lod_wave_height: bool,
    pub water_color: [f32; 3],
    /// Strength of underwater sun shafts (0 disables their pass, 1 = upstream).
    pub shafts_strength: f32,
    /// r_tidewaterMurk: drifting haze under water, 0 even.
    pub murk: f32,
    /// r_tidewaterDepthDarkening: how fast sunlight fades with depth on what is under water,
    /// over the water colour's own rate. 0 off: the map's own depth fades draw again.
    pub depth_darkening: f32,
    /// r_tidewaterShimmer: the wobble and blur under water, in units of `water_medium::SHIMMER_UNIT`.
    /// Shared by every water with Tidewater's underwater view.
    pub shimmer: f32,
    /// Feet from the eye where the shimmer is full; clear in the nearer half. 0 = everywhere.
    pub shimmer_distance: f32,
    /// r_tidewaterPonlaiReflection: Ponlai's sea reflection (Water.ts) in place of Tidewater's: the
    /// mean over the unresolved slopes and the darkened horizon band.
    pub ponlai_reflection: bool,
    /// r_tidewaterPonlaiGlint: Ponlai's sun and moon glint.
    pub ponlai_glint: bool,
    /// Marine snow particle count relative to the new 6000-instance default.
    pub snow_density: f32,
    /// Marine snow tint (linear RGB; upstream MarineSnow.js albedo 0.9 1 0.95).
    pub snow_color: [f32; 3],
    /// r_tidewaterDiveLamp: camera dive lamp strength while submerged (0 off,
    /// 1 = GLSL Studies ribbed-wreck torch). `renderer/dive_lamp.rs`.
    pub dive_lamp: f32,
    /// r_tidewaterDiveLampColor: the lamp's light (linear RGB); the default is the study's warm torch.
    pub dive_lamp_color: [f32; 3],
    /// r_tidewaterDiveLampRange: dive lamp reach in metres.
    pub dive_lamp_range: f32,
    /// r_tidewaterDiveLampCone: beam edge, degrees from the view axis (full strength
    /// inside 40% of it).
    pub dive_lamp_cone: f32,
    /// r_tidewaterSaberLightRange: reach of a saber's dynamic light while the blade is under
    /// Tidewater water, times the stock radius.
    pub saber_light_range: f32,
    /// r_tidewaterUnderwaterTonemap: r_tonemap's curve on the view under water, 0 off to 1 full.
    /// Needs neither r_hdr nor r_tonemap.
    pub underwater_tonemap: f32,
    /// r_tidewaterBreakDetail: CDLOD levels added below LOD 0 over ShoreBreak's
    /// break zone (0 none, 1 = 2x the regular ocean's density at any distance).
    pub break_detail: u8,
    /// r_tidewaterFftRate: FFT field updates per second (0 = every frame).
    pub fft_rate: f32,
    /// r_waterFrozen, for this ocean and the lakes: `FROZEN_BY_WEATHER` follows `r_we snow` (the app
    /// resolves it before the renderer sees it, `frozen_under`), 0 off (the ice variants compiled
    /// out). On, the base slush covers the whole water and calms it; the value is the pancake floe
    /// coverage. The sea also dims the light under it (ICE_LIGHT).
    pub frozen: f32,
    /// r_waterFrozenFloeScale: pancake floe size over the GLSL Studies
    /// original (0.3-1.6 m floes in a 6 m tile at 1).
    pub floe_scale: f32,
    /// r_tidewaterNinjaWakeHeight: how far that wake raises the mesh, over the Lake material's own.
    /// 0 leaves the mesh alone.
    pub ninja_wake_height: f32,
}

impl TidewaterSettings {
    pub fn scattering_color(&self) -> [f32; 3] { follow_water(self.water_color, DEFAULT_SCATTERING_COLOR) }
    pub fn crest_color(&self) -> [f32; 3] { follow_water(self.water_color, DEFAULT_CREST_COLOR) }

    /// The slush cover hides the wake, so a frozen sea does not run it.
    pub(super) fn ninja_wake_on(&self) -> bool { self.frozen <= 0.0 }
}

/// Share of the light reaching the water under a full slush cover
/// (WaterMaterial__depthFull TW_ICE_LIGHT, the same constant).
const ICE_LIGHT: f32 = 0.25;

/// Light under the cover for r_waterFrozen `frozen` (1 = open sea): the
/// base slush covers the whole sea whenever it is on.
pub fn ice_light(frozen: f32) -> f32 {
    if frozen > 0.0 { ICE_LIGHT } else { 1.0 }
}

/// `TidewaterSettings::frozen` while r_waterFrozen is padlocked: frozen in snow, open water otherwise.
pub const FROZEN_BY_WEATHER: f32 = -1.0;
/// The floe coverage snow gives.
const SNOW_FLOE_COVER: f32 = 0.35;

pub const DEFAULT_SNOW_COLOR: [f32; 3] = [0.21, 0.21, 0.21];

pub const AB_NO_LIGHTING: u16 = 1;
pub const AB_NO_HORIZON: u16 = 2;
pub const AB_NO_SEABED: u16 = 4;
pub const AB_NO_WATERLINE: u16 = 8;
pub const AB_NO_SNOW: u16 = 64;
pub const AB_NO_LENS: u16 = 256;
/// The 4 m caustics as upstream draws them, without the sort (`LightingResources::encode`).
pub const AB_PLAIN_CAUSTICS: u16 = 16;
// ShoreBreak cost attribution (diagnostic; each bit changes the look).
pub const AB_SHORE_NO_SURF_DETAIL: u16 = 512;
pub const AB_SHORE_NO_EXIT: u16 = 1024;
pub const AB_SHORE_NO_RIBBON: u16 = 2048;
pub const AB_SHORE_NO_SPRAY: u16 = 4096;
// Cost-saving LODs (each off restores the full-detail original).
/// Lip ribbon: full row/column density at every distance.
pub const AB_SHORE_NO_RIBBON_LOD: u16 = 8192;
/// ShoreBreak shading: the crest light column keeps 8 steps at every distance.
pub const AB_SHORE_NO_SHADE_LOD: u16 = 16384;
/// Back-face exit pass over all water within 50 m, not only the shore field's.
pub const AB_SHORE_FULL_EXIT: u16 = 32768;

impl Default for TidewaterSettings {
    fn default() -> Self {
        Self { shore_break: true, shore_strength: 1.0, shore_full_sea: false, fetch: 120.0, whitecaps: 0.5, slicks: 0.3, wind_foam: 1.0, spray: 1.0, vehicle_wake: 1.0, auto_sea: false, map_authoring: true, source_hints: true, ab: 0, lod_range_factor: 2.5, lod_wave_height: true,
            water_color: DEFAULT_WATER_COLOR, shafts_strength: 0.5, murk: 1.0, depth_darkening: 1.0, shimmer: 1.0, shimmer_distance: 30.0, ponlai_reflection: false, ponlai_glint: false, snow_density: 1.0, snow_color: DEFAULT_SNOW_COLOR,
            dive_lamp: 1.0, dive_lamp_color: [1.0, 0.77, 0.58], dive_lamp_range: 8.0, dive_lamp_cone: 32.5, saber_light_range: 1.0, underwater_tonemap: 1.0, break_detail: 1, fft_rate: 48.0, frozen: FROZEN_BY_WEATHER, floe_scale: 3.0, ninja_wake_height: 4.0 }
    }
}

/// Light through the wave crests of one pool, in the hue of its map shader.
fn pool_crest(shared: &super::OceanSettings, source: &super::appearance::PromotedOcean) -> [f32; 3] {
    let t = shared.tidewater;
    let hinted = source.water.filter(|_| t.source_hints && t.water_color == DEFAULT_WATER_COLOR);
    let peak = |color: [f32; 3]| color.iter().copied().fold(0.0f32, f32::max);
    match hinted.map(|water| water.color).filter(|&color| peak(color) > 1e-3) {
        Some(color) => soften(color.map(|c| c / peak(color) * peak(DEFAULT_CREST_COLOR))),
        None => t.crest_color(),
    }
}

fn finite(v: f32, default: f32, lo: f32, hi: f32) -> f32 {
    if v.is_finite() { v.clamp(lo, hi) } else { default }
}

/// AppUI.js:7-12. Shore-only surf and period are intentionally omitted.
#[derive(Clone, Copy)]
pub struct TidewaterConditions {
    pub wind: f32,
    pub fetch: f32,
    pub chop: f32,
    pub swell: f32,
    pub whitecaps: f32,
}

impl TidewaterSettings {
    pub const CONDITIONS: [TidewaterConditions; 4] = [
        TidewaterConditions { wind: 3.5, fetch: 40.0, chop: 0.75, swell: 0.28, whitecaps: 0.2 },
        TidewaterConditions { wind: 7.0, fetch: 120.0, chop: 0.9, swell: 0.48, whitecaps: 0.5 },
        TidewaterConditions { wind: 12.0, fetch: 300.0, chop: 1.05, swell: 0.68, whitecaps: 0.75 },
        TidewaterConditions { wind: 20.0, fetch: 900.0, chop: 1.2, swell: 1.0, whitecaps: 1.0 },
    ];

    /// `frozen` as drawn, with or without snow falling.
    pub fn frozen_under(&self, snowing: bool) -> f32 {
        if self.frozen >= 0.0 { self.frozen } else if snowing { SNOW_FLOE_COVER } else { 0.0 }
    }

    /// Light under the r_waterFrozen cover (1 = open sea): both underwater
    /// composites dim everything below the surface by it.
    pub fn ice_light(&self) -> f32 { ice_light(self.frozen) }

    /// The wave height (m) the shared controls give this sea, after the frozen calming:
    /// the reference height over the resolved swell energy.
    fn frozen_wave_height(&self, ocean: &super::OceanSettings) -> f32 {
        Self::reference_waves().height * self.resolved(ocean).wave_scale() as f32
    }

    /// r_tidewaterShoreBreak, off while frozen (the slush calms the surf; the floes
    /// retreat from the shore instead).
    pub fn shore_break_on(&self) -> bool { self.shore_break && self.frozen <= 0.0 }

    /// Caustic strength under the r_waterFrozen slush (ours: the cover diffuses the sun,
    /// halving the caustics' swing; the composite's ice_light dims them with the rest).
    pub fn ice_caustics(&self) -> f32 { if self.frozen > 0.0 { 0.5 } else { 1.0 } }

    /// 1 while the slush covers the sea (r_waterFrozen on), else 0.
    pub fn ice_cover(&self) -> f32 { if self.frozen > 0.0 { 1.0 } else { 0.0 } }

    pub fn sanitize(mut self) -> Self {
        let d = Self::default();
        self.fetch = finite(self.fetch, d.fetch, 5.0, 2000.0);
        self.whitecaps = finite(self.whitecaps, d.whitecaps, 0.0, 1.0);
        self.slicks = finite(self.slicks, d.slicks, 0.0, 1.0);
        self.wind_foam = finite(self.wind_foam, d.wind_foam, 0.0, 2.0);
        self.spray = finite(self.spray, d.spray, 0.0, 2.0);
        self.vehicle_wake = finite(self.vehicle_wake, d.vehicle_wake, 0.0, 2.0);
        self.shore_strength = finite(self.shore_strength, d.shore_strength, 0.0, 3.0);
        self.lod_range_factor = finite(self.lod_range_factor, d.lod_range_factor, 1.0, 2.5);
        self.water_color = std::array::from_fn(|i| finite(self.water_color[i], d.water_color[i], 0.0, 1.0));
        self.shafts_strength = finite(self.shafts_strength, d.shafts_strength, 0.0, 3.0);
        self.murk = finite(self.murk, d.murk, 0.0, 2.0);
        self.depth_darkening = finite(self.depth_darkening, d.depth_darkening, 0.0, 2.0);
        self.shimmer = finite(self.shimmer, d.shimmer, 0.0, 2.5);
        self.shimmer_distance = finite(self.shimmer_distance, d.shimmer_distance, 0.0, 300.0);
        self.snow_density = finite(self.snow_density, d.snow_density, 0.0, 4.0);
        self.snow_color = std::array::from_fn(|i| finite(self.snow_color[i], d.snow_color[i], 0.0, 1.0));
        self.dive_lamp = finite(self.dive_lamp, d.dive_lamp, 0.0, 10.0);
        self.dive_lamp_color = std::array::from_fn(|i| finite(self.dive_lamp_color[i], d.dive_lamp_color[i], 0.0, 1.0));
        self.dive_lamp_range = finite(self.dive_lamp_range, d.dive_lamp_range, 1.0, 50.0);
        self.dive_lamp_cone = finite(self.dive_lamp_cone, d.dive_lamp_cone, 5.0, 85.0);
        self.saber_light_range = finite(self.saber_light_range, d.saber_light_range, 1.0, 5.0);
        self.underwater_tonemap = finite(self.underwater_tonemap, d.underwater_tonemap, 0.0, 1.0);
        self.break_detail = self.break_detail.min(3);
        self.fft_rate = finite(self.fft_rate, d.fft_rate, 0.0, 240.0);
        self.frozen = if self.frozen < 0.0 { FROZEN_BY_WEATHER } else { finite(self.frozen, d.frozen, 0.0, 1.0) };
        self.floe_scale = finite(self.floe_scale, d.floe_scale, 0.25, 10.0);
        self
    }

    pub(super) fn reference_waves() -> &'static super::SeaWaves {
        static REFERENCE: std::sync::OnceLock<super::SeaWaves> = std::sync::OnceLock::new();
        REFERENCE.get_or_init(super::SeaWaves::default)
    }

    /// A shared height multiplier is an energy multiplier squared in the FFT.
    /// The shared default is the reference, not a measured Tidewater Hs.
    pub fn height_for_swell(swell: f32) -> f32 {
        Self::reference_waves().height * (swell / 0.48).sqrt()
    }

    pub fn chop_for_shared(chop: f32) -> f32 {
        Self::reference_waves().choppiness * (chop / 0.9)
    }

    /// A preset picked by hand: it replaces the automatic sea.
    pub fn apply_conditions(o: &mut super::OceanSettings, index: usize) {
        o.tidewater.auto_sea = false;
        Self::apply_sea(o, Self::CONDITIONS[index]);
    }

    /// The sea of `o.wind`: between two presets by wind speed, Calm below the first and Storm past the
    /// last, with the swell running downwind.
    pub(super) fn follow_wind(o: &mut super::OceanSettings) {
        let mps = o.wind.speed / OCEAN_UNITS_PER_METER;
        let table = &Self::CONDITIONS;
        let next = table.iter().position(|p| mps <= p.wind).unwrap_or(table.len() - 1);
        let (a, b) = (table[next.saturating_sub(1)], table[next]);
        let t = ((mps - a.wind) / (b.wind - a.wind).max(1.0)).clamp(0.0, 1.0);
        let lerp = |a: f32, b: f32| a + (b - a) * t;
        Self::apply_sea(o, TidewaterConditions {
            wind: mps, fetch: lerp(a.fetch, b.fetch), chop: lerp(a.chop, b.chop),
            swell: lerp(a.swell, b.swell), whitecaps: lerp(a.whitecaps, b.whitecaps),
        });
        // `waves.direction` is a JKA wave angle, the negative of the wind's renderer XZ heading.
        o.waves.direction = (180.0 - o.wind.direction).rem_euclid(360.0) - 180.0;
    }

    fn apply_sea(o: &mut super::OceanSettings, p: TidewaterConditions) {
        o.waves.height = Self::height_for_swell(p.swell);
        o.waves.choppiness = Self::chop_for_shared(p.chop);
        o.tidewater.fetch = p.fetch;
        o.tidewater.whitecaps = p.whitecaps;
    }

    pub fn conditions_index(o: &super::OceanSettings, wind_mps: f32) -> usize {
        let close = |a: f32, b: f32| (a - b).abs() < 0.001;
        Self::CONDITIONS.iter().position(|p| {
            close(wind_mps, p.wind) && close(o.tidewater.fetch, p.fetch)
                && close(o.waves.height, Self::height_for_swell(p.swell))
                && close(o.waves.choppiness, Self::chop_for_shared(p.chop))
                && close(o.tidewater.whitecaps, p.whitecaps)
        }).unwrap_or(usize::MAX)
    }

    /// The local wind sea's wind (m/s) under the shared atmospheric wind.
    fn local_wind(wind: super::AtmosphericWind) -> f32 {
        (wind.speed / OCEAN_UNITS_PER_METER).clamp(0.5, 30.0)
    }

    /// Wind speed (m/s) summed over the sea's wave spectra, the local wind sea and the
    /// swell: GodotOceanWaves main.gd `total_wind_speed`, which mixes the open-sea audio.
    fn total_wind_speed(wind: super::AtmosphericWind) -> f32 {
        Self::local_wind(wind) + spectrum::WaveSystem::swell_default().wind_speed as f32
    }

    /// Wind speeds (m/s) the open sea's ocean and wind loops follow. Upstream's waves grow only with
    /// its wind; ours have their own height, so the ocean loop also hears the wind that would raise
    /// them: a fully developed sea's, height = 0.22 U^2 / g (Pierson-Moskowitz).
    pub fn open_sea_winds(&self, ocean: &super::OceanSettings, wind: super::AtmosphericWind) -> [f32; 2] {
        let total = Self::total_wind_speed(wind);
        let height = Self::reference_waves().height * self.resolved(ocean).wave_scale() as f32;
        [total.max((height * 9.81 / 0.22).max(0.0).sqrt()), total]
    }

    fn resolved(&self, ocean: &super::OceanSettings) -> ResolvedTidewaterSettings {
        let reference = Self::reference_waves();
        let wind = Self::local_wind(ocean.wind);
        // AtmosphericWind already drives particles in renderer XZ. Only the
        // independent swell uses a JKA wave angle. Keep the FFT on base wind.
        let wind_dir = ocean.wind.direction.rem_euclid(360.0);
        let mut swell_dir = (-ocean.waves.direction).rem_euclid(360.0);
        let mut chop = (0.9 * ocean.waves.choppiness / reference.choppiness.max(0.001)).clamp(0.0, 1.6);
        let height_ratio = f64::from(ocean.waves.height) / f64::from(reference.height.max(0.001));
        let mut energy = height_ratio.powi(2).clamp(0.0, 2.0 / 0.48);
        let mut whitecaps = self.whitecaps;
        if let Some(authored) = ocean.tidewater_authored.filter(|_| self.map_authoring) {
            // waveAngle steers the swell. Weather owns the local wind sea.
            swell_dir = (-authored.direction).rem_euclid(360.0);
            let r = f64::from((authored.amplitude / super::OceanAuthoring::default().amplitude).clamp(0.0, 4.0));
            energy *= r * r;
            chop = (chop * authored.wind_chop).clamp(0.0, 1.6);
            whitecaps = (whitecaps * authored.foam).clamp(0.0, 1.0);
        }
        // r_waterFrozen: grease ice damps the short waves first (Init_Spectrum
        // shortWavesFade, exp(-l^2 k^2) on the energy: 0.5 m leaves about 30% of the
        // amplitude at 2 m wavelength and 90% at 7 m), holds down the wind sea, the
        // chop and the whitecaps, and lets the long swell through.
        let frozen = self.ice_cover();
        let lerp = |a: f64, b: f64| a + (b - a) * f64::from(frozen);
        chop *= 1.0 - 0.6 * frozen;
        whitecaps *= 1.0 - frozen;
        ResolvedTidewaterSettings {
            wind, wind_dir, swell_dir, fetch: self.fetch, chop, whitecaps,
            local_scale: energy * lerp(1.0, 0.35), swell_scale: 0.48 * energy * lerp(1.0, 0.75),
            short_fade: [lerp(spectrum::WaveSystem::local_default().short_waves_fade, 0.5),
                lerp(spectrum::WaveSystem::swell_default().short_waves_fade, 0.5)],
            clarity: clarity(ocean),
            foam_gain: ocean.foam_gain,
            water_color: self.water_color, scattering_color: self.scattering_color(),
        }
    }
}

impl ResolvedTidewaterSettings {
    /// Wave height over the default sea's: the scales are energies, 1 and 0.48 there.
    fn wave_scale(&self) -> f64 { (self.swell_scale / 0.48).max(self.local_scale).max(0.0).sqrt() }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct ResolvedTidewaterSettings {
    wind: f32,
    wind_dir: f32,
    swell_dir: f32,
    fetch: f32,
    chop: f32,
    whitecaps: f32,
    local_scale: f64,
    swell_scale: f64,
    /// Local and swell WaveSystem short_waves_fade (r_waterFrozen).
    short_fade: [f64; 2],
    clarity: f32,
    foam_gain: f32,
    water_color: [f32; 3],
    scattering_color: [f32; 3],
}

// ---------------------------------------------------------------- ABI blocks

/// `Frame` (group 0 binding 0), 736 bytes (SPEC §6).
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Frame {
    view: [[f32; 4]; 4],
    proj: [[f32; 4]; 4],
    view_proj: [[f32; 4]; 4],
    inv_view: [[f32; 4]; 4],
    inv_proj: [[f32; 4]; 4],
    inv_view_proj: [[f32; 4]; 4],
    view_proj_no_jitter: [[f32; 4]; 4],
    prev_view_proj_no_jitter: [[f32; 4]; 4],
    camera_pos: [f32; 3],
    near: f32,
    prev_camera_pos: [f32; 3],
    far: f32,
    resolution: [f32; 2],
    inv_resolution: [f32; 2],
    output_resolution: [f32; 2],
    jitter: [f32; 2],
    prev_jitter: [f32; 2],
    frame_index: u32,
    time: f32,
    dt: f32,
    sea_level: f32,
    shore_full_sea: f32,
    /// ShoreBreak LOD flags (tw_frame shoreLod): 1 ribbon LOD, 2 light-column LOD.
    shore_lod: f32,
    sun_dir: [f32; 3],
    night: f32,
    sun_color: [f32; 3],
    exposure: f32,
    sky_irradiance: [f32; 3],
    camera_underwater: f32,
    horizon_color: [f32; 3],
    camera_water_height: f32,
    water_absorption: [f32; 3],
    wind_speed: f32,
    water_scattering: [f32; 3],
    env_intensity: f32,
    wind_dir: [f32; 2],
    reversed_depth: f32,
    horizon_depth: f32, // 1 when the open sea uses the positive clip-Z floor
    /// x: PONLAI_* bits (r_tidewaterPonlai*), y: Ponlai `shared.skyLift`,
    /// z: Ponlai `keyChroma` (1 sun key, 0 moon key), w: 1 when the sky atlas is valid.
    ponlai_sea: [f32; 4],
}
const _: () = assert!(std::mem::size_of::<Frame>() == 736);

impl Frame {
    /// Upstream defaults for every field no host value replaces.
    fn defaults() -> Self {
        let mut f = Self::zeroed();
        f.near = 0.1;
        f.far = 60000.0;
        f.resolution = [1.0; 2];
        f.inv_resolution = [1.0; 2];
        f.output_resolution = [1.0; 2];
        f.dt = 1.0 / 60.0;
        f.sun_dir = [0.309_426_37, 0.618_852_75, -0.721_994_9];
        f.sun_color = [1.0; 3];
        f.exposure = 1.0;
        f.sky_irradiance = [0.3, 0.4, 0.6];
        f.horizon_color = [0.6, 0.7, 0.8];
        f.water_absorption = [0.42, 0.075, 0.035];
        f.wind_speed = 7.0;
        f.water_scattering = [0.012, 0.018, 0.024];
        f.env_intensity = 1.0;
        f.wind_dir = [0.348_937_36, 0.937_146_05];
        f.reversed_depth = 1.0;
        f
    }

    /// The camera over a pool's plane. Returns what the next frame passes as `previous`.
    fn set_view(&mut self, jittered: &SurfaceCamera, still: &SurfaceCamera,
        previous: Option<PreviousView>, ndc_jitter: [f32; 2]) -> PreviousView {
        let now = (still.view_projection, [still.position_time[0], still.position_time[1], still.position_time[2]], ndc_jitter);
        let previous = previous.unwrap_or(now);
        self.view = still.view;
        self.proj = still.projection;
        self.view_proj = jittered.view_projection;
        self.inv_view = still.inverse_view;
        self.inv_proj = still.inverse_projection;
        self.inv_view_proj = jittered.inverse_view_projection;
        self.view_proj_no_jitter = now.0;
        self.camera_pos = now.1;
        self.jitter = ndc_jitter;
        (self.prev_view_proj_no_jitter, self.prev_camera_pos, self.prev_jitter) = previous;
        self.near = still.near;
        self.far = still.far;
        let [width, height, texel_x, texel_y] = still.viewport;
        self.resolution = [width, height];
        self.inv_resolution = [texel_x, texel_y];
        self.output_resolution = [width, height];
        now
    }
}

/// `MaterialParams1` (water `mat`), 112 bytes: WP1 layout plus a live crest color and the
/// r_waterFrozen block.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct MaterialParams {
    color: [f32; 3],
    opacity: f32,
    emissive: [f32; 3],
    roughness: f32,
    metalness: f32,
    alpha_test: f32,
    backscatter: f32,
    sss: f32,
    refraction: f32,
    foam_intensity: f32,
    water_roughness: f32,
    reflection_strength: f32,
    ssr: f32,
    debug_mode: i32,
    hull_active: f32,
    /// r_waterFrozen slush coverage (TW_FROZEN).
    frozen: f32,
    crest_color: [f32; 3],
    /// r_waterFrozenFloeScale (TW_FROZEN).
    floe_scale: f32,
    /// r_waterFrozen: the calmed sea's wave height (m), the floes' shore retreat.
    wave_height: f32,
    /// r_waterGlow times how dark it is (TW_GLOW).
    glow: f32,
    _pad_glow: [f32; 2],
}
const _: () = assert!(std::mem::size_of::<MaterialParams>() == 112);

const MATERIAL: MaterialParams = MaterialParams {
    color: [1.0; 3],
    opacity: 1.0,
    emissive: [0.0; 3],
    roughness: 1.0,
    metalness: 0.0,
    alpha_test: 0.0,
    backscatter: 0.035,
    sss: 1.0,
    refraction: 0.06,
    foam_intensity: 1.0,
    water_roughness: 0.035,
    reflection_strength: 1.0,
    ssr: 1.0,
    debug_mode: 0,
    hull_active: 0.0,
    frozen: 0.0,
    crest_color: DEFAULT_CREST_COLOR,
    floe_scale: 3.0,
    wave_height: 0.0,
    glow: 0.0,
    _pad_glow: [0.0; 2],
};

/// `WaterSurfaceParams`, 32 bytes: amplitude, slopeScale, foamCoverage,
/// foamSharpness, foamScale.
const WATER_SURFACE: [f32; 8] = [1.0, 1.0, 1.0, 2.2, 0.09, 0.0, 0.0, 0.0];

/// `SeaDetailParams`, 32 bytes: offset (m), gust, slick (r_tidewaterSlicks), then `wind_foam`,
/// which only the water reads.
const SEA_DETAIL_BYTES: u64 = 32;
fn sea_detail_params(offset: [f32; 2], slicks: f32, [cover, along_x, along_z]: [f32; 3]) -> [f32; 8] {
    [offset[0], offset[1], 1.0, slicks, cover, 0.0, along_x, along_z]
}

/// How fast the wind carries the foam (lines, lace and lasting whitecaps), over its own speed.
pub(super) const FOAM_SPEED: f32 = 0.1;
/// The water's rest of `SeaDetailParams`, after `sea_detail_params`: the foam's drift, a pad, and per
/// cascade how far the foam has moved since the drawn field stored it.
const FOAM_DRIFT_BYTES: u64 = 48;
fn foam_drift_params(foam: [f64; 2], stored: &[[f64; 2]; spectrum::CASCADES]) -> [f32; 12] {
    let mut out = [0.0; 12];
    for axis in 0..2 {
        out[axis] = foam[axis] as f32;
        for (c, at) in stored.iter().enumerate() { out[4 + c * 2 + axis] = (foam[axis] - at[axis]) as f32; }
    }
    out
}

/// The wind's foam lines (tw_wind_foam.slang): the mean share of the water they cover, and the unit
/// vector along them. They start with upstream's windrows, about 6 m/s, and thicken into a gale.
fn wind_foam(settings: &TidewaterSettings, wind: f32, wind_dir: [f32; 2]) -> [f32; 3] {
    let cover = if settings.frozen > 0.0 { 0.0 } else { wind_foam_cover(settings.wind_foam, wind) };
    [cover, wind_dir[0], wind_dir[1]]
}

/// The share of the water the foam lines cover at `wind` m/s, on the sea and on lakes.
pub(super) fn wind_foam_cover(amount: f32, wind: f32) -> f32 {
    let ease = |lo: f32, hi: f32| {
        let t = ((wind - lo) / (hi - lo)).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    amount * (0.025 * ease(4.0, 10.0) + 0.03 * ease(9.0, 22.0))
}

/// `Draw` (group 2), 160 bytes. The water vertex writes its own world position,
/// so the model is identity.
fn draw_record() -> [f32; 40] {
    let mut record = [0.0; 40];
    let identity = Mat4::IDENTITY.to_cols_array();
    record[..16].copy_from_slice(&identity);
    record[16..32].copy_from_slice(&identity);
    record
}

pub mod lighting;
pub mod caustic_waves;
pub mod caustic_noise;
pub mod fish_shadow;
pub mod post_effects;
pub mod air_haze;
pub mod shoreline;
pub mod shorebreak;
pub mod wind_spray;
pub(super) mod vehicle_wake;
pub use air_haze::{AirHaze, HazeInput, OpenWater};
pub use lighting::{DiveLampParams, ReefLightParams, TidewaterLighting, TidewaterHookParams};
use lighting::{LightingPipelines, LightingResources};

// ------------------------------------------------------------------ layouts

/// `TwDjkClip`: six vectors, the pool's cubemap probes, then the map's water
/// edges (`map_water_edges`).
const CLIP_BASE_FLOATS: usize = 24 + 12 * super::PoolCubemap::MAX_PROBES;
const CLIP_EDGE_VECTORS: usize = 2 + sky_extend::SEGMENTS_PER_POOL + 2 * super::OCEAN_POOL_MASK_TRIANGLES;
const CLIP_FLOATS: usize = CLIP_BASE_FLOATS + 4 * CLIP_EDGE_VECTORS;

/// `r_oceanSkyFill 0`: what `twDjkClipped` needs to follow the map's water as
/// lake.slang `jka_water_contains` does: the outline inside the pool's bounds,
/// and outside them the edges that touch sky. In metres. Returns the floats used.
fn map_water_edges(
    clip: &mut [f32], masks: &super::OceanMasks, index: usize,
    extension: Option<&sky_extend::SkyExtension>,
) -> usize {
    let metres = |v: f32| v / OCEAN_UNITS_PER_METER;
    let first = masks.ranges[index][0] as usize * 2;
    let count = (masks.ranges[index][1] as usize).min(super::OCEAN_POOL_MASK_TRIANGLES);
    let segments = extension.map_or(0, |sky| sky.count.min(sky_extend::SEGMENTS_PER_POOL));
    let (header, rest) = clip.split_at_mut(8);
    header[0] = segments as f32;
    header[1] = count as f32;
    for (to, from) in header[4..].iter_mut().zip(masks.tiles[index]) {
        *to = f32::from_bits(from);
    }
    let (sky, triangles) = rest.split_at_mut(4 * sky_extend::SEGMENTS_PER_POOL);
    if let Some(extension) = extension {
        for (to, &[wall, lo, hi, side]) in sky.chunks_exact_mut(4).zip(&extension.segments[..segments]) {
            to.copy_from_slice(&[metres(wall), metres(lo), metres(hi), side]);
        }
    }
    for (to, from) in triangles.chunks_exact_mut(4).zip(&masks.triangles[first..first + count * 2]) {
        to.copy_from_slice(&from.map(metres));
    }
    8 + 4 * sky_extend::SEGMENTS_PER_POOL + 8 * count
}

#[derive(Clone, Copy)]
enum Kind {
    Uniform,
    Storage,
    ReadStorage,
    Texture,
    TextureArray,
    TextureCubeArray,
    /// A filterable 3D texture (the Ponlai sea's haze volumes).
    Texture3D,
    Unfilterable,
    Store2D,
    StoreArray,
    /// The host's multisampled depth target, read with Load.
    DepthMs,
    /// Raw CSM depth array (host ShadowResources), read with Load like the
    /// scene depth: an unfilterable float view of Depth32Float.
    DepthArray,
}
use Kind::*;

fn layout_entry(slot: u32, kind: Kind, visibility: wgpu::ShaderStages) -> wgpu::BindGroupLayoutEntry {
    use wgpu::{BindingType as T, BufferBindingType as B, TextureViewDimension as D};
    let texture = |view_dimension, filterable| T::Texture {
        sample_type: wgpu::TextureSampleType::Float { filterable },
        view_dimension,
        multisampled: false,
    };
    let storage = |view_dimension| T::StorageTexture {
        access: wgpu::StorageTextureAccess::WriteOnly,
        format: wgpu::TextureFormat::Rgba16Float,
        view_dimension,
    };
    let buffer = |ty| T::Buffer { ty, has_dynamic_offset: false, min_binding_size: None };
    let ty = match kind {
        Uniform => buffer(B::Uniform),
        Storage => buffer(B::Storage { read_only: false }),
        ReadStorage => buffer(B::Storage { read_only: true }),
        Texture => texture(D::D2, true),
        TextureArray => texture(D::D2Array, true),
        TextureCubeArray => texture(D::CubeArray, true),
        Texture3D => texture(D::D3, true),
        Unfilterable => texture(D::D2, false),
        Store2D => storage(D::D2),
        StoreArray => storage(D::D2Array),
        DepthArray => texture(D::D2Array, false),
        DepthMs => T::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: false },
            view_dimension: D::D2,
            multisampled: true,
        },
    };
    wgpu::BindGroupLayoutEntry { binding: slot, visibility, ty, count: None }
}

/// Group 1 of each pipeline: (Slang binding, kind) in binding order. The
/// runtime compiler compacts the bindings to slots 0.. in this order.
const INIT: &[(u32, Kind)] = &[(0, Uniform), (1, Storage), (2, Storage)];
const CONJUGATE: &[(u32, Kind)] = &[(0, Storage), (1, Storage)];
const COPY_H0: &[(u32, Kind)] = &[(0, Storage), (1, Storage), (2, Storage)];
const ROWS: &[(u32, Kind)] = &[(0, Uniform), (1, Storage), (2, Storage), (3, Storage)];
const COLUMNS: &[(u32, Kind)] = &[
    (0, Uniform), (1, Storage), (2, Storage), (3, Storage), (4, StoreArray), (5, StoreArray),
];
const MIPS_A: &[(u32, Kind)] = &[
    (0, Storage), (1, Storage), (2, StoreArray), (3, StoreArray), (4, StoreArray), (5, StoreArray), (6, StoreArray),
];
const MIPS_B: &[(u32, Kind)] = &[(0, Storage), (1, StoreArray), (2, StoreArray), (3, StoreArray)];
const FOAM: &[(u32, Kind)] = &[(0, Store2D)];
const QUERY: &[(u32, Kind)] = &[
    (0, TextureArray), (1, TextureArray), (2, Uniform), (3, Uniform), (4, ReadStorage), (5, Storage),
];
/// WaterSkyLight: the client sky atlas and its uniforms, the water query's results.
const SKY_LIGHT: &[(u32, Kind)] = &[(0, Texture), (1, Uniform), (2, Storage)];
/// WaterMaterial__depthFull: 0-1 the client sky atlas (tw_client_djk_water),
/// 2 whale marks compiled out, 15 the pool clip, 16-17 the Ponlai sea's haze
/// volumes and their composite's parameters (r_seaHaze), 18-19 the
/// neutral cloud shadow map and its uniforms (tw_cloud_shadow), 20-24 the shared
/// Fluid Ninja wake (tw_ninja_wake: velocity, pressure, flow map, window, host foam),
/// 25-26 the Ponlai grade (tw_water_grade), 27 the rain impact normal atlas, 28-29 what the
/// flat water mirrors (blue_water_gpu::under_mirror), 30 the room light (room_light.rs), 31 the planar captures, 32 the
/// map shader's environment image, 33 the pool's cubemap, 34 Blue Water's foam texture (tw_wind_foam),
/// 35-37 the foam of vehicles (tw_vehicle_foam: maps, lace, `TwVehicleFoam`).
const WATER: &[(u32, Kind)] = &[
    (0, Texture), (1, Uniform), (3, TextureArray), (4, TextureArray), (5, Uniform), (6, Uniform),
    (7, Texture), (8, Uniform), (9, Texture), (10, Uniform), (11, ReadStorage), (12, Uniform),
    (13, Texture), (14, Unfilterable), (15, Uniform), (16, Texture3D), (17, Uniform),
    (18, Texture), (19, Uniform),
    (20, Texture), (21, Texture), (22, Texture), (23, Uniform), (24, Texture),
    (25, Uniform), (26, Texture3D), (27, TextureArray), (28, Texture), (29, Texture), (30, Texture),
    (31, TextureArray), (32, Texture), (33, TextureCubeArray), (34, Texture),
    (35, TextureArray), (36, Texture), (37, Uniform),
];
/// `TwCloudShadow`.
const CLOUD_SHADOW_BYTES: u64 = 64;
/// `PonlaiSeaHaze` floats (renderer ponlai_relight SEA_HAZE_PARAMS).
const SEA_HAZE_PARAMS: usize = 108;
const GROUP0: [u32; 19] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18];

/// A cloud shadow map that shades nothing.
fn no_cloud_shadow(device: &wgpu::Device) -> (wgpu::TextureView, wgpu::Buffer) {
    (
        device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Tidewater cloud shadow stand-in"),
            size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
            mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm, usage: wgpu::TextureUsages::TEXTURE_BINDING, view_formats: &[],
        }).create_view(&Default::default()),
        device.create_buffer(&wgpu::BufferDescriptor { label: Some("Tidewater no cloud shadow"), size: CLOUD_SHADOW_BYTES,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false }),
    )
}

fn group0_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    use wgpu::SamplerBindingType as S;
    let visibility = wgpu::ShaderStages::VERTEX_FRAGMENT | wgpu::ShaderStages::COMPUTE;
    let sampler = |binding, kind| wgpu::BindGroupLayoutEntry {
        binding, visibility, ty: wgpu::BindingType::Sampler(kind), count: None,
    };
    let mut entries = vec![wgpu::BindGroupLayoutEntry {
        binding: 0,
        visibility,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: wgpu::BufferSize::new(std::mem::size_of::<Frame>() as u64),
        },
        count: None,
    }];
    entries.extend((1..=6).map(|b| sampler(b, S::Filtering)));
    entries.extend((7..=8).map(|b| sampler(b, S::NonFiltering)));
    entries.push(sampler(9, S::Comparison));
    entries.push(layout_entry(10, Texture, visibility));
    entries.push(layout_entry(11, Uniform, visibility));
    entries.push(layout_entry(12, Texture, visibility));
    entries.push(layout_entry(13, Texture, visibility));
    entries.push(layout_entry(14, Texture, visibility));
    entries.push(layout_entry(15, ReadStorage, wgpu::ShaderStages::VERTEX_FRAGMENT));
    entries.push(layout_entry(16, ReadStorage, wgpu::ShaderStages::VERTEX_FRAGMENT));
    entries.push(layout_entry(17, Texture, wgpu::ShaderStages::FRAGMENT));
    entries.push(layout_entry(18, Uniform, wgpu::ShaderStages::FRAGMENT));
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Tidewater frame"),
        entries: &entries,
    })
}

/// The shared samplers of `GPU.js:81-98`, in group-0 binding order 1..9.
fn samplers(device: &wgpu::Device) -> Vec<wgpu::Sampler> {
    use wgpu::{AddressMode as A, FilterMode as F, MipmapFilterMode as M};
    let make = |label: &'static str, address: A, linear: bool, anisotropy: u16, compare: Option<wgpu::CompareFunction>| {
        let (filter, mip) = if linear { (F::Linear, M::Linear) } else { (F::Nearest, M::Nearest) };
        device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some(label),
            address_mode_u: address,
            address_mode_v: address,
            address_mode_w: address,
            mag_filter: filter,
            min_filter: filter,
            mipmap_filter: if compare.is_some() { M::Nearest } else { mip },
            anisotropy_clamp: anisotropy,
            compare,
            ..Default::default()
        })
    };
    vec![
        make("Tidewater linear repeat", A::Repeat, true, 1, None),
        make("Tidewater linear clamp", A::ClampToEdge, true, 1, None),
        make("Tidewater linear mirror", A::MirrorRepeat, true, 1, None),
        make("Tidewater aniso repeat", A::Repeat, true, 8, None),
        make("Tidewater aniso clamp", A::ClampToEdge, true, 8, None),
        make("Tidewater aniso4 repeat", A::Repeat, true, 4, None),
        make("Tidewater nearest clamp", A::ClampToEdge, false, 1, None),
        make("Tidewater nearest repeat", A::Repeat, false, 1, None),
        make("Tidewater shadow", A::ClampToEdge, true, 1, Some(wgpu::CompareFunction::Less)),
    ]
}

// ---------------------------------------------------------------- pipelines

struct Kernel {
    pipeline: wgpu::ComputePipeline,
    layout: wgpu::BindGroupLayout,
}

fn stage(
    device: &wgpu::Device,
    source: &str,
    entry: &str,
    stage: crate::slang_runtime::Stage,
    groups: &[&[u32]],
    workgroup: (u32, u32, u32),
) -> Result<wgpu::ShaderModule, String> {
    stage_with(device, source, entry, stage, &Default::default(), groups, workgroup)
}

fn stage_with(
    device: &wgpu::Device,
    source: &str,
    entry: &str,
    stage: crate::slang_runtime::Stage,
    defines: &std::collections::BTreeMap<String, String>,
    groups: &[&[u32]],
    workgroup: (u32, u32, u32),
) -> Result<wgpu::ShaderModule, String> {
    crate::renderer::prepare_slotted_slang_stage(device, source, entry, stage, defines, groups, workgroup)
        .map_err(|error| format!("{entry}: {error}"))
}

/// Halves a texture: one full-screen triangle per level (Mipmaps.js).
fn mip_pipeline(device: &wgpu::Device, label: &str, format: wgpu::TextureFormat) -> Result<wgpu::RenderPipeline, String> {
    let mip_source = source!("FoamTexture__mipmap_rgba16float");
    let mip_groups: &[&[u32]] = &[&[0, 1]];
    let mip_vs = stage(device, mip_source, "vs", crate::slang_runtime::Stage::Vertex, mip_groups, (1, 1, 1))?;
    let mip_fs = stage(device, mip_source, "fs", crate::slang_runtime::Stage::Fragment, mip_groups, (1, 1, 1))?;
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some(label),
        entries: &[
            layout_entry(0, Texture, wgpu::ShaderStages::FRAGMENT),
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
        ],
    });
    let mip_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(label),
        bind_group_layouts: &[Some(&layout)],
        immediate_size: 0,
    });
    Ok(device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(&mip_pipeline_layout),
        vertex: wgpu::VertexState {
            module: &mip_vs,
            entry_point: Some("vs"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        fragment: Some(wgpu::FragmentState {
            module: &mip_fs,
            entry_point: Some("fs"),
            compilation_options: Default::default(),
            targets: &[Some(format.into())],
        }),
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        multiview_mask: None,
        cache: crate::pipeline_cache::get().as_ref(),
    }))
}

fn group1_layout(
    device: &wgpu::Device,
    label: &str,
    table: &[(u32, Kind)],
    visibility: wgpu::ShaderStages,
) -> wgpu::BindGroupLayout {
    let entries: Vec<_> = table.iter().enumerate()
        .map(|(slot, &(_, kind))| layout_entry(slot as u32, kind, visibility))
        .collect();
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some(label), entries: &entries })
}

fn kernel(
    device: &wgpu::Device,
    group0: &wgpu::BindGroupLayout,
    label: &'static str,
    source: &str,
    table: &[(u32, Kind)],
    workgroup: (u32, u32, u32),
) -> Result<Kernel, String> {
    kernel_with(device, group0, label, source, &Default::default(), table, workgroup)
}

fn kernel_with(
    device: &wgpu::Device,
    group0: &wgpu::BindGroupLayout,
    label: &'static str,
    source: &str,
    defines: &std::collections::BTreeMap<String, String>,
    table: &[(u32, Kind)],
    workgroup: (u32, u32, u32),
) -> Result<Kernel, String> {
    let ids: Vec<u32> = table.iter().map(|entry| entry.0).collect();
    let module = stage_with(device, source, "main", crate::slang_runtime::Stage::Compute, defines, &[&GROUP0, &ids], workgroup)
        .map_err(|error| format!("{label} {error}"))?;
    let layout = group1_layout(device, label, table, wgpu::ShaderStages::COMPUTE);
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(label),
        bind_group_layouts: &[Some(group0), Some(&layout)],
        immediate_size: 0,
    });
    let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some(label),
        layout: Some(&pipeline_layout),
        module: &module,
        entry_point: Some("main"),
        compilation_options: Default::default(),
        cache: crate::pipeline_cache::get().as_ref(),
    });
    Ok(Kernel { pipeline, layout })
}

/// Everything compiled: built on a pipeline worker, as the Hybrid surface.
pub(super) struct Pipelines {
    format: wgpu::TextureFormat,
    samples: u32,
    group0: wgpu::BindGroupLayout,
    init: Kernel,
    conjugate: Kernel,
    copy_h0: Kernel,
    rows: Kernel,
    columns: Kernel,
    /// [displacement, derivatives]
    mips_a: [Kernel; 2],
    mips_b: [Kernel; 2],
    foam: Kernel,
    query: Kernel,
    sky_light: Kernel,
    foam_mip: wgpu::RenderPipeline,
    foam_mip_layout: wgpu::BindGroupLayout,
    /// All features (every WaterVariant bit): the fallback until a lean variant is built.
    water: wgpu::RenderPipeline,
    /// The water's vertex stage and pipeline layout, shared by the lazy variants.
    water_vs: wgpu::ShaderModule,
    water_pipeline_layout: wgpu::PipelineLayout,
    water_layout: wgpu::BindGroupLayout,
    draw_layout: wgpu::BindGroupLayout,
    underwater: Option<Underwater>,
    lighting: Option<LightingPipelines>,
    effects: post_effects::PostPipelines,
    /// `r_showtris` ocean wireframe, where the adapter draws lines.
    wireframe: Option<wgpu::RenderPipeline>,
    scene_copy: SceneCopyPipelines,
    wake_foam: super::wake_foam::WakeFoamPipeline,
    /// The texels of `Resources::wind_foam`, generated here on the worker.
    wind_foam: blue_water_core::foam_texture::FoamTexture,
}

impl Pipelines {
    fn build(device: &wgpu::Device, format: wgpu::TextureFormat, samples: u32) -> Result<Self, String> {
        use crate::slang_runtime::Stage;
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let group0 = group0_layout(device);
        let k = |label, source, table, workgroup| kernel(device, &group0, label, source, table, workgroup);
        let init = k("Tidewater init spectrum", source!("OceanFFT__Init_Spectrum"), INIT, (16, 16, 1))?;
        let conjugate = k("Tidewater conjugate", source!("OceanFFT__Conjugate"), CONJUGATE, (16, 16, 1))?;
        let copy_h0 = k("Tidewater copy h0", source!("OceanFFT__Copy_H0"), COPY_H0, (16, 16, 1))?;
        let rows = k("Tidewater FFT rows", source!("OceanFFT__FFT_Rows"), ROWS, (128, 1, 1))?;
        let columns = k("Tidewater FFT columns", source!("OceanFFT__FFT_Columns"), COLUMNS, (128, 1, 1))?;
        let mips_a = [
            k("Tidewater mips A displacement", source!("OceanFFT__Mips_A_oceanDisplacement"), MIPS_A, (16, 16, 1))?,
            k("Tidewater mips A derivatives", source!("OceanFFT__Mips_A_oceanDerivatives"), MIPS_A, (16, 16, 1))?,
        ];
        let mips_b = [
            k("Tidewater mips B displacement", source!("OceanFFT__Mips_B_oceanDisplacement"), MIPS_B, (8, 8, 1))?,
            k("Tidewater mips B derivatives", source!("OceanFFT__Mips_B_oceanDerivatives"), MIPS_B, (8, 8, 1))?,
        ];
        let foam = k("Tidewater foam pattern", source!("FoamTexture__Foam_Pattern"), FOAM, (8, 8, 1))?;
        let query = k("Tidewater water queries", source!("WaterQuery__Water_Queries"), QUERY, (64, 1, 1))?;
        let sky_light = k("Tidewater sky light", source!("WaterSkyLight"), SKY_LIGHT, (1, 1, 1))?;

        // Foam mip chain: Mipmaps.js, its own group 0 (source mip + linear clamp).
        let foam_mip = mip_pipeline(device, "Tidewater foam mip", wgpu::TextureFormat::Rgba16Float)?;
        let foam_mip_layout = foam_mip.get_bind_group_layout(0);

        // Water: opaque, depth-writing, double-sided (SPEC §9).
        let water_source = source!("WaterMaterial__depthFull");
        let ids: Vec<u32> = WATER.iter().map(|entry| entry.0).collect();
        let water_groups: &[&[u32]] = &[&GROUP0, &ids, &[0, 1]];
        let water_vs = stage(device, water_source, "vs", Stage::Vertex, water_groups, (1, 1, 1))?;
        // Every feature compiled in, switched at runtime: the always-ready fallback.
        // The lean variants (WaterVariant) are built lazily and drawn once ready.
        let water_fs = stage(device, &water_fs_source(true), "fs", Stage::Fragment, water_groups, (1, 1, 1))?;
        let water_layout = group1_layout(device, "Tidewater water", WATER, wgpu::ShaderStages::VERTEX_FRAGMENT);
        let draw_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Tidewater draw"),
            entries: &[
                layout_entry(0, Uniform, wgpu::ShaderStages::VERTEX_FRAGMENT),
                layout_entry(1, Unfilterable, wgpu::ShaderStages::FRAGMENT),
            ],
        });
        let water_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Tidewater water"),
            bind_group_layouts: &[Some(&group0), Some(&water_layout), Some(&draw_layout)],
            immediate_size: 0,
        });
        let water = water_pipeline(device, "Tidewater water", &water_pipeline_layout, &water_vs, &water_fs, format, samples);
        // M2: a failure leaves the view below the surface without a medium.
        let underwater = Underwater::build(device, &group0, &water_pipeline_layout, &water_vs, water_groups, format, samples)
            .map_err(|error| eprintln!("[TIDEWATER] underwater view unavailable: {error}"))
            .ok();
        let lighting = LightingPipelines::build(device, &group0)
            .map_err(|error| eprintln!("[TIDEWATER] underwater lighting unavailable: {error}"))
            .ok();
        let effects = post_effects::PostPipelines::build(device, &group0, format, samples, lighting.is_some());
        let wireframe = device.features().contains(wgpu::Features::POLYGON_MODE_LINE).then(|| {
            let fs = stage(device, water_source, "fs_wire", Stage::Fragment, water_groups, (1, 1, 1))
                .map_err(|error| eprintln!("[TIDEWATER] wireframe unavailable: {error}"))
                .ok()?;
            Some(device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("Tidewater water wireframe"),
                layout: Some(&water_pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &water_vs,
                    entry_point: Some("vs"),
                    compilation_options: Default::default(),
                    buffers: &water_buffers(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &fs,
                    entry_point: Some("fs_wire"),
                    compilation_options: Default::default(),
                    targets: &[Some(format.into())],
                }),
                primitive: wgpu::PrimitiveState {
                    cull_mode: None,
                    polygon_mode: wgpu::PolygonMode::Line,
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: wgpu::TextureFormat::Depth32Float,
                    depth_write_enabled: Some(false),
                    depth_compare: Some(wgpu::CompareFunction::Always),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: wgpu::MultisampleState { count: samples, ..Default::default() },
                multiview_mask: None,
                cache: crate::pipeline_cache::get().as_ref(),
            }))
        }).flatten();
        if let Some(error) = futures_lite::future::block_on(scope.pop()) {
            return Err(format!("Tidewater pipelines: {error}"));
        }
        Ok(Self {
            format, samples, group0, init, conjugate, copy_h0, rows, columns, mips_a, mips_b, foam, query, sky_light,
            foam_mip, foam_mip_layout, water, water_vs, water_pipeline_layout, water_layout, draw_layout, underwater, lighting, effects, wireframe,
            scene_copy: SceneCopyPipelines::with_mirror(device, samples, format),
            wake_foam: super::wake_foam::WakeFoamPipeline::new(device),
            wind_foam: blue_water_core::foam_texture::FoamTexture::generate(),
        })
    }
}

// Water fragment variants: each clear bit compiles a feature out of `fs`
// (WaterMaterial__depthFull TW_* defines). A large share of the screen is water, and
// a feature switched only at runtime still costs its registers in every pixel.
/// `frame.ponlaiSea.x`, WaterMaterial's PONLAI_REFLECTION, PONLAI_HAZE and PONLAI_GLINT.
fn ponlai_bits(settings: &super::OceanSettings) -> u8 {
    u8::from(settings.tidewater.ponlai_reflection) | u8::from(settings.sea_haze) << 1 | u8::from(settings.tidewater.ponlai_glint) << 2
}

/// TW_SHOREBREAK: ShoreBreak surf shading (pixels the shore field can cover).
const WV_SHORE: u16 = 1;
/// TW_POOL_CLIP: the footprint discard of bounded pools (sky-extended pools skip it,
/// keeping early depth testing).
const WV_CLIP: u16 = 2;
/// TW_PONLAI_SEA: any of the r_tidewaterPonlai* features.
const WV_PONLAI: u16 = 4;
/// TW_SSR: r_waterReflections' scene reflections: `WV_MARCH`'s, or the half-resolution trace.
const WV_SSR: u16 = 8;
/// TW_FROZEN: r_waterFrozen's slush layer (2 in a lean variant: the water shading compiled out).
const WV_FROZEN: u16 = 16;
/// TW_NINJA_WAKE: the shared Fluid Ninja wake (only the pool its window is on).
const WV_WAKE: u16 = 32;
/// TW_SLICKS: r_tidewaterSlicks' calm streaks.
const WV_SLICKS: u16 = 64;
/// TW_FROM_BELOW: the surface seen from under the water (`Slot::below`).
const WV_BELOW: u16 = 128;
/// TW_SEABED: what lies under the water, seen through it (the traced bed and the scene behind).
const WV_SEABED: u16 = 256;
/// TW_ROOM_LIGHT: the light grid's light in place of the sky's, on maps without a sun (room_light.rs).
const WV_ROOM: u16 = 512;
/// TW_SSR_MARCH: with WV_SSR, the reflection march at every pixel. Without it the shader looks up
/// the trace of the camera pool's plane (r_waterReflectionResolution) the planar capture or the map's image (`Slot::mirrored`).
const WV_MARCH: u16 = 1024;
/// TW_WIND_FOAM: r_tidewaterWindFoam's lines, with wind enough for them.
const WV_WINDFOAM: u16 = 2048;
/// TW_SAILING: a jaPRO map's sea (`spectrum::Sailing`).
const WV_SAILING: u16 = 4096;
/// TW_GLOW: r_waterGlow's plankton, at night.
const WV_GLOW: u16 = 8192;
/// Every bit: `Pipelines.water` itself.
const WV_ALL: u16 = 16383;
/// Camera height over the waves (m) above which a pool drops WV_BELOW. The shader can only
/// take the underside within 1.5 m of the surface; the rest covers the query readback's delay.
const BELOW_REACH_M: f32 = 3.0;
/// Seconds a lean variant may be missing before the log says the full shader is still drawn.
const VARIANT_GRACE_SECONDS: f32 = 10.0;
/// Pipeline job slots WATER_VARIANT_SLOT + bits (one compile per variant at a time).
const WATER_VARIANT_SLOT: u32 = 2;

/// The source of `fs`: with `wake`, the private Fluid Ninja lake wake appended
/// (contract in jka-ninja lake_api.rs) and TW_NINJA_WAKE set. Without the private provider
/// the wake never runs and the plain source serves every variant.
fn water_fs_source(wake: bool) -> std::borrow::Cow<'static, str> {
    let source = source!("WaterMaterial__depthFull");
    match jka_ninja::lake_wake_slang().filter(|_| wake) {
        Some(private) => format!("#define TW_NINJA_WAKE 1\n{source}\n{private}").into(),
        None => source.into(),
    }
}

fn build_water_variant(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    vs: &wgpu::ShaderModule,
    bits: u16,
    format: wgpu::TextureFormat,
    samples: u32,
) -> Result<wgpu::RenderPipeline, String> {
    use crate::slang_runtime::Stage;
    let flag = |bit: u16| if bits & bit != 0 { "1" } else { "0" }.to_owned();
    let defines: std::collections::BTreeMap<String, String> = [
        ("TW_SHOREBREAK".to_owned(), flag(WV_SHORE)),
        ("TW_POOL_CLIP".to_owned(), flag(WV_CLIP)),
        ("TW_PONLAI_SEA".to_owned(), flag(WV_PONLAI)),
        ("TW_SSR".to_owned(), flag(WV_SSR)),
        ("TW_SSR_MARCH".to_owned(), flag(WV_MARCH)),
        ("TW_SSR_MIRROR".to_owned(), if bits & WV_MARCH != 0 { "0" } else { "1" }.to_owned()),
        ("TW_SLICKS".to_owned(), flag(WV_SLICKS)),
        ("TW_WIND_FOAM".to_owned(), flag(WV_WINDFOAM)),
        // Of the wake's class: both are only near what stirs the water.
        ("TW_VEHICLE_FOAM".to_owned(), flag(WV_WAKE)),
        ("TW_SAILING".to_owned(), flag(WV_SAILING)),
        ("TW_GLOW".to_owned(), flag(WV_GLOW)),
        ("TW_FROM_BELOW".to_owned(), flag(WV_BELOW)),
        ("TW_SEABED".to_owned(), flag(WV_SEABED)),
        ("TW_ROOM_LIGHT".to_owned(), flag(WV_ROOM)),
        // A lean variant with the slush is drawn only while frozen: 2 compiles the water shading
        // out (`Pipelines.water`, the fallback, keeps the default 1, a runtime switch).
        ("TW_FROZEN".to_owned(), if bits & WV_FROZEN != 0 { "2" } else { "0" }.to_owned()),
    ].into();
    let ids: Vec<u32> = WATER.iter().map(|entry| entry.0).collect();
    let groups: &[&[u32]] = &[&GROUP0, &ids, &[0, 1]];
    let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let fs = stage_with(device, &water_fs_source(bits & WV_WAKE != 0), "fs", Stage::Fragment, &defines, groups, (1, 1, 1))?;
    let pipeline = water_pipeline(device, "Tidewater water variant", layout, vs, &fs, format, samples);
    if let Some(error) = futures_lite::future::block_on(scope.pop()) {
        return Err(error.to_string());
    }
    Ok(pipeline)
}

/// Water: opaque, depth-writing, double-sided (SPEC §9). `fs` entry point.
fn water_pipeline(
    device: &wgpu::Device,
    label: &str,
    layout: &wgpu::PipelineLayout,
    vs: &wgpu::ShaderModule,
    fs: &wgpu::ShaderModule,
    format: wgpu::TextureFormat,
    samples: u32,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: vs,
            entry_point: Some("vs"),
            compilation_options: Default::default(),
            buffers: &water_buffers(),
        },
        fragment: Some(wgpu::FragmentState {
            module: fs,
            entry_point: Some("fs"),
            compilation_options: Default::default(),
            targets: &[Some(format.into())],
        }),
        primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: wgpu::TextureFormat::Depth32Float,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: wgpu::MultisampleState { count: samples, ..Default::default() },
        multiview_mask: None,
        cache: crate::pipeline_cache::get().as_ref(),
    })
}

/// The CDLOD grid vertex and its per-node instance (SPEC §9).
fn water_buffers() -> [Option<wgpu::VertexBufferLayout<'static>>; 2] {
    const POSITION: [wgpu::VertexAttribute; 1] = wgpu::vertex_attr_array![0 => Float32x3];
    const NODE: [wgpu::VertexAttribute; 1] = wgpu::vertex_attr_array![1 => Float32x4];
    [
        Some(wgpu::VertexBufferLayout {
            array_stride: 12,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &POSITION,
        }),
        Some(wgpu::VertexBufferLayout {
            array_stride: 16,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &NODE,
        }),
    ]
}

/// SceneRenderer's waterMask target and PostFX's medium target.
const MASK_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const MEDIUM_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::R8Unorm;

/// Underwater__medium group 1: 0-4 the camera query and wave field, 11 depth,
/// 12 water mask, 13 UnderwaterParams (5-10 compiled out).
fn medium_table(samples: u32) -> [(u32, Kind); 8] {
    let depth = if samples > 1 { DepthMs } else { Unfilterable };
    [(0, ReadStorage), (1, TextureArray), (2, TextureArray), (3, Uniform), (4, Uniform), (11, depth), (12, Texture), (13, Uniform)]
}

/// `UnderwaterParams`, 384 bytes (Underwater.js:66-90, then DinurdoJK's).
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct UnderwaterParams {
    cam_world: [[f32; 4]; 4],
    cam_pos: [f32; 3],
    lens_distance: f32,
    /// p00, p11, near, far
    proj: [f32; 4],
    shafts: f32,
    band: f32,
    enabled: f32,
    torch_beam: f32,
    has_shafts: f32,
    /// r_waterFrozen: `ice_light`, applied by the underwater composite.
    ice_light: f32,
    /// r_tidewaterUnderwaterTonemap, 0 when the final post tonemaps; set in `tidewater_underwater`.
    tonemap: f32,
    /// Weight of this frame's shaft march (`post_effects`), 1 without usable history.
    history: f32,
    /// The dive lamps the composite overlays (`OceanGpu::tidewater_lamp_overlay`), in metres; set in
    /// `tidewater_underwater`, zero when the surfaces shade them.
    lamps: DiveLampParams,
    /// r_tidewaterMurk.
    murk: f32,
    /// Counts the march's frames: `Frame::frame_index` stands still without TAA or DLSS.
    noise_frame: f32,
    /// 1 for an 8-bit scene target.
    dither: f32,
    _pad: f32,
    fish: fish_shadow::FishShadowWindow,
    coral: fish_shadow::FishShadowWindow,
    /// Underwater__shimmer: strength (1 = HL2), metres to full strength, unused.
    shimmer: [f32; 4],
}
const _: () = assert!(std::mem::size_of::<UnderwaterParams>() == 416);

/// Tidewater's lens: the water mask redraw, the medium per pixel and the
/// scene copy the composite (`post_effects`) reads (Underwater.js, PostFX.js:177-229).
struct Underwater {
    mask: wgpu::RenderPipeline,
    medium: wgpu::RenderPipeline,
    medium_layout: wgpu::BindGroupLayout,
    copy: wgpu::RenderPipeline,
    copy_layout: wgpu::BindGroupLayout,
}

impl Underwater {
    fn build(
        device: &wgpu::Device,
        group0: &wgpu::BindGroupLayout,
        water_layout: &wgpu::PipelineLayout,
        water_vs: &wgpu::ShaderModule,
        water_groups: &[&[u32]],
        format: wgpu::TextureFormat,
        samples: u32,
    ) -> Result<Self, String> {
        use crate::slang_runtime::Stage;
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let defines: std::collections::BTreeMap<String, String> =
            [("TW_DEPTH_SAMPLES".to_owned(), samples.to_string())].into();
        // The water mask: the water mesh again over its own depth.
        let mask_fs = stage(device, source!("WaterMaterial__depthFull"), "fs_mask", Stage::Fragment, water_groups, (1, 1, 1))?;
        let mask = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Tidewater water mask"),
            layout: Some(water_layout),
            vertex: wgpu::VertexState {
                module: water_vs,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &water_buffers(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &mask_fs,
                entry_point: Some("fs_mask"),
                compilation_options: Default::default(),
                targets: &[Some(MASK_FORMAT.into())],
            }),
            primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState { count: samples, ..Default::default() },
            multiview_mask: None,
            cache: crate::pipeline_cache::get().as_ref(),
        });
        let fullscreen = |label: &'static str, layout: &wgpu::BindGroupLayout, vs: &wgpu::ShaderModule,
                          fs: &wgpu::ShaderModule, entry: &'static str, target: wgpu::TextureFormat| {
            let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(label),
                bind_group_layouts: &[Some(group0), Some(layout)],
                immediate_size: 0,
            });
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: vs,
                    entry_point: Some("vs"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                fragment: Some(wgpu::FragmentState {
                    module: fs,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets: &[Some(target.into())],
                }),
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                multiview_mask: None,
                cache: crate::pipeline_cache::get().as_ref(),
            })
        };
        let visibility = wgpu::ShaderStages::VERTEX_FRAGMENT;

        let table = medium_table(samples);
        let ids: Vec<u32> = table.iter().map(|entry| entry.0).collect();
        let groups: &[&[u32]] = &[&GROUP0, &ids];
        let source = source!("Underwater__medium");
        let vs = stage_with(device, source, "vs", Stage::Vertex, &defines, groups, (1, 1, 1))?;
        let fs = stage_with(device, source, "fs", Stage::Fragment, &defines, groups, (1, 1, 1))?;
        let medium_layout = group1_layout(device, "Tidewater lens medium", &table, visibility);
        let medium = fullscreen("Tidewater lens medium", &medium_layout, &vs, &fs, "fs", MEDIUM_FORMAT);

        let table = [(10, Texture)];
        let groups: &[&[u32]] = &[&GROUP0, &[10]];
        let source = source!("Post__tidewater_copy");
        let vs = stage_with(device, source, "vs", Stage::Vertex, &defines, groups, (1, 1, 1))?;
        let fs = stage_with(device, source, "fs", Stage::Fragment, &defines, groups, (1, 1, 1))?;
        let copy_layout = group1_layout(device, "Tidewater waterline scene copy", &table, visibility);
        let copy = fullscreen("Tidewater waterline scene copy", &copy_layout, &vs, &fs, "fs", format);
        if let Some(error) = futures_lite::future::block_on(scope.pop()) {
            return Err(format!("{error}"));
        }
        Ok(Self { mask, medium, medium_layout, copy, copy_layout })
    }
}

/// Size-keyed targets of the lens passes (PostFX.js setSize).
struct UnderwaterTargets {
    key: (u32, u32, u32, wgpu::TextureFormat),
    mask_ms: Option<wgpu::TextureView>,
    mask: wgpu::TextureView,
    medium: wgpu::TextureView,
    copy: wgpu::TextureView,
}

impl UnderwaterTargets {
    fn new(device: &wgpu::Device, key: (u32, u32, u32, wgpu::TextureFormat)) -> Self {
        let target = |label, format, samples| device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d { width: key.0, height: key.1, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: samples,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | if samples > 1 { wgpu::TextureUsages::empty() } else { wgpu::TextureUsages::TEXTURE_BINDING },
            view_formats: &[],
        }).create_view(&Default::default());
        Self {
            key,
            mask_ms: (key.2 > 1).then(|| target("Tidewater water mask (MSAA)", MASK_FORMAT, key.2)),
            mask: target("Tidewater water mask", MASK_FORMAT, 1),
            medium: target("Tidewater lens medium", MEDIUM_FORMAT, 1),
            copy: target("Tidewater waterline scene copy", key.3, 1),
        }
    }
}

/// The camera pool's lens for this frame, from `prepare_tidewater`.
struct PostView {
    slot: usize,
    plane: f32,
    params: UnderwaterParams,
    /// Camera above the local surface (m) from the last query readback.
    cam_h: Option<f32>,
    /// The host's flat-plane / eye-wave classification, before any readback.
    submerged: bool,
    /// The pool's frame, with the query's camera state: for the air haze.
    frame: Frame,
}

/// Last frame's view projection, eye and jitter.
type PreviousView = ([[f32; 4]; 4], [f32; 3], [f32; 2]);

/// Above the surface by more than this (m) the lens is all air: the passes
/// are skipped. Within it of the surface the water mask is drawn (the shader's
/// own reach is 1.5 m; the rest covers the readback's few frames of age).
const POST_REACH_M: f32 = 2.5;

enum Staging {
    Idle,
    /// Copy recorded; mapped once that submission is in flight.
    Copied(water_query::ReadbackTicket, [f32; 2], f32),
    Mapping(
        water_query::ReadbackTicket,
        [f32; 2],
        f32,
        std::sync::mpsc::Receiver<Result<(), wgpu::BufferAsyncError>>,
    ),
}

// ---------------------------------------------------------------- resources

const FFT_TEXELS: u64 = 256 * 256 * 4;
const FFT_MIPS: u32 = 9;
const FOAM_SIZE: u32 = 1024;
const FOAM_MIPS: u32 = 11;
const SEA_DETAIL_SIZE: u32 = 256;

struct MipTexture {
    sampled: wgpu::TextureView,
    mips: Vec<wgpu::TextureView>,
}

fn mip_texture(device: &wgpu::Device, label: &str, size: u32, layers: u32, mips: u32, render: bool) -> MipTexture {
    let mut usage = wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::STORAGE_BINDING;
    if render {
        usage |= wgpu::TextureUsages::RENDER_ATTACHMENT;
    }
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d { width: size, height: size, depth_or_array_layers: layers },
        mip_level_count: mips,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba16Float,
        usage,
        view_formats: &[],
    });
    let dimension = if layers > 1 { wgpu::TextureViewDimension::D2Array } else { wgpu::TextureViewDimension::D2 };
    let sampled = texture.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(dimension),
        ..Default::default()
    });
    let mips = (0..mips).map(|level| texture.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(dimension),
        base_mip_level: level,
        mip_level_count: Some(1),
        ..Default::default()
    })).collect();
    MipTexture { sampled, mips }
}

/// One group per mip of the foam pattern after the first, each reading the one before it.
fn foam_mip_groups(device: &wgpu::Device, layout: &wgpu::BindGroupLayout, foam: &MipTexture, clamp: &wgpu::Sampler) -> Vec<wgpu::BindGroup> {
    (1..FOAM_MIPS as usize).map(|level| group(device, "Tidewater foam mip", layout, &[
        wgpu::BindingResource::TextureView(&foam.mips[level - 1]), wgpu::BindingResource::Sampler(clamp),
    ])).collect()
}

fn draw_foam_mips(encoder: &mut wgpu::CommandEncoder, pipeline: &wgpu::RenderPipeline, foam: &MipTexture, groups: &[wgpu::BindGroup]) {
    for (level, bind) in groups.iter().enumerate() {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Tidewater foam mip"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &foam.mips[level + 1],
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
            })],
            ..Default::default()
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, bind, &[]);
        pass.draw(0..3, 0..1);
    }
}

/// The sea's foam pattern for other water, and the commands that fill it, to be submitted once before it is drawn with.
pub(super) fn foam_pattern(device: &wgpu::Device) -> Result<(wgpu::TextureView, wgpu::CommandBuffer), String> {
    let layout = group0_layout(device);
    let kernel = kernel(device, &layout, "Tidewater foam pattern", source!("FoamTexture__Foam_Pattern"), FOAM, (8, 8, 1))?;
    let mip = mip_pipeline(device, "Tidewater foam mip", wgpu::TextureFormat::Rgba16Float)?;
    let foam = mip_texture(device, "River foam pattern", FOAM_SIZE, 1, FOAM_MIPS, true);
    let samplers = samplers(device);
    let frame = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("River foam frame"),
        contents: bytemuck::bytes_of(&Frame::defaults()),
        usage: wgpu::BufferUsages::UNIFORM,
    });
    let frame = group0(device, &layout, &frame, &samplers, &shorebreak::Field::new(device, 1), 0);
    let target = group(device, "Tidewater foam pattern", &kernel.layout, &[wgpu::BindingResource::TextureView(&foam.mips[0])]);
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("River foam pattern") });
    {
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("River foam pattern"), timestamp_writes: None });
        pass.set_pipeline(&kernel.pipeline);
        pass.set_bind_group(0, &frame, &[]);
        pass.set_bind_group(1, &target, &[]);
        pass.dispatch_workgroups(FOAM_SIZE / 8, FOAM_SIZE / 8, 1);
    }
    draw_foam_mips(&mut encoder, &mip, &foam, &foam_mip_groups(device, &mip.get_bind_group_layout(0), &foam, &samplers[1]));
    Ok((foam.sampled, encoder.finish()))
}

/// SeaDetail.js makeNoiseTexture: tileable smooth fbm, four channels with
/// their own seeds and base frequencies, normalised to [0, 1], half floats.
fn sea_detail_noise(size: u32) -> Vec<u16> {
    fn mulberry32(seed: u32) -> impl FnMut() -> f64 {
        let mut a = seed;
        move || {
            a = a.wrapping_add(0x6D2B_79F5);
            let mut t = a;
            t = (t ^ (t >> 15)).wrapping_mul(t | 1);
            t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
            f64::from(t ^ (t >> 14)) / 4_294_967_296.0
        }
    }
    const CHANNELS: [(u32, u32, u32); 4] = [(11, 4, 4), (23, 5, 4), (37, 4, 3), (53, 6, 3)];
    let n_texels = (size * size) as usize;
    let mut data = vec![0u16; n_texels * 4];
    for (c, &(seed, freq, octaves)) in CHANNELS.iter().enumerate() {
        let mut rand = mulberry32(seed);
        let tables: Vec<(i64, Vec<f64>)> = (0..octaves).map(|o| {
            let n = (freq << o) as i64;
            let mut g = vec![0.0; (n * n * 2) as usize];
            for i in 0..(n * n) as usize {
                // Float32Array storage, as upstream.
                let a = rand() * std::f64::consts::PI * 2.0;
                g[i * 2] = f64::from(a.cos() as f32);
                g[i * 2 + 1] = f64::from(a.sin() as f32);
            }
            (n, g)
        }).collect();
        let mut values = vec![0.0f32; n_texels];
        let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
        for y in 0..size {
            for x in 0..size {
                let (mut v, mut amp, mut norm) = (0.0, 1.0, 0.0);
                for (n, g) in &tables {
                    let n = *n;
                    let fx = f64::from(x) / f64::from(size) * n as f64;
                    let fy = f64::from(y) / f64::from(size) * n as f64;
                    let (xi, yi) = (fx.floor() as i64, fy.floor() as i64);
                    let (xf, yf) = (fx - xi as f64, fy - yi as f64);
                    let grad = |ix: i64, iy: i64, dx: f64, dy: f64| {
                        let k = (iy.rem_euclid(n) * n + ix.rem_euclid(n)) as usize;
                        g[k * 2] * dx + g[k * 2 + 1] * dy
                    };
                    let u = xf * xf * xf * (xf * (xf * 6.0 - 15.0) + 10.0);
                    let w = yf * yf * yf * (yf * (yf * 6.0 - 15.0) + 10.0);
                    let a0 = grad(xi, yi, xf, yf);
                    let a1 = grad(xi + 1, yi, xf - 1.0, yf);
                    let b0 = grad(xi, yi + 1, xf, yf - 1.0);
                    let b1 = grad(xi + 1, yi + 1, xf - 1.0, yf - 1.0);
                    let bottom = a0 + (a1 - a0) * u;
                    let nv = bottom + ((b0 + (b1 - b0) * u) - bottom) * w;
                    v += nv * amp;
                    norm += amp;
                    amp *= 0.5;
                }
                v /= norm;
                // Float32Array storage, as upstream.
                let v = v as f32;
                values[(y * size + x) as usize] = v;
                lo = lo.min(f64::from(v));
                hi = hi.max(f64::from(v));
            }
        }
        for (i, v) in values.iter().enumerate() {
            let t = ((f64::from(*v) - lo) / (hi - lo)) as f32;
            data[i * 4 + c] = crate::materials::f32_to_f16_bits(t);
        }
    }
    data
}

struct Resources {
    no_shore: shorebreak::Field,
    lighting: Option<LightingResources>,
    ocean: wgpu::Buffer,
    /// `spectrum::Sailing::buffers` go here after the spectrum is built.
    h0: wgpu::Buffer,
    wave: wgpu::Buffer,
    sea_detail: wgpu::Buffer,
    query_inputs: wgpu::Buffer,
    sim_frame: wgpu::Buffer,
    sim_group0: wgpu::BindGroup,
    /// The FFT's own frames, one per update in flight (spread: an update's columns
    /// run in a later submission than the next update's upload): dt is the time
    /// between published fields (foam decay).
    fft_frames: [wgpu::Buffer; 2],
    fft_groups: [wgpu::BindGroup; 2],
    samplers: Vec<wgpu::Sampler>,
    displacement: MipTexture,
    derivatives: MipTexture,
    foam: MipTexture,
    sea_noise: wgpu::TextureView,
    wind_foam: wgpu::TextureView,
    surface: wgpu::Buffer,
    cdlod: wgpu::Buffer,
    query_results: wgpu::Buffer,
    init_group: wgpu::BindGroup,
    conjugate_group: wgpu::BindGroup,
    copy_group: wgpu::BindGroup,
    rows_group: wgpu::BindGroup,
    columns_group: wgpu::BindGroup,
    mips_a_groups: [wgpu::BindGroup; 2],
    mips_b_groups: [wgpu::BindGroup; 2],
    foam_group: wgpu::BindGroup,
    query_group: wgpu::BindGroup,
    foam_mip_groups: Vec<wgpu::BindGroup>,
    draw: wgpu::Buffer,
    draw_group: wgpu::BindGroup,
    positions: wgpu::Buffer,
    indices: wgpu::Buffer,
    index_count: u32,
}

fn group(
    device: &wgpu::Device,
    label: &str,
    layout: &wgpu::BindGroupLayout,
    resources: &[wgpu::BindingResource<'_>],
) -> wgpu::BindGroup {
    let entries: Vec<_> = resources.iter().enumerate()
        .map(|(slot, resource)| wgpu::BindGroupEntry { binding: slot as u32, resource: resource.clone() })
        .collect();
    device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some(label), layout, entries: &entries })
}

fn group0(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    frame: &wgpu::Buffer,
    samplers: &[wgpu::Sampler],
    shore: &shorebreak::Field,
    parity: usize,
) -> wgpu::BindGroup {
    let mut resources = vec![frame.as_entire_binding()];
    resources.extend(samplers.iter().map(wgpu::BindingResource::Sampler));
    resources.push(wgpu::BindingResource::TextureView(&shore.view));
    resources.push(shore.params.as_entire_binding());
    resources.push(wgpu::BindingResource::TextureView(&shore.lace[parity]));
    resources.push(wgpu::BindingResource::TextureView(&shore.foam[parity]));
    resources.push(wgpu::BindingResource::TextureView(&shore.surface));
    resources.push(shore.cells.as_entire_binding());
    resources.push(shore.slices.as_entire_binding());
    resources.push(wgpu::BindingResource::TextureView(&shore.wet[parity]));
    resources.push(shore.sky.as_entire_binding());
    group(device, "Tidewater frame", layout, &resources)
}

impl Resources {
    fn new(device: &wgpu::Device, queue: &wgpu::Queue, p: &Pipelines, cdlod: &cdlod::Cdlod) -> Self {
        use wgpu::BufferUsages as U;
        let buffer = |label: &'static str, size: u64, usage: U| device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label), size, usage, mapped_at_creation: false,
        });
        let storage = U::STORAGE | U::COPY_DST | U::COPY_SRC;
        let uniform = U::UNIFORM | U::COPY_DST;
        let ocean = buffer("Tidewater ocean params", spectrum::OCEAN_PARAMS_BYTES as u64, uniform);
        let h0 = buffer("Tidewater h0", FFT_TEXELS * 16, storage);
        let wave = buffer("Tidewater wave data", FFT_TEXELS * 16, storage);
        let tmp = buffer("Tidewater FFT tmp", FFT_TEXELS * 32, storage);
        let fft_foam = buffer("Tidewater FFT foam", FFT_TEXELS * 4, storage);
        let mip_src = buffer("Tidewater mip source", FFT_TEXELS * 32, storage);
        let mip_mid = buffer("Tidewater mip mid", 8192, storage);
        let query_inputs = buffer("Tidewater query inputs", water_query::QUERY_BYTES as u64, storage);
        let query_results = buffer("Tidewater query results", (water_query::QUERY_BYTES + water_query::SKY_LIGHT_BYTES) as u64, storage);
        let sim_frame = buffer("Tidewater simulation frame", std::mem::size_of::<Frame>() as u64, uniform);
        let fft_frames = [0, 1].map(|_| buffer("Tidewater FFT frame", std::mem::size_of::<Frame>() as u64, uniform));
        let init = |label: &'static str, contents: &[u8]| device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some(label), contents, usage: uniform,
        });
        // Zeroed; `simulate` writes it before anything is drawn.
        let sea_detail = buffer("Tidewater sea detail params", SEA_DETAIL_BYTES + FOAM_DRIFT_BYTES, uniform);
        let surface = init("Tidewater water surface params", bytemuck::cast_slice(&WATER_SURFACE));
        let cdlod_params = init("Tidewater CDLOD params", cdlod.morph_bytes());
        let draw = init("Tidewater draw", bytemuck::cast_slice(&draw_record()));
        let samplers = samplers(device);
        let no_shore = shorebreak::Field::new(device, 1);
        let sim_group0 = group0(device, &p.group0, &sim_frame, &samplers, &no_shore, 0);
        let fft_groups = [0, 1].map(|i| group0(device, &p.group0, &fft_frames[i], &samplers, &no_shore, 0));

        let displacement = mip_texture(device, "Tidewater displacement", 256, 4, FFT_MIPS, false);
        let derivatives = mip_texture(device, "Tidewater derivatives", 256, 4, FFT_MIPS, false);
        let foam = mip_texture(device, "Tidewater foam pattern", FOAM_SIZE, 1, FOAM_MIPS, true);
        let noise = device.create_texture_with_data(queue, &wgpu::TextureDescriptor {
            label: Some("Tidewater sea detail noise"),
            size: wgpu::Extent3d { width: SEA_DETAIL_SIZE, height: SEA_DETAIL_SIZE, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba16Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        }, wgpu::util::TextureDataOrder::LayerMajor, bytemuck::cast_slice(&sea_detail_noise(SEA_DETAIL_SIZE)));
        let sea_noise = noise.create_view(&Default::default());
        let lighting = p.lighting.as_ref().map(|p| LightingResources::new(
            device, p, &displacement, &derivatives, &ocean, &sea_noise, &sea_detail,
        ));

        use wgpu::BindingResource::TextureView as V;
        fn b(buffer: &wgpu::Buffer) -> wgpu::BindingResource<'_> { buffer.as_entire_binding() }
        let init_group = group(device, "Tidewater init", &p.init.layout, &[b(&ocean), b(&h0), b(&wave)]);
        let conjugate_group = group(device, "Tidewater conjugate", &p.conjugate.layout, &[b(&h0), b(&tmp)]);
        let copy_group = group(device, "Tidewater copy h0", &p.copy_h0.layout, &[b(&h0), b(&tmp), b(&fft_foam)]);
        let rows_group = group(device, "Tidewater rows", &p.rows.layout, &[b(&ocean), b(&h0), b(&wave), b(&tmp)]);
        let columns_group = group(device, "Tidewater columns", &p.columns.layout, &[
            b(&ocean), b(&tmp), b(&fft_foam), b(&mip_src), V(&displacement.mips[0]), V(&derivatives.mips[0]),
        ]);
        let mips_a_groups = [&displacement, &derivatives].map(|target| group(device, "Tidewater mips A", &p.mips_a[0].layout, &[
            b(&mip_src), b(&mip_mid), V(&target.mips[1]), V(&target.mips[2]), V(&target.mips[3]), V(&target.mips[4]), V(&target.mips[5]),
        ]));
        let mips_b_groups = [&displacement, &derivatives].map(|target| group(device, "Tidewater mips B", &p.mips_b[0].layout, &[
            b(&mip_mid), V(&target.mips[6]), V(&target.mips[7]), V(&target.mips[8]),
        ]));
        let foam_group = group(device, "Tidewater foam pattern", &p.foam.layout, &[V(&foam.mips[0])]);
        let query_group = group(device, "Tidewater water queries", &p.query.layout, &[
            V(&displacement.sampled), V(&derivatives.sampled), b(&ocean), b(&surface), b(&query_inputs), b(&query_results),
        ]);
        let foam_mip_groups = foam_mip_groups(device, &p.foam_mip_layout, &foam, &samplers[1]);
        let draw_group = group(device, "Tidewater draw", &p.draw_layout, &[b(&draw), V(&no_shore.view)]);
        let (positions, indices) = grid_buffers(device, cdlod);
        Self {
            no_shore, lighting, ocean, h0, wave, sea_detail, query_inputs, sim_frame, sim_group0, fft_frames, fft_groups, samplers, displacement, derivatives, foam,
            sea_noise, wind_foam: blue_water_gpu::foam_texture::FoamMap::upload(device, queue, &p.wind_foam).view,
            surface, cdlod: cdlod_params, query_results, init_group, conjugate_group,
            copy_group, rows_group, columns_group, mips_a_groups, mips_b_groups, foam_group, query_group,
            foam_mip_groups, draw, draw_group, positions, indices, index_count: cdlod.indices.len() as u32,
        }
    }
}

/// The node grid's vertex and index buffers (`Cdlod::set_lod` changes its cells).
fn grid_buffers(device: &wgpu::Device, cdlod: &cdlod::Cdlod) -> (wgpu::Buffer, wgpu::Buffer) {
    let buffer = |label, contents, usage| device.create_buffer_init(
        &wgpu::util::BufferInitDescriptor { label: Some(label), contents, usage });
    (buffer("Tidewater CDLOD grid", bytemuck::cast_slice(&cdlod.vertices), wgpu::BufferUsages::VERTEX),
        buffer("Tidewater CDLOD indices", bytemuck::cast_slice(&cdlod.indices), wgpu::BufferUsages::INDEX))
}

// --------------------------------------------------------------- the ocean

/// Node distance (m) up to which a node can show the Fluid Ninja wake: the corner of its 50 m
/// window (35.4) and 12 m for the waves' sideways displacement, as `Shore::surf_rect`. Must stay
/// under the exit pass's 50 m (`Slot::exit_split`).
const WAKE_NODE_REACH_M: f32 = 48.0;

/// Consecutive nodes of a pool that share the shading they need: (first, count,
/// WV_SHORE | WV_WAKE as their boxes reach the shore field or the wake window).
type NodeRange = (u32, u32, u16);

struct Slot {
    surf: bool,
    /// The pool's nodes by shading, in a second copy after the first
    /// `count`; one range over the first copy when nothing divides them.
    ranges: Vec<NodeRange>,
    /// The shore field divided `ranges`: only its nodes take the surf shading.
    surf_split: bool,
    /// The camera may see the surface from below (WV_BELOW).
    below: bool,
    /// Its scene reflections are looked up, half-resolution trace, planar capture or map image (no WV_MARCH).
    mirrored: bool,
    exit_nodes: u32,
    /// With `surf_split`: the shore-field nodes within the exit pass's 50 m (a
    /// prefix of the split copy's first range, which keeps the sorted order).
    exit_split: Option<u32>,
    frame: wgpu::Buffer,
    group0: wgpu::BindGroup,
    clip: wgpu::Buffer,
    material: Option<wgpu::BindGroup>,
    material_params: wgpu::Buffer,
    last_material: Option<(f32, f32, [f32; 3], [u32; 4])>,
    nodes: wgpu::Buffer,
    count: u32,
    ready: bool,
    horizon: bool,
    /// Fragments are discarded outside the water (WV_CLIP).
    clipped: bool,
    /// Nodes of `ranges` lie under a vehicle's foam.
    vehicle_foam: bool,
    previous: Option<PreviousView>,
}

/// Fluid Ninja wake bindings: velocity, pressure, flow map, host foam, window uniform.
type NinjaViews = ([wgpu::TextureView; 4], wgpu::Buffer);

pub(super) struct TidewaterRenderer {
    shore: shorebreak::Shore,
    pub(super) scene: SceneCopy,
    pipelines: Pipelines,
    res: Resources,
    fft: spectrum::OceanFft,
    /// The map sea drawn (`set_sailing_sea`), and its waves until the FFT has them.
    sailing: Option<std::sync::Arc<jka_movement::SailingSea>>,
    sailing_upload: Option<[wgpu::Buffer; 2]>,
    last_controls: Option<ResolvedTidewaterSettings>,
    wind_dir: [f32; 2],
    wind_speed: f32,
    /// `wind_foam` as the settings ask.
    wind_foam: [f32; 3],
    spray: wind_spray::WindSpray,
    vehicle: vehicle_wake::VehicleWake,
    cdlod: cdlod::Cdlod,
    query: water_query::WaterQuery,
    sea_offset: [f32; 2],
    /// Metres the wind has carried the foam.
    foam_drift: [f64; 2],
    /// Where the FFT stores the foam, per cascade: as last uploaded, and in the drawn field.
    foam_stored: [[[f64; 2]; spectrum::CASCADES]; 2],
    time: f32,
    foam_baked: bool,
    /// Sky atlas the material groups were built against.
    environment_view: Option<wgpu::TextureView>,
    /// Sky block matching `environment_view` (WP14 haze sky radiance).
    environment_uniforms: Option<wgpu::Buffer>,
    /// WaterSkyLight's inputs, for `environment_view`.
    sky_light: Option<wgpu::BindGroup>,
    /// The Ponlai sea's haze volumes bound in the materials (the stand-in when there are none),
    /// the stand-in, and the composite's parameters.
    sea_haze_view: Option<wgpu::TextureView>,
    rain_atlas: Option<blue_water_gpu::lake_ripples::RippleAtlas>,
    /// The renderer's planar captures the pool materials bind.
    planar_view: Option<wgpu::TextureView>,
    sea_haze_dummy: wgpu::TextureView,
    sea_haze_params: wgpu::Buffer,
    /// The Ponlai grade bound in the materials (`OceanGpu::water_grade`).
    grade: blue_water_gpu::water_grade::WaterGrade,
    /// The cloud shadow the materials and the haze bind: all zero, no shade. No sky casts one.
    cloud: (wgpu::TextureView, wgpu::Buffer),
    /// Bound while a pool has no cubemap.
    no_cubemap: wgpu::TextureView,
    /// The shared wake window (cg_waterwake), its inputs, and the views and pool bound
    /// in the materials (`cloud`'s elsewhere).
    ninja: super::ninja_lake::NinjaLake,
    ninja_assets: Option<super::lakes::NinjaLakeAssets>,
    ninja_assets_failed: bool,
    ninja_bound: Option<(usize, NinjaViews)>,
    ninja_off: wgpu::Buffer,
    slots: [Option<Slot>; OCEAN_MAX_SURFACES],
    /// Readback.js ring: MAP_READ copies of the query results.
    staging: Vec<(wgpu::Buffer, Staging)>,
    /// Camera query height (m, sea level 0), where (render x, z) and when
    /// (`OceanGpu::elapsed`) it was issued.
    eye_sample: Option<(f32, [f32; 2], f32)>,
    underwater_params: wgpu::Buffer,
    targets: Option<UnderwaterTargets>,
    effects: post_effects::PostResources,
    post: Option<PostView>,
    /// The caustic / light-map producers run (r_tidewaterAB 1 turns them and the
    /// WP11/WP12 receivers off).
    lighting_wanted: bool,
    /// Lean water variants by WaterVariant bits (WV_ALL is `pipelines.water`);
    /// only the ones drawn with are built, dropped with the renderer (format / samples change).
    water_variants: Vec<Option<wgpu::RenderPipeline>>,
    water_variant_failed: Vec<bool>,
    /// Since when (`OceanGpu::elapsed`) a wanted variant has been missing, and whether that was logged.
    water_variant_missing: Option<(f32, bool)>,
    /// WV_PONLAI | WV_SSR | WV_FROZEN | WV_SLICKS | WV_WINDFOAM | WV_GLOW as the settings ask this frame, WV_ROOM as the map does.
    water_globals: u16,
    /// `RoomLights::revision` of the bound materials.
    room_revision: u64,
    /// FFT pacing (r_tidewaterFftRate): real seconds since the last update began,
    fft_pending: f32,
    /// how far the last field's time is ahead of real time (its expected publish delay),
    fft_lead: f32,
    /// and an update whose columns and mips are still due: its dispatches and `fft_frames` slot.
    fft_phase: Option<([spectrum::Dispatch; 6], usize)>,
    fft_primed: bool,
    /// The `fft_frames` slot of the latest update.
    fft_parity: usize,
    /// Wave fields published so far, and whether this frame published one.
    fft_published: (u64, bool),
}

impl TidewaterRenderer {
    /// The jaPRO map sea to draw, or None for Tidewater's own.
    fn set_sailing_sea(&mut self, device: &wgpu::Device, sea: Option<&std::sync::Arc<jka_movement::SailingSea>>) {
        let same = match (&self.sailing, sea) {
            (Some(a), Some(b)) => std::sync::Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        if same { return; }
        self.sailing = sea.cloned();
        let sailing = sea.map(|sea| spectrum::Sailing::new(sea));
        self.sailing_upload = None;
        if let (Some(sea), Some(sailing)) = (sea, &sailing) {
            self.sailing_upload = Some(sailing.buffers(&sea.waves).map(|data| device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Tidewater sailing waves"), contents: bytemuck::cast_slice(&data), usage: wgpu::BufferUsages::COPY_SRC,
            })));
        }
        self.fft.set_sailing(sailing);
    }

    fn new(device: &wgpu::Device, queue: &wgpu::Queue, pipelines: Pipelines, key: (u32, u32, u32, wgpu::TextureFormat)) -> Self {
        let cdlod = cdlod::Cdlod::new(cdlod::CdlodConfig::ocean());
        let res = Resources::new(device, queue, &pipelines, &cdlod);
        let buffer = |label, size, usage| device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label), size, usage, mapped_at_creation: false,
        });
        let staging = (0..water_query::READBACK_RING).map(|_| (
            buffer("Tidewater query readback", water_query::QUERY_BYTES as u64,
                wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST),
            Staging::Idle,
        )).collect();
        let uniform = wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST;
        let sea_haze_dummy = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Tidewater sea haze stand-in"),
            size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
            mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D3,
            format: wgpu::TextureFormat::Rgba16Float, usage: wgpu::TextureUsages::TEXTURE_BINDING, view_formats: &[],
        }).create_view(&Default::default());
        let sea_haze_params = buffer("Tidewater sea haze params", (SEA_HAZE_PARAMS * 4) as u64, uniform);
        let wake_foam = pipelines.wake_foam.clone();
        Self {
            scene: SceneCopy::with_pipelines(device, key.0, key.1, pipelines.scene_copy.clone()),
            shore: Default::default(),
            staging,
            eye_sample: None,
            underwater_params: buffer("Tidewater underwater params", std::mem::size_of::<UnderwaterParams>() as u64, uniform),
            lighting_wanted: true,
            water_variants: (0..=WV_ALL).map(|_| None).collect(),
            water_variant_failed: vec![false; usize::from(WV_ALL) + 1],
            water_variant_missing: None,
            water_globals: WV_ALL & !(WV_SHORE | WV_CLIP | WV_FROZEN | WV_WAKE | WV_ROOM | WV_MARCH | WV_SAILING | WV_GLOW),
            room_revision: 0,
            fft_pending: 0.0,
            fft_lead: 0.0,
            fft_phase: None,
            fft_primed: false,
            fft_parity: 0,
            fft_published: (0, false),
            targets: None,
            effects: Default::default(),
            post: None,
            pipelines,
            res,
            fft: spectrum::OceanFft::new(spectrum::OceanOptions::default()),
            sailing: None,
            sailing_upload: None,
            last_controls: None,
            wind_dir: Frame::defaults().wind_dir,
            wind_speed: Frame::defaults().wind_speed,
            wind_foam: [0.0; 3],
            spray: Default::default(),
            vehicle: Default::default(),
            cdlod,
            query: water_query::WaterQuery::new(),
            sea_offset: [0.0; 2],
            foam_drift: [0.0; 2],
            foam_stored: [[[0.0; 2]; spectrum::CASCADES]; 2],
            time: 0.0,
            foam_baked: false,
            environment_view: None,
            environment_uniforms: None,
            sky_light: None,
            sea_haze_view: None,
            rain_atlas: None,
            planar_view: None,
            sea_haze_dummy,
            sea_haze_params,
            grade: blue_water_gpu::water_grade::WaterGrade::new(device),
            cloud: no_cloud_shadow(device),
            no_cubemap: blue_water_gpu::lakes::empty_cubemap(device),
            ninja: super::ninja_lake::NinjaLake::new(device, wake_foam),
            ninja_assets: None,
            ninja_assets_failed: false,
            ninja_bound: None,
            ninja_off: buffer("Tidewater no Fluid Ninja wake", std::mem::size_of::<blue_water_gpu::lakes::NinjaLakeWakeUniform>() as u64, uniform),
            slots: std::array::from_fn(|_| None),
        }
    }

    fn apply_controls(&mut self, queue: &wgpu::Queue, next: ResolvedTidewaterSettings) {
        let old = self.last_controls;
        if old == Some(next) { return; }
        // Only a change to the spectrum itself may requeue init (CopyH0
        // clears accumulated foam). Clarity, SSR, chop and whitecaps are live.
        if old.is_none_or(|p| p.wind != next.wind || p.wind_dir != next.wind_dir
            || p.swell_dir != next.swell_dir || p.fetch != next.fetch
            || p.local_scale != next.local_scale || p.swell_scale != next.swell_scale
            || p.short_fade != next.short_fade) {
            let (dir, speed) = self.fft.apply_spectrum_controls(
                f64::from(next.wind), f64::from(next.wind_dir), f64::from(next.fetch), next.swell_scale);
            self.wind_dir = dir;
            self.wind_speed = speed;
            self.fft.local.scale = next.local_scale;
            self.fft.swell.scale = next.swell_scale;
            self.fft.swell.wind_direction = f64::from(next.swell_dir);
            self.fft.local.short_waves_fade = next.short_fade[0];
            self.fft.swell.short_waves_fade = next.short_fade[1];
            // apply_spectrum_controls writes swell.scale and queues the init;
            // pack again after the shared height and heading have been applied.
            self.fft.update_spectrum_uniforms();
        }
        if old.is_none_or(|p| p.wind != next.wind || p.whitecaps != next.whitecaps) {
            self.fft.apply_whitecaps(f64::from(next.wind), f64::from(next.whitecaps));
        }
        self.fft.params.choppiness = f64::from(next.chop);
        if old.is_none_or(|p| p.foam_gain != next.foam_gain) {
            let mut surface = WATER_SURFACE;
            surface[2] = next.foam_gain; // foamCoverage, before the pattern threshold
            queue.write_buffer(&self.res.surface, 0, bytemuck::cast_slice(&surface));
        }
        self.last_controls = Some(next);
    }

    /// AppUI.js:76-82. Shared simulation Frame; pool optics override RGB in prepare_tidewater.
    fn frame_with_controls(&self) -> Frame {
        let mut f = Frame::defaults();
        f.wind_dir = self.wind_dir;
        f.wind_speed = self.wind_speed;
        if let Some(controls) = self.last_controls {
            (f.water_absorption, f.water_scattering) = optical_coefficients(
                controls.clarity, controls.water_color, controls.scattering_color);
        }
        f
    }

    /// App._frame order 2-10: spectrum (when requeued), FFT, mips, sea-detail
    /// drift; the foam pattern is baked once.
    /// The FFT runs at r_tidewaterFftRate. Spread: an update begins every
    /// period with the init (when due) and the row transforms, and its columns
    /// and mips, which write the sampled textures, are due half a period later
    /// (`FrameScheduler`), so each frame carries part of the work. The field
    /// is computed for its expected publish time, and foam decays over the
    /// time between fields (its own frame dt).
    /// `clock`: the server's seconds, which a sailing map's waves follow.
    fn simulate(&mut self, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder, dt: f32, controls: ResolvedTidewaterSettings,
        tw: &TidewaterSettings, clock: f64, scheduler: &mut FrameScheduler) {
        self.apply_controls(queue, controls);
        self.wind_foam = wind_foam(tw, self.wind_speed, self.wind_dir);
        let rate = tw.fft_rate;
        let dt = dt.max(0.0);
        self.time += dt;
        let mut frame = self.frame_with_controls();
        frame.time = self.time;
        frame.dt = dt;
        queue.write_buffer(&self.res.sim_frame, 0, bytemuck::bytes_of(&frame));
        // SeaDetail.update: gusts drift downwind at 0.7 x wind speed.
        let speed = frame.wind_speed * 0.7 * dt;
        self.sea_offset[0] += frame.wind_dir[0] * speed;
        self.sea_offset[1] += frame.wind_dir[1] * speed;
        for axis in 0..2 {
            self.foam_drift[axis] += f64::from(frame.wind_dir[axis] * frame.wind_speed * FOAM_SPEED * dt);
        }
        queue.write_buffer(&self.res.sea_detail, 0, bytemuck::cast_slice(&sea_detail_params(self.sea_offset, tw.slicks, self.wind_foam)));

        let period = if rate > 0.0 { 1.0 / rate } else { 0.0 };
        // Each update is split over the frames of its period, for an even frame cost.
        let spread = period > 0.0;
        self.fft_pending += dt;
        let parts = |done: u32, elapsed: f32| Work::evenly(2, done, f64::from(elapsed), f64::from(period), f64::from(dt));
        let done = if self.fft_phase.is_some() { 1 } else { 2 };
        let finish = scheduler.parts_now(System::OceanFft, parts(done, self.fft_pending)) > 0;
        let finishing = if finish { self.fft_phase.take() } else { None };
        let begin = self.fft_phase.is_none() && (!self.fft_primed || self.fft_pending >= period);
        let started = if begin {
            // The first part always runs with its begin; with period 0 both do.
            scheduler.parts_now(System::OceanFft, parts(0, 0.0));
            let lead = if spread { 0.5 * period } else { 0.0 };
            let advance = (self.fft_pending + lead - self.fft_lead).max(0.0);
            self.fft_pending = 0.0;
            self.fft_lead = lead;
            self.fft_primed = true;
            self.fft_parity ^= 1;
            if let Some(sailing) = &mut self.fft.params.sailing {
                // The physics waves are a function of the server's time, not of this one's steps.
                self.fft.params.time = (clock + f64::from(lead)).rem_euclid(spectrum::SAILING_FOLD_SECONDS) - f64::from(advance);
                sailing.set_phase(clock);
            }
            self.foam_stored[0] = self.fft.set_foam_drift(self.foam_drift);
            let ocean = self.fft.update(f64::from(advance));
            // Init kernels read no time: one upload serves both (no range is
            // rewritten between dispatches of one submission).
            queue.write_buffer(&self.res.ocean, 0, &ocean.params);
            let mut fft_frame = frame;
            fft_frame.time = self.time + lead;
            fft_frame.dt = advance;
            queue.write_buffer(&self.res.fft_frames[self.fft_parity], 0, bytemuck::bytes_of(&fft_frame));
            Some(ocean)
        } else { None };

        if let Some(sailing) = &self.fft.params.sailing {
            queue.write_buffer(&self.res.ocean, spectrum::SAILING_PHASE_OFFSET, &(sailing.swell_phase(clock) as f32).to_le_bytes());
        }

        let published = finishing.is_some() || (started.is_some() && !spread);
        self.fft_published = (self.fft_published.0 + u64::from(published), published);
        // Columns read the parameters last uploaded, even those that finish an earlier update.
        if published { self.foam_stored[1] = self.foam_stored[0]; }
        queue.write_buffer(&self.res.sea_detail, SEA_DETAIL_BYTES, bytemuck::cast_slice(
            &foam_drift_params(self.foam_drift, &self.foam_stored[1])));
        let (p, r) = (&self.pipelines, &self.res);
        if finishing.is_some() || started.is_some() || !self.foam_baked {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("Tidewater ocean FFT"),
                timestamp_writes: None,
            });
            pass.set_bind_group(0, &r.fft_groups[self.fft_parity], &[]);
            if !self.foam_baked {
                pass.set_pipeline(&p.foam.pipeline);
                pass.set_bind_group(1, &r.foam_group, &[]);
                pass.dispatch_workgroups(FOAM_SIZE / 8, FOAM_SIZE / 8, 1);
            }
            let parity = self.fft_parity;
            let run = |pass: &mut wgpu::ComputePass<'_>, dispatch: &spectrum::Dispatch| {
                use spectrum::OceanKernel as K;
                let (kernel, group) = match dispatch.kernel {
                    K::InitSpectrum => (&p.init, &r.init_group),
                    K::Conjugate => (&p.conjugate, &r.conjugate_group),
                    K::CopyH0 => (&p.copy_h0, &r.copy_group),
                    K::FftRows => (&p.rows, &r.rows_group),
                    K::FftColumns => (&p.columns, &r.columns_group),
                    K::MipsADisplacement => (&p.mips_a[0], &r.mips_a_groups[0]),
                    K::MipsADerivatives => (&p.mips_a[1], &r.mips_a_groups[1]),
                    K::MipsBDisplacement => (&p.mips_b[0], &r.mips_b_groups[0]),
                    K::MipsBDerivatives => (&p.mips_b[1], &r.mips_b_groups[1]),
                };
                pass.set_pipeline(&kernel.pipeline);
                pass.set_bind_group(1, group, &[]);
                let g = dispatch.groups;
                pass.dispatch_workgroups(g[0], g[1], g[2]);
            };
            // The previous update's columns read the row output before new rows
            // overwrite it, with that update's frame.
            if let Some((dispatches, slot)) = &finishing {
                pass.set_bind_group(0, &r.fft_groups[*slot], &[]);
                for d in &dispatches[1..] { run(&mut pass, d); }
                pass.set_bind_group(0, &r.fft_groups[parity], &[]);
            }
            if let Some(ocean) = &started {
                for d in ocean.init.iter().flat_map(|(_, d)| d.iter()) { run(&mut pass, d); }
                if let Some([h0, wave]) = self.sailing_upload.as_ref().filter(|_| ocean.init.is_some()) {
                    // The init left the map sea's cascades empty.
                    drop(pass);
                    encoder.copy_buffer_to_buffer(h0, 0, &r.h0, 0, h0.size());
                    encoder.copy_buffer_to_buffer(wave, 0, &r.wave, 0, wave.size());
                    pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                        label: Some("Tidewater ocean FFT"), timestamp_writes: None,
                    });
                    pass.set_bind_group(0, &r.fft_groups[parity], &[]);
                }
                run(&mut pass, &ocean.dispatches[0]);
                if spread {
                    self.fft_phase = Some((ocean.dispatches, parity));
                } else {
                    for d in &ocean.dispatches[1..] { run(&mut pass, d); }
                }
            }
        }
        if !self.foam_baked {
            // FoamTexture: ten successive 3-vertex draws into mips 1..10.
            draw_foam_mips(encoder, &p.foam_mip, &r.foam, &r.foam_mip_groups);
            self.foam_baked = true;
        }
    }

    /// The pools' images changed: build their material groups anew.
    pub(super) fn rebind_pools(&mut self) {
        for slot in self.slots.iter_mut().flatten() { slot.material = None; }
    }

    fn material_group(&self, device: &wgpu::Device, environment: (&wgpu::TextureView, &wgpu::Buffer), clip: &wgpu::Buffer, material: &wgpu::Buffer, haze: &wgpu::TextureView, ninja: Option<&NinjaViews>, room: Option<&super::room_light::RoomLight>, map_environment: Option<&wgpu::TextureView>, cubemap: Option<&super::PoolCubemap>, vehicle: Option<(&wgpu::TextureView, &wgpu::TextureView, &wgpu::Buffer)>) -> wgpu::BindGroup {
        use wgpu::BindingResource::TextureView as V;
        let r = &self.res;
        let off = &self.cloud.0;
        let wake = |i: usize| V(ninja.map_or(off, |n| &n.0[i]));
        group(device, "Tidewater water", &self.pipelines.water_layout, &[
            V(environment.0), environment.1.as_entire_binding(),
            V(&r.displacement.sampled), V(&r.derivatives.sampled), r.ocean.as_entire_binding(), r.cdlod.as_entire_binding(),
            V(&r.sea_noise), r.sea_detail.as_entire_binding(), V(&r.foam.sampled), r.surface.as_entire_binding(),
            r.query_results.as_entire_binding(), material.as_entire_binding(),
            V(&self.scene.color), V(&self.scene.depth), clip.as_entire_binding(),
            V(haze), self.sea_haze_params.as_entire_binding(),
            V(&self.cloud.0), self.cloud.1.as_entire_binding(),
            wake(0), wake(1), wake(2), ninja.map_or(&self.ninja_off, |n| &n.1).as_entire_binding(), wake(3),
            self.grade.uniform.as_entire_binding(), V(&self.grade.lut),
            // Until the first wet frame the layer is disabled. Reuse a bound array view.
            V(self.rain_atlas.as_ref().map_or(&r.displacement.sampled, |atlas| &atlas.view)),
            V(self.scene.mirror.as_ref().map_or(off, |m| &m.seen)), V(self.scene.mirror.as_ref().map_or(off, |m| &m.distance)),
            V(room.map_or(off, |room| &room.view)),
            V(self.planar_view.as_ref().unwrap_or(&r.displacement.sampled)),
            V(map_environment.unwrap_or(off)),
            V(cubemap.map_or(&self.no_cubemap, |cubemap| &cubemap.view)),
            V(&r.wind_foam),
            V(vehicle.map_or(&r.displacement.sampled, |v| v.0)), V(vehicle.map_or(off, |v| v.1)),
            vehicle.map_or(&self.ninja_off, |v| v.2).as_entire_binding(), // zeroed: no foam
        ])
    }

    /// A pool was in view when the sea was last prepared.
    pub(super) fn in_view(&self) -> bool { self.slots.iter().flatten().any(|slot| slot.ready) }

    pub(super) fn triangles(&self, index: usize) -> Option<u64> {
        let slot = self.slots.get(index)?.as_ref().filter(|slot| slot.ready)?;
        Some(u64::from(self.res.index_count / 3) * u64::from(slot.count))
    }

    /// Water only. The renderer draws the ShoreBreak lip right after it in the
    /// same pass (`OceanGpu::draw_tidewater_shore`) so it can be timed alone.
    /// Each pool takes the leanest built variant for its features: the surf
    /// and wake shading only on the nodes within the shore field's and the wake
    /// window's reach (`Slot::ranges`), the footprint clip only on bounded pools.
    pub(super) fn draw<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, admitted: super::OceanSlotMask) -> (u32, u32, u64) {
        let r = &self.res;
        pass.set_bind_group(2, self.shore.exit_group().unwrap_or(&r.draw_group), &[]);
        pass.set_vertex_buffer(0, r.positions.slice(..));
        pass.set_index_buffer(r.indices.slice(..), wgpu::IndexFormat::Uint32);
        let mut current: Option<&wgpu::RenderPipeline> = None;
        let mut draws = 0;
        for (index, slot) in self.slots.iter().enumerate() {
            let Some(slot) = slot.as_ref()
                .filter(|s| s.ready && s.count > 0 && (admitted >> index & 1 != 0 || s.horizon)) else { continue };
            let Some(material) = slot.material.as_ref() else { continue };
            pass.set_bind_group(0, &slot.group0, &[]);
            pass.set_bind_group(1, material, &[]);
            for &(first, count, reach) in &slot.ranges {
                let pipeline = self.water_variant(self.range_variant(index, slot, reach));
                if !current.is_some_and(|c| std::ptr::eq(c, pipeline)) {
                    pass.set_pipeline(pipeline);
                    current = Some(pipeline);
                }
                let start = u64::from(first) * 16;
                pass.set_vertex_buffer(1, slot.nodes.slice(start..start + u64::from(count) * 16));
                pass.draw_indexed(0..r.index_count, 0, 0..count);
                draws += 1;
            }
        }
        (draws, 0, 0)
    }

    /// Variant bits of a pool's nodes, `reach` as in `NodeRange`.
    fn range_variant(&self, index: usize, slot: &Slot, reach: u16) -> u16 {
        self.water_globals | if slot.clipped { WV_CLIP } else { 0 } | if slot.below { WV_BELOW } else { 0 }
            | if self.water_globals & WV_SSR != 0 && !slot.mirrored { WV_MARCH } else { 0 }
            | if slot.surf && (!slot.surf_split || reach & WV_SHORE != 0) { WV_SHORE } else { 0 }
            | if slot.vehicle_foam || self.ninja_bound.as_ref().is_some_and(|(pool, _)| *pool == index) { reach & WV_WAKE } else { 0 }
    }

    /// The pipeline for `bits`. Until it is built: the same with the underside shading (the same
    /// picture), then without the wake (which then appears a moment later), then without the glow
    /// (at dusk the day's shader is still there), then every feature.
    /// A variant that failed or is long overdue goes straight to every feature: the wake must not
    /// stay away for the session.
    fn water_variant(&self, bits: u16) -> &wgpu::RenderPipeline {
        if bits == WV_ALL { return &self.pipelines.water; }
        let overdue = self.water_variant_failed[usize::from(bits)]
            || self.water_variant_missing.is_some_and(|(_, logged)| logged);
        let without_wake = [bits & !WV_WAKE, bits & !WV_WAKE | WV_BELOW];
        let without_glow = [bits & !WV_GLOW, bits & !WV_GLOW | WV_BELOW];
        [bits, bits | WV_BELOW, bits | WV_SEABED, bits | WV_BELOW | WV_SEABED].into_iter().chain(without_wake.into_iter().filter(|_| bits & WV_WAKE == 0 || !overdue))
            .chain(without_glow)
            .find_map(|b| self.water_variants[usize::from(b)].as_ref())
            .unwrap_or(&self.pipelines.water)
    }

    pub(super) fn draw_wireframe<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, admitted: super::OceanSlotMask) {
        if let Some(pipeline) = self.pipelines.wireframe.as_ref() {
            self.draw_with(pass, pipeline, admitted);
        }
    }

    fn draw_with<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, pipeline: &'a wgpu::RenderPipeline, admitted: super::OceanSlotMask) -> (u32, u32, u64) {
        let r = &self.res;
        pass.set_pipeline(pipeline);
        pass.set_bind_group(2, self.shore.exit_group().unwrap_or(&r.draw_group), &[]);
        pass.set_vertex_buffer(0, r.positions.slice(..));
        pass.set_index_buffer(r.indices.slice(..), wgpu::IndexFormat::Uint32);
        let mut draws = 0;
        for (index, slot) in self.slots.iter().enumerate() {
            let Some(slot) = slot.as_ref()
                .filter(|s| s.ready && s.count > 0 && (admitted >> index & 1 != 0 || s.horizon)) else { continue };
            let Some(material) = slot.material.as_ref() else { continue };
            pass.set_bind_group(0, &slot.group0, &[]);
            pass.set_bind_group(1, material, &[]);
            pass.set_vertex_buffer(1, slot.nodes.slice(..));
            pass.draw_indexed(0..r.index_count, 0, 0..slot.count);
            draws += 1;
        }
        (draws, 0, 0)
    }
}

impl TidewaterRenderer {
    /// Readback.js: map the copies of earlier submissions, take what finished.
    /// No CPU wait anywhere.
    fn collect_readbacks(&mut self) {
        let now = f64::from(self.time);
        for (buffer, state) in &mut self.staging {
            *state = match std::mem::replace(state, Staging::Idle) {
                Staging::Idle => Staging::Idle,
                Staging::Copied(ticket, eye_xz, issued) => {
                    let (send, receive) = std::sync::mpsc::channel();
                    buffer.slice(..).map_async(wgpu::MapMode::Read, move |result| {
                        let _ = send.send(result);
                    });
                    Staging::Mapping(ticket, eye_xz, issued, receive)
                }
                Staging::Mapping(ticket, eye_xz, issued, receive) => match receive.try_recv() {
                    Ok(Ok(())) => {
                        let bytes = buffer.slice(..).get_mapped_range().map(|view| view.to_vec());
                        buffer.unmap();
                        let accepted = match bytes {
                            Ok(bytes) => self.query.complete_readback(ticket, &bytes, now) == water_query::ReadbackOutcome::Accepted,
                            Err(_) => {
                                self.query.fail_readback(ticket);
                                self.query.reset_pending();
                                false
                            }
                        };
                        if accepted {
                            self.eye_sample = self.query.get(0)
                                .filter(|result| result.height.is_finite())
                                .map(|result| (result.height, eye_xz, issued));
                        }
                        Staging::Idle
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => Staging::Mapping(ticket, eye_xz, issued, receive),
                    Ok(Err(_)) | Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        // DinurdoJK recovery: upstream never reissues after a failed map.
                        self.query.fail_readback(ticket);
                        self.query.reset_pending();
                        Staging::Idle
                    }
                },
            };
        }
    }
}

impl OceanGpu {
    pub(super) fn tidewater_ready(&self, config: (u32, wgpu::TextureFormat)) -> bool {
        self.tidewater.as_ref().is_some_and(|r| (r.pipelines.samples, r.pipelines.format) == config)
    }

    /// Tidewater is selected but its pipelines could not be built.
    pub fn tidewater_unavailable(&self) -> bool {
        self.settings.backend == 4 && self.tidewater.is_none() && self.tidewater_failed.is_some()
    }

    /// Compile Tidewater on a pipeline worker. Until it is live the host keeps
    /// the authored water; a failed compile leaves the authored water.
    pub(super) fn ensure_tidewater(
        &mut self,
        jobs: &mut crate::pipeline_jobs::PipelineJobManager,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        target: (u32, u32, u32, wgpu::TextureFormat),
    ) -> bool {
        use crate::pipeline_jobs::{hash_config, PipelineJobKey};
        let config = (target.2, target.3);
        if let Some(r) = &self.tidewater {
            if (r.pipelines.samples, r.pipelines.format) == config {
                return true;
            }
            self.tidewater = None;
        }
        if self.tidewater_failed == Some(config) {
            return false;
        }
        let key = PipelineJobKey::new(JOB_FAMILY, 0, hash_config(&config));
        if let Some(result) = jobs.take_ready::<Result<Pipelines, String>>(key) {
            match result {
                Ok(pipelines) => {
                    let mut renderer = TidewaterRenderer::new(device, queue, pipelines, target);
                    renderer.apply_controls(queue, self.settings.tidewater.resolved(&self.settings));
                    self.tidewater = Some(renderer);
                    rverbose!(1, "[ENVIRONMENT READY] Tidewater ocean activated {config:?}");
                    return true;
                }
                Err(error) => {
                    eprintln!("[TIDEWATER] unavailable, keeping authored water: {error}");
                    self.tidewater_failed = Some(config);
                    return false;
                }
            }
        }
        if jobs.is_compiling(key) {
            return false;
        }
        // The worker itself failed (reported by the job manager): it will not be retried.
        if jobs.is_failed(key) {
            self.tidewater_failed = Some(config);
            return false;
        }
        let device = device.clone();
        jobs.request(key, "Tidewater ocean", move || Pipelines::build(&device, config.1, config.0));
        false
    }

    /// Ask a worker for the promoted water's pipelines for a scene target.
    /// `ensure_native_surface` finds them by their job key once that target is live.
    pub fn request_pipelines(
        &self, jobs: &mut crate::pipeline_jobs::PipelineJobManager, device: &wgpu::Device, queue: &wgpu::Queue,
        target: (u32, u32, u32, wgpu::TextureFormat),
    ) {
        let (_, _, samples, format) = target;
        let config = (samples, format);
        match self.settings.backend {
            2 => self.request_ninja(jobs, device, queue, target),
            3 => self.request_lakes(jobs, device, queue, config),
            4 => {
                if self.settings.lake_pools != 0 { self.request_lakes(jobs, device, queue, config); }
                if self.tidewater_ready(config) || self.tidewater_failed == Some(config) { return; }
                let key = crate::pipeline_jobs::PipelineJobKey::new(JOB_FAMILY, 0, crate::pipeline_jobs::hash_config(&config));
                let device = device.clone();
                jobs.request(key, "Tidewater ocean", move || Pipelines::build(&device, format, samples));
            }
            _ => {}
        }
    }

    pub(super) fn cancel_tidewater(&mut self, jobs: &mut crate::pipeline_jobs::PipelineJobManager) {
        jobs.cancel_slot(JOB_FAMILY, 0);
        jobs.cancel_slot(JOB_FAMILY, 1);
        for bits in 0..u32::from(WV_ALL) {
            jobs.cancel_slot(JOB_FAMILY, WATER_VARIANT_SLOT + bits);
        }
        jobs.cancel_slot(JOB_FAMILY, wind_spray::JOB_SLOT);
        jobs.cancel_slot(JOB_FAMILY, vehicle_wake::JOB_SLOT);
        self.tidewater = None;
    }

    /// Request and install the lean water variants the pools drew with last
    /// frame (`TidewaterRenderer::draw` falls back to all features until then).
    pub fn prepare_tidewater_water_variants(
        &mut self,
        jobs: &mut crate::pipeline_jobs::PipelineJobManager,
        device: &wgpu::Device,
    ) {
        use crate::pipeline_jobs::{hash_config, PipelineJobKey};
        let elapsed = self.elapsed;
        let Some(r) = self.tidewater.as_mut() else { return };
        r.request_wind_spray(jobs, device, self.settings.tidewater.spray > 0.0 && self.settings.tidewater.frozen <= 0.0);
        r.request_vehicle_wake(jobs, device, self.settings.tidewater.vehicle_wake > 0.0 && self.settings.tidewater.frozen <= 0.0
            && self.vehicle_fx.as_ref().is_some_and(|frame| !frame.vehicles.is_empty()));
        r.water_globals = if ponlai_bits(&self.settings) != 0 { WV_PONLAI } else { 0 }
            // the slush hides the water's reflections: no SSR variant while frozen
            | if self.settings.reflections.on() && self.settings.tidewater.frozen <= 0.0 { WV_SSR } else { 0 }
            | if self.settings.tidewater.frozen > 0.0 { WV_FROZEN } else { 0 }
            | if self.settings.tidewater.slicks > 0.0 { WV_SLICKS } else { 0 }
            | if r.wind_foam[0] > 0.0 { WV_WINDFOAM } else { 0 }
            | if self.settings.tidewater.ab & AB_NO_SEABED == 0 { WV_SEABED } else { 0 }
            | if self.room_lights.active() { WV_ROOM } else { 0 }
            | if r.fft.params.sailing.is_some() { WV_SAILING } else { 0 }
            // the slush covers the water that would glow
            | if self.water_glow > 0.0 && self.settings.tidewater.frozen <= 0.0 { WV_GLOW } else { 0 };
        // The few variants in use, not a flag for each of the thousands possible.
        let mut wanted: Vec<u16> = Vec::new();
        for (index, slot) in r.slots.iter().enumerate() {
            let Some(slot) = slot.as_ref().filter(|s| s.ready && s.count > 0) else { continue };
            for &(_, _, reach) in &slot.ranges {
                let bits = r.range_variant(index, slot, reach);
                // The second: ready before the camera comes down to the water.
                for bits in [bits, bits | WV_BELOW] {
                    if bits != WV_ALL && !wanted.contains(&bits) { wanted.push(bits); }
                }
            }
        }
        wanted.sort_unstable();
        let mut missing = None;
        let config = (r.pipelines.samples, r.pipelines.format);
        for bits in wanted {
            if r.water_variants[usize::from(bits)].is_some() { continue; }
            missing = Some(bits);
            if r.water_variant_failed[usize::from(bits)] { continue; }
            let key = PipelineJobKey::new(JOB_FAMILY, WATER_VARIANT_SLOT + u32::from(bits), hash_config(&config));
            if let Some(result) = jobs.take_ready::<Result<wgpu::RenderPipeline, String>>(key) {
                match result {
                    Ok(pipeline) => r.water_variants[usize::from(bits)] = Some(pipeline),
                    Err(error) => {
                        r.water_variant_failed[usize::from(bits)] = true;
                        eprintln!("[TIDEWATER] water variant {bits} unavailable, keeping a slower shader: {error}");
                    }
                }
            } else if jobs.is_failed(key) {
                r.water_variant_failed[usize::from(bits)] = true;
                eprintln!("[TIDEWATER] water variant {bits}: its compile job failed, keeping a slower shader");
            } else if !jobs.is_compiling(key) && !jobs.is_failed(key) {
                let device = device.clone();
                let layout = r.pipelines.water_pipeline_layout.clone();
                let vs = r.pipelines.water_vs.clone();
                jobs.request(key, "Tidewater water variant", move || {
                    build_water_variant(&device, &layout, &vs, bits, config.1, config.0)
                });
            }
        }
        // A water shader several times the size must not go unnoticed.
        match (missing, &mut r.water_variant_missing) {
            (None, since) => *since = None,
            (Some(_), since @ None) => *since = Some((elapsed, false)),
            (Some(bits), Some((since, logged))) if !*logged && elapsed - *since > VARIANT_GRACE_SECONDS => {
                *logged = true;
                eprintln!("[TIDEWATER] water variant {bits} still missing after {VARIANT_GRACE_SECONDS:.0} s: a slower water shader is drawn");
            }
            _ => {}
        }
    }

    pub(super) fn simulate_tidewater(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder, dt: f32, scheduler: &mut FrameScheduler) {
        if let Some(r) = self.tidewater.as_mut() {
            if let Some(lighting) = r.res.lighting.as_mut() { lighting.invalidate(queue); }
            let controls = self.settings.tidewater.resolved(&self.settings);
            r.effects.trim(self.settings.tidewater.ab);
            r.set_sailing_sea(device, self.sailing_sea.as_ref());
            r.simulate(queue, encoder, dt, controls, &self.settings.tidewater, f64::from(self.elapsed), scheduler);
        }
    }

    /// Per view: sky atlas, each visible pool's frame, clip and CDLOD nodes,
    /// then the camera water query (App._frame 11, 18-19).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn prepare_tidewater(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        camera: &crate::camera::Camera,
        key: (u32, u32, u32, wgpu::TextureFormat),
        jitter: [f32; 2],
        dt: f32,
        frame: u32,
        pvs: &[Option<OceanPvsTileMask>; OCEAN_MAX_SURFACES],
        sky_pvs_mask: super::OceanSlotMask,
        sky: super::SkyInput<'_>,
        seconds: f32,
        planar: Option<super::PlanarCaptures<'_>>,
        camera_water_surface: f32,
        rain: Option<blue_water_gpu::lake_rain::Rain<'_>>,
        ninja_actors: &[jka_river::river_ninja::ActorSample],
        ninja_load: impl FnOnce(bool) -> Result<super::NinjaOceanAssets, String>,
        shore_timer: &mut dyn super::ShoreTimer,
    ) {
        let elapsed = self.elapsed;
        let fishing_request=self.fishing_wave_request;
        let ponlai_sea = [f32::from(ponlai_bits(&self.settings)), self.tidewater_sky_lift];
        let sea_haze = self.tidewater_haze.clone();
        use blue_water_gpu::lake_ripples::{LAYERS, RippleAtlas, SPAN};
        let rain = rain.filter(|_| self.settings.tidewater.frozen <= 0.0);
        let rain_origin = super::lake_wakes::LakeWakes::origin(camera.position.to_array());
        let mut rain_planes = [0.0f32; LAYERS as usize];
        let mut rain_layers = 0;
        let ab = self.settings.tidewater.ab;
        // r_tidewaterShoreFullSea: the surf shading over the whole pool (frame.shoreFullSea).
        let full_sea = self.settings.tidewater.shore_break_on() && self.settings.tidewater.shore_strength > 0.0
            && self.settings.tidewater.shore_full_sea;
        let Some(r) = self.tidewater.as_mut() else { return };
        // Selection ranges and shader morph thresholds must change together.
        // Not a new FFT or pipeline; the small node grid only when its cell count changes.
        let tw = &self.settings.tidewater;
        let waves = r.last_controls.as_ref().map_or(1.0, ResolvedTidewaterSettings::wave_scale);
        // Breakers are wave scale x strength high: strength above 1 needs the finer cells.
        let shore = if tw.shore_break_on() { f64::from(tw.shore_strength) } else { 0.0 };
        let grid = r.cdlod.grid_for(if tw.lod_wave_height { waves * shore.max(1.0) } else { 1.0 });
        // A breaking crest keeps the reference mesh (ShoreBreak__Crests caps it at
        // 2 BRK_HREF (0.45 m) x wave scale x strength; under 5 cm there is none to keep).
        let surf_waves = 0.9 * waves * shore > 0.05;
        let (morph, regrid) = r.cdlod.set_lod(f64::from(tw.lod_range_factor), grid);
        if regrid {
            (r.res.positions, r.res.indices) = grid_buffers(device, &r.cdlod);
            r.res.index_count = r.cdlod.indices.len() as u32;
        }
        if morph {
            queue.write_buffer(&r.res.cdlod, 0, r.cdlod.morph_bytes());
        }
        r.collect_readbacks();
        // The plane the mirror pass traced last: the camera's pool is picked after the pools are set up.
        let mirror_plane = r.post.as_ref().map(|post| post.plane);
        let reflections = self.settings.reflections;
        let half_res_ssr = reflections.half_res_ssr() && self.settings.tidewater.frozen <= 0.0;
        let planar = planar.filter(|_| reflections.mode == super::WaterReflections::PLANAR);
        let planar_view = planar.map(|(view, ..)| view.clone());
        if r.planar_view != planar_view {
            r.rebind_pools();
            r.planar_view = planar_view;
        }
        r.post = None;
        r.effects.trim(ab);
        if let Some(lighting) = r.res.lighting.as_mut() { lighting.invalidate(queue); }
        // Retain the exact CPU frame/clip values for the camera pool selected below.
        let mut lighting_frames = [None; OCEAN_MAX_SURFACES];
        let mut frames: [Option<Frame>; OCEAN_MAX_SURFACES] = [None; OCEAN_MAX_SURFACES];
        let mut rebuild = false;
        if r.scene.key != (key.0, key.1, key.2) {
            r.scene = SceneCopy::with_pipelines(device, key.0, key.1, r.pipelines.scene_copy.clone());
            rebuild = true;
        }
        rebuild |= r.scene.set_mirror_divisor(device, reflections.divisor());
        let light = sky.light;
        let (sun_dir, sun_tint, intensity, night) = (light.direction.to_array(), light.color.to_array(), light.intensity, light.night);
        let (environment_view, environment_uniforms) = (&sky.environment.view, &sky.environment.uniforms);
        if rebuild || r.environment_view.as_ref() != Some(environment_view) {
            for slot in r.slots.iter_mut().flatten() {
                slot.material = None;
            }
            r.environment_view = Some(environment_view.clone());
            r.sky_light = None;
        }
        // Snow owns a persistent bind group; release it only when its sky resources change.
        r.effects.update_snow_sky(environment_view, environment_uniforms);
        r.environment_uniforms = Some(environment_uniforms.clone());
        // The sea haze (r_seaHaze): the cube's volumes, else the stand-in, disabled.
        let haze_view = sea_haze.as_ref().map_or(&r.sea_haze_dummy, |(view, _)| view).clone();
        queue.write_buffer(&r.sea_haze_params, 0, bytemuck::cast_slice(sea_haze.as_ref().map_or(&[0.0f32; SEA_HAZE_PARAMS], |(_, params)| params)));
        if r.sea_haze_view.as_ref() != Some(&haze_view) {
            for slot in r.slots.iter_mut().flatten() {
                slot.material = None;
            }
            r.sea_haze_view = Some(haze_view.clone());
        }
        if r.grade != self.water_grade {
            for slot in r.slots.iter_mut().flatten() {
                slot.material = None;
            }
            r.grade = self.water_grade.clone();
        }
        if r.room_revision != self.room_lights.revision {
            for slot in r.slots.iter_mut().flatten() {
                slot.material = None;
            }
            r.room_revision = self.room_lights.revision;
        }

        for slot in r.slots.iter_mut().flatten() {
            slot.ready = false;
        }
        let eye = camera.position / OCEAN_UNITS_PER_METER;
        let submerged = camera_water_surface > crate::renderer::NO_WATER_SURFACE;
        let (width, height) = (key.0.max(1) as f32, key.1.max(1) as f32);
        let ndc_jitter = [2.0 * jitter[0] / width, -2.0 * jitter[1] / height];
        for promoted in &self.promoted_surfaces {
            let index = promoted.descriptor.index;
            if index >= OCEAN_MAX_SURFACES {
                continue;
            }
            let extension = self.sky_extend.region(index, sky_pvs_mask);
            if !Self::native_pool_visible(pvs[index], extension.is_some()) {
                continue;
            }
            let surface = promoted.descriptor.surface;
            // As in Lakes, only nearby, visible water needs the 32 m impact field.
            // Coplanar pools can sample the same layer in world space.
            let mut rain_uv = [0.0, 0.0, 0.0, -1.0];
            if let Some(drops) = rain.filter(|_| (0..2).all(|axis| {
                surface.minimum[axis] <= (rain_origin[axis] + SPAN) * OCEAN_UNITS_PER_METER
                    && surface.maximum[axis] >= rain_origin[axis] * OCEAN_UNITS_PER_METER
            })) {
                let layer = rain_planes[..rain_layers].iter()
                    .position(|&y| y == surface.plane_height).unwrap_or(rain_layers);
                if layer < rain_planes.len() {
                    if layer == rain_layers {
                        if r.rain_atlas.is_none() {
                            let mut atlas = RippleAtlas::new(device);
                            atlas.enable_rain(device);
                            r.rain_atlas = Some(atlas);
                            for slot in r.slots.iter_mut().flatten() { slot.material = None; }
                        }
                        r.rain_atlas.as_ref().unwrap().encode_layer(queue, encoder, layer, &[],
                            Some((rain_origin, surface.plane_height, drops)));
                        rain_planes[layer] = surface.plane_height;
                        rain_layers += 1;
                    }
                    rain_uv = [rain_origin[0], rain_origin[1], SPAN.recip(), layer as f32];
                }
            }
            if r.slots[index].is_none() {
                use wgpu::BufferUsages as U;
                let frame_buffer = device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("Tidewater frame"),
                    size: std::mem::size_of::<Frame>() as u64,
                    usage: U::UNIFORM | U::COPY_DST,
                    mapped_at_creation: false,
                });
                r.slots[index] = Some(Slot {
                    surf: false,
                    ranges: Vec::new(),
                    surf_split: false,
                    below: true,
                    mirrored: false,
                    exit_nodes: 0,
                    exit_split: None,
                    group0: group0(device, &r.pipelines.group0, &frame_buffer, &r.res.samplers, &r.res.no_shore, 0),
                    frame: frame_buffer,
                    clip: device.create_buffer(&wgpu::BufferDescriptor {
                        label: Some("Tidewater pool clip"),
                        size: CLIP_FLOATS as u64 * 4,
                        usage: U::UNIFORM | U::COPY_DST,
                        mapped_at_creation: false,
                    }),
                    material: None,
                    material_params: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                        label: Some("Tidewater pool material params"),
                        contents: bytemuck::bytes_of(&MATERIAL),
                        usage: U::UNIFORM | U::COPY_DST,
                    }),
                    last_material: None,
                    nodes: device.create_buffer(&wgpu::BufferDescriptor {
                        label: Some("Tidewater CDLOD nodes"),
                        // Twice: the sorted list, then its split by shading (`Slot::ranges`).
                        size: (cdlod::CdlodConfig::ocean().max_instances * 32) as u64,
                        usage: U::VERTEX | U::COPY_DST,
                        mapped_at_creation: false,
                    }),
                    count: 0,
                    ready: false,
                    horizon: false,
                    clipped: false,
                    vehicle_foam: false,
                    previous: None,
                });
            }
            let jittered = super::native_surface::surface_camera(
                camera, surface.plane_height, key.0, key.1, jitter, seconds, dt, frame);
            let still = super::native_surface::surface_camera(
                camera, surface.plane_height, key.0, key.1, [0.0; 2], seconds, dt, frame);
            let position = [still.position_time[0], still.position_time[1], still.position_time[2]];
            let mut f = r.frame_with_controls();
            let crest = pool_crest(&self.settings, &promoted.descriptor);
            (f.water_absorption, f.water_scattering) = pool_medium(&self.settings, &promoted.descriptor, submerged);
            let slot = r.slots[index].as_mut().unwrap();
            // One shared material buffer would make the last pool's crest hue
            // win for every draw in the submission. Use existing slot ownership.
            let wave_height = if self.settings.tidewater.frozen > 0.0 {
                self.settings.tidewater.frozen_wave_height(&self.settings)
            } else { 0.0 };
            let scene_reflection = if reflections.on() { reflections.strength } else { 0.0 };
            let sky_reflection = if reflections.off() { 0.0 } else { 1.0 };
            let material_key = (scene_reflection, sky_reflection, crest,
                [self.settings.tidewater.frozen.to_bits(), self.settings.tidewater.floe_scale.to_bits(), wave_height.to_bits(), self.water_glow.to_bits()]);
            if slot.last_material != Some(material_key) {
                let material = MaterialParams {
                    ssr: material_key.0, reflection_strength: material_key.1, crest_color: material_key.2,
                    frozen: self.settings.tidewater.frozen, floe_scale: self.settings.tidewater.floe_scale,
                    wave_height, glow: self.water_glow, ..MATERIAL
                };
                queue.write_buffer(&slot.material_params, 0, bytemuck::bytes_of(&material));
                slot.last_material = Some(material_key);
            }
            slot.previous = Some(f.set_view(&jittered, &still, slot.previous, ndc_jitter));
            f.frame_index = frame;
            f.time = r.time;
            f.shore_full_sea = f32::from(self.settings.tidewater.shore_break_on()
                && self.settings.tidewater.shore_strength > 0. && self.settings.tidewater.shore_full_sea);
            f.dt = dt.max(0.0);
            f.sun_dir = sun_dir;
            f.night = f32::from(night);
            f.sun_color = sun_tint.map(|c| c * intensity);
            f.env_intensity = 1.0;
            let sky_atlas_valid = f32::from(sky.shown);
            let ambient = self.environment.sky_ambient;
            let room = self.room_lights.get(index);
            // The composites light the whole view with one value: the light over the camera.
            f.sky_irradiance = room.map_or([ambient[0], ambient[1], ambient[2]], |room| room.at([camera.position.x, camera.position.z]));
            // (w: the pool's plane in metres, which the sea's haze takes to Ponlai's heights)
            // w: sky atlas valid (host flag read by tw_post_sky; no dedicated Frame slot remains).
            f.ponlai_sea = [ponlai_sea[0], ponlai_sea[1], if night { 0.0 } else { 1.0 }, sky_atlas_valid];
            f.shore_lod = f32::from(u8::from(ab & AB_SHORE_NO_RIBBON_LOD == 0) | u8::from(ab & AB_SHORE_NO_SHADE_LOD == 0) << 1);
            // App.js: the camera's water height and medium from the last readback.
            match r.query.cpu_camera_state(f64::from(position[1]), None) {
                Some((height, under)) => {
                    f.camera_water_height = height as f32;
                    f.camera_underwater = f32::from(under);
                }
                None => f.camera_underwater = f32::from(submerged),
            }
            let horizon = extension.is_some() && self.sky_extend.infinite && ab & AB_NO_HORIZON == 0;
            f.horizon_depth = f32::from(horizon);
            queue.write_buffer(&slot.frame, 0, bytemuck::bytes_of(&f));

            // Promoted water that does not continue to the sky stays inside its footprint.
            // params: x bounded, y seabed trace off (r_tidewaterAB 4), z far-clip continuation.
            let no_seabed = f32::from(ab & AB_NO_SEABED != 0);
            // params.w: break-zone CDLOD levels for this pool (cdlodBreakLevels).
            // Plus what the wave height took off the grid, so crests stay as fine.
            let zone_levels = if ab & AB_SHORE_NO_SURF_DETAIL != 0 { 0.0 } else {
                f64::from(self.settings.tidewater.break_detail) + if surf_waves { r.cdlod.coarser_levels() } else { 0.0 }
            };
            let reach = shoreline::break_reach(r.fft.params.sys_a[0][0], self.settings.tidewater.shore_strength);
            let break_zone = if zone_levels > 0.0 { r.shore.break_zone(queue, index, reach) } else { None };
            // The wake displaces the surface: its window (as bound last frame) keeps the reference
            // cells that the wave height took off the grid, like the crests.
            let wake_height = self.settings.tidewater.ninja_wake_height;
            let wake_levels = if wake_height > 0.0 { r.cdlod.coarser_levels() } else { 0.0 };
            let wake_detail = r.ninja_bound.as_ref().filter(|(pool, _)| *pool == index && wake_levels > 0.0).map(|_| {
                let lean = r.ninja.lean_render();
                let (x, z) = (f64::from(position[0] + lean[0]), f64::from(position[2] + lean[1]));
                let half = f64::from(super::ninja_lake::EXTENT_M) * 0.5;
                ([x - half, z - half, x + half, z + half], wake_levels)
            });
            let mut clip = [0.0f32; CLIP_FLOATS]; // TwDjkClip
            let mut clip_floats = CLIP_BASE_FLOATS;
            if let Some(room) = room { clip[16..20].copy_from_slice(&room.rect); }
            clip[5] = no_seabed;
            clip[6] = f32::from(extension.is_some() && horizon);
            // params.x: 0 sea everywhere, 1 clipped to the pool's bounds, 2 to the map's water.
            clip[4] = if !self.sky_fill {
                2.0
            } else {
                f32::from(extension.is_none())
            };
            if clip[4] != 0.0 {
                clip[..4].copy_from_slice(&[
                    surface.minimum[0] / OCEAN_UNITS_PER_METER,
                    surface.minimum[1] / OCEAN_UNITS_PER_METER,
                    surface.maximum[0] / OCEAN_UNITS_PER_METER,
                    surface.maximum[1] / OCEAN_UNITS_PER_METER,
                ]);
            }
            if clip[4] == 2.0 {
                clip_floats += map_water_edges(&mut clip[CLIP_BASE_FLOATS..], &self.masks, index, extension.as_ref());
            }
            slot.clipped = clip[4] != 0.0;
            clip[12..16].copy_from_slice(&rain_uv);
            clip[8] = wake_detail.map_or(0.0, |(_, levels)| levels as f32);
            clip[9] = wake_height;
            // The mirror is traced for the plane of the camera's pool only.
            let traced = mirror_plane.is_none_or(|plane| plane == surface.plane_height);
            slot.mirrored = reflections.mode != super::WaterReflections::SSR || traced && half_res_ssr;
            let map_image = promoted.descriptor.environment.filter(|_| self.pool_environments[index].is_some());
            clip[10] = f32::from(reflections.underside()
                && if reflections.mode == super::WaterReflections::MAP { map_image.is_some() } else { traced });
            // From below the capture holds the submerged side (`planar_underside`).
            clip[20] = planar.filter(|_| position[1] > 0.0).and_then(|(_, _, planes, _)| super::planar_slot(planes, surface.plane_height))
                .map_or(-1.0, |slot| slot as f32);
            clip[21] = if reflections.mode == super::WaterReflections::SSR { f32::from(slot.mirrored) } else { 2.0 };
            if let Some(image) = map_image {
                clip[21..24].copy_from_slice(&[3.0, image.scale[0], image.scale[1]]);
            }
            if let Some(cubemap) = self.pool_cubemaps[index].as_ref().filter(|_| reflections.mode == super::WaterReflections::CUBEMAP) {
                clip[21] = 4.0;
                clip[24..].copy_from_slice(cubemap.shader_boxes(surface.plane_height).as_flattened());
            }
            clip[7] = if break_zone.is_some() { zone_levels as f32 } else { 0.0 };
            queue.write_buffer(&slot.clip, 0, bytemuck::cast_slice(&clip[..clip_floats]));
            frames[index] = Some(f);
            if r.res.lighting.is_some() {
                lighting_frames[index] = Some((f, [surface.minimum[0], surface.minimum[1], surface.maximum[0], surface.maximum[1]],
                    f32::from(extension.is_none())));
            }

            // Open sea to the horizon: the scene's far plane neither culls the nodes nor
            // (vs: TwDjkClip params.x 0) clips the surface, as the lake horizon pools.
            let mut planes = cdlod::frustum_planes(still.view_projection);
            if horizon {
                planes[4] = cdlod::EVERYTHING;
            }
            // Extra levels where a crest can break (the strip around the landing contour) and in the
            // wake's window; cdlodBreakLevels and twNinjaMeshLevels fold them back where nothing is.
            let detail = |rect: [f64; 4]| {
                let [x0, z0, x1, z1] = rect;
                let [shore, sea] = reach.map(|v| v + shoreline::BREAK_PAD);
                let zone = if break_zone.as_ref().is_some_and(|zone| zone.overlaps(x0, z0, x1, z1, shore, sea)) { zone_levels } else { 0.0 };
                let wake = wake_detail.filter(|(w, _)| x0 < w[2] && x1 > w[0] && z0 < w[3] && z1 > w[1])
                    .map_or(0.0, |(_, levels)| levels);
                zone.max(wake)
            };
            let most = if break_zone.is_some() { zone_levels } else { 0.0 }.max(wake_detail.map_or(0.0, |(_, levels)| levels));
            let hooks = cdlod::Hooks { detail: Some((most, &detail)), ..Default::default() };
            r.cdlod.update(
                DVec3::new(f64::from(position[0]), f64::from(position[1]), f64::from(position[2])),
                planes,
                hooks,
            );
            // Explore draws only nearby blocks for the back faces. The CDLOD
            // list is sorted by horizontal distance to the closest box point.
            slot.exit_nodes = r.cdlod.node_array.partition_point(|&[x, z, size, _]| {
                let dx = (x-position[0]).max(0.).max(position[0]-x-size);
                let dz = (z-position[2]).max(0.).max(position[2]-z-size);
                dx*dx + dz*dz <= 50.*50.
            }) as u32;
            if horizon {
                r.cdlod.add_horizon_rings(HORIZON_RINGS, hooks);
            }
            slot.count = r.cdlod.count() as u32;
            slot.surf_split = false;
            slot.exit_split = None;
            slot.ranges.clear();
            slot.ranges.push((0, slot.count, 0));
            // The camera's height over the waves: from this frame's camera and the last query of
            // the water under it. Without a recent one nearby, assume it can be under water.
            slot.below = !r.eye_sample.is_some_and(|(height, [x, z], issued)| {
                (elapsed - issued).abs() < 0.5
                    && (x - camera.position.x).hypot(z - camera.position.z) < 5.0 * OCEAN_UNITS_PER_METER
                    && position[1] - height > BELOW_REACH_M
            });
            if slot.count > 0 {
                queue.write_buffer(&slot.nodes, 0, r.cdlod.node_bytes());
                // The nodes the shore field can reach get the surf variant, those the wake
                // window can reach the wake, the rest neither (TidewaterRenderer::draw).
                let shore = r.shore.surf_rect(index, full_sea);
                let wake = r.ninja_bound.as_ref().is_some_and(|(pool, _)| *pool == index);
                let vehicle = r.vehicle.foam_on(surface.plane_height);
                slot.vehicle_foam = vehicle.is_some();
                if shore.is_some() || wake || vehicle.is_some() {
                    let distance2 = |[x, z, size, _]: [f32; 4]| {
                        let dx = (x-position[0]).max(0.).max(position[0]-x-size);
                        let dz = (z-position[2]).max(0.).max(position[2]-z-size);
                        dx*dx + dz*dz
                    };
                    // The wake window's centre: the camera, or leaning toward a moving model.
                    let lean = r.ninja.lean_render();
                    let centre = [position[0] + lean[0], position[2] + lean[1]];
                    let wake_distance2 = |[x, z, size, _]: [f32; 4]| {
                        let dx = (x-centre[0]).max(0.).max(centre[0]-x-size);
                        let dz = (z-centre[1]).max(0.).max(centre[1]-z-size);
                        dx*dx + dz*dz
                    };
                    let mut classes: [Vec<[f32; 4]>; 4] = Default::default();
                    for &node in &r.cdlod.node_array {
                        let [x, z, size, _] = node;
                        let within = |rect: [f32; 4]| x < rect[2] && x + size > rect[0] && z < rect[3] && z + size > rect[1];
                        let in_shore = shore.is_some_and(within);
                        let in_wake = wake && wake_distance2(node) <= WAKE_NODE_REACH_M * WAKE_NODE_REACH_M
                            || vehicle.is_some_and(within);
                        classes[usize::from(!in_shore) * 2 + usize::from(!in_wake)].push(node);
                    }
                    // Within the exit pass's 50 m: every shore node of the wake class, then the
                    // near ones of the sorted rest, so still a prefix.
                    slot.exit_split = shore.map(|_| (classes[0].len()
                        + classes[1].partition_point(|&node| distance2(node) <= 50.*50.)) as u32);
                    slot.surf_split = shore.is_some();
                    slot.ranges.clear();
                    let mut first = slot.count;
                    for (nodes, reach) in classes.iter().zip([WV_SHORE | WV_WAKE, WV_SHORE, WV_WAKE, 0]) {
                        if nodes.is_empty() { continue; }
                        queue.write_buffer(&slot.nodes, u64::from(first) * 16, bytemuck::cast_slice(nodes));
                        slot.ranges.push((first, nodes.len() as u32, reach));
                        first += nodes.len() as u32;
                    }
                }
            }
            slot.horizon = extension.is_some();
            slot.ready = true;
        }
        // The camera's pool: the footprint over the eye with the nearest plane,
        // else the nearest ready plane (open sea past every footprint).
        let at = camera.position;
        let camera_pool = self.promoted_surfaces.iter()
            .map(|promoted| (promoted.descriptor.index, promoted.descriptor.surface))
            .filter(|(index, _)| *index < OCEAN_MAX_SURFACES && r.slots[*index].as_ref().is_some_and(|s| s.ready))
            .map(|(index, s)| {
                let inside = at.x >= s.minimum[0] && at.x <= s.maximum[0] && at.z >= s.minimum[1] && at.z <= s.maximum[1];
                (index, s, !inside, (s.plane_height - at.y).abs())
            })
            .min_by(|a, b| a.2.cmp(&b.2).then(a.3.total_cmp(&b.3)))
            .map(|(index, surface, ..)| (index, surface));
        // Vehicles meet the camera's sea: every pool on its plane. Before the wake they push and the materials that show their foam.
        if let Some((_, surface)) = camera_pool {
            let pools: Vec<_> = self.promoted_surfaces.iter()
                .filter(|p| p.descriptor.surface.plane_height == surface.plane_height)
                .filter_map(|p| {
                    let slot = r.slots.get(p.descriptor.index)?.as_ref().filter(|s| s.ready)?;
                    let s = p.descriptor.surface;
                    Some(vehicle_wake::SeaPool { index: p.descriptor.index, bounds: [s.minimum[0], s.minimum[1], s.maximum[0], s.maximum[1]], open: slot.horizon })
                })
                .collect();
            let amount = if self.settings.tidewater.frozen > 0.0 { 0.0 } else { self.settings.tidewater.vehicle_wake };
            r.step_vehicle_wake(device, self.vehicle_fx.as_deref(), amount, surface.plane_height, &pools, &self.masks, camera.position);
            r.upload_vehicle_sheets(device, queue);
        }
        let vehicle_actors = self.vehicle_fx.as_ref().and_then(|frame| r.vehicle.wake_actors(ninja_actors, frame.time_ms));
        let ninja_actors = vehicle_actors.as_deref().unwrap_or(ninja_actors);
        // The shared Fluid Ninja wake (cg_waterwake), as the lakes.
        let ninja_on = jka_ninja::INCLUDED && self.settings.tidewater.ninja_wake_on()
            && jka_river::river_ninja::wake_enabled();
        if ninja_on && r.ninja_assets.is_none() && !r.ninja_assets_failed {
            match ninja_load(true) {
                Ok(a) => {
                    let [flow, ..] = a.material;
                    r.ninja_assets = Some(super::lakes::NinjaLakeAssets { simulation: a.simulation, flow });
                }
                Err(e) => { eprintln!("[TIDEWATER] Fluid Ninja wake inputs unavailable: {e}"); r.ninja_assets_failed = true; }
            }
        }
        let ninja_views = if let (true, Some(assets)) = (ninja_on, r.ninja_assets.as_ref()) {
            let pools: Vec<_> = self.promoted_surfaces.iter()
                .filter(|p| r.slots.get(p.descriptor.index).and_then(Option::as_ref).is_some_and(|s| s.ready))
                .map(|p| {
                    let s = p.descriptor.surface;
                    super::ninja_lake::LakePool { index: p.descriptor.index, plane: s.plane_height,
                        bounds: [s.minimum[0], s.minimum[1], s.maximum[0], s.maximum[1]] }
                })
                .collect();
            r.ninja.prepare(device, queue, encoder, seconds, camera.position.to_array(), ninja_actors, &pools, &self.masks, assets)
                .map(|(vd, pd, flow, window, foam)| ([vd, pd, flow, foam], window.clone()))
        } else {
            r.ninja.idle(queue);
            None
        };
        let ninja_bound = r.ninja.pool().zip(ninja_views);
        if r.ninja.logs_at(seconds) {
            for (index, slot) in r.slots.iter().enumerate().filter_map(|(i, s)| s.as_ref().filter(|s| s.ready).map(|s| (i, s))) {
                let ranges: Vec<_> = slot.ranges.iter().map(|&(_, count, reach)| {
                    let bits = usize::from(r.range_variant(index, slot, reach));
                    (count, format!("{bits:#b}"), r.water_variants[bits].is_some(), r.water_variant_failed[bits])
                }).collect();
                eprintln!("[TIDEWATER WAKE DEBUG] pool {index} bound={:?} (nodes, shader, built, failed)={ranges:?}", r.ninja_bound.as_ref().map(|(pool, _)| *pool));
            }
        }
        if r.ninja_bound != ninja_bound {
            for (index, _) in r.ninja_bound.iter().chain(&ninja_bound) {
                if let Some(slot) = r.slots[*index].as_mut() { slot.material = None; }
            }
            r.ninja_bound = ninja_bound;
        }
        // Materials after the loop: `material_group` borrows the whole renderer.
        for index in 0..OCEAN_MAX_SURFACES {
            let needs = r.slots[index].as_ref().is_some_and(|s| s.ready && s.material.is_none());
            if needs {
                let slot = r.slots[index].as_ref().unwrap();
                let material = r.material_group(device, (environment_view, environment_uniforms), &slot.clip, &slot.material_params, &haze_view,
                    r.ninja_bound.as_ref().filter(|(pool, _)| *pool == index).map(|(_, views)| views), self.room_lights.get(index), self.pool_environments[index].as_ref(), self.pool_cubemaps[index].as_ref(),
                    self.promoted_surfaces.iter().find(|p| p.descriptor.index == index)
                        .and_then(|p| r.vehicle.bindings(p.descriptor.surface.plane_height)));
                r.slots[index].as_mut().unwrap().material = Some(material);
            }
        }
        let Some((index, surface)) = camera_pool else {
            r.prepare_wind_spray(device, queue, encoder, false, None);
            r.prepare_vehicle_spray(device, queue, encoder, None);
            return;
        };
        let plane = surface.plane_height;
        r.shore.prepare(device, queue, encoder, &r.pipelines, &r.res, &mut r.slots,
            index, surface, [eye.x, eye.z], r.time, self.settings.tidewater.shore_strength, shore_timer);
        if let Some(slot) = r.slots[index].as_ref()
            .filter(|slot| slot.surf && slot.count > 0 && ab & AB_SHORE_NO_EXIT == 0) {
            shore_timer.encoder(encoder, super::ShorePhase::Exit, false);
            r.shore.encode_exit(device, encoder, &r.pipelines, &r.res, slot, (key.0.max(1), key.1.max(1)),
                ab & AB_SHORE_FULL_EXIT == 0);
            shore_timer.encoder(encoder, super::ShorePhase::Exit, true);
        }
        // WaterQuery.update: slot 0 is the camera. The GPU results are bound to
        // the water the same frame; Readback.js brings them to the CPU for the
        // host's camera classification (`eye_wave_sample`).
        r.query.set_camera(f64::from(eye.x), f64::from(eye.z));
        // WaterQuery already dispatches all 64 slots. Allocate exactly one
        // named point for local tackle, like upstream FishingRod.js.
        let fishing=fishing_request.filter(|(_,slot)|r.slots.get(*slot).and_then(Option::as_ref).is_some_and(|s|s.ready))
            .and_then(|(q,slot)|r.query.allocate("local_fishing",1).ok().map(|i|(q,slot,i)));
        if let Some((q,slot,i))=fishing {
            r.query.set_point(i,f64::from(q.point[0]/OCEAN_UNITS_PER_METER),f64::from(q.point[2]/OCEAN_UNITS_PER_METER));
            // Shader reads xy only. zw carry the CPU-only cast/slot identity
            // through the existing asynchronous readback metadata.
            r.query.inputs[i][2]=f32::from_bits(q.cast);
            r.query.inputs[i][3]=slot as f32+1.0;
        }else if let Some(range)=r.query.slots.get("local_fishing"){
            r.query.inputs[range.start]=[0.0;4];
        }
        r.ask_vehicle_water();
        queue.write_buffer(&r.res.query_inputs, 0, &r.query.input_bytes());
        let readback=r.query.request_readback(f64::from(r.time),u64::from(frame));
        let separate=fishing.filter(|(_,slot,_)|*slot!=index).filter(|_|readback.is_some());
        if let (Some((_,slot,i)),Some(ticket))=(separate,readback){
            {
                let mut pass=encoder.begin_compute_pass(&wgpu::ComputePassDescriptor{label:Some("Tidewater fishing point (other pool)"),timestamp_writes:None});
                pass.set_pipeline(&r.pipelines.query.pipeline);
                pass.set_bind_group(0,&r.slots[slot].as_ref().unwrap().group0,&[]);
                pass.set_bind_group(1,&r.res.query_group,&[]);
                pass.dispatch_workgroups(1,1,1);
            }
            let offset=(i*16) as u64;
            encoder.copy_buffer_to_buffer(&r.res.query_results,offset,&r.staging[ticket.slot].0,offset,16);
        }
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("Tidewater water queries"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&r.pipelines.query.pipeline);
            pass.set_bind_group(0, &r.slots[index].as_ref().unwrap().group0, &[]);
            pass.set_bind_group(1, &r.res.query_group, &[]);
            let groups = water_query::DISPATCH_GROUPS;
            pass.dispatch_workgroups(groups[0], groups[1], groups[2]);
            // Five texture reads in all: not worth spreading over frames.
            let sky_light = r.sky_light.get_or_insert_with(|| group(device, "Tidewater sky light", &r.pipelines.sky_light.layout, &[
                wgpu::BindingResource::TextureView(environment_view), environment_uniforms.as_entire_binding(),
                r.res.query_results.as_entire_binding(),
            ]));
            pass.set_pipeline(&r.pipelines.sky_light.pipeline);
            pass.set_bind_group(1, &*sky_light, &[]);
            pass.dispatch_workgroups(1, 1, 1);
        }
        // r_waterFrozen: from above, the slush hides everything below the surface, so the
        // caustic and light-map producers stop until the camera goes under (receivers take
        // identity: the hook block stays zeroed).
        let lighting_on = r.lighting_wanted && ab & AB_NO_LIGHTING == 0
            && (self.settings.tidewater.frozen <= 0.0 || submerged)
            // Its light reaches all that lies under the sea's plane, which a lake at the eye can too.
            && !self.lake_over_eye;
        if let (true, Some(p), Some(lighting), Some((f, bounds, bounded))) = (lighting_on,
            r.pipelines.lighting.as_ref(), r.res.lighting.as_mut(), lighting_frames[index],
        ) {
            // r_waterFrozen: the cover diffuses the sun, nothing focuses it.
            let caustic_scale = self.settings.tidewater.ice_caustics() * self.settings.caustics;
            // Fast enough to fit in between: the waves, the caustics and the maps in separate frames.
            let tw = &self.settings.tidewater;
            let spread = tw.fft_rate > 0.0 && dt * tw.fft_rate * 3.0 < 1.0;
            // Under this wave height (m) the sort costs more than the overlap it saves.
            let sort = ab & AB_PLAIN_CAUSTICS == 0 && tw.frozen_wave_height(&self.settings) >= 0.6;
            // r_waterCaustics 0 leaves the maps undrawn, unless r_waterReflectedLight reads them.
            let maps_read = self.settings.caustics > 0.0 || self.settings.reflected_light > 0.0;
            let noise = maps_read && self.settings.caustics_noise && lighting.prepare_noise(device);
            lighting.encode(queue, encoder, p, &r.slots[index].as_ref().unwrap().group0, r.fft_published, spread, noise, &f, plane, bounds, bounded, sea_detail_params(r.sea_offset, self.settings.tidewater.slicks, [0.0; 3]), maps_read, self.settings.caustics, caustic_scale, tw.depth_darkening, sort,
                if self.tidewater_lamp_overlay { DiveLampParams::zeroed() } else { self.tidewater_lamps }, self.tidewater_lights);
        }
        if let Some(ticket)=readback {
            let (buffer,state)=&mut r.staging[ticket.slot];
            if let Some((_,_,i))=separate {
                // Preserve the separately solved tackle slot, but copy the
                // camera and every other slot from the normal camera pass.
                let offset=(i*16) as u64;
                if offset>0{encoder.copy_buffer_to_buffer(&r.res.query_results,0,buffer,0,offset);}
                let end=offset+16;let total=water_query::QUERY_BYTES as u64;
                if end<total{encoder.copy_buffer_to_buffer(&r.res.query_results,end,buffer,end,total-end);}
            }else{encoder.copy_buffer_to_buffer(&r.res.query_results,0,buffer,0,water_query::QUERY_BYTES as u64);}
            *state=Staging::Copied(ticket,[at.x,at.z],elapsed);
        }
        // Underwater.update: the lens of the camera's pool.
        let still = super::native_surface::surface_camera(camera, plane, key.0, key.1, [0.0; 2], seconds, dt, frame);
        let position = [still.position_time[0], still.position_time[1], still.position_time[2]];
        // Waves can show their underside to an eye a little above the plane, and their top to one below it.
        use blue_water_gpu::under_mirror::{TOP_SIDE, UNDERSIDE};
        let sides = if reflections.underside() && reflections.mode != super::WaterReflections::MAP && position[1] < POST_REACH_M { UNDERSIDE } else { 0 }
            | if half_res_ssr && position[1] > -POST_REACH_M { TOP_SIDE } else { 0 };
        let mirror = super::native_surface::surface_camera(camera, plane, key.0, key.1, jitter, seconds, dt, frame);
        if let Some(target) = r.scene.mirror.as_mut() { target.prepare(device, queue, Some(&mirror), sides, super::planar_underside(planar, plane, position[1])); }
        let p = still.projection;
        let cam_h = r.eye_sample.map(|(height, ..)| position[1] - height);
        let camera_underwater = r.query.cpu_camera_state(f64::from(position[1]), None)
            .map_or(submerged, |(_, under)| under);
        let spray_on = self.settings.tidewater.spray > 0.0 && self.settings.tidewater.frozen <= 0.0;
        let spray_sea = r.last_controls.as_ref().filter(|_| !camera_underwater).map(|controls| wind_spray::Sea {
            amount: self.settings.tidewater.spray,
            wind_dir: self.settings.wind.direction_at(seconds),
            slot: index,
            wave_height: TidewaterSettings::reference_waves().height * controls.wave_scale() as f32,
            bounds: r.slots[index].as_ref().filter(|slot| !slot.horizon)
                .map(|_| [surface.minimum[0], surface.minimum[1], surface.maximum[0], surface.maximum[1]].map(|v| v / OCEAN_UNITS_PER_METER)),
            room_light: self.room_lights.active(),
            eye: [position[0], position[2]],
            seconds: f64::from(seconds),
        });
        r.prepare_wind_spray(device, queue, encoder, spray_on, spray_sea);
        r.prepare_vehicle_spray(device, queue, encoder, Some(vehicle_wake::SprayView { slot: index, eye: Vec3::from_array(position),
            forward: camera.forward(), under: camera_underwater, room_light: self.room_lights.active() }));
        let Some(mut frame) = frames[index] else { return };
        frame.camera_underwater = f32::from(camera_underwater);
        r.post = Some(PostView {
            slot: index,
            plane,
            frame,
            params: UnderwaterParams {
                cam_world: still.inverse_view,
                cam_pos: position,
                lens_distance: still.near,
                proj: [p[0][0], p[1][1], still.near, still.far],
                // WP7 Underwater.js:73,76; torch remains disabled by LocalLightParams.
                shafts: self.settings.tidewater.shafts_strength * (1.0 - self.settings.tidewater.ice_cover()),
                band: 9.0,
                enabled: 1.0,
                torch_beam: 3.0,
                has_shafts: 0.0,
                ice_light: ice_light(self.settings.tidewater.frozen),
                tonemap: 0.0,
                history: 1.0,
                lamps: DiveLampParams::zeroed(),
                murk: 0.0,
                noise_frame: 0.0,
                dither: 0.0,
                _pad: 0.0,
                fish: Zeroable::zeroed(),
                coral: Zeroable::zeroed(),
                shimmer: [0.0; 4],
            },
            cam_h,
            submerged,
        });
        r.prepare_snow(device, queue, ab, self.settings.tidewater.snow_color, self.settings.tidewater.snow_density, self.settings.tidewater.depth_darkening);
    }
}

impl OceanGpu {
    /// Bind after prepare_tidewater has encoded the camera pool's producers.
    /// None means no valid lighting for the current prepared view; callers must
    /// bypass the hooks (including when retaining cached bind groups).
    pub fn tidewater_lighting(&self) -> Option<TidewaterLighting<'_>> {
        if self.backend() != 4 || self.settings.tidewater.ab & AB_NO_LIGHTING != 0 { return None; }
        let r = self.tidewater.as_ref().filter(|r| r.lighting_wanted)?;
        r.pipelines.lighting.as_ref()?;
        r.res.lighting.as_ref()?.accessor(&r.res.sea_noise)
    }

    /// WaterCull currently has one depth limit for every pool. Conservatively
    /// take the largest limit, including the unhinted reference, rather than
    /// accidentally hiding a clearer hinted pool's bed.
    pub fn tidewater_surface_cull_depth(&self) -> f32 {
        let base = self.settings.surface_cull_depth();
        if self.backend() != 4 || !self.settings.tidewater.source_hints { return base; }
        self.promoted_surfaces.iter().fold(base, |depth, pool| {
            let medium = pool_medium(&self.settings, &pool.descriptor, false);
            depth.max(super::tidewater_cull_depth(least_extinction(medium), crest_metres(&self.settings)))
        })
    }

    /// Tidewater's underwater composite will run after the water this frame
    /// (the same gate as `tidewater_underwater`): the frame needs its scene copy.
    pub fn tidewater_post_ready(&self) -> bool {
        self.tidewater_medium_ready() && !self.lake_over_eye
            && self.settings.tidewater.ab & AB_NO_WATERLINE == 0
            && self.tidewater.as_ref().is_some_and(|r| {
                r.post.as_ref().is_some_and(|post| {
                    (post.submerged || post.cam_h.unwrap_or(post.params.cam_pos[1]) < POST_REACH_M)
                        && r.slots[post.slot].as_ref().is_some_and(|s| s.ready)
                })
            })
    }

    /// How deep (metres, negative above) the eye was under the waves at the last query, over the camera's pool.
    pub fn tidewater_eye_depth(&self) -> Option<f32> {
        Some(-self.tidewater.as_ref()?.post.as_ref()?.cam_h?)
    }

    pub(super) fn trim_tidewater_effects(&mut self) {
        if let Some(r) = self.tidewater.as_mut() {
            r.effects.trim(self.settings.tidewater.ab);
        }
    }

    /// Receivers (WP11/WP12) ask for the caustic and light-map producers while
    /// they bind them; nothing is encoded otherwise.
    #[allow(dead_code)]
    pub fn set_tidewater_lighting_wanted(&mut self, wanted: bool) {
        if let Some(r) = self.tidewater.as_mut() { r.lighting_wanted = wanted; }
    }

    /// Queue actual blade centreline points into the existing WaterQuery dispatch.
    /// Use the last completed matching triplet to classify the whole blade, so
    /// its core and glow agree regardless of camera-facing billboard extents.
    pub fn tidewater_saber_water_split(
        &mut self, blades: &[crate::renderer::CloudForegroundBlade],
        volumes: &[super::WaterVolume], eye: [f32; 3],
    ) -> Vec<(crate::renderer::CloudForegroundBlade, bool)> {
        use water_query::{MAX_SABER_BLADES, SABER_PROBES};
        // 1x the effective shared wave-height setting, including the map
        // authoring multiplier and the same energy clamp as the FFT controls.
        let fallback = TidewaterSettings::reference_waves().height
            * self.settings.tidewater.resolved(&self.settings).local_scale.sqrt() as f32
            * OCEAN_UNITS_PER_METER;
        let Some(r) = self.tidewater.as_mut() else { return Vec::new(); };
        let start = r.query.begin_saber_queries();
        if blades.is_empty() || volumes.is_empty() { return Vec::new(); }
        let mut candidates = Vec::new();
        for &blade in blades {
            let a = Vec3::from_array(blade.start);
            let b = Vec3::from_array(blade.end);
            if !a.is_finite() || !b.is_finite() { continue; }
            let points = [a, (a + b) * 0.5, b];
            let xz = points.map(|p| [p.x / OCEAN_UNITS_PER_METER, p.z / OCEAN_UNITS_PER_METER]);
            // The query surface is relative to sea level 0. Every pool shares
            // that displacement; compare against each pool's own authored plane.
            let eligible = |v: &super::WaterVolume| points.iter().all(|p|
                p.x >= v.minimum[0] && p.x <= v.maximum[0]
                && p.z >= v.minimum[2] && p.z <= v.maximum[2]
                && p.y >= v.minimum[1]);
            // Only the ambiguous band around the original water plane needs
            // a wave query. The whole-blade rule means a tip above the upper
            // bound keeps the blade dry; a blade below the lower bound is wet.
            let top = a.y.max(b.y);
            let definitely_wet = volumes.iter().any(|v| eligible(v)
                && top < v.maximum[1] - fallback);
            let in_wave_band = |v: &super::WaterVolume| eligible(v)
                && top >= v.maximum[1] - fallback
                && top <= v.maximum[1] + fallback;
            let near = !definitely_wet && volumes.iter().any(in_wave_band);
            let heights = if near { r.query.saber_heights(f64::from(r.time), xz) } else { None };
            let submerged = definitely_wet || (near && volumes.iter().any(|v| in_wave_band(v)
                && points.iter().enumerate().all(|(i, p)| p.y < v.maximum[1]
                    + heights.map_or(fallback, |h| h[i] * OCEAN_UNITS_PER_METER))));
            let distance = (points[1] - Vec3::from_array(eye)).length_squared();
            candidates.push((blade, submerged, near, distance, xz));
        }
        // The local/nearest sabers win if a crowded multiplayer scene uses
        // more than the 21 triplets available in the existing 64-slot buffer.
        candidates.sort_by(|a, b| a.3.total_cmp(&b.3));
        if let Some(start) = start {
            for (i, entry) in candidates.iter().filter(|entry| entry.2).take(MAX_SABER_BLADES).enumerate() {
                r.query.set_saber_points(start + i * SABER_PROBES, entry.4);
            }
        }
        candidates.into_iter().map(|(blade, submerged, ..)| (blade, submerged)).collect()
    }

    /// The camera query as the host's eye wave probe: the surface over the eye
    /// above the pool plane, JKA units. The field is one sea for every pool.
    pub(super) fn tidewater_eye_sample(&self, slot: usize) -> Option<super::eye_wave::EyeWaveSample> {
        let (height, eye_xz, time) = self.tidewater.as_ref()?.eye_sample?;
        let offset = height * OCEAN_UNITS_PER_METER;
        Some(super::eye_wave::EyeWaveSample { slot, height: offset, eye_xz, time })
    }

    pub(super) fn tidewater_fishing_sample(&self,q:super::FishingWaveRequest,slot:usize)->Option<super::FishingWaveSample>{
        let r=self.tidewater.as_ref()?;
        let query=&r.query;
        let i=query.slots.get("local_fishing")?.start;
        if !query.cpu_valid || !(0.0..=0.3).contains(&(f64::from(r.time)-query.result_time)){return None;}
        let p=query.result_inputs[i];
        if p[2].to_bits()!=q.cast || p[3]!=slot as f32+1.0{return None;}
        let v=query.get(i)?;
        if !v.height.is_finite() || !v.nx.is_finite() || !v.nz.is_finite(){return None;}
        let ny=(1.0-v.nx*v.nx-v.nz*v.nz).max(0.0).sqrt();
        // Same space as the eye sample: the Tidewater frame is pool-relative
        // (seaLevel stays 0), so the height is already above the plane.
        Some(super::FishingWaveSample{request:q,xz:[p[0]*OCEAN_UNITS_PER_METER,p[1]*OCEAN_UNITS_PER_METER],
            offset:v.height*OCEAN_UNITS_PER_METER,normal:[v.nx,ny,v.nz],time:query.result_time as f32})
    }

    /// PostFX.js medium pass and Underwater composite, on the resolved scene
    /// before upscaling: the water mask (when the lens can reach the surface),
    /// the medium per pixel, then the waterline with Tidewater's own medium
    /// below it. False when the lens is in air or Tidewater cannot run it.
    #[allow(clippy::too_many_arguments)]
    pub fn tidewater_underwater(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        scene: &wgpu::TextureView,
        format: wgpu::TextureFormat,
        depth: &wgpu::TextureView,
        size: (u32, u32),
        haze: Option<(&mut AirHaze, HazeInput<'_>)>,
        // Share of the final post's own tonemap (1 = full): the lens tonemap makes up the rest.
        post_tonemap: f32,
    ) -> bool {
        let ab = self.settings.tidewater.ab;
        let tonemap = self.settings.tidewater.underwater_tonemap * (1.0 - post_tonemap.clamp(0.0, 1.0));
        // r_waterFrozen: the cover diffuses the sun, no beams (the pass is skipped at full cover).
        let shafts_strength = self.settings.tidewater.shafts_strength * (1.0 - self.settings.tidewater.ice_cover());
        let Some(r) = self.tidewater.as_mut() else { return false };
        r.effects.trim(ab);
        let Some(post) = r.post.as_ref().filter(|_| !self.lake_over_eye) else { return false };
        if format != r.pipelines.format || !r.slots[post.slot].as_ref().is_some_and(|s| s.ready) { return false; }
        // Bit 8, or the lens is all air, or there is no waterline: haze alone (WP14).
        if ab & AB_NO_WATERLINE != 0 || r.pipelines.underwater.is_none() || !r.pipelines.effects.medium_available()
            || !(post.submerged || post.cam_h.unwrap_or(post.params.cam_pos[1]) < POST_REACH_M)
        {
            if let (Some((air, input)), Some(view)) = (haze, r.haze_view()) {
                air.draw(device, queue, encoder, view, scene, depth, size, None, input);
            }
            return false;
        }
        let key = (size.0.max(1), size.1.max(1), r.pipelines.samples, format);
        if r.targets.as_ref().map(|t| t.key) != Some(key) {
            r.targets = Some(UnderwaterTargets::new(device, key));
        }
        let near_surface = post.cam_h.map_or(true, |h| h.abs() < POST_REACH_M);
        post_effects::prepare_post(r, device, size, ab, shafts_strength, self.settings.tidewater.murk);
        let shimmer = post_effects::prepare_shimmer(r, device, size, &self.settings.tidewater, self.source_water_normal.is_some());
        let post = r.post.as_mut().unwrap();
        post.params.tonemap = tonemap;
        post.params.shimmer = shimmer;
        post.params.lamps = if self.tidewater_lamp_overlay { self.tidewater_lamps.in_metres(Vec3::Y * post.plane) } else { DiveLampParams::zeroed() };
        queue.write_buffer(&r.underwater_params, 0, bytemuck::bytes_of(&post.params));
        fn color<'v>(
            view: &'v wgpu::TextureView,
            resolve: Option<&'v wgpu::TextureView>,
            load: wgpu::LoadOp<wgpu::Color>,
        ) -> wgpu::RenderPassColorAttachment<'v> {
            wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: resolve,
                ops: wgpu::Operations { load, store: wgpu::StoreOp::Store },
            }
        }
        let clear = wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT);
        fn fullscreen_pass(encoder: &mut wgpu::CommandEncoder, group0: &wgpu::BindGroup, label: &'static str,
            target: &wgpu::TextureView, load: wgpu::LoadOp<wgpu::Color>, pipeline: &wgpu::RenderPipeline, bind: &wgpu::BindGroup) {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some(label),
                color_attachments: &[Some(color(target, None, load))],
                ..Default::default()
            });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, group0, &[]);
            pass.set_bind_group(1, bind, &[]);
            pass.draw(0..3, 0..1);
        }
        use wgpu::BindingResource::TextureView as V;

        // Mask, medium classification and shafts (WP13).
        {
        let r = &*r;
        let (Some(post), Some(u), Some(targets)) = (r.post.as_ref(), r.pipelines.underwater.as_ref(), r.targets.as_ref()) else {
            return false;
        };
        let slot = r.slots[post.slot].as_ref().unwrap();
        // SceneRenderer waterMask: the visible surface, and the side it is seen from.
        {
            let (view, resolve) = match targets.mask_ms.as_ref() {
                Some(ms) => (ms, Some(&targets.mask)),
                None => (&targets.mask, None),
            };
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Tidewater water mask"),
                color_attachments: &[Some(color(if near_surface { view } else { &targets.mask },
                    if near_surface { resolve } else { None }, clear))],
                depth_stencil_attachment: near_surface.then(|| wgpu::RenderPassDepthStencilAttachment {
                    view: depth,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            // Away from the surface the camera's medium decides: a cleared mask.
            if near_surface {
                r.draw_with(&mut pass, &u.mask, super::OceanSlotMask::MAX);
            }
        }
        let res = &r.res;
        let medium_group = group(device, "Tidewater lens medium", &u.medium_layout, &[
            res.query_results.as_entire_binding(), V(&res.displacement.sampled), V(&res.derivatives.sampled),
            res.ocean.as_entire_binding(), res.surface.as_entire_binding(), V(depth), V(&targets.mask),
            r.underwater_params.as_entire_binding(),
        ]);
        let mut fullscreen = |label: &'static str, target: &wgpu::TextureView, load: wgpu::LoadOp<wgpu::Color>,
                              pipeline: &wgpu::RenderPipeline, bind: &wgpu::BindGroup| {
            fullscreen_pass(encoder, &slot.group0, label, target, load, pipeline, bind);
        };
        if !post_effects::encode_medium(device, r, depth, targets, &mut fullscreen) {
            fullscreen("Tidewater lens medium", &targets.medium, clear, &u.medium, &medium_group);
        }
        post_effects::encode_shafts(device, r, depth, targets, &mut fullscreen);
        }

        // WP14 AirHaze after medium/shafts, before the one beauty composite.
        // It writes the existing scene-copy target, which replaces the copy.
        let (medium, copy) = {
            let t = r.targets.as_ref().unwrap();
            (t.medium.clone(), t.copy.clone())
        };
        let hazed = haze.zip(r.haze_view()).is_some_and(|((air, input), view)| air.draw(device, queue, encoder,
            view, scene, depth, size, Some((&medium, &copy)), input));

        let r = &*r;
        let (Some(post), Some(u), Some(targets)) = (r.post.as_ref(), r.pipelines.underwater.as_ref(), r.targets.as_ref()) else {
            return false;
        };
        let slot = r.slots[post.slot].as_ref().unwrap();
        let shimmer = self.source_water_normal.as_ref().filter(|_| post_effects::shimmer_active(r));
        let copy_group = (!hazed || shimmer.is_some()).then(|| group(device, "Tidewater waterline scene copy", &u.copy_layout, &[V(scene)]));
        let mut fullscreen = |label: &'static str, target: &wgpu::TextureView, load: wgpu::LoadOp<wgpu::Color>,
                              pipeline: &wgpu::RenderPipeline, bind: &wgpu::BindGroup| {
            fullscreen_pass(encoder, &slot.group0, label, target, load, pipeline, bind);
        };
        if let Some(copy_group) = copy_group.as_ref().filter(|_| !hazed) {
            fullscreen("Tidewater waterline scene copy", &targets.copy, clear, &u.copy, copy_group);
        }
        post_effects::encode_composite(device, r, depth, targets, scene, &mut fullscreen);
        if let (Some(normals), Some(copy_group)) = (shimmer, &copy_group) {
            fullscreen("Tidewater underwater shimmer scene copy", &targets.copy, clear, &u.copy, copy_group);
            post_effects::encode_shimmer(device, r, depth, targets, scene, normals, &mut fullscreen);
        }
        true
    }
}
