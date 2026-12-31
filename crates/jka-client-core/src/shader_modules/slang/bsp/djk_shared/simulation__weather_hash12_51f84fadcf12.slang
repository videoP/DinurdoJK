

float weather_hash12(float2 p) {
let p3 = frac(float3(p.x, p.y, p.x) * 0.1031);
    let q = p3 + float3(dot(p3, p3.yzx + float3(33.33)));
    return frac((q.x + q.y) * q.z);
}


float2 weather_hash22(float2 p) {
return float2(
        weather_hash12(p + float2(17.17, 3.11)),
        weather_hash12(p + float2(5.73, 41.91))
    );
}


float weather_value_noise(float2 p) {
let cell = floor(p);
    let f = frac(p);
    let u = f * f * f * (f * (f * 6.0 - float2(15.0)) + float2(10.0));
    let n00 = weather_hash12(cell);
    let n10 = weather_hash12(cell + float2(1.0, 0.0));
    let n01 = weather_hash12(cell + float2(0.0, 1.0));
    let n11 = weather_hash12(cell + float2(1.0, 1.0));
    return lerp(lerp(n00, n10, u.x), lerp(n01, n11, u.x), u.y);
}


float weather_relief(float2 world_xz) {
let rotation = float2x2(0.8, 0.6, -0.6, 0.8);
    var p = world_xz / 210.0;
    let n0 = weather_value_noise(p);
    p = mul(p, rotation) * 2.37 + float2(17.3, 5.1);
    let n1 = weather_value_noise(p);
    p = mul(p, rotation) * 2.41 + float2(3.7, 11.9);
    let n2 = weather_value_noise(p);
    return 0.62 * n0 + 0.26 * n1 + 0.12 * n2;
}


float weather_puddle_cluster(float2 world_xz) {
return weather_value_noise(world_xz / 900.0 + float2(31.7, 7.3));
}


WeatherField weather_default_field() {
WeatherField field = (WeatherField)0;
    field.exposure = 1.0;
    field.flat_area = 0.0;
    field.basin = 0.0;
    return field;
}


float weather_exposure_from_cover(float cover_y, float surface_y) {
if ((cover_y <= WEATHER_NO_COVER)) {
        return 1.0;
    }
    return 1.0 - smoothstep(6.0, 24.0, cover_y - surface_y);
}


float4 weather_field_load(Texture2D<float4> field, int2 texel) {
let dims = textureDimensions(field);
    let last = int2(int(dims.x) - 1, int(dims.y) - 1);
    return textureLoad(field, clamp(texel, int2(0), last), 0);
}


float weather_slope_slack(float normal_y, float texel_units) {
let ny = clamp(normal_y, 0.0, 1.0);
    if ((ny < 0.25)) {
        return 0.0;
    }
    let tangent = sqrt(max(1.0 - ny * ny, 0.0)) / ny;
    return min(tangent * texel_units * 1.5, 40.0);
}


#include "weather_cover.slang"

WeatherPuddle weather_puddle_from_noise(WeatherField field, float2 noise, float accumulation, float scatter_amount) {
WeatherPuddle puddle = (WeatherPuddle)0;
    puddle.coverage = 0.0;
    puddle.depth = 0.0;
    puddle.damp = 0.0;

    var level = 0.0;
    if ((field.basin > 0.001)) {
        level = field.basin * (0.14 + 1.6 * accumulation);
    }
    if ((field.flat_area > 0.02 && scatter_amount > 0.01)) {
        let eligibility = smoothstep(0.05, 0.6, field.flat_area);
        let amount = sqrt(smoothstep(0.0, 1.0, scatter_amount));
        let cluster = noise.y;
        let scatter_level = amount * (0.235 + 0.15 * accumulation + (cluster - 0.5) * 0.14);
        level = max(level, scatter_level * eligibility);
    }
    if ((level <= 0.001)) {
        return puddle;
    }

    let submerged = level - noise.x;
    
    
    
    
    
    
    
    
    
    
    
    puddle.coverage = smoothstep(0.0, 0.055, submerged);
    puddle.depth = clamp(submerged / 0.10, 0.0, 1.0);
    
    
    puddle.damp = smoothstep(-0.18, 0.0, submerged);
    return puddle;
}

WeatherPuddle weather_puddle_shape(WeatherField field, float2 world_xz, float accumulation, float scatter_amount) {
    return weather_puddle_from_noise(field, float2(weather_relief(world_xz), weather_puddle_cluster(world_xz)),
        accumulation, scatter_amount);
}


