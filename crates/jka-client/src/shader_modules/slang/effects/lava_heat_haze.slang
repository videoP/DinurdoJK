// WP06: runtime-composed source candidate: lava_heat_haze
// Independent entry compilation; source ABI only, see port.json.
#include "composed_helpers.slang"
struct NinjaRiverSimChannels {
    float2 velocity;
    float density;
    float wetmap;
    float pressure;
    float divergence;
};
NinjaRiverSimChannels djk_make_NinjaRiverSimChannels(float2 p_velocity, float p_density, float p_wetmap, float p_pressure, float p_divergence) { NinjaRiverSimChannels v; v.velocity = p_velocity; v.density = p_density; v.wetmap = p_wetmap; v.pressure = p_pressure; v.divergence = p_divergence; return v; }

NinjaRiverSimChannels ninja_river_sim_channels(float4 vd, float4 pd, float inverse_density_on_alpha) {

    return djk_make_NinjaRiverSimChannels(vd.rg, djk_select(vd.b, vd.a, inverse_density_on_alpha > 0.0),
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
};
NinjaRiverFlowParams djk_make_NinjaRiverFlowParams(float p_strength, float p_speed, float p_uv_tile, float2 p_uv_tile_xy, float2 p_panning, float p_velocity_clamp, float p_velocity_masked_by_density, float p_density_clamp, float p_density_pow, float p_density_mult, float p_density_mask_pow, float p_normal_const, float p_normal_velocity_boost) { NinjaRiverFlowParams v; v.strength = p_strength; v.speed = p_speed; v.uv_tile = p_uv_tile; v.uv_tile_xy = p_uv_tile_xy; v.panning = p_panning; v.velocity_clamp = p_velocity_clamp; v.velocity_masked_by_density = p_velocity_masked_by_density; v.density_clamp = p_density_clamp; v.density_pow = p_density_pow; v.density_mult = p_density_mult; v.density_mask_pow = p_density_mask_pow; v.normal_const = p_normal_const; v.normal_velocity_boost = p_normal_velocity_boost; return v; }

struct NinjaRiverFlowResolved {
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
};
NinjaRiverFlowResolved djk_make_NinjaRiverFlowResolved(float p_min_density_mask_const_b, bool p_input_range_is_0_to_1, float p_subtract_3_const_b, float p_sample0_bias, float p_sample0_scale, float p_sample1_bias, float p_sample1_scale, float p_uv_offset_randomize, float3 p_color_add, bool p_density_invert) { NinjaRiverFlowResolved v; v.min_density_mask_const_b = p_min_density_mask_const_b; v.input_range_is_0_to_1 = p_input_range_is_0_to_1; v.subtract_3_const_b = p_subtract_3_const_b; v.sample0_bias = p_sample0_bias; v.sample0_scale = p_sample0_scale; v.sample1_bias = p_sample1_bias; v.sample1_scale = p_sample1_scale; v.uv_offset_randomize = p_uv_offset_randomize; v.color_add = p_color_add; v.density_invert = p_density_invert; return v; }

struct NinjaRiverFlow {
    float3 raw;
    float3 masked;
    float combined_density;
};
NinjaRiverFlow djk_make_NinjaRiverFlow(float3 p_raw, float3 p_masked, float p_combined_density) { NinjaRiverFlow v; v.raw = p_raw; v.masked = p_masked; v.combined_density = p_combined_density; return v; }

struct NinjaRiverFlowPhases {
    float2 uv0;
    float2 uv1;
    float blend;
};
NinjaRiverFlowPhases djk_make_NinjaRiverFlowPhases(float2 p_uv0, float2 p_uv1, float p_blend) { NinjaRiverFlowPhases v; v.uv0 = p_uv0; v.uv1 = p_uv1; v.blend = p_blend; return v; }

float2 ninja_river_flow_base_uv(float2 world_xy_cm, float pan_time, NinjaRiverFlowParams p, NinjaRiverFlowResolved r) {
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
    let uv = djk_select(base_uv, base_uv * 2.0 - float2(r.subtract_3_const_b), r.input_range_is_0_to_1);
    let uv0 = ((uv + displacement * (phase0 - 0.5)) + float2(r.sample0_bias)) * r.sample0_scale;
    let uv1 = ((uv + displacement * (phase1 - 0.5)) + float2(r.sample1_bias)) * r.sample1_scale;
    return djk_make_NinjaRiverFlowPhases(uv0, uv1, abs((phase0 - 0.5) * 2.0));
}

float3 ninja_river_flow_raw(Texture2D<float4> tex, SamplerState samp, NinjaRiverFlowPhases phases) {
    let a = tex.Sample(samp, phases.uv0).rgb;
    let b = tex.Sample(samp, phases.uv1).rgb;
    return lerp(a, b, phases.blend);
}

NinjaRiverFlow ninja_river_large_white_flow(float3 raw, float density, float masked_tile_density, NinjaRiverFlowParams p, NinjaRiverFlowResolved r) {
    let d = min(density + masked_tile_density, p.density_clamp);
    return ninja_river_flow_density(raw, d, d, p, r, 1.0);
}

NinjaRiverFlow ninja_river_flow_density(float3 raw, float d, float combined_density, NinjaRiverFlowParams p, NinjaRiverFlowResolved r, float water_depth_factor) {
    let base = djk_select(raw, float3(1.0) - raw, r.density_invert);
    let f = max(r.color_add, pow(base, float3(p.density_pow)) * p.density_mult)
        * water_depth_factor * pow(d, p.density_mask_pow);
    return djk_make_NinjaRiverFlow(raw, f, combined_density);
}

float3 ninja_river_height_normal_samples(float center, float x, float y, float intensity) {
    return cross(float3(1.0, 0.0, (x - center) * intensity),
        float3(0.0, 1.0, (y - center) * intensity));
}

float3 ninja_river_height_normal(Texture2D<float4> tex, SamplerState samp, float2 uv, float offset, float intensity, float4 channel) {
    let c = dot(tex.Sample(samp, uv), channel);
    let x = dot(tex.Sample(samp, uv + float2(offset, 0.0)), channel);
    let y = dot(tex.Sample(samp, uv + float2(0.0, offset)), channel);
    return ninja_river_height_normal_samples(c, x, y, intensity);
}

float3 ninja_river_height_normal_level(Texture2D<float4> tex, SamplerState samp, float2 uv, float offset, float intensity, float4 channel) {
    let c = dot(tex.SampleLevel(samp, uv, 0.0), channel);
    let x = dot(tex.SampleLevel(samp, uv + float2(offset, 0.0), 0.0), channel);
    let y = dot(tex.SampleLevel(samp, uv + float2(0.0, offset), 0.0), channel);
    return ninja_river_height_normal_samples(c, x, y, intensity);
}

float ninja_river_sine_height(float sample_r, float frequency, float weight, float limit, float sine_period, float4 channel) {
    let angle = max(min(sample_r * frequency, limit), -limit);
    let h = sample_r * weight + sin(angle * (6.283185307179586 / sine_period));
    return dot(float4(h), channel);
}

float3 ninja_river_sine_height_normal(Texture2D<float4> tex, SamplerState samp, float2 uv, float offset, float intensity, float4 channel, float frequency, float weight, float limit, float sine_period) {
    let c = ninja_river_sine_height(tex.Sample(samp, uv).r, frequency, weight, limit, sine_period, channel);
    let x = ninja_river_sine_height(tex.Sample(samp, uv + float2(offset, 0.0)).r, frequency, weight, limit, sine_period, channel);
    let y = ninja_river_sine_height(tex.Sample(samp, uv + float2(0.0, offset)).r, frequency, weight, limit, sine_period, channel);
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
};
NinjaRiverNormalTerms djk_make_NinjaRiverNormalTerms(float3 p_combined, float p_flatten_amount, float3 p_additional) { NinjaRiverNormalTerms v; v.combined = p_combined; v.flatten_amount = p_flatten_amount; v.additional = p_additional; return v; }

NinjaRiverNormalTerms ninja_river_normal_terms(float3 base_sim_normal, float3 tile_normal, NinjaRiverFlow flow, float2 velocity, NinjaRiverFlowParams p, float speed_power_const_exponent) {
    let speed = length(velocity);
    let rg = pow(flow.raw.rg, float2(0.45)) * 2.0 - float2(1.0);
    let density_mask = saturate(pow(flow.combined_density, p.density_pow));
    let strength = pow(speed, speed_power_const_exponent) * (p.normal_velocity_boost * 0.5) + p.normal_const;
    let combined = base_sim_normal + tile_normal + float3(rg * density_mask * strength, 1.0);
    let s = saturate(speed);
    return djk_make_NinjaRiverNormalTerms(combined, 0.5, combined * float3(s, s, 1.0));
}

float ninja_river_edge_mask(float2 uv, float exponent, float horizontal, float vertical, float sine_period) {
    let w = pow(sin(uv * (0.5 * 6.283185307179586 / sine_period)), float2(exponent));
    return min(max(w.x, 1.0 - horizontal), max(w.y, 1.0 - vertical));
}

float ninja_river_wetmap_foam(float wetmap, float raw_flow_b, float edge_mask, float nearest_surface_cm, float foam_color, float detail_pow, float detail_mult) {
    let distance_nonnegative = max(nearest_surface_cm, 0.0);
    var r = 1.0;
    if ((distance_nonnegative > 0.0)) {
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
};
NinjaRiverColorParams djk_make_NinjaRiverColorParams(float p_sim_velocity_mult, float p_sim_velocity_pow, float p_sim_velocity_clamp, float p_flow_velocity_pow, float p_flow_velocity_mult, float p_flow_velocity_clamp, float p_low_velocity_pow, float p_low_velocity_mult, float p_color_mult, float p_color_pow, float p_color_velocity_mult, float p_color_velocity_pow, float p_color_velocity_clamp, float p_color_velocity_fade_distance_cm, float p_foam_color, float p_foam_detail_pow, float p_foam_detail_mult) { NinjaRiverColorParams v; v.sim_velocity_mult = p_sim_velocity_mult; v.sim_velocity_pow = p_sim_velocity_pow; v.sim_velocity_clamp = p_sim_velocity_clamp; v.flow_velocity_pow = p_flow_velocity_pow; v.flow_velocity_mult = p_flow_velocity_mult; v.flow_velocity_clamp = p_flow_velocity_clamp; v.low_velocity_pow = p_low_velocity_pow; v.low_velocity_mult = p_low_velocity_mult; v.color_mult = p_color_mult; v.color_pow = p_color_pow; v.color_velocity_mult = p_color_velocity_mult; v.color_velocity_pow = p_color_velocity_pow; v.color_velocity_clamp = p_color_velocity_clamp; v.color_velocity_fade_distance_cm = p_color_velocity_fade_distance_cm; v.foam_color = p_foam_color; v.foam_detail_pow = p_foam_detail_pow; v.foam_detail_mult = p_foam_detail_mult; return v; }

float ninja_river_velocity_flow_color(NinjaRiverSimChannels sim, float flow_b, NinjaRiverColorParams p) {
    let v = abs(sim.velocity.x * sim.velocity.y);
    let drive = min(pow((max(sim.divergence, 0.0) * 2.0 + v * 0.25)
        * p.sim_velocity_mult, p.sim_velocity_pow), p.sim_velocity_clamp);
    return min(pow(drive * flow_b, p.flow_velocity_pow) * p.flow_velocity_mult,
        p.flow_velocity_clamp) + pow(flow_b, p.low_velocity_pow) * p.low_velocity_mult;
}

NinjaRiverFlowParams ninja_lake_flow_params() {
    return djk_make_NinjaRiverFlowParams(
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
    return djk_make_NinjaRiverFlowResolved(1.0, false, 1.0, 1.0, 0.5, 1.0, 0.5, 0.0, float3(0.002), false);
}
NinjaRiverColorParams ninja_lake_color_params() {

    return djk_make_NinjaRiverColorParams(1.4, 2.4, 5.0, 1.4, 100.0, 100.0, 1.0, 0.0,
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
    if ((w <= 0.0)) { return float4(color, base); }
    let retained = base * (1.0 - w);
    let coverage = w + retained;
    return float4((foam_color * w + color * retained) / coverage, coverage);
}

float3 ninja_river_large_white_color(NinjaRiverSimChannels sim, NinjaRiverFlow flow, NinjaRiverColorParams p, float3 color1, float camera_distance_cm, bool amplify_flow, bool add_velocity, float wetmap_foam, float altitude_luma) {
    var f = flow.masked.b;
    if ((amplify_flow)) { f = ninja_river_velocity_flow_color(sim, f, p); }
    var result = color1 * (f + pow(flow.combined_density, p.color_pow) * p.color_mult);
    if ((add_velocity)) {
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
};
NinjaRiverRoughnessParams djk_make_NinjaRiverRoughnessParams(float p_flow_mult, float p_flow_clamp, float p_main_roughness, float p_map_tiling, float p_map_clamp, float p_map_pow, float p_map_kill_radius_cm) { NinjaRiverRoughnessParams v; v.flow_mult = p_flow_mult; v.flow_clamp = p_flow_clamp; v.main_roughness = p_main_roughness; v.map_tiling = p_map_tiling; v.map_clamp = p_map_clamp; v.map_pow = p_map_pow; v.map_kill_radius_cm = p_map_kill_radius_cm; return v; }

float2 ninja_river_roughness_uv(float2 world_xy_cm, NinjaRiverRoughnessParams p) {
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
    if ((d > 0.0)) { q = saturate(radius_cm / d); }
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
    return djk_make_NinjaRiverFlowParams(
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
        -2.0);
}
NinjaRiverColorParams ninja_river_large_white_1_color() {
    return djk_make_NinjaRiverColorParams(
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
        40.0);
}
NinjaRiverRoughnessParams ninja_river_large_white_1_roughness() {
    return djk_make_NinjaRiverRoughnessParams(
        1.0, 
        0.2, 
        0.03, 
        0.5, 
        0.1, 
        1.5, 
        200.0);
}
NinjaRiverFlowParams ninja_river_large_white_2_flow() {
    return djk_make_NinjaRiverFlowParams(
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
        4.0);
}
NinjaRiverColorParams ninja_river_large_white_2_color() {
    return djk_make_NinjaRiverColorParams(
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
        50.0);
}
NinjaRiverRoughnessParams ninja_river_large_white_2_roughness() {
    return djk_make_NinjaRiverRoughnessParams(
        5.0, 
        0.2, 
        0.01, 
        0.5, 
        0.1, 
        1.5, 
        200.0);
}
NinjaRiverFlowParams ninja_river_large_white_3_flow() {
    return djk_make_NinjaRiverFlowParams(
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
        2.0);
}
NinjaRiverColorParams ninja_river_large_white_3_color() {
    return djk_make_NinjaRiverColorParams(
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
        50.0);
}
NinjaRiverRoughnessParams ninja_river_large_white_3_roughness() {
    return djk_make_NinjaRiverRoughnessParams(
        10.0, 
        0.2, 
        0.02, 
        0.5, 
        0.1, 
        1.5, 
        200.0);
}
NinjaRiverFlowParams ninja_river_large_white_4_flow() {
    return djk_make_NinjaRiverFlowParams(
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
        -1.0);
}
NinjaRiverColorParams ninja_river_large_white_4_color() {
    return djk_make_NinjaRiverColorParams(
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
        8.0);
}
NinjaRiverRoughnessParams ninja_river_large_white_4_roughness() {
    return djk_make_NinjaRiverRoughnessParams(
        2.0, 
        0.2, 
        0.02, 
        0.5, 
        0.1, 
        1.5, 
        200.0);
}

struct NinjaLavaSurface {
    float3 base_color;
    float3 emissive;
    float3 normal_ts;
    float roughness;
    float specular;
};
NinjaLavaSurface djk_make_NinjaLavaSurface(float3 p_base_color, float3 p_emissive, float3 p_normal_ts, float p_roughness, float p_specular) { NinjaLavaSurface v; v.base_color = p_base_color; v.emissive = p_emissive; v.normal_ts = p_normal_ts; v.roughness = p_roughness; v.specular = p_specular; return v; }

struct NinjaLavaInputs {
    float2 world_xy_cm;
    float time;
    float2 sim_uv;
    float two_sided_sign;
    float crust_flow;
};
NinjaLavaInputs djk_make_NinjaLavaInputs(float2 p_world_xy_cm, float p_time, float2 p_sim_uv, float p_two_sided_sign, float p_crust_flow) { NinjaLavaInputs v; v.world_xy_cm = p_world_xy_cm; v.time = p_time; v.sim_uv = p_sim_uv; v.two_sided_sign = p_two_sided_sign; v.crust_flow = p_crust_flow; return v; }

static const float3 NINJA_LAVA_COLOR1 = float3(0.0, 0.0, 0.0);
static const float3 NINJA_LAVA_COLOR2 = float3(4.0, 0.064195, 0.0);
static const float NINJA_LAVA_EMISSIVE_MULT = 10.0; 
static const float NINJA_LAVA_COLOR_POW = 1.5;      

NinjaRiverFlowParams ninja_lava_flow_params() {
    return djk_make_NinjaRiverFlowParams(
        0.2,  
        0.5,  
        48.0, 
        float2(1.0, 1.0), 
        float2(0.0, 0.0), 
        5.0,  
        0.1,  
        1.0,  
        0.05, 
        1.1,  
        0.25, 
        1.0,  
        0.0   
    );
}

NinjaRiverFlowResolved ninja_lava_flow_resolved() {
    return djk_make_NinjaRiverFlowResolved(1.0, false, 1.0, 1.0, 0.5, 1.0, 0.5, 0.0, float3(0.0), false);
}

float2 ninja_lava_tile1_uv(float2 world_xy_cm, float time) {
    return ninja_river_tile1_uv(world_xy_cm * 0.0001, float2(1.0), 4.0,
        float2(0.0), float2(0.001, -0.001), time);
}

float ninja_lava_signed_pow(float x, float y) { return sign(x) * pow(abs(x), y); }

float ninja_lava_tile_density(float tile1_b) {
    return pow(max(tile1_b, 0.0), 2.0) * -0.5;
}

float3 ninja_lava_wpo_cm(float sim_density, float tile1_b, float3 normal_ws) {
    let sim = clamp(normal_ws * (ninja_lava_signed_pow(sim_density, 1.0) * 40.0) + normal_ws * -10.0,
        float3(-100.0), float3(100.0));
    let tile = clamp(normal_ws * (-80.0 * ninja_lava_signed_pow(tile1_b, 1.0)),
        float3(-100.0), float3(100.0));
    return (sim + tile) * normal_ws;
}

float4 ninja_lava_sim(Texture2D<float4> sim_tex, SamplerState sim_sampler, float2 uv) {
    return sim_tex.SampleLevel(sim_sampler, uv, 0.0);
}

NinjaLavaSurface ninja_lava_surface(Texture2D<float4> flow_tex, SamplerState flow_sampler, Texture2D<float4> tile_tex, SamplerState tile_sampler, Texture2D<float4> sim_tex, SamplerState sim_sampler, NinjaLavaInputs i) {
    let sim = ninja_lava_sim(sim_tex, sim_sampler, i.sim_uv);

    let sim_normal = ninja_river_height_normal_level(sim_tex, sim_sampler, i.sim_uv, 0.004, -2.0,
        float4(0.0, 0.0, 1.0, 0.0));
    return ninja_lava_surface_with_sim(flow_tex, flow_sampler, tile_tex, tile_sampler, sim, sim_normal, i);
}

NinjaLavaSurface ninja_lava_surface_with_sim(Texture2D<float4> flow_tex, SamplerState flow_sampler, Texture2D<float4> tile_tex, SamplerState tile_sampler, float4 sim, float3 sim_normal, NinjaLavaInputs i) {
    let p = ninja_lava_flow_params();
    let r = ninja_lava_flow_resolved();
    let sim_density = sim.b;
    let tile_uv = ninja_lava_tile1_uv(i.world_xy_cm, i.time);
    let tile1 = tile_tex.SampleLevel(tile_sampler, tile_uv, 0.0);
    let tile_density = ninja_lava_tile_density(tile1.b);

    let masked_tile = sim_density * tile_density;

    let velocity = tile1.rg + sim.rg;
    let base_uv = ninja_river_flow_base_uv(i.world_xy_cm, i.time, p, r);
    let combined_for_mask = min(sim_density + masked_tile, p.density_clamp);

    var flow_velocity = velocity;
    if ((i.crust_flow > 0.0)) {
        let crust = smoothstep(0.82, 0.96, combined_for_mask);
        flow_velocity *= 1.0 - i.crust_flow * crust;
    }
    let phases = ninja_river_flow_phases(base_uv, i.time, flow_velocity, combined_for_mask, p, r);
    let raw = ninja_river_flow_raw(flow_tex, flow_sampler, phases);

    let flow = ninja_river_large_white_flow(raw, sim_density, masked_tile, p, r);
    let combined = flow.combined_density;

    let alpha = flow.masked.b * pow(combined, NINJA_LAVA_COLOR_POW);
    let tone = lerp(NINJA_LAVA_COLOR2, NINJA_LAVA_COLOR1, alpha);

    let roughness = min(max(sim_density * 0.0, max(tile_density * -1.0 + 0.43, -999.0)), i.two_sided_sign);

    let n1 = ninja_river_height_normal_level(tile_tex, tile_sampler, tile_uv, 0.002, -30.0,
        float4(0.0, 0.0, 1.0, 0.0));
    let n2 = float3(0.0, 0.0, 1.0);
    let tile_normal = ninja_river_tile_normal(n1, n2, 0.25, sim.rg, 0.0, pow(max(sim_density, 0.0), 2.0), 1.0);

    let terms = ninja_river_normal_terms(sim_normal, tile_normal, flow, sim.rg, p, 2.0);

    return djk_make_NinjaLavaSurface(
        tone,
        max(tone * NINJA_LAVA_EMISSIVE_MULT, float3(0.0)),
        terms.combined * i.two_sided_sign,
        roughness,
        0.5);
}

struct Camera {
    column_major float4x4 view_proj;
    float4 camera_pos_time;
};
[[vk::binding(0, 0)]] ConstantBuffer<Camera> camera : register(b0, space0);

struct LavaActivity {
    float4 centre_radius;
    float4 phase_strength;
};
struct LavaParams {
    float4 time_origin;
    float4 window;
    LavaActivity activity[8];
    float4 lod_times;
    float4 acid_color;
};
[[vk::binding(0, 1)]] ConstantBuffer<LavaParams> lava : register(b0, space1);
[[vk::binding(1, 1)]] Texture2D<float4> lava_tile : register(t1, space1);
[[vk::binding(2, 1)]] SamplerState lava_tile_sampler : register(s2, space1);
[[vk::binding(3, 1)]] Texture2D<float4> lava_flow : register(t3, space1);
[[vk::binding(4, 1)]] SamplerState lava_flow_sampler : register(s4, space1);
[[vk::binding(5, 1)]] Texture2D<float4> lava_sim : register(t5, space1);
[[vk::binding(6, 1)]] SamplerState lava_sim_sampler : register(s6, space1);
[[vk::binding(7, 1)]] Texture2D<float4> lava_lod_medium : register(t7, space1);
[[vk::binding(8, 1)]] Texture2D<float4> lava_lod_far : register(t8, space1);

static const float LAVA_CM_PER_UNIT = 2.54;

struct LavaVertexOut {
    float4 clip : SV_Position;
    [[vk::location(0)]] float3 world_cm : TEXCOORD0;
    [[vk::location(1)]] float3 ambient : TEXCOORD1;
    [[vk::location(2)]] float3 directed : TEXCOORD2;
    [[vk::location(3)]] float3 light_dir : TEXCOORD3;
    [[vk::location(4)]] float2 slope : TEXCOORD4;
    [[vk::location(5)]] float2 flow_shift : TEXCOORD5;
    [[vk::location(6)]] float base_z : TEXCOORD6;
    [[vk::location(7)]] float3 tint : TEXCOORD7;
};
float3 lava_ue_cm(float3 render) {
    return float3(render.x, -render.z, render.y) * LAVA_CM_PER_UNIT;
}

float2 lava_sim_uv(float2 world_xy_cm) {
    return (world_xy_cm - lava.time_origin.zw) / lava.window.x + float2(0.5);
}

float3 lava_activity(float3 world) {
    var result = float3(0.0);
    if ((lava.window.z == 0.0)) { return result; }
    for (var k = 0u; k < djk_select(4u, 8u, FLUID_ACID); k++) {
        let e = lava.activity[k];
        if ((e.phase_strength.y <= 0.0 || abs(world.z - e.centre_radius.z) > 40.0)) { continue; }
        let d = world.xy - e.centre_radius.xy;
        let radius = max(e.centre_radius.w, 1.0);
        let q = dot(d, d) / (radius * radius);
        if ((q >= 1.0)) { continue; }
        let t = e.phase_strength.x;
        var amplitude = 0.0;
        if ((e.phase_strength.z > 0.5)) {
            amplitude = 42.0 * sin(3.14159265 * clamp(t, 0.0, 1.0));
        } else {
            
            let grow = smoothstep(0.0, 0.55, t);
            let collapse = 1.0 - smoothstep(0.55, 0.68, t);
            let settling = smoothstep(0.55, 0.68, t) * (1.0 - smoothstep(0.68, 1.0, t));
            amplitude = (55.0 * grow * collapse - 12.0 * settling) * e.phase_strength.w;
        }
        let falloff = 1.0 - q;
        if ((FLUID_ACID)) { amplitude *= djk_select(0.56, 0.32, e.phase_strength.z > 0.5); }
        let gradient = -4.0 * amplitude * falloff * d / (radius * radius);
        result += e.phase_strength.y * float3(amplitude * falloff * falloff, gradient);
        if ((FLUID_ACID && e.phase_strength.z < 0.5 && t > 0.55)) {
            
            let age = clamp((t - 0.55) / 0.45, 0.0, 1.0);
            let rr = sqrt(q);
            let u = (rr - lerp(0.23, 0.84, age)) / 0.16;
            let rim = max(1.0 - u*u, 0.0);
            let a = 8.0 * sin(3.14159265 * age) * e.phase_strength.w * falloff;
            let dhdr = -4.0 * a * rim * u / 0.16 - 2.0 * rr * 8.0 * sin(3.14159265 * age) * e.phase_strength.w * rim * rim;
            let grad = dhdr * d / max(rr * radius * radius, 1e-4);
            result += e.phase_strength.y * float3(a * rim * rim, grad);
        }
    }
    
    if ((abs(result.x) > 100.0)) {
        result = float3(clamp(result.x, -100.0, 100.0), 0.0, 0.0);
    }
    return result;
}

float lava_hash(int2 c) {
    var h = (asuint(c.x) * 0x8da6b343u) ^ (asuint(c.y) * 0xd8163841u);
    h = (h ^ (h >> 15u)) * 0x2c1b3c6du;
    h = (h ^ (h >> 12u)) * 0x297a2d39u;
    return float(h >> 8u) / 16777216.0;
}
float lava_value_noise(float2 p) {
    let i = int2(floor(p));
    let f = frac(p);
    let u = f * f * (3.0 - 2.0 * f);
    return lerp(lerp(lava_hash(i), lava_hash(i + int2(1, 0)), u.x),
        lerp(lava_hash(i + int2(0, 1)), lava_hash(i + int2(1, 1)), u.x), u.y);
}

float2 lava_activity_heat(float3 world, float crust) {
    var heat = 0.0;
    var temperature = 0.0;
    for (var k = 0u; k < 4u; k++) {
        let e = lava.activity[k];
        
        if ((e.phase_strength.y <= 0.0 || abs(world.z - e.centre_radius.z) > 200.0)) { continue; }
        let d = world.xy - e.centre_radius.xy;
        let radius = max(e.centre_radius.w, 1.0);
        let q = dot(d, d) / (radius * radius);
        if ((q >= 1.0)) { continue; }
        let t = e.phase_strength.x;
        var open = 0.0;
        var close = 0.0;
        var peak = 0.0;
        if ((e.phase_strength.z > 0.5)) {
            open = smoothstep(0.0, 0.4, t);
            close = smoothstep(0.45, 1.0, t);
            peak = 0.65;
        } else {
            open = smoothstep(0.3, 0.58, t);
            close = smoothstep(0.62, 1.0, t);
            peak = 0.9;
        }
        let seed = frac(e.centre_radius.xy * 0.0137) * 97.0;
        let noise = 0.62 * lava_value_noise(d / 38.0 + seed) + 0.38 * lava_value_noise(d / 13.0 + seed.yx * 1.7);
        let hot = (1.0 - sqrt(q)) * 0.75 + noise * 0.45 - crust * 0.35;
        
        let threshold = lerp(lerp(1.3, 0.05, open), 1.3, close);
        let cover = smoothstep(threshold, threshold + 0.12, hot);
        let local = e.phase_strength.y * peak * cover * (1.0 - 0.35 * close);
        if ((local > heat)) {
            heat = local;
            temperature = smoothstep(threshold, threshold + 0.45, hot);
        }
    }
    return float2(saturate(heat), temperature);
}

float lava_displacement_density(float3 position, float2 xy, float time) {
    if ((lava.lod_times.x == 0.0)) {
        return lava_tile.SampleLevel(lava_tile_sampler, ninja_lava_tile1_uv(xy, time), 0.0).b;
    }
    let d = distance(position, camera.camera_pos_time.xyz);
    if ((d <= 4096.0)) {
        return lava_tile.SampleLevel(lava_tile_sampler, ninja_lava_tile1_uv(xy, time), 0.0).b;
    }
    if ((d >= 8704.0)) {
        return lava_lod_far.SampleLevel(lava_tile_sampler, ninja_lava_tile1_uv(xy, lava.lod_times.z), 0.0).b;
    }
    let medium = lava_lod_medium.SampleLevel(lava_tile_sampler, ninja_lava_tile1_uv(xy, lava.lod_times.y), 0.0).b;
    if ((d < 4608.0)) {
        let live = lava_tile.SampleLevel(lava_tile_sampler, ninja_lava_tile1_uv(xy, time), 0.0).b;
        return lerp(live, medium, smoothstep(4096.0, 4608.0, d));
    }
    if ((d <= 8192.0)) { return medium; }
    let far = lava_lod_far.SampleLevel(lava_tile_sampler, ninja_lava_tile1_uv(xy, lava.lod_times.z), 0.0).b;
    return lerp(medium, far, smoothstep(8192.0, 8704.0, d));
}

NinjaLavaSurface lava_shade_at(float3 world_cm, float2 flow_shift, float2 slope, bool front) {
    var s = ninja_lava_surface(lava_flow, lava_flow_sampler, lava_tile, lava_tile_sampler,
        lava_sim, lava_sim_sampler,
        djk_make_NinjaLavaInputs(world_cm.xy + flow_shift, lava.time_origin.x, lava_sim_uv(world_cm.xy),
            djk_select(-1.0, 1.0, front), lava.window.y));
    if ((lava.window.z > 0.0)) {
        
        let crust = 1.0 - saturate(s.base_color.r / NINJA_LAVA_COLOR2.r);
        let activity = lava_activity_heat(world_cm, crust);

        let molten = NINJA_LAVA_COLOR2 * lerp(0.2, 0.65, activity.y) * activity.x;
        s.base_color = max(s.base_color, molten);
        s.emissive = max(s.emissive, molten * NINJA_LAVA_EMISSIVE_MULT);
        s.normal_ts -= float3(slope, 0.0) * djk_select(-1.0, 1.0, front);
    }
    return s;
}

static const bool FLUID_ACID = false;

struct HazeUniform {
    float4 params;
    float4 inv_size;
};

[[vk::binding(0, 2)]] ConstantBuffer<HazeUniform> haze : register(b0, space2);
[[vk::binding(1, 2)]] Texture2D<float4> haze_source : register(t1, space2);
[[vk::binding(2, 2)]] Texture3D<float4> haze_curl : register(t2, space2);
[[vk::binding(3, 2)]] SamplerState haze_repeat : register(s3, space2);
[[vk::binding(4, 2)]] SamplerState haze_clamp : register(s4, space2);

struct Body {
    float4 lo;
    float4 hi;
    float4 grid;
    uint4 dims;
};

struct Params {
    column_major float4x4 inv_view_proj;
    float4 eye_height;
    uint4 count;
    Body bodies[16];
};

[[vk::binding(3, 0)]] ConstantBuffer<Params> volume : register(b3, space0);
[[vk::binding(1, 0)]] StructuredBuffer<float> exposure : register(t1, space0);
[[vk::binding(2, 0)]] Texture2D<float4> radial_depth : register(t2, space0);

[shader("vertex")]
float4 vertex_main(uint i : SV_VertexID) : SV_Position {
    float2 p[3] = {float2(-1.0, -1.0), float2(3.0, -1.0), float2(-1.0, 3.0)};
    return float4(p[i], 0.0, 1.0);
}

float2 ray_interval(float3 eye, float3 ray, Body b) {
    
    let safe_ray = djk_select(ray, djk_select(float3(-1e-6), float3(1e-6), ray >= float3(0.0)), abs(ray) < float3(1e-6));
    let a = (b.lo.xyz - eye) / safe_ray;
    let z = (b.hi.xyz - eye) / safe_ray;
    let lo = min(a, z);
    let hi = max(a, z);
    return float2(max(max(lo.x, lo.y), lo.z), min(min(hi.x, hi.y), hi.z));
}

float cell_weight(Body b, int2 c, float h) {
    let dims = int2(b.dims.xy);
    if ((any(c < int2(0)) || any(c >= dims))) { return 0.0; }
    let ceiling = exposure[b.dims.z + uint(c.y * dims.x + c.x)];

    if ((ceiling <= 0.0)) { return 0.0; }
    return 1.0 - smoothstep(ceiling - 16.0, ceiling, h);
}

float hot_air(Body b, float3 p) {
    let h = p.y - b.grid.w;
    let g = (p.xz - b.grid.xy) / b.grid.z - float2(0.5);
    let c = int2(floor(g));
    let f = frac(g);
    let a = lerp(cell_weight(b, c, h), cell_weight(b, c + int2(1, 0), h), f.x);
    let z = lerp(cell_weight(b, c + int2(0, 1), h), cell_weight(b, c + int2(1, 1), h), f.x);

    let height = h / max(volume.eye_height.w, 1.0);
    return lerp(a, z, f.y) * smoothstep(0.025, 0.25, height)
        * (1.0 - smoothstep(0.35, 1.0, height));
}

[shader("fragment")]
float4 gather_main(float4 position : SV_Position) : SV_Target0 {
    let debug = volume.count.y;
    
    if ((debug == 5u)) { return float4(0.0, 2.0, 2.0, 0.65); }
    let uv = position.xy * haze.inv_size.xy;
    let pixel = int2(position.xy);
    let depth = radial_depth.Load(int3(pixel, 0)).r;
    let eye = volume.eye_height.xyz;
    
    let clip = float4(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.5, 1.0);
    let world = mul(volume.inv_view_proj, clip);
    let ray = normalize(world.xyz / world.w - eye);
    var strongest = 0.0;
    var sample_distance = 0.0;
    var near_distance = 0.0;
    var source_plane = eye.y;
    for (var i = 0u; i < volume.count.x; i += 1u) {
        let b = volume.bodies[i];
        let interval = ray_interval(eye, ray, b);
        let start = max(interval.x, 0.0);
        let end = min(interval.y, depth);
        if ((end <= start)) { continue; }

        let span = end - start;
        let step = span / 6.0;
        var weight = 0.0;
        var distance_sum = 0.0;
        var first = end;
        for (var j = 0u; j < 6u; j += 1u) {
            let t = start + (float(j) + 0.5) * step;
            let w = hot_air(b, eye + ray * t);
            weight += w;
            distance_sum += w * t;
            if ((w > 0.01)) { first = min(first, t); }
        }
        
        let mask = clamp((weight / 6.0) * min(span, 96.0) / 40.0, 0.0, 1.0);
        if ((mask > strongest && weight > 0.001)) {
            strongest = mask;
            sample_distance = distance_sum / weight;
            near_distance = first;
            source_plane = b.grid.w;
        }
    }
    if ((debug == 1u)) {
        if ((strongest <= 0.001)) { discard; }
        return float4(0.0, 3.0, 0.0, clamp(0.2 + strongest, 0.0, 0.95));
    }
    let p = eye + ray * sample_distance;

    let source = lava_ue_cm(float3(p.x, source_plane, p.z));
    let activity = lava_activity(source);
    let surface = lava_shade_at(source + float3(0.0, 0.0, activity.x),
        activity.yz * 40.0, activity.yz, true);
    let molten = saturate(surface.emissive.r / (NINJA_LAVA_COLOR2.r * NINJA_LAVA_EMISSIVE_MULT));

    let heat = smoothstep(0.025, 0.22, molten);
    if ((debug == 2u)) {
        if ((strongest <= 0.001)) { discard; }
        return float4(2.0 * (1.0 - heat), 3.0 * heat, 0.0, 0.8);
    }
    if ((debug != 3u)) { strongest *= heat; }
    if ((strongest < 0.004)) { discard; }
    let t = haze.params.x;
    
    let curl_uv = p / 96.0 - float3(0.0, haze.params.w * t, -0.25 * t);
    let curl = clamp(haze_curl.SampleLevel(haze_repeat, curl_uv, 0.0).xy * haze.params.z,
        float2(-1.5), float2(1.5));
    let aspect = haze.inv_size.x / haze.inv_size.y;

    let distance_fade = lerp(1.0, 0.45, smoothstep(128.0, 2048.0, sample_distance));
    let amplitude = haze.params.y * 0.005 * distance_fade;
    
    let debug_amplitude = 0.030 * distance_fade;
    let offset = curl * float2(aspect, 1.0)
        * djk_select(amplitude, debug_amplitude, debug == 3u || debug == 4u);
    let size = int2(djk_dimensions(radial_depth));
    let moved = clamp(int2((uv + offset) * float2(size)), int2(0), size - int2(1));
    
    let valid = radial_depth.Load(int3(moved, 0)).r >= near_distance;
    if ((!valid)) { discard; }
    let color = haze_source.SampleLevel(haze_clamp, uv + offset, 0.0).rgb;

    let opacity = djk_select(strongest * 0.50, min(strongest * 2.0, 1.0), debug == 3u || debug == 4u);
    return float4(color, opacity);
}

[shader("fragment")]
float4 apply_main(float4 position : SV_Position) : SV_Target0 {
    let gathered = haze_source.SampleLevel(haze_clamp, position.xy * haze.inv_size.zw, 0.0);
    if ((gathered.a < 0.004)) { discard; }
    return gathered;
}
