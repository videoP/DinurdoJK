// WP04 translated source fragment: DinurdoJK-ninja/src/river_material.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.





struct NinjaRiverSimChannels {
    float2 velocity;
    float density;
    float wetmap;
    float pressure;
    float divergence;
};NinjaRiverSimChannels ninja_river_sim_channels(float4 vd, float4 pd, float inverse_density_on_alpha) {
    
    
    return NinjaRiverSimChannels(vd.rg, select(inverse_density_on_alpha > 0.0, vd.a, vd.b),
        (1.0 - inverse_density_on_alpha) * vd.a, pd.r, pd.g);
}

struct NinjaRiverFlowParams {
    float strength;
    float speed;
    float uv_tile;
    float2 uv_tile_xy;
    float2 panning;
    float velocity_clamp;
    float velocity_masked_by_density;
    float density_clamp;
    float density_pow;
    float density_mult;
    float density_mask_pow;
    float normal_const;
    float normal_velocity_boost;
};struct NinjaRiverFlowResolved {
    float min_density_mask_const_b;
    bool input_range_is_0_to_1;
    float subtract_3_const_b;
    float sample0_bias;
    float sample0_scale;
    float sample1_bias;
    float sample1_scale;
    float uv_offset_randomize;
    float3 color_add;
    bool density_invert;
};struct NinjaRiverFlow {
    float3 raw;
    float3 masked;
    float combined_density;
};struct NinjaRiverFlowPhases {
    float2 uv0;
    float2 uv1;
    float blend;
};float2 ninja_river_flow_base_uv(float2 world_xy_cm, float pan_time, NinjaRiverFlowParams p, NinjaRiverFlowResolved r) {
    let tiling = p.uv_tile * p.uv_tile_xy;
    return (world_xy_cm * 0.0001 + p.panning * pan_time) * tiling
        + float2(r.uv_offset_randomize);
}


NinjaRiverFlowPhases ninja_river_flow_phases(float2 base_uv, float phase_time, float2 velocity, float density, NinjaRiverFlowParams p, NinjaRiverFlowResolved r) {
    let mask = min(max(1.0 - p.velocity_masked_by_density, density), r.min_density_mask_const_b);
    let v = clamp(velocity, float2(-p.velocity_clamp), float2(p.velocity_clamp));
    let displacement = p.strength * (mask * -v);
    let t = phase_time * p.speed;
    let phase0 = frac(t);
    let phase1 = frac(t + 0.5);
    let uv = select(r.input_range_is_0_to_1, base_uv * 2.0 - float2(r.subtract_3_const_b), base_uv);
    let uv0 = ((uv + displacement * (phase0 - 0.5)) + float2(r.sample0_bias)) * r.sample0_scale;
    let uv1 = ((uv + displacement * (phase1 - 0.5)) + float2(r.sample1_bias)) * r.sample1_scale;
    return NinjaRiverFlowPhases(uv0, uv1, abs((phase0 - 0.5) * 2.0));
}



float3 ninja_river_flow_raw(Texture2D<float4> tex, SamplerState samp, NinjaRiverFlowPhases phases) {
    let a = wp_sample(tex, samp, phases.uv0).rgb;
    let b = wp_sample(tex, samp, phases.uv1).rgb;
    return lerp(a, b, phases.blend);
}




NinjaRiverFlow ninja_river_large_white_flow(float3 raw, float density, float masked_tile_density, NinjaRiverFlowParams p, NinjaRiverFlowResolved r) {
    let d = min(density + masked_tile_density, p.density_clamp);
    return ninja_river_flow_density(raw, d, d, p, r, 1.0);
}




NinjaRiverFlow ninja_river_flow_density(float3 raw, float d, float combined_density, NinjaRiverFlowParams p, NinjaRiverFlowResolved r, float water_depth_factor) {
    let base = select(r.density_invert, float3(1.0) - raw, raw);
    let f = max(r.color_add, pow(base, float3(p.density_pow)) * p.density_mult)
        * water_depth_factor * pow(d, p.density_mask_pow);
    return NinjaRiverFlow(raw, f, combined_density);
}




