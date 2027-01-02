

float3x3 geometric_frame(VertexOut input) {
let geometric = normalize(input.world_normal);
    var helper = float3(0.0, 0.0, 1.0);
    if ((abs(geometric.z) > 0.9)) {
        helper = float3(0.0, 1.0, 0.0);
    }
    let tangent = normalize(cross(helper, geometric));
    let bitangent = normalize(cross(geometric, tangent));
    return float3x3(tangent, bitangent, geometric);
}


float3x3 cotangent_frame(VertexOut input) {
let geometric = normalize(input.world_normal);
    let dp1 = ddx(input.world_position);
    let dp2 = ddy(input.world_position);
    let duv1 = ddx(input.uv);
    let duv2 = ddy(input.uv);
    let determinant = duv1.x * duv2.y - duv1.y * duv2.x;
    
    
    
    if ((abs(determinant) <= 1e-4 * length(duv1) * length(duv2))) {
        return geometric_frame(input);
    }
    let tangent = normalize((dp1 * duv2.y - dp2 * duv1.y) / determinant);
    let bitangent = normalize((-dp1 * duv2.x + dp2 * duv1.x) / determinant);
    return float3x3(tangent, bitangent, geometric);
}


float4 companion_sample_height(float2 uv, float2 uv_dx, float2 uv_dy) {
if ((PBR_COMPANION_SAMPLER)) {
        if ((POM_MIP_AWARE)) {
            return textureSampleGrad(height_texture, pbr_sampler, uv, uv_dx, uv_dy);
        }
        return textureSampleLevel(height_texture, pbr_sampler, uv, 0.0);
    }
    if ((POM_MIP_AWARE)) {
        return textureSampleGrad(height_texture, base_sampler, uv, uv_dx, uv_dy);
    }
    return textureSampleLevel(height_texture, base_sampler, uv, 0.0);
}


float4 companion_sample_normal(float2 uv) {
if ((PBR_COMPANION_SAMPLER)) {
        return textureSample(normal_texture, pbr_sampler, uv);
    }
    return textureSample(normal_texture, base_sampler, uv);
}


float2 parallax_uv(VertexOut input, float3x3 shared_frame) {
if ((!ENABLE_POM || (material_flags() & MATERIAL_FLAG_HEIGHT_MAP) == 0u)) {
        return input.uv;
    }
    var frame = shared_frame;
    if ((!PBR_SHARED_TANGENT_FRAME)) {
        frame = cotangent_frame(input);
    }
    let view_world = normalize(camera.camera_pos_time.xyz - input.world_position);
    let view_ts = float3(
        dot(view_world, frame[0]),
        dot(view_world, frame[1]),
        dot(view_world, frame[2])
    );
    if ((view_ts.z <= 0.05)) {
        return input.uv;
    }

    // values.z: r_parallaxScale * 1000, over the authored depth or the default 0.04.
    let height_scale = djk_select(0.04, material.params.y, material.params.y > 0.0) * float(pbr_settings.values.z) * 0.001;
    let grazing = 1.0 - clamp(view_ts.z, 0.0, 1.0);
    var layer_count = uint(round(lerp(8.0, 24.0, grazing)));
    let uv_dx = ddx(input.uv);
    let uv_dy = ddy(input.uv);
    if ((POM_ADAPTIVE_STEPS)) {
        
        
        
        let uv_per_pixel = max(max(length(uv_dx), length(uv_dy)), 1e-6);
        let max_uv_shift = length((view_ts.xy / max(view_ts.z, 0.1)) * height_scale);
        let displacement_pixels = max_uv_shift / uv_per_pixel;
        if ((displacement_pixels < 0.35)) {
            return input.uv;
        }
        let screen_layers = clamp(ceil(displacement_pixels * 2.0), 4.0, 24.0);
        layer_count = max(4u, min(layer_count, uint(screen_layers)));
    }
    let safe_layer_count = max(layer_count, 1u);
    let layer_depth = 1.0 / float(safe_layer_count);
    let uv_step = (view_ts.xy / max(view_ts.z, 0.1)) * height_scale / float(safe_layer_count);

    var uv = input.uv;
    var previous_uv = uv;
    var current_layer_depth = 0.0;
    let first_height_sample = companion_sample_height(uv, uv_dx, uv_dy);
    var sampled_depth = 1.0 - djk_select(first_height_sample.r, first_height_sample.a, (material_flags() & MATERIAL_FLAG_HEIGHT_FROM_ALPHA) != 0u);
    var previous_sampled_depth = sampled_depth;
    var i = 0u;
    while (true) {
        if ((i >= layer_count || current_layer_depth >= sampled_depth)) {
            break;
        }
        previous_uv = uv;
        previous_sampled_depth = sampled_depth;
        uv -= uv_step;
        current_layer_depth += layer_depth;
        let height_sample = companion_sample_height(uv, uv_dx, uv_dy);
        sampled_depth = 1.0 - djk_select(height_sample.r, height_sample.a, (material_flags() & MATERIAL_FLAG_HEIGHT_FROM_ALPHA) != 0u);
        i += 1u;
    }

    
    
    let after = sampled_depth - current_layer_depth;
    let before = previous_sampled_depth - (current_layer_depth - layer_depth);
    let denominator = after - before;
    var weight = 0.5;
    if ((abs(denominator) >= 1e-5)) {
        weight = clamp(after / denominator, 0.0, 1.0);
    }
    return lerp(uv, previous_uv, weight);
}