float2 weather_ripple_ring(float2 world_xz, float time_seconds, float2 uv_offset, float phase_offset, float cell_size) {
let uv = world_xz / cell_size + uv_offset;
    let cell = floor(uv);
    let local = frac(uv);
    let random = weather_hash22(cell + uv_offset * 19.0);
    
    
    let centre = float2(0.30) + random * 0.40;
    let delta = local - centre;
    let dist = max(length(delta), 0.001);
    
    
    
    let age = frac(time_seconds * (0.52 * 96.0 / cell_size) + phase_offset
        + weather_hash12(cell + uv_offset * 31.0));
    let radius = lerp(0.03, 0.27, age);
    let behind = radius - dist;
    let packet = smoothstep(-0.03, 0.02, behind) * (1.0 - smoothstep(0.10, 0.30, behind));
    let birth = smoothstep(0.0, 0.06, age);
    let fade = 1.0 - smoothstep(0.55, 1.0, age);
    return (delta / dist) * (cos(behind * 46.0) * packet * birth * fade);
}


float2 weather_capillary_gradient(float2 world_xz, float time_seconds, float2 wind, float rain_strength) {
let shimmer = float2(
        sin(world_xz.x * 0.092 + world_xz.y * 0.037 + time_seconds * 2.7)
            + 0.55 * sin(world_xz.y * 0.121 - time_seconds * 3.2),
        cos(world_xz.y * 0.086 - world_xz.x * 0.031 - time_seconds * 2.9)
            + 0.50 * cos(world_xz.x * 0.115 + time_seconds * 3.5)
    ) * (0.07 * rain_strength);

    let speed = length(wind);
    let drive = clamp(speed / 500.0, 0.0, 1.0);
    if ((drive <= 0.001)) {
        return shimmer;
    }
    let direction = wind / speed;
    let along = dot(world_xz, direction);
    let across = dot(world_xz, float2(-direction.y, direction.x));
    let phase = along * 0.16 - time_seconds * (2.0 + 5.0 * drive)
        + sin(across * 0.05 + time_seconds * 0.3) * 1.5;
    let chop = 0.6 * cos(phase)
        + 0.4 * cos(along * 0.23 - time_seconds * (3.2 + 7.0 * drive) + across * 0.11);
    return shimmer + direction * (chop * (0.03 + 0.20 * drive));
}


float2 weather_water_gradient(float2 world_xz, float time_seconds, float rain_strength, float2 wind, float detail) {
let weights = clamp(
        (float4(rain_strength) - float4(0.0, 0.25, 0.50, 0.75)) * 4.0,
        float4(0.0),
        float4(1.0)
    );
    var rings = float2(0.0);
    if ((weights.x > 0.0)) {
        rings += weather_ripple_ring(world_xz, time_seconds, float2( 0.25,  0.00), 0.00, 30.0) * weights.x;
    }
    if ((weights.y > 0.0)) {
        rings += weather_ripple_ring(world_xz, time_seconds, float2(-0.55,  0.30), 0.31, 26.0) * weights.y;
    }
    if ((weights.z > 0.0)) {
        rings += weather_ripple_ring(world_xz, time_seconds, float2( 0.60,  0.85), 0.57, 34.0) * weights.z;
    }
    if ((weights.w > 0.0)) {
        rings += weather_ripple_ring(world_xz, time_seconds, float2( 0.50, -0.75), 0.79, 22.0) * weights.w;
    }
    
    
    let fine = clamp((rain_strength - 0.06) * 2.4, 0.0, 1.0) * clamp(detail, 0.0, 1.0);
    if ((fine > 0.001)) {
        rings += weather_ripple_ring(world_xz, time_seconds, float2( 0.13,  0.41), 0.17, 16.0) * (fine * 0.55);
        rings += weather_ripple_ring(world_xz, time_seconds, float2(-0.37, -0.22), 0.63, 13.0) * (fine * 0.45);
    }
    return rings + weather_capillary_gradient(world_xz, time_seconds, wind, rain_strength);
}


float3 weather_water_normal(float2 gradient, float gain) {
return normalize(float3(-gradient.x * gain, 1.0, -gradient.y * gain));
}


float weather_wake_kind_scale(float kind) {
if ((kind > 1.5)) {
        return 1.7;
    }
    if ((kind > 0.5)) {
        return 0.55;
    }
    return 1.0;
}


