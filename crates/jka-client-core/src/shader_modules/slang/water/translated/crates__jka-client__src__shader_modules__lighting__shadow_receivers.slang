// WP04 translated source fragment: crates/jka-client-core/src/shader_modules/lighting/shadow_receivers.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.




float local_light_shadow_visibility(PointLight light, float3 world_position, float3 receiver_normal) {
    let stationary=sample_local_shadow_visibility(light,world_position,receiver_normal);
    if ((lighting_settings.baked_sun_debug_mode.w & 1u) == 0u) { return stationary; }
    return min(stationary,baked_local_moving_visibility(light,world_position,receiver_normal));
}



struct RasterGlassTriangle {
    float4 a;
    float4 b;
    float4 c;
    float4 color_a;
    float4 color_b;
    float4 color_c;
};
struct RasterGlassSlot {
    uint4 header;
    RasterGlassTriangle triangles[64];
};



float3 raster_glass_throughput(PointLight light, float3 receiver) {
    if ((lighting_settings.feature_flags.z & 0x200u) == 0u
        || lighting_settings.local_shadows.x == 0u || light.shadow.x < 0.5) {
        return float3(1.0);
    }
    let slot_index = uint(light.shadow.x - 1.0);
    if (slot_index >= wp_length(raster_glass_slots)) { return float3(1.0); }
    let count = min(raster_glass_slots[slot_index].header.x, 64u);
    if (count == 0u) { return float3(1.0); }
    let ray = receiver - light.position_radius.xyz;
    let distance = length(ray);
    if (distance < 0.5 || distance > light.position_radius.w) { return float3(1.0); }
    let direction = ray / distance;
    var throughput = float3(1.0);
    for (var i = 0u; i < count; i += 1u) {
        let wp_triangle = raster_glass_slots[slot_index].triangles[i];
        let e1 = wp_triangle.b.xyz - wp_triangle.a.xyz;
        let e2 = wp_triangle.c.xyz - wp_triangle.a.xyz;
        let p = cross(direction, e2);
        let determinant = dot(e1, p);
        if (abs(determinant) <= 0.0000001) { continue; }
        let inv = 1.0 / determinant;
        let t = light.position_radius.xyz - wp_triangle.a.xyz;
        let u = dot(t, p) * inv;
        if (u < 0.00001 || u > 0.99999) { continue; }
        let q = cross(t, e1);
        let v = dot(direction, q) * inv;
        if (v < 0.00001 || u + v > 0.99999) { continue; }
        let hit = dot(e2, q) * inv;
        
        
        if (hit < 0.25 || hit > distance - 0.25) { continue; }
        let color = wp_triangle.color_a.rgb * (1.0 - u - v)
                  + wp_triangle.color_b.rgb * u + wp_triangle.color_c.rgb * v;
        throughput *= clamp(color, float3(0.0), float3(1.0));
        if (all(throughput < float3(0.001))) { return float3(0.0); }
    }
    return throughput;
}




float3 raster_sun_glass_throughput(float3 receiver, float3 normal) {
    if ((lighting_settings.feature_flags.z & 0x200u) == 0u) { return float3(1.0); }
    
    if (wp_length(raster_glass_slots) <= 8u || raster_glass_slots[8u].header.x == 0u) {
        return float3(1.0);
    }
    let toward_sun = -shadow_settings.light_direction_enabled.xyz;
    let len_sq = dot(toward_sun, toward_sun);
    if (len_sq < 1.0e-8) { return float3(1.0); }
    let direction = toward_sun * rsqrt(len_sq);
    let safe_normal = normal * rsqrt(max(dot(normal, normal), 1.0e-12));
    let oriented = select(dot(safe_normal, direction) >= 0.0, safe_normal, -safe_normal);
    let origin = receiver + oriented * 0.5;
    var transmission = float3(1.0);
    
    for (var slot = 8u; slot < 16u; slot += 1u) {
        if (slot >= wp_length(raster_glass_slots)) { break; }
        let count = min(raster_glass_slots[slot].header.x, 64u);
        if (count == 0u) { continue; }
        
        
        let bounds = raster_glass_slots[slot].triangles[0];
        let center = float3(bounds.a.w, bounds.b.w, bounds.c.w);
        let offset = center - origin;
        let projected = dot(offset, direction);
        let radius = bounds.color_a.w;
        if (projected < -radius || dot(offset, offset) - projected * projected > radius * radius) { continue; }
        for (var i = 0u; i < count; i += 1u) {
            let tri = raster_glass_slots[slot].triangles[i];
            let e1 = tri.b.xyz - tri.a.xyz;
            let e2 = tri.c.xyz - tri.a.xyz;
            let p = cross(direction, e2);
            let determinant = dot(e1, p);
            if (abs(determinant) < 1e-7) { continue; }
            let inv = 1.0 / determinant;
            let t = origin - tri.a.xyz;
            let u = dot(t, p) * inv;
            if (u < -1e-5 || u > 1.00001) { continue; }
            let q = cross(t, e1);
            let v = dot(direction, q) * inv;
            if (v < -1e-5 || u + v > 1.00001) { continue; }
            
            
            let hit = dot(e2, q) * inv;
            if (hit < 0.25) { continue; }
            let rgb = tri.color_a.rgb * (1.0 - u - v)
                    + tri.color_b.rgb * u + tri.color_c.rgb * v;
            transmission *= clamp(rgb, float3(0.0), float3(1.0));
            if (all(transmission < float3(0.001))) { return float3(0.0); }
        }
    }
    return transmission;
}



float3 local_light_shadow_rgb(PointLight light, float3 world_position, float3 receiver_normal) {
    let opaque_visibility = local_light_shadow_visibility(light, world_position, receiver_normal);
    if (opaque_visibility <= 0.0) { return float3(0.0); }
    let transmission = raster_glass_throughput(light, world_position);
    if ((lighting_settings.feature_flags.z & 0x400u) != 0u) {
        return select(any(transmission < float3(0.995)), float3(1.0, 0.05, 0.8), float3(1.0)) * opaque_visibility;
    }
    if ((lighting_settings.feature_flags.z & 0x800u) != 0u) {
        return (float3(1.0) - transmission) * opaque_visibility;
    }
    return float3(opaque_visibility) * transmission;
}



