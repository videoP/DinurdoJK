// Shared model family: model lighting.
// Additive diffuse GI, E/pi, with per-face validity in alpha.
float3 model_indirect_probe_light(float3 world_position, float3 normal_in) {
    if (entity_indirect_info.volume_enabled_pad.x < 0.5 || entity_lighting.values.x != 2u || entity_lighting.values.w != 0u) return float3(0.0);
    let probe = mul(entity_indirect_info.light_from_world,float4(world_position,1.0)).xyz;
    if (any(abs(probe)>float3(0.5))) return float3(0.0);
    uint width,height,depth;
    entity_indirect_probes.GetDimensions(width,height,depth);
    let atlas=float3(width,height,depth);
    let lanes=entity_indirect_info.volume_enabled_pad.y > 0.5 ? 2.0 : 1.0;
    let cells=atlas/float3(lanes,2.0,3.0);
    let uvw=clamp((probe+0.5)*cells,float3(0.5),cells-0.5)/atlas;
    let n=normalize(normal_in);
    let neg=select(n<float3(0.0),float3(0.5),float3(0.0));
    let x=entity_indirect_probes.SampleLevel(entity_irradiance_sampler,uvw+float3(0.0,neg.x,0.0),0.0);
    let y=entity_indirect_probes.SampleLevel(entity_irradiance_sampler,uvw+float3(0.0,neg.y,1.0/3.0),0.0);
    let z=entity_indirect_probes.SampleLevel(entity_irradiance_sampler,uvw+float3(0.0,neg.z,2.0/3.0),0.0);
    let w=n*n;
    let first=x.rgb/max(x.a,0.05)*w.x+y.rgb/max(y.a,0.05)*w.y+z.rgb/max(z.a,0.05)*w.z;
    if (lanes < 1.5) return max(first,float3(0.0)) * twModelAmbient(world_position, normal_in);
    let dx=entity_indirect_probes.SampleLevel(entity_irradiance_sampler,uvw+float3(0.5,neg.x,0.0),0.0);
    let dy=entity_indirect_probes.SampleLevel(entity_irradiance_sampler,uvw+float3(0.5,neg.y,1.0/3.0),0.0);
    let dz=entity_indirect_probes.SampleLevel(entity_irradiance_sampler,uvw+float3(0.5,neg.z,2.0/3.0),0.0);
    return max(first+dx.rgb/max(dx.a,0.05)*w.x+dy.rgb/max(dy.a,0.05)*w.y+dz.rgb/max(dz.a,0.05)*w.z,float3(0.0)) * twModelAmbient(world_position, normal_in);
}


uint3 djk_dims_entity_irradiance_volume() { uint w, h, depth; entity_irradiance_volume.GetDimensions(w, h, depth); return uint3(w, h, depth); }
uint djk_layers_model_celestial_depth() { uint w, h, depth, mipCount; model_celestial_depth.GetDimensions(0, w, h, depth, mipCount); return depth; }

float model_brightness() {
    
    return asfloat(entity_lighting.values.y);
}

