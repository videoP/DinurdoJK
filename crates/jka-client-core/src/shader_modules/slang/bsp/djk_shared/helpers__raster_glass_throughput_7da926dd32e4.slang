

float3 raster_glass_throughput(PointLight light, float3 receiver) {
if (((lighting_settings.feature_flags.z & 0x200u) == 0u
        || lighting_settings.local_shadows.x == 0u || light.shadow.x < 0.5)) {
        return float3(1.0);
    }
    let slot_index = uint(light.shadow.x - 1.0);
    if ((slot_index >= djk_length_raster_glass_slots())) { return float3(1.0); }
    let count = min(raster_glass_slots[slot_index].header.x, 64u);
    if ((count == 0u)) { return float3(1.0); }
    let ray = receiver - light.position_radius.xyz;
    let distance = length(ray);
    if ((distance < 0.5 || distance > light.position_radius.w)) { return float3(1.0); }
    let direction = ray / distance;
    var throughput = float3(1.0);
    for (var i = 0u; i < count; i += 1u) {
        let triangle = raster_glass_slots[slot_index].triangles[i];
        let e1 = triangle.b.xyz - triangle.a.xyz;
        let e2 = triangle.c.xyz - triangle.a.xyz;
        let p = cross(direction, e2);
        let determinant = dot(e1, p);
        if ((abs(determinant) <= 0.0000001)) { continue; }
        let inv = 1.0 / determinant;
        let t = light.position_radius.xyz - triangle.a.xyz;
        let u = dot(t, p) * inv;
        if ((u < 0.00001 || u > 0.99999)) { continue; }
        let q = cross(t, e1);
        let v = dot(direction, q) * inv;
        if ((v < 0.00001 || u + v > 0.99999)) { continue; }
        let hit = dot(e2, q) * inv;
        
        
        if ((hit < 0.25 || hit > distance - 0.25)) { continue; }
        let color = triangle.color_a.rgb * (1.0 - u - v)
                  + triangle.color_b.rgb * u + triangle.color_c.rgb * v;
        throughput *= clamp(color, float3(0.0), float3(1.0));
        if ((all(throughput < float3(0.001)))) { return float3(0.0); }
    }
    return throughput;
}


float3 raster_sun_glass_throughput(float3 receiver, float3 normal) {
if (((lighting_settings.feature_flags.z & 0x200u) == 0u)) { return float3(1.0); }
    
    if ((djk_length_raster_glass_slots() <= 8u || raster_glass_slots[8u].header.x == 0u)) {
        return float3(1.0);
    }
    let toward_sun = -shadow_settings.light_direction_enabled.xyz;
    let len_sq = dot(toward_sun, toward_sun);
    if ((len_sq < 1.0e-8)) { return float3(1.0); }
    let direction = toward_sun * rsqrt(len_sq);
    let safe_normal = normal * rsqrt(max(dot(normal, normal), 1.0e-12));
    let oriented = djk_select(-safe_normal, safe_normal, dot(safe_normal, direction) >= 0.0);
    let origin = receiver + oriented * 0.5;
    var transmission = float3(1.0);
    
    for (var slot = 8u; slot < 16u; slot += 1u) {
        if ((slot >= djk_length_raster_glass_slots())) { break; }
        let count = min(raster_glass_slots[slot].header.x, 64u);
        if ((count == 0u)) { continue; }
        
        
        let bounds = raster_glass_slots[slot].triangles[0];
        let center = float3(bounds.a.w, bounds.b.w, bounds.c.w);
        let offset = center - origin;
        let projected = dot(offset, direction);
        let radius = bounds.color_a.w;
        if ((projected < -radius || dot(offset, offset) - projected * projected > radius * radius)) { continue; }
        for (var i = 0u; i < count; i += 1u) {
            let tri = raster_glass_slots[slot].triangles[i];
            let e1 = tri.b.xyz - tri.a.xyz;
            let e2 = tri.c.xyz - tri.a.xyz;
            let p = cross(direction, e2);
            let determinant = dot(e1, p);
            if ((abs(determinant) < 1e-7)) { continue; }
            let inv = 1.0 / determinant;
            let t = origin - tri.a.xyz;
            let u = dot(t, p) * inv;
            if ((u < -1e-5 || u > 1.00001)) { continue; }
            let q = cross(t, e1);
            let v = dot(direction, q) * inv;
            if ((v < -1e-5 || u + v > 1.00001)) { continue; }
            
            
            let hit = dot(e2, q) * inv;
            if ((hit < 0.25)) { continue; }
            let rgb = tri.color_a.rgb * (1.0 - u - v)
                    + tri.color_b.rgb * u + tri.color_c.rgb * v;
            transmission *= clamp(rgb, float3(0.0), float3(1.0));
            if ((all(transmission < float3(0.001)))) { return float3(0.0); }
        }
    }
    return transmission;
}