float water_fresnel(float cos_theta, float roughness) {
let curve = pow(1.0 - clamp(cos_theta, 0.0, 1.0), 5.0 * exp(-2.69 * roughness))
        / (1.0 + 22.7 * pow(roughness, 1.5));
    return lerp(curve, 1.0, 0.02);
}


float water_ggx_distribution(float n_dot_h, float alpha) {
let a2 = alpha * alpha;
    let d = n_dot_h * n_dot_h * (a2 - 1.0) + 1.0;
    return a2 / max(WEATHER_PI * d * d, 1.0e-6);
}


float water_smith_visibility(float n_dot_l, float n_dot_v, float alpha) {
let a2 = alpha * alpha;
    let gv = n_dot_l * sqrt(n_dot_v * n_dot_v * (1.0 - a2) + a2);
    let gl = n_dot_v * sqrt(n_dot_l * n_dot_l * (1.0 - a2) + a2);
    return 0.5 / max(gv + gl, 1.0e-5);
}


float water_specular(float3 normal, float3 view_direction, float3 light_direction, float roughness) {
let n_dot_l = max(dot(normal, light_direction), 0.0);
    if ((n_dot_l <= 0.0)) {
        return 0.0;
    }
    let n_dot_v = max(dot(normal, view_direction), 1.0e-3);
    let half_vector = normalize(light_direction + view_direction);
    let alpha = max(roughness * roughness, 0.002);
    
    
    let grazing = 1.0 - max(dot(half_vector, view_direction), 0.0);
    let grazing2 = grazing * grazing;
    let fresnel = 0.02 + 0.98 * grazing2 * grazing2 * grazing;
    return water_ggx_distribution(max(dot(normal, half_vector), 0.0), alpha)
        * water_smith_visibility(n_dot_l, n_dot_v, alpha)
        * fresnel * n_dot_l;
}


float2 weather_wake_gradient(float3 world) {
let count = min(uint(weather_surface.wake_info.x), 24u);
    var gradient = float2(0.0);
    if ((count == 0u)) {
        return gradient;
    }
    let lifetime = max(weather_surface.wake_info.y, 0.01);
    let full_radius = weather_surface.wake_info.z * lifetime * 0.5;
    let now = weather_surface.wake_info.w;
    for (var i = 0u; i < count; i = i + 1u) {
        let position = weather_surface.wake_a[i];
        let shape = weather_surface.wake_b[i];
        let age = now - position.w;
        if ((age < 0.0 || age > lifetime || abs(world.y - position.y) > 24.0)) {
            continue;
        }
        let scale = weather_wake_kind_scale(shape.w);
        let progress = age / lifetime;
        let ease = 1.0 - (1.0 - progress) * (1.0 - progress);
        let radius = full_radius * scale * ease;
        let offset = world.xz - position.xz;
        let squared = dot(offset, offset);
        let reach = radius + 6.0;
        if ((squared > reach * reach)) {
            continue;
        }
        let dist = max(sqrt(squared), 0.001);
        let behind = radius - dist;
        let wavelength = 16.0 * sqrt(scale);
        let packet = smoothstep(-3.0, 2.0, behind)
            * (1.0 - smoothstep(wavelength * 1.2, wavelength * 3.2, behind));
        let fade = 1.0 - progress;
        let envelope = shape.x * fade * fade * smoothstep(0.0, 0.05, progress);
        gradient += (offset / dist) * (cos(behind * 6.28318530718 / wavelength) * packet * envelope * 2.6);
    }
    return gradient;
}


float weather_material_gloss_response() {
let material_kind = (material.header.w & MATERIAL_SURFACE_KIND_MASK) >> MATERIAL_SURFACE_KIND_SHIFT;
    if ((material_kind == 5u || material_kind == 6u || material_kind == 14u
        || material_kind == 19u || material_kind == 20u || material_kind == 21u
        || material_kind == 22u || material_kind == 27u)) { return 0.28; }
    if ((material_kind == 7u || material_kind == 8u || material_kind == 9u || material_kind == 17u)) { return 0.46; }
    if ((material_kind == 3u || material_kind == 4u || material_kind == 10u
        || material_kind == 12u || material_kind == 15u || material_kind == 18u
        || material_kind == 25u || material_kind == 26u || material_kind == 29u
        || material_kind == 30u || material_kind == 31u)) { return 1.0; }
    return 0.78;
}


float3 weather_facet_normal(float3 world, float3 shading) {
let facet = cross(ddx(world), ddy(world));
    let facet_length = length(facet);
    if ((facet_length < 1.0e-9)) {
        return shading;
    }
    let unit_facet = facet / facet_length;
    return djk_select(-unit_facet, unit_facet, dot(unit_facet, shading) >= 0.0);
}