// The world pass's cloud shade (bsp forward_cloud_shadows.slang): light only.
float model_cloud_gain(float3 world_position, float3 normal) {
#if DJK_MODEL_GLASS
    return 1.0;
#else
    if (model_cloud.transform.z < 0.5) { return 1.0; }
    let p = world_position * model_cloud.transform.x + float3(0.0, model_cloud.transform.y, 0.0);
    let sun = model_cloud.sun_direction;
    let facing = smoothstep(0.0, 0.3, dot(normalize(normal), sun));
    if (facing <= 0.0) { return 1.0; }
    let ground = p.xz - sun.xz * (p.y / max(sun.y, 0.02));
    let edge = max(abs(ground.x - model_cloud.camera.x), abs(ground.y - model_cloud.camera.y)) / 20000.0;
    let uv = (ground - model_cloud.wind_offset) / 40000.0;
    let size = model_cloud.size;
    let coord = uv * size - 0.5;
    let base = floor(coord);
    let f = coord - base;
    let f2 = f * f;
    let f3 = f2 * f;
    let one = 1.0 - f;
    let w0 = one * one * one / 6.0;
    let w1 = (f3 * 3.0 - f2 * 6.0 + 4.0) / 6.0;
    let w2 = (f3 * -3.0 + f2 * 3.0 + f * 3.0 + 1.0) / 6.0;
    let w3 = f3 / 6.0;
    let g0 = w0 + w1;
    let g1 = w2 + w3;
    let p0 = (base - 0.5 + w1 / g0) / size;
    let p1 = (base + 1.5 + w3 / g1) / size;
    let a = model_cloud_map.SampleLevel(model_cloud_sampler, float2(p1.x, p1.y), 0.0).r;
    let b = model_cloud_map.SampleLevel(model_cloud_sampler, float2(p0.x, p1.y), 0.0).r;
    let c = model_cloud_map.SampleLevel(model_cloud_sampler, float2(p1.x, p0.y), 0.0).r;
    let d = model_cloud_map.SampleLevel(model_cloud_sampler, float2(p0.x, p0.y), 0.0).r;
    let value = lerp(lerp(a, b, g0.x), lerp(c, d, g0.x), g0.y);
    let t = clamp((edge - 1.0) / (1.0 - 0.15 - 1.0), 0.0, 1.0);
    let fade = t * t * (3.0 - 2.0 * t);
    var shade = lerp(1.0, value, model_cloud.strength * fade * model_cloud.enabled);
    if (model_cloud.clearing.w > 0.0) {
        let clear = 1.0 - smoothstep(model_cloud.clearing.z, model_cloud.clearing.w, distance(p.xz, model_cloud.clearing.xy));
        shade = lerp(shade, 1.0, clear);
    }
    return lerp(1.0, shade, facing * 0.7);
#endif
}

float2 model_water_stretch(float2 g, float min_length) {
    return g * max(min_length / max(length(g), 1e-9), 1.0);
}

// The world's water_caustic_light (bsp water_caustics.slang) for models.
float3 model_water_caustic_light(float3 world_position, float3 normal) {
#if DJK_MODEL_GLASS
    return float3(0.0);
#else
    let dpdx = ddx(world_position);
    let dpdy = ddy(world_position);
    if (model_water.sun.w < 0.5) { return float3(0.0); }
    let sun = model_water.sun.xyz;
    let size = model_water.shape.xy;
    let cell = (world_position.xz - model_water.field.xy) / model_water.field.z;
    if (any(cell < float2(0.0)) || any(cell >= size)) { return float3(0.0); }
    let level = model_water_field.Load(int3(int2(cell), 0)).y;
    let above = world_position.y - level;
    let travel = above / sun.y;
    let reach = model_water.shape.z;
    if (above <= 2.0 || above >= reach) { return float3(0.0); }
    let facing = dot(normalize(normal), float3(sun.x, -sun.y, sun.z));
    if (facing <= 0.0) { return float3(0.0); }
    let slant = sun.xz / sun.y;
    let water = world_position.xz + slant * above;
    let water_cell = (water - model_water.field.xy) / model_water.field.z;
    if (any(water_cell < float2(0.0)) || any(water_cell >= size)) { return float3(0.0); }
    if (abs(model_water_field.Load(int3(int2(water_cell), 0)).x - level) > 4.0) { return float3(0.0); }
    let metres = 1.0 / model_water.field.w;
    let entry = water * metres;
    let travel_m = travel * metres;
    let depth = travel_m * 8.0;
    let gdx = (dpdx.xz + slant * dpdx.y) * metres;
    let gdy = (dpdy.xz + slant * dpdy.y) * metres;
    let fine_level = log2(max(0.0093 * travel_m * (512.0 / 7.1), 1.0));
    let fine_min = exp2(fine_level) / 512.0;
    let t = model_water_fine.SampleGrad(model_water_sampler, entry / 7.1,
        model_water_stretch(gdx / 7.1, fine_min), model_water_stretch(gdy / 7.1, fine_min));
    let g = lerp(t.x, t.y, saturate((depth - 1.2) / 2.8));
    let broad_min = exp2(1.5) / 256.0;
    let b = model_water_broad.SampleGrad(model_water_sampler, entry / 33.3,
        model_water_stretch(gdx / 33.3, broad_min), model_water_stretch(gdy / 33.3, broad_min));
    let br = lerp(b.x, b.y, saturate(depth / 9.0));
    var c = g * lerp(1.0, br, 0.6) * 1.125;
    c = lerp(1.0, c, smoothstep(0.03, 0.5, depth));
    let fade = 1.0 - smoothstep(reach * 0.55, reach, above);
    return model_water.radiance.rgb * (c * facing * fade);
#endif
}

