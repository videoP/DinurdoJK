// Shared model family: model skin gore.
uint djk_levels_gore_reflection_probe() { uint w, h, mipCount; gore_reflection_probe.GetDimensions(0, w, h, mipCount); return mipCount; }

float gore_overlay(float a, float b) {
    if (a < 0.5) { return 2.0 * a * b; }
    return 1.0 - 2.0 * (1.0 - a) * (1.0 - b);
}

float3 gore_world_normal(float3 geometric, float3 normal_ts, float3 dp_x, float3 dp_y, float2 duv_x, float2 duv_y) {
    let uv_winding = duv_x.x * duv_y.y - duv_x.y * duv_y.x;
    let tangent_raw = (dp_x * duv_y.y - dp_y * duv_x.y) * sign(uv_winding);
    let tangent_plane = tangent_raw - geometric * dot(geometric, tangent_raw);
    let tangent_len_sq = dot(tangent_plane, tangent_plane);
    if (tangent_len_sq <= 1.0e-16) { return geometric; }
    let tangent = tangent_plane * rsqrt(tangent_len_sq);
    let bitangent_raw = (dp_y * duv_x.x - dp_x * duv_y.x) * sign(uv_winding);
    let bitangent = cross(geometric, tangent);
    let handedness = select(dot(bitangent, bitangent_raw) >= 0.0, 1.0, -1.0);
    return normalize(tangent * normal_ts.x + bitangent * (normal_ts.y * handedness)
        + geometric * normal_ts.z);
}

float gore_pow5(float x) {
    let x2 = x * x;
    return x2 * x2 * x;
}

float3 gore_direct(SkinGoreMaterial material, float3 n, float3 v, float nv, float3 toward_light, float3 radiance) {
    let length_sq = dot(toward_light, toward_light);
    if (length_sq <= 1.0e-8 || !any(radiance > float3(0.0))) {
        return float3(0.0);
    }
    let l = toward_light * rsqrt(length_sq);
    let nl = clamp(dot(n, l), 0.0, 1.0);
    let half_vector = l + v;
    let h = half_vector * rsqrt(max(dot(half_vector, half_vector), 1.0e-8));
    let nh = clamp(dot(n, h), 0.0, 1.0);
    let lh = clamp(dot(l, h), 0.0, 1.0);
    let roughness = material.roughness;
    let fd90 = 0.5 + 2.0 * lh * lh * material.perceptual_roughness;
    let diffuse = (1.0 + (fd90 - 1.0) * gore_pow5(1.0 - nl))
        * (1.0 + (fd90 - 1.0) * gore_pow5(1.0 - nv));
    let visibility = 0.5 / (nl * lerp(nv, 1.0, roughness) + nv * lerp(nl, 1.0, roughness) + 1.0e-5);
    let roughness_sq = roughness * roughness;
    let d = 1.0 + nh * nh * (roughness_sq - 1.0);
    let distribution = roughness_sq / (d * d + 1.0e-7);
    let fresnel = lerp(material.reflectance, float3(1.0), gore_pow5(1.0 - lh));
    return radiance * nl * (material.diffuse * diffuse + fresnel * (visibility * distribution));
}