float3 ninja_river_height_normal_samples(float center, float x, float y, float intensity) {
    return cross(float3(1.0, 0.0, (x - center) * intensity),
        float3(0.0, 1.0, (y - center) * intensity));
}

float3 ninja_river_height_normal(Texture2D<float4> tex, SamplerState samp, float2 uv, float offset, float intensity, float4 channel) {
    let c = dot(wp_sample(tex, samp, uv), channel);
    let x = dot(wp_sample(tex, samp, uv + float2(offset, 0.0)), channel);
    let y = dot(wp_sample(tex, samp, uv + float2(0.0, offset)), channel);
    return ninja_river_height_normal_samples(c, x, y, intensity);
}



float3 ninja_river_height_normal_level(Texture2D<float4> tex, SamplerState samp, float2 uv, float offset, float intensity, float4 channel) {
    let c = dot(wp_sample_level(tex, samp, uv, 0.0), channel);
    let x = dot(wp_sample_level(tex, samp, uv + float2(offset, 0.0), 0.0), channel);
    let y = dot(wp_sample_level(tex, samp, uv + float2(0.0, offset), 0.0), channel);
    return ninja_river_height_normal_samples(c, x, y, intensity);
}




float ninja_river_sine_height(float sample_r, float frequency, float weight, float limit, float sine_period, float4 channel) {
    let angle = max(min(sample_r * frequency, limit), -limit);
    let h = sample_r * weight + sin(angle * (6.283185307179586 / sine_period));
    return dot(float4(h), channel);
}

float3 ninja_river_sine_height_normal(Texture2D<float4> tex, SamplerState samp, float2 uv, float offset, float intensity, float4 channel, float frequency, float weight, float limit, float sine_period) {
    let c = ninja_river_sine_height(wp_sample(tex, samp, uv).r, frequency, weight, limit, sine_period, channel);
    let x = ninja_river_sine_height(wp_sample(tex, samp, uv + float2(offset, 0.0)).r, frequency, weight, limit, sine_period, channel);
    let y = ninja_river_sine_height(wp_sample(tex, samp, uv + float2(0.0, offset)).r, frequency, weight, limit, sine_period, channel);
    return ninja_river_height_normal_samples(c, x, y, intensity);
}



float2 ninja_river_tile1_uv(float2 mesh_uv, float2 tile_xy, float tiling, float2 offset, float2 pan, float time) {
    return mesh_uv * (tiling * tile_xy * tile_xy) + offset + pan * time;
}
float2 ninja_river_tile2_uv(float2 mesh_uv, float2 tile_xy, float tiling, float2 pan, float time) {
    return mesh_uv * (tiling * tile_xy) + pan * time;
}



float3 ninja_river_tile_normal(float3 n1, float3 n2, float tile2_mult, float2 velocity, float masked_by_velocity, float density_multiplier, float height_mask) {
    let vmask = max(1.0 - saturate(abs(velocity.x * velocity.y)), 1.0 - masked_by_velocity);
    return (n1 + n2 * tile2_mult) * density_multiplier * vmask * height_mask;
}

struct NinjaRiverNormalTerms {
    float3 combined;
    float flatten_amount;
    float3 additional;
};NinjaRiverNormalTerms ninja_river_normal_terms(float3 base_sim_normal, float3 tile_normal, NinjaRiverFlow flow, float2 velocity, NinjaRiverFlowParams p, float speed_power_const_exponent) {
    let speed = length(velocity);
    let rg = pow(flow.raw.rg, float2(0.45)) * 2.0 - float2(1.0);
    let density_mask = saturate(pow(flow.combined_density, p.density_pow));
    let strength = pow(speed, speed_power_const_exponent) * (p.normal_velocity_boost * 0.5) + p.normal_const;
    let combined = base_sim_normal + tile_normal + float3(rg * density_mask * strength, 1.0);
    let s = saturate(speed);
    return NinjaRiverNormalTerms(combined, 0.5, combined * float3(s, s, 1.0));
}