float4 lit_color(float3 normal, float3 world_position, float4 tex_in) {

    let brightness = model_brightness() * model_cloud_gain(world_position, normal);
    let reflected = tex_in.rgb * model_brightness() * model_water_caustic_light(world_position, normal);
    if (entity_lighting.values.x == 2u) {
        let probe = model_irradiance_sample(world_position, normal);
        let sky_gain = sky_world_model_gain_with_share(normal, world_position, probe.a);
        return float4(tex_in.rgb * brightness * (sky_gain
            * probe.rgb * (entity_lighting.sky_world[6].w > 0.0 ? float3(1.0) : twModelAmbient(world_position, normal))
            + model_indirect_probe_light(world_position, normal)) + reflected, tex_in.a);
    }
    let sky_gain = sky_world_model_gain(normal, world_position);
    return float4(tex_in.rgb * brightness * sky_gain + reflected, tex_in.a);
}

float4 studio_light_sample(uint index, float3 position) {
    let pr = entity_lighting.studio_lights[index * 4u];
    let di = entity_lighting.studio_lights[index * 4u + 2u];
    let shape = entity_lighting.studio_lights[index * 4u + 3u];
    let delta = pr.xyz - position;
    let distance = max(length(delta), 0.0001);
    let direction = delta / distance;
    let attenuation = pow(max(1.0 - distance / max(pr.w, 1.0), 0.0), 2.0);
    var cone = 1.0;
    if (shape.y > 0.5) {
        let cosine = dot(-direction, di.xyz);
        let t = clamp((cosine - shape.x) / max(di.w - shape.x, 0.00001), 0.0, 1.0);
        cone = t * t * (3.0 - 2.0 * t);
    }
    return float4(direction, attenuation * cone);
}

float4 studio_light_color(float4 base, float4 albedo, float3 normal, float3 position) {
    let count = min(entity_lighting.values.z, 32u);

    if (entity_lighting.values.w == 0u && count == 0u) { return base; }
    let n = normalize(normal);
    var radiance = float3(0.0);
    if (entity_lighting.values.w != 0u) {
        let sunlight = max(dot(n, normalize(entity_lighting.studio_sun_direction.xyz)), 0.0);
        radiance += entity_lighting.studio_ambient.rgb * entity_lighting.studio_ambient.a * twModelAmbient(position, n);
        radiance += entity_lighting.studio_sun.rgb * entity_lighting.studio_sun.a * sunlight * twModelDirect(position, n);
    }
    for (var i = 0u; i < count; i += 1u) {
        let ci = entity_lighting.studio_lights[i * 4u + 1u];
        let light = studio_light_sample(i, position);
        radiance += ci.rgb * ci.a * light.w * max(dot(n, light.xyz), 0.0);
    }
    if (entity_lighting.values.w != 0u) {

        return float4(albedo.rgb * radiance, base.a);
    }
    return float4(base.rgb + albedo.rgb * radiance, base.a);
}

float model_sky_authored_sun_share(float3 world_position, float3 n) {
    if (entity_lighting.values.x != 2u || entity_irradiance_info.volume_enabled_pad.x < 0.5) {
        return 0.0;
    }
    let probe = (mul(entity_irradiance_info.light_from_world, float4(world_position, 1.0))).xyz;
    let falloff = max(entity_irradiance_info.falloff_intensity.xyz, float3(0.0001));
    let weights = clamp((float3(1.0) - 2.0 * abs(probe)) / (2.0 * falloff),
        float3(0.0), float3(1.0));
    if (min(min(weights.x, weights.y), weights.z) <= 0.0) { return 0.0; }
    let resolution = float3(djk_dims_entity_irradiance_volume());
    let cells = resolution / float3(1.0, 2.0, 3.0);
    let stp = clamp((probe + float3(0.5)) * cells, float3(0.5), cells - float3(0.5));
    let uvw = stp / resolution;
    let neg = select(n < float3(0.0), float3(0.5), float3(0.0));
    let x = entity_irradiance_volume.SampleLevel(entity_irradiance_sampler, uvw + float3(0.0, neg.x, 0.0), 0.0).a;
    let y = entity_irradiance_volume.SampleLevel(entity_irradiance_sampler, uvw + float3(0.0, neg.y, 1.0 / 3.0), 0.0).a;
    let z = entity_irradiance_volume.SampleLevel(entity_irradiance_sampler, uvw + float3(0.0, neg.z, 2.0 / 3.0), 0.0).a;
    let w = n*n;
    return clamp((x*w.x+y*w.y+z*w.z)*2.0,0.0,1.0);
}