WeatherSurfaceResponse weather_surface_response(VertexOut input) {
WeatherSurfaceResponse result = (WeatherSurfaceResponse)0;
    result.wetness = 0.0;
    result.puddle = 0.0;
    result.depth = 0.0;
    result.rim = 0.0;
    result.runoff = 0.0;
    result.runoff_tilt = 0.0;
    result.water_normal = float3(0.0, 1.0, 0.0);
    // 0x40000000: MATERIAL_FLAG_UNDER_LIGHTMAP, blended ground gets as wet as its base.
    if ((!ENABLE_WEATHER_SURFACE
        || ((material_flags() & MATERIAL_FLAG_DYNAMIC_RECEIVER) == 0u && (material_flags_w() & 0x40000000u) == 0u)
        || (weather_surface.amount_distance.x <= 0.001 && weather_surface.puddle.x <= 0.001))) {
        return result;
    }

    let world = input.world_position;
    let distance_to_surface = length(world - camera.camera_pos_time.xyz);
    let fade_start = weather_surface.film_fade.x;
    let distance_weight = 1.0 - smoothstep(
        fade_start,
        max(weather_surface.film_fade.y, fade_start + 1.0),
        distance_to_surface
    );

    let normal = normalize(input.world_normal);
    let normal_y = normal.y;
    
    
    
    let facet_normal = weather_facet_normal(world, normal);

    // Compute derivatives above the per-pixel exits. Once the film dries only
    // upward faces can retain water, including the damp rim of each puddle.
    let film = weather_surface.amount_distance.x * weather_surface.amount_distance.w
        * distance_weight * smoothstep(-0.45, 0.12, normal_y);
    let accumulation = clamp(weather_surface.puddle.x, 0.0, 1.0);
    let can_pool = accumulation > 0.001 && normal_y > 0.75;
    if (!can_pool && film <= 0.0) return result;

    var field = weather_default_field();
    float2 baked_noise = float2(0.0);
    bool baked = false;
    if ((weather_surface.occlusion_size.z != 0u)) {
        let bounds = weather_surface.occlusion_uv;
        let uv = (world.xz - bounds.xy) * bounds.zw;
        let dims = float2(weather_surface.occlusion_size.xy);
        // SSR also evaluates the analytic shape in post. Keep both paths in
        // agreement there, and retain procedural noise for coarse grids.
        baked = ENABLE_COMPACT_RAIN && all(bounds.zw * dims >= float2(1.0 / 8.01));
        let exposure = weather_block_exposure(weather_occlusion_height, world, bounds.xy, bounds.zw);
        if (exposure == 0.0) return result;
        float4 mask = float4(0.0);
        if (ENABLE_COMPACT_RAIN && (can_pool || exposure < 0.0)) {
            let edge = 0.5 / dims;
            mask = rain_surface_map.SampleLevel(lightmap_sampler, clamp(uv, edge, 1.0 - edge), 0.0);
            baked_noise = mask.xy;
        }
        field = weather_read_receiver(weather_occlusion_height, world, bounds.xy, bounds.zw,
            normal_y, film > 0.0, can_pool, exposure, ENABLE_COMPACT_RAIN, mask.zw);
        if (field.exposure <= 0.0) return result;
    }

    var wetness = saturate(film * field.exposure);

    
    
    
    let upright = smoothstep(0.75, 0.95, normal_y);

    if (can_pool && field.exposure > 0.001 &&
        (field.basin > 0.001 || (field.flat_area > 0.02 && weather_surface.look.x > 0.01))) {
        let shape = baked
            ? weather_puddle_from_noise(field, baked_noise, accumulation, weather_surface.look.x)
            : weather_puddle_shape(field, world.xz, accumulation, weather_surface.look.x);
        
        
        
        let coverage = shape.coverage * field.exposure * upright;
        result.puddle = coverage;
        result.depth = shape.depth;
        result.rim = shape.damp * (1.0 - coverage) * field.exposure * upright;
        
        
        wetness = max(wetness, max(coverage * 0.96, shape.damp * field.exposure * upright * 0.85));
        if ((coverage > 0.001)) {
            
            
            
            
            
            
            
            let detail = weather_surface.look.z
                * (1.0 - smoothstep(1200.0, 2800.0, distance_to_surface));
            let gradient = (weather_water_gradient(
                world.xz,
                weather_surface.puddle.y,
                clamp(weather_surface.puddle.z, 0.0, 1.0),
                weather_surface.wind.xy,
                detail
            ) + weather_wake_gradient(world)) * smoothstep(0.0, 0.5, shape.depth);
            result.water_normal = weather_water_normal(gradient, lerp(0.07, 0.11, detail));
        }
    }

    
    
    
    
    
    
    let falling = clamp(weather_surface.puddle.z, 0.0, 1.0);
    
    let runoff_detail = 1.0 - smoothstep(1800.0, 3600.0, distance_to_surface);
    
    
    
    
    
    
    let runoff_presence =
        smoothstep(0.03, 0.35, (1.0 - upright) * falling * wetness * runoff_detail);
    if ((runoff_presence > 0.004)) {
        
        
        let gravity = float3(0.0, -1.0, 0.0);
        let along = gravity - facet_normal * dot(gravity, facet_normal);
        let along_length = length(along);
        if ((along_length > 0.05)) {
            let flow = along / along_length;
            let across = cross(facet_normal, flow);
            
            
            
            
            let along_coordinate =
                dot(world, flow) - weather_surface.puddle.y * WEATHER_RUNOFF_SPEED;
            let across_coordinate =
                dot(world, across) + sin(along_coordinate * 0.013) * 5.0;
            let p = float2(
                across_coordinate / WEATHER_RUNOFF_ACROSS,
                along_coordinate / WEATHER_RUNOFF_ALONG
            );
            
            
            
            
            
            let left = weather_value_noise(p - float2(WEATHER_RUNOFF_SAMPLE, 0.0));
            let right = weather_value_noise(p + float2(WEATHER_RUNOFF_SAMPLE, 0.0));
            
            
            
            
            
            
            var ridge = smoothstep(0.56, 0.74, (left + right) * 0.5);
            
            
            let fine = weather_value_noise(float2(
                p.x * WEATHER_RUNOFF_FINE,
                (dot(world, flow)
                    - weather_surface.puddle.y * WEATHER_RUNOFF_SPEED * WEATHER_RUNOFF_FINE_SPEED)
                    / WEATHER_RUNOFF_FINE_ALONG
            ));
            ridge = ridge * (1.0 - WEATHER_RUNOFF_FINE_GAIN * runoff_detail * (1.0 - fine));
            result.runoff = ridge * runoff_presence;
            result.runoff_tilt = (right - left) * WEATHER_RUNOFF_TILT * runoff_presence;
        }
    }

    result.wetness = wetness;
    return result;
}


