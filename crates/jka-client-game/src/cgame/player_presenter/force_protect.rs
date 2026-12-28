//! `cg_forceProtectStyle` 1 to 3: a shell surface per body part. Web and Plasma are
//! drawn by models/djk_shared/force_protect.slang, Dune by model_dune_shield.slang.
//! This side keeps how far each player's shell is raised or burnt away, where it
//! was just struck, and when Dune's ghost shows.
//! Force Absorb and Rage share the mesh submission.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use glam::Vec3;
use jka_assets::shader::{VertexDeform, VertexDeforms, VertexWave, Wave, WaveFunc};

use super::force_vitals::{stutter, SURGE_MS};
use super::{ghoul2_model_scale, PlayerPresenter, DEFAULT_PLAYER_MINS, FP_PROTECT};
use crate::cgame::bleeding::FleshWound;
use crate::cgame::PresentedEntity;
use crate::fx::system::{FxLight, FxLightKind};
use crate::renderer::{DynamicModelAlphaMode, DynamicModelSurface, ModelDeform};

const RAISE_MS: f32 = 450.0;
const DROP_MS: f32 = 450.0;
/// Not presented for this long: what happened meanwhile is not replayed.
const UNSEEN_MS: i32 = 500;
/// The absorb event only carries where the server had the player.
const HIT_DISTANCE: f32 = 96.0;
/// Reach of a saber or a kick, with the step into it.
const OPPONENT_DISTANCE: f32 = 128.0;
/// A sound event this close to a located hit is about that same hit.
const SAME_HIT_MS: i32 = 150;
/// A blade resting on the body reports every few frames: one hit, kept alive.
const SAME_PLACE: f32 = 8.0;
const FORGET_HIT_MS: i32 = 2000;
/// A blow lights up its surroundings for this long, near the camera only.
const HIT_LIGHT_MS: f32 = 220.0;
const HIT_LIGHT_DISTANCE: f32 = 1024.0;
const MAX_HIT_LIGHTS: usize = 4;

const STYLE_DUNE: i32 = 3;
/// How far Dune's shell stands off the body: room for the blur and the ghost.
const DUNE_SHELL: f32 = 4.0;
/// DUNE_GHOST in model_dune_shield.slang.
const DUNE_GHOST: f32 = 4.0;
/// At rest the shield shows itself for a moment, once in each such period.
const FLICKER_PERIOD_MS: i32 = 2700;
const FLICKER_MS: f32 = 240.0;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Strike {
    time: i32,
    /// From the player's origin.
    offset: Vec3,
    /// Where the blow pushes.
    push: Vec3,
    power: f32,
    located: bool,
}

pub(in crate::cgame) struct ProtectShell {
    last: i32,
    active: bool,
    /// 0..1 progress through the activation effect.
    raised: f32,
    /// 1 while the power is on, then down to 0 as it burns away.
    strength: f32,
    /// Newest first.
    hits: [Option<Strike>; 2],
    origin: [f32; 3],
    /// Units per second, smoothed.
    velocity: Vec3,
    /// How far the power has failed. Kept while the shell burns away.
    failing: f32,
    /// 1 as the player uses the Force, falling to 0, and how much was spent.
    surge: f32,
    spent: f32,
}

impl ProtectShell {
    fn new(time: i32, active: bool) -> Self {
        Self {
            last: time, active, raised: 1.0, strength: f32::from(u8::from(active)),
            hits: [None; 2], origin: [0.0; 3], velocity: Vec3::ZERO, failing: 0.0, surge: 0.0, spent: 0.0,
        }
    }

    fn advance(&mut self, time: i32, active: bool, origin: [f32; 3]) {
        let elapsed = time - self.last;
        if !(0..=UNSEEN_MS).contains(&elapsed) {
            *self = Self { origin, ..Self::new(time, active) };
            return;
        }
        if active && !self.active {
            self.raised = 0.0;
            self.strength = 1.0;
        } else if active {
            self.raised = (self.raised + elapsed as f32 / RAISE_MS).min(1.0);
        } else {
            self.strength = (self.strength - elapsed as f32 / DROP_MS).max(0.0);
        }
        if elapsed > 0 {
            let seconds = elapsed as f32 * 0.001;
            let moved = (Vec3::from_array(origin) - Vec3::from_array(self.origin)) / seconds;
            // Faster than anything in the game: a teleport.
            self.velocity = if moved.length() > 4000.0 { Vec3::ZERO } else {
                self.velocity.lerp(moved, 1.0 - (-seconds / 0.05).exp())
            };
        }
        self.origin = origin;
        self.last = time;
        self.active = active;
    }

