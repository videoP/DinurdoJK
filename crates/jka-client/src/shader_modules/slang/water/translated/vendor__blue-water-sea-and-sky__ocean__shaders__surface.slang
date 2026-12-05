// WP04 translated source fragment: vendor/blue-water-sea-and-sky/ocean/shaders/surface.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.




















struct Surface {
    float4 frames[10];
    float4 clipmap;
    float4 detail;
    float4 fan;
    float4 absorption;
    float4 transmission;
    float4 crest_foam;
    float4 surface_foam;
    float4 shoreline_foam;
    float4 foam;
    float4 fog_color;
    float4 fog;
    float4 shadows;
    float4 reflections;
    float4 pigment;
    float4 weather;
    PointLights lights;
    WaterField water;
};[[vk::binding(0, 1)]] ConstantBuffer<Surface> surface : register(b0, space1);
[[vk::binding(1, 1)]] Texture2D<float4> foam_map : register(t1, space1);
[[vk::binding(2, 1)]] SamplerState foam_sampler : register(s2, space1);

[[vk::binding(3, 1)]] Texture2D<float4> scene_color : register(t3, space1);
[[vk::binding(4, 1)]] Texture2D<float> scene_depth : register(t4, space1);

[[vk::binding(11, 1)]] Texture2D<float4> cloud_map : register(t11, space1);
[[vk::binding(12, 1)]] SamplerState cloud_sampler : register(s12, space1);
[[vk::binding(13, 1)]] ConstantBuffer<CloudShadow> cloud_params : register(b13, space1);

[[vk::binding(14, 1)]] Texture2D<float4> underwater_probe : register(t14, space1);

[[vk::binding(0, 3)]] Texture2D<float4> sky_atlas : register(t0, space3);
[[vk::binding(1, 3)]] SamplerState sky_sampler : register(s1, space3);
[[vk::binding(2, 3)]] ConstantBuffer<SkyEnvironment> sky_env : register(b2, space3);

static const int CASCADES = WP_DEF_CASCADES;

static const int REFLECTION_STEPS = WP_DEF_REFLECTION_STEPS;
static const float ANISOTROPY = 16.0;

static const float GATE_NONE = -1.0;
static const float GATE_FULL = 0.75;
static const float FOAM_JACOBIAN_MIN = 0.35;
static const float FOAM_JACOBIAN_MAX = 2.5;

static const float CREST_SPREAD = 4.0;
static const float CROSS_SPREAD = 1.5;
static const float MIN_JACOBIAN = 0.1;
static const float SETTLE_START = 0.4;
static const float SETTLE_FULL = 0.1;

static const float GUST_SUM_DEVIATION = 0.2759270;
static const float GUST_TOTAL_WEIGHT = 1.6625;
static const float GUST_FADE_START = 0.12;
static const float GUST_FADE_END = 0.35;

static const float GLITTER_KNEE = 0.25;

static const float GLINT_PEAK = 1.0;



static const float LAMP_KNEE_FLOOR = 0.78;



static const float LAMP_SEEN_LEAST = 1e-4;
static const float LAMP_SEEN_SHARE = 0.03;

static const float CLOUD_SHADOW_FLOOR = 0.0;
static const float SHORE_DEPTH = 0.8;

static const float STREAK_PATCH_ALONG = 170.0;
static const float STREAK_PATCH_ACROSS = 55.0;
static const float SHORE_EDGE = 0.3;

static const float SURF_EDGE = 0.3;

static const float SHORE_COVER = 0.4;
static const float SHORE_TEAR_SCALE = 4.0;

static const float SHORE_HULL = 0.85;

struct VertexIn {
    [[vk::location(0)]] float2 position : TEXCOORD0;
    [[vk::location(1)]] float2 level : TEXCOORD1;
    uint instance : SV_InstanceID;
};struct VertexOut {
    float4 clip : SV_Position;
    [[vk::location(0)]] float2 grid : TEXCOORD0;
    [[vk::location(1)]] float3 world : TEXCOORD1;
};float2 glsl_mod(float2 x, float y) {
    return x - y * floor(x / y);
}


static const float SKIRT_ROWS = 6.0;
static const float BEYOND_DEPTH = 0.995;

static const float OPEN_DEEP = 1.0e4;