float ninja_river_edge_mask(float2 uv, float exponent, float horizontal, float vertical, float sine_period) {
    let w = pow(sin(uv * (0.5 * 6.283185307179586 / sine_period)), float2(exponent));
    return min(max(w.x, 1.0 - horizontal), max(w.y, 1.0 - vertical));
}




float ninja_river_wetmap_foam(float wetmap, float raw_flow_b, float edge_mask, float nearest_surface_cm, float foam_color, float detail_pow, float detail_mult) {
    let distance_nonnegative = max(nearest_surface_cm, 0.0);
    var r = 1.0;
    if (distance_nonnegative > 0.0) {
        r = saturate(2.0 / distance_nonnegative);
    }
    let band = edge_mask * (((1.0 - r) * r) * 50.0)
        * (saturate(wetmap) * (1.0 - saturate(pow(wetmap, 0.05))));
    return band * foam_color + band * (pow(raw_flow_b, detail_pow) * detail_mult);
}

struct NinjaRiverColorParams {
    float sim_velocity_mult;
    float sim_velocity_pow;
    float sim_velocity_clamp;
    float flow_velocity_pow;
    float flow_velocity_mult;
    float flow_velocity_clamp;
    float low_velocity_pow;
    float low_velocity_mult;
    float color_mult;
    float color_pow;
    float color_velocity_mult;
    float color_velocity_pow;
    float color_velocity_clamp;
    float color_velocity_fade_distance_cm;
    float foam_color;
    float foam_detail_pow;
    float foam_detail_mult;
};float ninja_river_velocity_flow_color(NinjaRiverSimChannels sim, float flow_b, NinjaRiverColorParams p) {
    let v = abs(sim.velocity.x * sim.velocity.y);
    let drive = min(pow((max(sim.divergence, 0.0) * 2.0 + v * 0.25)
        * p.sim_velocity_mult, p.sim_velocity_pow), p.sim_velocity_clamp);
    return min(pow(drive * flow_b, p.flow_velocity_pow) * p.flow_velocity_mult,
        p.flow_velocity_clamp) + pow(flow_b, p.low_velocity_pow) * p.low_velocity_mult;
}



NinjaRiverFlowParams ninja_lake_flow_params() {
    return NinjaRiverFlowParams(
        0.4,   
        1.3,   
        40.0,  
        float2(1.0, 1.0),
        float2(0.0, -0.008), 
        5.0,   
        0.0,   
        1.0,   
        1.6,   
        80.0,  
        1.0,   
        -0.3,  
        -1.0   
    );
}


NinjaRiverFlowResolved ninja_lake_flow_resolved() {
    return NinjaRiverFlowResolved(1.0, false, 1.0, 1.0, 0.5, 1.0, 0.5, 0.0, float3(0.002), false);
}
NinjaRiverColorParams ninja_lake_color_params() {
    
    
    
    return NinjaRiverColorParams(1.4, 2.4, 5.0, 1.4, 100.0, 100.0, 1.0, 0.0,
        0.5, 1.0, 0.04, 2.0, 10.0, 2000.0, 0.5, 2.0, 8.0);
}



float2 ninja_lake_foam_terms(NinjaRiverSimChannels sim, float flow_b, float density) {
    let c = ninja_lake_color_params();
    let amplified = ninja_river_velocity_flow_color(sim, flow_b, c);
    let body = 0.1875 * amplified * (pow(max(density, 0.0), c.color_pow) * c.color_mult);
    let tint = min(pow(abs(sim.velocity.x * sim.velocity.y), c.color_velocity_pow) * c.color_velocity_mult,
        c.color_velocity_clamp);
    return float2(body, tint);
}








float ninja_dense_wake_coverage_from_raw(NinjaRiverSimChannels sim, float3 raw) {
    let p = ninja_lake_flow_params();
    let r = ninja_lake_flow_resolved();
    let divergence_mask = saturate((1.0 - pow(saturate(-sim.divergence), 0.1)) * 4.0);
    let flow = ninja_river_flow_density(raw, 1.0, 1.0, p, r, divergence_mask);
    return saturate(ninja_lake_foam_terms(sim, flow.masked.b, 1.0).x);
}



