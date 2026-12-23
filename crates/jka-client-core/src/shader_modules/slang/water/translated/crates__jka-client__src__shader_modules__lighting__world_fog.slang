// WP04 translated source fragment: crates/jka-client-core/src/shader_modules/lighting/world_fog.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.




struct SurfaceFogSettings {
    float4 color_depth;
    float4 flags;
};
struct LocalFogVolume {
    float4 mins;
    float4 maxs;
    float4 color_depth;
};
struct LegacyFogControl {
    float4 values;
    uint4 local_fog_count;
    LocalFogVolume local_fogs[16];
};



float legacy_srgb_channel_to_linear(float value) {
    let c = clamp(value, 0.0, 1.0);
    return select(c > 0.04045, pow((c + 0.055) / 1.055, 2.4), c / 12.92);
}

float3 legacy_authored_fog_color(float3 color) {
    
    
    
    
    return float3(
        legacy_srgb_channel_to_linear(color.r),
        legacy_srgb_channel_to_linear(color.g),
        legacy_srgb_channel_to_linear(color.b)
    );
}

float openjk_fog_texel_alpha(float texel_x) {
    
    
    
    
    let x = clamp(texel_x, 0.0, 255.0);
    let table_index = floor(clamp(x / 32.0, 0.0, 1.0) * 255.0);
    let table_value = sqrt(table_index / 255.0);
    return floor(table_value * 255.0) / 255.0;
}

float openjk_global_fog_alpha(float forward_normalized) {
    
    
    
    let texel = max(forward_normalized, 0.0) * 32.0;
    let x0 = floor(texel);
    let frac_x = frac(texel);
    let a0 = openjk_fog_texel_alpha(x0);
    let a1 = openjk_fog_texel_alpha(x0 + 1.0);
    return lerp(a0, a1, frac_x);
}





float4 apply_jump_shade(float4 color, float3 world_position) {
    if (!ENABLE_JUMP_SHADE || camera.jump_shade.w <= 0.0
        || (material_flags() & MATERIAL_FLAG_OPAQUE_STAGE) == 0u) {
        return color;
    }
    
    
    
    let facet = cross(ddx(world_position), ddy(world_position));
    if (abs(facet.y) <= 0.71 * length(facet)) {
        return color;
    }
    let wp_line = camera.jump_shade.x;
    var tint: float3 = (float3)0;
    var strength = camera.jump_shade.w;
    if (world_position.y < wp_line) {
        
        
        
        let depth = wp_line - world_position.y;
        let range = camera.jump_shade.z;
        if (depth <= range) {
            let t = depth / range;
            tint = float3(min(t * 2.0, 1.0), min((1.0 - t) * 2.0, 1.0), 0.0);
        } else if ((int(floor((depth - range) / 16.0)) & 1) == 0) {
            tint = float3(1.0, 0.0, 0.0);
        } else {
            tint = float3(1.0, 0.45, 0.75);
        }
    } else {
        
        
        let above_start = wp_line + 1.0;
        let apex = camera.jump_shade.y;
        if (world_position.y <= above_start || world_position.y > apex) {
            return color;
        }
        let u = clamp((world_position.y - above_start) / max(apex - above_start, 1.0), 0.0, 1.0);
        tint = lerp(float3(0.0, 0.0, 0.35), float3(0.0, 0.7, 0.9), u);
        strength = strength * 0.85;
    }
    return float4(lerp(color.rgb, tint, strength), color.a);
}

float2 local_fog_ray_box(float3 origin, float3 direction, float3 mins, float3 maxs) {
    var entry = 0.0;
    var exit = 1.0e30;
    for (var axis = 0u; axis < 3u; axis = axis + 1u) {
        let d = direction[axis];
        if (abs(d) < 1.0e-6) {
            if (origin[axis] < mins[axis] || origin[axis] > maxs[axis]) {
                return float2(1.0, 0.0);
            }
        } else {
            let t0 = (mins[axis] - origin[axis]) / d;
            let t1 = (maxs[axis] - origin[axis]) / d;
            entry = max(entry, min(t0, t1));
            exit = min(exit, max(t0, t1));
        }
    }
    return float2(entry, exit);
}

float local_brush_fog_distance(float3 world_position) {
    let delta = world_position - camera.camera_pos_time.xyz;
    let distance_to_surface = length(delta);
    if (legacy_fog.local_fog_count.x == 0u || distance_to_surface < 0.00001) {
        return distance_to_surface;
    }
    let dir = delta / distance_to_surface;
    let requested_color = legacy_authored_fog_color(surface_fog.color_depth.rgb);
    var matched = false;
    var fogged_length = 0.0;
    for (var index = 0u; index < min(legacy_fog.local_fog_count.x, 16u); index = index + 1u) {
        let fog = legacy_fog.local_fogs[index];
        if (abs(fog.color_depth.w - surface_fog.color_depth.w) > 0.01
            || any(abs(fog.color_depth.rgb - requested_color) > float3(0.001))) {
            continue;
        }
        matched = true;
        let interval = local_fog_ray_box(camera.camera_pos_time.xyz, dir, fog.mins.xyz, fog.maxs.xyz);
        fogged_length = max(fogged_length,
            max(min(interval.y, distance_to_surface) - max(interval.x, 0.0), 0.0));
    }
    return select(matched, fogged_length, distance_to_surface);
}



float4 legacy_fog_dither_alpha(float4 fog, float2 pixel_position) {
    if (fog.a <= 0.0 || fog.a >= 1.0) {
        return fog;
    }
    let bayer4 = wp_array_add23faeb1(
         0.0,  8.0,  2.0, 10.0,
        12.0,  4.0, 14.0,  6.0,
         3.0, 11.0,  1.0,  9.0,
        15.0,  7.0, 13.0,  5.0
    );
    let x = uint(pixel_position.x) & 3u;
    let y = uint(pixel_position.y) & 3u;
    let ordered = (bayer4[y * 4u + x] + 0.5) / 16.0 - 0.5;
    let fog_luma = clamp(dot(fog.rgb, float3(0.2126, 0.7152, 0.0722)), 0.0, 1.0);
    let assumed_scene_luma = 0.15;
    let result_luma = lerp(assumed_scene_luma, fog_luma, fog.a);
    let dark_lsb = 1.0 / (255.0 * 12.92);
    let bright_lsb = 2.275 / 255.0;
    let linear_lsb = lerp(dark_lsb, bright_lsb, sqrt(result_luma));
    let color_span = max(abs(fog_luma - assumed_scene_luma), 0.12);
    let alpha_jitter = ordered * linear_lsb / color_span;
    return float4(fog.rgb, clamp(fog.a + alpha_jitter, 0.0, 1.0));
}


func wp_array_add23faeb1(a0: float, a1: float, a2: float, a3: float, a4: float, a5: float, a6: float, a7: float, a8: float, a9: float, a10: float, a11: float, a12: float, a13: float, a14: float, a15: float) -> float[16] { var a: float[16] = {a0, a1, a2, a3, a4, a5, a6, a7, a8, a9, a10, a11, a12, a13, a14, a15}; return a; }
