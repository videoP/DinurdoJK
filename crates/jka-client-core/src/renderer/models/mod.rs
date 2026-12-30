//! models implementation modules.
pub mod draw;
pub mod pipelines;
pub mod prepare;
pub mod md3_cache;
pub mod motion;
pub mod bundles;
pub mod skinning;
pub mod cloth_gpu;
pub mod state;
pub mod submission;
pub mod types;
pub mod skin_gore;
pub mod speed_smear;
pub mod ao_debug;
pub mod resident_fx;
pub mod lightning_gpu;

pub mod legacy_blend;

pub use jka_client_core::renderer::native;
pub mod static_impostors;
pub mod static_props;
pub mod texture_keys;
pub mod slots;