float4 ninja_dense_wake_over(float3 color, float opacity, float wake, float3 foam_color) {
    let base = saturate(opacity);
    let w = saturate(wake);
    if (w <= 0.0) { return float4(color, base); }
    let retained = base * (1.0 - w);
    let coverage = w + retained;
    return float4((foam_color * w + color * retained) / coverage, coverage);
}




float3 ninja_river_large_white_color(NinjaRiverSimChannels sim, NinjaRiverFlow flow, NinjaRiverColorParams p, float3 color1, float camera_distance_cm, bool amplify_flow, bool add_velocity, float wetmap_foam, float altitude_luma) {
    var f = flow.masked.b;
    if (amplify_flow) { f = ninja_river_velocity_flow_color(sim, f, p); }
    var result = color1 * (f + pow(flow.combined_density, p.color_pow) * p.color_mult);
    if (add_velocity) {
        let v = min(pow(abs(sim.velocity.x * sim.velocity.y), p.color_velocity_pow)
            * p.color_velocity_mult, p.color_velocity_clamp);
        let fade = 1.0 - saturate((camera_distance_cm - p.color_velocity_fade_distance_cm)
            / p.color_velocity_fade_distance_cm);
        result += float3(v * fade);
    }
    return (result + float3(wetmap_foam)) * altitude_luma;
}

struct NinjaRiverRoughnessParams {
    float flow_mult;
    float flow_clamp;
    float main_roughness;
    float map_tiling;
    float map_clamp;
    float map_pow;
    float map_kill_radius_cm;
};float2 ninja_river_roughness_uv(float2 world_xy_cm, NinjaRiverRoughnessParams p) {
    return world_xy_cm * 0.0001 * p.map_tiling;
}




float ninja_river_large_white_roughness(float sim_density, float masked_flow_b, float final_graph_normal_x, float roughness_tex_r, float pixel_depth_cm, float two_sided_sign, float fluid_sim_roughness_mult, NinjaRiverRoughnessParams p) {
    let detail = min(pow(max(final_graph_normal_x, roughness_tex_r), p.map_pow), p.map_clamp)
        * saturate(pixel_depth_cm * (0.01 / p.map_kill_radius_cm));
    let flow = min(masked_flow_b * p.flow_mult, p.flow_clamp);
    return min(max(sim_density * fluid_sim_roughness_mult, flow + p.main_roughness + detail), two_sided_sign);
}






float ninja_river_medium_white_distance_density(float combined_density, float signed_distance_cm, float radius_cm, float exponent, float multiplier, float high_clamp) {
    let distance_density = min(pow(saturate(radius_cm / signed_distance_cm), exponent) * multiplier, high_clamp);
    return max(combined_density, distance_density);
}



float3 ninja_river_distance_color(float nearest_surface_cm, float radius_cm, float exponent, float multiplier, float high_clamp, float3 hue) {
    let d = max(nearest_surface_cm, 0.0);
    var q = 1.0;
    if (d > 0.0) { q = saturate(radius_cm / d); }
    return hue * min(pow(q, exponent) * multiplier, high_clamp);
}



float ninja_river_clear_tile_strength(float strength, float tile_density, float tile_mask_strength) {
    return strength * (tile_mask_strength * tile_density);
}
float2 ninja_river_clear_tile_uv_scale(float2 tiling, float tile_density, float threshold, float masked_tile) {
    return tiling - float2(round(saturate(tile_density * threshold)) * masked_tile);
}



float ninja_river_clear_water_depth(float scene_depth_without_water_cm, float pixel_depth_cm, float graph_wpo_correction_cm, float soften_depth_range, float soften_exponent) {
    return pow(saturate((scene_depth_without_water_cm - pixel_depth_cm - graph_wpo_correction_cm)
        / soften_depth_range), soften_exponent);
}
float ninja_river_clear_roughness(float raw_roughness, float water_depth_factor) {
    return max(pow(1.0 - water_depth_factor, 10.0), raw_roughness);
}