float3 cotangent_normal(VertexOut input, float2 uv, float3x3 shared_frame) {
let geometric = normalize(input.world_normal);
    if ((!ENABLE_PBR || (material_flags() & MATERIAL_FLAG_NORMAL_MAP) == 0u)) {
        return geometric;
    }
    var map_normal = companion_sample_normal(uv).xyz * 2.0 - float3(1.0);
    // rend2 CalcNormal (lightall.glsl): scale XY, then rebuild Z, so two-
    // channel BC5 normals (rend2 LATC2) decode like uncompressed ones.
    map_normal.x = map_normal.x * material.pbr_params0.x;
    map_normal.y = map_normal.y * material.pbr_params0.y;
    map_normal.z = sqrt(clamp(1.0 - map_normal.x * map_normal.x - map_normal.y * map_normal.y, 0.0, 1.0));
    var frame = shared_frame;
    if ((!PBR_SHARED_TANGENT_FRAME)) {
        frame = cotangent_frame(input);
    }
    return normalize(frame[0] * map_normal.x + frame[1] * map_normal.y + frame[2] * map_normal.z);
}


float sample_shadow_map_bevy_hardware(float2 light_local, float depth, int cascade) {
return textureSampleCompareLevel(
        shadow_texture,
        shadow_sampler,
        light_local,
        cascade,
        depth
    );
}


float sample_shadow_map_bevy_castano(float2 light_local, float depth, int cascade) {
let shadow_map_size = float2(textureDimensions(shadow_texture));
    let inv_shadow_map_size = 1.0 / shadow_map_size;
    let uv = light_local * shadow_map_size;
    var base_uv = floor(uv + 0.5);
    let ss = uv.x + 0.5 - base_uv.x;
    let tt = uv.y + 0.5 - base_uv.y;
    base_uv = (base_uv - 0.5) * inv_shadow_map_size;

    let uw0 = 4.0 - 3.0 * ss;
    let uw1 = 7.0;
    let uw2 = 1.0 + 3.0 * ss;
    let u0 = (3.0 - 2.0 * ss) / uw0 - 2.0;
    let u1 = (3.0 + ss) / uw1;
    let u2 = ss / uw2 + 2.0;

    let vw0 = 4.0 - 3.0 * tt;
    let vw1 = 7.0;
    let vw2 = 1.0 + 3.0 * tt;
    let v0 = (3.0 - 2.0 * tt) / vw0 - 2.0;
    let v1 = (3.0 + tt) / vw1;
    let v2 = tt / vw2 + 2.0;

    var sum = 0.0;
    sum += uw0 * vw0 * sample_shadow_map_bevy_hardware(base_uv + float2(u0, v0) * inv_shadow_map_size, depth, cascade);
    sum += uw1 * vw0 * sample_shadow_map_bevy_hardware(base_uv + float2(u1, v0) * inv_shadow_map_size, depth, cascade);
    sum += uw2 * vw0 * sample_shadow_map_bevy_hardware(base_uv + float2(u2, v0) * inv_shadow_map_size, depth, cascade);
    sum += uw0 * vw1 * sample_shadow_map_bevy_hardware(base_uv + float2(u0, v1) * inv_shadow_map_size, depth, cascade);
    sum += uw1 * vw1 * sample_shadow_map_bevy_hardware(base_uv + float2(u1, v1) * inv_shadow_map_size, depth, cascade);
    sum += uw2 * vw1 * sample_shadow_map_bevy_hardware(base_uv + float2(u2, v1) * inv_shadow_map_size, depth, cascade);
    sum += uw0 * vw2 * sample_shadow_map_bevy_hardware(base_uv + float2(u0, v2) * inv_shadow_map_size, depth, cascade);
    sum += uw1 * vw2 * sample_shadow_map_bevy_hardware(base_uv + float2(u1, v2) * inv_shadow_map_size, depth, cascade);
    sum += uw2 * vw2 * sample_shadow_map_bevy_hardware(base_uv + float2(u2, v2) * inv_shadow_map_size, depth, cascade);
    return sum * (1.0 / 144.0);
}
