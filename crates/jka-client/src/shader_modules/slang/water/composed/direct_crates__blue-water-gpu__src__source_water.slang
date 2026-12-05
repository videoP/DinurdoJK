// WP04 source candidate, offline assembled before translation.
// Direct declaration candidate; host composition must be matched
#include "../translated/wp04_compat.slang"

























[[vk::binding(19, 1)]] Texture2DArray<float4> source_water_frames : register(t19, space1);




static const float SOURCE_WATER_CANAL_TILE_M = 3.2;
static const float SOURCE_WATER_COAST_TILE_M = 19.2;

bool source_water_coast() { return lake.appearance.y > 0.5; }



float2 source_water_amounts() {
    let authored = select(source_water_coast(), float2(0.5, 0.25), float2(2.1, 0.3));
    return authored * (lake.transmission.y / 0.026);
}



float3 source_water_coast_sample(float2 uv, float2 gx, float2 gy, bool loaded) {
    if (loaded) {
        let layer = wp_layers(source_water_frames) - 1u;
        return wp_sample_grad(source_water_frames, jka_lake_repeat, uv, layer, gx, gy).rgb;
    }
    return wp_sample_grad(lake_fallback_normal, jka_lake_repeat, uv, gx, gy).rgb;
}




float3 source_water_normal(float2 world, bool beneath, float2 ninja) {
    let oriented = lake.wind.w > 0.5;
    let dir = lake.wind.xy;
    let local = select(oriented, float2(dot(world, dir), dot(world, float2(-dir.y, dir.x))), world);
    let lx = ddx(local);
    let ly = ddy(local);
    let t = camera.time * lake.deformation.w;
    var n: float3 = (float3)0;
    let loaded = wp_dims(source_water_frames).x > 1u;
    if (loaded && !source_water_coast()) {
        
        
        let uv = local / SOURCE_WATER_CANAL_TILE_M + float2(0.70710678, 0.70710678) * (0.05 * t);
        let frames = max(wp_layers(source_water_frames), 2u) - 1u;
        let frame = uint(floor(t * 30.0)) % frames;
        n = wp_sample_grad(source_water_frames, jka_lake_repeat, uv, frame, lx / SOURCE_WATER_CANAL_TILE_M, ly / SOURCE_WATER_CANAL_TILE_M).rgb * 2.0 - 1.0;
    } else {
        
        
        let tc = local / SOURCE_WATER_COAST_TILE_M;
        let gx = lx / SOURCE_WATER_COAST_TILE_M;
        let gy = ly / SOURCE_WATER_COAST_TILE_M;
        let f45 = float2(tc.x + tc.y, tc.y - tc.x);
        let scroll = select(beneath, float2(0.70710678, 0.70710678) * 0.05, float2(0.90630779, 0.42261826) * 0.02);
        let n0 = source_water_coast_sample(tc + scroll * t, gx, gy, loaded);
        let n1 = source_water_coast_sample(f45 * 0.1 + float2(0.01, 0.01) * t,
            float2(gx.x + gx.y, gx.y - gx.x) * 0.1, float2(gy.x + gy.y, gy.y - gy.x) * 0.1, loaded);
        let n2 = source_water_coast_sample(float2(tc.y, tc.x) * 0.45 + float2(-0.025, 0.025) * t,
            gx.yx * 0.45, gy.yx * 0.45, loaded);
        n = 0.33 * (n0 + n1 + n2) * 2.0 - 1.0;
    }
    if (oriented) {
        n = float3(dir.x * n.x - dir.y * n.y, dir.y * n.x + dir.x * n.y, n.z);
    }
    
    let relief = jka_lake_surface(world).yz;
    let wake = lake_wake(world) + ninja;
    return float3(n.xy - relief + wake, n.z);
}



float source_water_fog(float below, float3 ray) {
    let path = below * length(ray) / max(abs(ray.y), 1e-3);
    return saturate(path / max(lake.transmission.w, 0.001));
}









float3 source_water_fog_mix(float t) {
    let c = lake.deep_color.rgb;
    let peak = max(max(c.r, c.g), max(c.b, 1e-4));
    let rate = float3(1.0) + 4.0 * (float3(1.0) - saturate(c / peak));
    return float3(1.0) - exp2(-4.321928 * max(t, 0.0) * rate);
}







float source_water_open_shelf(bool open) {
    return select(open && jka_boundary.shelf.w > 0.0, 1.0, 0.0);
}

