//! `cg_forceBoonStyle` 1, Living Force: the art of the stock boon and Enlightenment shells as
//! a star inside the player, with streams of Force that run in to it over the floor and
//! the body. Drawn by boon_shade in models/djk_shared/model_force_boon.slang. The streams have
//! no upstream reference. The stock shells stay in EntityPresenter.
//!
//! The network tells when a powerup ends, and whether the Force refills, only for the
//! followed player. For anybody else it goes out without a warning and flows calmly.

use std::sync::Arc;

use glam::Vec3;

use super::force_protect::render_axes;
use super::force_vitals::{stutter, SURGE_MS};
use super::{ghoul2_model_scale, Ghoul2PresentationView, PlayerPresenter, EF_DEAD, EF_NODRAW, ET_NPC, ET_PLAYER};
use crate::cgame::entity_presenter::{auxiliary_player_visible, glass_fx_surface};
use crate::cgame::{ClientGameState, PresentedEntity};
use crate::materials::TextureData;
use crate::renderer::{DynamicModelSurface, DynamicModelVertex};

/// `powerup_t`, in the order of `kind` in boon_colors: boon, light side, dark side.
pub const BOON_POWERUPS: [usize; 3] = [14, 12, 13];
/// Their stock shells. The first stage holds the art.
const SHELLS: [&str; 3] = ["powerups/boonshell", "powerups/enlightenmentshell", "powerups/endarkenmentshell"];
/// The light on the surroundings on pickup or as the player uses the Force. Dark throws none.
const LIGHTS: [[f32; 3]; 3] = [[0.22, 0.30, 0.62], [0.42, 0.42, 0.42], [0.0; 3]];

const RAISE_MS: f32 = 600.0;
const DROP_MS: f32 = 450.0;
/// It gives out for this long before its end.
const FAIL_MS: f32 = 4000.0;
/// Not presented for this long: what happened meanwhile is not replayed.
const UNSEEN_MS: i32 = 500;
/// Everything has faded this far from the centre. BOON_REACH in the shader.
const REACH: f32 = 58.0;
/// The streams of a full pool, against 1 while it refills.
const CALM: f32 = 0.35;
const FLOW_MS: f32 = 350.0;
/// Clear of the near plane.
const QUAD_NEAREST: f32 = 8.0;
/// Where CG_DrawPlayerSphere puts its centre, above the player's origin.
const HEIGHT: f32 = 9.0;
const MAX_DISTANCE: f32 = 4096.0;

pub(in crate::cgame) struct BoonField {
    last: i32,
    active: bool,
    /// 0..1 as it opens.
    raised: f32,
    /// 1 while it is held, then down to 0.
    strength: f32,
    /// CALM..1.
    flow: f32,
}

impl BoonField {
    fn new(time: i32, active: bool) -> Self {
        Self { last: time, active, raised: 1.0, strength: f32::from(u8::from(active)), flow: CALM }
    }

    fn advance(&mut self, time: i32, active: bool, refills: bool) {
        let elapsed = time - self.last;
        if !(0..=UNSEEN_MS).contains(&elapsed) {
            *self = Self::new(time, active);
            return;
        }
        let flow = if refills { 1.0 } else { CALM };
        self.flow += (flow - self.flow) * (1.0 - (-elapsed as f32 / FLOW_MS).exp());
        if active && !self.active {
            self.raised = 0.0;
            self.strength = 1.0;
        } else if active {
            self.raised = (self.raised + elapsed as f32 / RAISE_MS).min(1.0);
        } else {
            self.strength = (self.strength - elapsed as f32 / DROP_MS).max(0.0);
        }
        self.last = time;
        self.active = active;
    }
}

/// 0 for most of the time, 1 at the end. A time of 0 or less is not known.
fn failing(ends: i32, now: i32) -> f32 {
    if ends <= 0 { return 0.0; }
    (1.0 - ends.saturating_sub(now) as f32 / FAIL_MS).clamp(0.0, 1.0)
}

/// One quad, square to the eye and before everything the effect reaches. The shader works
/// out the rest per pixel, and what hides it, from the depth of the scene.
fn star_quad(
    entity: u16, eye: Vec3, centre: Vec3, scale: f32, art: Arc<TextureData>, [kind, flow, raised, strength, seed_surge]: [f32; 5],
) -> DynamicModelSurface {
    let away = centre - eye;
    let distance = away.length();
    let forward = away / distance;
    let world_up = if forward.z.abs() > 0.95 { Vec3::Y } else { Vec3::Z };
    let left = world_up.cross(forward).normalize();
    let up = forward.cross(left);
    let reach = REACH * scale;
    let before = (distance - reach * 1.02).max(QUAD_NEAREST);
    // The silhouette of a sphere is its tangent cone.
    let sine = (reach / distance).min(0.98);
    let half = before * sine / (1.0 - sine * sine).sqrt();
    let middle = render_axes(centre);
    let vertices = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(x, y)| DynamicModelVertex {
        position: render_axes(eye + forward * before + (up * y - left * x) * half).to_array(),
        normal: render_axes(-forward).to_array(),
        uv: [scale, flow],
        color: [middle.x, middle.y, middle.z, -10.1 - 0.25 * kind],
        depth_hack: raised,
        water_wetness: strength,
        foliage_wind: seed_surge,
    });
    DynamicModelSurface {
        texture: Some(art),
        ..glass_fx_surface(entity, "INTERNAL: cg_forceBoonStyle star", vertices.to_vec(), Arc::new(vec![0, 1, 2, 0, 2, 3]))
    }
}