float weather_material_porosity() {
let material_kind = (material.header.w & MATERIAL_SURFACE_KIND_MASK) >> MATERIAL_SURFACE_KIND_SHIFT;
    
    
    if ((material_kind == 3u || material_kind == 4u || material_kind == 10u
        || material_kind == 12u || material_kind == 15u || material_kind == 18u
        || material_kind == 24u || material_kind == 25u || material_kind == 26u
        || material_kind == 29u || material_kind == 30u || material_kind == 31u)) { return 0.15; }
    
    
    
    if ((material_kind == 1u || material_kind == 2u || material_kind == 7u
        || material_kind == 8u || material_kind == 9u || material_kind == 11u
        || material_kind == 17u || material_kind == 19u || material_kind == 21u
        || material_kind == 22u || material_kind == 23u || material_kind == 27u
        || material_kind == 28u)) { return 1.0; }
    
    
    return 0.75;
}


float weather_water_like(WeatherSurfaceResponse weather) {
return max(weather.puddle, clamp(weather.runoff, 0.0, 1.0));
}


float3 weather_wet_albedo(float3 dry, WeatherSurfaceResponse weather) {
let porosity = weather_material_porosity();
    let soak = clamp(weather.wetness, 0.0, 1.0);
    var darkening = 1.0 - 0.64 * porosity * soak;
    
    darkening *= 1.0 - 0.35 * porosity * clamp(weather.puddle + weather.rim * 0.5, 0.0, 1.0);
    
    
    
    
    
    
    
    
    
    darkening *= 1.0 - 0.34 * lerp(0.65, 1.0, porosity) * clamp(weather.runoff, 0.0, 1.0);
    // Acid water: damp ground takes a hint of its colour, puddles clearly more.
    let dye = weather_surface.water_tint.w
        * clamp(0.2 * soak + max(0.6 * weather.puddle, 0.25 * weather.runoff), 0.0, 0.7);
    return dry * max(darkening, 0.08) * lerp(float3(1.0), weather_surface.water_tint.rgb, dye);
}


