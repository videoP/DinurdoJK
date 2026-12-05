// WP04 translated source fragment: vendor/blue-water-sea-and-sky/ocean/shaders/lake.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.











struct Lake {
    float4 offset;
    float4 wind;
    float4 mask;
    float4 land;
    float4 sea;
    float4 fresh_absorption;
    float4 fresh_backscatter;
    float4 salt_absorption;
    float4 salt_backscatter;
    float4 photo;
    float4 photo_haze;
};[[vk::binding(0, 1)]] ConstantBuffer<Lake> lake : register(b0, space1);
[[vk::binding(1, 1)]] Texture2D<float4> lake_mask : register(t1, space1);
[[vk::binding(2, 1)]] SamplerState mask_sampler : register(s2, space1);

[[vk::binding(3, 1)]] Texture2D<float4> scene_color : register(t3, space1);
[[vk::binding(4, 1)]] Texture2D<float> scene_depth : register(t4, space1);

[[vk::binding(5, 1)]] Texture2D<float4> cloud_map : register(t5, space1);
[[vk::binding(6, 1)]] SamplerState cloud_sampler : register(s6, space1);
[[vk::binding(7, 1)]] ConstantBuffer<CloudShadow> cloud_params : register(b7, space1);

[[vk::binding(8, 1)]] Texture2DArray<float4> photo_map : register(t8, space1);
[[vk::binding(9, 1)]] SamplerState photo_sampler : register(s9, space1);

[[vk::binding(0, 2)]] Texture2D<float4> sky_atlas : register(t0, space2);
[[vk::binding(1, 2)]] SamplerState sky_sampler : register(s1, space2);
[[vk::binding(2, 2)]] ConstantBuffer<SkyEnvironment> sky_env : register(b2, space2);

static const float PI = 3.141592653589793;

static const float GLITTER_KNEE = 0.25;

static const float GLINT_REACH = 40.0;





static const float MASK_NEAR = 0.30;
static const float MASK_FAR = 0.42;

static const float MASK_SOFT = 0.06;


static const float MASK_DEPTH = 3.0;


static const float COARSE_RISE = 10.0;
static const float COARSE_SHARE = 0.03;

static const float SHORE_FADE = 0.25;


static const float LAND_SLACK = 0.05;



static const float SEA_BED = 0.1;
static const float SEA_BED_COARSE = -3.0;


static const float PHOTO_TRUST = 0.85;
static const float PHOTO_BIAS = 2.0;
static const float3 PHOTO_GLARE = float3(0.010, 0.013, 0.020);

static const float RIPPLE_CALM = 0.6;

static const float RIPPLE_RESOLVED = 0.6;

static const float GUST_ALONG = 170.0;
static const float GUST_ACROSS = 90.0;
static const float GUST_DRIFT = 0.6;


static const uint SHADOW_QUALITY = 1u;

struct VertexIn {
    [[vk::location(0)]] float3 position : TEXCOORD0;
    [[vk::location(1)]] float4 lake : TEXCOORD1;
};struct VertexOut {
    float4 clip : SV_Position;
    [[vk::location(0)]] float3 world : TEXCOORD0;
    [[vk::location(1)]] float2 depth : TEXCOORD1;
    [[vk::location(2)]] float4 lake : TEXCOORD2;
};float mask_led(float distance) {
    let pixels_per_radian = camera.viewport.y / (2.0 * camera.tan_half_fov_y);
    let spacing = lake.land.y;
    let range = max(2.0 * spacing * pixels_per_radian / lake.land.z, 8.0 * spacing * 32.0);
    let land = max(lake.land.x, spacing * max(1.0, 2.0 * distance / range));
    return smoothstep(0.75, 1.5, land / lake.land.w);
}

[shader("vertex")]
VertexOut vertex(VertexIn wp_input) {
    let world = float3(wp_input.position.x + lake.offset.x, wp_input.position.y, wp_input.position.z + lake.offset.y);
    let drawn = curved(world);
    let to = drawn - camera.position;
    let distance = max(length(to), 1e-3);
    let share = mask_led(distance);
    
    
    
    let rise = max(abs(to.y) / distance, 0.02);
    let over = max(share * COARSE_RISE, lake.sea.x - wp_input.position.y);
    let pull = min(over / rise, select(lake.sea.x <= wp_input.position.y, COARSE_SHARE, 0.5) * distance);
    let pulled = camera.position + to * (1.0 - pull / distance);
    var wp_output: VertexOut = (VertexOut)0;
    wp_output.clip = mul(float4(pulled, 1.0), camera.view_projection);
    wp_output.world = world;
    wp_output.depth = float2(-(camera.view * float4(drawn, 1.0)).z, share);
    wp_output.lake = wp_input.lake;
    return wp_output;
}


