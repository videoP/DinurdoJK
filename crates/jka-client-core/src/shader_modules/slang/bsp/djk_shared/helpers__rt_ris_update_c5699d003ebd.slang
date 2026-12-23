
void rt_ris_update(inout RtRisReservoir reservoir, PointLight light, float3 contribution, float3 specular, inout uint rng) {
    reservoir.count += 1u;
    if (all(contribution == float3(0.0)) && all(specular == float3(0.0))) { return; }
    if (reservoir.weight_sum == 0.0) {

        reservoir.selected_target_function = 1.0;
        reservoir.weight_sum = -1.0;
        reservoir.light = light;
        reservoir.contribution = contribution;
        reservoir.specular = specular;
        return;
    }
    if (reservoir.weight_sum < 0.0) {
        let first_target = dot(abs(reservoir.contribution) + abs(reservoir.specular), float3(0.2126, 0.7152, 0.0722));
        reservoir.weight_sum = first_target;
        reservoir.selected_target_function = first_target;
    }

    let target_function = dot(abs(contribution) + abs(specular), float3(0.2126, 0.7152, 0.0722));
    if (target_function <= 0.0) { return; }
    let resampling_weight = target_function;
    reservoir.weight_sum += resampling_weight;
    if (rt_rand_f(rng) * reservoir.weight_sum < resampling_weight) {
        reservoir.selected_target_function = target_function;
        reservoir.light = light;
        reservoir.contribution = contribution;
        reservoir.specular = specular;
    }
}

float rt_ris_unbiased_weight(RtRisReservoir reservoir) {
    if (reservoir.selected_target_function <= 0.0) { return 0.0; }
    if (reservoir.weight_sum < 0.0) { return 1.0; }
    return reservoir.weight_sum / reservoir.selected_target_function;
}

float3 rt_ris_candidate_shadow_rgb(PointLight light, float3 position, float3 normal) {
    
    if (ENABLE_RAY_TRACED_SHADOWS && light.shadow.w >= 0.5) { return float3(1.0); }
    return local_light_shadow_rgb(light, position, normal);
}
float3 rt_rate_local_shadow_rgb(PointLight light, VertexOut input, float3 normal, uint slot, uint sample_index) {if (light.shadow.w<0.5){return local_light_shadow_rgb(light,input.world_position,normal);}return rt_local_shadow_rgb(light,input.world_position,normal);}
