//! What the vehicle effects (water wake, wingtip vortices) need of the vehicles drawn this frame. The game side fills
//! it (`PlayerPresenter::vehicle_fx_samples`), the renderer consumes it. JKA map units, z up.
use std::sync::Arc;

/// One piece of a vehicle's mesh that meets the water on its own: a wing panel, the cockpit.
#[derive(Debug, Default)]
pub struct HullPart {
    pub vertices: Vec<[f32; 3]>,
    pub triangles: Vec<[u32; 3]>,
    pub mins: [f32; 3],
    pub maxs: [f32; 3],
}

/// A vehicle's mesh in model space, by parts, as its wings last came to rest.
#[derive(Debug, Default)]
pub struct VehicleHull {
    pub parts: Vec<HullPart>,
    pub mins: [f32; 3],
    pub maxs: [f32; 3],
}

#[derive(Clone, Debug)]
pub struct VehicleSample {
    pub id: u16,
    pub hull: Arc<VehicleHull>,
    /// Model axes in the map, scaled as the model is, and its origin.
    pub axis: [[f32; 3]; 3],
    pub origin: [f32; 3],
    /// VH_FIGHTER: it flies, so its wingtips shed vortices.
    pub flies: bool,
    /// Wingtip pairs (left, right) in the map: the model's `*trail` tags, else the ends of its mesh.
    pub tips: Vec<[[f32; 3]; 2]>,
    /// Map units over the ground or water below. None for what does not fly, or far above both.
    pub above_ground: Option<f32>,
    /// Its wings or gear are on their way: `hull` is as they were before, `tips` are where they are now.
    pub moving: bool,
    /// In a trigger_space: no air, so nothing condenses.
    pub airless: bool,
    /// Changes when the vehicle teleports.
    pub continuity: i32,
}

#[derive(Clone, Debug, Default)]
pub struct VehicleFrame {
    pub time_ms: i32,
    pub vehicles: Vec<VehicleSample>,
}

impl VehicleSample {
    pub fn point(&self, p: [f32; 3]) -> [f32; 3] {
        std::array::from_fn(|i| self.origin[i] + (0..3).map(|a| self.axis[a][i] * p[a]).sum::<f32>())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WaterSoundKind { Slam, Breach, Spray }

/// A vehicle heard at the water, reported for as long as it goes on.
#[derive(Clone, Copy, Debug)]
pub struct WaterSound {
    pub vehicle: u16,
    pub kind: WaterSoundKind,
    pub origin: [f32; 3],
    /// Into, out of or over the water (m/s), and the length and breadth of what meets it (m).
    pub speed: f32,
    pub size: [f32; 2],
}

/// The stand-in for a mass, which JKA's vehicles do not have (kg): about a loaded light fighter's.
pub const VEHICLE_MASS_KG: f32 = 10_000.0;
