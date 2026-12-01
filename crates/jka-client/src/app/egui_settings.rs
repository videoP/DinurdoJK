//! Shared Video settings logic (resets, preset previews, field ids) used by
//! the native Setup pages. No egui drawing remains here.
mod native_environment;
mod geometry;
mod glass;
mod interface;
mod relighting;
mod optimizations;
mod physics;
mod preset_preview;
// Shared with quality::apply_quality_preset_to_page; keeps the cvar-to-page
// ownership mapping in one place.
pub(in crate::app) use preset_preview::preset_cvar_section;
#[cfg(test)]
pub(in crate::app) use optimizations::OPTIMIZATION_CVARS;
mod reset;
mod sun;
mod river;
mod river_sources;
mod widgets;

// Shared Video settings logic behind the native Setup pages
// (`app::settings_page::video_*`): row resets, quality-preset previews, field
// ids and small mutation helpers. The egui drawing that used to live here was
// replaced by the native pages. Every mutation still funnels through the same
// `change_video_setting` / `change_environment_setting` helpers the console and
// config loader use.

use super::egui_menu::VideoSection;
use super::egui_theme as theme;
use super::quality::QualityPreset;
use super::*;

// --------------------------------------------------------------- helpers --

/// Field ids carried by [`theme::Reset::Ocean`] and
/// [`theme::Reset::OceanCascade`]. Ocean settings live in a plain struct rather
/// than the indexed row tables the rest of the page uses, so they get their own
/// compact numbering.
pub(in crate::app) const PHYS_CLIENT_ENABLED: u8 = 0;
pub(in crate::app) const PHYS_RATE: u8 = 1;
pub(in crate::app) const PHYS_MAX_SUBSTEPS: u8 = 2;
pub(in crate::app) const PHYS_CCD: u8 = 3;
pub(in crate::app) const PHYS_SLEEPING: u8 = 4;
pub(in crate::app) const PHYS_RAGDOLLS: u8 = 5;
pub(in crate::app) const PHYS_RAGDOLL_MAX: u8 = 6;
pub(in crate::app) const PHYS_RAGDOLL_LIFETIME: u8 = 7;
pub(in crate::app) const PHYS_RAGDOLL_SELF_COLLISION: u8 = 8;
pub(in crate::app) const PHYS_PROPS: u8 = 9;
pub(in crate::app) const PHYS_PROP_MAX: u8 = 10;
pub(in crate::app) const PHYS_DEBRIS: u8 = 11;
pub(in crate::app) const PHYS_DEBRIS_MAX: u8 = 12;
pub(in crate::app) const PHYS_DEBRIS_LIFETIME: u8 = 13;
pub(in crate::app) const PHYS_PLAYER_PUSH: u8 = 14;
pub(in crate::app) const PHYS_WEAPON_IMPULSES: u8 = 15;
pub(in crate::app) const PHYS_EXPLOSION_IMPULSES: u8 = 16;
pub(in crate::app) const PHYS_FORCE_IMPULSES: u8 = 17;
pub(in crate::app) const PHYS_DEBUG_DRAW: u8 = 18;
pub(in crate::app) const PHYS_STATS: u8 = 19;
pub(in crate::app) const PHYS_CLOTH: u8 = 20;
pub(in crate::app) const PHYS_CLOTH_BODY_COLLISION: u8 = 21;
pub(in crate::app) const PHYS_CLOTH_WIND: u8 = 22;
pub(in crate::app) const PHYS_CLOTH_AIR: u8 = 23;
pub(in crate::app) const PHYS_CLOTH_TURN: u8 = 24;
pub(in crate::app) const PHYS_CLOTH_ANIMATION: u8 = 25;
pub(in crate::app) const PHYS_CLOTH_CLEARANCE: u8 = 26;
pub(in crate::app) const PHYS_DISMEMBERMENT: u8 = 27;
pub(in crate::app) const PHYS_DISMEMBER_MAX: u8 = 28;
pub(in crate::app) const PHYS_DISMEMBER_LIFETIME: u8 = 29;
pub(in crate::app) const PHYS_DISMEMBER_STYLE: u8 = 80;
pub(in crate::app) const PHYS_JIGGLE: u8 = 30;
pub(in crate::app) const PHYS_JIGGLE_STRENGTH: u8 = 31;
pub(in crate::app) const PHYS_JIGGLE_BREAST: u8 = 32;
pub(in crate::app) const PHYS_JIGGLE_GLUTE: u8 = 33;
pub(in crate::app) const PHYS_JIGGLE_STIFFNESS: u8 = 34;
pub(in crate::app) const PHYS_JIGGLE_DAMPING: u8 = 35;
pub(in crate::app) const PHYS_JIGGLE_GLUTE_LIFT: u8 = 36;
pub(in crate::app) const PHYS_JIGGLE_SOLVER: u8 = 37;
pub(in crate::app) const PHYS_JIGGLE_JP_STIFFNESS: u8 = 38;
pub(in crate::app) const PHYS_JIGGLE_JP_DRAG: u8 = 39;
pub(in crate::app) const PHYS_JIGGLE_JP_AIR_DRAG: u8 = 40;
pub(in crate::app) const PHYS_JIGGLE_JP_STRETCH: u8 = 41;
pub(in crate::app) const PHYS_JIGGLE_JP_SOFTEN: u8 = 42;
pub(in crate::app) const PHYS_JIGGLE_JP_GRAVITY: u8 = 43;
pub(in crate::app) const PHYS_JIGGLE_BREAST_REMESH_BOTTOM_Z: u8 = 44;
pub(in crate::app) const PHYS_JIGGLE_BREAST_REMESH_TOP_Z: u8 = 45;
pub(in crate::app) const PHYS_JIGGLE_GLUTE_REMESH_BOTTOM_Z: u8 = 46;
pub(in crate::app) const PHYS_JIGGLE_GLUTE_REMESH_TOP_Z: u8 = 47;
pub(in crate::app) const PHYS_JIGGLE_GLUTE_JIGGLE_BOTTOM_Z: u8 = 48;
pub(in crate::app) const PHYS_JIGGLE_GLUTE_JIGGLE_TOP_Z: u8 = 49;
pub(in crate::app) const PHYS_JIGGLE_BREAST_SIZE: u8 = 50;
pub(in crate::app) const PHYS_JIGGLE_GLUTE_SIZE: u8 = 51;
pub(in crate::app) const PHYS_JIGGLE_LOCOMOTION: u8 = 52;
pub(in crate::app) const PHYS_JIGGLE_SWIRL: u8 = 53;
pub(in crate::app) const PHYS_JIGGLE_BREAST_STIFFNESS: u8 = 54;
pub(in crate::app) const PHYS_JIGGLE_BREAST_DAMPING: u8 = 55;
pub(in crate::app) const PHYS_JIGGLE_GLUTE_STIFFNESS: u8 = 56;
pub(in crate::app) const PHYS_JIGGLE_GLUTE_DAMPING: u8 = 57;
pub(in crate::app) const PHYS_JIGGLE_STOMACH: u8 = 58;
pub(in crate::app) const PHYS_JIGGLE_STOMACH_STIFFNESS: u8 = 59;
pub(in crate::app) const PHYS_JIGGLE_STOMACH_DAMPING: u8 = 60;
pub(in crate::app) const PHYS_HAIR: u8 = 61;
pub(in crate::app) const PHYS_RAGDOLL_JOINT_MODEL: u8 = 62;
pub(in crate::app) const PHYS_BREAKABLES: u8 = 63;
pub(in crate::app) const PHYS_CLOTH_STIFFNESS: u8 = 64;
pub(in crate::app) const PHYS_CLOTH_DAMPING: u8 = 65;
pub(in crate::app) const PHYS_CLOTH_STIFFENING: u8 = 66;
pub(in crate::app) const PHYS_CLOTH_GPU: u8 = 67;
pub(in crate::app) const PHYS_CLOTH_UNIFIED_SUBSTEPS: u8 = 68;
pub(in crate::app) const PHYS_CLOTH_UNIFIED_COMPLIANCE: u8 = 69;
pub(in crate::app) const PHYS_CLOTH_UNIFIED_CONSTRAINT_DAMPING: u8 = 70;
pub(in crate::app) const PHYS_CLOTH_UNIFIED_RADIUS: u8 = 71;
pub(in crate::app) const PHYS_CLOTH_UNIFIED_SOR: u8 = 72;
pub(in crate::app) const PHYS_CLOTH_UNIFIED_FRICTION_STATIC: u8 = 73;
pub(in crate::app) const PHYS_CLOTH_UNIFIED_FRICTION_KINETIC: u8 = 74;
pub(in crate::app) const PHYS_CLOTH_UNIFIED_DEPENETRATION: u8 = 75;
pub(in crate::app) const PHYS_CLOTH_UNIFIED_SELF_COLLISION: u8 = 76;
pub(in crate::app) const PHYS_CLOTH_UNIFIED_PARTICLE_COLLISION: u8 = 77;
pub(in crate::app) const PHYS_CLOTH_SELF_COLLISION: u8 = 78;
pub(in crate::app) const PHYS_HAIR_SELF_COLLISION: u8 = 79;

pub(in crate::app) const OCEAN_MAP_SIZE: u8 = 0;
pub(in crate::app) const OCEAN_MESH_QUALITY: u8 = 1;
pub(in crate::app) const OCEAN_UPDATES: u8 = 2;
pub(in crate::app) const OCEAN_ROUGHNESS: u8 = 3;
pub(in crate::app) const OCEAN_NORMAL_STRENGTH: u8 = 4;
pub(in crate::app) const OCEAN_WATER_COLOR: u8 = 5;
pub(in crate::app) const OCEAN_FOAM_COLOR: u8 = 6;
pub(in crate::app) const OCEAN_SEA_SPRAY: u8 = 7;
pub(in crate::app) const OCEAN_WIND_FOAM: u8 = 8;

