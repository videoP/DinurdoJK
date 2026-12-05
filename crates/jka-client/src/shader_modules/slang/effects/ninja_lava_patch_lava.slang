// WP06: runtime-composed source candidate: ninja_lava_patch_lava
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

static const bool FLUID_ACID = false;
static const float FLUID_RIVER_CM = 2.5; static const uint FLUID_BLOCK = 16u;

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

[shader("vertex")]
LavaVertexOut lava_vertex([[vk::location(0)]] float3 position : TEXCOORD0, [[vk::location(1)]] float3 normal : TEXCOORD1, [[vk::location(2)]] float3 ambient : TEXCOORD2, [[vk::location(3)]] float3 directed : TEXCOORD3, [[vk::location(4)]] float3 light_dir : TEXCOORD4, [[vk::location(5)]] float3 tint : TEXCOORD5) {
    let world_cm = lava_ue_cm(position);
    let normal_ws = normalize(float3(normal.x, -normal.z, normal.y));
    let time = lava.time_origin.x;
    let activity_sample = lava_activity(world_cm);

    let flow_shift = activity_sample.yz * djk_select(40.0, 12.0, FLUID_ACID);
    let tile_density = lava_displacement_density(position, world_cm.xy + flow_shift, time);
    let sim = ninja_lava_sim(lava_sim, lava_sim_sampler, lava_sim_uv(world_cm.xy));
    var wpo = float3(0.0);
    if ((FLUID_ACID)) {
        wpo = normal_ws * (clamp(tile_density, 0.0, 1.0) - 0.5) * 24.0;

        wpo += normal_ws * (clamp(sim.b, 0.0, 1.0) - 1.0) * 28.0;
    } else {
        wpo = ninja_lava_wpo_cm(sim.b, tile_density, normal_ws);
    }
    let displaced = world_cm + wpo + float3(0.0, 0.0, activity_sample.x);
    let render = float3(displaced.x, displaced.z, -displaced.y) / LAVA_CM_PER_UNIT;
    LavaVertexOut djk_out = (LavaVertexOut)0;
    djk_out.clip = mul(camera.view_proj, float4(render, 1.0));
    djk_out.world_cm = displaced;
    djk_out.ambient = ambient;
    djk_out.directed = directed;
    djk_out.light_dir = light_dir;
    djk_out.slope = activity_sample.yz;
    djk_out.flow_shift = flow_shift;
    djk_out.base_z = world_cm.z;
    djk_out.tint = tint;
    return djk_out;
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

NinjaLavaSurface lava_shade(LavaVertexOut djk_in, bool front) {
    if ((FLUID_ACID)) { return acid_shade(djk_in, front); }
    return lava_shade_at(djk_in.world_cm, djk_in.flow_shift, djk_in.slope, front);
}

static const float LAVA_PI = 3.14159265;

float lava_d_ggx(float a2, float noh) {
    let d = (noh * a2 - noh) * noh + 1.0;
    return a2 / (LAVA_PI * d * d);
}
float lava_vis_smith_joint_approx(float a2, float nov, float nol) {
    let a = sqrt(a2);
    let v = nol * (nov * (1.0 - a) + a);
    let l = nov * (nol * (1.0 - a) + a);
    return 0.5 / max(v + l, 1e-5);
}
float3 lava_f_schlick(float3 f0, float voh) {
    let fc = pow(1.0 - voh, 5.0);
    return saturate(50.0 * f0.g) * fc + (1.0 - fc) * f0;
}
float3 lava_env_brdf_approx(float3 f0, float roughness, float nov) {
    let c0 = float4(-1.0, -0.0275, -0.572, 0.022);
    let c1 = float4(1.0, 0.0425, 1.04, -0.04);
    let r = roughness * c0 + c1;
    let a004 = min(r.x * r.x, exp2(-9.28 * nov)) * r.x + r.y;
    let ab = float2(-1.04, 1.04) * a004 + r.zw;
    return f0 * ab.x + saturate(50.0 * f0.g) * ab.y;
}

float3 lava_lit(LavaVertexOut djk_in, NinjaLavaSurface s) {
    let base = saturate(s.base_color);
    let n = normalize(s.normal_ts);
    let eye_cm = lava_ue_cm(camera.camera_pos_time.xyz);
    let v = normalize(eye_cm - djk_in.world_cm);
    let l = normalize(djk_in.light_dir + float3(0.0, 0.0, 1e-4));
    let roughness = clamp(s.roughness, 0.02, 1.0);
    let a2 = pow(roughness, 4.0);
    let f0 = float3(0.08 * s.specular);
    let nol = saturate(dot(n, l));
    let nov = saturate(abs(dot(n, v)) + 1e-5);
    let h = normalize(v + l);
    let noh = saturate(dot(n, h));
    let voh = saturate(dot(v, h));
    let specular = lava_d_ggx(a2, noh) * lava_vis_smith_joint_approx(a2, nov, nol) * lava_f_schlick(f0, voh);
    let direct = (base + LAVA_PI * specular) * djk_in.directed * nol;
    let ambient = (base + lava_env_brdf_approx(f0, roughness, nov)) * djk_in.ambient;
    return direct + ambient;
}

[shader("fragment")]
float4 lava_fragment(LavaVertexOut djk_in, bool front : SV_IsFrontFace) : SV_Target0 {
    let s = lava_shade(djk_in, front);
    return float4(lava_lit(djk_in, s) + s.emissive, 1.0);
}

[shader("fragment")]
float4 lava_glow_fragment(LavaVertexOut djk_in, bool front : SV_IsFrontFace) : SV_Target0 {
    let s = lava_shade(djk_in, front);
    return float4(s.emissive, 1.0);
}

[shader("fragment")]
float4 lava_wire_fragment() : SV_Target0 {
    return djk_select(float4(1.0, 0.45, 0.0, 1.0), float4(0.35, 1.0, 0.1, 1.0), FLUID_ACID);
}

NinjaLavaSurface acid_shade(LavaVertexOut djk_in, bool front) {
    let sim_uv = lava_sim_uv(djk_in.world_cm.xy);
    let sim = ninja_lava_sim(lava_sim, lava_sim_sampler, sim_uv);
    let trail_n = ninja_river_height_normal_level(lava_sim, lava_sim_sampler, sim_uv, 0.004, -2.0,
        float4(0.0, 0.0, 1.0, 0.0));
    
    let event = lava_activity(float3(djk_in.world_cm.xy, djk_in.base_z));
    return acid_shade_with_sim(djk_in.world_cm.xy + djk_in.flow_shift, sim, trail_n, event.yz, djk_in.tint,
        float2(0.0), front);
}

NinjaLavaSurface acid_shade_with_sim(float2 world_xy, float4 sim, float3 trail_n, float2 event_slope, float3 tint, float2 flow_velocity, bool front) {

    let furrow = 1.0 - clamp(sim.b, 0.0, 1.0);
    let stir = saturate(smoothstep(0.02, 0.25, furrow) + smoothstep(0.6, 2.0, length(sim.rg)) * 0.5);
    let xy = world_xy - clamp(sim.rg, float2(-1.0), float2(1.0)) * 10.0 * stir;
    let time = lava.time_origin.x;
    let uv = ninja_lava_tile1_uv(xy, time);
    let tile = lava_tile.SampleLevel(lava_tile_sampler, uv, 0.0);
    var p = ninja_lava_flow_params();
    p.strength = 0.15;
    p.speed = 0.65;
    p.uv_tile = 28.0;
    let r = ninja_lava_flow_resolved();
    let phase = ninja_river_flow_phases(ninja_river_flow_base_uv(xy, time, p, r), time,
        tile.rg + flow_velocity, clamp(tile.b, 0.0, 1.0), p, r);
    let detail = ninja_river_flow_raw(lava_flow, lava_flow_sampler, phase);
    
    let mixing = saturate(smoothstep(0.12, 0.88, clamp(tile.b, 0.0, 1.0) * 0.8 + detail.b * 0.2) + stir * 0.35);

    var bright = lava.acid_color.rgb;
    if ((lava.acid_color.w > 0.5 && max(tint.r, max(tint.g, tint.b)) > 0.0)) {
        bright = tint * max(bright.r, max(bright.g, bright.b));
    }
    let dark = bright * bright * 0.28 + bright * 0.02;
    let base = lerp(dark, bright, mixing);
    let tile_n = ninja_river_height_normal_level(lava_tile, lava_tile_sampler, uv, 0.002,
        9.6, float4(0.0, 0.0, 1.0, 0.0));
    let detail_n = (detail.rg * 2.0 - float2(1.0)) * 0.20;
    let normal = normalize(float3(tile_n.xy + detail_n + trail_n.xy - event_slope, 1.0)) * djk_select(-1.0, 1.0, front);
    let roughness = lerp(0.23, 0.34, mixing) + stir * 0.12;
    let emission = base * lava.window.w;
    return djk_make_NinjaLavaSurface(base, emission, normal, roughness, 0.5);
}

uint river_pack_normal(float3 n) {
    var p = n.xy / (abs(n.x) + abs(n.y) + abs(n.z));
    if ((n.z < 0.0)) {
        p = (float2(1.0) - abs(p.yx)) * djk_select(float2(-1.0), float2(1.0), p >= float2(0.0));
    }
    return pack2x16snorm(p);
}
float3 river_unpack_normal(uint packed) {
    if ((packed == 0u)) { return float3(0.0, 0.0, 1.0); }
    let e = unpack2x16snorm(packed);
    var n = float3(e, 1.0 - abs(e.x) - abs(e.y));
    let t = max(-n.z, 0.0);
    n.x += djk_select(t, -t, n.x >= 0.0);
    n.y += djk_select(t, -t, n.y >= 0.0);
    return normalize(n);
}

float4 river_edge_bspline(float t) {
    let s = 1.0 - t;
    let t2 = t * t;
    let t3 = t2 * t;
    return float4(s * s * s, 3.0 * t3 - 6.0 * t2 + 4.0, -3.0 * t3 + 3.0 * t2 + 3.0 * t + 1.0, t3) / 6.0;
}
float river_edge_wet(float4 s) { return djk_select(0.0, 1.0, s.y > 1e-8); }

float river_edge_blend(float2 f, float4 r0, float4 r1, float4 r2, float4 r3) {
    let wx = river_edge_bspline(f.x);
    return dot(river_edge_bspline(f.y), float4(dot(wx, r0), dot(wx, r1), dot(wx, r2), dot(wx, r3)));
}

float river_edge_load(Texture2D<float4> grid, int2 cell) {
    if ((any(cell < int2(0)) || any(cell >= int2(djk_dimensions(grid, 0))))) { return 0.0; }
    return river_edge_wet(grid.Load(int3(cell, 0)));
}
float4 river_edge_row(Texture2D<float4> grid, int2 cell) {
    return float4(river_edge_load(grid, cell + int2(-1, 0)), river_edge_load(grid, cell),
        river_edge_load(grid, cell + int2(1, 0)), river_edge_load(grid, cell + int2(2, 0)));
}
float river_edge_coverage(Texture2D<float4> grid, float2 uv) {
    let position = uv * float2(djk_dimensions(grid, 0)) - float2(0.5);
    let cell = int2(floor(position));
    let inner = river_edge_load(grid, cell) + river_edge_load(grid, cell + int2(1, 0))
        + river_edge_load(grid, cell + int2(0, 1)) + river_edge_load(grid, cell + int2(1, 1));
    if ((inner > 3.5)) { return 1.0; }
    if ((inner < 0.5)) { return 0.0; }
    return river_edge_blend(position - float2(cell), river_edge_row(grid, cell + int2(0, -1)),
        river_edge_row(grid, cell), river_edge_row(grid, cell + int2(0, 1)), river_edge_row(grid, cell + int2(0, 2)));
}

float river_edge_depth(Texture2D<float4> grid, float2 uv, float depth) {
    return djk_select(0.0, depth, river_edge_coverage(grid, uv) >= 0.5);
}

struct FluidBody {
    float4 origin;
    float4 grid;
};
[[vk::binding(0, 2)]] ConstantBuffer<FluidBody> fluid_body : register(b0, space2);
[[vk::binding(1, 2)]] Texture2D<float4> fluid_grid : register(t1, space2);
[[vk::binding(2, 2)]] Texture2D<float4> fluid_normals : register(t2, space2);
[[vk::binding(3, 2)]] SamplerState fluid_normal_sampler : register(s3, space2);
[[vk::binding(4, 2)]] Texture2D<float4> fluid_ambient : register(t4, space2);
[[vk::binding(5, 2)]] Texture2D<float4> fluid_directed : register(t5, space2);
[[vk::binding(6, 2)]] SamplerState fluid_ambient_sampler : register(s6, space2);
[[vk::binding(15, 2)]] StructuredBuffer<uint> fluid_blocks : register(t15, space2);

struct FluidFar {
    float4 origin;
    int4 lattice;
    float4 lod;
    float4 window;
    uint4 format;
};
struct FluidFarInstance {
    float4 translation;
    uint4 packed;
    float4 scale;
    float4 ambient;
    float4 directed;
};
[[vk::binding(10, 2)]] ConstantBuffer<FluidFar> fluid_far : register(b10, space2);
[[vk::binding(11, 2)]] StructuredBuffer<int> fluid_far_slots : register(t11, space2);
[[vk::binding(12, 2)]] StructuredBuffer<float4> fluid_far_surface : register(t12, space2);
[[vk::binding(13, 2)]] StructuredBuffer<uint> fluid_far_normals : register(t13, space2);
[[vk::binding(14, 2)]] StructuredBuffer<FluidFarInstance> fluid_far_instances : register(t14, space2);

struct FluidPatchParams {
    float4 activity;
};
[[vk::binding(0, 3)]] ConstantBuffer<FluidPatchParams> fluid_params : register(b0, space3);

static const float FLUID_WET = 1e-8;
static const float FLUID_LAVA_PER_RIVER = LAVA_CM_PER_UNIT / FLUID_RIVER_CM;
static const uint FLUID_BLOCK_VERTICES = (FLUID_BLOCK + 1u) * (FLUID_BLOCK + 1u);
static const float FLUID_PI = 3.14159265;

static const float4 FLUID_IDLE_SIM = float4(0.0, 0.0, 1.0, 0.01);

static const float3 FLUID_IDLE_SIM_NORMAL = float3(0.0, 0.0, 1.0);

static const float FLUID_EVENT_DEPTH_CM = 60.0;

static const float FLUID_RELIEF_DEPTH_CM = 100.0;

struct FluidPatchOut {
    float4 clip : SV_Position;
    [[vk::location(0)]] float3 world_cm : TEXCOORD0;
    [[vk::location(1)]] float3 ambient : TEXCOORD1;
    [[vk::location(2)]] float3 directed : TEXCOORD2;
    [[vk::location(3)]] float3 light_dir : TEXCOORD3;
    [[vk::location(4)]] float3 normal : TEXCOORD4;
    [[vk::location(5)]] float2 lookup : TEXCOORD5;
    [[vk::location(6)]] float base_z : TEXCOORD6;
    [[vk::location(7)]] float2 flow_shift : TEXCOORD7;
};
float3 fluid_up_normal(float3 n) {
    if ((dot(n, n) < 1e-8)) { return float3(0.0, 0.0, 1.0); }
    return normalize(n);
}

float3 fluid_octahedral_decode(float2 e) {
    var n = float3(e, 1.0 - abs(e.x) - abs(e.y));
    let t = max(-n.z, 0.0);
    n.x += djk_select(t, -t, n.x >= 0.0);
    n.y += djk_select(t, -t, n.y >= 0.0);
    return fluid_up_normal(n);
}

float fluid_lip_lift(float4 a, float4 b, float4 c, float4 d, float bilinear_height, float dx) {
    var high = -3.0e38;
    var low = 3.0e38;
    for (var i = 0; i < 4; i++) {
        var s = a;
        if ((i == 1)) { s = b; } else if ((i == 2)) { s = c; } else if ((i == 3)) { s = d; }
        if ((s.y > FLUID_WET)) {
            high = max(high, s.x);
            low = min(low, s.x);
        }
    }
    if ((high > low + dx)) { return max(high - bilinear_height, 0.0); }
    return 0.0;
}

struct FluidEvent {
    float2 centre;
    float radius;
    float phase;
    float size;
    float strength;
    bool upwell;
};
float fluid_event_hash(int2 cell, int slot, int salt) {
    return lava_hash(cell + int2(slot * 7919 + salt * 104729, slot * 613 - salt * 3571));
}

FluidEvent fluid_event(float2 xy, float cell_cm, float period_min, float period_extra, bool upwell, float strength, int salt) {
    FluidEvent e = (FluidEvent)0;
    e.upwell = upwell;
    e.strength = strength;
    e.phase = -1.0;
    if ((strength <= 0.0)) { return e; }
    let cell = int2(floor(xy / cell_cm));
    let period = period_min + period_extra * fluid_event_hash(cell, 0, salt);
    let clock = lava.time_origin.x + fluid_event_hash(cell, 1, salt) * period;
    let cycle = int(floor(clock / period));
    let local = clock - float(cycle) * period;
    let h = cycle * 8;
    let r = fluid_event_hash(cell, h + 2, salt);
    var duration = 0.0;
    if ((upwell)) {
        e.size = 1.0;
        if ((FLUID_ACID)) { duration = 2.4; e.radius = 180.0 + 90.0 * r; }
        else { duration = 5.0; e.radius = 240.0 + 120.0 * r; }
    } else {
        
        e.size = 0.45 + 1.1 * r * r;
        if ((FLUID_ACID)) { duration = 0.85 * (0.7 + 0.45 * e.size); e.radius = 90.0 * e.size; }
        else { duration = 2.0 * (0.7 + 0.45 * e.size); e.radius = 130.0 * e.size; }
    }
    let start = fluid_event_hash(cell, h + 3, salt) * max(period - duration, 0.0);
    e.phase = (local - start) / duration;
    let span = max(cell_cm - 2.0 * e.radius, 0.0);
    let jitter = float2(fluid_event_hash(cell, h + 4, salt), fluid_event_hash(cell, h + 5, salt)) - float2(0.5);
    e.centre = (float2(cell) + float2(0.5)) * cell_cm + jitter * span;
    return e;
}

float3 fluid_event_shape(FluidEvent e, float2 xy) {
    if ((e.strength <= 0.0 || e.phase < 0.0 || e.phase >= 1.0)) { return float3(0.0); }
    let d = xy - e.centre;
    let radius = max(e.radius, 1.0);
    let q = dot(d, d) / (radius * radius);
    if ((q >= 1.0)) { return float3(0.0); }
    let t = e.phase;
    var amplitude = 0.0;
    if ((e.upwell)) {
        amplitude = 42.0 * sin(FLUID_PI * clamp(t, 0.0, 1.0));
    } else {
        let grow = smoothstep(0.0, 0.55, t);
        let collapse = 1.0 - smoothstep(0.55, 0.68, t);
        let settling = smoothstep(0.55, 0.68, t) * (1.0 - smoothstep(0.68, 1.0, t));
        amplitude = (55.0 * grow * collapse - 12.0 * settling) * e.size;
    }
    let falloff = 1.0 - q;
    if ((FLUID_ACID)) { amplitude *= djk_select(0.56, 0.32, e.upwell); }
    let gradient = -4.0 * amplitude * falloff * d / (radius * radius);
    var result = e.strength * float3(amplitude * falloff * falloff, gradient);
    if ((FLUID_ACID && !e.upwell && t > 0.55)) {
        let age = clamp((t - 0.55) / 0.45, 0.0, 1.0);
        let rr = sqrt(q);
        let u = (rr - lerp(0.23, 0.84, age)) / 0.16;
        let rim = max(1.0 - u * u, 0.0);
        let a = 8.0 * sin(FLUID_PI * age) * e.size * falloff;
        let dhdr = -4.0 * a * rim * u / 0.16 - 2.0 * rr * 8.0 * sin(FLUID_PI * age) * e.size * rim * rim;
        let grad = dhdr * d / max(rr * radius * radius, 1e-4);
        result += e.strength * float3(a * rim * rim, grad);
    }
    return result;
}

float2 fluid_event_heat(FluidEvent e, float2 xy, float crust) {
    if ((e.strength <= 0.0 || e.phase < 0.0 || e.phase >= 1.0)) { return float2(0.0); }
    let d = xy - e.centre;
    let radius = max(e.radius, 1.0);
    let q = dot(d, d) / (radius * radius);
    if ((q >= 1.0)) { return float2(0.0); }
    let t = e.phase;
    var open = 0.0;
    var close = 0.0;
    var peak = 0.0;
    if ((e.upwell)) {
        open = smoothstep(0.0, 0.4, t);
        close = smoothstep(0.45, 1.0, t);
        peak = 0.65;
    } else {
        open = smoothstep(0.3, 0.58, t);
        close = smoothstep(0.62, 1.0, t);
        peak = 0.9;
    }
    let seed = frac(e.centre * 0.0137) * 97.0;
    let noise = 0.62 * lava_value_noise(d / 38.0 + seed) + 0.38 * lava_value_noise(d / 13.0 + seed.yx * 1.7);
    let hot = (1.0 - sqrt(q)) * 0.75 + noise * 0.45 - crust * 0.35;
    let threshold = lerp(lerp(1.3, 0.05, open), 1.3, close);
    let cover = smoothstep(threshold, threshold + 0.12, hot);
    return float2(saturate(e.strength * peak * cover * (1.0 - 0.35 * close)),
        smoothstep(threshold, threshold + 0.45, hot));
}

FluidEvent fluid_bubble_event(float2 xy, float depth_cm) {
    let gate = smoothstep(0.0, FLUID_EVENT_DEPTH_CM, depth_cm);
    if ((FLUID_ACID)) { return fluid_event(xy, 400.0, 2.0, 4.0, false, fluid_params.activity.x * gate, 1); }
    return fluid_event(xy, 900.0, 6.0, 10.0, false, fluid_params.activity.x * gate, 1);
}
FluidEvent fluid_upwell_event(float2 xy, float depth_cm) {
    let gate = smoothstep(0.0, FLUID_EVENT_DEPTH_CM, depth_cm);
    if ((FLUID_ACID)) { return fluid_event(xy, 1000.0, 4.0, 6.0, true, fluid_params.activity.y * gate, 2); }
    return fluid_event(xy, 1500.0, 8.0, 12.0, true, fluid_params.activity.y * gate, 2);
}
float3 fluid_events_shape(float2 xy, float depth_cm) {
    var result = fluid_event_shape(fluid_bubble_event(xy, depth_cm), xy)
        + fluid_event_shape(fluid_upwell_event(xy, depth_cm), xy);
    
    if ((abs(result.x) > 100.0)) { result = float3(clamp(result.x, -100.0, 100.0), 0.0, 0.0); }
    return result;
}
float2 fluid_events_heat(float2 xy, float depth_cm, float crust) {
    let a = fluid_event_heat(fluid_bubble_event(xy, depth_cm), xy, crust);
    let b = fluid_event_heat(fluid_upwell_event(xy, depth_cm), xy, crust);
    return djk_select(a, b, b.x > a.x);
}

FluidPatchOut fluid_patch_out(float3 river, float3 normal, float depth, float4 ambient, float4 directed, float2 lookup) {
    let n = fluid_up_normal(normal);
    let base_cm = river * FLUID_LAVA_PER_RIVER;
    let depth_cm = max(depth, 0.0) * FLUID_LAVA_PER_RIVER;
    let time = lava.time_origin.x;
    let event = fluid_events_shape(base_cm.xy, depth_cm);
    let flow_shift = event.yz * djk_select(40.0, 12.0, FLUID_ACID);
    let tile_density = lava_tile.SampleLevel(lava_tile_sampler, ninja_lava_tile1_uv(base_cm.xy + flow_shift, time), 0.0).b;
    var wpo = float3(0.0);
    if ((FLUID_ACID)) {
        
        wpo = n * (clamp(tile_density, 0.0, 1.0) - 0.5) * 24.0;
    } else {
        wpo = ninja_lava_wpo_cm(FLUID_IDLE_SIM.b, tile_density, n);
    }
    let world_cm = base_cm + wpo * smoothstep(0.0, FLUID_RELIEF_DEPTH_CM, depth_cm) + float3(0.0, 0.0, event.x);
    let render = float3(world_cm.x, world_cm.z, -world_cm.y) / LAVA_CM_PER_UNIT;
    FluidPatchOut djk_out = (FluidPatchOut)0;
    djk_out.clip = mul(camera.view_proj, float4(render, 1.0));
    djk_out.world_cm = world_cm;
    djk_out.ambient = ambient.rgb;
    djk_out.directed = directed.rgb;
    djk_out.light_dir = fluid_octahedral_decode(float2(ambient.w, directed.w));
    djk_out.normal = n;
    djk_out.lookup = lookup;
    djk_out.base_z = base_cm.z;
    djk_out.flow_shift = flow_shift;
    return djk_out;
}

float4 fluid_zero_load(int2 cell) {
    if ((any(cell < int2(0)) || any(cell >= int2(djk_dimensions(fluid_grid, 0))))) { return float4(0.0); }
    return fluid_grid.Load(int3(cell, 0));
}

float4 fluid_window_field(float2 uv) {
    let position = uv * float2(djk_dimensions(fluid_grid, 0)) - float2(0.5);
    let cell = int2(floor(position));
    let f = position - float2(cell);
    let a = fluid_zero_load(cell);
    let b = fluid_zero_load(cell + int2(1, 0));
    let c = fluid_zero_load(cell + int2(0, 1));
    let d = fluid_zero_load(cell + int2(1, 1));
    return lerp(lerp(a, b, f.x), lerp(c, d, f.x), f.y);
}

[shader("vertex")]
FluidPatchOut fluid_patch_vertex(uint vertex_id : SV_VertexID, uint instance : SV_InstanceID) {
    let cells = uint2(fluid_body.grid.zw + float2(0.5));
    let blocks = (cells + uint2(FLUID_BLOCK - 1u)) / FLUID_BLOCK;
    let bucket = vertex_id / FLUID_BLOCK_VERTICES;
    let vertex = vertex_id % FLUID_BLOCK_VERTICES;
    let packed = fluid_blocks[bucket * blocks.x * blocks.y + instance];
    let block = uint2(packed & 0xFFFFu, packed >> 16u);
    let local = uint2(vertex % (FLUID_BLOCK + 1u), vertex / (FLUID_BLOCK + 1u));
    let corner = min(block * FLUID_BLOCK + local, cells);
    let uv = float2(corner) / float2(cells);

    let position = uv * float2(djk_dimensions(fluid_grid, 0)) - float2(0.5);
    let cell = int2(floor(position));
    let f = position - float2(cell);
    let a = fluid_zero_load(cell);
    let b = fluid_zero_load(cell + int2(1, 0));
    let c = fluid_zero_load(cell + int2(0, 1));
    let d = fluid_zero_load(cell + int2(1, 1));
    let field = lerp(lerp(a, b, f.x), lerp(c, d, f.x), f.y);
    let height = field.x + fluid_lip_lift(a, b, c, d, field.x, fluid_body.grid.x / max(fluid_body.grid.z, 1.0));
    let river = fluid_body.origin.xyz + float3((uv - float2(0.5)) * fluid_body.grid.xy, height);
    let normal = fluid_normals.SampleLevel(fluid_normal_sampler, uv, 0.0).xyz;
    let ambient = fluid_ambient.SampleLevel(fluid_ambient_sampler, uv, 0.0);
    let directed = fluid_directed.SampleLevel(fluid_ambient_sampler, uv, 0.0);
    return fluid_patch_out(river, normal, field.y, ambient, directed, uv);
}

int fluid_far_index(int2 cell) {
    if ((any(cell < int2(0)) || any(cell >= fluid_far.lattice.xy))) { return -1; }
    let tile = uint2(cell) >> uint2(uint(fluid_far.lattice.w));
    let slot = fluid_far_slots[tile.y * uint(fluid_far.lattice.z) + tile.x];
    if ((slot < 0)) { return -1; }
    let size = uint(fluid_far.lod.w);
    let lane = uint2(cell) & uint2(size - 1u);
    return slot * int(size * size) + int(lane.y * size + lane.x);
}
float4 fluid_far_load(int2 cell) {
    let i = fluid_far_index(cell);
    if ((i < 0)) { return float4(0.0); }
    return fluid_far_surface[uint(i)];
}
float3 fluid_far_normal_load(int2 cell) {
    let i = fluid_far_index(cell);
    if ((i < 0)) { return float3(0.0, 0.0, 1.0); }
    if ((fluid_far.format.x != 0u)) { return river_unpack_normal(fluid_far_normals[uint(i)]); }
    let w = uint(i) * 4u;
    return asfloat(uint3(fluid_far_normals[w], fluid_far_normals[w + 1u], fluid_far_normals[w + 2u]));
}
float4 fluid_far_field(float2 world_xy) {
    let position = (world_xy - fluid_far.origin.xy) / fluid_far.origin.w - float2(0.5);
    let cell = int2(floor(position));
    let f = position - float2(cell);
    let a = fluid_far_load(cell);
    let b = fluid_far_load(cell + int2(1, 0));
    let c = fluid_far_load(cell + int2(0, 1));
    let d = fluid_far_load(cell + int2(1, 1));
    return lerp(lerp(a, b, f.x), lerp(c, d, f.x), f.y);
}
float3 fluid_far_base_normal(float2 world_xy) {
    let position = (world_xy - fluid_far.origin.xy) / fluid_far.origin.w - float2(0.5);
    let cell = int2(floor(position));
    let f = position - float2(cell);
    let a = fluid_far_normal_load(cell);
    let b = fluid_far_normal_load(cell + int2(1, 0));
    let c = fluid_far_normal_load(cell + int2(0, 1));
    let d = fluid_far_normal_load(cell + int2(1, 1));
    return lerp(lerp(a, b, f.x), lerp(c, d, f.x), f.y);
}

float fluid_far_dry_vertex_height(float2 world_xy, float2 quad_size, float own) {
    for (var ring = 0; ring < 3; ring++) {
        let step = quad_size * float(1 << uint(ring));
        var sum = 0.0;
        var count = 0.0;
        for (var y = -1; y <= 1; y++) { for (var x = -1; x <= 1; x++) {
            if ((x == 0 && y == 0)) { continue; }
            let at = world_xy + float2(float(x), float(y)) * step;
            let s = fluid_far_load(int2(floor((at - fluid_far.origin.xy) / fluid_far.origin.w)));
            if ((s.y > FLUID_WET)) {
                sum += s.x;
                count += 1.0;
            }
        }}
        if ((count > 0.0)) { return sum / count; }
    }
    return own;
}

float4 fluid_far_morph(float3 original, float2 eye_xy, float2 morph_origin, float lod_level, float lod_scale, float2 quad_size, float height_lod_factor) {
    var position = original;
    var lod_factor = saturate(distance(position.xy, eye_xy) / (lod_scale * pow(2.0, lod_level)) - 1.0);
    lod_factor = saturate(height_lod_factor + lod_factor);
    let grid4 = 4.0 * quad_size;
    let offset = frac((position.xy - morph_origin) / grid4) - float2(0.5);
    let min_radius = 0.26;
    if ((abs(offset.x) < min_radius)) { position.x += offset.x * lod_factor * grid4.x; }
    if ((abs(offset.y) < min_radius)) { position.y += offset.y * lod_factor * grid4.y; }
    return float4(position, lod_factor);
}

[shader("vertex")]
FluidPatchOut fluid_patch_far_vertex([[vk::location(0)]] float2 position : TEXCOORD0, uint instance_index : SV_InstanceID) {
    let instance = fluid_far_instances[instance_index];
    let packed = instance.packed.x;
    let lod_level = float(packed & 0xFFu);
    let should_morph = ((packed >> 8u) & 1u) != 0u && fluid_far.lod.y > 0.5;
    let can_morph_twice = ((packed >> 9u) & 1u) != 0u;
    let density = (packed >> 10u) & 0x1Fu;
    let quads = max(1u, uint(fluid_far.lod.z) >> density);
    let scale = instance.scale.xy;
    let quad_size = scale / float(quads);
    var p = float3(position * scale, 0.0) + instance.translation.xyz;
    if ((should_morph)) {
        let eye = camera.camera_pos_time.xyz;
        let eye_xy = float2(eye.x, -eye.z) * FLUID_RIVER_CM;
        let corner = instance.translation.xy - scale * 0.5;
        var m = fluid_far_morph(p, eye_xy, corner, lod_level, fluid_far.lod.x, quad_size, instance.scale.z);
        if ((m.w >= 1.0 && can_morph_twice)) {
            m = fluid_far_morph(m.xyz, eye_xy, corner, lod_level + 1.0, fluid_far.lod.x, quad_size * 2.0, 0.0);
        }
        p = m.xyz;
    }
    let world_xy = p.xy;
    var field = fluid_far_field(world_xy);
    if ((field.y <= FLUID_WET)) {
        field.x = fluid_far_dry_vertex_height(world_xy, quad_size, field.x);
    }
    let position_cell = (world_xy - fluid_far.origin.xy) / fluid_far.origin.w - float2(0.5);
    let cell = int2(floor(position_cell));
    let lift = fluid_lip_lift(fluid_far_load(cell), fluid_far_load(cell + int2(1, 0)),
        fluid_far_load(cell + int2(0, 1)), fluid_far_load(cell + int2(1, 1)), field.x, fluid_far.origin.w);
    let river = float3(world_xy, fluid_far.origin.z + field.x + lift);
    return fluid_patch_out(river, fluid_far_base_normal(world_xy), field.y, instance.ambient, instance.directed, world_xy);
}

float fluid_velocity_unit(NinjaRiverFlowParams p) {
    return p.strength * p.speed / (0.0001 * p.uv_tile);
}

NinjaLavaSurface fluid_patch_surface(FluidPatchOut djk_in, float4 field, bool front) {
    let velocity_cm_s = field.zw * FLUID_LAVA_PER_RIVER;
    let depth_cm = max(field.y, 0.0) * FLUID_LAVA_PER_RIVER;
    let event = fluid_events_shape(djk_in.world_cm.xy, depth_cm);
    let sign = djk_select(-1.0, 1.0, front);
    NinjaLavaSurface s = (NinjaLavaSurface)0;
    if ((FLUID_ACID)) {
        
        var p = ninja_lava_flow_params();
        p.strength = 0.15;
        p.speed = 0.65;
        p.uv_tile = 28.0;
        s = acid_shade_with_sim(djk_in.world_cm.xy + djk_in.flow_shift, FLUID_IDLE_SIM, FLUID_IDLE_SIM_NORMAL,
            event.yz, float3(0.0), velocity_cm_s / fluid_velocity_unit(p), front);
    } else {
        
        var sim = FLUID_IDLE_SIM;
        sim = float4(velocity_cm_s / fluid_velocity_unit(ninja_lava_flow_params()), sim.b, sim.a);
        s = ninja_lava_surface_with_sim(lava_flow, lava_flow_sampler, lava_tile, lava_tile_sampler,
            sim, FLUID_IDLE_SIM_NORMAL,
            djk_make_NinjaLavaInputs(djk_in.world_cm.xy + djk_in.flow_shift, lava.time_origin.x, float2(0.0), sign, lava.window.y));
        let crust = 1.0 - saturate(s.base_color.r / NINJA_LAVA_COLOR2.r);
        let activity = fluid_events_heat(djk_in.world_cm.xy, depth_cm, crust);
        let molten = NINJA_LAVA_COLOR2 * lerp(0.2, 0.65, activity.y) * activity.x;
        s.base_color = max(s.base_color, molten);
        s.emissive = max(s.emissive, molten * NINJA_LAVA_EMISSIVE_MULT);
        s.normal_ts -= float3(event.yz, 0.0) * sign;
    }

    let n = fluid_up_normal(djk_in.normal);
    let tangent = normalize(float3(1.0, 0.0, 0.0) - n * n.x);
    let bitangent = cross(n, tangent);
    s.normal_ts = s.normal_ts.x * tangent + s.normal_ts.y * bitangent + s.normal_ts.z * n;
    return s;
}

float4 fluid_lit(FluidPatchOut djk_in, NinjaLavaSurface s) {
    LavaVertexOut lv = (LavaVertexOut)0;
    lv.clip = djk_in.clip;
    lv.world_cm = djk_in.world_cm;
    lv.ambient = djk_in.ambient;
    lv.directed = djk_in.directed;
    lv.light_dir = djk_in.light_dir;
    lv.slope = float2(0.0);
    lv.flow_shift = djk_in.flow_shift;
    lv.base_z = djk_in.base_z;
    lv.tint = float3(0.0);
    return float4(lava_lit(lv, s) + s.emissive, 1.0);
}

float4 fluid_far_edge_row(int2 cell) {
    return float4(river_edge_wet(fluid_far_load(cell + int2(-1, 0))), river_edge_wet(fluid_far_load(cell)),
        river_edge_wet(fluid_far_load(cell + int2(1, 0))), river_edge_wet(fluid_far_load(cell + int2(2, 0))));
}
float fluid_far_coverage(float2 world_xy) {
    let position = (world_xy - fluid_far.origin.xy) / fluid_far.origin.w - float2(0.5);
    let cell = int2(floor(position));
    let inner = river_edge_wet(fluid_far_load(cell)) + river_edge_wet(fluid_far_load(cell + int2(1, 0)))
        + river_edge_wet(fluid_far_load(cell + int2(0, 1))) + river_edge_wet(fluid_far_load(cell + int2(1, 1)));
    if ((inner > 3.5)) { return 1.0; }
    if ((inner < 0.5)) { return 0.0; }
    return river_edge_blend(position - float2(cell), fluid_far_edge_row(cell + int2(0, -1)),
        fluid_far_edge_row(cell), fluid_far_edge_row(cell + int2(0, 1)), fluid_far_edge_row(cell + int2(0, 2)));
}

bool fluid_window_wet(float2 uv) {
    let dx = 1.0 / float2(djk_dimensions(fluid_grid, 0));
    let inside = all(uv >= dx) && all(uv <= float2(1.0) - dx);
    return inside && river_edge_coverage(fluid_grid, uv) >= 0.5;
}

bool fluid_far_wet(float2 world_xy) {
    let inside = all(world_xy > fluid_far.window.xy) && all(world_xy < fluid_far.window.zw);
    return !inside && fluid_far_coverage(world_xy) >= 0.5;
}

[shader("fragment")]
float4 fluid_patch_fragment(FluidPatchOut djk_in, bool front : SV_IsFrontFace) : SV_Target0 {
    let color = fluid_lit(djk_in, fluid_patch_surface(djk_in, fluid_window_field(djk_in.lookup), front));
    if ((!fluid_window_wet(djk_in.lookup))) { discard; }
    return color;
}
[shader("fragment")]
float4 fluid_patch_glow_fragment(FluidPatchOut djk_in, bool front : SV_IsFrontFace) : SV_Target0 {
    let color = float4(fluid_patch_surface(djk_in, fluid_window_field(djk_in.lookup), front).emissive, 1.0);
    if ((!fluid_window_wet(djk_in.lookup))) { discard; }
    return color;
}
[shader("fragment")]
float4 fluid_patch_far_fragment(FluidPatchOut djk_in, bool front : SV_IsFrontFace) : SV_Target0 {
    let color = fluid_lit(djk_in, fluid_patch_surface(djk_in, fluid_far_field(djk_in.lookup), front));
    if ((!fluid_far_wet(djk_in.lookup))) { discard; }
    return color;
}
[shader("fragment")]
float4 fluid_patch_far_glow_fragment(FluidPatchOut djk_in, bool front : SV_IsFrontFace) : SV_Target0 {
    let color = float4(fluid_patch_surface(djk_in, fluid_far_field(djk_in.lookup), front).emissive, 1.0);
    if ((!fluid_far_wet(djk_in.lookup))) { discard; }
    return color;
}