impl PlayerPresenter {
    /// After the players of the frame. `own_ends` is the followed player's
    /// `ps.powerups`, in the order of [`BOON_POWERUPS`].
    pub fn present_force_boons(
        &mut self, entities: &[PresentedEntity], followed: Option<&PresentedEntity>, game: &ClientGameState,
        view: Option<Ghoul2PresentationView>, first_person: Option<u16>, own_ends: Option<(u16, [i32; 3])>, now: i32,
        art: &mut dyn FnMut(&str) -> Option<Arc<TextureData>>,
    ) -> Vec<DynamicModelSurface> {
        let mut draws = Vec::new();
        if self.force_boon_style == 0 || game.rendering_intermission() { return draws; }
        let Some(view) = view else { return draws };
        let eye = Vec3::from_array(view.jka_position());
        let viewer = self.style_viewer();
        let followed_number = followed.map(|entity| entity.number);
        let others = entities.iter().filter(|entity| Some(entity.number) != followed_number);
        for entity in followed.into_iter().chain(others) {
            if !matches!(entity.entity_type, ET_PLAYER | ET_NPC) { continue; }
            let flags = entity.state.field_i32("eFlags").unwrap_or(0);
            let powerups = entity.state.field_i32("powerups").unwrap_or(0);
            let held = BOON_POWERUPS.map(|powerup| powerups & (1 << powerup) != 0 && flags & EF_DEAD == 0);
            // Kept for everybody in view, so that a pickup is seen to open.
            let fields = self.boon_fields.entry(entity.number)
                .or_insert_with(|| held.map(|held| BoonField::new(now, held)));
            let refills = self.force_vitals.get(&entity.number).is_some_and(|vitals| vitals.refills(now));
            // The Enlightenments raise the powers, not the refill.
            for (kind, (field, held)) in fields.iter_mut().zip(held).enumerate() {
                field.advance(now, held, refills && kind == 0);
            }
            let shown = fields.each_ref().map(|field| (field.raised, field.flow, field.strength));
            for (kind, (raised, flow, left)) in shown.into_iter().enumerate() {
                if left <= 0.0 { continue; }
                if flags & EF_NODRAW != 0 || first_person == Some(entity.number)
                    || !auxiliary_player_visible(entity, &viewer)
                { continue; }

                let scale = ghoul2_model_scale(entity).max(0.1);
                let centre = Vec3::from_array(entity.origin) + Vec3::Z * HEIGHT;
                let away = centre - eye;
                let distance = away.length();
                // Nothing before the eye when the camera is pushed into the player.
                let near = ((distance / scale - 26.0) / 30.0).clamp(0.0, 1.0);
                if near <= 0.0 || distance > MAX_DISTANCE
                    || render_axes(away).dot(Vec3::from_array(view.camera_forward())) < -REACH * scale
                { continue; }
                let Some(art) = art(SHELLS[kind]) else { continue };

                let ends = own_ends.filter(|(client, _)| *client == entity.number).map_or(0, |(_, ends)| ends[kind]);
                let failing = failing(ends, now);
                let holding = 1.0 - failing * (0.25 + 0.60 * stutter(now, entity.number));
                let surge = self.force_vitals.get(&entity.number)
                    .map_or(0.0, |vitals| vitals.surge() * vitals.latest_surge().map_or(0.0, |surge| 0.5 + 0.5 * surge.power));
                let seed_surge = 2.0 * f32::from(entity.number % 32) + 0.01 + 0.98 * surge;
                draws.push(star_quad(entity.number, eye, centre, scale, art,
                    [kind as f32, flow, raised, left * holding * near, seed_surge]));

                if kind == 2 { continue; }
                if raised < 1.0 {
                    self.append_hit_light(centre, raised * RAISE_MS, RAISE_MS, 190.0, LIGHTS[kind]);
                }
                if surge > 0.0 {
                    self.append_hit_light(centre, (1.0 - surge) * SURGE_MS, SURGE_MS, 140.0, LIGHTS[kind].map(|c| 0.6 * c));
                }
            }
        }
        self.boon_fields.retain(|_, fields| (0..=UNSEEN_MS).contains(&(now - fields[0].last)));
        draws
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opens_when_picked_up_and_goes_out_when_it_ends() {
        let mut field = BoonField::new(1000, false);
        field.advance(1010, true, false);
        assert_eq!((field.raised, field.strength), (0.0, 1.0));
        for time in (1020..=1700).step_by(10) { field.advance(time, true, false); }
        assert_eq!((field.raised, field.flow), (1.0, CALM));
        for time in (1710..=2200).step_by(10) { field.advance(time, false, false); }
        assert_eq!(field.strength, 0.0);
        // Coming into view with the boon already held does not replay the pickup.
        field.advance(9000, true, false);
        assert_eq!((field.raised, field.strength), (1.0, 1.0));
    }

    #[test]
    fn fails_only_near_a_known_end() {
        assert_eq!(failing(0, 50_000), 0.0);
        assert_eq!(failing(i32::MAX, 50_000), 0.0);
        assert_eq!(failing(60_000, 55_000), 0.0);
        assert_eq!(failing(60_000, 58_000), 0.5);
        assert_eq!(failing(60_000, 60_000), 1.0);
    }

    #[test]
    fn streams_swell_while_the_force_refills() {
        let mut field = BoonField::new(0, true);
        for time in (10..=2000).step_by(10) { field.advance(time, true, true); }
        assert!(field.flow > 0.99);
        for time in (2010..=4000).step_by(10) { field.advance(time, true, false); }
        assert!((field.flow - CALM).abs() < 0.01);
    }
}
