//! `cg_forceAbsorbStyle` 1 to 3: Force Absorb while it is held, and what happens
//! when someone uses the Force on its holder: push, pull, grip, lightning or drain.
//! That Force rushes from the caster's side into the chest, and a ripple runs back
//! out over the body (models/djk_shared/force_absorb.slang). A pull first tears the
//! light out toward the caster, then Absorb snaps it back.
//!
//! WP_AbsorbConversion (w_force.c) sends PDSOUND_ABSORBHIT for all five powers. It
//! names the holder, not the caster or the power. The caster is whoever is using
//! one of them while facing the holder. Without one, the streams come from all sides.
use glam::Vec3;

use super::effects::{force_shockwave_motion, FORCE_SHOCKWAVE_LIFETIME_MS};
use super::force_grip::{wisp_surface, WISP_PROFILE};
use super::force_protect::render_axes;
use super::force_vitals::SURGE_MS;
use super::{angles_to_axis, ghoul2_model_scale, PlayerPresenter, FP_ABSORB, FP_GRIP, PW_DISINT_4};
use crate::cgame::PresentedEntity;
use crate::renderer::{DynamicModelSurface, DynamicModelVertex};

/// Above ABSORB_HELD in force_absorb.slang: no hit, the power is only on.
/// Up to 0.97 more tells how far the power has failed.
const ABSORB_HELD_AGE: f32 = 1.01;
const PULSE_MS: i32 = 1000;
const STREAM_MS: f32 = 700.0;
/// The caster's gesture may show up a snapshot after the hit.
const TRACE_MS: i32 = 200;
/// Radius of Force Push and Pull at level 3 (w_force.c).
const FORCE_RANGE: f32 = 1024.0;
const PW_PULL: i32 = 3;
/// Grip, lightning and drain have a bit while they last. Push and pull have none.
const HELD_POWERS: i32 = 1 << FP_GRIP | 1 << 7 | 1 << 13;

#[derive(Clone, Copy)]
struct Hit {
    time: i32,
    /// From the holder to the caster.
    from: Option<Vec3>,
    pull: bool,
}

impl Hit {
    /// How far the shell leans toward the caster, 0..1.
    fn lean(&self, age: f32) -> f32 {
        if self.pull { smooth(age / 0.16) * (1.0 - smooth((age - 0.20) / 0.35)) } else { 1.0 - smooth(age / 0.55) }
    }
}

/// What one player has absorbed lately. The server reports sustained powers every
/// 400 ms, so two pulses overlap.
#[derive(Default)]
pub(in crate::cgame) struct AbsorbedForce {
    /// Newest first.
    hits: [Option<Hit>; 2],
    charge: f32,
    charged: i32,
}

impl AbsorbedForce {
    pub(super) fn strike(&mut self, time: i32) {
        self.charge = (self.charge(time) + 0.4).min(1.0);
        self.charged = time;
        self.hits = [Some(Hit { time, from: None, pull: false }), self.hits[0]];
    }

    /// 0.4 after one push, 1 under steady lightning.
    fn charge(&self, now: i32) -> f32 {
        self.charge * (-(now - self.charged).max(0) as f32 / 1200.0).exp()
    }

