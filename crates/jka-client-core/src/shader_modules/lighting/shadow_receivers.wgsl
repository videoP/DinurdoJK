// Shared WGSL source fragments. Expanded at their original declaration positions by shader_source_codegen.rs.
// Sections may require declarations in the consumer; see shader_modules/README.md.

// @djk-section local_light_shadow_visibility
fn local_light_shadow_visibility(light: PointLight, world_position: vec3<f32>, receiver_normal: vec3<f32>) -> f32 {
    let stationary=sample_local_shadow_visibility(light,world_position,receiver_normal);
    if (lighting_settings.baked_sun_debug_mode.w & 1u) == 0u { return stationary; }
    return min(stationary,baked_local_moving_visibility(light,world_position,receiver_normal));
}
// @djk-endsection

// @djk-section RasterGlassTriangle
struct RasterGlassTriangle {
    a: vec4<f32>, b: vec4<f32>, c: vec4<f32>,
    color_a: vec4<f32>, color_b: vec4<f32>, color_c: vec4<f32>,
};
struct RasterGlassSlot {
    header: vec4<u32>,
    triangles: array<RasterGlassTriangle, 64>,
};
// @djk-endsection

// @djk-section raster_glass_throughput
fn raster_glass_throughput(light: PointLight, receiver: vec3<f32>) -> vec3<f32> {
    if ((lighting_settings.feature_flags.z & 0x200u) == 0u
        || lighting_settings.local_shadows.x == 0u || light.shadow.x < 0.5) {
        return vec3<f32>(1.0);
    }
    let slot_index = u32(light.shadow.x - 1.0);
    if (slot_index >= arrayLength(&raster_glass_slots)) { return vec3<f32>(1.0); }
    let count = min(raster_glass_slots[slot_index].header.x, 64u);
    if (count == 0u) { return vec3<f32>(1.0); }
    let ray = receiver - light.position_radius.xyz;
    let distance = length(ray);
    if (distance < 0.5 || distance > light.position_radius.w) { return vec3<f32>(1.0); }
    let direction = ray / distance;
    var throughput = vec3<f32>(1.0);
    for (var i = 0u; i < count; i += 1u) {
        let triangle = raster_glass_slots[slot_index].triangles[i];
        let e1 = triangle.b.xyz - triangle.a.xyz;
        let e2 = triangle.c.xyz - triangle.a.xyz;
        let p = cross(direction, e2);
        let determinant = dot(e1, p);
        if (abs(determinant) <= 0.0000001) { continue; }
        let inv = 1.0 / determinant;
        let t = light.position_radius.xyz - triangle.a.xyz;
        let u = dot(t, p) * inv;
        if (u < 0.00001 || u > 0.99999) { continue; }
        let q = cross(t, e1);
        let v = dot(direction, q) * inv;
        if (v < 0.00001 || u + v > 0.99999) { continue; }
        let hit = dot(e2, q) * inv;
        // This is the essential depth test: a pane behind the receiver
        // never casts colored light onto a surface in front of it.
        if (hit < 0.25 || hit > distance - 0.25) { continue; }
        let color = triangle.color_a.rgb * (1.0 - u - v)
                  + triangle.color_b.rgb * u + triangle.color_c.rgb * v;
        throughput *= clamp(color, vec3<f32>(0.0), vec3<f32>(1.0));
        if (all(throughput < vec3<f32>(0.001))) { return vec3<f32>(0.0); }
    }
    return throughput;
}

// Directional thin-glass transmission. Uses the same per-triangle linear RGB
// throughput as local lights, but the segment extends toward shaderSun rather
// than a finite point emitter. Opaque cascade visibility is always applied first.
fn raster_sun_glass_throughput(receiver: vec3<f32>, normal: vec3<f32>) -> vec3<f32> {
    if ((lighting_settings.feature_flags.z & 0x200u) == 0u) { return vec3<f32>(1.0); }
    // Empty and overflow-disabled tables take one read instead of probing eight slots.
    if (arrayLength(&raster_glass_slots) <= 8u || raster_glass_slots[8u].header.x == 0u) {
        return vec3<f32>(1.0);
    }
    let toward_sun = -shadow_settings.light_direction_enabled.xyz;
    let len_sq = dot(toward_sun, toward_sun);
    if (len_sq < 1.0e-8) { return vec3<f32>(1.0); }
    let direction = toward_sun * inverseSqrt(len_sq);
    let safe_normal = normal * inverseSqrt(max(dot(normal, normal), 1.0e-12));
    let oriented = select(-safe_normal, safe_normal, dot(safe_normal, direction) >= 0.0);
    let origin = receiver + oriented * 0.5;
    var transmission = vec3<f32>(1.0);
    // Sun casters live in reserved slots after the local-light cubemaps.
    for (var slot = 8u; slot < 16u; slot += 1u) {
        if (slot >= arrayLength(&raster_glass_slots)) { break; }
        let count = min(raster_glass_slots[slot].header.x, 64u);
        if (count == 0u) { continue; }
        // Conservative ray-vs-slot sphere check, avoiding up to 64 triangle
        // tests for almost every sunlit fragment outside this glass patch.
        let bounds = raster_glass_slots[slot].triangles[0];
        let center = vec3<f32>(bounds.a.w, bounds.b.w, bounds.c.w);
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
            // Only panes sunward of this receiver filter it. A pane behind the
            // receiving surface must not stain the ground in front of it.
            let hit = dot(e2, q) * inv;
            if (hit < 0.25) { continue; }
            let rgb = tri.color_a.rgb * (1.0 - u - v)
                    + tri.color_b.rgb * u + tri.color_c.rgb * v;
            transmission *= clamp(rgb, vec3<f32>(0.0), vec3<f32>(1.0));
            if (all(transmission < vec3<f32>(0.001))) { return vec3<f32>(0.0); }
        }
    }
    return transmission;
}
// @djk-endsection

// @djk-section local_light_shadow_rgb
fn local_light_shadow_rgb(light: PointLight, world_position: vec3<f32>, receiver_normal: vec3<f32>) -> vec3<f32> {
    let opaque_visibility = local_light_shadow_visibility(light, world_position, receiver_normal);
    if (opaque_visibility <= 0.0) { return vec3<f32>(0.0); }
    let transmission = raster_glass_throughput(light, world_position);
    if ((lighting_settings.feature_flags.z & 0x400u) != 0u) {
        return select(vec3<f32>(1.0), vec3<f32>(1.0, 0.05, 0.8),
            any(transmission < vec3<f32>(0.995))) * opaque_visibility;
    }
    if ((lighting_settings.feature_flags.z & 0x800u) != 0u) {
        return (vec3<f32>(1.0) - transmission) * opaque_visibility;
    }
    return vec3<f32>(opaque_visibility) * transmission;
}
// @djk-endsection