float3 gore_lighting(VertexOut input, SkinGoreMaterial material, float3 n) {
    let draw = skin_draws[input.draw_index];
    let p = input.world_position;
    let v = normalize(camera.camera_pos_time.xyz - p);
    let nv = clamp(abs(dot(n, v)), 0.0, 1.0);
    let studio = entity_lighting.values.w != 0u;
    let has_light_grid = (draw.params.y & 1u) != 0u;
    var ambient = float3(1.0);
    var direct = float3(0.0);
    var probe_light = float3(0.0);
    if (studio) {
        ambient = entity_lighting.studio_ambient.rgb * entity_lighting.studio_ambient.a;
        direct = gore_direct(material, n, v, nv, entity_lighting.studio_sun_direction.xyz,
            entity_lighting.studio_sun.rgb * entity_lighting.studio_sun.a);
    } else if (has_light_grid) {
        ambient = draw.classic_ambient.rgb / 255.0;
        probe_light = max(draw.classic_directed.rgb, draw.classic_sun_directed.rgb) / 255.0;
        direct = gore_direct(material, n, v, nv, draw.classic_direction.xyz, draw.classic_directed.rgb / 255.0)
            + gore_direct(material, n, v, nv, draw.classic_sun_direction.xyz, draw.classic_sun_directed.rgb / 255.0);
    } else if (entity_lighting.values.x == 2u) {
        ambient = model_irradiance_volume_light(p, n);
    }
    for (var i = 0u; i < min(entity_lighting.values.z, 32u); i += 1u) {
        let ci = entity_lighting.studio_lights[i * 4u + 1u];
        let light = studio_light_sample(i, p);
        direct += gore_direct(material, n, v, nv, light.xyz, ci.rgb * ci.a * light.w);
    }

    let reflected = reflect(-v, n);
    let luma = float3(0.2126, 0.7152, 0.0722);

    let demo_indirect_specular = float3(0.16788375, 0.21073635, 0.28994125);
    var environment = demo_indirect_specular * clamp(dot(ambient, luma), 0.0, 1.0);
    if (draw.axis2.w > 0.5 && !studio) {
        let direction_jka = float3(reflected.x, -reflected.z, reflected.y);
        let roughness = material.perceptual_roughness;
        let probe_roughness = roughness * (1.7 - 0.7 * roughness);
        let mip = probe_roughness * float(djk_levels_gore_reflection_probe() - 1u);
        let probe = gore_reflection_probe.SampleLevel(gore_clamp_sampler, direction_jka, mip);

        let local_luma = max(dot(ambient, luma), dot(probe_light, luma));
        environment = probe.rgb * clamp(local_luma / max(probe.a, 0.0001), 0.0, 1.0);
    } else if (!studio && entity_lighting.values.x == 2u && entity_irradiance_info.volume_enabled_pad.x > 0.5) {
        let irradiance = model_irradiance_volume_light(p, reflected);
        environment = demo_indirect_specular * clamp(dot(irradiance, luma), 0.0, 1.0);
    }
    let grazing = 1.0 - nv;
    let grazing_sq = grazing * grazing;
    let env_fresnel = lerp(material.reflectance, float3(material.grazing), grazing_sq * grazing_sq);
    let env_specular = environment * env_fresnel / (1.0 + material.roughness * material.roughness);
    let sky_gain = select(bool3(studio), float3(1.0), sky_world_model_gain(n, p));
    return (ambient * material.diffuse + direct) * sky_gain + env_specular + material.diffuse * model_indirect_probe_light(p, n);
}

[shader("fragment")]
float4 fs_skin_gore(VertexOut input) : SV_Target0 {
    let uv = input.uv;
    let art_uv = uv * 3.0;
    let damage = gore_damage.Sample(gore_clamp_sampler, uv).r;
    let detail = gore_detail.Sample(gore_sampler, uv * 4.0).r;
    let mask = gore_overlay(gore_overlay(damage, detail), detail);
    let hardness = 1.0 - 0.504;
    let coverage = clamp((mask - (0.5 - hardness / 2.0)) / hardness, 0.0, 1.0);
    let edge = clamp(((1.0 - mask) - (0.5 - hardness / 2.0 - 0.124)) / (hardness / 2.0), 0.0, 1.0);
    let uv_dx = ddx(uv);
    let uv_dy = ddy(uv);
    let position_dx = ddx(input.world_position);
    let position_dy = ddy(input.world_position);

    if (mask < 0.1 || coverage < 0.5) { discard; }
    let art_dx = uv_dx * 3.0;
    let art_dy = uv_dy * 3.0;
    let albedo = base_texture.SampleGrad(base_sampler, art_uv, art_dx, art_dy).rgb;
    let metallic_smoothness = gore_metallic.SampleGrad(gore_sampler, art_uv, art_dx, art_dy).ra;
    let packed_normal = normal_texture.SampleGrad(base_sampler, art_uv, art_dx, art_dy).rg;

    let xy = (packed_normal * 2.0 - 1.0) * float2(1.0, -1.0);
    let z = sqrt(1.0 - min(dot(xy, xy), 1.0));
    let n = gore_world_normal(normalize(input.normal), float3(xy * lerp(1.0, -3.0, edge), z),
        position_dx, position_dy, uv_dx, uv_dy);

    let tint = float3(0.60703, 0.22044, 0.22044);
    let edge_color = float3(0.23192, 0.0, 0.0);
    let rgb = albedo * tint * lerp(float3(1.0), edge_color, edge);
    let smoothness = metallic_smoothness.y * lerp(1.0, 0.446, edge);
    let perceptual_roughness = 1.0 - smoothness;
    let one_minus_reflectivity = 0.96 * (1.0 - metallic_smoothness.x);
    SkinGoreMaterial material;
    material.diffuse = rgb * one_minus_reflectivity * model_brightness();
    material.reflectance = lerp(float3(0.04), rgb, metallic_smoothness.x);
    material.perceptual_roughness = perceptual_roughness;
    material.roughness = max(perceptual_roughness * perceptual_roughness, 0.002);
    material.grazing = clamp(smoothness + 1.0 - one_minus_reflectivity, 0.0, 1.0);
    let lit = float4(gore_lighting(input, material, n), coverage);
    return fogged(lit, input.world_position, false);
}