float3 source_water_reflection(float3 world, float3 up, float2 offset, float3 fallback) {
    
    if (lake.reflection.y > 1.5 && lake.reflection.x >= 0.0) {
        let projected = mul(float4(world.x, 0.0, world.z, 1.0), camera.view_projection);
        if (projected.w <= 0.0) { return fallback; }
        let uv = clamp(projected.xy / projected.w * float2(0.5, -0.5) + float2(0.5) + offset,
            float2(0.001), float2(0.999));
        let reflected = wp_sample_level(jka_lake_planar, jka_lake_planar_sampler, uv, int(lake.reflection.x), 0.0);
        return reflected.rgb + fallback * (1.0 - clamp(reflected.a + 1.0, 0.0, 1.0));
    }
    return jka_lake_reflection(world, up, fallback);
}





float4 source_water_beneath(VertexOut wp_input, float3 n) {
    let size = int2(wp_dims(scene_depth));
    let pixel = clamp(int2(wp_input.clip.xy), int2(0), size - 1);
    
    let amount = select(source_water_coast(), 1.0, 0.5) * (lake.transmission.y / 0.026);
    let uv = wp_input.clip.xy / float2(size);
    let shifted = clamp(int2(clamp(uv + n.xy * amount, float2(0.0), float2(1.0))
        * float2(size)), int2(0), size - 1);
    
    
    
    
    var refract_pixel = pixel;
    let depth = wp_load(scene_depth, shifted, 0);
    if (depth <= 0.0) {
        refract_pixel = shifted;
    } else {
        let ndc = (float2(shifted) + 0.5) / float2(size)
            * float2(2.0, -2.0) + float2(-1.0, 1.0);
        let hit_h = mul(float4(ndc, depth, 1.0), camera.inverse_view_projection);
        if (hit_h.y / hit_h.w > wp_input.world.y) { refract_pixel = shifted; }
    }
    
    
    
    return float4(wp_load(scene_color, refract_pixel, 0).rgb, 1.0);
}