float weather_ripple_relief(WeatherSurfaceResponse weather) {
if ((weather.puddle <= 0.001)) {
        return 1.0;
    }
    let toward_light = -weather_surface.sun_direction.xz;
    let light_length = length(toward_light);
    if ((light_length < 0.05)) {
        return 1.0;
    }
    let slope = dot(weather.water_normal.xz, toward_light / light_length);
    return 1.0 + clamp(slope * 2.6, -0.32, 0.32) * smoothstep(0.05, 0.85, weather.puddle);
}


float3 weather_water_depth_tint(WeatherSurfaceResponse weather) {
if ((weather_surface.look.z < 0.5)) {
        return float3(1.0);
    }
    return lerp(float3(1.0), float3(0.78, 0.88, 1.0), weather.puddle * weather.depth);
}


float weather_wet_roughness(float dry_roughness, WeatherSurfaceResponse weather) {
if ((!ENABLE_WEATHER_SURFACE && !ENABLE_SURFACE_DEFORMATION)) {
        return clamp(dry_roughness, 0.01, 1.0);
    }
    let gloss_amount = pow(clamp(weather.wetness, 0.0, 1.0), 1.35);
    let film_roughness = lerp(dry_roughness, max(0.12, dry_roughness * 0.28),
        gloss_amount * weather_material_gloss_response());
    
    
    var wet = lerp(film_roughness, 0.012, smoothstep(0.05, 0.80, weather.puddle));
    
    
    
    
    
    
    wet = lerp(wet, min(wet, 0.06), clamp(weather.runoff, 0.0, 1.0));
    return clamp(wet, 0.01, 1.0);
}


float3 weather_runoff_normal(float3 n, WeatherSurfaceResponse weather) {
if ((weather.runoff_tilt == 0.0)) {
        return n;
    }
    let gravity = float3(0.0, -1.0, 0.0);
    let along = gravity - n * dot(gravity, n);
    let along_length = length(along);
    if ((along_length < 0.05)) {
        return n;
    }
    return normalize(n + cross(n, along / along_length) * weather.runoff_tilt);
}


float3 weather_reflection_normal(float3 base_normal, WeatherSurfaceResponse weather) {
let n = normalize(base_normal);
    if ((!ENABLE_WEATHER_SURFACE && !ENABLE_SURFACE_DEFORMATION)) {
        return n;
    }
    if ((weather.puddle <= 0.001)) {
        return weather_runoff_normal(n, weather);
    }
    let water_mask = smoothstep(0.05, 0.85, weather.puddle);
    return normalize(lerp(n, weather.water_normal, water_mask * 0.985));
}


float weather_coat_sky_share(float reflection_y) {
let window_end = max(weather_surface.film_fade.z, 0.02);
    let ceiling = clamp(weather_surface.film_fade.w, 0.0, 1.0);
    return ceiling * smoothstep(0.0, window_end, reflection_y);
}


// The sky as the sky box draws it in rain weather light (vanilla_sky_night_tone).
float3 weather_overcast_sky(float3 sky) {
    let overcast = saturate(floor(max(lighting_settings.runtime_sun_direction.w, 0.0) * 0.5) / 64.0);
    let grey = dot(sky, float3(0.2126, 0.7152, 0.0722)) * float3(0.90, 0.96, 1.04) * (1.0 - 0.38 * overcast);
    return lerp(sky, grey, 0.85 * overcast);
}


WeatherCoatEnvironment weather_coat_environment(float3 reflection, float wetness, float puddle) {
WeatherCoatEnvironment result = (WeatherCoatEnvironment)0;
    let water = smoothstep(0.05, 0.80, puddle);
    let jka_reflection = normalize(float3(reflection.x, -reflection.z, reflection.y));
    let wet_lod = lerp(0.25, 0.12, pow(clamp(wetness, 0.0, 1.0), 1.25));
    let lod_fraction = lerp(wet_lod, 0.0, water);
    result.probe = textureSampleLevel(reflection_probe_texture, reflection_probe_sampler,
        jka_reflection, lod_fraction * float(max(textureNumLevels(reflection_probe_texture), 1u) - 1u)).rgb;
    result.sky = result.probe;
    result.sky_share = 0.0;
    if ((weather_surface.look.z > 0.5 && weather_surface.sun_radiance.w > 0.5)) {
        
        
        
        
        result.sky = weather_overcast_sky(sample_map_sky_renderer(reflection, lerp(0.30, 0.04, water)));
        result.sky_share = weather_coat_sky_share(reflection.y);
    }
    result.radiance = lerp(result.probe, result.sky, result.sky_share);
    return result;
}


