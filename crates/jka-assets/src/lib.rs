//! Native import of JKA assets, independent of protocol and rendering backends.
pub mod animation;
pub mod angles;
pub mod body_shape;
pub mod animevents;
pub mod bsp;
pub mod downloaded;
pub mod ghoul2;
pub mod skeleton;
pub mod map;
pub mod md3;
pub mod pak_checksum;
pub mod jk2_pure;
pub mod pk3;
pub mod roq;
pub mod saber;
pub mod shader;
pub mod siege;
pub mod skin;
pub mod vehicle;

pub mod source1;
pub mod source1_jiggle;
pub mod source1_geometry;
pub mod source1_rig;

mod com_parser;

pub mod persistence;