    fn strike(&mut self, new: Strike) {
        if let Some(last) = self.hits[0].as_mut() {
            if !new.located && last.located && (new.time - last.time).abs() <= SAME_HIT_MS { return; }
            let same_blow = !last.located && (new.time - last.time).abs() <= SAME_HIT_MS;
            if same_blow || (new.time - last.time < 400 && new.offset.distance(last.offset) < SAME_PLACE) {
                *last = Strike { power: new.power.max(last.power), ..new };
                return;
            }
        }
        self.hits = [Some(new), self.hits[0]];
    }

    /// The four state lanes of the Web and Plasma shader.
    fn lanes(&self, entity: u16, style: i32, cutout: bool) -> [f32; 4] {
        let since_hit = self.hits[0].map_or(60.0, |hit| ((self.last - hit.time).max(0) as f32 * 0.001).min(60.0));
        // Where the wave of a hit starts: 64 steps of 1.25 units from 32 below the origin.
        let height = self.hits[0].map_or(0, |hit| ((hit.offset.z + 32.0) / 1.25).round().clamp(0.0, 63.0) as i32);
        let packed = i32::from(entity % 32) + 32 * i32::from(cutout) + 64 * style + 256 * height;
        let mood = (self.failing * 31.0).round() + 32.0 * (self.surge * 31.0).round();
        [self.origin[2], 2.0 * packed as f32 + self.raised, 64.0 * mood + since_hit, self.strength]
    }

    /// Render-axis place and packed timing of a hit, as model_dune_shield.slang reads them.
    fn dune_hit(&self, index: usize) -> [f32; 4] {
        let Some(hit) = self.hits[index].filter(|hit| self.last - hit.time < FORGET_HIT_MS) else { return [0.0; 4] };
        let place = render_axes(Vec3::from_array(self.origin) + hit.offset);
        let age = (self.last - hit.time).max(0) as f32;
        [place.x, place.y, place.z, age + 0.98 * hit.power]
    }

    /// The Force the player spends runs up the body like the wave of a hit at the feet.
    /// An older hit makes room for it.
    fn dune_surge(&self) -> Option<[f32; 4]> {
        if self.surge <= 0.0 || self.hits[1].is_some_and(|hit| self.last - hit.time < SAME_HIT_MS) { return None; }
        let feet = render_axes(Vec3::from_array(self.origin) - Vec3::Z * 18.0);
        Some([feet.x, feet.y, feet.z, ((1.0 - self.surge) * SURGE_MS).floor() + 0.98 * self.spent])
    }

    /// The ghost beside the body: only for a moment after a hit, while the shield
    /// comes up or goes down, and in a short flicker now and then.
    fn dune_ghost(&self, entity: u16) -> Vec3 {
        let speed = self.velocity.length();
        let mut burst = 0.0f32;
        let mut push = Vec3::ZERO;
        for hit in self.hits.iter().flatten() {
            let left = hit.power * (-(self.last - hit.time).max(0) as f32 / 130.0).exp();
            burst = burst.max(left);
            push += hit.push * left;
        }
        burst = burst.max(0.7 * (1.0 - self.raised));
        if self.strength < 1.0 { burst = burst.max(0.6); }
        burst = burst.max((0.5 + 0.5 * self.spent) * self.surge).max(0.8 * self.failing * stutter(self.last, entity));
        burst = burst.max(flicker(self.last, entity) * (0.30 + 0.35 * (speed / 250.0).min(1.0)));
        if burst < 0.02 { return Vec3::ZERO; }
        let away = push * 1.5 - self.velocity / 250.0;
        // Standing still and not struck, it slips to the side.
        let away = away.try_normalize().unwrap_or_else(|| {
            let turn = (self.last / FLICKER_PERIOD_MS) as f32 * 2.4 + f32::from(entity);
            Vec3::new(turn.cos(), turn.sin(), 0.0)
        });
        away * (DUNE_GHOST * burst.min(1.0))
    }
}