float weather_coat_strength(WeatherSurfaceResponse weather, float n_dot_v) {
var fresnel = 0.025 + 0.975 * pow(1.0 - n_dot_v, 5.0);
    if ((weather_surface.look.z > 0.5)) {
        
        fresnel = water_fresnel(n_dot_v, min(weather_wet_roughness(0.65, weather), 0.5));
    }
    
    
    
    
    let water_like = weather_water_like(weather);
    let coat_amount = max(
        pow(clamp(weather.wetness, 0.0, 1.0), 1.45),
        max(smoothstep(0.02, 0.75, weather.puddle), clamp(weather.runoff, 0.0, 1.0) * 0.9)
    );
    let film_response = 0.34 * weather_material_gloss_response() * weather_surface.look.w;
    let water_response = 0.92;
    return fresnel * coat_amount * lerp(film_response, water_response, water_like);
}


float3 weather_surface_coat(VertexOut input, WeatherSurfaceResponse weather) {
    if (ENABLE_COMPACT_RAIN) return float3(0.0);
let wetness = weather.wetness;
    let puddle = weather.puddle;
    if (((lighting_settings.feature_flags.w & 255u) < 1u || (wetness <= 0.001 && puddle <= 0.001))) {
        return float3(0.0);
    }
    let n = weather_reflection_normal(input.world_normal, weather);
    let v = normalize(camera.camera_pos_time.xyz - input.world_position);
    let reflection = normalize(reflect(-v, n));
    let environment = weather_coat_environment(reflection, wetness, puddle);
    var coat = environment.radiance * weather_coat_strength(weather, max(dot(n, v), 0.0));
    if (weather_surface.water_tint.w > 0.001) {
        // Standing acid reflects green and scatters a little of the light back.
        let dye = weather_surface.water_tint.w * clamp(puddle, 0.0, 1.0);
        coat = coat * lerp(float3(1.0), weather_surface.water_tint.rgb, 0.7 * dye)
            + weather_surface.water_tint.rgb * dot(environment.radiance, float3(0.2126, 0.7152, 0.0722)) * 0.16 * dye;
    }
    return coat;
}


float3 weather_surface_debug(VertexOut input, WeatherSurfaceResponse weather, uint mode) {
if ((mode == 8u)) {
        
        let shading = normalize(input.world_normal);
        let facet = weather_facet_normal(input.world_position, shading);
        let gravity = float3(0.0, -1.0, 0.0);
        let along = gravity - facet * dot(gravity, facet);
        let along_length = length(along);
        if ((along_length < 0.05)) {
            return float3(0.0, 0.0, 0.15);
        }
        let flow = along / along_length;
        return float3(
            
            djk_select(0.0, 1.0, flow.y > 0.001),
            
            clamp((1.0 - dot(facet, shading)) * 8.0, 0.0, 1.0),
            
            
            frac(dot(input.world_position, flow) / WEATHER_RUNOFF_ALONG)
        );
    }
    if ((mode == 6u)) {
        return float3(
            weather_material_porosity(),
            weather_material_gloss_response(),
            djk_select(0.0, 1.0, (material.header.z & MATERIAL_FLAG_DYNAMIC_RECEIVER) != 0u)
        );
    }
    if ((mode == 7u)) {
        let porosity = weather_material_porosity();
        let darkening = 0.34 * lerp(0.65, 1.0, porosity) * clamp(weather.runoff, 0.0, 1.0);
        return float3(clamp(darkening * 3.0, 0.0, 1.0));
    }
    if ((mode == 5u)) {
        return float3(
            clamp(weather.runoff, 0.0, 1.0),
            0.0,
            clamp(abs(weather.runoff_tilt) * 6.0, 0.0, 1.0)
        );
    }
    if ((mode == 1u)) {
        let film_only = clamp(weather.wetness - weather.puddle * 0.65, 0.0, 1.0);
        let dry = float3(0.05, 0.05, 0.05);
        let wet_film = float3(0.12, 0.48, 0.14);
        let standing_water = float3(0.05, 0.72, 1.0);
        return lerp(lerp(dry, wet_film, film_only), standing_water, weather.puddle);
    }
    if ((weather.wetness <= 0.001 && weather.puddle <= 0.001)) {
        return float3(0.02);
    }
    let n = weather_reflection_normal(input.world_normal, weather);
    let v = normalize(camera.camera_pos_time.xyz - input.world_position);
    let reflection = normalize(reflect(-v, n));
    let environment = weather_coat_environment(reflection, weather.wetness, weather.puddle);
    if ((mode == 2u)) {
        
        return float3(environment.sky_share, 1.0 - environment.sky_share, 0.0);
    }
    if ((mode == 3u)) {
        return environment.probe;
    }
    return environment.sky;
}


