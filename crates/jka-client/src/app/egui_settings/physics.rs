//! Physics.
use super::*;

impl App {

    pub(in crate::app) fn set_physics_menu_bool(&mut self, field: u8, value: bool) {
        match field {
            PHYS_CLIENT_ENABLED => self.video.client_physics = value,
            PHYS_CCD => self.video.client_physics_ccd = value,
            PHYS_SLEEPING => self.video.client_physics_sleeping = value,
            PHYS_RAGDOLLS => self.video.ragdolls = value,
            PHYS_RAGDOLL_SELF_COLLISION => self.video.ragdoll_self_collision = value,
            PHYS_CLOTH => self.video.cloth_physics = value,
            PHYS_CLOTH_BODY_COLLISION => self.video.cloth_body_collision = value,
            PHYS_CLOTH_WIND => self.video.cloth_wind = value,
            super::PHYS_CLOTH_SELF_COLLISION => self.video.cloth_self_collision = value,
            super::PHYS_HAIR_SELF_COLLISION => self.video.hair_self_collision = value,
            PHYS_PROPS => self.video.physics_props = value,
            PHYS_DEBRIS => self.video.physics_debris = value,
            PHYS_PLAYER_PUSH => self.video.physics_player_push = value,
            PHYS_WEAPON_IMPULSES => self.video.physics_weapon_impulses = value,
            PHYS_EXPLOSION_IMPULSES => self.video.physics_explosion_impulses = value,
            PHYS_FORCE_IMPULSES => self.video.physics_force_impulses = value,
            PHYS_DEBUG_DRAW => self.video.physics_debug_draw = value,
            PHYS_STATS => self.video.physics_stats = value,
            _ => return,
        }
        self.physics_menu_changed();
    }
}