    fn live(&self, now: i32) -> impl Iterator<Item = Hit> + '_ {
        self.hits.iter().flatten().copied().filter(move |hit| (0..PULSE_MS).contains(&(now - hit.time)))
    }
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Ribbons of light that rush into `chest`. Everything is in render axes.
#[allow(clippy::too_many_arguments)]
fn streams(
    entity: u16, eye: Vec3, chest: Vec3, from: Option<Vec3>, pull: bool, scale: f32, age: f32, charge: f32,
) -> DynamicModelSurface {
    const STEPS: usize = 18;
    let count = 8 + (6.0 * charge).round() as usize;
    let mut vertices = Vec::with_capacity(count * (STEPS + 1) * WISP_PROFILE.len());
    let mut indices = Vec::with_capacity(count * STEPS * (WISP_PROFILE.len() - 1) * 12);
    for strand in 0..count {
        let share = (strand as f32 + 0.5) / count as f32;
        let turn = strand as f32 * 2.399_963 + f32::from(entity);
        let age = age - 0.12 * (strand as f32 * 0.618_034).fract();
        // 0 is the caster's end, 1 the chest.
        let (tail, head) = if pull {
            // Torn out of the chest, held taut, snapped back.
            (1.0 - 0.95 * smooth(age / 0.16) * (1.0 - smooth((age - 0.24) / 0.26)), 1.0)
        } else {
            // The head races ahead, the tail is swallowed after it.
            (smooth((age - 0.14) / 0.40), 1.0 - (1.0 - (age / 0.38).clamp(0.0, 1.0)).powi(2))
        };
        if head - tail < 0.02 { continue; }
        let (toward, reach, spread) = match from {
            // Out of the caster's direction, in a cone that closes on the chest.
            Some(from) => (from.normalize_or(Vec3::Y), (from.length() - 14.0).clamp(24.0, 140.0), 8.0 + 26.0 * share),
            None => {
                let height = 1.0 - 2.0 * share;
                let around = (1.0 - height * height).max(0.0).sqrt();
                (Vec3::new(around * turn.cos(), height, around * turn.sin()), 64.0, 12.0)
            }
        };
        let (right, up) = toward.any_orthonormal_pair();
        let point = |u: f32| {
            let theta = turn + 3.4 * u + 2.5 * age;
            let radius = spread * (1.0 - u).powf(0.7) * (1.0 + 0.18 * (9.0 * u + turn).sin());
            chest + scale * (toward * (reach * (1.0 - u)) + (right * theta.cos() + up * theta.sin()) * radius)
        };
        let points: [Vec3; STEPS + 1] = std::array::from_fn(|i| point(tail + (head - tail) * i as f32 / STEPS as f32));
        for (step, &place) in points.iter().enumerate() {
            let v = step as f32 / STEPS as f32;
            let along = points[(step + 1).min(STEPS)] - points[step.saturating_sub(1)];
            let normal = (eye - place).normalize_or_zero();
            let taper = (4.0 * v * (1.0 - v)).sqrt() * (0.35 + 0.65 * v);
            let width = normal.cross(along).normalize_or_zero() * (scale * taper * (1.9 + 1.3 * charge));
            for (lane, (offset, intensity)) in WISP_PROFILE.into_iter().enumerate() {
                let i = vertices.len() as u32;
                let hot = intensity * intensity * (0.25 + 0.55 * v);
                vertices.push(DynamicModelVertex {
                    position: (place + width * offset).to_array(),
                    normal: normal.to_array(),
                    uv: [0.5; 2],
                    color: [0.03 + hot, 0.24 + 0.9 * hot, 1.0, taper * intensity],
                    depth_hack: 0.0,
                    water_wetness: 0.0,
                    foliage_wind: 0.0,
                });
                if step > 0 && lane > 0 {
                    let j = i - WISP_PROFILE.len() as u32;
                    // Both windings for the back-face culled model pipeline.
                    indices.extend([j - 1, j, i, j - 1, i, i - 1, i, j, j - 1, i - 1, i, j - 1]);
                }
            }
        }
    }
    wisp_surface(entity, vertices, indices)
}

fn absorbing(entity: &PresentedEntity) -> bool {
    entity.state.field_i32("forcePowersActive").unwrap_or(0) & (1 << FP_ABSORB) != 0
}

impl PlayerPresenter {
    /// Finds who used the Force behind fresh hits, once the casters of this frame are known.
    pub(super) fn trace_absorbed_force(
        &mut self, entities: &[PresentedEntity], followed: Option<&PresentedEntity>, now: i32,
    ) {
        self.absorbed_force.retain(|_, absorbed| (0..5000).contains(&(now - absorbed.charged)));
        for (holder, absorbed) in &mut self.absorbed_force {
            let Some(hit) = absorbed.hits[0].as_mut()
                .filter(|hit| hit.from.is_none() && now - hit.time <= TRACE_MS) else { continue };
            let everyone = || entities.iter().chain(followed);
            let Some(place) = everyone().filter(|entity| entity.number == *holder).last() else { continue };
            let place = Vec3::from_array(place.origin);
            let caster = everyone().filter(|entity| entity.number != *holder).filter_map(|entity| {
                let field = |name| entity.state.field_i32(name).unwrap_or(0);
                let holding = field("forcePowersActive") & HELD_POWERS != 0;
                // ForceThrow marks the caster with PW_DISINT_4, and a pull with PW_PULL too.
                let marked = !holding && field("powerups") & (1 << PW_DISINT_4) != 0;
                let threw = self.force_vitals.get(&entity.number).and_then(|vitals| vitals.threw(now))
                    .or_else(|| marked.then(|| field("powerups") & (1 << PW_PULL) != 0));
                if !holding && threw.is_none() { return None; }
                let gap = Vec3::from_array(entity.origin) - place;
                let distance = gap.length();
                if !(1.0..=FORCE_RANGE).contains(&distance) { return None; }
                let aim = Vec3::from_array(angles_to_axis(entity.angles)[0]).dot(-gap / distance);
                (aim > 0.5).then_some((aim - distance / FORCE_RANGE, gap, threw == Some(true)))
            }).max_by(|a, b| a.0.total_cmp(&b.0));
            if let Some((_, gap, pull)) = caster { (hit.from, hit.pull) = (Some(gap), pull); }
        }
    }