pub(super) fn render_axes(v: Vec3) -> Vec3 { Vec3::new(v.x, v.z, -v.y) }

/// 0 almost always, one short swell at a different moment of every period.
fn flicker(time: i32, entity: u16) -> f32 {
    let time = time + i32::from(entity) * 617;
    let period = time.div_euclid(FLICKER_PERIOD_MS);
    let start = (period.wrapping_mul(7919) & 0x7ff) as f32;
    let phase = (time.rem_euclid(FLICKER_PERIOD_MS) as f32 - start) / FLICKER_MS;
    if (0.0..1.0).contains(&phase) { (phase * std::f32::consts::PI).sin() } else { 0.0 }
}

/// PDSOUND_PROTECTHIT at `place`: the nearest raised shell takes it.
/// Returns whose it is.
pub(super) fn absorb_hit(shells: &mut HashMap<u16, ProtectShell>, place: [f32; 3], time: i32) -> Option<u16> {
    let others: Vec<_> = shells.values().map(|shell| Vec3::from_array(shell.origin)).collect();
    let (client, shell) = nearest(shells, place)?;
    // The blow itself is not reported. It came from whoever stands closest.
    let origin = Vec3::from_array(shell.origin);
    let toward = others.into_iter().map(|other| other - origin)
        .filter(|gap| (1.0..OPPONENT_DISTANCE).contains(&gap.length()))
        .min_by(|a, b| a.length().total_cmp(&b.length()))
        .map_or(Vec3::ZERO, |gap| Vec3::new(gap.x, gap.y, 0.0).normalize_or_zero());
    shell.strike(Strike {
        time, offset: toward * 9.0 + Vec3::new(0.0, 0.0, 12.0), push: -toward, power: 0.75, located: false,
    });
    Some(client)
}

/// A saber, blaster or disruptor hit, which names its victim and the exact place.
/// Returns the victim if a shell took it.
pub(super) fn strike(shells: &mut HashMap<u16, ProtectShell>, wound: &FleshWound, time: i32) -> Option<u16> {
    let (client, shell) = match wound.victim {
        Some(victim) => (victim, shells.get_mut(&victim).filter(|shell| shell.active)?),
        None => nearest(shells, wound.origin)?,
    };
    // The event is from the server's moment: keep the place on the body.
    let offset = (Vec3::from_array(wound.origin) - Vec3::from_array(shell.origin))
        .clamp(Vec3::new(-24.0, -24.0, -28.0), Vec3::new(24.0, 24.0, 44.0));
    let power = if wound.count > 1 { 1.0 } else { 0.8 };
    shell.strike(Strike {
        time, offset, push: Vec3::from_array(wound.dir).normalize_or_zero(), power, located: true,
    });
    Some(client)
}

fn nearest(shells: &mut HashMap<u16, ProtectShell>, place: [f32; 3]) -> Option<(u16, &mut ProtectShell)> {
    let place = Vec3::from_array(place);
    shells.iter_mut().filter(|(_, shell)| shell.active)
        .map(|(client, shell)| (Vec3::from_array(shell.origin).distance(place), *client, shell))
        .filter(|(distance, ..)| *distance <= HIT_DISTANCE)
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, client, shell)| (client, shell))
}

/// Pushes every vertex out along its normal.
fn standoff(distance: f32) -> ModelDeform {
    let mut steps = VertexDeforms::default();
    let wave = Wave { func: WaveFunc::Sin, base: distance, amplitude: 0.0, phase: 0.0, frequency: 0.0 };
    steps.push(VertexDeform::Wave(VertexWave { div: 1.0, wave }));
    ModelDeform { steps, seconds: None }
}

impl PlayerPresenter {
    /// The flash of a blow on whatever stands around the player.
    pub(super) fn append_hit_light(&mut self, place: Vec3, age_ms: f32, lasts_ms: f32, reach: f32, rgb: [f32; 3]) {
        let near = self.stage_view_position
            .is_some_and(|eye| Vec3::from_array(eye).distance(render_axes(place)) < HIT_LIGHT_DISTANCE);
        if !near || !(0.0..lasts_ms).contains(&age_ms) || self.emote_fx.lights.len() >= MAX_HIT_LIGHTS { return; }
        let left = 1.0 - age_ms / lasts_ms;
        self.emote_fx.lights.push(FxLight {
            kind: FxLightKind::AuthoredEffect, origin: place.to_array(), radius: reach * (0.65 + 0.35 * left), source_radius: 0.0,
            rgb: rgb.map(|channel| channel * left * left), spot: None, segment: None, blade_segments: None,
        });
    }

