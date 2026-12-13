// Ocean2 hooks for the whirlpool funnel (ninja_vortex_surface.wgsl). Ocean2's field is a
// sparse sea sim (Water_Sparse_Sea_Ship), the role UE's pawn-attached NinjaLive_Area_Water
// plays for the vortex material: its buffers are the funnel's Sim1 input, faded out at the
// domain edge like the sea's own.
fn ninja_vortex_host_sim(world: vec3<f32>) -> NinjaVortexSim {
    let uv = ninja_uv(world.xz);
    let share = ninja_domain_share(uv);
    if share <= 0.0 { return NinjaVortexSim(vec4<f32>(0.0), vec4<f32>(0.0)); }
    return NinjaVortexSim(textureSampleLevel(ninja_vd, ninja_clamp, uv, 0.0) * share,
        textureSampleLevel(ninja_pd, ninja_clamp, uv, 0.0) * share);
}
fn ninja_vortex_host_sim_normal(world: vec3<f32>) -> vec3<f32> {
    let uv = ninja_uv(world.xz);
    let share = ninja_domain_share(uv);
    if share <= 0.0 { return vec3<f32>(0.0, 0.0, 1.0); }
    return mix(vec3<f32>(0.0, 0.0, 1.0), ninja_vortex_sim_normal(ninja_pd, ninja_clamp, uv), share);
}
fn ninja_vortex_scene_light() -> f32 { return 1.0; }
fn ninja_vortex_admission(grid: vec2<f32>, height_m: f32) -> f32 { return jka_water_sky_admission(grid); }
