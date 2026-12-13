

float rt_rand_f(inout uint state) {
state = state * 747796405u + 2891336453u;
    let word = ((state >> ((state >> 28u) + 4u)) ^ state) * 277803737u;
    return float((word >> 22u) ^ word) * asfloat(0x2f800004u);
}


uint rt_sample_count() {
return uint(clamp(lighting_settings.map_ambient.w, 1.0, 4.0));
}


uint rt_local_sample_count(PointLight light) {
let finite_transient = light.shadow.w >= 0.5
        && (light.emitter.w < -0.5 || light.shadow.z > 1.0e-4);
    return djk_select(1u, rt_sample_count(), finite_transient);
}


uint rt_emitter_seed(VertexOut input) {
let pixel = uint2(max(input.clip_position.xy, float2(0.0)));
    return (pixel.x + pixel.y * max(lighting_settings.values.z, 1u)) ^ (camera.render_flags.w * 3266489917u);
}


PointLight rt_sample_local_emitter_seed(PointLight light, VertexOut input, uint light_index, uint sample_index, uint sample_count, uint seed) {
let is_transient = light.shadow.w >= 0.5;
    let is_segment = is_transient && light.emitter.w < -0.5;
    let is_spot = is_transient && light.emitter.w > 2.5;
    let source_radius = djk_select(0.0, max(light.shadow.z, 0.0), is_transient);
    if ((!is_segment && source_radius <= 1.0e-4)) {
        return light;
    }

    
    
    
    
    var rng = seed ^ (light_index * 2246822519u);
    rng ^= sample_index * 668265263u;

    var sampled = light;
    if ((is_segment)) {
        
        let sample_t = (float(sample_index) + rt_rand_f(rng)) / float(sample_count);
        sampled.position_radius = float4(
            light.position_radius.xyz + light.emitter.xyz * (2.0 * sample_t - 1.0),
            light.position_radius.w
        );
    }

    if ((source_radius > 1.0e-4)) {
        
        
        
        let to_center = sampled.position_radius.xyz - input.world_position;
        let distance_squared = dot(to_center, to_center);
        if ((distance_squared > 1.0e-8)) {
            
            
            
            let disk_normal = djk_select(
                to_center * rsqrt(distance_squared),
                normalize(light.emitter.xyz),
                is_spot
            );
            let helper = djk_select(float3(0.0, 0.0, 1.0), float3(0.0, 1.0, 0.0), abs(disk_normal.z) > 0.95);
            let tangent = normalize(cross(helper, disk_normal));
            let bitangent = cross(disk_normal, tangent);
            let u = rt_rand_f(rng);
            let v = rt_rand_f(rng);
            let disk_radius = source_radius * sqrt(u);
            let phi = v * 6.28318530717958647692;
            sampled.position_radius = float4(
                sampled.position_radius.xyz
                    + tangent * (disk_radius * cos(phi))
                    + bitangent * (disk_radius * sin(phi)),
                sampled.position_radius.w
            );
        }
    }

    if ((!is_spot)) {
        sampled.emitter = float4(0.0);
        sampled.shape = float4(0.0);
    }
    
    
    sampled.shadow.z = 0.0;
    sampled.color_intensity = float4(light.color_intensity.rgb / float(sample_count), light.color_intensity.a);
    return sampled;
}
