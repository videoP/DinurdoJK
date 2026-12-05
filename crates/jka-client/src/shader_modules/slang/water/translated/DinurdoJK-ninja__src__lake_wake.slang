// WP04 translated source fragment: DinurdoJK-ninja/src/lake_wake.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.










float4 ninja_lake_wake(Texture2D<float4> vd, Texture2D<float4> pd, Texture2D<float4> flow_map, SamplerState clamp_sampler, SamplerState wrap_sampler, float2 uv, float2 world_cm, float time) {
    let sim = ninja_river_sim_channels(wp_sample_level(vd, clamp_sampler, uv, 0.0),
        wp_sample_level(pd, clamp_sampler, uv, 0.0), 0.0);
    
    let sim_n = ninja_river_height_normal_level(pd, clamp_sampler, uv, 0.004, -8.0, float4(0.0, 1.0, 0.0, 0.0));
    let p = ninja_lake_flow_params();
    let r = ninja_lake_flow_resolved();
    let phases = ninja_river_flow_phases(ninja_river_flow_base_uv(world_cm, time, p, r), time,
        sim.velocity, sim.density, p, r);
    let raw = ninja_river_flow_raw(flow_map, wrap_sampler, phases);
    
    
    
    
    let divergence_mask = saturate((1.0 - pow(saturate(-sim.divergence), 0.1)) * 4.0);
    let flow = ninja_river_flow_density(raw, sim.density, sim.density, p, r, divergence_mask);
    let foam = ninja_lake_foam_terms(sim, flow.masked.b, sim.density);
    
    
    let speed = length(sim.velocity);
    let rg = pow(flow.raw.rg, float2(0.45)) * 2.0 - float2(1.0);
    let density_mask = saturate(pow(sim.density, p.density_pow));
    let flow_slope = rg * density_mask * (speed * speed * (p.normal_velocity_boost * 0.5));
    
    let slope = sim_n.xy / max(sim_n.z, 1e-3) + flow_slope;
    let length_slope = length(slope);
    let clamped = select(length_slope > 1.0, slope / length_slope, slope);
    return float4(clamped, saturate(foam.x + foam.y), 0.0);
}









float3 ninja_lake_caustics(Texture3D<float4> caustics, SamplerState wrap_sampler, Texture2D<float4> vd, Texture2D<float4> pd, SamplerState clamp_sampler, float2 sim_uv, bool sim_on, float2 bed_cm, float behind_cm, float eye_distance_cm, float time, float2 gx, float2 gy) {
    
    let fade = 1.0 - saturate((eye_distance_cm - 3000.0) / 2000.0);
    if (fade <= 0.0) { return float3(1.0); }
    var velocity = float2(0.0);
    var divergence = 0.0;
    if (sim_on) {
        velocity = wp_sample_level(vd, clamp_sampler, sim_uv, 0.0).rg;
        divergence = wp_sample_level(pd, clamp_sampler, sim_uv, 0.0).g;
    }
    
    let flow_uv = bed_cm * 0.003 + float2(0.1 * divergence);
    
    let shallow = saturate((1.0 - pow(0.1, 0.01)) * abs(behind_cm));
    
    
    let strength = -0.5 * clamp(velocity, float2(-3.0), float2(3.0));
    let phase0 = frac(time);
    let phase1 = frac(time + 0.5);
    let offset = float3(-0.05, 0.0, 1.2) * time;
    let uv0 = (flow_uv + strength * (phase0 - 0.5) + float2(1.0)) * 0.5;
    let uv1 = (flow_uv + strength * (phase1 - 0.5) + float2(1.0)) * 0.5;
    let dx = float3(gx * 0.0015, 0.0);
    let dy = float3(gy * 0.0015, 0.0);
    let a = wp_sample_grad(caustics, wrap_sampler, float3(uv0, 0.0) + offset, dx, dy).rgb;
    let b = wp_sample_grad(caustics, wrap_sampler, float3(uv1, 0.0) + offset, dx, dy).rgb;
    let flow = lerp(a, b, abs((phase0 - 0.5) * 2.0));
    
    let tile = flow * 2.0 + float3(4.0 * divergence);
    return float3(1.0) + max(tile * shallow, float3(-0.1)) * fade;
}


