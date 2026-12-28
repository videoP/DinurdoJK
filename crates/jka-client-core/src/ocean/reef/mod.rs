//! Coral reef settings and the authored coral table (dinurdo-assets.pk4, built by import_corals.py).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    /// r_reef: coral density. 0 is off (the reef is neither prepared nor drawn), 1 the regular density and
    /// `DENSITY_REFERENCE` the density the reef had before this control existed. The reef is prepared at map
    /// load, so the first enable needs a reload; afterwards the value applies live.
    pub density: f32,
    pub min_depth: f32,
    pub max_depth: f32,
    pub max_slope: f32,
    /// r_reefDistance: coral draw distance in metres; 0 (default) is as far as the water clarity lets you see.
    pub distance: f32,
    /// r_impostorSkipLods: 0 uses every LOD, 1 takes corals straight from the full mesh to the impostor,
    /// 2 does the same for misc_model_static MD3s (cgame/static_impostor.rs).
    pub skip_lods: u8,
    pub material_filter: bool,
    pub sand: bool,
    pub rock: bool,
    pub gravel: bool,
    pub dirt: bool,
    pub mud: bool,
    pub other: bool,
}
impl Default for Settings {
    fn default() -> Self { Self { density: 0.0, material_filter: true,
        min_depth: 1.5, max_depth: 30.0, max_slope: 60.0, distance: 0.0, skip_lods: 0,
        sand: true,
        rock: true,
        gravel: true,
        dirt: true,
        mud: true,
        other: false,
    } }
}
impl Settings {
    pub const DENSITY_MAX: f32 = 10.0;
    pub const DISTANCE_MAX: f32 = 400.0;
    /// The slider value that equals the placement rate the reef had before the slider existed.
    pub const DENSITY_REFERENCE: f32 = 5.0;
    /// McCowan breaker index: a wave breaks where the water is about height / 0.78 deep.
    pub const BREAKER_INDEX: f32 = 0.78;
    pub fn enabled(self) -> bool { self.density > 0.0 }
    /// Depth (metres) where a wave of significant height `wave_height` (metres) breaks: the sea state's margin
    /// below the still water, shared by the corals and the reef fish.
    pub fn surf_depth(wave_height: f32) -> f32 {
        if wave_height.is_finite() { wave_height.max(0.0) / Self::BREAKER_INDEX } else { 0.0 }
    }
    /// Shallowest coral for the sea state: r_reefMinDepth below the surf depth of r_blueWaterHeight, so corals stay
    /// out of the surf zone. Calm water keeps r_reefMinDepth.
    pub fn surf_min_depth(self, wave_height: f32) -> f32 {
        self.min_depth + Self::surf_depth(wave_height)
    }
    /// Placement rate relative to that original rate (1 = as dense as it used to be).
    pub fn rate(self) -> f32 { self.density / Self::DENSITY_REFERENCE }
    pub fn permits(self, material: u8) -> bool {
        !self.material_filter || match material {
            8 => self.sand,
            23 => self.rock,
            9 => self.gravel,
            7 => self.dirt,
            17 => self.mud,
            _ => self.other,
        }
    }
    pub fn sanitize(mut self) -> Self {
        self.density = if self.density.is_finite() { self.density.clamp(0.0, Self::DENSITY_MAX) } else { 0.0 };
        self.min_depth = if self.min_depth.is_finite() { self.min_depth.clamp(0.0, 300.0) } else { 1.5 };
        self.max_depth = if self.max_depth.is_finite() { self.max_depth.clamp(self.min_depth, 300.0) } else { 30.0_f32.max(self.min_depth) };
        self.max_slope = if self.max_slope.is_finite() { self.max_slope.clamp(0.0, 90.0) } else { 60.0 };
        self.distance = if self.distance.is_finite() { self.distance.clamp(0.0, Self::DISTANCE_MAX) } else { 0.0 };
        self.skip_lods = self.skip_lods.min(2);
        self
    }
}
pub struct Variant { pub meshes: &'static [usize], pub top: f32, pub radius: f32 }
/// One authored shape. `lod` are distances in radii: the first two switch the three meshes of a variant. The last
/// is unused: the draw range is global (renderer/world/reef.rs: r_reefDistance or water clarity, SIZE_CULL_RADII). `weights` are the relative habitat shares per depth zone.
pub struct Species {
    pub name: &'static str, pub surface: u32, pub scale: [f32; 2], pub sy: [f32; 2], pub sxz: [f32; 2],
    pub lod: &'static [f32], pub align: f32, pub sink: f32, pub weights: [f32; 5], pub variants: &'static [Variant],
}
// The authored corals of Development Docs/Patch20 (Corals.zip, Corals 2.zip), one species per distinct shape.
include!("corals_species.rs");