static const float CREST_BEYOND = 20.0;

static const float FAN_BLOCK_ROWS = 32.0;

[shader("vertex")]
VertexOut vertex(VertexIn wp_input) {
    let levels = int(surface.clipmap.y);
    let segments = surface.clipmap.x;
    let fan = wp_input.level.x < 0.0;
    let level = int(clamp(wp_input.level.x, 0.0, float(levels - 1)));
    let horizon = wp_input.level.x > float(levels) - 0.5;
    let frame = surface.frames[level];
    let finer = surface.frames[max(level - 1, 0)];
    let cell = frame.z;
    
    let lattice = wp_input.position * frame.w;
    
    let inner = max(abs(lattice.x), abs(lattice.y)) <= segments / 4.0 && level > 0 && !horizon;
    let index = lattice + select(inner, (finer.xy - frame.xy) * frame.w, float2(0.0));
    let snapped = frame.xy + index * cell;
    
    
    let reach = max(abs(snapped.x - surface.clipmap.z), abs(snapped.y - surface.clipmap.w)) / (cell * (segments / 2.0));
    let receding = select(level == int(surface.detail.x), surface.detail.y, 0.0);
    let morph = select(horizon, 0.0, max(smoothstep(0.6, 0.85, reach), receding));
    var grid = snapped - glsl_mod(index, 2.0) * morph * cell;
    
    
    
    let skirt = wp_input.level.x - float(levels);
    let across = grid - camera.position.xz;
    let range = length(across);
    if (skirt > 0.5 && camera.curvature > 0.0) {
        let sea_horizon = sqrt(max(camera.position.y, 0.0) / camera.curvature);
        if (sea_horizon > range && range > 1.0) {
            
            
            let edge = BEYOND_DEPTH * camera.far;
            let first = clamp(sqrt(max(edge * edge - camera.position.y * camera.position.y, 0.0)), range, sea_horizon);
            let reach = first * pow(sea_horizon / first, (skirt - 1.0) / (SKIRT_ROWS - 1.0));
            grid = camera.position.xz + across * (reach / range);
        }
    }
    
    
    
    
    
    var spacing = select(horizon, wp_input.level.y, cell * (morph + 1.0));
    if (horizon && camera.curvature > 0.0) {
        let seen = sqrt(max(camera.position.y, 0.0) / camera.curvature) + sqrt(CREST_BEYOND / camera.curvature);
        let wp_out = grid - camera.position.xz;
        let reach = length(wp_out);
        if (reach > seen) {
            grid = camera.position.xz + wp_out * (seen / reach);
            spacing = 4.0 * seen / segments;
        }
    }
    if (fan) {
        
        
        
        
        
        let row = surface.detail.z + float(wp_input.instance) * FAN_BLOCK_ROWS + wp_input.position.y;
        let bearing = surface.fan.x + wp_input.position.x * surface.fan.y;
        var reach = surface.fan.z * exp(min(row, 0.0) * surface.fan.y);
        if (row > 0.0) {
            reach = 1.0 / max(1.0 / surface.fan.z - surface.detail.w * row, 1e-9);
        }
        reach = min(reach, surface.fan.w);
        grid = camera.position.xz + float2(sin(bearing), cos(bearing)) * reach;
        spacing = reach * max(surface.fan.y, surface.detail.w * reach);
    }
    let offset = displacement(grid, spacing);
    var world = float3(grid.x + offset.x, offset.y + wake_height(grid), grid.y + offset.z);
    
    
    
    
    
    
    if (!horizon && !fan && wp_input.level.y >= 1028.0) {
        let packed = wp_input.level.y - 1024.0;
        let parent_step = floor(packed * 0.5);
        let coarse = clamp(packed - parent_step * 2.0, 0.0, 1.0);
        let base = floor((lattice + segments * 0.5) / parent_step) * parent_step
            - segments * 0.5;
        let uv = clamp((lattice - base) / parent_step, float2(0.0), float2(1.0));
        var a = float2(0.0);
        var b = float2(0.0);
        var wc = 0.0;
        var wa = 0.0;
        var wb = 0.0;
        if (uv.y <= uv.x && uv.y <= 1.0 - uv.x) {
            a = base; b = base + float2(parent_step, 0.0);
            wc = 2.0 * uv.y; wa = 1.0 - uv.x - uv.y; wb = uv.x - uv.y;
        } else if (uv.y >= uv.x && uv.y >= 1.0 - uv.x) {
            a = base + float2(parent_step, parent_step);
            b = base + float2(0.0, parent_step);
            wc = 2.0 * (1.0 - uv.y);
            wa = uv.x + uv.y - 1.0; wb = uv.y - uv.x;
        } else if (uv.x <= uv.y) {
            a = base + float2(0.0, parent_step); b = base;
            wc = 2.0 * uv.x; wa = uv.y - uv.x; wb = 1.0 - uv.x - uv.y;
        } else {
            a = base + float2(parent_step, 0.0);
            b = base + float2(parent_step, parent_step);
            wc = 2.0 * (1.0 - uv.x);
            wa = uv.x - uv.y; wb = uv.x + uv.y - 1.0;
        }
        
        
        
        let shift = select(inner, (finer.xy - frame.xy) * frame.w, float2(0.0));
        let ia = a + shift;
        let ib = b + shift;
        let ic = base + float2(parent_step * 0.5) + shift;
        let pa = frame.xy + ia * cell - glsl_mod(ia, 2.0) * morph * cell;
        let pb = frame.xy + ib * cell - glsl_mod(ib, 2.0) * morph * cell;
        let pc = frame.xy + ic * cell - glsl_mod(ic, 2.0) * morph * cell;
        let da = displacement(pa, spacing);
        let db = displacement(pb, spacing);
        let dc = displacement(pc, spacing);
        let coarse_world = (float3(pa.x + da.x, da.y + wake_height(pa), pa.y + da.z) * wa
            + float3(pb.x + db.x, db.y + wake_height(pb), pb.y + db.z) * wb
            + float3(pc.x + dc.x, dc.y + wake_height(pc), pc.y + dc.z) * wc);
        world = lerp(world, coarse_world, coarse);
    }
    var wp_output: VertexOut = (VertexOut)0;
    wp_output.clip = world_to_clip(world);
    if ((horizon || fan) && camera.curvature > 0.0) {
        
        
        
        let wp_line = curved(world) - camera.position;
        let limit = camera.far * (BEYOND_DEPTH + (0.9995 - BEYOND_DEPTH) * max(skirt, 0.0) / SKIRT_ROWS);
        if (length(wp_line) > limit) {
            wp_output.clip = mul(float4(camera.position + wp_line * (limit / length(wp_line)), 1.0), camera.view_projection);
        }
    }
    wp_output.grid = grid;
    wp_output.world = world;
    return wp_output;
}



