use crate::{excitation::Kind, procedural::Category};

/// Live controls for the room solver and the three soundscape layers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    /// Environmental sound generation only.
    pub enhancements: bool,
    /// Optional acoustic supplements for EAX/Echofield, independently of ambience.
    pub acoustic_enhancements: bool,
    pub master_volume: f32,
    pub emitters: bool,
    pub emitter_density: f32,
    pub emitter_mask: u32,
    pub excitation_mask: u32,
    pub excitation_volume: f32,
    pub terrain: bool,
    pub terrain_range: u32,
    pub terrain_intensity: f32,
    pub reflection_intensity: f32,
    pub early_reflection_window_ms: u32,
    pub per_source_dr: bool,
    pub diffraction: bool,
    pub doppler: bool,
    pub transmission: bool,
    pub air_absorption: bool,
    /// Zero selects weather-derived relative humidity.
    pub humidity: f32,
    pub resample_moving_sources: bool,
    /// Rays cast from each sound (upstream environmentEvaluationRays, 32).
    pub rays: u32,
    pub source_bounces: u32,
    pub listener_bounces: u32,
    /// Each wall a sound goes through costs at least one upstream block (a
    /// JKA wall is far thinner than one); false: a metre of solid is one.
    pub wall_per_crossing: bool,
    /// dB the part of a sound heard through walls loses per unit of
    /// occlusion (about one per wall), on top of upstream's muffling.
    pub wall_loss_db: f32,
    /// Host realism option: the part of a sound's reverb sends that shares
    /// no airspace with the listener reaches them only through the walls, so
    /// it loses `wall_loss_db` per unit of occlusion like the direct sound.
    /// false: upstream (sealed rooms still excite the listener's reverb).
    pub sealed_sends: bool,
    /// Maximum delayed early-reflection voices per sound (main voice excluded).
    pub early_reflection_paths: u32,
    /// Seconds a rerouted direction takes to follow a change (0: at once).
    pub direction_smoothing: f32,
    /// Rays from the listener too, so a way round that needs a bounce near
    /// the listener is found, not left to a sound's ray landing just right.
    pub bridge: bool,
    /// Recheck successful bridge routes as the listener moves.
    pub route_reuse: bool,
    /// Experimental EAP-guided propagation and shared listener bridge cache.
    pub probe_reuse: bool,
    /// A/B: use authored/EAP propagation guidance when EAL data is selected.
    pub eal_guidance: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            enhancements: true,
            acoustic_enhancements: true,
            master_volume: 0.5,
            emitters: true,
            emitter_density: 0.75,
            emitter_mask: ((1 << 15) - 1) & !FAUNA_MASK,
            excitation_mask: (1 << Kind::ALL.len()) - 1,
            excitation_volume: 0.5,
            terrain: true,
            terrain_range: 24,
            terrain_intensity: 0.5,
            reflection_intensity: 0.3,
            early_reflection_window_ms: Self::DEFAULT_EARLY_REFLECTION_MS,
            per_source_dr: false,
            diffraction: true,
            doppler: true,
            transmission: true,
            air_absorption: true,
            humidity: 0.0,
            resample_moving_sources: false,
            rays: 32,
            source_bounces: Self::DEFAULT_SOURCE_BOUNCES,
            listener_bounces: Self::DEFAULT_LISTENER_BOUNCES,
            wall_per_crossing: true,
            wall_loss_db: 60.0,
            sealed_sends: true,
            early_reflection_paths: 1,
            direction_smoothing: 0.2,
            bridge: true,
            route_reuse: false,
            probe_reuse: false,
            eal_guidance: true,
        }
    }
}

impl Settings {
    pub const MAX_EARLY_REFLECTION_PATHS: u32 = 8;
    pub const DEFAULT_EARLY_REFLECTION_MS: u32 = 50;
    pub const MAX_EARLY_REFLECTION_MS: u32 = 250;
    pub const DEFAULT_SOURCE_BOUNCES: u32 = 5;
    pub const MAX_SOURCE_BOUNCES: u32 = 16;
    pub const DEFAULT_LISTENER_BOUNCES: u32 = 2;
    pub const MAX_LISTENER_BOUNCES: u32 = 8;

    pub fn emitter(&self, category: Category) -> bool {
        self.enhancements
            && self.emitters
            && !is_fauna(category)
            && self.emitter_mask & (1 << category as u32) != 0
    }

    pub fn excitation(&self, kind: Kind) -> bool {
        self.enhancements && self.excitation_mask & (1 << kind as u32) != 0
    }
}

/// Birds, insects, frogs and bats are excluded from the DinurdoJK soundscape.
const FAUNA_MASK: u32 = 1 << Category::Bird as u32
    | 1 << Category::Insect as u32
    | 1 << Category::Frog as u32
    | 1 << Category::Bat as u32;

pub(crate) fn is_fauna(category: Category) -> bool {
    matches!(
        category,
        Category::Bird | Category::Insect | Category::Frog | Category::Bat
    )
}