    /// `visible`: the player is really on screen, not only in mirrors or half cloaked.
    pub(super) fn append_absorb_shell(
        &mut self, entity: &PresentedEntity, render_origin: [f32; 3], time: i32, visible: bool,
        draws: &mut Vec<DynamicModelSurface>,
    ) {
        let style = self.force_absorb_style;
        if style == 0 { return; }
        let held = self.show_held_absorb && absorbing(entity);
        let absorbed = self.absorbed_force.get(&entity.number);
        let charge = absorbed.map_or(0.0, |absorbed| absorbed.charge(time));
        let hits: Vec<Hit> = absorbed.map_or_else(Vec::new, |absorbed| absorbed.live(time).collect());
        // Your own spending always shows. Others would learn from it that Absorb is on,
        // which the stock game keeps to itself without cg_alwaysShowAbsorb.
        let surge = self.force_vitals.get(&entity.number)
            .filter(|vitals| held || vitals.own() && absorbing(entity))
            .and_then(|vitals| vitals.latest_surge().map(|surge| (surge, 1.0 - vitals.surge())));
        if hits.is_empty() && !held && surge.is_none() { return; }
        // All parts of the model, including independently drawn cloth, converge on the chest.
        let scale = ghoul2_model_scale(entity);
        let chest = Vec3::from_array(render_origin) + Vec3::Z * (10.0 * scale);
        // force_absorb.slang decodes the scale in network percent. Protect's
        // fourth lane is always <= 1, while every Absorb style starts above 1.
        let packed = 64 * (scale * 100.0).round() as i32 + style;
        let mut layer = |centre: Vec3, spent: i32, age: f32| {
            let centre = render_axes(centre);
            Self::append_energy_shell(draws, |cutout| {
                let tag = 2.0 * (packed + 4 * i32::from(cutout) + spent) as f32;
                [centre.x, centre.y, centre.z, tag + age]
            });
        };
        if held {
            // Absorb stops no blades: a wound tears the held shield for a moment.
            let failing = self.force_vitals.get(&entity.number).map_or(0.0, |vitals| vitals.unstable(FP_ABSORB));
            layer(chest, 0, ABSORB_HELD_AGE + 0.97 * failing);
        }
        // A hit is a second layer over the held shield. It closes in on the struck
        // side first, and is dragged from there to the chest.
        for hit in &hits {
            let age = (time - hit.time) as f32 * 0.001;
            let side = hit.from.map_or(Vec3::ZERO, |from| from.normalize_or_zero());
            layer(chest + side * (14.0 * scale * hit.lean(age)), 0, age);
        }

        // Force the player spends runs out over the body: up from the feet in a jump,
        // out of the chest for everything else.
        if let Some((surge, age)) = surge {
            let from = if surge.rises { chest - Vec3::Z * (34.0 * scale) } else { chest };
            layer(from, 8 + 16 * (surge.power * 3.0).round() as i32, 0.99 * age);
            let glow = 0.55 * surge.power;
            self.append_hit_light(from, age * SURGE_MS, SURGE_MS, 120.0, [0.12 * glow, 0.42 * glow, glow]);
        }

        for (index, hit) in hits.iter().enumerate() {
            let age_ms = (time - hit.time) as f32;
            let side = hit.from.map_or(Vec3::ZERO, |from| from.normalize_or_zero());
            let glow = 0.9 + 0.5 * charge;
            self.append_hit_light(chest + side * (24.0 * scale), age_ms, 520.0, 190.0 + 110.0 * charge,
                [0.12 * glow, 0.42 * glow, glow]);
            if !visible { continue; }
            if let Some(eye) = self.stage_view_position.map(Vec3::from_array).filter(|_| age_ms < STREAM_MS) {
                draws.push(streams(entity.number, eye, render_axes(chest), hit.from.map(render_axes), hit.pull, scale,
                    age_ms * 0.001, charge));
            }
            // The air falls in with it: the wave of Force Pull, larger, on the holder.
            if index == 0 && age_ms < FORCE_SHOCKWAVE_LIFETIME_MS as f32
                && self.japro.render_to_texture_fx != 0 && self.japro.force_push_distortion == 1
            {
                let mut wave = force_shockwave_motion(time - hit.time, true);
                wave[2] *= scale * (1.3 + 0.4 * charge);
                self.cosmetic_draws.push(super::CosmeticDraw {
                    entity_num: entity.number,
                    model: "internal/force_shockwave".into(),
                    origin: chest.to_array(),
                    axis: angles_to_axis([0.0; 3]),
                    rgba: wave,
                    custom_shader: Some("internal/force_shockwave"),
                    skin_pose: None,
                    face_camera: None,
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steady_lightning_charges_up_and_keeps_two_pulses() {
        let mut absorbed = AbsorbedForce::default();
        absorbed.strike(1000);
        assert!((absorbed.charge(1000) - 0.4).abs() < 0.001);
        for time in [1400, 1800, 2200, 2600] { absorbed.strike(time); }
        assert!(absorbed.charge(2600) > 0.95);
        assert_eq!(absorbed.live(2700).count(), 2);
        assert_eq!(absorbed.live(3700).count(), 0);
    }

    #[test]
    fn streams_end_when_swallowed() {
        for pull in [false, true] {
            let at = |age| streams(1, Vec3::X * 200.0, Vec3::ZERO, Some(Vec3::Z * 300.0), pull, 1.0, age, 1.0).indices.len();
            assert!(at(0.2) > 0);
            assert_eq!(at(0.7), 0);
        }
    }
}