NinjaRiverFlowParams ninja_river_large_white_1_flow() {
    return NinjaRiverFlowParams(
        2.0, 
        1.2, 
        25.0, 
        float2(1.0, 1.0), 
        float2(-0.005, 0.005), 
        5.0, 
        0.7, 
        1.0, 
        2.0, 
        2000.0, 
        3.0, 
        -10.0, 
        -2.0, 
    );
}
NinjaRiverColorParams ninja_river_large_white_1_color() {
    return NinjaRiverColorParams(
        1.0, 
        10.0, 
        1.0, 
        0.75, 
        2.0, 
        10.0, 
        0.5, 
        0.1, 
        2.0, 
        3.0, 
        0.08, 
        1.0, 
        2.0, 
        10000.0, 
        0.1, 
        0.65, 
        40.0, 
    );
}
NinjaRiverRoughnessParams ninja_river_large_white_1_roughness() {
    return NinjaRiverRoughnessParams(
        1.0, 
        0.2, 
        0.03, 
        0.5, 
        0.1, 
        1.5, 
        200.0, 
    );
}
NinjaRiverFlowParams ninja_river_large_white_2_flow() {
    return NinjaRiverFlowParams(
        2.0, 
        1.2, 
        25.0, 
        float2(1.0, 1.0), 
        float2(-0.005, 0.005), 
        5.0, 
        0.7, 
        1.0, 
        2.0, 
        2000.0, 
        3.0, 
        2.0, 
        4.0, 
    );
}
NinjaRiverColorParams ninja_river_large_white_2_color() {
    return NinjaRiverColorParams(
        1.0, 
        3.0, 
        1.0, 
        0.5, 
        4.0, 
        10.0, 
        0.5, 
        0.25, 
        1.0, 
        2.0, 
        0.05, 
        1.0, 
        0.5, 
        10000.0, 
        0.1, 
        0.5, 
        50.0, 
    );
}
NinjaRiverRoughnessParams ninja_river_large_white_2_roughness() {
    return NinjaRiverRoughnessParams(
        5.0, 
        0.2, 
        0.01, 
        0.5, 
        0.1, 
        1.5, 
        200.0, 
    );
}
NinjaRiverFlowParams ninja_river_large_white_3_flow() {
    return NinjaRiverFlowParams(
        2.0, 
        1.2, 
        25.0, 
        float2(1.0, 1.0), 
        float2(-0.005, 0.005), 
        3.0, 
        0.7, 
        1.0, 
        1.6, 
        2000.0, 
        4.0, 
        2.0, 
        2.0, 
    );
}
NinjaRiverColorParams ninja_river_large_white_3_color() {
    return NinjaRiverColorParams(
        1.0, 
        4.0, 
        1.0, 
        0.3, 
        1.0, 
        10.0, 
        0.5, 
        0.5, 
        -0.5, 
        2.0, 
        0.08, 
        1.0, 
        2.0, 
        10000.0, 
        0.1, 
        0.5, 
        50.0, 
    );
}
NinjaRiverRoughnessParams ninja_river_large_white_3_roughness() {
    return NinjaRiverRoughnessParams(
        10.0, 
        0.2, 
        0.02, 
        0.5, 
        0.1, 
        1.5, 
        200.0, 
    );
}
NinjaRiverFlowParams ninja_river_large_white_4_flow() {
    return NinjaRiverFlowParams(
        1.5, 
        1.5, 
        25.0, 
        float2(1.0, 1.0), 
        float2(-0.005, 0.005), 
        4.0, 
        0.7, 
        10.0, 
        1.6, 
        500.0, 
        2.5, 
        -5.0, 
        -1.0, 
    );
}
NinjaRiverColorParams ninja_river_large_white_4_color() {
    return NinjaRiverColorParams(
        1.0, 
        2.0, 
        1.0, 
        0.5, 
        1.0, 
        10.0, 
        1.0, 
        0.0, 
        -0.5, 
        1.0, 
        0.1, 
        1.0, 
        2.0, 
        10000.0, 
        0.1, 
        1.0, 
        8.0, 
    );
}
NinjaRiverRoughnessParams ninja_river_large_white_4_roughness() {
    return NinjaRiverRoughnessParams(
        2.0, 
        0.2, 
        0.02, 
        0.5, 
        0.1, 
        1.5, 
        200.0, 
    );
}


