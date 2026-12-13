// Coast hooks for the whirlpool funnel (ninja_vortex_surface.wgsl). Coast's field is a dense
// water-body sim (ClampHeightLowerValues density body), not the sparse area sim UE's vortex
// material samples, so the funnel has no Sim1 input here (zero buffers: the flat height
// normal). Lighting takes the Coast host's scene-light calibration and admission.
fn ninja_vortex_host_sim(world: vec3<f32>) -> NinjaVortexSim {
    return NinjaVortexSim(vec4<f32>(0.0), vec4<f32>(0.0));
}
fn ninja_vortex_host_sim_normal(world: vec3<f32>) -> vec3<f32> { return vec3<f32>(0.0, 0.0, 1.0); }
fn ninja_vortex_scene_light() -> f32 { return NINJA_COAST_SCENE_LIGHT; }
fn ninja_vortex_admission(grid: vec2<f32>, height_m: f32) -> f32 { return ninja_coast_sky_admission(grid, height_m); }