    // Later shader stages, wounds and trails repeat the mesh of a body part.
    fn append_shell_layers(
        draws: &mut Vec<DynamicModelSurface>,
        make_layer: impl Fn(&DynamicModelSurface) -> DynamicModelSurface,
    ) {
        let mut seen = HashSet::new();
        let layers: Vec<_> = draws.iter().filter(|surface| surface.fx_gpu_sprites.is_none()).filter(|surface| {
            seen.insert(surface.ghoul2_gpu.as_ref().map_or(
                ("", Arc::as_ptr(&surface.indices) as usize), |gpu| (gpu.mesh_key.as_ref(), 0)))
        }).map(make_layer).collect();
        draws.extend(layers.into_iter().map(|mut layer| {
            if let Some(gpu) = layer.ghoul2_gpu.as_mut() {
                gpu.specular = None;
                gpu.capsule_proxy = None;
            }
            layer.authored_glow = layer.alpha_mode == DynamicModelAlphaMode::ForceProtect;
            layer.lighting_origin = None;
            layer.rt_rigid = None;
            layer.ao_glm = None;
            layer.rt_skinned_key = None;
            layer
        }));
    }

    pub(super) fn append_energy_shell(draws: &mut Vec<DynamicModelSurface>, lanes: impl Fn(bool) -> [f32; 4]) {
        Self::append_shell_layers(draws, |surface| {
            // Only cut-outs need their texture. One white texture lets the rest batch.
            let cutout = matches!(surface.alpha_mode, DynamicModelAlphaMode::Mask | DynamicModelAlphaMode::MaskBlend);
            Self::clone_surface_with_material_xform(
                surface, surface.texture.clone().filter(|_| cutout), DynamicModelAlphaMode::ForceProtect,
                lanes(cutout), None, Some(Default::default()), Some(false),
            )
        });
    }

