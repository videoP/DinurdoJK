//! Bloodlust. The mesh and the optional Burning Man flames follow the same
//! game clock. A player first seen mid-Rage skips the ignition.
use glam::Vec3;

use super::force_vitals::{stutter, ForceVitals};
use super::{ghoul2_model_scale, PlayerPresenter, FP_RAGE};
use crate::cgame::PresentedEntity;
use crate::ninja_fire_debug::{PlayerEffect, PlayerLayer, PlayerPose};
use crate::renderer::DynamicModelSurface;

const BEAT_MS: f32 = 600.0;
const RELEASE_MS: f32 = 300.0;
/// The two contractions of a beat are over: a jolt may start the next one early.
const REFRACTORY_MS: f32 = 280.0;
const RAGE_FIRE_ID: u64 = 0x5241_4745_0000_0000;
const MAX_FLAMES: usize = 2;

pub(super) struct RagePulse {
    last: i32,
    active: bool,
    elapsed: f32,
    /// How far the power has failed. Kept while the veins fade out.
    failing: f32,
    /// The jolt that last started a beat.
    jolted: Option<i32>,
}

impl RagePulse {
    fn settled(now: i32, active: bool, entity: u16) -> Self {
        let phase = now.wrapping_add(137 * i32::from(entity)).rem_euclid(BEAT_MS as i32);
        Self { last: now, active, elapsed: BEAT_MS + phase as f32, failing: 0.0, jolted: None }
    }

    fn advance(&mut self, now: i32, active: bool, entity: u16, vitals: Option<&ForceVitals>) -> Option<f32> {
        let delta = now.wrapping_sub(self.last);
        if !(0..=500).contains(&delta) {
            *self = Self::settled(now, active, entity);
        } else {
            // Pain drives the heart. As the rage burns out it tires.
            let rate = vitals.filter(|_| active)
                .map_or(1.0, |vitals| 1.0 + 0.5 * vitals.strain() - 0.4 * vitals.wear(FP_RAGE));
            self.elapsed = if self.active == active { self.elapsed + delta as f32 * rate } else { 0.0 };
            self.last = now;
            self.active = active;
        }
        if let Some(vitals) = vitals.filter(|_| active) {
            self.failing = vitals.wear(FP_RAGE);
            if vitals.jolted != self.jolted {
                self.jolted = vitals.jolted;
                let fresh = vitals.jolted.is_some_and(|at| now - at < 200);
                if fresh && self.elapsed >= BEAT_MS && self.elapsed % BEAT_MS >= REFRACTORY_MS {
                    self.elapsed = BEAT_MS;
                }
            }
        }
        // force_rage.slang: first beat, repeating beat, then release.
        if active {
            let ms = if self.elapsed < BEAT_MS { self.elapsed } else { BEAT_MS + self.elapsed % BEAT_MS };
            Some(ms * 0.001)
        } else {
            (self.elapsed < RELEASE_MS).then_some(1.5 + self.elapsed * 0.001)
        }
    }
}

impl PlayerPresenter {
    pub(super) fn rage_time(&mut self, entity: &PresentedEntity, now: i32) -> Option<f32> {
        if self.force_rage_style == 0 { return None; }
        let active = entity.state.field_i32("forcePowersActive").unwrap_or(0) & (1 << FP_RAGE) != 0;
        self.rage_pulses.entry(entity.number)
            .or_insert_with(|| RagePulse::settled(now, active, entity.number))
            .advance(now, active, entity.number, self.force_vitals.get(&entity.number))
    }

    pub(super) fn append_rage_shell(
        &self, entity: &PresentedEntity, chest: Vec3, age: f32, draws: &mut Vec<DynamicModelSurface>,
    ) {
        // Negative w selects Rage. The integer tag: 1 for cutouts, 2 * how far the
        // power has failed (0 to 15), 32 * Force being spent (0 to 7), 256 * scale in
        // steps of 2 percent.
        let scale = (ghoul2_model_scale(entity) * 50.0).round();
        let flare = self.force_vitals.get(&entity.number).map_or(0.0, |vitals| (vitals.flare() * 7.0).round());
        let failing = self.rage_pulses.get(&entity.number).map_or(0.0, |pulse| (pulse.failing * 15.0).round());
        Self::append_energy_shell(draws, |cutout| {
            let tag = 256.0 * scale + 32.0 * flare + 2.0 * failing + f32::from(u8::from(cutout));
            [chest.x, chest.y, chest.z, -(2.0 * tag + age)]
        });
    }

    /// Bound the number of simultaneous fluid fields. Distant players only
    /// need the mesh effect. Do the joint lookups after the distance check.
    pub(super) fn rage_flame(
        &mut self, entity: u16, distance_sq: f32, age: f32, pose: impl FnOnce(u64) -> PlayerPose,
    ) -> Option<Vec3> {
        // A first-person body can still be submitted for a portal. The
        // camera-facing flame plane must never fill the main view.
        if !jka_ninja::INCLUDED || distance_sq <= 32.0 * 32.0 || distance_sq >= 768.0 * 768.0 {
            return None;
        }
        let vitals = self.force_vitals.get(&entity);
        // Water puts the flames out. The veins stay.
        if vitals.is_some_and(ForceVitals::submerged) { return None; }
        let fuel = vitals.map_or(1.0, |vitals| {
            let sputter = 0.35 + 0.65 * stutter(self.stage_time_ms, entity);
            (1.0 - vitals.wear(FP_RAGE) * sputter) * (1.0 + 0.35 * vitals.surge().max(vitals.strain()))
        });
        let index = self.rage_flames.partition_point(|(d, _)| *d <= distance_sq);
        if index >= MAX_FLAMES { return None; }
        let mut pose = pose(RAGE_FIRE_ID | u64::from(entity));
        pose.suppress_wind = true;
        pose.emitting = age < 1.5;
        let phase = age % 0.6;
        let pulse = |peak: f32| (-((phase - peak) / 0.060).powi(2)).exp();
        let strength = if pose.emitting {
            0.54 + 0.46 * pulse(0.08) + 0.29 * pulse(0.24)
        } else {
            0.54 * (1.0 - (age - 1.5) / 0.3)
        };
        let distance = distance_sq.sqrt();
        let fade = ((distance - 32.0) / 24.0).min((768.0 - distance) / 128.0).min(1.0);
        let layer = PlayerLayer {
            effect: PlayerEffect::Bloodlust, pose, ignite_seconds: 0.0, strength: strength * fade * fuel,
        };
        if self.rage_flames.len() == MAX_FLAMES { self.rage_flames.pop(); }
        self.rage_flames.insert(index, (distance_sq, layer));
        pose.joints[6] // spine_05 / thoracic in burning_man_pose
    }

    pub fn rage_fire_layers(&self, time: i32) -> impl Iterator<Item = PlayerLayer> + '_ {
        self.rage_flames.iter().filter(move |(_, layer)| layer.pose.time_ms == time).map(|(_, layer)| *layer)
    }
}