float gust_gain(float2 xz, float length) {
    var octaves = wp_array_9ae7192ab7(
        float4(4200.0, 2600.0, 0.6, 0.3),
        float4(1200.0, 750.0, 1.0, 0.45),
        float4(400.0, 250.0, 0.55, 0.6),
    );
    let wind = waves.wind.xy;
    let along = dot(xz, wind);
    let across = dot(xz, float2(-wind.y, wind.x));
    let size = waves.gusts.z;
    let travel = waves.wind.z * waves.gusts.y * waves.gusts.w;
    var gust = 0.0;
    var variance = 0.0;
    for (var i = 0; i < 3; i++) {
        let octave = octaves[i];
        let width = size * octave.y;
        let shown = (1.0 - smoothstep(width * GUST_FADE_START, width * GUST_FADE_END, length)) * octave.z;
        let cell = float2((along - travel * octave.w) / (size * octave.x), across / width);
        gust += (value_noise(cell, 301u + uint(i)) - 0.5) * shown;
        variance += shown * shown;
    }
    gust /= GUST_SUM_DEVIATION;
    variance /= GUST_TOTAL_WEIGHT;
    let strength = waves.gusts.x;
    return exp(gust * strength - variance * strength * strength * 0.5);
}

struct WaveSample {
    float2 slope;
    float jacobian;
    float foam;
    float fresh;
    float foam_soft;
    float whitecap_share;
    float bubbles;
    float slope_variance;
    float unresolved_variance;
    float2 breakers;
};WaveSample wave_surface(float2 xz, float calm, float2 at) {
    
    let ddx = ddx(xz);
    let ddy = ddy(xz);
    let across = length(ddx);
    let down = length(ddy);
    let footprint = max(min(across, down), max(across, down) / ANISOTROPY);
    let wide = max(across, down);
    let wind = waves.wind.xy;
    let crestward = float2(-wind.y, wind.x);
    let grazing = smoothstep(ANISOTROPY / 2.0, ANISOTROPY, wide / max(min(across, down), 1e-6));
    let gain = gust_gain(xz, wide);
    let top = waves.info.x;
    let shore = shore_at(xz);
    
    var hulls = HullSurface(float2(0.0), float3(0.0), float2(0.0), 0.0);
    if (hull_sea_active()) {
        hulls = hull_surface(xz, at, footprint, shore);
    }
    var slope = float2(0.0);
    var strain = float3(0.0);
    var foam = 0.0;
    var fresh = 0.0;
    var foam_soft = 0.0;
    var bubbles = 0.0;
    let still = 1.0 - calm;
    var variance = waves.tail.x * still * gain;
    var unresolved = waves.tail.y * still * gain;
    for (var i = 0; i < CASCADES; i++) {
        let tile = waves.tile[i];
        let copies = scatter(xz, i);
        
        let level = log2(footprint * waves.texels[i]);
        let detail = 1.0 - smoothstep(top - 1.0, top, level);
        let read_derivatives = copies_grad(field_derivatives, copies, i, ddx / tile, ddy / tile);
        let read_extras = copies_grad(field_extras, copies, i, ddx / tile, ddy / tile);
        
        
        let kept = shore.scales[i];
        let derivatives = mix_zero(read_derivatives, copies) * kept;
        let means = mix_mean(read_extras, copies) * float4(1.0, kept * kept, 1.0, kept * kept);
        let extras = float4(mix_zero(read_extras, copies).x * kept, means.y, means.z, means.w);
        
        let crests = select(i > 0, smoothstep(GATE_NONE, GATE_FULL, -(strain.x + strain.y) * waves.gates[i]), 1.0);
        let shown = crests * breaking_group(xz, extras.y, extras.w, i) * detail;
        foam = max(foam, extras.y * shown);
        fresh = max(fresh, extras.w * shown);
        
        let spread = mix_mean(copies_grad(field_extras, copies, i, crestward * max(wide, CREST_SPREAD) / tile,
            wind * max(wide, CROSS_SPREAD) / tile), copies) * (kept * kept);
        let spread_shown = crests * breaking_group(xz, spread.y, spread.w, i) * detail;
        bubbles = max(bubbles, spread.w * spread_shown);
        foam_soft = max(foam_soft, spread.y * spread_shown);
        let roughened = 1.0 + (gain - 1.0) * waves.gust_shares[i];
        let stilled = 1.0 - calm * waves.slick_shares[i];
        slope += derivatives.xy * detail * stilled * sqrt(roughened);
        strain += float3(derivatives.zw, extras.x) * detail;
        let filtered = mix_variance(read_extras, read_derivatives, copies);
        
        let share = waves.slope_lengths[i] / max(wide, 1e-3);
        let settled = lerp(filtered, waves.slopes[i] * max(1.0 - share, 0.0), (1.0 - smoothstep(SETTLE_FULL, SETTLE_START, share)) * grazing);
        let cascade_variance = lerp(waves.slopes[i], settled, detail) * stilled * roughened * kept * kept;
        variance += cascade_variance;
        unresolved += cascade_variance;
        
        if (i == 0) {
            slope += hulls.slope * detail;
            strain += hulls.strain * detail;
        }
    }
    
    let xx = strain.x + 1.0;
    let zz = strain.y + 1.0;
    let cross_strain = strain.z;
    let jacobian = xx * zz - cross_strain * cross_strain;
    let world = float2(zz * slope.x - cross_strain * slope.y, xx * slope.y - cross_strain * slope.x) / max(jacobian, MIN_JACOBIAN);
    
    var ripple_slope = float2(0.0);
    var ripple_variance = 0.0;
    var ripple_unresolved = 0.0;
    if (CASCADES > 1) {
        let finest = CASCADES - 1;
        let ripple_level = max(log2(footprint * waves.tail.w), 0.0);
        let ripple_shown = 1.0 - smoothstep(top - 1.0, top, ripple_level);
        let read = wp_sample(field_derivatives, field_sampler, xz / waves.tail.z + 0.5 / waves.info.z, finest);
        let drawn = -max(1.0 - ripple_level / top, 0.0) * ripple_shown;
        let kept = shore.scales[finest];
        ripple_slope = read.xy * ripple_shown * still * sqrt(gain) * kept;
        ripple_variance = min(waves.slopes[finest], waves.tail.x) * drawn * still * gain * kept * kept;
        ripple_unresolved = min(waves.slopes[finest], waves.tail.y) * drawn * still * gain * kept * kept;
    }
    
    let surf_cover = surf_at(at, wide, footprint);
    bubbles = max(bubbles, surf_cover.x);
    
    let gathered = 1.0 / clamp(jacobian, FOAM_JACOBIAN_MIN, FOAM_JACOBIAN_MAX);
    return WaveSample(
        world + ripple_slope + hulls.world,
        jacobian,
        foam * gathered,
        fresh * gathered,
        foam_soft * gathered,
        waves.info.w * shore_whitecaps(shore),
        bubbles,
        variance + ripple_variance + hulls.variance,
        unresolved + ripple_unresolved + hulls.variance,
        surf_cover,
    );
}


