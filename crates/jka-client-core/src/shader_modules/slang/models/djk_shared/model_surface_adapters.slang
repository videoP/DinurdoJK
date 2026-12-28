// Shared model family: model surface adapters.
#if DJK_MODEL_SKINNED

float3 source_tangent_normal(float3 n, float3 position, float2 uv, float3 texel) {
    let dp1 = ddx(position);
    let dp2 = ddy(position);
    let duv1 = ddx(uv);
    let duv2 = ddy(uv);

    let dp2perp = cross(dp2, n);
    let dp1perp = cross(n, dp1);
    let t = dp2perp * duv1.x + dp1perp * duv2.x;
    let b = dp2perp * duv1.y + dp1perp * duv2.y;

    let scale = rsqrt(max(max(dot(t, t), dot(b, b)), 1.0e-12));
    let tangent = texel * 2.0 - 1.0;
    return normalize((t * tangent.x + b * tangent.y) * scale + n * tangent.z);
}

float source_diffuse_term(float3 n, float3 l, bool half_lambert) {
    let n_dot_l = dot(n, l);
    if (half_lambert) {
        let scaled = clamp(n_dot_l * 0.5 + 0.5, 0.0, 1.0);
        return scaled * scaled;
    }
    return clamp(n_dot_l, 0.0, 1.0);
}

float source_fresnel_ranges(float3 n, float3 v, float3 ranges) {
    var f = clamp(1.0 - dot(n, v), 0.0, 1.0);
    f = f * f - 0.5;
    return ranges.y + select(f >= 0.0, ranges.z, ranges.x) * f;
}

float source_fresnel4(float3 n, float3 v) {
    let f = clamp(1.0 - dot(n, v), 0.0, 1.0);
    let f2 = f * f;
    return f2 * f2;
}

SourceLighting source_add_light(SourceLighting sum, float3 n, float3 v, float3 direction, float3 radiance, float4 phong, bool half_lambert) {
    var result_ = sum;
    let length_sq = dot(direction, direction);
    if (length_sq <= 1.0e-8) {
        return result_;
    }
    let l = direction * rsqrt(length_sq);
    let color = radiance / 255.0;
    result_.diffuse += color * source_diffuse_term(n, l, half_lambert);
    if (phong.x > 0.0) {

        let reflected = n * (2.0 * dot(n, v)) - v;
        let l_dot_r = clamp(dot(reflected, l), 0.0, 1.0);
        let n_dot_l = clamp(dot(n, l), 0.0, 1.0);
        result_.specular += color * (pow(l_dot_r, phong.y) * n_dot_l);
        if (phong.z > 0.0) {
            result_.rim += color * (pow(l_dot_r, phong.w) * n_dot_l);
        }
    }
    return result_;
}

// Direct light on a metal/rough surface, GGX with Smith visibility. The classic light scale has no 1/pi, so the
// specular lobe carries the pi instead.
float3 metal_rough_light(float3 n, float3 v, float3 direction, float3 radiance, float3 diffuse, float3 f0, float rough) {
    let length_sq = dot(direction, direction);
    if (length_sq <= 1.0e-8) { return float3(0.0); }
    let l = direction * rsqrt(length_sq);
    let nl = clamp(dot(n, l), 0.0, 1.0);
    if (nl <= 0.0) { return float3(0.0); }
    let nv = clamp(dot(n, v), 0.001, 1.0);
    let h = normalize(l + v);
    let nh = clamp(dot(n, h), 0.0, 1.0);
    let a2 = rough * rough * rough * rough;
    let d = nh * nh * (a2 - 1.0) + 1.0;
    let visibility = 0.5 / max(nl * sqrt(a2 + (1.0 - a2) * nv * nv) + nv * sqrt(a2 + (1.0 - a2) * nl * nl), 1.0e-5);
    let fresnel = f0 + (1.0 - f0) * pow(1.0 - clamp(dot(v, h), 0.0, 1.0), 5.0);
    return radiance / 255.0 * nl * (diffuse + fresnel * visibility * a2 / max(d * d, 1.0e-7));
}

