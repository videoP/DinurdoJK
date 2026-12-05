// WP04 translated source fragment: DinurdoJK-ninja/src/river_underwater.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.



float2 ninja_underwater_distortion(float2 uv, float time) {
    return wp_sample_level(ninja_underwater_noise, ninja_wrap, uv + float2(time * 0.07), 0.0).rg * authored.ninja_optics.y;
}



float3 ninja_underwater_caustics_position(float3 world) {
    let light = normalize(river_view.sun_direction.xyz);
    let axis = cross(float3(0.0, 0.0, 1.0), light);
    let angle = acos(clamp(light.z, -1.0, 1.0)) * (57.29 * 6.28318530718 / 360.0);
    let projection = axis * dot(axis, world);
    let radial = world - projection;
    return projection + radial * cos(angle) + cross(axis, radial) * sin(angle);
}

static const float NINJA_UNDERWATER_VIEW_GAIN = 0.75;

float3 ninja_underwater_color(float3 scene, float depth_cm, float2 uv, int2 pixel) {
    let distance_mix = pow(depth_cm, 0.305) * authored.ninja_optics.x - 0.8;
    let distant_color = authored.ninja_distance_color.rgb;
    let close_color = scene * float3(1.2, 0.137206, 0.161081);
    let depth_color = min(float3(1.0), max(1.0 - distance_mix, 0.5) * float3(0.5, 1.1, 1.0));
    let meniscus = max(20.0 - depth_cm, 0.0) / 20.0 + max(1.0 - max(100.0 - depth_cm, 0.0) / 100.0, 0.6);
    let tinted = (lerp(scene, distant_color, saturate(distance_mix)) + close_color)
        * depth_color * meniscus;

    var caustics = float3(0.0);
    let remaining = max(1.0 - 0.00025 * depth_cm, 0.0);
    if (river_view.up.w > 1.5 && remaining > 0.0 && authored.ninja_optics.w > 0.0) {
        
        
        
        let device_z = wp_load(scene_depth, pixel, 0);
        if (device_z > 0.0) {
            let original_scene_depth = river_scene_depth(device_z);
            let world = river_view.eye.xyz + river_underwater_ray(uv) * original_scene_depth;
            let volume_uv = ninja_underwater_caustics_position(world) * 0.0024
                + float3(0.2, 0.0, 1.4) * river_view.right.w;
            let sample_rgb = wp_sample_level(ninja_underwater_volume, ninja_wrap, volume_uv, depth_cm * 0.002 - 1.0).rgb;
            
            
            
            let shallow = 1.0 - pow(0.25, 0.01);
            let distance_fade = remaining * remaining * remaining * remaining;
            caustics = pow(sample_rgb, float3(0.9)) * (authored.ninja_optics.w * shallow * distance_fade);
            caustics *= authored.ninja_caustics_color.rgb;
        }
    }
    
    
    
    
    
    
    return (tinted + caustics) * (NINJA_UNDERWATER_VIEW_GAIN * authored.ninja_optics.z);
}