float3 crest_transmission(float3 view, float3 sun, float3 radiance, float3 tint, float crest) {
    let flat_view = normalize(float3(view.x, 0.0, view.z) + float3(1e-6, 0.0, 0.0));
    let flat_sun = normalize(float3(sun.x, 0.0, sun.z) + float3(1e-6, 0.0, 0.0));
    let against = max(dot(-flat_view, flat_sun), 0.0);
    return tint * radiance * (pow(against, 4.0) * crest * 0.04);
}



float3 apply_fog(float3 color, float3 world) {
    if (surface.fog.w < 0.5) {
        return color;
    }
    return aerial_apply(color, world);
}






static const float WATER_F0 = 0.02;
static const float WATER_IOR = 1.333;

static const float WINDOW_GAIN = WATER_IOR * WATER_IOR;

static const float MIRRORED_DEEP = 1.0e4;




static const float FOAM_BELOW_LIGHT = 0.4;
static const float FOAM_BELOW_TINT = 0.4;
static const float FOAM_BELOW_DENSE = 0.5;
static const float FOAM_BELOW_THIN = 0.25;
static const float FOAM_BELOW_BUBBLES = 0.75;

float water_fresnel(float cosine) {
    return WATER_F0 + (1.0 - WATER_F0) * pow(1.0 - max(cosine, 1e-4), 5.0);
}