// SourceMaterialParams::metal_rough: `surface` is normal x, normal y, roughness, metalness. Models have no reflection
// probe, so the light around the surface stands in for its reflection. That light is too even for a gloss: on a
// non-metal it would only be a grey veil, so there it counts by how much of it comes from the mirrored side.
float4 metal_rough_color(VertexOut input, float4 tex, float4 surface) {
    let draw = skin_draws[input.draw_index];
    let xy = surface.rg * 2.0 - 1.0;
    let z = sqrt(max(1.0 - dot(xy, xy), 0.0));
    let n = source_tangent_normal(normalize(input.normal), input.world_position, input.uv, float3(surface.rg, z * 0.5 + 0.5));
    let v = normalize(camera.camera_pos_time.xyz - input.world_position);
    let rough = clamp(surface.b, 0.08, 1.0);
    let albedo = tex.rgb * input.color.rgb;
    let diffuse = albedo * (1.0 - surface.a);
    let f0 = lerp(float3(0.04), albedo, surface.a);
    // Environment BRDF fit by Karis.
    let r = rough * float4(-1.0, -0.0275, -0.572, 0.022) + float4(1.0, 0.0425, 1.04, -0.04);
    let a004 = min(r.x * r.x, exp2(-9.28 * clamp(dot(n, v), 0.0, 1.0))) * r.x + r.y;
    let mirror = f0 * (r.z - 1.04 * a004) + (r.w + 1.04 * a004);
    let alpha = tex.a * input.color.a;
    if (draw.params.y == 0u) {
        // Rough surfaces gather light from around their normal.
        let toward = normalize(lerp(reflect(-v, n), n, rough * rough));
        let seen = lit_color(toward, input.world_position, float4(1.0)).rgb;
        let behind = lit_color(-toward, input.world_position, float4(1.0)).rgb;
        let side = seen / max(seen + behind, float3(1.0e-4));
        return float4(lit_color(n, input.world_position, float4(diffuse, 1.0)).rgb
            + seen * mirror * lerp(side * side, float3(1.0), surface.a), alpha);
    }
    var color = draw.classic_ambient.xyz / 255.0 * twModelAmbient(input.world_position, n) * (diffuse + mirror * lerp(0.25, 1.0, surface.a));
    let direct = twModelDirect(input.world_position, n);
    color += metal_rough_light(n, v, draw.classic_direction.xyz, draw.classic_directed.xyz * direct, diffuse, f0, rough);
    color += metal_rough_light(n, v, draw.classic_sun_direction.xyz, draw.classic_sun_directed.xyz * direct, diffuse, f0, rough);
    return float4(color * model_brightness() * sky_world_model_gain(n, input.world_position)
        + diffuse * model_brightness() * model_indirect_probe_light(input.world_position, n), alpha);
}

float4 source_material_color(VertexOut input, float4 tex) {
    let draw = skin_draws[input.draw_index];

    let normal_texel = normal_texture.Sample(base_sampler, input.uv);
    if ((uint(draw.source_fresnel.w) & 4u) != 0u) { return metal_rough_color(input, tex, normal_texel); }
    if (draw.params.y == 0u) {
        if ((uint(draw.source_fresnel.w) & 2u) != 0u) {
            // Rough reflection of the volume's light: phong.z is the reflectance at grazing angles.
            let bumped = source_tangent_normal(normalize(input.normal), input.world_position, input.uv, normal_texel.rgb);
            let view = normalize(camera.camera_pos_time.xyz - input.world_position);
            let reflectance = lerp(0.04, draw.source_phong.z, source_fresnel4(bumped, view)) * normal_texel.a;
            let mirrored = lit_color(reflect(-view, bumped), input.world_position, float4(1.0)).rgb;
            let base = lit_color(bumped, input.world_position, tex) * input.color;
            return float4(base.rgb + mirrored * reflectance, base.a);
        }

        return lit_color(input.normal, input.world_position, tex) * input.color;
    }
    let geometric = normalize(input.normal);
    let n = source_tangent_normal(geometric, input.world_position, input.uv, normal_texel.rgb);
    let v = normalize(camera.camera_pos_time.xyz - input.world_position);
    let ambient = draw.classic_ambient.xyz / 255.0 * twModelAmbient(input.world_position,n);
    let half_lambert = (uint(draw.source_fresnel.w) & 1u) != 0u;

    SourceLighting sum;
    sum.diffuse = ambient;
    sum.specular = float3(0.0);
    sum.rim = float3(0.0);
    sum = source_add_light(
        sum,
        n,
        v,
        draw.classic_direction.xyz,
        draw.classic_directed.xyz * twModelDirect(input.world_position,n),
        draw.source_phong,
        half_lambert
    );
    
    sum = source_add_light(
        sum,
        n,
        v,
        draw.classic_sun_direction.xyz,
        draw.classic_sun_directed.xyz * twModelDirect(input.world_position,n),
        draw.source_phong,
        half_lambert
    );

    var specular = sum.specular
        * (normal_texel.a
            * source_fresnel_ranges(n, v, draw.source_fresnel.xyz)
            * draw.source_phong.x);
    let rim_boost = draw.source_phong.z;
    if (rim_boost > 0.0) {

        let rim_multiply = source_fresnel4(n, v);

        specular = max(specular, sum.rim * rim_multiply);
        specular += (ambient * rim_boost) * clamp(rim_multiply * n.y, 0.0, 1.0);
    }

    let lighting = clamp(sum.diffuse, float3(0.0), float3(1.0));
    let albedo = tex.rgb * model_brightness() * input.color.rgb;
    return float4((albedo * lighting + specular) * sky_world_model_gain(n, input.world_position) + albedo * model_indirect_probe_light(input.world_position, n), tex.a * input.color.a);
}

