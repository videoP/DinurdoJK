//! Short-lived local contacts in metres. Draw all foam and spray in one batch.
use super::*;
use crate::renderer::DynamicModelAlphaMode;

struct Impact {
    point: Vec3,
    strength: f32,
    age: f32,
    drift: Vec3,
    normal: Vec3,
}

#[derive(Default)]
pub(super) struct Spray {
    impacts: Vec<Impact>,
    pub cooldown: f32,
    pub sound_cooldown: f32,
    pending: Option<crate::weather::wake::WaterSplash>,
    last_fx: Option<Instant>,
}

impl Spray {
    pub fn active(&self) -> bool {
        !self.impacts.is_empty()
    }

    pub fn fight_contact(
        &mut self,
        fish: &Fight,
        previous: Move,
        point: Vec3,
        normal: Vec3,
    ) -> Option<Sound> {
        let breach = previous == Move::Air || fish.action == Move::Air;
        let sprint = fish.action.surface_run();
        let kick = sprint != previous.surface_run();
        if !breach && !kick && self.cooldown > 0.0 {
            return None;
        }
        let thrash = sprint || kick
            || matches!(fish.action, Move::Shake | Move::Circle | Move::Rise)
            || fish.effort > 0.50;
        let splash = |scale| fish_splash(fish.species, fish.kg, scale);
        let strength = if breach {
            splash(if previous == Move::Air { 1.45 } else { 1.03 })
        } else if sprint || kick {
            // Even small fish throw droplets at speed. Keep the trail below
            // the river impulse threshold between the first kick and dive.
            let speed = (horizontal(fish.velocity).length() / 5.0).min(1.0);
            let wash = 0.25 + 0.10 * speed + splash(0.54 * speed);
            if kick { wash * 1.30 } else { wash.min(0.70) }
        } else {
            splash(if thrash { 0.80 } else { 0.26 })
        };
        self.emit(point, strength, fish.velocity, normal);
        self.cooldown = if sprint { 0.09 } else if thrash { 0.16 } else { 0.25 };
        if breach || (thrash && self.sound_cooldown <= 0.0) {
            self.sound_cooldown = if sprint { 0.48 } else { 0.72 };
            return Some(splash_sound(strength));
        }
        None
    }

    pub fn emit(&mut self, point: Vec3, strength: f32, drift: Vec3, normal: Vec3) {
        if self.impacts.len() >= 14 {
            self.impacts.remove(0);
        }
        // Use the same authored EFX as footsteps and water landings.
        // Continuous wash is inexpensive local foam, not a stream of EFX.
        let landing = strength >= 1.25;
        if landing
            || (strength >= 0.46
                && self
                    .last_fx
                    .is_none_or(|t| t.elapsed().as_secs_f32() > 0.38))
        {
            self.pending = Some(crate::weather::wake::WaterSplash {
                position: (point * U).to_array(),
                landing,
            });
            self.last_fx = Some(Instant::now());
        }
        self.impacts.push(Impact {
            point,
            strength: strength.clamp(0.015, 1.5),
            age: 0.0,
            drift: horizontal(drift).clamp_length_max(2.0),
            normal,
        });
    }

    pub fn take_splash(&mut self) -> Option<crate::weather::wake::WaterSplash> {
        self.pending.take()
    }