    pub(super) fn append_protect_shell(
        &mut self, entity: &PresentedEntity, time: i32, draws: &mut Vec<DynamicModelSurface>,
    ) {
        let style = self.force_protect_style;
        if style == 0 { return; }
        let active = entity.state.field_i32("forcePowersActive").unwrap_or(0) & (1 << FP_PROTECT) != 0;
        let shell = self.protect_shells.entry(entity.number)
            .or_insert_with(|| ProtectShell { origin: entity.origin, ..ProtectShell::new(time, active) });
        shell.advance(time, active, entity.origin);
        if let Some(vitals) = self.force_vitals.get(&entity.number).filter(|_| active) {
            shell.failing = vitals.unstable(FP_PROTECT);
            shell.surge = vitals.surge();
            shell.spent = vitals.latest_surge().map_or(0.0, |surge| surge.power);
        }
        if shell.strength <= 0.0 { return; }
        let spent = shell.spent * f32::from(u8::from(shell.surge > 0.0));
        let spent_ms = (1.0 - shell.surge) * SURGE_MS;
        let struck = shell.hits[0].map(|hit| {
            (Vec3::from_array(shell.origin) + hit.offset - hit.push * 8.0, (shell.last - hit.time) as f32, hit.power)
        });

        if style == STYLE_DUNE {
            let (hit, before) = (shell.dune_hit(0), shell.dune_surge().unwrap_or_else(|| shell.dune_hit(1)));
            let ghost = render_axes(shell.dune_ghost(entity.number));
            // Near the end the shield drops out for moments at a time.
            let holding = 1.0 - shell.failing * (0.15 + 0.75 * stutter(time, entity.number));
            let strength = (shell.strength * shell.raised * holding).max(0.01);
            let color = [hit[0], hit[1], hit[2], -12.0 - strength];
            let sole = entity.origin[2] + DEFAULT_PLAYER_MINS[2];
            let scale = ghoul2_model_scale(entity);
            Self::append_shell_layers(draws, |surface| {
                let mut layer = Self::clone_surface_with_material_xform(
                    surface, None, DynamicModelAlphaMode::Glass, color,
                    // Only the last two entries matter: they become both texture coordinates.
                    Some([0.0, 0.0, 0.0, 0.0, hit[3], ghost.length() / DUNE_GHOST]),
                    Some(standoff(DUNE_SHELL)), Some(false),
                );
                if let Some(gpu) = layer.ghoul2_gpu.as_mut() {
                    gpu.uv_xform = [ghost.x, ghost.y, ghost.z, hit[3]];
                    gpu.uv_cross = before;
                } else if layer.cloth_gpu.is_none() {
                    // CPU vertices have no draw transform in the shader. Taper the
                    // shell at the boots here, over the same range as dune_shade.
                    for vertex in Arc::make_mut(&mut layer.vertices) {
                        let height = (vertex.position[1] - sole) / scale;
                        let t = ((height - 1.0) / 8.0).clamp(0.0, 1.0);
                        let fade = t * t * (3.0 - 2.0 * t);
                        vertex.color[3] = -12.0 - (strength * fade).max(0.01);
                        let out = Vec3::from_array(vertex.normal).normalize_or_zero() * (DUNE_SHELL * fade);
                        vertex.position = (Vec3::from_array(vertex.position) + out).to_array();
                    }
                }
                layer
            });
        } else {
            Self::append_energy_shell(draws, |cutout| shell.lanes(entity.number, style, cutout));
        }
        if let Some((place, age, power)) = struck {
            self.append_hit_light(place, age, HIT_LIGHT_MS, 140.0, [0.12 * power, 0.9 * power, 0.22 * power]);
        }
        if spent > 0.0 {
            self.append_hit_light(Vec3::from_array(entity.origin), spent_ms, SURGE_MS, 110.0,
                [0.05 * spent, 0.45 * spent, 0.11 * spent]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{absorb_hit, strike, FleshWound, HashMap, ProtectShell, Vec3};

    #[test]
    fn fills_in_when_raised_and_burns_away_when_dropped() {
        let mut shell = ProtectShell::new(1000, false);
        shell.advance(1010, true, [0.0; 3]);
        assert_eq!((shell.raised, shell.strength), (0.0, 1.0));
        for time in (1020..=1500).step_by(10) { shell.advance(time, true, [0.0; 3]); }
        assert_eq!(shell.raised, 1.0);
        for time in (1510..=2000).step_by(10) { shell.advance(time, false, [0.0; 3]); }
        assert_eq!(shell.strength, 0.0);
        // Coming into view with the power already on does not replay activation.
        shell.advance(9000, true, [0.0; 3]);
        assert_eq!((shell.raised, shell.strength), (1.0, 1.0));
    }

    #[test]
    fn a_hit_goes_to_the_nearest_raised_shell() {
        let mut shells = HashMap::new();
        for (number, x, active) in [(0u16, 0.0, true), (1, 60.0, true), (2, 48.0, false)] {
            let mut shell = ProtectShell::new(0, active);
            shell.origin = [x, 0.0, 0.0];
            shells.insert(number, shell);
        }
        absorb_hit(&mut shells, [45.0, 0.0, 0.0], 700);
        assert_eq!([0u16, 1, 2].map(|number| shells[&number].hits[0].map(|hit| hit.time)), [None, Some(700), None]);
    }

    #[test]
    fn a_located_hit_replaces_the_sound_of_the_same_blow() {
        let mut shells = HashMap::from([(4u16, ProtectShell::new(0, true))]);
        let wound = FleshWound { victim: Some(4), origin: [10.0, 0.0, 20.0], dir: [1.0, 0.0, 0.0], count: 3 };
        absorb_hit(&mut shells, [0.0; 3], 700);
        strike(&mut shells, &wound, 700);
        absorb_hit(&mut shells, [0.0; 3], 710);
        let hits = shells[&4].hits;
        assert_eq!(hits[0].map(|hit| (hit.offset, hit.located)), Some((Vec3::new(10.0, 0.0, 20.0), true)));
        assert_eq!(hits[1], None);
    }

    #[test]
    fn the_ghost_is_hidden_most_of_the_time() {
        let mut shell = ProtectShell::new(10_000, true);
        let quiet = (10_000..40_000).step_by(10).filter(|&time| {
            shell.last = time;
            shell.dune_ghost(0) == Vec3::ZERO
        }).count();
        assert!(quiet > 2600, "ghost hidden in only {quiet} of 3000 frames");
    }
}
