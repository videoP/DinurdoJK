//! Tidewater reef controls and generator metadata. Shared across ocean backends.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    pub enabled: bool,
    pub min_depth: f32,
    pub max_depth: f32,
    pub max_slope: f32,
    pub material_filter: bool,
    pub sand: bool,
    pub rock: bool,
    pub gravel: bool,
    pub dirt: bool,
    pub mud: bool,
    pub other: bool,
    pub boulder_density: f32,
    pub lobes_density: f32,
    pub brain_density: f32,
    pub brain_wide_density: f32,
    pub starlet_density: f32,
    pub knobby_density: f32,
    pub pillar_density: f32,
    pub elkhorn_density: f32,
    pub staghorn_density: f32,
    pub finger_density: f32,
    pub fire_density: f32,
    pub plate_density: f32,
    pub rod_density: f32,
    pub whip_density: f32,
    pub fan_density: f32,
    pub plume_density: f32,
    pub lettuce_density: f32,
    pub wall_plate_density: f32,
    pub wire_density: f32,
    pub black_coral_density: f32,
    pub barrel_density: f32,
    pub tube_density: f32,
    pub vase_density: f32,
    pub rope_density: f32,
    pub ear_density: f32,
    pub barrel_deep_density: f32,
    pub fan_deep_density: f32,
}
impl Default for Settings {
    fn default() -> Self { Self { enabled: false, material_filter: true,
        min_depth: 1.5, max_depth: 30.0, max_slope: 60.0,
        sand: true,
        rock: true,
        gravel: true,
        dirt: true,
        mud: true,
        other: false,
        boulder_density: 1.0,
        lobes_density: 1.0,
        brain_density: 1.0,
        brain_wide_density: 1.0,
        starlet_density: 1.0,
        knobby_density: 1.0,
        pillar_density: 1.0,
        elkhorn_density: 1.0,
        staghorn_density: 1.0,
        finger_density: 1.0,
        fire_density: 1.0,
        plate_density: 1.0,
        rod_density: 1.0,
        whip_density: 1.0,
        fan_density: 1.0,
        plume_density: 1.0,
        lettuce_density: 1.0,
        wall_plate_density: 1.0,
        wire_density: 1.0,
        black_coral_density: 1.0,
        barrel_density: 1.0,
        tube_density: 1.0,
        vase_density: 1.0,
        rope_density: 1.0,
        ear_density: 1.0,
        barrel_deep_density: 1.0,
        fan_deep_density: 1.0,
    } }
}
impl Settings {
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
    pub fn densities(self) -> [f32; COUNT] { [self.boulder_density, self.lobes_density, self.brain_density, self.brain_wide_density, self.starlet_density, self.knobby_density, self.pillar_density, self.elkhorn_density, self.staghorn_density, self.finger_density, self.fire_density, self.plate_density, self.rod_density, self.whip_density, self.fan_density, self.plume_density, self.lettuce_density, self.wall_plate_density, self.wire_density, self.black_coral_density, self.barrel_density, self.tube_density, self.vase_density, self.rope_density, self.ear_density, self.barrel_deep_density, self.fan_deep_density] }
    pub fn set_density(&mut self, i: usize, value: f32) {
        let value = if value.is_finite() { value.clamp(0.0, 2.0) } else { 1.0 };
        match i {
            0 => self.boulder_density = value,
            1 => self.lobes_density = value,
            2 => self.brain_density = value,
            3 => self.brain_wide_density = value,
            4 => self.starlet_density = value,
            5 => self.knobby_density = value,
            6 => self.pillar_density = value,
            7 => self.elkhorn_density = value,
            8 => self.staghorn_density = value,
            9 => self.finger_density = value,
            10 => self.fire_density = value,
            11 => self.plate_density = value,
            12 => self.rod_density = value,
            13 => self.whip_density = value,
            14 => self.fan_density = value,
            15 => self.plume_density = value,
            16 => self.lettuce_density = value,
            17 => self.wall_plate_density = value,
            18 => self.wire_density = value,
            19 => self.black_coral_density = value,
            20 => self.barrel_density = value,
            21 => self.tube_density = value,
            22 => self.vase_density = value,
            23 => self.rope_density = value,
            24 => self.ear_density = value,
            25 => self.barrel_deep_density = value,
            26 => self.fan_deep_density = value,
            _ => {},
        }
    }
    pub fn sanitize(mut self) -> Self {
        self.min_depth = if self.min_depth.is_finite() { self.min_depth.clamp(0.0, 300.0) } else { 1.5 };
        self.max_depth = if self.max_depth.is_finite() { self.max_depth.clamp(self.min_depth, 300.0) } else { 30.0_f32.max(self.min_depth) };
        self.max_slope = if self.max_slope.is_finite() { self.max_slope.clamp(0.0, 90.0) } else { 60.0 };
        for (i, d) in self.densities().into_iter().enumerate() { self.set_density(i, d); } self }
}
pub const COUNT: usize = 27;
pub const LABELS: [&str; COUNT] = ["Star coral boulders", "Lobed star coral", "Brain coral", "Wide-groove brain coral", "Starlet coral", "Mustard hill coral", "Pillar coral", "Elkhorn coral", "Staghorn coral", "Finger coral", "Fire coral", "Plate coral", "Sea rods", "Sea whips", "Sea fans", "Sea plumes", "Lettuce coral", "Wall plates", "Wire coral", "Black coral", "Barrel sponges", "Tube sponges", "Vase sponges", "Rope sponges", "Elephant ear sponges", "Deep barrel sponges", "Deep sea fans"];
pub const CVARS: [&str; COUNT] = ["r_reefBoulderDensity", "r_reefLobesDensity", "r_reefBrainDensity", "r_reefBrainWideDensity", "r_reefStarletDensity", "r_reefKnobbyDensity", "r_reefPillarDensity", "r_reefElkhornDensity", "r_reefStaghornDensity", "r_reefFingerDensity", "r_reefFireDensity", "r_reefPlateDensity", "r_reefRodDensity", "r_reefWhipDensity", "r_reefFanDensity", "r_reefPlumeDensity", "r_reefLettuceDensity", "r_reefWallPlateDensity", "r_reefWireDensity", "r_reefBlackCoralDensity", "r_reefBarrelDensity", "r_reefTubeDensity", "r_reefVaseDensity", "r_reefRopeDensity", "r_reefEarDensity", "r_reefBarrelDeepDensity", "r_reefFanDeepDensity"];
pub(crate) struct Variant { pub meshes: &'static [usize], pub top: f32, pub radius: f32 }
pub(crate) struct Species {
    pub name: &'static str, pub surface: u32, pub scale: [f32; 2], pub sy: [f32; 2], pub sxz: [f32; 2],
    pub lod: &'static [f32], pub align: f32, pub sink: f32, pub flex: f32,
    pub colors1: &'static [u32], pub colors2: &'static [u32], pub weights: [f32; 5], pub variants: &'static [Variant],
}
include!("species.rs");
