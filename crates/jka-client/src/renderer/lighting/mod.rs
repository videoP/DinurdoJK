//! lighting implementation modules.
pub(in crate::renderer) mod cascades;
pub(in crate::renderer) mod capsule_shadows;
pub(in crate::renderer) mod entity_shadows;
pub(in crate::renderer) mod glass_transmission;
pub(in crate::renderer) mod legacy_dlight_lists;
pub(in crate::renderer) mod legacy_dlights;
pub(in crate::renderer) mod local_shadows;
pub(in crate::renderer) mod original_sun;
pub(in crate::renderer) mod glow_estimate;
pub(in crate::renderer) mod sun_bake;
mod sun_direction_fit;
mod sun_bake_cache;
mod sky_openness_cache;
mod cache_compat;
mod sun_bake_upload;
pub(in crate::renderer) mod baked_sun_cache;
pub(in crate::renderer) mod lightmap_sun;
pub(in crate::renderer) mod cached_world_layout;
pub(crate) mod lightmap_local;
pub(in crate::renderer) mod ray_tracing;
pub(in crate::renderer) mod rt_diagnostics;
pub(in crate::renderer) mod settings;
pub(in crate::renderer) mod shadow_resources;
pub(in crate::renderer) mod shadow_coverage;
pub(in crate::renderer) mod state;
pub(in crate::renderer) mod sun;
pub(in crate::renderer) mod upload;
pub(in crate::renderer) mod water_caustics;

// Staged RC compute core; renderer integration follows separately.
#[allow(dead_code)]
pub(in crate::renderer) mod radiance_cascades;

// Wicked surfel GI; static-world experimental frame-loop integration.
#[allow(dead_code)]
pub(in crate::renderer) mod surfel_gi;

// WGPU requires the queue to become idle for swapchain configuration.
// Serialize bake submissions with this cold surface operation only; the
// ordinary frame loop does not acquire a lock. Bake dispatches hold it
// through their bounded fence/readback, leaving no pending direct work
// when the surface acquires it.
static DIRECT_BAKE_SUBMISSION:std::sync::Mutex<()>=std::sync::Mutex::new(());
pub(super) fn direct_bake_submit_guard()->std::sync::MutexGuard<'static,()> {
    DIRECT_BAKE_SUBMISSION.lock().unwrap_or_else(|e|e.into_inner())
}
