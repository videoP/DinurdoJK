//! `entityType_t` (bg_public.h): `entityState_t::eType` values.

pub const ET_GENERAL: i32 = 0;
pub const ET_PLAYER: i32 = 1;
pub const ET_ITEM: i32 = 2;
pub const ET_MISSILE: i32 = 3;
pub const ET_SPECIAL: i32 = 4;
pub const ET_HOLOCRON: i32 = 5;
pub const ET_MOVER: i32 = 6;
pub const ET_BEAM: i32 = 7;
pub const ET_PORTAL: i32 = 8;
pub const ET_SPEAKER: i32 = 9;
pub const ET_PUSH_TRIGGER: i32 = 10;
pub const ET_TELEPORT_TRIGGER: i32 = 11;
pub const ET_INVISIBLE: i32 = 12;
pub const ET_NPC: i32 = 13;
pub const ET_TEAM: i32 = 14;
pub const ET_BODY: i32 = 15;
pub const ET_TERRAIN: i32 = 16;
pub const ET_FX: i32 = 17;
/// jaPRO's `sailing` branch only, where ET_EVENTS is 19. Elsewhere 18 is an event entity without an event, never sent.
pub const ET_WATERSPOUT: i32 = 18;
pub const ET_EVENTS: i32 = 18;