[shader("fragment")]
[[vk::location(0)]] float4 jka_source_water_fragment(VertexOut wp_input) : SV_Target0 {
    if (!jka_water_contains(wp_input.world.xz)) { discard; }
    let below = camera.position.y < wp_input.world.y;
    let source_beneath = lake.underwater.x > 1.5 && below;
    
    var ninja = jka_lake_ninja_wake(wp_input.world.xz);
    ninja.z = max(ninja.z, jka_lake_host_foam(wp_input.world.xz));
    
    let caustic_gx = ddx(wp_input.world.xz);
    let caustic_gy = ddy(wp_input.world.xz);
    let n = source_water_normal(wp_input.world.xz, source_beneath, ninja.xy);
    if (source_beneath) {
        return source_water_beneath(wp_input, n);
    }
    let up = normalize(float3(n.x, n.z, n.y));
    let view = normalize(camera.position - wp_input.world);
    
    if (lake.underwater.x > 0.5 && below) {
        return lake_underwater(wp_input, up, view);
    }
    let size = int2(wp_dims(scene_depth));
    let pixel = clamp(int2(wp_input.clip.xy), int2(0), size - 1);
    let behind = behind_at(pixel, wp_input.world, wp_input.depth.x);
    
    
    let shelf = source_water_open_shelf(behind.open);
    let shelf_path = jka_boundary.shelf.w / max(abs(normalize(wp_input.world - camera.position).y), 1e-3)
        / max(lake.transmission.w, 0.001);
    let fog_unwarped = lerp(select(behind.open, 1.0, saturate(max(behind.in_front, 0.0) / max(lake.transmission.w, 0.001))), saturate(shelf_path), shelf);
    
    let amounts = source_water_amounts() * fog_unwarped;
    let scale = amounts.x;
    let uv = wp_input.clip.xy / float2(size);
    
    let refract_uv = clamp(uv + n.xy * scale, float2(0.0), float2(1.0));
    let shifted = clamp(int2(refract_uv * float2(size)), int2(0), size - 1);
    var refract_pixel = pixel;
    var fog = fog_unwarped;
    var fog_color_mix = select(behind.open, float3(1.0), source_water_fog_mix(max(behind.in_front, 0.0) / max(lake.transmission.w, 0.001)));
    let depth = wp_load(scene_depth, shifted, 0);
    if (depth <= 0.0) {
        refract_pixel = shifted;
        fog = 1.0;
        fog_color_mix = float3(1.0);
    } else {
        let ndc = (float2(shifted) + 0.5) / float2(size)
            * float2(2.0, -2.0) + float2(-1.0, 1.0);
        let hit_h = mul(float4(ndc, depth, 1.0), camera.inverse_view_projection);
        let hit = hit_h.xyz / hit_h.w;
        let across = hit.xz - camera.position.xz;
        let below = wp_input.world.y - (hit.y + camera.curvature * dot(across, across));
        if (below > 0.0) {
            refract_pixel = shifted;
            fog = source_water_fog(below, hit - camera.position);
            fog_color_mix = source_water_fog_mix(
                below * length(hit - camera.position) / max(abs(hit.y - camera.position.y), 1e-3)
                    / max(lake.transmission.w, 0.001));
        }
    }
    if (shelf > 0.0) {
        fog = saturate(shelf_path);
        fog_color_mix = source_water_fog_mix(shelf_path);
    }
    var refraction = lerp(wp_load(scene_color, refract_pixel, 0).rgb, jka_boundary.shelf.rgb, shelf);
    
    
    if (lake.appearance.z > 0.5 && !behind.open) {
        let bed_depth = wp_load(scene_depth, refract_pixel, 0);
        if (bed_depth > 0.0) {
            let bed_ndc = (float2(refract_pixel) + 0.5) / float2(size)
                * float2(2.0, -2.0) + float2(-1.0, 1.0);
            let bed_h = mul(float4(bed_ndc, bed_depth, 1.0), camera.inverse_view_projection);
            let bed = bed_h.xyz / bed_h.w;
            if (bed.y < wp_input.world.y) {
                refraction *= jka_lake_ninja_caustics(bed, wp_input.world, caustic_gx, caustic_gy);
            }
        }
    }
    refraction = lerp(refraction, lake.deep_color.rgb, fog_color_mix);

    let sky_dir = reflect(-view, up);
    let sky = env_radiance(sky_atlas, sky_sampler, sky_env,
        normalize(float3(sky_dir.x, max(sky_dir.y, 0.0), sky_dir.z)),
        clamp(lake.appearance.x, 0.08, 1.0)) * jka_water_sky_admission(wp_input.world.xz);
    
    
    let start = lake.underwater.w;
    let distance = length(camera.position - wp_input.world);
    let cheap = select(start > 0.0, saturate((distance - start) / max(start * 0.5, 1e-3)), 0.0);
    var reflection = sky;
    if (cheap < 1.0) {
        reflection = source_water_reflection(wp_input.world, up,
            float2(n.x, -n.y) * amounts.y, sky);
    }

    
    
    let n_dot_v = saturate(dot(view, float3(n.x, n.z, n.y)));
    let grazing = pow(1.0 - n_dot_v, 5.0);
    let fresnel = grazing * saturate((fog - 0.05) * 20.0);
    var water = lerp(refraction, reflection, fresnel);
    if (cheap > 0.0) {
        
        
        
        
        let alpha = saturate(grazing + cheap) * saturate((fog_unwarped - 0.05) * 20.0);
        water = lerp(water, lerp(refraction, sky, alpha), cheap);
    }
    
    
    
    
    if (ninja.z > 0.0) {
        let sun_direction = sky_env.light_direction;
        let sun_intensity = sky_env.light_intensity;
        let sun_radiance = sky_env.light_color * sun_intensity;
        let shadow = water_sun_shadow(wp_input.world, min(uint(lake.wind.w), SHADOW_QUALITY))
            * cloud_shadow(cloud_map, cloud_sampler, cloud_params, wp_input.world);
        let lit = lerp(1.0, shadow, clamp(sun_intensity / 2.0, 0.0, 1.0));
        let admission = jka_water_sky_admission(wp_input.world.xz);
        let daylight = env_irradiance(sky_atlas, sky_sampler, sky_env, float3(0.0, 1.0, 0.0)) * admission;
        let foam_light = (daylight + sun_radiance * max(dot(up, sun_direction), 0.0) * lit) * (1.0 / PI);
        water = lerp(water, foam_light, saturate(ninja.z));
    }
    if (lake.offset.z > 0.5) { water = aerial_apply(water, wp_input.world); }
    return float4(water, 1.0);
}