#include "weather_light.slang"

float3 sky_world_model_gain_with_share(float3 normal, float3 world_position, float authored_share) {
    let direct = entity_lighting.sky_world[6];
    if (direct.w <= 0.0) { return float3(1.0); }
    let n = normal * rsqrt(max(dot(normal, normal), 1e-12));
    let w = n * n;
    let ambient = select(bool3(n.x >= 0.0), entity_lighting.sky_world[0].rgb, entity_lighting.sky_world[1].rgb) * w.x
        + select(bool3(n.y >= 0.0), entity_lighting.sky_world[2].rgb, entity_lighting.sky_world[3].rgb) * w.y
        + select(bool3(n.z >= 0.0), entity_lighting.sky_world[4].rgb, entity_lighting.sky_world[5].rgb) * w.z;
    let incidence = max(dot(n, entity_lighting.sky_world[7].xyz), 0.0);
    var visibility = 1.0;
    if (incidence > 0.0 && any(direct.rgb > float3(0.0))) {
        visibility = model_celestial_visibility(twModelShadow(world_position, n), n);
    }
    let ambient_gain = ambient * twModelAmbient(world_position,n);
    let direct_gain = direct.rgb * incidence * visibility * twModelDirect(world_position,n);
    var full_gain = clamp(ambient_gain + direct_gain, float3(0.0), float3(4.0));
#if !DJK_MODEL_GLASS
    // Weather light (weather_light.slang): the gain takes the sky hue. Its sun is the relit one,
    // which the host has dimmed. Classic light already has the hue (apply_weather_light),
    // so its gain stays neutral.
    let weather_light = entity_lighting.weather_light;
    if (weather_light.w > 0.5) {
        var hue = float3(1.0);
        var weather_light_share = 1.0;
        if (entity_lighting.values.x == 2u) {
            hue = weather_light.rgb;
            let sky_share = authored_share < 0.0 ? model_sky_authored_sun_share(world_position, n) : authored_share;
            weather_light_share = lerp(1.0, clamp(sky_share, 0.0, 1.0), clamp(weather_light.w - 1.0, 0.0, 1.0));
        }
        full_gain = clamp(weather_light_tint(ambient_gain + direct_gain, hue, weather_light_share, 0.0), float3(0.0), float3(4.0));
    }
#endif
    var share = 1.0;
    if (entity_lighting.sky_world[7].w > 0.5) {
        share = authored_share;
        if (authored_share < 0.0) { share = model_sky_authored_sun_share(world_position, n); }
    }
    return lerp(float3(1.0), full_gain, direct.w * share);
}

float3 sky_world_model_gain(float3 normal, float3 world_position) {
    return sky_world_model_gain_with_share(normal, world_position, -1.0);
}

float model_celestial_cascade(float3 world, float3 normal, int index) {
    
    let offset = normal * (model_celestial.bevy_params.y * model_celestial.cascade_texel_sizes[uint(index)])
        - normalize(model_celestial.light_direction_enabled.xyz) * model_celestial.bevy_params.x;
    let clip = mul(model_celestial.view_proj[uint(index)], float4(world + offset, 1.0));
    if (clip.w <= 0.0) { return 1.0; }
    let ndc = clip.xyz / clip.w;
    if (any(abs(ndc.xy) > float2(1.0)) || ndc.z <= 0.0 || ndc.z >= 1.0) { return 1.0; }
    let uv = ndc.xy * float2(0.5, -0.5) + float2(0.5);
    var visibility = model_celestial_depth.SampleCmpLevelZero(model_celestial_sampler, float3(uv, index), ndc.z);
    if (model_celestial.params.w > 1.5 && djk_layers_model_celestial_depth() >= 9u) {
        visibility = min(visibility, model_celestial_depth.SampleCmpLevelZero(model_celestial_sampler, float3(uv, index + 5), ndc.z));
    }
    return visibility;
}

