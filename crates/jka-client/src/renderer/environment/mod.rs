//! environment implementation modules.
pub(in crate::renderer) mod blue_water_sky;
pub(in crate::renderer) mod blue_water_slang;
pub(super) mod blue_water_exposure;
pub(in crate::renderer) mod clouds;
pub(in crate::renderer) mod fog;
pub(in crate::renderer) mod snow;
pub(in crate::renderer) mod surface_sprites;
pub(in crate::renderer) mod water;
pub(in crate::renderer) mod weather;

pub(super) mod blue_water_air;

pub(in crate::renderer) mod blue_water_scene;

// Native Ponlai port foundation; not selected by the runtime until integration is complete.
pub(in crate::renderer) mod ponlai;
pub(in crate::renderer) mod ponlai_host;
pub(in crate::renderer) mod ponlai_relight;
pub(in crate::renderer) mod relight_sky;
pub(in crate::renderer) mod ponlai_bloom;