float mask_at(float3 world) {
    let chart = world.xz - lake.offset.xy;
    return wp_sample_level(lake_mask, mask_sampler, (chart - lake.mask.xy) * lake.mask.zw, 0.0).r;
}


float contour(float share) {
    return lerp(MASK_NEAR, MASK_FAR, share);
}

struct Ripples {
    float2 slope;
    float unresolved;
};void wavelet(inout Ripples r, float2 xz, float footprint, float2 wind, float variance, float4 turn, float3 shape) {
    let heading = float2(wind.x * turn.x - wind.y * turn.y, wind.x * turn.y + wind.y * turn.x);
    let phase = turn.z * dot(heading, xz) - turn.w * camera.time + shape.y;
    let shown = 1.0 - smoothstep(0.1, 0.2, footprint / shape.x);
    let share = variance * RIPPLE_RESOLVED * shape.z;
    
    (r).slope += heading * (sqrt(2.0 * share) * cos(phase) * shown);
    (r).unresolved -= share * shown;
}




Ripples ripples(float2 xz, float footprint, float2 wind, float variance) {
    var r = Ripples(float2(0.0), variance);

#ifdef LAKE_HIGH

    wavelet(r, xz, footprint, wind, variance, float4(0.92866, 0.37092, 16.9816, 12.9208), float3(0.37, 0.0, 0.22));
    wavelet(r, xz, footprint, wind, variance, float4(0.86782, -0.49688, 8.8496, 9.3201), float3(0.71, 1.3, 0.24));
    wavelet(r, xz, footprint, wind, variance, float4(0.99281, 0.11971, 4.7963, 6.8600), float3(1.31, 2.9, 0.27));
    wavelet(r, xz, footprint, wind, variance, float4(0.89157, -0.45289, 2.5857, 5.0365), float3(2.43, 4.1, 0.27));

#else

    wavelet(r, xz, footprint, wind, variance, float4(0.95233, 0.30506, 10.1342, 9.9746), float3(0.62, 0.0, 0.5));
    wavelet(r, xz, footprint, wind, variance, float4(0.93590, -0.35227, 3.6744, 6.0041), float3(1.71, 2.1, 0.5));

#endif

    r.unresolved = max(r.unresolved, variance * 0.05);
    return r;
}


float gusts(float2 xz, float2 wind, float speed) {
    let along = dot(xz, wind) - speed * GUST_DRIFT * camera.time;
    let across = dot(xz, float2(-wind.y, wind.x));
    
    let turned = float2(along * 0.8 - across * 0.6, along * 0.6 + across * 0.8);
    let n = value_noise(turned / float2(GUST_ALONG, GUST_ACROSS), 911u);
    return lerp(0.45, 1.4, smoothstep(0.1, 0.9, n));
}


struct Behind {
    float in_front;
    float height;
    bool open;
};Behind behind_at(int2 pixel, float3 world, float view_z) {
    let depth = wp_load(scene_depth, pixel, 0);
    let ray = normalize(curved(world) - camera.position);
    let axis = max(-(camera.view * float4(ray, 0.0)).z, 1e-3);
    let behind_view = view_depth(depth);
    let drawn = camera.position + ray * (behind_view / axis);
    let across = drawn.xz - camera.position.xz;
    return Behind((behind_view - view_z) / axis, drawn.y + camera.curvature * dot(across, across), depth <= 0.0);
}



bool cut_away(float mask, float share, Behind behind, float steep) {
    let sea = !behind.open && behind.height < lerp(SEA_BED, SEA_BED_COARSE, share);
    let hidden = !behind.open && behind.in_front * steep < -(share * COARSE_RISE + LAND_SLACK);
    return mask <= contour(share) || sea || hidden;
}