float3 sky_reflection(float3 direction, float roughness) {
    return env_radiance(sky_atlas, sky_sampler, sky_env, normalize(float3(direction.x, max(direction.y, 0.0), direction.z)), roughness);
}

float3 underside(float3 view, float3 normal, float3 pigment, float3 absorption, float3 sun_direction, float3 sun_color) {
    let incident = -view;
    let down = -normal;
    let refracted = refract(incident, down, WATER_IOR);
    let mirrored = water_path_light(reflect(incident, down), 0.0, MIRRORED_DEEP, pigment, absorption, sun_direction, sun_color);
    let window = lerp(sky_reflection(refracted, 0.0) * WINDOW_GAIN, mirrored, water_fresnel(max(dot(refracted, normal), 0.0)));
    return select(dot(refracted, refracted) > 1e-6, window, mirrored);
}

[shader("fragment")]
[[vk::location(0)]] float4 fragment(VertexOut wp_input, bool front : SV_IsFrontFace) : SV_Target0 {
    let xz = wp_input.grid;
    
    let footprint = max(fwidth(xz.x), fwidth(xz.y));
    
    let grid_dx = ddx(xz);
    let grid_dy = ddy(xz);
    let pixel_area = abs(grid_dx.x * grid_dy.y - grid_dx.y * grid_dy.x);
    let wake = wake_surface(xz, wp_input.world, footprint);
    let wp_sample_value = wave_surface(xz, wake.slick, wp_input.world.xz);
    let to_camera = camera.position.xyz - wp_input.world;
    let distance = length(to_camera);
    let view = to_camera / distance;
    
    
    let pixel_size = distance * 2.0 * camera.tan_half_fov_y * camera.viewport.w / sqrt(max(abs(view.y), 0.05));
    let rain = rain_surface(xz, waves.wind.z, surface.weather.x, pixel_size);
    
    let total = wp_sample_value.slope - wake.normal.xz / max(wake.normal.y, 0.05);
    
    
    let dry = normalize(float3(-total.x, 1.0, -total.y));
    let up = normalize(float3(-total.x - rain.slope.x, 1.0, -total.y - rain.slope.y));
    
    let sun_direction = sky_env.light_direction;
    let sun_intensity = sky_env.light_intensity;
    let sun_radiance = sky_env.light_color * sun_intensity;
    
    let shadow = water_sun_shadow(wp_input.world, uint(surface.shadows.x)) * cloud_shadow(cloud_map, cloud_sampler, cloud_params, wp_input.world);
    let lit = lerp(1.0, shadow, clamp(sun_intensity / 2.0, 0.0, 1.0));
    
    
    let beam = clamp((shadow - CLOUD_SHADOW_FLOOR) / (1.0 - CLOUD_SHADOW_FLOOR), 0.0, 1.0);
    let heading = waves.sea.z;
    let downwind = float2(cos(heading), sin(heading));
    let wind_speed = waves.sea.y;
    
    let variances = wind_variances(wp_sample_value.unresolved_variance + footprint_variance(dry), wind_speed)
        + float2(rain.variance + wake.variance) * 0.5;
    let lobe = reflection_lobe(view, up, variances, downwind);
    let daylight = env_irradiance(sky_atlas, sky_sampler, sky_env, float3(0.0, 1.0, 0.0));
    
    let contact = shelter_light(hull_shelter(wp_input.world, lobe.direction, lobe.in_plane), daylight, sun_radiance, sun_direction);

    
    let pixel = int2(wp_input.clip.xy);
    let depth = wp_load(scene_depth, pixel, 0);
    let near = camera.near;
    let far = camera.far;
    let scene_view_z = -near * far / (depth * (far - near) + near);
    let ray_view_z = (camera.view * float4(-view, 0.0)).z;
    
    
    let column = select(depth <= 0.0, OPEN_DEEP, max(scene_view_z / min(ray_view_z, -1e-4) - distance, 0.0));
    let optics = sample_water(surface.water, xz, surface.absorption.rgb);
    let absorption = optics.absorption;
    let backscatter = optics.backscatter;
    let attenuation = select(surface.water.absorption.w > 0.5, water_beam(optics) - backscatter, absorption);
    let pigment = select(surface.water.absorption.w > 0.5, water_pigment(optics, surface.absorption.rgb, surface.pigment.rgb), surface.pigment.rgb);
    
    let deep = upwelling(subsurface_reflectance(absorption, backscatter), sun_direction, sun_radiance, contact.irradiance, lit);
    let body = water_body(wp_load(scene_color, pixel, 0).rgb, deep, column_transmittance(attenuation, backscatter, column, view));

    
    let reflectance = mean_fresnel(dot(up, view), lobe.sigma_view);
    let sky = shelter_reflect(contact, sky_lobe(sky_atlas, sky_sampler, sky_env, lobe));
    
    
    let to_view = camera.view;
    let traced = screen_space_reflection(
        scene_color,
        wake_sampler,
        scene_depth,
        (to_view * float4(curved(wp_input.world), 1.0)).xyz,
        (to_view * float4(lobe.traced, 0.0)).xyz,
        surface.reflections.x > 0.5,
        surface.reflections.y,
        REFLECTION_STEPS,
        (to_view * float4(lobe.up, 0.0)).xyz,
        lobe.in_plane,
        TRACE_BELOW,
    );
    let reflected = lerp(sky, traced.color, traced.confidence);
    
    let crest = clamp(wp_input.world.y / max(waves.sea.x, 0.1), 0.0, 1.0);
    
    let glint = luminance_ceiling(
        soft_knee(sun_glitter(up, view, sun_direction, sun_radiance, variances, downwind), sun_intensity * GLITTER_KNEE)
            * glitter_glints(xz, pixel_area, glitter_density(up, view, sun_direction, variances, downwind), waves.wind.z),
        sun_intensity * GLINT_PEAK,
    );
    let direct = glint + crest_transmission(view, sun_direction, sun_radiance, surface.transmission.rgb, crest);

    
    let stretch = surface.foam.x * 2.0 + 1.0;
    let patterns = foam_patterns(foam_map, foam_sampler, surface.foam.z, xz, heading, stretch, sun_direction);
    let lace = patterns.pattern.r;
    let foam_size = foam_footprint(xz);
    let whitecaps = whitecap_foam(wp_sample_value.foam, wp_sample_value.fresh, wp_sample_value.foam_soft, wp_sample_value.whitecap_share, patterns, foam_size, xz);
    let sky_up = env_radiance(sky_atlas, sky_sampler, sky_env, normalize(float3(up.x, max(up.y, 0.0), up.z)), 1.0);
    let foam_light = foam_radiance(sky_up * contact.sky_share, sun_radiance, up, sun_direction, lit);
    
    let churned = churned_water(wake.foam, wake.young, patterns.pattern, patterns.blur);
    let aerated = aeration_with_wake(wp_sample_value.bubbles * (1.0 - whitecaps.averaged), wake.bubbles);
    let water = lerp(bubble_cloud(body, aerated, foam_light, absorption), reflected, aerated_reflectance(reflectance, aerated));
    var above = water + direct * beam;

    
    var windrows = windrow_opacity(surface.foam.y, patterns.lines, surface.foam.z, patterns.gather, lace, patterns.streaks,
        max(patterns.blur, patterns.streaks_blur), wp_sample_value.jacobian) * surface.surface_foam.a;
    
    
    if (CASCADES > 1) {
        let old = wp_sample(field_displacement, field_sampler, field_uv(xz, 1), 1).w;
        let wind = waves.wind.xy;
        let patches = value_noise(float2(dot(xz, wind) / STREAK_PATCH_ALONG, dot(xz, float2(-wind.y, wind.x)) / STREAK_PATCH_ACROSS), 907u);
        let gathered = old * smoothstep(0.25, 0.6, patches);
        
        var tear = 0.5;
        if (gathered > 1e-3) {
            let wind_frame = float2(dot(xz, wind) / STREAK_TEAR_STRETCH, dot(xz, float2(-wind.y, wind.x)));
            tear = foam_tear(wind_frame, foam_size.size);
        }
        let streaks = gale_streaks(gathered, patterns.streaks, lace, max(patterns.streaks_blur, patterns.blur), tear);
        windrows = max(windrows, streaks);
    }
    let white = billows(patterns.pattern.a, patterns.churn_sunward, lace, max(whitecaps.dense, churned.dense), patterns.blur,
        absorption);
    
    
    var shore_tear = 0.5;
    if (column < SHORE_DEPTH) {
        shore_tear = foam_tear(xz * SHORE_TEAR_SCALE, foam_size.size * SHORE_TEAR_SCALE);
    }
    let shore_thin = 1.0 - smoothstep(0.0, SHORE_DEPTH, column);
    
    
    let against_hull = smoothstep(0.03, 0.2, 1.0 - contact.sky_share) * SHORE_HULL;
    let shore_cover = shore_thin * shore_thin * SHORE_COVER * torn_cover(shore_tear) * (1.0 - against_hull);
    let shore = foam_share(shore_cover, lace, patterns.blur, SHORE_EDGE) * surface.shoreline_foam.a;
    above = foam_over(above, water, foam_light * surface.surface_foam.rgb * thin_foam(absorption), reflected, reflectance, windrows);
    above = foam_over(above, water, foam_light * surface.crest_foam.rgb * white, reflected, reflectance,
        max(whitecaps.opacity * surface.crest_foam.a, churned.opacity));
    
    let breakers = foam_share(wp_sample_value.breakers.x, lace, patterns.blur, SURF_EDGE) * surface.crest_foam.a;
    let breakers_white = billows(patterns.pattern.a, patterns.churn_sunward, lace, wp_sample_value.breakers.y, patterns.blur,
        absorption);
    above = foam_over(above, water, foam_light * surface.crest_foam.rgb * breakers_white, reflected, reflectance,
        breakers);
    above = foam_over(above, water, foam_light * surface.shoreline_foam.rgb * thin_foam(absorption), reflected, reflectance, shore);

#ifdef POINT_LIGHTS

    
    
    
    
    
    
    
    let lamp_count = point_light_count(surface.lights);
    if (lamp_count > 0u) {
        let windrow_cover = clamp(windrows, 0.0, 1.0);
        let crest_cover = clamp(max(max(whitecaps.opacity * surface.crest_foam.a, churned.opacity), breakers), 0.0, 1.0);
        let shore_cover = clamp(shore, 0.0, 1.0);
        let uncovered = (1.0 - windrow_cover) * (1.0 - crest_cover) * (1.0 - shore_cover);
        let water_share = 1.0 - aerated_reflectance(reflectance, aerated);
        let in_water = subsurface_reflectance(absorption, backscatter)
            * (1.0 - column_transmittance(attenuation, backscatter, column, view)) * (water_share * uncovered / REFRACTION_SQUARED);
        let foam_cover = (surface.surface_foam.rgb * (windrow_cover * (1.0 - crest_cover) * (1.0 - shore_cover))
            + surface.crest_foam.rgb * (white * crest_cover * (1.0 - shore_cover))
            + surface.shoreline_foam.rgb * shore_cover) * (1.0 - reflectance * FOAM_GLOSS);
        
        
        let least = select(surface.shadows.x > 0.5, max(LAMP_SEEN_LEAST, LAMP_SEEN_SHARE * dot(above, float3(0.2126, 0.7152, 0.0722))), 3.4e38);
        let shares = LightShares(float3(uncovered), in_water, foam_cover, least);
        var lamps = SeaLights(float3(0.0), float3(0.0), float3(0.0));
        let frame = light_frame(up, variances, downwind);
        let dither = light_dither(wp_input.clip.xy);
        for (var i = 0u; i < lamp_count; i++) {
            let lamp = sea_point_light(surface.lights.lights[i], frame, wp_input.world, up, view, variances, downwind,
                scene_depth, dither, shares);
            lamps.glint += lamp.glint;
            lamps.into_water += lamp.into_water;
            lamps.foam += lamp.foam;
        }
        above += soft_knee(lamps.glint, max(sun_intensity, LAMP_KNEE_FLOOR) * GLITTER_KNEE) * uncovered
            + lamps.into_water * in_water + lamps.foam * foam_cover;
    }

#endif

    
    
    
    let submerged = surface.pigment.w > 0.5 && wp_load(underwater_probe, int2(0, 0), 0).g > 0.0;
    
    
    
    let veil = exp(-spray_depth(camera.position.xyz, wp_input.world, float4(surface.weather.yzw, 0.0)));
    if (veil < 1.0) {
        above = lerp(spray_light(daylight * (1.0 / 3.141592653589793), sun_radiance * lit, view, sun_direction), above, veil);
    }
    var color = apply_fog(above, wp_input.world);
    if (!front && (submerged || wp_input.world.y > camera.position.y)) {
        color = underside(view, up, pigment, select(surface.water.absorption.w > 0.5, water_beam(optics), absorption), sun_direction, sky_env.light_color);
        
        
        
        
        let crest_cover = clamp(max(max(whitecaps.opacity * surface.crest_foam.a, churned.opacity), breakers), 0.0, 1.0);
        let afloat = 1.0 - (1.0 - crest_cover * FOAM_BELOW_DENSE) * (1.0 - clamp(max(windrows, shore), 0.0, 1.0) * FOAM_BELOW_THIN)
            * (1.0 - clamp(aerated, 0.0, 1.0) * FOAM_BELOW_BUBBLES);
        let glow = foam_light * lerp(float3(1.0), surface.transmission.rgb, FOAM_BELOW_TINT) * FOAM_BELOW_LIGHT;
        color = lerp(color, glow, afloat);
    }
    return float4(color, 1.0);
}




[shader("fragment")]
[[vk::location(0)]] float4 motion(VertexOut wp_input) : SV_Target0 {
    return motion_response(lerp(0.3, 1.0, smoothstep(0.0, 0.3, surface.weather.x)));
}

func wp_array_9ae7192ab7(a0: float4, a1: float4, a2: float4) -> float4[3] { var a: float4[3] = {a0, a1, a2}; return a; }