float4 shaded_color(VertexOut input, float4 tex) {
    if (ENABLE_SOURCE_MATERIAL) {
        return source_material_color(input, tex);
    }
#if DJK_ENABLE_TIDEWATER_LIGHTING
    let draw = skin_draws[input.draw_index];
    if (draw.params.y != 0u && draw.color.a > -3.0 && !twModelExcluded && tw_receiver::eligible(input.world_position)) {
        let n = normalize(input.normal);
        let lighting = clamp(input.tw_classic_ambient * twModelAmbient(input.world_position,n) + input.tw_classic_direct * twModelDirect(input.world_position,n), float3(0.0), float3(1.0));
        VertexOut lit = input;
        lit.color = float4(draw.color.rgb * lighting * select((draw.params.y & 2u) != 0u, -1.0, 1.0), input.color.a);
        return model_lit_surface(lit, tex, input.color.a);
    }
#endif
    return model_lit_surface(input, tex, input.color.a);
}

float immersion_wetness(VertexOut input) {
    if (!ENABLE_MODEL_WET) { return 0.0; }
    let draw = skin_draws[input.draw_index];
    if (draw.water_base.w < 0.5) { return 0.0; }
    let band = clamp((input.world_position.y - draw.water_base.x) * 0.125, 0.0, 7.0);
    let lo = uint(band);
    let hi = min(lo + 1u, 7u);
    float levels[8] = {draw.water_bands0.x, draw.water_bands0.y, draw.water_bands0.z, draw.water_bands0.w, draw.water_bands1.x, draw.water_bands1.y, draw.water_bands1.z, draw.water_bands1.w};
    return lerp(levels[lo], levels[hi], frac(band));
}

float4 disintegration_shaded_color(VertexOut input, float4 tex) {
    // Ghoul2 Source material and classic paths retain their original input alpha.
    return shaded_color(input, tex);
}

// Albedo for the per-pixel runtime lights (studio_light_color). The classic vertex colour
// already holds the folded light-grid lighting, so in game (no studio environment) the
// classic path uses the draw tint instead: a lamp on a dark player is not darkened twice.
float4 forward_light_albedo(VertexOut input, float4 tex) {
    let draw = skin_draws[input.draw_index];
    if (entity_lighting.values.w == 0u && !ENABLE_SOURCE_MATERIAL && draw.params.y != 0u && draw.color.a > -3.0) {
        return tex * float4(draw.color.rgb, input.color.a);
    }
    return tex * float4(abs(input.color.rgb), input.color.a);
}
float4 model_capture_alpha(float4 color) { return color; }
#else

float4 shaded_color(VertexOut input, float4 tex) {
    return model_lit_surface(input, tex, input.color.a);
}
float4 disintegration_shaded_color(VertexOut input, float4 tex) {
    return model_lit_surface(input, tex, 1.0);
}
// MD3 classic lighting is baked into the vertex colour on the CPU; no unlit tint is kept.
float4 forward_light_albedo(VertexOut input, float4 tex) { return tex * float4(abs(input.color.rgb), input.color.a); }
float immersion_wetness(VertexOut input) { return input.water_wetness; }
float4 model_capture_alpha(float4 color) {
    return float4(color.rgb, select(CAPTURE_OPAQUE_ALPHA, 1.0, color.a));
}
#endif