float weather_light_specular(float3 normal, float3 view_direction, float3 light_direction, WeatherSurfaceResponse weather) {
let wet = clamp(weather.wetness, 0.0, 1.0);
    
    
    let water_like = weather_water_like(weather);
    let amount = max(pow(wet, 1.35), water_like * 0.92)
        * lerp(weather_material_gloss_response(), 1.0, water_like);
    if ((weather_surface.look.z > 0.5)) {
        
        
        return amount * 0.3 * water_specular(normal, view_direction, light_direction,
            lerp(0.42, 0.18, water_like));
    }
    let half_vector = normalize(light_direction + view_direction);
    return amount
        * pow(max(dot(normal, half_vector), 0.0), lerp(30.0, 140.0, max(wet, water_like)))
        * lerp(0.18, 0.48, water_like);
}


float3 weather_sun_glint(VertexOut input, WeatherSurfaceResponse weather) {
if ((weather_surface.look.z < 0.5 || weather.wetness <= 0.001)) {
        return float3(0.0);
    }
    let sun = weather_surface.sun_radiance.rgb * weather_surface.sun_direction.w;
    if ((max(sun.r, max(sun.g, sun.b)) <= 0.001)) {
        return float3(0.0);
    }
    let n = weather_reflection_normal(input.world_normal, weather);
    let v = normalize(camera.camera_pos_time.xyz - input.world_position);
    let l = normalize(-weather_surface.sun_direction.xyz);
    
    
    
    let water_like = weather_water_like(weather);
    let amount = max(pow(clamp(weather.wetness, 0.0, 1.0), 1.35), water_like)
        * weather_material_gloss_response();
    let glint = sun * (water_specular(n, v, l, lerp(0.42, 0.16, water_like)) * amount * 0.5);
    
    
    if ((max(glint.r, max(glint.g, glint.b)) < 0.002)) {
        return float3(0.0);
    }
    var visibility = 1.0;
    if ((ENABLE_CASCADED_SHADOWS && shadow_settings.light_direction_enabled.w > 0.5)) {
        visibility = cascaded_shadow_visibility(input, n);
    }
    return glint * visibility;
}


float2 ocean_sky_uv(float s, float t) {
return clamp(float2((s + 1.0) * 0.5, (1.0 - t) * 0.5), float2(0.001), float2(0.999));
}


float3 sample_map_sky_renderer(float3 direction, float roughness) {
var d = normalize(float3(direction.x, -direction.z, direction.y));
    // An opaque stack binds its stage images in the +X/+Y slots: use the
    // opposite faces, which always hold the map's own sky.
    if (material.deform_move_vector.w > 1.5) { d.x = -abs(d.x); d.y = -abs(d.y); }
    let a = abs(d);
    
    
    let levels = max(textureNumLevels(sky_lf), 1u);
    let lod = clamp(roughness, 0.0, 1.0) * float(levels - 1u);
    if ((a.x >= a.y && a.x >= a.z)) {
        if ((d.x >= 0.0)) {
            let m = a.x;
            return textureSampleLevel(sky_rt, sky_sampler, ocean_sky_uv(-d.y / m, d.z / m), lod).rgb;
        }
        let m = a.x;
        return textureSampleLevel(sky_lf, sky_sampler, ocean_sky_uv(d.y / m, d.z / m), lod).rgb;
    }
    if ((a.y >= a.x && a.y >= a.z)) {
        if ((d.y >= 0.0)) {
            let m = a.y;
            return textureSampleLevel(sky_bk, sky_sampler, ocean_sky_uv(d.x / m, d.z / m), lod).rgb;
        }
        let m = a.y;
        return textureSampleLevel(sky_ft, sky_sampler, ocean_sky_uv(-d.x / m, d.z / m), lod).rgb;
    }
    if ((d.z >= 0.0)) {
        let m = a.z;
        return textureSampleLevel(sky_up, sky_sampler, ocean_sky_uv(-d.y / m, -d.x / m), lod).rgb;
    }
    let m = a.z;
    return textureSampleLevel(sky_dn, sky_sampler, ocean_sky_uv(-d.y / m, d.x / m), lod).rgb;
}
