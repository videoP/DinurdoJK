//! lighting implementation modules.
pub mod cascades;
pub mod capsule_shadows;
pub mod entity_shadows;
pub mod glass_transmission;
pub mod legacy_dlight_lists;
pub mod legacy_dlights;
pub mod local_shadows;
pub mod original_sun;
pub mod glow_estimate;
pub mod sun_bake;
pub mod sun_direction_fit;
pub mod sun_bake_cache;
pub mod sky_openness_cache;
pub mod cache_compat;
pub mod sun_bake_upload;
pub mod baked_sun_cache;
pub mod lightmap_sun;
pub mod cached_world_layout;
pub mod lightmap_local;
pub mod ray_tracing;
pub mod rt_diagnostics;
pub mod settings;
pub mod shadow_resources;
pub mod shadow_coverage;
pub mod state;
pub mod sun;
pub mod upload;
pub mod water_caustics;
pub mod water_sun;
pub mod seabed;

// Staged RC compute core; renderer integration follows separately.
#[allow(dead_code)]
pub mod radiance_cascades;

// Wicked surfel GI; static-world experimental frame-loop integration.
#[allow(dead_code)]
pub mod surfel_gi;

// WGPU requires the queue to become idle for swapchain configuration.
// Serialize bake submissions with this cold surface operation only; the
// ordinary frame loop does not acquire a lock. Bake dispatches hold it
// through their bounded fence/readback, leaving no pending direct work
// when the surface acquires it.
static DIRECT_BAKE_SUBMISSION:std::sync::Mutex<()>=std::sync::Mutex::new(());
pub(super) fn direct_bake_submit_guard()->std::sync::MutexGuard<'static,()> {
    DIRECT_BAKE_SUBMISSION.lock().unwrap_or_else(|e|e.into_inner())
}