float model_celestial_visibility(float3 world, float3 normal) {
    
    if (model_celestial.light_direction_enabled.w < 0.5 || djk_layers_model_celestial_depth() < 4u) { return 1.0; }
    let depth = max(dot(world - camera.camera_pos_time.xyz, normalize(model_celestial.camera_forward.xyz)), 0.0);
    var index = 0;
    if (depth > model_celestial.split_depths.x) { index = 1; }
    if (depth > model_celestial.split_depths.y) { index = 2; }
    if (depth > model_celestial.split_depths.z) { index = 3; }
    if (depth > model_celestial.split_depths[uint(index)]) { return 1.0; }
    var visibility = model_celestial_cascade(world, normal, index);
    if (index < 3) {
        let far = model_celestial.split_depths[uint(index)];
        let start = (1.0 - model_celestial.bevy_params.z) * far;
        if (depth >= start) {
            visibility = lerp(visibility, model_celestial_cascade(world, normal, index + 1),
                clamp((depth - start) / max(far - start, 1e-5), 0.0, 1.0));
        }
    }
    return lerp(1.0, visibility, clamp(model_celestial.params.z, 0.0, 1.0));
}

float4 model_irradiance_sample(float3 world_position, float3 normal_in) {

    if (entity_irradiance_info.volume_enabled_pad.x < 0.5) {
        return float4(float3(1.0), 0.0);
    }
    let probe_space_pos =
        (mul(entity_irradiance_info.light_from_world, float4(world_position, 1.0))).xyz;
    let falloff = max(entity_irradiance_info.falloff_intensity.xyz, float3(0.0001));
    let axis_weights = clamp(
        (float3(1.0) - 2.0 * abs(probe_space_pos)) / (2.0 * falloff),
        float3(0.0), float3(1.0));
    let weight = min(min(axis_weights.x, axis_weights.y), axis_weights.z);
    if (weight == 0.0) { return float4(float3(1.0), 0.0); }

    let atlas_resolution = float3(djk_dims_entity_irradiance_volume());
    let resolution = atlas_resolution / float3(1.0, 2.0, 3.0);

    let stp = clamp((probe_space_pos + float3(0.5)) * resolution,
                    float3(0.5), resolution - float3(0.5));
    let uvw = stp / atlas_resolution;
    let n = normalize(normal_in);
    let neg_offset = select(n < float3(0.0), float3(0.5), float3(0.0));
    let face_x = entity_irradiance_volume.SampleLevel(entity_irradiance_sampler, uvw + float3(0.0, neg_offset.x, 0.0), 0.0);
    let face_y = entity_irradiance_volume.SampleLevel(entity_irradiance_sampler, uvw + float3(0.0, neg_offset.y, 1.0 / 3.0), 0.0);
    let face_z = entity_irradiance_volume.SampleLevel(entity_irradiance_sampler, uvw + float3(0.0, neg_offset.z, 2.0 / 3.0), 0.0);

    let remove = clamp(entity_lighting.sky_world[6].w, 0.0, 1.0);
    let rgb_x = face_x.rgb * (1.0 - face_x.a * remove);
    let rgb_y = face_y.rgb * (1.0 - face_y.a * remove);
    let rgb_z = face_z.rgb * (1.0 - face_z.a * remove);
    let nn = n * n;

    let rgb = max((rgb_x * nn.x + rgb_y * nn.y + rgb_z * nn.z)
               * entity_irradiance_info.falloff_intensity.w, float3(0.0));
    let share = clamp((face_x.a*nn.x + face_y.a*nn.y + face_z.a*nn.z)*2.0, 0.0, 1.0);
    return float4(rgb, share);
}

float3 model_irradiance_volume_light(float3 world_position, float3 normal_in) {
    return model_irradiance_sample(world_position, normal_in).rgb;
}
