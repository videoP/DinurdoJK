// WP04 translated source fragment: crates/jka-client-core/src/shader_modules/geometry/sky.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.




VertexOut sky_vertex(VertexIn wp_input, uint instance_index, uint legacy_dlight_surface_id) {
    var wp_output = world_vertex(wp_input, instance_index, legacy_dlight_surface_id);
    wp_output.clip_position.z = 0.0;
    return wp_output;
}



float2 sky_uv(float s, float t) {
    
    
    return clamp(float2((s + 1.0) * 0.5, (1.0 - t) * 0.5), float2(0.001), float2(0.999));
}






float2 sky_cloud_uv(float3 d, float height) {
    let radius = 4096.0;
    let dd = dot(d, d);
    let discriminant = d.z * d.z * radius * radius + dd * (2.0 * radius * height + height * height);
    let p = (-2.0 * d.z * radius + 2.0 * sqrt(discriminant)) / (2.0 * dd);
    var v = d * p;
    v.z = v.z + radius;
    v = normalize(v);
    return float2(acos(clamp(v.x, -1.0, 1.0)), acos(clamp(v.y, -1.0, 1.0)));
}



float4 sky_cloud_stage_color(float4 vertex_color) {
    var stage_color = material.color;
    if ((material_flags() & MATERIAL_FLAG_RGB_VERTEX) != 0u) {
        stage_color = float4(stage_color.rgb * vertex_color.rgb, stage_color.a);
    } else if ((material_flags() & MATERIAL_FLAG_RGB_ONE_MINUS_VERTEX) != 0u) {
        stage_color = float4(stage_color.rgb * (float3(1.0) - vertex_color.rgb), stage_color.a);
    }
    if ((material_flags() & MATERIAL_FLAG_ALPHA_VERTEX) != 0u) {
        stage_color.a = stage_color.a * vertex_color.a;
    } else if ((material_flags() & MATERIAL_FLAG_ALPHA_ONE_MINUS_VERTEX) != 0u) {
        stage_color.a = stage_color.a * (1.0 - vertex_color.a);
    }
    return apply_wave_gens(stage_color);
}




float4 vanilla_sky_night_tone(float4 color) {
    let night = clamp(lighting_settings.runtime_sun_direction.w, 0.0, 1.0);
    if (night <= 0.0) { return color; }
    let luminance = dot(color.rgb, float3(0.2126, 0.7152, 0.0722));
    let muted = lerp(color.rgb, float3(luminance), night * 0.35);
    let night_gain = lerp(float3(1.0), float3(0.0125, 0.01875, 0.03), float3(night));
    return float4(muted * night_gain, color.a);
}

float4 sky_cloud_color(VertexOut wp_input, float3 d) {
    
    let a = abs(d);
    if (d.z < 0.0 && a.z >= a.x && a.z >= a.y) {
        discard;
    }
    let uv = apply_tc_mods(sky_cloud_uv(d, material.params.z), float3(0.0));
    let base = wp_sample(base_texture, base_sampler, uv) * sky_cloud_stage_color(wp_input.color);
    if ((material.params.x > 0.0 && base.a < material.params.x || material.params.x < 0.0 && base.a >= -material.params.x)) {
        discard;
    }
    return vanilla_sky_night_tone(base);
}



float4 outer_sky_identity_light(float4 color) {
    let sky_flags = camera.render_flags.y;
    var compensated = color;
    if ((sky_flags & 131072u) != 0u) {
        compensated = float4(jk2_fast_decode(jk2_fast_encode(color.rgb) * 0.5), color.a);
    } else if ((sky_flags & 262144u) != 0u) {
        compensated = float4(color.rgb * 0.5, color.a);
    }
    return vanilla_sky_night_tone(compensated);
}



float4 sample_outer_sky(float3 d) {
    return outer_sky_identity_light(sample_outer_sky_raw(d));
}
float4 sample_outer_sky_raw(float3 d) {
    let a = abs(d);
    if (a.x >= a.y && a.x >= a.z) {
        let inv = 1.0 / max(a.x, 0.0000001);
        if (d.x >= 0.0) {
            return wp_sample(sky_rt, sky_sampler, sky_uv(-d.y * inv, d.z * inv));
        }
        return wp_sample(sky_lf, sky_sampler, sky_uv(d.y * inv, d.z * inv));
    }
    if (a.y >= a.x && a.y >= a.z) {
        let inv = 1.0 / max(a.y, 0.0000001);
        if (d.y >= 0.0) {
            return wp_sample(sky_bk, sky_sampler, sky_uv(d.x * inv, d.z * inv));
        }
        return wp_sample(sky_ft, sky_sampler, sky_uv(-d.x * inv, d.z * inv));
    }
    let inv = 1.0 / max(a.z, 0.0000001);
    if (d.z >= 0.0) {
        return wp_sample(sky_up, sky_sampler, sky_uv(-d.y * inv, -d.x * inv));
    }
    return wp_sample(sky_dn, sky_sampler, sky_uv(-d.y * inv, d.x * inv));
}









float4 sample_sky_cost_probe(float3 d, uint probe) {
    if (probe == 1u) {
        return float4(0.2, 0.4, 0.6, 1.0);
    }
    if (probe == 2u) {
        return wp_sample(sky_rt, sky_sampler, float2(0.5, 0.5));
    }
    if (probe == 3u) {
        let inv = 1.0 / max(abs(d.z), 0.0000001);
        return wp_sample(sky_up, sky_sampler, sky_uv(-d.y * inv, -d.x * inv));
    }
    return sample_outer_sky(d);
}



float3 sky_box_direction(uint face, float p, float q) {
    switch (face) {
        case 0u: { return float3(1.0, -p, q); }   
        case 1u: { return float3(p, 1.0, q); }    
        case 2u: { return float3(-1.0, p, q); }   
        case 3u: { return float3(-p, -1.0, q); }  
        case 4u: { return float3(-q, -p, 1.0); }  
        default: { return float3(q, -p, -1.0); }  
    }
}



float4 sky_box_clip(float3 d) {
    let position = camera.camera_pos_time.xyz + float3(d.x, d.z, -d.y) * 1024.0;
    var clip = mul(float4(position, 1.0), camera.view_proj);
    clip.z = 0.0;
    return clip;
}



float2 sky_box_uv(float2 uv) {
    return clamp(uv, float2(0.001), float2(0.999));
}