    pub fn draw(
        &mut self,
        dt: f32,
        eye: Vec3,
        draws: &mut Vec<DynamicModelSurface>,
        wakes: Option<(&mut jka_river::river_ninja::WakeImpacts, i32)>,
    ) {
        self.impacts.retain(|hit| hit.age < 1.2);
        if self.impacts.is_empty() {
            return;
        }
        let mut wakes = wakes;
        let mut vertices = Vec::with_capacity(240 * self.impacts.len());
        let mut indices = Vec::with_capacity(360 * self.impacts.len());
        let mut quad = |points: [Vec3; 4], alpha: f32, color: [f32; 3]| {
            let i = vertices.len() as u32;
            for p in points {
                let mut v = visuals::vertex(p, Vec3::Y, color, false);
                v.color[3] = alpha;
                vertices.push(v);
            }
            indices.extend([i, i + 1, i + 2, i, i + 2, i + 3]);
        };
        for hit in &mut self.impacts {
            let t = hit.age;
            let s = hit.strength;
            if t == 0.0 && s >= 0.72 {
                if let Some((wake, time)) = wakes.as_mut() {
                    wake.push_explosion(
                        scene::jka_position((hit.point * U).to_array()),
                        U * (0.25 + 0.4 * s),
                        125.0 * s,
                        0.45 * U,
                        *time,
                    );
                }
            }
            hit.age += dt.max(0.0001);
            let fade = (1.0 - t / 1.2).powi(2);
            let tilt =
                Quat::from_rotation_arc(Vec3::Y, hit.normal.try_normalize().unwrap_or(Vec3::Y));
            let center = hit.point + Vec3::Y * 0.014;
            // Below a bobber's plop (a tiny fish) the ring itself shrinks and pales.
            let faint = (s / 0.12).min(1.0);
            let r = 0.035 * faint + (0.48 * faint + s * 0.85) * t.sqrt();
            let width = (0.016 + 0.063 * s) * (1.0 - t * 0.68);
            let radial = |i: f32| {
                let a = i * std::f32::consts::TAU / 24.0;
                tilt * Vec3::new(a.cos(), 0.0, a.sin()) * (1.0 + 0.04 * (a * 5.0 + t * 3.0).sin())
            };
            for i in 0..24 {
                let a = radial(i as f32);
                let b = radial((i + 1) as f32);
                let visibility = (0.85 - a.dot(hit.drift) * 0.4).clamp(0.2, 1.0);
                quad(
                    [
                        center + a * r,
                        center + b * r,
                        center + b * (r + width),
                        center + a * (r + width),
                    ],
                    fade * visibility * faint * (0.48 + 0.26 * s),
                    [0.82, 0.94, 1.0],
                );
                // The trough under the crest reads against bright reflected skies.
                let inner = (r - width * 0.68).max(0.0);
                quad(
                    [
                        center + a * inner,
                        center + b * inner,
                        center + b * r,
                        center + a * r,
                    ],
                    fade * visibility * faint * 0.62,
                    [0.06, 0.17, 0.23],
                );
            }
            if s < 0.24 {
                continue;
            }
            for i in 0..(6.0 + 12.0 * s) as usize {
                let a = i as f32 * 2.4 + hit.point.x;
                let launch = Vec3::new(a.cos(), 2.6 + 1.35 * (a * 1.6).sin(), a.sin()) * s.sqrt()
                    + hit.drift * 0.3;
                let p = center + launch * t - Vec3::Y * (4.905 * t * t);
                if p.y < center.y {
                    continue;
                }
                let axis = (launch - Vec3::Y * 9.81 * t).normalize_or_zero();
                let across =
                    axis.cross(eye - p).normalize_or_zero() * (0.011 + 0.018 * s) * fade.sqrt();
                let along = axis * (0.024 + 0.036 * s) * fade.sqrt();
                quad(
                    [p - along, p + across, p + along, p - across],
                    0.9 * fade.sqrt(),
                    [0.86, 0.95, 1.0],
                );
            }
        }
        let mut draw = visuals::surface(
            vertices,
            Arc::new(indices),
            "Fishing spray",
            true,
            self.impacts[0].point,
        );
        draw.alpha_mode = DynamicModelAlphaMode::Blend;
        draws.push(draw);
    }
}

// A single local surface contact follows the fish, separate from grass,
// network entities and player skeletal tracking. The non-entity sentinel
// cannot collide with a live entity slot. A change of cast breaks the trail.
impl Fishing {
    pub(in crate::app) fn surface_actor(&self) -> Option<crate::ocean::interaction::ActorSample> {
        let fish = self.fight.as_ref()?;
        let water = self.water?;
        let below = water.height + self.wave_offset - self.bobber.y;
        if fish.action == Move::Air || below > fish.surface_clearance(water.depth) + 0.10 {
            return None;
        }
        let mut origin = self.bobber * U;
        origin.y = water.height * U + 12.0;
        Some(crate::ocean::interaction::ActorSample {
            id: jka_movement::ENTITY_NONE as u16,
            origin: origin.to_array(),
            head_height: 4.0,
            time_ms: 0,
            continuity: self.cast_id as i32,
            velocity: Some((fish.velocity * U).to_array()),
            grounded: false,
            size: (fish_length_cm(fish.species, fish.kg) / 140.0).clamp(0.02, 1.2),
        })
    }
}