[shader("fragment")]
[[vk::location(0)]] float4 fragment(VertexOut wp_input) : SV_Target0 {
    let world = wp_input.world;
    let share = wp_input.depth.y;
    let to_camera = camera.position - world;
    let distance = length(to_camera);
    let view = to_camera / distance;
    let steep = max(view.y, 0.02);
    
    let pixel = int2(wp_input.clip.xy);
    let behind = behind_at(pixel, world, wp_input.depth.x);
    let mask = mask_at(world);
    if (cut_away(mask, share, behind, steep)) {
        discard;
    }
    let salt = wp_input.lake.y;
    let wind = lake.wind.xy;
    let speed = lake.wind.z;
    
    let footprint = distance * 2.0 * camera.tan_half_fov_y * camera.viewport.w / sqrt(max(view.y, 0.05));
    
    let fetch = clamp(sqrt(wp_input.lake.x / 10000.0), 0.25, 1.0);
    let variance = (0.003 + 0.00512 * speed) * RIPPLE_CALM * fetch * gusts(world.xz, wind, speed);
    let rippled = ripples(world.xz, footprint, wind, variance);
    let up = normalize(float3(-rippled.slope.x, 1.0, -rippled.slope.y));
    let variances = wind_variances(rippled.unresolved, speed);

    
    let sun_direction = sky_env.light_direction;
    let sun_intensity = sky_env.light_intensity;
    let sun_radiance = sky_env.light_color * sun_intensity;
    let shadow = water_sun_shadow(world, min(uint(lake.wind.w), SHADOW_QUALITY))
        * cloud_shadow(cloud_map, cloud_sampler, cloud_params, world);
    let lit = lerp(1.0, shadow, clamp(sun_intensity / 2.0, 0.0, 1.0));
    let daylight = env_irradiance(sky_atlas, sky_sampler, sky_env, float3(0.0, 1.0, 0.0));

    
    
    let along = select(behind.open, 1.0e4, max(behind.in_front, 0.0));
    let cut = contour(share);
    let below = max(along * steep, share * MASK_DEPTH * smoothstep(cut, 1.0, mask));
    let column = below / steep;
    let bed = wp_load(scene_color, pixel, 0).rgb;

    
    let absorption = lerp(lake.fresh_absorption.rgb, lake.salt_absorption.rgb, salt);
    let backscatter = lerp(lake.fresh_backscatter.rgb, lake.salt_backscatter.rgb, salt);
    var deep = upwelling(subsurface_reflectance(absorption, backscatter), sun_direction, sun_radiance, daylight, lit);
    
    
    
    
    let chart = world.xz - lake.offset.xy;
    let photo_uv = (chart - lake.photo.xy) * lake.photo.z;
    let photo_inside = all(photo_uv > float2(0.0)) && all(photo_uv < float2(1.0));
    if (photo_inside && mask > 0.55 && lake.photo.w > 0.5) {
        let photo_level = max(log2(footprint * lake.photo.z * lake.photo_haze.w), 0.0) + PHOTO_BIAS;
        let photo = wp_sample_level(photo_map, photo_sampler, photo_uv, 0, photo_level);
        let photo_cover = photo.a * smoothstep(0.55, 1.0, mask) * PHOTO_TRUST;
        let reflectance_photo = max(photo.rgb / max(photo.a, 1e-3) - lake.photo_haze.rgb - PHOTO_GLARE, float3(0.0));
        let irradiance = sun_radiance * max(sun_direction.y, 0.0) * lit + daylight;
        deep = lerp(deep, reflectance_photo * irradiance * (REFRACTION_SQUARED / PI), photo_cover);
    }
    let body = water_body(bed, deep, column_transmittance(absorption, backscatter, column, view));

    
    
    
    let mirrored = reflect(-view, up);
    let spread = sqrt(variances.x + variances.y);
    let roughness = pmrem_roughness(2.0 * spread);
    let reflectance = mean_fresnel(dot(up, view), spread);
    let sky = env_radiance(sky_atlas, sky_sampler, sky_env, normalize(float3(mirrored.x, max(mirrored.y, 0.0), mirrored.z)),
        roughness);
    
    let half_vector = normalize(sun_direction + view);
    let facing = max(dot(half_vector, up), 1e-3);
    let needed = (1.0 - facing * facing) / (facing * facing);
    var glint = float3(0.0);
    if (needed < GLINT_REACH * (variances.x + variances.y) && sun_direction.y > -0.02) {
        glint = soft_knee(sun_glitter(up, view, sun_direction, sun_radiance, variances, wind), sun_intensity * GLITTER_KNEE);
    }
    var water = lerp(body, sky, reflectance) + glint * shadow;

#if(def LAKE_HIGH

    if (below < 0.09 && speed > 2.0)) {
        let lapping = smoothstep(2.0, 6.0, speed) * smoothstep(0.0, 0.02, below) * (1.0 - smoothstep(0.02, 0.09, below))
            * smoothstep(0.55, 0.8, value_noise(world.xz * 0.45, 913u));
        let foam_light = (daylight * (1.0 / PI) + sun_radiance * max(sun_direction.y, 0.0) * lit / PI) * 0.55;
        water = lerp(water, foam_light, lapping * 0.35);
    }

#endif


    if (lake.offset.z > 0.5) {
        water = aerial_apply(water, world);
    }
    
    
    
    let shore = lerp(smoothstep(0.0, SHORE_FADE, along * steep), 1.0, share);
    let edge = smoothstep(cut, cut + MASK_SOFT, mask);
    return float4(lerp(bed, water, min(shore, edge)), 1.0);
}



[shader("fragment")]
[[vk::location(0)]] float4 motion(VertexOut wp_input) : SV_Target0 {
    let world = wp_input.world;
    let steep = max(normalize(camera.position - world).y, 0.02);
    let behind = behind_at(int2(wp_input.clip.xy), world, wp_input.depth.x);
    if (cut_away(mask_at(world), wp_input.depth.y, behind, steep)) {
        discard;
    }
    return motion_response(0.3);
}


