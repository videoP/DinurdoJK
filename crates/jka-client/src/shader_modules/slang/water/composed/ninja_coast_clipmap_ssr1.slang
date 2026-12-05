// WP04 source candidate, offline assembled before translation.
// Live Ninja host+private material; reduced import footprint and reflection-step family need further verification
#include "../translated/wp04_compat.slang"








static const float wp_naval_ocean_spray_haze_PI = 3.141592653589793;

static const float wp_naval_ocean_spray_haze_SPRAY_ASYMMETRY = 0.75;

static const float wp_naval_ocean_spray_haze_SPRAY_SKY_SHARE = 0.55;



float wp_naval_ocean_spray_haze_spray_column(float y, float scale) {
    return select(y > 0.0, scale * (1.0 - exp(-y / scale)), y);
}



float wp_naval_ocean_spray_haze_spray_depth(float3 eye, float3 wp_point, float4 haze) {
    if (haze.x <= 0.0) {
        return 0.0;
    }
    let a = eye.y - haze.z;
    let b = wp_point.y - haze.z;
    let span = distance(eye, wp_point);
    let rise = b - a;
    if (abs(rise) < 1e-3) {
        return haze.x * span * select(a > 0.0, exp(-a / haze.y), 1.0);
    }
    return haze.x * span * (wp_naval_ocean_spray_haze_spray_column(b, haze.y) - wp_naval_ocean_spray_haze_spray_column(a, haze.y)) / rise;
}




float3 wp_naval_ocean_spray_haze_spray_light(float3 sky, float3 sun, float3 view, float3 sun_direction) {
    let g = wp_naval_ocean_spray_haze_SPRAY_ASYMMETRY;
    
    let cosine = dot(-sun_direction, view);
    let phase = (1.0 - g * g) / (4.0 * wp_naval_ocean_spray_haze_PI * pow(1.0 + g * g - 2.0 * g * cosine, 1.5));
    return sky * wp_naval_ocean_spray_haze_SPRAY_SKY_SHARE + sun * phase;
}








static const float wp_naval_ocean_rain_TAU = 6.283185307179586;

static const float wp_naval_ocean_rain_RAIN_SLOPE_VARIANCE = 0.02;

static const float wp_naval_ocean_rain_RESOLVED_SHARE = 0.6;

static const float wp_naval_ocean_rain_RING_SPEED = 0.24;

struct wp_naval_ocean_rain_RainSurface {
    float2 slope;
    float variance;
};float3 wp_naval_ocean_rain_rain_hash(float2 cell, float life, uint seed) {
    var v = uint3(asuint(int(cell.x)), asuint(int(cell.y)), asuint(int(life)) ^ seed);
    v = v * 1664525u + 1013904223u;
    v.x += v.y * v.z;
    v.y += v.z * v.x;
    v.z += v.x * v.y;
    v ^= v >> uint3(16u);
    v.x += v.y * v.z;
    v.y += v.z * v.x;
    v.z += v.x * v.y;
    return float3(v >> uint3(8u)) * (1.0 / 16777216.0);
}



float2 wp_naval_ocean_rain_rain_rings(float2 xz, float time, float landing, float cell, float life, float wavelength, float amplitude, uint seed) {
    let p = xz / cell;
    let base = floor(p);
    let k = wp_naval_ocean_rain_TAU / wavelength;
    
    let width = wavelength * 0.7;
    var slope = float2(0.0);
    for (var j = -1; j <= 1; j++) {
        for (var i = -1; i <= 1; i++) {
            let c = base + float2(float(i), float(j));
            let age = time / life + wp_naval_ocean_rain_rain_hash(c, 0.0, seed).x;
            let lived = floor(age);
            let h = wp_naval_ocean_rain_rain_hash(c, lived + 1.0, seed);
            if (h.z >= landing) {
                continue;
            }
            let t = age - lived;
            let d = xz - (c + 0.2 + 0.6 * h.xy) * cell;
            let r = length(d);
            let x = r - wp_naval_ocean_rain_RING_SPEED * life * t;
            let fade = (1.0 - t) * sqrt(1.0 - t);
            let envelope = exp(-(x * x) / (width * width)) * fade;
            let rise = amplitude * envelope * (k * cos(k * x) - 2.0 * x / (width * width) * sin(k * x));
            slope += d / max(r, 1e-4) * rise;
        }
    }
    return slope;
}



wp_naval_ocean_rain_RainSurface wp_naval_ocean_rain_rain_surface(float2 xz, float time, float rain, float footprint) {
    let amount = clamp(rain, 0.0, 1.0);
    let variance = wp_naval_ocean_rain_RAIN_SLOPE_VARIANCE * amount;
    
    let shown = 1.0 - smoothstep(0.02, 0.04, footprint);
    var slope = float2(0.0);
    if (amount > 0.0 && shown > 0.0) {
        
        let landing = min(0.15 + 0.7 * sqrt(amount), 0.85);
        let size = 0.7 + 0.3 * amount;
        
        slope = wp_naval_ocean_rain_rain_rings(xz, time, landing, 0.55, 1.2, 0.08, 0.0045 * size, 0x5eedu)
            + wp_naval_ocean_rain_rain_rings(xz, time + 0.37, landing, 0.32, 0.8, 0.04, 0.0022 * size, 0xd809u);
        slope *= shown;
    }
    return wp_naval_ocean_rain_RainSurface(slope, variance * (1.0 - shown * wp_naval_ocean_rain_RESOLVED_SHARE));
}

























static const float wp_naval_ocean_point_lights_INV_PI = 0.3183098861837907;

static const float wp_naval_ocean_point_lights_NEAREST = 1.0;


static const float wp_naval_ocean_point_lights_NO_GLINT = 40.0;


static const float wp_naval_ocean_point_lights_FAINT = 1e-3;


static const int wp_naval_ocean_point_lights_SEEN_STEPS = 16;
static const int wp_naval_ocean_point_lights_SEEN_BATCH = 4;


static const float wp_naval_ocean_point_lights_SEEN_RISE = 5.0;

static const float wp_naval_ocean_point_lights_SEEN_CLEARANCE = 4.0;

static const float wp_naval_ocean_point_lights_SEEN_BIAS = 0.5;



static const float wp_naval_ocean_point_lights_SEEN_DEPTH = 30.0;
static const float wp_naval_ocean_point_lights_SEEN_DEPTH_SHARE = 0.05;



struct wp_naval_ocean_point_lights_LightShares {
    float3 glint;
    float3 into_water;
    float3 foam;
    float least;
};struct wp_naval_ocean_point_lights_SeaLights {
    float3 glint;
    float3 into_water;
    float3 foam;
};struct wp_naval_ocean_point_lights_LightFrame {
    float3 along;
    float3 across;
    float2 inverse_spread;
};wp_naval_ocean_point_lights_LightFrame wp_naval_ocean_point_lights_light_frame(float3 normal, float2 variances, float2 wind) {
    let flat_wind = float3(wind.x, 0.0, wind.y);
    let along = normalize(flat_wind - normal * dot(normal, flat_wind));
    return wp_naval_ocean_point_lights_LightFrame(along, cross(normal, along), 1.0 / (variances + float2(wp_naval_ocean_reflection_SUN_DISC_VARIANCE)));
}



float wp_naval_ocean_point_lights_light_dither(float2 pixel) {
    let f = float(wp_naval_camera_camera.frame % 64u) * 5.588238;
    let p = floor(pixel) + float2(f, f);
    return frac(52.9829189 * frac(dot(p, float2(0.06711056, 0.00583715))));
}





bool wp_naval_ocean_point_lights_light_seen(Texture2D<float> depth, float3 world, float3 light, float dither) {
    let origin = (wp_naval_camera_camera.view * float4(wp_naval_camera_curved(world), 1.0)).xyz;
    let span = (wp_naval_camera_camera.view * float4(wp_naval_camera_curved(light + float3(0.0, wp_naval_ocean_point_lights_SEEN_RISE, 0.0)), 1.0)).xyz - origin;
    let length_total = length(span);
    if (length_total <= wp_naval_ocean_point_lights_SEEN_CLEARANCE) {
        return true;
    }
    
    var reach = 1.0 - wp_naval_ocean_point_lights_SEEN_CLEARANCE / length_total;
    let near = -wp_naval_camera_camera.near * 1.001;
    if (origin.z + span.z * reach > near) {
        reach = (near - origin.z) / span.z;
    }
    
    let clip_origin = mul(float4(origin, 1.0), wp_naval_camera_camera.projection);
    let clip_span = mul(float4(span, 0.0), wp_naval_camera_camera.projection) * reach;
    let size = float2(wp_dims(depth));
    
    for (var first = 0; first < wp_naval_ocean_point_lights_SEEN_STEPS; first += wp_naval_ocean_point_lights_SEEN_BATCH) {
        var alongs = float4(0.0);
        var depths = float4(0.0);
        for (var k = 0; k < wp_naval_ocean_point_lights_SEEN_BATCH; k++) {
            let place = (float(first + k) + dither) / float(wp_naval_ocean_point_lights_SEEN_STEPS);
            let t = 1.0 - place * place;
            let clip = clip_origin + clip_span * t;
            let ndc = clip.xy / clip.w;
            
            alongs[k] = select(abs(ndc.x) >= 1.0 || abs(ndc.y) >= 1.0, -1.0, -(origin.z + span.z * reach * t));
            let texel = clamp(int2(float2(ndc.x * 0.5 + 0.5, ndc.y * -0.5 + 0.5) * size), int2(0),
                int2(size) - int2(1));
            depths[k] = wp_load(depth, texel, 0);
        }
        for (var k = 0; k < wp_naval_ocean_point_lights_SEEN_BATCH; k++) {
            let scene = wp_naval_camera_camera.near * wp_naval_camera_camera.far / (depths[k] * (wp_naval_camera_camera.far - wp_naval_camera_camera.near) + wp_naval_camera_camera.near);
            let behind = alongs[k] - scene;
            if (scene < wp_naval_camera_camera.far * 0.999 && behind > wp_naval_ocean_point_lights_SEEN_BIAS && behind < max(wp_naval_ocean_point_lights_SEEN_DEPTH, alongs[k] * wp_naval_ocean_point_lights_SEEN_DEPTH_SHARE)) {
                return false;
            }
        }
    }
    return true;
}




wp_naval_ocean_point_lights_SeaLights wp_naval_ocean_point_lights_sea_point_light(wp_naval_lights_PointLight light, wp_naval_ocean_point_lights_LightFrame frame, float3 world, float3 normal, float3 view, float2 variances, float2 wind, Texture2D<float> depth, float dither, wp_naval_ocean_point_lights_LightShares shares) {
    var wp_out = wp_naval_ocean_point_lights_SeaLights(float3(0.0), float3(0.0), float3(0.0));
    let to_light = light.position.xyz - world;
    let squared = max(dot(to_light, to_light), wp_naval_ocean_point_lights_NEAREST * wp_naval_ocean_point_lights_NEAREST);
    let inverse_distance = rsqrt(squared);
    let direction = to_light * inverse_distance;
    if (direction.y <= 0.0) {
        return wp_out;
    }
    var irradiance = light.color.rgb * (inverse_distance * inverse_distance);
    if (dot(light.cone.xyz, light.cone.xyz) > 0.5) {
        let inner = lerp(light.cone.w, 1.0, 0.15);
        irradiance *= smoothstep(light.cone.w, inner, dot(light.cone.xyz, -direction));
        if (light.position.w > 0.0) {
            let ratio = sqrt(squared) / light.position.w;
            let window = clamp(1.0 - ratio * ratio * ratio * ratio, 0.0, 1.0);
            irradiance *= window * window;
        }
    }
    if (dot(irradiance, float3(0.2126, 0.7152, 0.0722)) > wp_naval_ocean_point_lights_FAINT) {
        wp_out.into_water = irradiance * (direction.y * (1.0 - wp_naval_ocean_reflection_schlick(direction.y)));
        let facing = max((dot(normal, direction) + wp_naval_ocean_foam_FOAM_WRAP) / (1.0 + wp_naval_ocean_foam_FOAM_WRAP), 0.0);
        wp_out.foam = irradiance * (facing * (wp_naval_ocean_foam_FOAM_SUN * wp_naval_ocean_point_lights_INV_PI) * wp_naval_ocean_foam_FOAM_ALBEDO);
    }
    
    
    let halfway = direction + view;
    let rise = max(dot(normal, halfway), 1e-6);
    let slope_along = dot(halfway, frame.along) / rise;
    let slope_across = dot(halfway, frame.across) / rise;
    let deviations = slope_along * slope_along * frame.inverse_spread.x
        + slope_across * slope_across * frame.inverse_spread.y;
    if (deviations <= wp_naval_ocean_point_lights_NO_GLINT) {
        let spread = variances + float2(wp_naval_ocean_reflection_SUN_DISC_VARIANCE);
        let half_vector = normalize(halfway);
        let cosine = max(dot(normal, half_vector), 1e-3);
        let to_view = dot(normal, view);
        let to_light_facing = dot(normal, direction);
        let view_heading = normalize(float2(view.x, view.z) + float2(1e-6, 0.0));
        let light_heading = normalize(float2(direction.x, direction.z) + float2(1e-6, 0.0));
        let masking = 1.0 / (1.0 + wp_naval_ocean_reflection_beckmann_lambda(to_view, wp_naval_ocean_reflection_azimuth_variance(spread, wind, view_heading))
            + wp_naval_ocean_reflection_beckmann_lambda(to_light_facing, wp_naval_ocean_reflection_azimuth_variance(spread, wind, light_heading)));
        let above = smoothstep(0.0, 0.02, to_light_facing) * smoothstep(-0.02, 0.03, direction.y);
        let cosine2 = cosine * cosine;
        let density = exp(deviations * -0.5) / (sqrt(spread.x * spread.y) * 2.0 * wp_naval_ocean_reflection_PI);
        wp_out.glint = irradiance * (wp_naval_ocean_reflection_schlick(dot(view, half_vector)) * density * masking * above
            / (max(to_view, 0.01) * (cosine2 * cosine2) * 4.0));
    }
    let shown = wp_out.glint * shares.glint + wp_out.into_water * shares.into_water + wp_out.foam * shares.foam;
    if (dot(shown, float3(0.2126, 0.7152, 0.0722)) > shares.least && !wp_naval_ocean_point_lights_light_seen(depth, world, light.position.xyz, dither)) {
        return wp_naval_ocean_point_lights_SeaLights(float3(0.0), float3(0.0), float3(0.0));
    }
    return wp_out;
}













struct wp_naval_lights_PointLight {
    float4 position;
    float4 color;
    float4 cone;
};struct wp_naval_lights_PointLights {
    uint4 count;
    wp_naval_lights_PointLight lights[8];
};struct wp_naval_lights_SceneFog {
    float4 color;
    float4 params;
};struct wp_naval_lights_LightSample {
    float3 direction;
    float3 radiance;
};float wp_naval_lights_distance_attenuation(float distance, float cutoff, float decay) {
    let falloff = 1.0 / max(pow(distance, decay), 0.01);
    if (cutoff > 0.0) {
        let ratio = distance / cutoff;
        let window = clamp(1.0 - ratio * ratio * ratio * ratio, 0.0, 1.0);
        return falloff * window * window;
    }
    return falloff;
}


wp_naval_lights_LightSample wp_naval_lights_point_light_at(wp_naval_lights_PointLight light, float3 world) {
    let to_light = light.position.xyz - world;
    let distance = length(to_light);
    var wp_out: wp_naval_lights_LightSample = (wp_naval_lights_LightSample)0;
    wp_out.direction = to_light / max(distance, 1e-4);
    wp_out.radiance = light.color.rgb * wp_naval_lights_distance_attenuation(distance, light.position.w, light.color.w);
    if (dot(light.cone.xyz, light.cone.xyz) > 0.5) {
        let inner = lerp(light.cone.w, 1.0, 0.15);
        wp_out.radiance *= smoothstep(light.cone.w, inner, dot(light.cone.xyz, -wp_out.direction));
    }
    return wp_out;
}


uint wp_naval_lights_point_light_count(wp_naval_lights_PointLights lights) {
    return min(lights.count.x, 8u);
}









static const float wp_naval_aerial_volume_AERIAL_SLICES = 32.0;
static const float wp_naval_aerial_volume_AERIAL_NEAR = 20.0;
static const float wp_naval_aerial_volume_AERIAL_FAR = 450000.0;



struct wp_naval_aerial_volume_AerialSample {
    float3 inscatter;
    float3 transmittance;
};float wp_naval_aerial_volume_aerial_slice_distance(float k) {
    return wp_naval_aerial_volume_AERIAL_NEAR * pow(wp_naval_aerial_volume_AERIAL_FAR / wp_naval_aerial_volume_AERIAL_NEAR, k / (wp_naval_aerial_volume_AERIAL_SLICES - 1.0));
}



float wp_naval_aerial_volume_aerial_slice_of(float distance) {
    let k = log(max(distance, wp_naval_aerial_volume_AERIAL_NEAR) / wp_naval_aerial_volume_AERIAL_NEAR) / log(wp_naval_aerial_volume_AERIAL_FAR / wp_naval_aerial_volume_AERIAL_NEAR) * (wp_naval_aerial_volume_AERIAL_SLICES - 1.0);
    return clamp(k, 0.0, wp_naval_aerial_volume_AERIAL_SLICES - 1.0);
}


float wp_naval_aerial_volume_aerial_near_share(float distance) {
    return clamp(distance / wp_naval_aerial_volume_AERIAL_NEAR, 0.0, 1.0);
}


wp_naval_aerial_volume_AerialSample wp_naval_aerial_volume_aerial_sample(Texture3D<float4> volume, SamplerState volume_sampler, float2 uv, float distance) {
    let at = clamp(uv, float2(0.0), float2(1.0));
    let k = wp_naval_aerial_volume_aerial_slice_of(distance);
    let layers = 2.0 * wp_naval_aerial_volume_AERIAL_SLICES;
    let share = wp_naval_aerial_volume_aerial_near_share(distance);
    var air: wp_naval_aerial_volume_AerialSample = (wp_naval_aerial_volume_AerialSample)0;
    air.inscatter = wp_sample_level(volume, volume_sampler, float3(at, (k + 0.5) / layers), 0.0).rgb * share;
    let opacity = wp_sample_level(volume, volume_sampler, float3(at, (wp_naval_aerial_volume_AERIAL_SLICES + k + 0.5) / layers), 0.0).rgb;
    air.transmittance = 1.0 - opacity * share;
    return air;
}



















[[vk::binding(6, 0)]] Texture3D<float4> wp_naval_aerial_aerial_volume : register(t6, space0);
[[vk::binding(7, 0)]] SamplerState wp_naval_aerial_aerial_sampler : register(s7, space0);


wp_naval_aerial_volume_AerialSample wp_naval_aerial_aerial_at(float3 world) {
    let clip = wp_naval_camera_world_to_clip(world);
    let ndc = clip.xy / max(clip.w, 1e-6);
    let uv = float2(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
    return wp_naval_aerial_volume_aerial_sample(wp_naval_aerial_aerial_volume, wp_naval_aerial_aerial_sampler, uv, distance(world, wp_naval_camera_camera.position));
}


float3 wp_naval_aerial_aerial_apply(float3 color, float3 world) {
    let air = wp_naval_aerial_aerial_at(world);
    return color * air.transmittance + air.inscatter;
}



float3 wp_naval_aerial_aerial_apply_additive(float3 color, float3 world) {
    return color * wp_naval_aerial_aerial_at(world).transmittance;
}







static const float wp_naval_ocean_underwater_ray_REFRACTION = 1.333;

static const float wp_naval_ocean_underwater_ray_FORWARD = 0.55;

static const float wp_naval_ocean_underwater_ray_SUNLIT = 0.45;




float3 wp_naval_ocean_underwater_ray_water_light(float3 view, float3 pigment, float3 sun_direction, float3 sun_color) {
    let bent = float3(sun_direction.x, 0.0, sun_direction.z) / wp_naval_ocean_underwater_ray_REFRACTION;
    let sun_in_water = float3(bent.x, sqrt(max(1.0 - dot(bent, bent), 0.0)), bent.z);
    let g2 = wp_naval_ocean_underwater_ray_FORWARD * wp_naval_ocean_underwater_ray_FORWARD;
    let lobe = (1.0 - g2) / pow(1.0 + g2 - dot(view, sun_in_water) * 2.0 * wp_naval_ocean_underwater_ray_FORWARD, 1.5);
    let tint = sun_color / max(max(sun_color.r, max(sun_color.g, sun_color.b)), 1e-3);
    let daylight = smoothstep(-0.05, 0.25, sun_direction.y) * wp_naval_ocean_underwater_ray_SUNLIT;
    return pigment * (tint * lobe * daylight + 1.0);
}



static const float wp_naval_ocean_underwater_ray_WATER_SCATTERING = 0.07;




float3 wp_naval_ocean_underwater_ray_diffuse_attenuation(float3 beam) {
    return max(beam - float3(wp_naval_ocean_underwater_ray_WATER_SCATTERING), beam * 0.2);
}







float3 wp_naval_ocean_underwater_ray_water_path_light(float3 view, float depth, float distance, float3 pigment, float3 beam, float3 sun_direction, float3 sun_color) {
    let diffuse = wp_naval_ocean_underwater_ray_diffuse_attenuation(beam);
    let rate = max(beam - diffuse * view.y, float3(1e-4));
    let optical = max(rate * distance, float3(1e-4));
    let path = (1.0 - exp(-optical)) / optical * beam * distance;
    return wp_naval_ocean_underwater_ray_water_light(view, pigment, sun_direction, sun_color) * exp(-diffuse * max(depth, 0.0)) * path;
}


struct wp_naval_ocean_underwater_ray_ScreenRay {
    float3 view;
    float3 world;
    float3 start;
    float to_near;
};wp_naval_ocean_underwater_ray_ScreenRay wp_naval_ocean_underwater_ray_screen_ray(float2 uv, float4x4 inverse_projection, float4x4 camera_world, float near) {
    
    let on_ray = mul(float4(uv.x * 2.0 - 1.0, uv.y * -2.0 + 1.0, 0.5, 1.0), inverse_projection);
    let view_ray = normalize(on_ray.xyz / on_ray.w);
    let world = normalize((mul(float4(view_ray, 0.0), camera_world)).xyz);
    let to_near = near / -view_ray.z;
    let start = (mul(float4(view_ray * to_near, 1.0), camera_world)).xyz;
    return wp_naval_ocean_underwater_ray_ScreenRay(view_ray, world, start, to_near);
}












static const float wp_naval_ocean_foam_PI = 3.141592653589793;
static const float wp_naval_ocean_foam_FOAM_TEXELS = 256.0;
static const float wp_naval_ocean_foam_FOAM_ANISOTROPY = 8.0;

static const float wp_naval_ocean_foam_FOAM_TILE = 40.0;
static const float wp_naval_ocean_foam_STREAK_SCALE = 0.5;
static const float wp_naval_ocean_foam_STREAK_STRETCH = 2.5;

static const float wp_naval_ocean_foam_BAND_NEAR = 4.0;
static const float wp_naval_ocean_foam_BAND_FAR = 6.3922453019264;
static const float wp_naval_ocean_foam_BAND_STRETCH = 2.0;
static const float wp_naval_ocean_foam_BAND_WARP_CELL = 600.0;
static const float wp_naval_ocean_foam_BAND_WARP_ALONG = 100.0;
static const float wp_naval_ocean_foam_BAND_WARP_ACROSS = 80.0;
static const float wp_naval_ocean_foam_WINDROW_GATHER = 0.35;
static const float wp_naval_ocean_foam_WINDROW_PEAK = 0.4;
static const float wp_naval_ocean_foam_WINDROW_STREAKING = 0.3;
static const float wp_naval_ocean_foam_WINDROW_EDGE = 0.35;
static const float wp_naval_ocean_foam_RESIDUE_EDGE = 0.35;

static const float wp_naval_ocean_foam_DETAIL_SCALE = 4.7;
static const float wp_naval_ocean_foam_DETAIL_TURN = 1.1;
static const float wp_naval_ocean_foam_DETAIL_GAIN = 0.3;
static const float wp_naval_ocean_foam_FOAM_BLUR_START = 4.0;
static const float wp_naval_ocean_foam_FOAM_BLUR_END = 24.0;


static const float wp_naval_ocean_foam_FOAM_ALBEDO = 0.7;
static const float wp_naval_ocean_foam_FOAM_WRAP = 0.5;
static const float wp_naval_ocean_foam_FOAM_SUN = 0.55;
static const float wp_naval_ocean_foam_FOAM_GLOSS = 0.5;


static const float wp_naval_ocean_foam_CORE_START = 0.45;
static const float wp_naval_ocean_foam_CORE_FULL = 1.4;
static const float wp_naval_ocean_foam_CORE_COVER = 0.8;
static const float wp_naval_ocean_foam_CORE_EDGE = 0.2;

static const float wp_naval_ocean_foam_CORE_TORN = 0.45;

static const float wp_naval_ocean_foam_CORE_THIN = 0.4;
static const float wp_naval_ocean_foam_PATCH_GONE = 0.01;
static const float wp_naval_ocean_foam_PATCH_SOFT = 0.5;
static const float wp_naval_ocean_foam_PATCH_FULL = 0.35;
static const float wp_naval_ocean_foam_RESIDUE_SPARSE = 0.22;
static const float wp_naval_ocean_foam_RESIDUE_COVER = 0.62;
static const float wp_naval_ocean_foam_RESIDUE_FAINT = 0.15;
static const float wp_naval_ocean_foam_RESIDUE_DENSE = 0.6;



static const float wp_naval_ocean_foam_THIN_FOAM_PATH = 1.4;
static const float wp_naval_ocean_foam_THIN_FOAM_TINT = 0.75;
static const float wp_naval_ocean_foam_RESIDUE_STREAKING = 0.55;
static const float wp_naval_ocean_foam_RESIDUE_DIM = 0.7;
static const float wp_naval_ocean_foam_DENSE_OPACITY = 0.97;
static const float wp_naval_ocean_foam_THIN_OPACITY = 0.08;
static const float wp_naval_ocean_foam_THIN_LOW = 0.16;
static const float wp_naval_ocean_foam_THIN_HIGH = 0.3;
static const float wp_naval_ocean_foam_CREASE_LIGHT = 0.62;
static const float wp_naval_ocean_foam_CREASE_LOW = 0.3;
static const float wp_naval_ocean_foam_CREASE_HIGH = 0.8;
static const float wp_naval_ocean_foam_EMBOSS_GAIN = 1.5;
static const float wp_naval_ocean_foam_EMBOSS_METRES = 0.3;
static const float wp_naval_ocean_foam_FLECK_START = 1.5;
static const float wp_naval_ocean_foam_FLECK_END = 4.0;
static const float wp_naval_ocean_foam_FAR_START = 8.0;
static const float wp_naval_ocean_foam_FAR_END = 20.0;
static const float wp_naval_ocean_foam_WHITECAP_DEPTH = 3.0;

static const float wp_naval_ocean_foam_WHITECAP_FACE = 0.4;
static const float wp_naval_ocean_foam_WHITECAP_LENGTH = 8.0;
static const float wp_naval_ocean_foam_LINE_START = 20.0;
static const float wp_naval_ocean_foam_LINE_END = 60.0;
static const float wp_naval_ocean_foam_AREA_OPACITY = 0.26;
static const float wp_naval_ocean_foam_GATHERED_LEAST = 0.3;
static const float wp_naval_ocean_foam_GATHERED_MOST = 2.2;
static const float wp_naval_ocean_foam_GATHERED_MEAN = 1.12;
static const float wp_naval_ocean_foam_BUBBLE_START = 0.12;
static const float wp_naval_ocean_foam_BUBBLE_FULL = 0.7;
static const float wp_naval_ocean_foam_WHITECAP_BUBBLES = 0.2;
static const float wp_naval_ocean_foam_BUBBLE_STRENGTH = 0.6;
static const float wp_naval_ocean_foam_BUBBLE_ALBEDO = 0.42;
static const float wp_naval_ocean_foam_BUBBLE_PATH = 2.6;
static const float wp_naval_ocean_foam_AERATED_MATTE = 0.6;
static const float wp_naval_ocean_foam_WAKE_BUBBLES = 0.6;

static const float wp_naval_ocean_foam_CHURN_START = 0.0;
static const float wp_naval_ocean_foam_CHURN_FULL = 1.0;
static const float wp_naval_ocean_foam_CHURN_EDGE = 0.3;

static const float wp_naval_ocean_foam_CHURN_DENSE_COVER = 0.78;

static const float wp_naval_ocean_foam_CHURN_LACE_COVER = 0.62;
static const float wp_naval_ocean_foam_CHURN_LACE_OPACITY = 0.55;

static const float wp_naval_ocean_foam_CHURN_THIN = 0.4;

static const float wp_naval_ocean_foam_DENSE_MEAN = 0.08 + (0.97 - 0.08) * (1.0 - 0.3 + (0.3 - 0.16) / 2.0);
static const float wp_naval_ocean_foam_BILLOW_MEAN = wp_naval_ocean_foam_CREASE_LIGHT + (1.0 - wp_naval_ocean_foam_CREASE_LIGHT) * (1.0 - wp_naval_ocean_foam_CREASE_HIGH + (wp_naval_ocean_foam_CREASE_HIGH - wp_naval_ocean_foam_CREASE_LOW) / 2.0);


float2 wp_naval_ocean_foam_foam_layout(float2 xz, float wind, float stretch, float tile) {
    let along = float2(cos(wind), sin(wind));
    return float2(dot(xz, along) / stretch, dot(xz, float2(-along.y, along.x))) / tile;
}


float2 wp_naval_ocean_foam_sunward(float3 sun, float wind, float stretch, float metres, float tile) {
    let along = float2(cos(wind), sin(wind));
    let offset = sun.xz * metres;
    return float2(dot(offset, along) / stretch, dot(offset, float2(-along.y, along.x))) / tile;
}


float wp_naval_ocean_foam_foam_blur(float2 uv) {
    let across = length(ddx(uv)) * wp_naval_ocean_foam_FOAM_TEXELS;
    let down = length(ddy(uv)) * wp_naval_ocean_foam_FOAM_TEXELS;
    let minor = min(across, down);
    let major = max(across, down);
    let resolved = max(minor, major / wp_naval_ocean_foam_FOAM_ANISOTROPY);
    let averaged = sqrt(max(minor, wp_naval_ocean_foam_FOAM_BLUR_START) * major);
    return smoothstep(wp_naval_ocean_foam_FOAM_BLUR_START, wp_naval_ocean_foam_FOAM_BLUR_END, max(resolved, averaged));
}

struct wp_naval_ocean_foam_FoamFootprint {
    float size;
    float along;
    float across;
};wp_naval_ocean_foam_FoamFootprint wp_naval_ocean_foam_foam_footprint(float2 xz) {
    let across = length(ddx(xz));
    let down = length(ddy(xz));
    return wp_naval_ocean_foam_FoamFootprint(max(min(across, down), max(across, down) / 4.0), max(across, down), min(across, down));
}

struct wp_naval_ocean_foam_FoamPatterns {
    float4 pattern;
    float blur;
    float streaks;
    float streaks_blur;
    float lines;
    float gather;
    float4 coarse;
    float coarse_blur;
    float churn_sunward;
};wp_naval_ocean_foam_FoamPatterns wp_naval_ocean_foam_foam_patterns(Texture2D<float4> map, SamplerState map_sampler, float streak_mean, float2 xz, float wind, float stretch, float3 sun) {
    let uv = wp_naval_ocean_foam_foam_layout(xz, wind, stretch, wp_naval_ocean_foam_FOAM_TILE);
    let streak_uv = wp_naval_ocean_foam_foam_layout(xz, wind, stretch * wp_naval_ocean_foam_STREAK_STRETCH, wp_naval_ocean_foam_FOAM_TILE * wp_naval_ocean_foam_STREAK_SCALE);
    let along = float2(cos(wind), sin(wind));
    let cell = xz / wp_naval_ocean_foam_BAND_WARP_CELL;
    let bands_at = xz + along * ((wp_naval_ocean_noise_value_noise(cell, 1u) - 0.5) * (2.0 * wp_naval_ocean_foam_BAND_WARP_ALONG))
        + float2(-along.y, along.x) * ((wp_naval_ocean_noise_value_noise(cell, 2u) - 0.5) * (2.0 * wp_naval_ocean_foam_BAND_WARP_ACROSS));
    let near_uv = wp_naval_ocean_foam_foam_layout(bands_at, wind, stretch * wp_naval_ocean_foam_BAND_STRETCH, wp_naval_ocean_foam_FOAM_TILE * wp_naval_ocean_foam_BAND_NEAR);
    let far_uv = wp_naval_ocean_foam_foam_layout(bands_at, wind, stretch * wp_naval_ocean_foam_BAND_STRETCH, wp_naval_ocean_foam_FOAM_TILE * wp_naval_ocean_foam_BAND_FAR);
    let near_bands = wp_sample(map, map_sampler, near_uv);
    let far_bands = wp_sample(map, map_sampler, far_uv);
    let coarse_blur = wp_naval_ocean_foam_foam_blur(near_uv);
    let churn_uv = uv + wp_naval_ocean_foam_sunward(sun, wind, stretch, wp_naval_ocean_foam_EMBOSS_METRES, wp_naval_ocean_foam_FOAM_TILE);
    
    
    let detail_uv = wp_naval_ocean_foam_foam_layout(xz, wind + wp_naval_ocean_foam_DETAIL_TURN, stretch, wp_naval_ocean_foam_FOAM_TILE / wp_naval_ocean_foam_DETAIL_SCALE);
    let fray = (wp_sample(map, map_sampler, detail_uv).r - 0.5) * wp_naval_ocean_foam_DETAIL_GAIN * (1.0 - wp_naval_ocean_foam_foam_blur(detail_uv));
    var lace = wp_sample(map, map_sampler, uv);
    lace.r = clamp(lace.r + fray, 0.0, 1.0);
    return wp_naval_ocean_foam_FoamPatterns(
        lace,
        wp_naval_ocean_foam_foam_blur(uv),
        clamp(wp_sample(map, map_sampler, streak_uv).r + fray, 0.0, 1.0),
        wp_naval_ocean_foam_foam_blur(streak_uv),
        lerp(near_bands.b, streak_mean, coarse_blur),
        lerp((near_bands.g + far_bands.g) * 0.5, 0.5, coarse_blur),
        near_bands,
        coarse_blur,
        wp_sample(map, map_sampler, churn_uv).a,
    );
}


float wp_naval_ocean_foam_foam_opacity(float coverage, float pattern, float blur, float edge) {
    let share = clamp(coverage, 0.0, 1.0);
    let threshold = lerp(1.0 + edge, -edge, share);
    return lerp(smoothstep(threshold - edge, threshold + edge, pattern), share, blur);
}


float wp_naval_ocean_foam_foam_share(float coverage, float pattern, float blur, float edge) {
    let share = clamp(coverage, 0.0, 1.0);
    let threshold = 1.0 - share;
    let width = max(min(edge, min(share, threshold)), 1e-4);
    return lerp(smoothstep(threshold - width, threshold + width, pattern), share, blur) * smoothstep(0.0, 1e-3, share);
}

float wp_naval_ocean_foam_swayed(float amount, float4 pattern, float blur) {
    let sway = lerp(0.6, 1.4, pattern.g) * lerp(0.55, 1.45, pattern.a);
    return amount * lerp(sway, 1.0, blur);
}




static const float3 wp_naval_ocean_foam_TEAR_CELLS = float3(9.0, 3.7, 1.5);
static const float3 wp_naval_ocean_foam_TEAR_WEIGHTS = float3(0.5, 0.32, 0.18);

static const float wp_naval_ocean_foam_TEAR_GAIN = 2.6;

float wp_naval_ocean_foam_foam_tear(float2 xz, float size) {
    let turned = float2(xz.x * 0.8 - xz.y * 0.6, xz.x * 0.6 + xz.y * 0.8);
    let shown = float3(1.0) - smoothstep(wp_naval_ocean_foam_TEAR_CELLS * 0.25, wp_naval_ocean_foam_TEAR_CELLS * 0.6, float3(size));
    let octaves = float3(
        wp_naval_ocean_noise_value_noise(xz / wp_naval_ocean_foam_TEAR_CELLS.x, 611u),
        wp_naval_ocean_noise_value_noise(turned / wp_naval_ocean_foam_TEAR_CELLS.y + 17.0, 612u),
        wp_naval_ocean_noise_value_noise(xz.yx / wp_naval_ocean_foam_TEAR_CELLS.z + 41.0, 613u),
    );
    return dot(lerp(float3(0.5), octaves, shown), wp_naval_ocean_foam_TEAR_WEIGHTS) / dot(wp_naval_ocean_foam_TEAR_WEIGHTS, float3(1.0));
}


float wp_naval_ocean_foam_torn_amount(float tear) {
    return max(1.0 + (tear - 0.5) * wp_naval_ocean_foam_TEAR_GAIN, 0.0);
}


float wp_naval_ocean_foam_torn_cover(float tear) {
    return smoothstep(0.25, 0.6, tear) * 1.4;
}

float wp_naval_ocean_foam_whitecap_patch(float amount) {
    return smoothstep(wp_naval_ocean_foam_PATCH_GONE, wp_naval_ocean_foam_PATCH_FULL, amount);
}

float wp_naval_ocean_foam_dense_opacity(float churn, float blur) {
    return lerp(lerp(wp_naval_ocean_foam_THIN_OPACITY, wp_naval_ocean_foam_DENSE_OPACITY, smoothstep(wp_naval_ocean_foam_THIN_LOW, wp_naval_ocean_foam_THIN_HIGH, churn)), wp_naval_ocean_foam_DENSE_MEAN, blur);
}

struct wp_naval_ocean_foam_Whitecap {
    float opacity;
    float dense;
    float averaged;
};wp_naval_ocean_foam_Whitecap wp_naval_ocean_foam_whitecap_foam(float amount, float fresh, float soft, float share, wp_naval_ocean_foam_FoamPatterns patterns, wp_naval_ocean_foam_FoamFootprint footprint, float2 xz) {
    
    
    let covered = min(1.0, wp_naval_ocean_foam_WHITECAP_DEPTH / max(footprint.along, 1e-3));
    let standing = max(covered, min(1.0, wp_naval_ocean_foam_WHITECAP_FACE / max(footprint.across, 1e-3)));
    
    
    let to_mean = smoothstep(wp_naval_ocean_foam_FLECK_START, wp_naval_ocean_foam_FLECK_END, footprint.size);
    let to_coarse = patterns.blur;
    
    
    let in_patch = lerp(amount, soft, wp_naval_ocean_foam_PATCH_SOFT * to_coarse) / covered;
    let in_core = fresh / covered;
    let pattern = lerp(patterns.pattern, patterns.coarse, to_coarse);
    let blur = lerp(patterns.blur, patterns.coarse_blur, to_coarse);
    
    var tear = 0.5;
    if (max(in_patch, in_core) > 1e-4) {
        tear = lerp(0.5, wp_naval_ocean_foam_foam_tear(xz, footprint.size), to_coarse);
    }
    let core = smoothstep(wp_naval_ocean_foam_CORE_START, wp_naval_ocean_foam_CORE_FULL, wp_naval_ocean_foam_swayed(in_core, pattern, blur) * wp_naval_ocean_foam_torn_amount(tear));
    let patch_share = wp_naval_ocean_foam_whitecap_patch(wp_naval_ocean_foam_swayed(in_patch, pattern, blur) * wp_naval_ocean_foam_torn_amount(tear));
    let torn = lerp(pattern.r, pattern.a, wp_naval_ocean_foam_CORE_TORN);
    let core_opacity = wp_naval_ocean_foam_foam_share(core * wp_naval_ocean_foam_CORE_COVER, torn, blur, wp_naval_ocean_foam_CORE_EDGE)
        * lerp(wp_naval_ocean_foam_CORE_THIN, wp_naval_ocean_foam_dense_opacity(pattern.a, blur), core * core);
    
    let lace = lerp(pattern.r, patterns.streaks, (1.0 - patch_share) * wp_naval_ocean_foam_RESIDUE_STREAKING * (1.0 - to_coarse));
    let residue = wp_naval_ocean_foam_foam_share(lerp(wp_naval_ocean_foam_RESIDUE_SPARSE, wp_naval_ocean_foam_RESIDUE_COVER, patch_share) * sqrt(patch_share) * wp_naval_ocean_foam_torn_cover(tear), lace,
        max(blur, lerp(patterns.streaks_blur, blur, to_coarse)), wp_naval_ocean_foam_RESIDUE_EDGE) * lerp(wp_naval_ocean_foam_RESIDUE_FAINT, wp_naval_ocean_foam_RESIDUE_DENSE, patch_share);
    let drawn = max(core_opacity * standing, residue * covered);
    
    let rows = wp_naval_ocean_foam_WHITECAP_DEPTH / max(footprint.along, 1e-4);
    let line_length = wp_naval_ocean_foam_WHITECAP_LENGTH / max(footprint.across, 1e-4);
    let wp_line = smoothstep(wp_naval_ocean_foam_LINE_START, wp_naval_ocean_foam_LINE_END, line_length) * (1.0 - smoothstep(0.5, 1.5, rows));
    let to_far = max(smoothstep(wp_naval_ocean_foam_FAR_START, wp_naval_ocean_foam_FAR_END, footprint.size), wp_line);
    let far = share * wp_naval_ocean_foam_AREA_OPACITY;
    return wp_naval_ocean_foam_Whitecap(lerp(drawn, far, to_far), core * (1.0 - to_mean), to_mean);
}


float wp_naval_ocean_foam_windrow_opacity(float coverage, float lines, float lines_mean, float gather, float lace, float streaks, float blur, float jacobian) {
    let gathered = coverage * ((gather - 0.5) * (2.0 * wp_naval_ocean_foam_WINDROW_GATHER) + 1.0) * lines / lines_mean;
    let density = clamp(1.0 / max(jacobian, 0.05), wp_naval_ocean_foam_GATHERED_LEAST, wp_naval_ocean_foam_GATHERED_MOST) / wp_naval_ocean_foam_GATHERED_MEAN;
    return wp_naval_ocean_foam_foam_share(min(gathered, wp_naval_ocean_foam_WINDROW_PEAK), lerp(lace, streaks, wp_naval_ocean_foam_WINDROW_STREAKING), blur, wp_naval_ocean_foam_WINDROW_EDGE) * density;
}





static const float wp_naval_ocean_foam_STREAK_FROM = 0.08;
static const float wp_naval_ocean_foam_STREAK_FULL = 0.6;
static const float wp_naval_ocean_foam_STREAK_COVER = 0.7;
static const float wp_naval_ocean_foam_STREAK_OPACITY = 0.85;
static const float wp_naval_ocean_foam_STREAK_THIN = 0.3;
static const float wp_naval_ocean_foam_STREAK_EDGE = 0.25;
static const float wp_naval_ocean_foam_STREAK_LACE = 0.45;

static const float wp_naval_ocean_foam_STREAK_BROKEN = 0.35;

static const float wp_naval_ocean_foam_STREAK_TEAR_STRETCH = 6.0;

float wp_naval_ocean_foam_gale_streaks(float old, float streaks, float lace, float blur, float tear) {
    let thick = smoothstep(wp_naval_ocean_foam_STREAK_FROM, wp_naval_ocean_foam_STREAK_FULL, old);
    let cover = min(thick * wp_naval_ocean_foam_STREAK_COVER * lerp(wp_naval_ocean_foam_STREAK_BROKEN, 1.3, smoothstep(0.3, 0.7, tear)), 1.0);
    return wp_naval_ocean_foam_foam_share(cover, lerp(streaks, lace, wp_naval_ocean_foam_STREAK_LACE), blur, wp_naval_ocean_foam_STREAK_EDGE) * lerp(wp_naval_ocean_foam_STREAK_THIN, wp_naval_ocean_foam_STREAK_OPACITY, thick);
}


float3 wp_naval_ocean_foam_thin_foam(float3 absorption) {
    return lerp(float3(1.0), exp(absorption * -wp_naval_ocean_foam_THIN_FOAM_PATH), wp_naval_ocean_foam_THIN_FOAM_TINT);
}



float3 wp_naval_ocean_foam_billows(float churn, float churn_sunward, float lace, float dense, float blur, float3 absorption) {
    let shade = lerp(wp_naval_ocean_foam_CREASE_LIGHT, 1.0, smoothstep(wp_naval_ocean_foam_CREASE_LOW, wp_naval_ocean_foam_CREASE_HIGH, churn)) / wp_naval_ocean_foam_BILLOW_MEAN;
    let billowed = max(shade + (churn - churn_sunward) * wp_naval_ocean_foam_EMBOSS_GAIN, 0.0);
    let film = lerp(wp_naval_ocean_foam_RESIDUE_DIM, 1.0, lace) / ((1.0 + wp_naval_ocean_foam_RESIDUE_DIM) / 2.0);
    let brightness = lerp(1.0, lerp(film, billowed, dense), 1.0 - blur);
    return lerp(wp_naval_ocean_foam_thin_foam(absorption), float3(1.0), clamp(dense, 0.0, 1.0)) * brightness;
}


float3 wp_naval_ocean_foam_foam_radiance(float3 sky, float3 sun_radiance, float3 normal, float3 sun, float lit) {
    let facing = max((dot(normal, sun) + wp_naval_ocean_foam_FOAM_WRAP) / (1.0 + wp_naval_ocean_foam_FOAM_WRAP), 0.0) * smoothstep(-0.1, 0.05, sun.y);
    return (sky + sun_radiance * facing * lit * (wp_naval_ocean_foam_FOAM_SUN / wp_naval_ocean_foam_PI)) * wp_naval_ocean_foam_FOAM_ALBEDO;
}


float wp_naval_ocean_foam_aeration(float bubbles) {
    return smoothstep(wp_naval_ocean_foam_BUBBLE_START, wp_naval_ocean_foam_BUBBLE_FULL, bubbles) * wp_naval_ocean_foam_WHITECAP_BUBBLES;
}


float wp_naval_ocean_foam_aeration_with_wake(float bubbles, float wake_bubbles) {
    return max(wp_naval_ocean_foam_aeration(bubbles), clamp(wake_bubbles / wp_naval_ocean_foam_WAKE_BUBBLES, 0.0, 1.0));
}

struct wp_naval_ocean_foam_Churned {
    float opacity;
    float dense;
};wp_naval_ocean_foam_Churned wp_naval_ocean_foam_churned_water(float energy, float young, float4 pattern, float blur) {
    let cover = smoothstep(wp_naval_ocean_foam_CHURN_START, wp_naval_ocean_foam_CHURN_FULL, energy);
    
    let body = lerp(wp_naval_ocean_foam_CHURN_THIN, 1.0, smoothstep(0.2, 0.85, energy));
    let dense = wp_naval_ocean_foam_foam_share(cover * wp_naval_ocean_foam_CHURN_DENSE_COVER, pattern.r, blur, wp_naval_ocean_foam_CHURN_EDGE) * wp_naval_ocean_foam_dense_opacity(pattern.a, blur) * body;
    let lace = wp_naval_ocean_foam_foam_share(cover * wp_naval_ocean_foam_CHURN_LACE_COVER, pattern.r, blur, wp_naval_ocean_foam_CHURN_EDGE) * wp_naval_ocean_foam_CHURN_LACE_OPACITY * body;
    return wp_naval_ocean_foam_Churned(lerp(lace, dense, young), cover * young);
}

float wp_naval_ocean_foam_aerated_reflectance(float reflectance, float aerated) {
    return reflectance * (1.0 - aerated * wp_naval_ocean_foam_AERATED_MATTE);
}


float3 wp_naval_ocean_foam_bubble_cloud(float3 body, float aerated, float3 light, float3 absorption) {
    let cloud = light * exp(absorption * -wp_naval_ocean_foam_BUBBLE_PATH) * (wp_naval_ocean_foam_BUBBLE_ALBEDO / wp_naval_ocean_foam_FOAM_ALBEDO);
    return lerp(body, max(body, cloud), aerated * wp_naval_ocean_foam_BUBBLE_STRENGTH);
}



float3 wp_naval_ocean_foam_foam_over(float3 sea, float3 water, float3 foam, float3 mirrored, float reflectance, float opacity) {
    return lerp(sea, max(lerp(foam, mirrored, reflectance * wp_naval_ocean_foam_FOAM_GLOSS), water), clamp(opacity, 0.0, 1.0));
}




struct wp_naval_ocean_water_properties_WaterArea {
    float4 shape;
    float4 absorption;
    float4 backscatter;
};struct wp_naval_ocean_water_properties_WaterField {
    float4 absorption;
    float4 backscatter;
    wp_naval_ocean_water_properties_WaterArea areas[12];
};struct wp_naval_ocean_water_properties_WaterOptics {
    float3 absorption;
    float3 backscatter;
};wp_naval_ocean_water_properties_WaterOptics wp_naval_ocean_water_properties_sample_water(wp_naval_ocean_water_properties_WaterField field, float2 xz, float3 fallback) {
    var wp_out = wp_naval_ocean_water_properties_WaterOptics(fallback, float3(0.00323, 0.00395, 0.00565));
    if (field.absorption.w < 0.5) { return wp_out; }
    wp_out = wp_naval_ocean_water_properties_WaterOptics(field.absorption.rgb, field.backscatter.rgb);
    for (var i = 0u; i < min(uint(field.backscatter.w), 12u); i++) {
        let area = field.areas[i];
        let p = (xz - area.shape.xy) * area.shape.zw;
        let share = (1.0 - smoothstep(0.15, 1.0, dot(p, p))) * area.absorption.w;
        wp_out.absorption = lerp(wp_out.absorption, area.absorption.rgb, share);
        wp_out.backscatter = lerp(wp_out.backscatter, area.backscatter.rgb, share);
    }
    return wp_out;
}


float3 wp_naval_ocean_water_properties_water_beam(wp_naval_ocean_water_properties_WaterOptics optics) {
    return optics.absorption + optics.backscatter * 8.0;
}



float3 wp_naval_ocean_water_properties_water_pigment(wp_naval_ocean_water_properties_WaterOptics optics, float3 fallback, float3 pigment) {
    let old_scatter = float3(0.00323, 0.00395, 0.00565);
    let old_ratio = old_scatter / max(fallback + old_scatter, float3(1e-6));
    let ratio = optics.backscatter / max(optics.absorption + optics.backscatter, float3(1e-6));
    let old_r = old_ratio * (old_ratio * 0.125 + 0.089);
    let r = ratio * (ratio * 0.125 + 0.089);
    return pigment * (r / (1.0 - r * 1.7)) / max(old_r / (1.0 - old_r * 1.7), float3(1e-6));
}











static const float3 wp_naval_ocean_water_body_BACKSCATTER = float3(0.00323, 0.00395, 0.00565);
static const float wp_naval_ocean_water_body_LEE_G0 = 0.089;
static const float wp_naval_ocean_water_body_LEE_G1 = 0.125;
static const float wp_naval_ocean_water_body_INTERNAL_RETURN = 1.7;

static const float wp_naval_ocean_water_body_SKY_FRESNEL = 0.066;
static const float wp_naval_ocean_water_body_REFRACTION_SQUARED = 1.776889;

static const float wp_naval_ocean_water_body_MEAN_COSINE = 0.85;

static const float wp_naval_ocean_water_body_SUBMERGED_LIGHT = 0.97;


float3 wp_naval_ocean_water_body_subsurface_reflectance(float3 absorption, float3 scatter) {
    let ratio = scatter / max(absorption + scatter, float3(1e-6));
    let reflectance = ratio * (ratio * wp_naval_ocean_water_body_LEE_G1 + wp_naval_ocean_water_body_LEE_G0);
    return reflectance / (1.0 - reflectance * wp_naval_ocean_water_body_INTERNAL_RETURN);
}



float3 wp_naval_ocean_water_body_upwelling(float3 reflectance, float3 sun, float3 sun_irradiance, float3 sky, float lit) {
    let height = max(sun.y, 0.0);
    let sunlit = reflectance * sun_irradiance * (height * (1.0 - wp_naval_ocean_reflection_schlick(height)));
    return sunlit * lit + reflectance * sky * (1.0 - wp_naval_ocean_water_body_SKY_FRESNEL);
}


float3 wp_naval_ocean_water_body_column_transmittance(float3 absorption, float3 scatter, float column, float3 view) {
    let attenuation = absorption + scatter;
    return exp(-(attenuation * (column * (1.0 + abs(view.y) / wp_naval_ocean_water_body_MEAN_COSINE))));
}



float3 wp_naval_ocean_water_body_water_body(float3 scene, float3 deep, float3 through) {
    return (scene * through * wp_naval_ocean_water_body_SUBMERGED_LIGHT + deep * (1.0 - through)) / wp_naval_ocean_water_body_REFRACTION_SQUARED;
}







uint wp_naval_ocean_mx_noise_mx_rotl(uint x, uint k) {
    return (x << k) | (x >> (32u - k));
}

uint wp_naval_ocean_mx_noise_mx_bjfinal(uint a_in, uint b_in, uint c_in) {
    var a = a_in;
    var b = b_in;
    var c = c_in;
    c ^= b;
    c -= wp_naval_ocean_mx_noise_mx_rotl(b, 14u);
    a ^= c;
    a -= wp_naval_ocean_mx_noise_mx_rotl(c, 11u);
    b ^= a;
    b -= wp_naval_ocean_mx_noise_mx_rotl(a, 25u);
    c ^= b;
    c -= wp_naval_ocean_mx_noise_mx_rotl(b, 16u);
    a ^= c;
    a -= wp_naval_ocean_mx_noise_mx_rotl(c, 4u);
    b ^= a;
    b -= wp_naval_ocean_mx_noise_mx_rotl(a, 14u);
    c ^= b;
    c -= wp_naval_ocean_mx_noise_mx_rotl(b, 24u);
    return c;
}

uint wp_naval_ocean_mx_noise_mx_hash_cell(int x, int y, int z) {
    
    let seed = 0xdeadbeefu + (3u << 2u) + 13u;
    return wp_naval_ocean_mx_noise_mx_bjfinal(seed + uint(x), seed + uint(y), seed + uint(z));
}

float wp_naval_ocean_mx_noise_mx_negate_if(float value, bool b) {
    return select(b, -value, value);
}

float wp_naval_ocean_mx_noise_mx_gradient_cell(uint hash, float x, float y, float z) {
    let h = hash & 15u;
    let u = select(h < 8u, x, y);
    let v = select(h < 4u, y, select(h == 12u || h == 14u, x, z));
    return wp_naval_ocean_mx_noise_mx_negate_if(u, (h & 1u) != 0u) + wp_naval_ocean_mx_noise_mx_negate_if(v, (h & 2u) != 0u);
}

float wp_naval_ocean_mx_noise_mx_fade(float t) {
    return t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
}

float wp_naval_ocean_mx_noise_mx_trilerp(float va, float vb, float vc, float vd, float ve, float vf, float vg, float vh, float s, float t, float r) {
    let si = 1.0 - s;
    let ti = 1.0 - t;
    let ri = 1.0 - r;
    return ri * (ti * (va * si + vb * s) + t * (vc * si + vd * s)) + r * (ti * (ve * si + vf * s) + t * (vg * si + vh * s));
}


float wp_naval_ocean_mx_noise_mx_noise_float(float3 p) {
    let cell = floor(p);
    let X = int(cell.x);
    let Y = int(cell.y);
    let Z = int(cell.z);
    let fx = p.x - cell.x;
    let fy = p.y - cell.y;
    let fz = p.z - cell.z;
    let u = wp_naval_ocean_mx_noise_mx_fade(fx);
    let v = wp_naval_ocean_mx_noise_mx_fade(fy);
    let w = wp_naval_ocean_mx_noise_mx_fade(fz);
    let result = wp_naval_ocean_mx_noise_mx_trilerp(
        wp_naval_ocean_mx_noise_mx_gradient_cell(wp_naval_ocean_mx_noise_mx_hash_cell(X, Y, Z), fx, fy, fz),
        wp_naval_ocean_mx_noise_mx_gradient_cell(wp_naval_ocean_mx_noise_mx_hash_cell(X + 1, Y, Z), fx - 1.0, fy, fz),
        wp_naval_ocean_mx_noise_mx_gradient_cell(wp_naval_ocean_mx_noise_mx_hash_cell(X, Y + 1, Z), fx, fy - 1.0, fz),
        wp_naval_ocean_mx_noise_mx_gradient_cell(wp_naval_ocean_mx_noise_mx_hash_cell(X + 1, Y + 1, Z), fx - 1.0, fy - 1.0, fz),
        wp_naval_ocean_mx_noise_mx_gradient_cell(wp_naval_ocean_mx_noise_mx_hash_cell(X, Y, Z + 1), fx, fy, fz - 1.0),
        wp_naval_ocean_mx_noise_mx_gradient_cell(wp_naval_ocean_mx_noise_mx_hash_cell(X + 1, Y, Z + 1), fx - 1.0, fy, fz - 1.0),
        wp_naval_ocean_mx_noise_mx_gradient_cell(wp_naval_ocean_mx_noise_mx_hash_cell(X, Y + 1, Z + 1), fx, fy - 1.0, fz - 1.0),
        wp_naval_ocean_mx_noise_mx_gradient_cell(wp_naval_ocean_mx_noise_mx_hash_cell(X + 1, Y + 1, Z + 1), fx - 1.0, fy - 1.0, fz - 1.0),
        u, v, w,
    );
    return 0.9820 * result;
}

















static const float wp_naval_ocean_wake_TILES = 8.0;
static const int wp_naval_ocean_wake_TILE_COUNT = 64;
static const float wp_naval_ocean_wake_WAKE_EXTENT = 1536.0;
static const float wp_naval_ocean_wake_SLICK_EXTENT = 4096.0;
static const float wp_naval_ocean_wake_EDGE_FADE = 0.03;
static const int wp_naval_ocean_wake_BOW_SLOTS = 8;
static const float wp_naval_ocean_wake_TAU = 6.283185307179586;

static const int wp_naval_ocean_wake_PROFILE_STATIONS = 32;
static const int wp_naval_ocean_wake_PROFILE_LEVELS = 7;
static const float wp_naval_ocean_wake_PROFILE_LEVEL_STEP = 2.0;
static const float wp_naval_ocean_wake_PROFILE_LOWEST = -6.0;
static const int wp_naval_ocean_wake_HULL_PROFILE = 7;
static const int wp_naval_ocean_wake_HULL_STRIDE = 263;

struct wp_naval_ocean_wake_Wake {
    float4 field_origins;
    float4 field;
    float4 trail;
    float4 trail_reach;
    float4 torpedo;
    float4 shading[4];
    float4 bow;
    float4 bow_knobs[4];
    float4 hull;
    float4 tiles[320];
    float4 bow_slots[48];
    float4 hull_data[2104];
};[[vk::binding(5, 1)]] ConstantBuffer<wp_naval_ocean_wake_Wake> wp_naval_ocean_wake_wake : register(b5, space1);


static const float wp_naval_ocean_wake_MESH_REACH = 4096.0;







float wp_naval_ocean_wake_mesh_spacing(float2 xz) {
    let off = xz - wp_naval_ocean_wake_wake.torpedo.zw;
    if (wp_naval_ocean_wake_wake.shading[3].w > 0.5) {
        let range = length(off);
        return range * max(wp_naval_ocean_wake_wake.field.w, wp_naval_ocean_wake_wake.bow.w * range);
    }
    let reach = max(abs(off.x), abs(off.y));
    if (reach >= wp_naval_ocean_wake_MESH_REACH) {
        return max(wp_naval_ocean_wake_wake.bow.w, 2.0 * wp_naval_ocean_wake_wake.field.w * length(off));
    }
    let half = wp_naval_ocean_wake_MESH_REACH * exp2(-floor(log2(wp_naval_ocean_wake_MESH_REACH / max(reach, 1e-3))));
    return max(wp_naval_ocean_wake_wake.bow.w, wp_naval_ocean_wake_wake.field.w * half * (1.0 + smoothstep(0.6, 0.85, reach / half)));
}
[[vk::binding(6, 1)]] Texture2D<float4> wp_naval_ocean_wake_wake_display_a : register(t6, space1);
[[vk::binding(7, 1)]] Texture2D<float4> wp_naval_ocean_wake_wake_display_b : register(t7, space1);
[[vk::binding(8, 1)]] SamplerState wp_naval_ocean_wake_wake_sampler : register(s8, space1);
[[vk::binding(9, 1)]] Texture2D<float4> wp_naval_ocean_wake_trail_atlas : register(t9, space1);
[[vk::binding(10, 1)]] Texture2D<float4> wp_naval_ocean_wake_torpedo_field : register(t10, space1);



float wp_naval_ocean_wake_edge_fade(float2 uv) {
    return smoothstep(0.0, wp_naval_ocean_wake_EDGE_FADE, uv.x) * smoothstep(0.0, wp_naval_ocean_wake_EDGE_FADE, 1.0 - uv.x) * smoothstep(0.0, wp_naval_ocean_wake_EDGE_FADE, uv.y)
        * smoothstep(0.0, wp_naval_ocean_wake_EDGE_FADE, 1.0 - uv.y);
}



float4 wp_naval_ocean_wake_wake_field(float2 xz) {
    let size = max(wp_naval_ocean_wake_wake.field.z, 1.0);
    let uv_a = (xz - wp_naval_ocean_wake_wake.field_origins.xy) / size + 0.5;
    let uv_b = (xz - wp_naval_ocean_wake_wake.field_origins.zw) / size + 0.5;
    let a = wp_sample_level(wp_naval_ocean_wake_wake_display_a, wp_naval_ocean_wake_wake_sampler, uv_a, 0.0) * wp_naval_ocean_wake_edge_fade(uv_a);
    let b = wp_sample_level(wp_naval_ocean_wake_wake_display_b, wp_naval_ocean_wake_wake_sampler, uv_b, 0.0) * wp_naval_ocean_wake_edge_fade(uv_b);
    return a * wp_naval_ocean_wake_wake.field.x + b * wp_naval_ocean_wake_wake.field.y;
}



struct wp_naval_ocean_wake_BowWaveSample {
    float height;
    float2 slope;
    float foam;
    float bubbles;
    float young;
    float variance;
};static const float wp_naval_ocean_wake_BOW_ENTRANCE = 0.3;


static const float wp_naval_ocean_wake_CLIMB_LEAD = 0.15;
static const float wp_naval_ocean_wake_HEAP_REACH = 0.07;
static const float wp_naval_ocean_wake_HEAP_WIDTH = 0.2;
static const float wp_naval_ocean_wake_HEAP_SPREAD = 0.12;


static const float wp_naval_ocean_wake_CREST_INNER = 2.2;


static const float wp_naval_ocean_wake_CREST_TROUGH = 0.25;
static const float wp_naval_ocean_wake_CREST_TROUGH_INBOARD = 3.2;


static const float wp_naval_ocean_wake_BOW_RESIDUE_LENGTH = 0.16;
static const float wp_naval_ocean_wake_BOW_RESIDUE = 0.75;
static const float wp_naval_ocean_wake_BOW_RESIDUE_YOUNG = 0.7;

static const float wp_naval_ocean_wake_BOW_TEAR = 0.45;
static const float wp_naval_ocean_wake_BOW_LACE_TEAR = 1.0;







static const float wp_naval_ocean_wake_CUSP_T = 0.35355339;
static const float wp_naval_ocean_wake_CUSP_ZETA = 1.9645;
static const float wp_naval_ocean_wake_CUSP_LINE = 1.0;
static const float wp_naval_ocean_wake_CUSP_LINE_WIDTH = 1.2;

static const float wp_naval_ocean_wake_CUSP_LINE_GAIN = 1.15;


static const float wp_naval_ocean_wake_KELVIN_ROUGHNESS = 0.12;



static const float wp_naval_ocean_wake_CUSP_INTERIOR_FROM = 6.0;
static const float wp_naval_ocean_wake_CUSP_INTERIOR_TO = 9.0;


static const float wp_naval_ocean_wake_KELVIN_FINEST = 0.6;
static const float wp_naval_ocean_wake_KELVIN_ROUGHNESS_PATCH = 180.0;




float2 wp_naval_ocean_wake_entrance_breadth(float along, float entrance, float4 nodes, float full) {
    let u = along / entrance;
    if (u < 0.125) {
        return float2(nodes.x * u * 8.0, nodes.x * 8.0 / entrance);
    }
    if (u < 0.25) {
        return float2(lerp(nodes.x, nodes.y, (u - 0.125) * 8.0), (nodes.y - nodes.x) * 8.0 / entrance);
    }
    if (u < 0.5) {
        return float2(lerp(nodes.y, nodes.z, (u - 0.25) * 4.0), (nodes.z - nodes.y) * 4.0 / entrance);
    }
    if (u < 1.0) {
        return float2(lerp(nodes.z, nodes.w, (u - 0.5) * 2.0), (nodes.w - nodes.z) * 2.0 / entrance);
    }
    
    let t = clamp(u - 1.0, 0.0, 1.0);
    let more = max(full, nodes.w) - nodes.w;
    return float2(nodes.w + more * t * t * (3.0 - 2.0 * t), more * 6.0 * t * (1.0 - t) / entrance);
}



wp_naval_ocean_wake_BowWaveSample wp_naval_ocean_wake_bow_waves(float x, float z, bool vertex_stage) {
    var height = 0.0;
    var slope_x = 0.0;
    var slope_z = 0.0;
    var foam = 0.0;
    var bubbles = 0.0;
    var young = 1.0;
    var variance = 0.0;
    let crest_angle = wp_naval_ocean_wake_wake.bow_knobs[0].x;
    let crest_width = wp_naval_ocean_wake_wake.bow_knobs[0].y;
    let hump_share = wp_naval_ocean_wake_wake.bow_knobs[0].z;
    let transverse = wp_naval_ocean_wake_wake.bow_knobs[0].w;
    let divergent_gain = wp_naval_ocean_wake_wake.bow_knobs[1].x;
    let kelvin_interior = wp_naval_ocean_wake_wake.bow_knobs[1].y;
    let foam_gain = wp_naval_ocean_wake_wake.bow_knobs[1].z;
    let foam_length = wp_naval_ocean_wake_wake.bow_knobs[1].w;
    let foam_spread = wp_naval_ocean_wake_wake.bow_knobs[2].x;
    let wash_gain = wp_naval_ocean_wake_wake.bow_knobs[2].y;
    let wash_width = wp_naval_ocean_wake_wake.bow_knobs[2].z;
    let kelvin_foam = wp_naval_ocean_wake_wake.bow_knobs[2].w;
    let kelvin_steep = wp_naval_ocean_wake_wake.bow_knobs[3].x;
    let kelvin_foam_length = wp_naval_ocean_wake_wake.bow_knobs[3].y;
    let breakup = wp_naval_ocean_wake_wake.bow_knobs[3].z;
    let vertex_feature = wp_naval_ocean_wake_wake.bow_knobs[3].w;
    let eye = wp_naval_camera_camera.position.xyz;
    let range = max(length(float3(eye.x - x, eye.y, eye.z - z)), 1.0);
    
    let mesh = wp_naval_ocean_wake_wake.torpedo.zw;
    let mesh_range = max(length(float3(mesh.x - x, eye.y, mesh.y - z)), 1.0);
    
    
    
    let fan_range = length(mesh - float2(x, z));
    let cell = select(wp_naval_ocean_wake_wake.shading[3].w > 0.5, fan_range * max(wp_naval_ocean_wake_wake.field.w, wp_naval_ocean_wake_wake.bow.w * fan_range), wp_naval_ocean_wake_wake.bow.w + mesh_range * wp_naval_ocean_wake_wake.field.w);
    let finest = select(vertex_stage, cell * vertex_feature, range * wp_naval_ocean_wake_wake.bow.z / max(abs(eye.y) / range, 0.04) * 5.0);
    let count = int(wp_naval_ocean_wake_wake.bow.x);
    for (var i = 0; i < count; i++) {
        let pose = wp_naval_ocean_wake_wake.bow_slots[i];
        let wave = wp_naval_ocean_wake_wake.bow_slots[wp_naval_ocean_wake_BOW_SLOTS + i];
        let hull = wp_naval_ocean_wake_wake.bow_slots[2 * wp_naval_ocean_wake_BOW_SLOTS + i];
        let bend = wp_naval_ocean_wake_wake.bow_slots[3 * wp_naval_ocean_wake_BOW_SLOTS + i].x;
        
        
        let shading_share = wp_naval_ocean_wake_wake.bow_slots[3 * wp_naval_ocean_wake_BOW_SLOTS + i].y / max(wave.y, 1e-6);
        let dx = x - pose.x;
        let dz = z - pose.y;
        let hull_length = hull.x;
        let beam = hull.y;
        
        let reach = max(wp_naval_ocean_wake_wake.bow_slots[3 * wp_naval_ocean_wake_BOW_SLOTS + i].w, hull_length);
        
        let span = reach * 1.42 + beam * 1.5;
        if (dx * dx + dz * dz > span * span) {
            continue;
        }
        
        let a = dz * pose.w - dx * pose.z;
        let y = dx * pose.w + dz * pose.z;
        let ay = abs(y);
        let side = sign(y);
        var slope_a = 0.0;
        var slope_y = 0.0;
        var white = 0.0;
        var aerated = 0.0;
        var fresh = 1.0;
        let along = max(a, 0.0);
        
        let peak_at = max(wp_naval_ocean_wake_wake.bow_slots[3 * wp_naval_ocean_wake_BOW_SLOTS + i].z, 0.5);
        
        
        if (a > -wp_naval_ocean_wake_CLIMB_LEAD * peak_at && a < hull_length * 0.8 && ay < beam * 0.9 + along * 0.3) {
            let crest_height = wave.z;
            let crest_length = wave.w;
            
            let breadth = wp_naval_ocean_wake_entrance_breadth(along, hull_length * wp_naval_ocean_wake_BOW_ENTRANCE, wp_naval_ocean_wake_wake.bow_slots[4 * wp_naval_ocean_wake_BOW_SLOTS + i], beam * 0.5);
            let half_beam = breadth.x;
            let half_beam_rate = breadth.y;
            
            
            
            let offset = ay - (half_beam + along * crest_angle);
            let width = beam * crest_width + 0.8 + along * 0.05;
            let blurred = max(width, finest * select(vertex_stage, 0.4, 0.2));
            let rise = clamp((a + wp_naval_ocean_wake_CLIMB_LEAD * peak_at) / ((1.0 + wp_naval_ocean_wake_CLIMB_LEAD) * peak_at), 0.0, 1.0);
            let climb = rise * rise * (3.0 - 2.0 * rise);
            let climb_rate = 6.0 * rise * (1.0 - rise) / ((1.0 + wp_naval_ocean_wake_CLIMB_LEAD) * peak_at);
            let fall = exp(-max(along - peak_at, 0.0) / crest_length);
            let fall_rate = -fall * step(peak_at, along) / crest_length;
            let scale = crest_height * (width / blurred);
            let crest = scale * climb * fall;
            let face = select(offset > 0.0, blurred, blurred * wp_naval_ocean_wake_CREST_INNER);
            let across = offset / face;
            let inboard = (offset + blurred * wp_naval_ocean_wake_CREST_TROUGH_INBOARD) / (blurred * wp_naval_ocean_wake_CREST_INNER);
            let peak = exp(-(across * across));
            let trough = exp(-(inboard * inboard)) * wp_naval_ocean_wake_CREST_TROUGH;
            let profile = peak - trough;
            
            let outboard = max(ay - half_beam, 0.0);
            let heap_reach = hull_length * wp_naval_ocean_wake_HEAP_REACH;
            let heap_width = beam * wp_naval_ocean_wake_HEAP_WIDTH + 1.0 + along * wp_naval_ocean_wake_HEAP_SPREAD;
            let heap_along = max(along - 2.0 * peak_at, 0.0) / heap_reach;
            let heap_across = outboard / heap_width;
            let heap = crest_height * hump_share * exp(-(heap_along * heap_along + heap_across * heap_across));
            if (vertex_stage) {
                height += crest * profile + heap * climb;
            } else {
                let rate = across * -2.0 / face * peak + inboard * 2.0 / (blurred * wp_naval_ocean_wake_CREST_INNER) * trough;
                let heap_rate = heap * -2.0 * heap_across / heap_width * step(half_beam, ay);
                slope_a += scale * (climb_rate * fall + climb * fall_rate) * profile
                    + crest * rate * -(half_beam_rate + crest_angle)
                    + heap * climb_rate - heap * climb * 2.0 * heap_along / heap_reach - heap_rate * climb * half_beam_rate;
                slope_y += (crest * rate + heap_rate * climb) * side;
                
                
                let breaking = smoothstep(0.03, 0.18, crest_height / (beam * 0.12 + 1.5))
                    * smoothstep(0.12, 0.6, crest_height);
                
                
                
                let run = breaking * smoothstep(0.0, peak_at * 0.6, a)
                    * exp(-max(along - peak_at, 0.0) / (crest_length * foam_length))
                    * (1.0 - smoothstep(hull_length * 0.25, hull_length * 0.5, along));
                let narrow = max(beam * 0.03 + 1.0, finest * 0.2);
                let spread = narrow + along * foam_spread;
                let band = (offset - blurred * 0.35) / spread;
                let ribbon = run * sqrt(narrow / spread) * exp(-(band * band) * 1.6);
                
                
                let passed = max(-offset, 0.0) / max(half_beam_rate + crest_angle, 0.05);
                let residue = run * wp_naval_ocean_wake_BOW_RESIDUE * exp(-passed / (hull_length * wp_naval_ocean_wake_BOW_RESIDUE_LENGTH))
                    * (1.0 - smoothstep(0.0, blurred * 0.6, offset));
                
                let root = breaking * smoothstep(0.0, 1.0, a) * exp(-along / (peak_at * 1.5)) * exp(-(outboard * outboard) / 2.5);
                
                let edge = (outboard - wash_width * 0.5) / wash_width;
                let wash = exp(-(edge * edge)) * smoothstep(hull_length * 0.02, hull_length * 0.1, a)
                    * (1.0 - smoothstep(hull_length * 0.45, hull_length * 0.75, a)) * hull.w * wash_gain;
                let breaker = max(ribbon, root);
                white = max(breaker, max(residue, wash));
                
                fresh = lerp(wp_naval_ocean_wake_BOW_RESIDUE_YOUNG, 1.0, clamp(breaker / max(white, 1e-3), 0.0, 1.0));
                
                
                let fringe = 1.0 - smoothstep((beam * 0.9 + along * 0.3) * 0.7, beam * 0.9 + along * 0.3, ay);
                aerated = white * 0.22 * fringe;
                white *= fringe;
            }
        }
        
        
        
        let course = wp_naval_ocean_wake_wake.bow_slots[5 * wp_naval_ocean_wake_BOW_SLOTS + i];
        let v_a = dz * course.y - dx * course.x;
        let v_y = dx * course.y + dz * course.x;
        let cross_term = 1.0 - bend * v_y;
        let off = (v_y * 2.0 - bend * (v_y * v_y + v_a * v_a))
            / (1.0 + sqrt(bend * bend * v_a * v_a + cross_term * cross_term));
        let run = select(abs(bend) > 1e-6, atan2(abs(bend) * v_a, cross_term) / max(abs(bend), 1e-6), v_a);
        let aoff = abs(off);
        let off_side = sign(off);
        let k_zero = wave.x;
        let t_off = max(aoff / max(run, 0.5), 1e-3);
        var zeta = -4.0;
        var interior = 0.0;
        
        if (run > 1.0 && run < reach && aoff < run * 0.42 + beam * 1.5) {
            zeta = wp_naval_ocean_wake_CUSP_ZETA * pow(k_zero * run, 2.0 / 3.0) * (wp_naval_ocean_wake_CUSP_T - t_off);
            interior = 1.0 - smoothstep(wp_naval_ocean_wake_CUSP_INTERIOR_FROM, wp_naval_ocean_wake_CUSP_INTERIOR_TO, zeta)
                * smoothstep(hull_length * 2.0, hull_length * 4.0, run);
        }
        if (zeta > -3.0 && interior > 0.0) {
            var along_slope = 0.0;
            var off_slope = 0.0;
            
            
            let beyond = max(-zeta, 0.0);
            let settle = exp(-beyond * (sqrt(beyond) * 0.6667 + 0.25));
            let inner = max(zeta - wp_naval_ocean_wake_CUSP_LINE, 0.0) / wp_naval_ocean_wake_CUSP_LINE_WIDTH;
            let wp_line = lerp(kelvin_interior, wp_naval_ocean_wake_CUSP_LINE_GAIN, exp(-(inner * inner)));
            let t = min(t_off, wp_naval_ocean_wake_CUSP_T);
            let t_sq = t * t;
            let r = max(max(sqrt(run * run + off * off), beam), wp_naval_ocean_wake_TAU * 0.3 / k_zero);
            let root = sqrt(max(1.0 - t_sq * 8.0, 0.0));
            let cusp = pow(k_zero * r, -1.0 / 3.0) * 1.5;
            
            let fade = min(reach * 0.5, hull_length * 3.0);
            let envelope = smoothstep(0.0, hull_length * 0.2, run) * (1.0 - smoothstep(reach - fade, reach, run))
                * settle * interior * wave.y;
            let secant = sqrt(t_sq + 1.0);
            var unresolved = 0.0;
            for (var system = 0; system < 2; system++) {
                let divergent = system == 1;
                let T = select(divergent, (root + 1.0) / (t * 4.0), t * 2.0 / (root + 1.0));
                let shift = select(divergent, -0.7853981633974483, 0.7853981633974483);
                let gain = select(divergent, divergent_gain, transverse);
                let big_t_sq = T * T;
                let s_sq = big_t_sq + 1.0;
                let S = sqrt(s_sq);
                let k = k_zero * s_sq;
                let phase = k_zero * S * (run - aoff * T) + shift;
                let cos_ta = max((1.0 - t * T) / (S * secant), 0.05);
                
                let phase_bend = max(abs(1.0 - big_t_sq * 2.0), cusp);
                let shortest = select(vertex_stage, finest, finest * wp_naval_ocean_wake_KELVIN_FINEST);
                let resolved = smoothstep(shortest * 0.5, shortest, wp_naval_ocean_wake_TAU / k);
                let wave_amp = envelope * gain * exp(-k * hull.z) * sqrt(wp_naval_ocean_wake_TAU / (k_zero * r * s_sq * cos_ta * phase_bend));
                let amp = wave_amp * resolved;
                if (vertex_stage) {
                    height += amp * cos(phase);
                    continue;
                }
                
                let unresolved_slope = wave_amp * shading_share * wp_line * k;
                unresolved += 0.5 * unresolved_slope * unresolved_slope * (1.0 - resolved);
                let swing = sin(phase) * amp * shading_share * wp_line * k_zero * S;
                along_slope -= swing;
                off_slope += swing * T * off_side;
                if (divergent) {
                    
                    
                    
                    let crest_foam = smoothstep(0.55, 0.98, cos(phase)) * smoothstep(0.06, 0.11, t_sq)
                        * smoothstep(kelvin_steep, kelvin_steep * 3.3, amp * k)
                        * exp(-run / (hull_length * kelvin_foam_length)) * kelvin_foam;
                    
                    if (crest_foam > white) {
                        white = crest_foam;
                        fresh = 1.0;
                    }
                }
            }
            if (unresolved > 0.0) {
                variance += unresolved * wp_naval_ocean_wake_KELVIN_ROUGHNESS * clamp(0.9 + wp_naval_ocean_mx_noise_mx_noise_float(float3(run / wp_naval_ocean_wake_KELVIN_ROUGHNESS_PATCH,
                    off_side * 5.3 + float(i) * 11.7, wp_naval_ocean_wake_wake.bow.y * 0.02)) * 1.2, 0.15, 1.6);
            }
            if (!vertex_stage) {
                
                
                let turn = bend * run;
                let turn_cos = cos(turn);
                let turn_sin = sin(turn);
                let v_slope_a = along_slope * turn_cos - off_slope * turn_sin;
                let v_slope_y = along_slope * turn_sin + off_slope * turn_cos;
                slope_x += v_slope_y * course.y - v_slope_a * course.x;
                slope_z += v_slope_a * course.y + v_slope_y * course.x;
            }
        }
        if (!vertex_stage) {
            
            slope_x += slope_y * pose.w - slope_a * pose.z;
            slope_z += slope_a * pose.w + slope_y * pose.z;
            if (max(white, aerated) > 0.02) {
                
                
                
                let downstream = x * pose.z - z * pose.w;
                let abeam = x * pose.w + z * pose.z;
                let time = wp_naval_ocean_wake_wake.bow.y;
                let strands = wp_naval_ocean_mx_noise_mx_noise_float(float3(downstream * 0.02, abeam * 0.3, time * 0.25))
                    * (1.0 - smoothstep(4.0, 10.0, finest));
                let lace = wp_naval_ocean_mx_noise_mx_noise_float(float3(downstream * 0.06 + 7.0, abeam * 0.55, time * 0.4))
                    * (1.0 - smoothstep(2.0, 5.5, finest));
                let fleck = wp_naval_ocean_mx_noise_mx_noise_float(float3(downstream * 0.35 + 3.0, abeam * 0.9, time * 0.9))
                    * (1.0 - smoothstep(1.2, 3.5, finest));
                let noise = (strands * 0.5 + lace * 0.4 + fleck * 0.2) * breakup;
                
                let tear = lerp(wp_naval_ocean_wake_BOW_LACE_TEAR, wp_naval_ocean_wake_BOW_TEAR, smoothstep(wp_naval_ocean_wake_BOW_RESIDUE_YOUNG, 1.0, fresh));
                let coverage = smoothstep(0.18, 0.58, white + noise * tear);
                let covered = coverage * min(white, 0.85) * foam_gain;
                if (covered > foam) {
                    foam = covered;
                    young = fresh;
                }
                bubbles = max(bubbles, aerated * clamp(0.8 + noise * 0.4, 0.45, 1.0));
            }
        }
    }
    return wp_naval_ocean_wake_BowWaveSample(height, float2(slope_x, slope_z), min(foam, 1.0), bubbles, young, variance);
}



bool wp_naval_ocean_wake_inside_square(float2 uv) {
    return uv.x > 0.025 && uv.x < 0.975 && uv.y > 0.025 && uv.y < 0.975;
}

bool wp_naval_ocean_wake_within(float2 p, float4 b) {
    return p.x > b.x && p.y > b.y && p.x < b.z && p.y < b.w;
}

float wp_naval_ocean_wake_square_edge(float2 uv) {
    return smoothstep(0.025, 0.05, uv.x) * (1.0 - smoothstep(0.95, 0.975, uv.x)) * smoothstep(0.025, 0.05, uv.y)
        * (1.0 - smoothstep(0.95, 0.975, uv.y));
}

float wp_naval_ocean_wake_sway(float2 p, float f, float phase) {
    return sin(p.x * f + sin(p.y * (f * 0.61) + phase) * 1.7);
}



static const float wp_naval_ocean_wake_TRACK_RANGE = 1.3;
static const float wp_naval_ocean_wake_TRACK_ZERO = 0.1;
float wp_naval_ocean_wake_track_coordinate(float encoded) {
    return select(encoded > wp_naval_ocean_wake_TRACK_ZERO * 0.5, (1.0 - (encoded - wp_naval_ocean_wake_TRACK_ZERO) / (1.0 - wp_naval_ocean_wake_TRACK_ZERO)) * wp_naval_ocean_wake_TRACK_RANGE, -1.0);
}



static const float wp_naval_ocean_wake_YOUNG_START = 0.45;
static const float wp_naval_ocean_wake_YOUNG_FULL = 0.85;

static const float wp_naval_ocean_wake_YOUNG_STREAKS = 0.35;

static const float wp_naval_ocean_wake_STREAKS_ACROSS = 9.0;
static const float wp_naval_ocean_wake_STREAK_LENGTH = 0.45;


static const float wp_naval_ocean_wake_CORE_COVER = 0.6;
static const float wp_naval_ocean_wake_CORE_WIDTH = 0.32;
static const float wp_naval_ocean_wake_LACE_COVER = 0.1;
static const float wp_naval_ocean_wake_EDGE_AT = 0.9;
static const float wp_naval_ocean_wake_EDGE_WIDTH = 0.09;
static const float wp_naval_ocean_wake_EDGE_COVER = 0.3;

static const float wp_naval_ocean_wake_YOUNG_SIDES = 0.5;

static const float wp_naval_ocean_wake_RESIDUAL_COVER = 0.16;

static const float wp_naval_ocean_wake_EDGE_WANDER = 0.4;
static const float wp_naval_ocean_wake_RESIDUAL_WIDTH = 0.22;


static const float wp_naval_ocean_wake_WAKE_TEAR = 0.3;


static const float wp_naval_ocean_wake_BUBBLES_INSIDE = 0.3;
static const float wp_naval_ocean_wake_OLD_BUBBLES = 0.4;

static const float wp_naval_ocean_wake_SPLASH_YOUNG = 0.7;


static const float wp_naval_ocean_wake_SPLASH_MOTTLE = 2.8;
static const float wp_naval_ocean_wake_SPLASH_THINNEST = 0.3;



float wp_naval_ocean_wake_wake_streaks(float band, float2 world, float beam, float time) {
    let along = world / (beam * wp_naval_ocean_wake_STREAK_LENGTH);
    let braid = wp_naval_ocean_mx_noise_mx_noise_float(float3(along * 0.31 + 11.0, time * 0.02)) * 1.4
        + wp_naval_ocean_mx_noise_mx_noise_float(float3(along * 1.3 + 29.0, time * 0.04)) * 0.5;
    let across = band * wp_naval_ocean_wake_STREAKS_ACROSS + braid;
    let coarse = wp_naval_ocean_mx_noise_mx_noise_float(float3(across, along.x, along.y + time * 0.015));
    let fine = wp_naval_ocean_mx_noise_mx_noise_float(float3(across * 2.3 + 17.0, along.x * 2.6 + 5.0, along.y * 2.6 + time * 0.03));
    let flecks = wp_naval_ocean_mx_noise_mx_noise_float(float3(across * 4.1 + 41.0, along * 6.0 + time * 0.05));
    return clamp((coarse * 0.55 + fine * 0.35 + flecks * 0.25) * 1.35 + 0.5, 0.0, 1.0);
}



float wp_naval_ocean_wake_torn_foam(float cover, float pattern, float tear, float resolved) {
    let share = clamp(cover, 0.0, 1.0);
    let threshold = 1.0 - share;
    let width = max(min(tear, min(share, threshold)), 1e-4);
    return lerp(smoothstep(0.0, 1.0, share), smoothstep(threshold - width, threshold + width, pattern), resolved)
        * smoothstep(0.0, 1e-3, share);
}

struct wp_naval_ocean_wake_TrailSample {
    float foam;
    float bubbles;
    float slick;
    float young;
};wp_naval_ocean_wake_TrailSample wp_naval_ocean_wake_trail_read(float2 at, float footprint) {
    
    if (wp_naval_ocean_wake_wake.trail.x < 0.5) {
        return wp_naval_ocean_wake_TrailSample(0.0, 0.0, 0.0, 0.0);
    }
    let foam_start = wp_naval_ocean_wake_wake.shading[0].x;
    let foam_full = wp_naval_ocean_wake_wake.shading[0].y;
    let foam_cover = wp_naval_ocean_wake_wake.shading[0].z;
    let tear = wp_naval_ocean_wake_wake.shading[0].w;
    let bubble_start = wp_naval_ocean_wake_wake.shading[1].x;
    let bubble_full = wp_naval_ocean_wake_wake.shading[1].y;
    let bubble_share = wp_naval_ocean_wake_wake.shading[1].z;
    let bubble_tear = wp_naval_ocean_wake_wake.shading[1].w;
    let lobes = wp_naval_ocean_wake_wake.shading[2].x;
    let k = wp_naval_ocean_wake_wake.shading[2].y;
    let f = wp_naval_ocean_wake_wake.shading[2].z;
    let fine = wp_naval_ocean_wake_wake.shading[2].w;
    let slick_full = wp_naval_ocean_wake_wake.shading[3].x;
    let calm_share = wp_naval_ocean_wake_wake.shading[3].y;
    let residue = wp_naval_ocean_wake_wake.shading[3].z;
    var turbulence = 0.0;
    var slick = 0.0;
    
    var band = -1.0;
    var slick_band = -1.0;
    var beam = 10.0;
    var slick_beam = 10.0;
    var foam = 0.0;
    var bubbles = 0.0;
    var young = 0.0;
    var world = at;
    var strongest = -1;
    
    var slick_edge = 1.0;
    
    if (wp_naval_ocean_wake_within(at, wp_naval_ocean_wake_wake.trail_reach)) {
        
        world = at + float2(wp_naval_ocean_wake_sway(at, k, 1.3) + wp_naval_ocean_wake_sway(at.yx, k * 1.83, 4.1) * 0.5,
            wp_naval_ocean_wake_sway(at.yx, k * 1.19, 2.9) + wp_naval_ocean_wake_sway(at, k * 2.07, 0.7) * 0.5) * lobes;
        let count = int(wp_naval_ocean_wake_wake.trail.x);
        for (var i = 0; i < count; i++) {
            if (!wp_naval_ocean_wake_within(world, wp_naval_ocean_wake_wake.tiles[4 * wp_naval_ocean_wake_TILE_COUNT + i])) {
                continue;
            }
            let bounds = wp_naval_ocean_wake_wake.tiles[i];
            let slick_row = wp_naval_ocean_wake_wake.tiles[wp_naval_ocean_wake_TILE_COUNT + i];
            let slick_uv = (world - slick_row.xy) / wp_naval_ocean_wake_SLICK_EXTENT + 0.5;
            if (wp_naval_ocean_wake_within(world, wp_naval_ocean_wake_wake.tiles[3 * wp_naval_ocean_wake_TILE_COUNT + i]) && wp_naval_ocean_wake_inside_square(slick_uv)) {
                let wide = wp_sample_level(wp_naval_ocean_wake_trail_atlas, wp_naval_ocean_wake_wake_sampler, (slick_uv + bounds.zw) / wp_naval_ocean_wake_TILES, 0.0);
                let value = wide.g * wp_naval_ocean_wake_square_edge(slick_uv);
                if (value > slick) {
                    slick = value;
                    slick_band = wp_naval_ocean_wake_track_coordinate(wide.a);
                    slick_beam = max(slick_row.z, 1.0);
                }
            }
            let uv = (world - bounds.xy) / wp_naval_ocean_wake_WAKE_EXTENT + 0.5;
            if (wp_naval_ocean_wake_within(world, wp_naval_ocean_wake_wake.tiles[2 * wp_naval_ocean_wake_TILE_COUNT + i]) && wp_naval_ocean_wake_inside_square(uv)) {
                let tile = wp_sample_level(wp_naval_ocean_wake_trail_atlas, wp_naval_ocean_wake_wake_sampler, (uv + bounds.zw) / wp_naval_ocean_wake_TILES, 0.0);
                let value = tile.r * wp_naval_ocean_wake_square_edge(uv);
                if (value > turbulence) {
                    turbulence = value;
                    strongest = i;
                    beam = max(slick_row.z, 1.0);
                }
            }
        }
        
        
        if (strongest >= 0) {
            let bounds = wp_naval_ocean_wake_wake.tiles[strongest];
            let uv = (at - bounds.xy) / wp_naval_ocean_wake_WAKE_EXTENT + 0.5;
            band = wp_naval_ocean_wake_track_coordinate(wp_sample_level(wp_naval_ocean_wake_trail_atlas, wp_naval_ocean_wake_wake_sampler, (uv + bounds.zw) / wp_naval_ocean_wake_TILES, 0.0).b);
            if (band < 0.0) {
                
                
                let source = (world - bounds.xy) / wp_naval_ocean_wake_WAKE_EXTENT + 0.5;
                let there = wp_sample_level(wp_naval_ocean_wake_trail_atlas, wp_naval_ocean_wake_wake_sampler, (source + bounds.zw) / wp_naval_ocean_wake_TILES, 0.0).b;
                band = select(wp_naval_ocean_wake_track_coordinate(there) >= 0.0, wp_naval_ocean_wake_TRACK_RANGE, -1.0);
            }
        }
        let time = wp_naval_ocean_wake_wake.trail.y;
        
        let resolved = 1.0 - smoothstep(0.15, 0.6, footprint * f);
        if (turbulence > 0.01) {
            
            let coarse = 1.0 - fine;
            let eddies = wp_naval_ocean_mx_noise_mx_noise_float(float3(world * f, time * 0.05)) * (coarse * 0.56)
                + wp_naval_ocean_mx_noise_mx_noise_float(float3(world * (f * 2.4) + 17.0, time * 0.09)) * (coarse * 0.44)
                + wp_naval_ocean_mx_noise_mx_noise_float(float3(world * (f * 6.0) + 41.0, time * 0.16)) * fine;
            var pattern = clamp(eddies * 1.3 + 0.5, 0.0, 1.0);
            young = smoothstep(wp_naval_ocean_wake_YOUNG_START, wp_naval_ocean_wake_YOUNG_FULL, turbulence);
            if (band < 0.0) {
                
                young = smoothstep(wp_naval_ocean_wake_SPLASH_YOUNG, 1.0, turbulence);
            }
            var cover = smoothstep(foam_start, foam_full, turbulence) * foam_cover;
            var aerated = 1.0;
            if (band >= 0.0) {
                
                let wander = 1.0 + (wp_naval_ocean_mx_noise_mx_noise_float(float3(world / (beam * 2.2), time * 0.01)) * 0.7
                    + wp_naval_ocean_mx_noise_mx_noise_float(float3(world / (beam * 0.6) + 7.0, time * 0.02)) * 0.3) * wp_naval_ocean_wake_EDGE_WANDER;
                let across = band * wander;
                
                let streaks = wp_naval_ocean_wake_wake_streaks(band, world, beam, time);
                let middle = 1.0 - smoothstep(wp_naval_ocean_wake_CORE_WIDTH * 0.35, wp_naval_ocean_wake_CORE_WIDTH, across);
                let inside = 1.0 - smoothstep(0.75, 1.0, across);
                let edge = exp(-pow((across - wp_naval_ocean_wake_EDGE_AT) / wp_naval_ocean_wake_EDGE_WIDTH, 2.0));
                let old_cover = smoothstep(0.0, foam_full, turbulence)
                    * max(max(middle * wp_naval_ocean_wake_CORE_COVER, inside * wp_naval_ocean_wake_LACE_COVER), edge * wp_naval_ocean_wake_EDGE_COVER);
                
                
                pattern = lerp(streaks, lerp(pattern, streaks, wp_naval_ocean_wake_YOUNG_STREAKS), young);
                let young_cover = cover * (1.0 - smoothstep(0.35, 0.9, across) * wp_naval_ocean_wake_YOUNG_SIDES) * (1.0 - smoothstep(0.8, 1.1, across));
                cover = lerp(old_cover, max(young_cover, edge * wp_naval_ocean_wake_EDGE_COVER), young);
                
                
                let patches = smoothstep(0.2, 0.8, streaks * 0.5 + (eddies * 0.5 + 0.5) * 0.5);
                aerated = (1.0 - smoothstep(wp_naval_ocean_wake_BUBBLES_INSIDE, 1.1, across)) * lerp(1.0, lerp(0.35, 1.0, patches), 1.0 - young)
                    * lerp(wp_naval_ocean_wake_OLD_BUBBLES, 1.0, young);
            }
            if (band < 0.0) {
                
                
                
                let mottle = wp_naval_ocean_mx_noise_mx_noise_float(float3(world * (f / wp_naval_ocean_wake_SPLASH_MOTTLE) + 53.0, time * 0.03)) * 0.9
                    + eddies * 0.35;
                foam = cover * lerp(wp_naval_ocean_wake_SPLASH_THINNEST, 1.0, clamp(mottle + 0.6, 0.0, 1.0));
                pattern = clamp(mottle * 0.8 + 0.5, 0.0, 1.0);
            } else {
                foam = wp_naval_ocean_wake_torn_foam(cover, pattern, max(tear, wp_naval_ocean_wake_WAKE_TEAR), resolved);
            }
            bubbles = smoothstep(bubble_start, bubble_full, turbulence + eddies * bubble_tear) * (pattern * 0.4 + 0.6)
                * bubble_share * aerated;
        }
        
        
        if (slick > 0.01 && slick_band < 0.0) {
            slick_edge = 0.0;
        }
        if (slick > 0.01 && slick_band >= 0.0) {
            
            let wander = 1.0 + wp_naval_ocean_mx_noise_mx_noise_float(float3(world / (slick_beam * 3.1) + 23.0, time * 0.01)) * wp_naval_ocean_wake_EDGE_WANDER;
            let across = slick_band * wander;
            slick_edge = 1.0 - smoothstep(0.45, 1.0, across);
            
            let strength = smoothstep(0.0, 0.6, slick);
            let middle = 1.0 - smoothstep(wp_naval_ocean_wake_RESIDUAL_WIDTH * 0.4, wp_naval_ocean_wake_RESIDUAL_WIDTH, across);
            let streaks = wp_naval_ocean_wake_wake_streaks(slick_band * 0.5, world, slick_beam, time);
            let residual = wp_naval_ocean_wake_torn_foam(strength * middle * wp_naval_ocean_wake_RESIDUAL_COVER, streaks, tear, resolved);
            foam = max(foam, residual * (1.0 - young));
            let patches = smoothstep(0.25, 0.75, streaks);
            bubbles = max(bubbles, strength * (1.0 - smoothstep(0.2, 0.75, across)) * lerp(0.5, 1.0, patches) * residue);
        }
    }
    let calm = smoothstep(0.0, max(slick_full, 1e-6), slick) * slick_edge;
    return wp_naval_ocean_wake_TrailSample(foam, bubbles, calm * calm_share, young);
}



float wp_naval_ocean_wake_torpedo_foam(float2 at) {
    if (wp_naval_ocean_wake_wake.trail.w < 0.5) {
        return 0.0;
    }
    let uv = (at - wp_naval_ocean_wake_wake.torpedo.xy) / wp_naval_ocean_wake_WAKE_EXTENT + 0.5;
    var energy = 0.0;
    if (uv.x > 0.0 && uv.x < 1.0 && uv.y > 0.0 && uv.y < 1.0) {
        let coverage = wp_sample_level(wp_naval_ocean_wake_torpedo_field, wp_naval_ocean_wake_wake_sampler, uv, 0.0).r;
        if (coverage > 0.01) {
            
            let time = wp_naval_ocean_wake_wake.trail.z;
            let clumps = wp_naval_ocean_mx_noise_mx_noise_float(float3(at * 0.32, time * 0.12));
            let patches = wp_naval_ocean_mx_noise_mx_noise_float(float3(at * 0.09 + 31.0, time * 0.05));
            let edge = smoothstep(0.0, 0.03, uv.x) * (1.0 - smoothstep(0.97, 1.0, uv.x)) * smoothstep(0.0, 0.03, uv.y)
                * (1.0 - smoothstep(0.97, 1.0, uv.y));
            energy = coverage * clamp(clumps * 0.55 + patches * 0.5 + 0.74, 0.3, 1.0) * edge;
        }
    }
    return energy;
}





float wp_naval_ocean_wake_hull_foam(float x, float z, float3 world) {
    var foam = 0.0;
    let wp_point = float4(world, 1.0);
    let eye = wp_naval_camera_camera.position.xyz;
    let range = max(length(float3(eye.x - x, eye.y, eye.z - z)), 1.0);
    
    let finest = range * wp_naval_ocean_wake_wake.hull.z / max(abs(eye.y) / range, 0.04) * 3.0;
    let count = int(wp_naval_ocean_wake_wake.hull.x);
    for (var i = 0; i < count; i++) {
        let base = i * wp_naval_ocean_wake_HULL_STRIDE;
        let bound = wp_naval_ocean_wake_wake.hull_data[base];
        let dx = world.x - bound.x;
        let dz = world.z - bound.y;
        if (dx * dx + dz * dz >= bound.z) {
            continue;
        }
        let shape = wp_naval_ocean_wake_wake.hull_data[base + 4];
        let drive = wp_naval_ocean_wake_wake.hull_data[base + 5];
        let lx = dot(wp_naval_ocean_wake_wake.hull_data[base + 1], wp_point);
        let lz = dot(wp_naval_ocean_wake_wake.hull_data[base + 3], wp_point);
        let width = drive.z;
        let hull_length = drive.w;
        let half = shape.z;
        if (!(abs(lx) < half + width * 3.0 && lz > shape.w - width * 3.0 - shape.y
            && lz < shape.w + hull_length + width * 3.0 + shape.y)) {
            continue;
        }
        
        let ly = dot(wp_naval_ocean_wake_wake.hull_data[base + 2], wp_point);
        let level = clamp((ly - wp_naval_ocean_wake_PROFILE_LOWEST) / wp_naval_ocean_wake_PROFILE_LEVEL_STEP, 0.0, float(wp_naval_ocean_wake_PROFILE_LEVELS - 1));
        let lower = min(floor(level), float(wp_naval_ocean_wake_PROFILE_LEVELS - 2));
        let rise = level - lower;
        let station = clamp((lz - shape.x) / shape.y, 0.0, float(wp_naval_ocean_wake_PROFILE_STATIONS - 1));
        let first = min(floor(station), float(wp_naval_ocean_wake_PROFILE_STATIONS - 2));
        let along = station - first;
        let cell = base + wp_naval_ocean_wake_HULL_PROFILE + int(lower) * wp_naval_ocean_wake_PROFILE_STATIONS + int(first);
        let below = wp_naval_ocean_wake_wake.hull_data[cell];
        let above = wp_naval_ocean_wake_wake.hull_data[cell + wp_naval_ocean_wake_PROFILE_STATIONS];
        let breadth = lerp(lerp(below.xy, below.zw, along), lerp(above.xy, above.zw, along), rise);
        
        let edge = select(lx >= 0.0, lx - breadth.x, -lx - breadth.y);
        let blurred = max(width, finest);
        let across = (edge - blurred * 0.3) / blurred;
        let wp_line = exp(-(across * across)) * smoothstep(-0.6, 0.0, edge) * (width / blurred);
        let from_bow = max((lz - shape.w) / hull_length, 0.0);
        let strength = drive.x + drive.y * (1.0 - smoothstep(0.0, wp_naval_ocean_wake_wake.hull.w, from_bow));
        let white = wp_line * strength;
        if (white > 0.01) {
            
            let time = wp_naval_ocean_wake_wake.hull.y;
            let strands = wp_naval_ocean_mx_noise_mx_noise_float(float3(x * 0.21, z * 0.21, time * 0.35));
            let flecks = wp_naval_ocean_mx_noise_mx_noise_float(float3(x * 0.63 + 5.0, z * 0.63, time * 0.8));
            
            let detail = 1.0 - smoothstep(1.5, 6.0, finest);
            let noise = (strands * 0.6 + flecks * 0.4) * detail;
            foam = max(foam, smoothstep(0.1, 0.7, white + noise * 0.6) * min(white, 0.55));
        }
    }
    return foam;
}



static const int wp_naval_ocean_wake_HULL_SIDES = wp_naval_ocean_wake_HULL_PROFILE + wp_naval_ocean_wake_PROFILE_LEVELS * wp_naval_ocean_wake_PROFILE_STATIONS;
static const float wp_naval_ocean_wake_PI = 3.141592653589793;

static const float wp_naval_ocean_wake_SHELTER_FADE = 3.0;
static const float wp_naval_ocean_wake_SHELTER_REACH = 5.0;

static const float wp_naval_ocean_wake_MIRROR_EDGE = 0.02;


float wp_naval_ocean_wake_side_top(int base, float station, bool starboard) {
    let first = min(floor(station), float(wp_naval_ocean_wake_PROFILE_STATIONS - 2));
    let along = station - first;
    let cell = wp_naval_ocean_wake_wake.hull_data[base + wp_naval_ocean_wake_HULL_SIDES + int(first)];
    let height = lerp(cell.xy, cell.zw, along);
    return select(starboard, height.x, height.y);
}




float wp_naval_ocean_wake_side_height(int base, float station, bool starboard, float3 local, float breadth, float3 up) {
    let top = float3(select(starboard, breadth, -breadth), wp_naval_ocean_wake_side_top(base, station, starboard), local.z);
    return max(dot(up, top - local), 0.0);
}



float wp_naval_ocean_wake_wall_end(float x, float k) {
    return atan(x) - atan(x * k) * k;
}




float4 wp_naval_ocean_wake_hull_shelter(float3 world, float3 direction, float spread) {
    var open = 1.0;
    var mirror = 0.0;
    var outward = float2(0.0);
    var dominant = 0.0;
    let wp_point = float4(world, 1.0);
    let ray = float4(direction, 0.0);
    let edge_softness = max(spread, wp_naval_ocean_wake_MIRROR_EDGE);
    let count = int(wp_naval_ocean_wake_wake.hull.x);
    for (var i = 0; i < count; i++) {
        let base = i * wp_naval_ocean_wake_HULL_STRIDE;
        let bound = wp_naval_ocean_wake_wake.hull_data[base];
        let dx = world.x - bound.x;
        let dz = world.z - bound.y;
        if (dx * dx + dz * dz >= bound.w) {
            continue;
        }
        let across = wp_naval_ocean_wake_wake.hull_data[base + 1];
        let row_y = wp_naval_ocean_wake_wake.hull_data[base + 2];
        let row_z = wp_naval_ocean_wake_wake.hull_data[base + 3];
        let shape = wp_naval_ocean_wake_wake.hull_data[base + 4];
        let drive = wp_naval_ocean_wake_wake.hull_data[base + 5];
        let shelter = wp_naval_ocean_wake_wake.hull_data[base + 6];
        let lx = dot(across, wp_point);
        let ly = dot(row_y, wp_point);
        let lz = dot(row_z, wp_point);
        let bow = shape.w;
        let stern = shape.w + drive.w;
        let starboard = lx >= 0.0;
        let strength = shelter.x;
        let reach = shelter.y;
        
        if (!(abs(lx) < shape.z + reach && lz > bow - reach && lz < stern + reach)) {
            continue;
        }
        let first_station = (bow - shape.x) / shape.y;
        let last_station = (stern - shape.x) / shape.y;
        
        let station = clamp((lz - shape.x) / shape.y, first_station, last_station);
        let first = min(floor(station), float(wp_naval_ocean_wake_PROFILE_STATIONS - 2));
        let along = station - first;
        let level = clamp((ly - wp_naval_ocean_wake_PROFILE_LOWEST) / wp_naval_ocean_wake_PROFILE_LEVEL_STEP, 0.0, float(wp_naval_ocean_wake_PROFILE_LEVELS - 1));
        let lower = min(floor(level), float(wp_naval_ocean_wake_PROFILE_LEVELS - 2));
        let rise = level - lower;
        let cell = base + wp_naval_ocean_wake_HULL_PROFILE + int(lower) * wp_naval_ocean_wake_PROFILE_STATIONS + int(first);
        let below = wp_naval_ocean_wake_wake.hull_data[cell];
        let above = wp_naval_ocean_wake_wake.hull_data[cell + wp_naval_ocean_wake_PROFILE_STATIONS];
        let breadth = lerp(lerp(below.xy, below.zw, along), lerp(above.xy, above.zw, along), rise);
        let side = select(starboard, breadth.x, breadth.y);
        let out_dist = max(abs(lx) - side, 0.05);
        let up = float3(across.y, row_y.y, row_z.y);
        let wall = wp_naval_ocean_wake_side_height(base, station, starboard, float3(lx, ly, lz), side, up);
        let fade = (1.0 - smoothstep(wall * wp_naval_ocean_wake_SHELTER_FADE, wall * wp_naval_ocean_wake_SHELTER_REACH + 1e-3, out_dist)) * strength;
        
        let ratio = wall / out_dist;
        let k = 1.0 / sqrt(ratio * ratio + 1.0);
        let hidden = clamp((wp_naval_ocean_wake_wall_end((lz - bow) / out_dist, k) + wp_naval_ocean_wake_wall_end((stern - lz) / out_dist, k)) / (2.0 * wp_naval_ocean_wake_PI), 0.0, 0.5);
        let hides = hidden * fade;
        open *= 1.0 - hides;
        
        let local = float3(dot(across, ray), dot(row_y, ray), dot(row_z, ray));
        let toward = select(starboard, -local.x, local.x);
        let flat_length = max(length(local.xz), 1e-4);
        let travel = min(out_dist / max(toward, 1e-3), 4000.0);
        let hit = lz + local.z * travel;
        let hit_station = clamp((hit - shape.x) / shape.y, first_station, last_station);
        
        let top = atan2(max(wp_naval_ocean_wake_side_top(base, hit_station, starboard) - ly, 0.0), travel * flat_length) - atan2(max(local.y, 0.0), flat_length);
        let ends = smoothstep(bow - shape.y, bow + shape.y, hit) * (1.0 - smoothstep(stern - shape.y, stern + shape.y, hit));
        let met = smoothstep(-edge_softness, edge_softness, top) * smoothstep(0.0, 0.05, toward) * ends * fade;
        mirror = max(mirror, met);
        
        if (max(met, hides) > dominant) {
            dominant = max(met, hides);
            outward = normalize(across.xz * select(starboard, 1.0, -1.0) + float2(1e-6, 0.0));
        }
    }
    return float4(1.0 - open, mirror, outward);
}



static const float wp_naval_ocean_wake_HULL_ALBEDO = 0.3;
static const float wp_naval_ocean_wake_SIDE_SKY = 0.5;
static const float wp_naval_ocean_wake_SIDE_SUN = 1.0;

struct wp_naval_ocean_wake_HullShelter {
    float3 irradiance;
    float sky_share;
    float3 side_radiance;
    float mirrored;
};wp_naval_ocean_wake_HullShelter wp_naval_ocean_wake_shelter_light(float4 shelter, float3 irradiance, float3 sun_irradiance, float3 sun) {
    let hidden = shelter.x;
    let outward = float3(shelter.z, 0.0, shelter.w);
    let sunlit = sun_irradiance * (max(dot(outward, sun), 0.0) * smoothstep(-0.1, 0.05, sun.y) * wp_naval_ocean_wake_SIDE_SUN);
    let side = (irradiance * wp_naval_ocean_wake_SIDE_SKY + sunlit) * wp_naval_ocean_wake_HULL_ALBEDO;
    return wp_naval_ocean_wake_HullShelter(lerp(irradiance, side, hidden), 1.0 - hidden * (1.0 - wp_naval_ocean_wake_HULL_ALBEDO * wp_naval_ocean_wake_SIDE_SKY), side / wp_naval_ocean_wake_PI, shelter.y);
}


float3 wp_naval_ocean_wake_shelter_reflect(wp_naval_ocean_wake_HullShelter contact, float3 sky) {
    return lerp(sky, min(sky, contact.side_radiance), contact.mirrored);
}




float wp_naval_ocean_wake_wake_height(float2 xz) {
    return wp_naval_ocean_wake_wake_field(xz).x + wp_naval_ocean_wake_bow_waves(xz.x, xz.y, true).height;
}

struct wp_naval_ocean_wake_WakeSurface {
    float3 normal;
    float foam;
    float bubbles;
    float slick;
    float young;
    float variance;
};wp_naval_ocean_wake_WakeSurface wp_naval_ocean_wake_wake_surface(float2 xz, float3 world, float footprint) {
    let field = wp_naval_ocean_wake_wake_field(xz);
    let base = normalize(float3(-field.y, 1.0, -field.z));
    let bow = wp_naval_ocean_wake_bow_waves(xz.x, xz.y, false);
    let normal = normalize(float3(base.x - bow.slope.x * base.y, base.y, base.z - bow.slope.y * base.y));
    let trail = wp_naval_ocean_wake_trail_read(xz, footprint);
    let fresh = max(max(max(field.w, 0.0), wp_naval_ocean_wake_torpedo_foam(xz)), wp_naval_ocean_wake_hull_foam(xz.x, xz.y, world));
    let other = max(fresh, bow.foam);
    
    
    let young = select(trail.foam > other, trail.young, select(bow.foam > fresh, bow.young, 1.0));
    return wp_naval_ocean_wake_WakeSurface(normal, max(other, trail.foam), max(trail.bubbles, bow.bubbles), trail.slick, young, bow.variance);
}













struct wp_naval_ocean_waves_WaveUniforms {
    float4 tile;
    float4 texels;
    float4 longest;
    float4 slopes;
    float4 slope_lengths;
    float4 gates;
    float4 gust_shares;
    float4 groups[3];
    float4 tail;
    float4 info;
    float4 wind;
    float4 gusts;
    float4 sea;
    float4 slick_shares;
    float4 wp_naval_ocean_waves_shore_heights;
    float4 wp_naval_ocean_waves_shore_exposure;
    float4 shore_waves;
    float4 shore;
    float4 shore_fetch[16];
};struct wp_naval_ocean_waves_HullSea {
    float4 slots[32];
    float4 wp_naval_ocean_waves_waves[2];
    float4 swell[16];
    float4 origin;
    float4 count;
    float4 clock;
};[[vk::binding(0, 2)]] Texture2DArray<float4> wp_naval_ocean_waves_field_displacement : register(t0, space2);
[[vk::binding(1, 2)]] Texture2DArray<float4> wp_naval_ocean_waves_field_derivatives : register(t1, space2);
[[vk::binding(2, 2)]] Texture2DArray<float4> wp_naval_ocean_waves_field_extras : register(t2, space2);
[[vk::binding(3, 2)]] SamplerState wp_naval_ocean_waves_field_sampler : register(s3, space2);
[[vk::binding(4, 2)]] ConstantBuffer<wp_naval_ocean_waves_WaveUniforms> wp_naval_ocean_waves_waves : register(b4, space2);
[[vk::binding(5, 2)]] ConstantBuffer<wp_naval_ocean_waves_HullSea> wp_naval_ocean_waves_hull_sea : register(b5, space2);


[[vk::binding(6, 2)]] Texture2D<float4> wp_naval_ocean_waves_shore_heights : register(t6, space2);
[[vk::binding(7, 2)]] Texture2D<float4> wp_naval_ocean_waves_shore_exposure : register(t7, space2);
[[vk::binding(8, 2)]] SamplerState wp_naval_ocean_waves_shore_sampler : register(s8, space2);

static const float wp_naval_ocean_waves_PI = 3.141592653589793;
static const uint wp_naval_ocean_waves_GROUP_SEED = 101u;
static const float wp_naval_ocean_waves_GROUP_EDGE = 0.06;

static const float wp_naval_ocean_waves_OLDEST = 6.0;

static const int wp_naval_ocean_waves_INVERSION_STEPS = 6;
static const float wp_naval_ocean_waves_INVERSION_DAMPING = 0.7;

float2 wp_naval_ocean_waves_field_uv(float2 xz, int i) {
    return xz / wp_naval_ocean_waves_waves.tile[i] + 0.5 / wp_naval_ocean_waves_waves.info.z;
}









static const float wp_naval_ocean_waves_SCATTER_CELL = 0.93;
static const uint wp_naval_ocean_waves_SCATTER_SEED = 211u;
static const float wp_naval_ocean_waves_SCATTER_FLOOR = 0.02;



struct wp_naval_ocean_waves_Scatter {
    float2 uv_a;
    float2 uv_b;
    float2 uv_c;
    float3 weights;
};float2 wp_naval_ocean_waves_scatter_shift(float2 vertex, int i) {
    let x = int(vertex.x);
    let y = int(vertex.y);
    let seed = wp_naval_ocean_noise_noise_seed(wp_naval_ocean_waves_SCATTER_SEED + uint(i));
    return float2(wp_naval_ocean_noise_noise_hash(x, y, seed), wp_naval_ocean_noise_noise_hash(x, y, seed ^ 0x5bd1e995u));
}

wp_naval_ocean_waves_Scatter wp_naval_ocean_waves_scatter(float2 xz, int i) {
    let uv = wp_naval_ocean_waves_field_uv(xz, i);
    if (i >= 2) {
        return wp_naval_ocean_waves_Scatter(uv, uv, uv, float3(1.0, 0.0, 0.0));
    }
    let p = float2(xz.x * 0.8 - xz.y * 0.6, xz.x * 0.6 + xz.y * 0.8) / (wp_naval_ocean_waves_waves.tile[i] * wp_naval_ocean_waves_SCATTER_CELL);
    
    let skewed = float2(p.x - p.y * 0.57735027, p.y * 1.15470054);
    let base = floor(skewed);
    let f = skewed - base;
    let z = 1.0 - f.x - f.y;
    var barycentric = float3(-z, 1.0 - f.y, 1.0 - f.x);
    var first = base + float2(1.0, 1.0);
    if (z > 0.0) {
        barycentric = float3(z, f.y, f.x);
        first = base;
    }
    let second = base + select(z > 0.0, float2(0.0, 1.0), float2(1.0, 0.0));
    let third = base + select(z > 0.0, float2(1.0, 0.0), float2(0.0, 1.0));
    let squared = barycentric * barycentric;
    let raised = squared * barycentric;
    let kept = select(raised < float3(max(raised.x, max(raised.y, raised.z)) * wp_naval_ocean_waves_SCATTER_FLOOR), float3(0.0), raised);
    return wp_naval_ocean_waves_Scatter(uv + wp_naval_ocean_waves_scatter_shift(first, i), uv + wp_naval_ocean_waves_scatter_shift(second, i), uv + wp_naval_ocean_waves_scatter_shift(third, i),
        kept / length(kept));
}


struct wp_naval_ocean_waves_Copies {
    float4 a;
    float4 b;
    float4 c;
};wp_naval_ocean_waves_Copies wp_naval_ocean_waves_copies_level(Texture2DArray<float4> map, wp_naval_ocean_waves_Scatter at, int i, float level) {
    var read = wp_naval_ocean_waves_Copies(float4(0.0), float4(0.0), float4(0.0));
    if (at.weights.x > 0.0) {
        read.a = wp_sample_level(map, wp_naval_ocean_waves_field_sampler, at.uv_a, i, level);
    }
    if (at.weights.y > 0.0) {
        read.b = wp_sample_level(map, wp_naval_ocean_waves_field_sampler, at.uv_b, i, level);
    }
    if (at.weights.z > 0.0) {
        read.c = wp_sample_level(map, wp_naval_ocean_waves_field_sampler, at.uv_c, i, level);
    }
    return read;
}


wp_naval_ocean_waves_Copies wp_naval_ocean_waves_copies_grad(Texture2DArray<float4> map, wp_naval_ocean_waves_Scatter at, int i, float2 dx, float2 dy) {
    var read = wp_naval_ocean_waves_Copies(float4(0.0), float4(0.0), float4(0.0));
    if (at.weights.x > 0.0) {
        read.a = wp_sample_grad(map, wp_naval_ocean_waves_field_sampler, at.uv_a, i, dx, dy);
    }
    if (at.weights.y > 0.0) {
        read.b = wp_sample_grad(map, wp_naval_ocean_waves_field_sampler, at.uv_b, i, dx, dy);
    }
    if (at.weights.z > 0.0) {
        read.c = wp_sample_grad(map, wp_naval_ocean_waves_field_sampler, at.uv_c, i, dx, dy);
    }
    return read;
}


float4 wp_naval_ocean_waves_mix_zero(wp_naval_ocean_waves_Copies read, wp_naval_ocean_waves_Scatter at) {
    return read.a * at.weights.x + read.b * at.weights.y + read.c * at.weights.z;
}


float4 wp_naval_ocean_waves_mix_mean(wp_naval_ocean_waves_Copies read, wp_naval_ocean_waves_Scatter at) {
    let shares = at.weights * at.weights;
    return read.a * shares.x + read.b * shares.y + read.c * shares.z;
}



float wp_naval_ocean_waves_mix_variance(wp_naval_ocean_waves_Copies extras, wp_naval_ocean_waves_Copies derivatives, wp_naval_ocean_waves_Scatter at) {
    let shares = at.weights * at.weights;
    return max(extras.a.z - dot(derivatives.a.xy, derivatives.a.xy), 0.0) * shares.x
        + max(extras.b.z - dot(derivatives.b.xy, derivatives.b.xy), 0.0) * shares.y
        + max(extras.c.z - dot(derivatives.c.xy, derivatives.c.xy), 0.0) * shares.z;
}




float wp_naval_ocean_waves_breaking_group(float2 xz, float foam, float bubbles, int i) {
    let group = wp_naval_ocean_waves_waves.groups[i];
    let wind = wp_naval_ocean_waves_waves.wind.xy;
    let fresh = clamp(bubbles / max(foam, 1e-5), exp(-wp_naval_ocean_waves_OLDEST), 1.0);
    let born = wp_naval_ocean_waves_waves.wind.z + log(fresh) * group.w;
    let along = dot(xz, wind) - born * group.z;
    let across = dot(xz, float2(-wind.y, wind.x));
    let cut = wp_naval_ocean_waves_waves.wind.w;
    return smoothstep(cut - wp_naval_ocean_waves_GROUP_EDGE, cut + wp_naval_ocean_waves_GROUP_EDGE, wp_naval_ocean_noise_value_noise(float2(along, across) * group.xy, wp_naval_ocean_waves_GROUP_SEED + uint(i)));
}




struct wp_naval_ocean_waves_Shore {
    float4 scales;
    float depth;
    float arriving;
};static const float wp_naval_ocean_waves_SHORE_BREAKING = 0.42;
static const float wp_naval_ocean_waves_SHORE_DEEP = 1.0e4;
static const float wp_naval_ocean_waves_SHORE_OPEN_KM = 100.0;

static const float wp_naval_ocean_waves_SHORE_FETCH_LEAST_KM = 0.05;
static const float wp_naval_ocean_waves_SHORE_FETCH_LAST = 15.0;


static const float wp_naval_ocean_waves_SURF_GRAVITY = 9.81;
static const float wp_naval_ocean_waves_SURF_GENTLEST = 0.005;
static const float wp_naval_ocean_waves_SURF_TEAR = 22.0;

static const float wp_naval_ocean_waves_SURF_RESIDUE = 0.3;


static const float wp_naval_ocean_waves_SURF_LINE_MEAN = 0.434;
static const float wp_naval_ocean_waves_SURF_TORN_MEAN = 0.65;

bool wp_naval_ocean_waves_shore_inside(float2 uv) {
    return all(uv >= float2(0.0)) && all(uv <= float2(1.0));
}

float2 wp_naval_ocean_waves_shore_height(float2 uv) {
    let height = wp_sample_level(wp_naval_ocean_waves_shore_heights, wp_naval_ocean_waves_shore_sampler, uv, 0.0).rg;
    return float2(height.x / max(height.y, 0.5), height.y);
}

wp_naval_ocean_waves_Shore wp_naval_ocean_waves_shore_at(float2 xz) {
    if (wp_naval_ocean_waves_waves.shore.x < 0.5) {
        return wp_naval_ocean_waves_Shore(float4(1.0), wp_naval_ocean_waves_SHORE_DEEP, 0.0);
    }
    let heights_uv = (xz - wp_naval_ocean_waves_waves.shore_heights.xy) * wp_naval_ocean_waves_waves.shore_heights.zw;
    var depth = wp_naval_ocean_waves_SHORE_DEEP;
    if (wp_naval_ocean_waves_shore_inside(heights_uv)) {
        let height = wp_naval_ocean_waves_shore_height(heights_uv);
        depth = select(height.y >= 0.5, -height.x, wp_naval_ocean_waves_SHORE_DEEP);
    }
    let exposure_uv = (xz - wp_naval_ocean_waves_waves.shore_exposure.xy) * wp_naval_ocean_waves_waves.shore_exposure.zw;
    var fetch = float2(wp_naval_ocean_waves_SHORE_OPEN_KM);
    if (wp_naval_ocean_waves_shore_inside(exposure_uv)) {
        fetch = wp_sample_level(wp_naval_ocean_waves_shore_exposure, wp_naval_ocean_waves_shore_sampler, exposure_uv, 0.0).rg;
    }
    
    let entry = clamp(log(max(fetch.x, 1e-4) / wp_naval_ocean_waves_SHORE_FETCH_LEAST_KM) / log(wp_naval_ocean_waves_SHORE_OPEN_KM / wp_naval_ocean_waves_SHORE_FETCH_LEAST_KM)
        * wp_naval_ocean_waves_SHORE_FETCH_LAST, 0.0, wp_naval_ocean_waves_SHORE_FETCH_LAST);
    let below = min(uint(entry), uint(wp_naval_ocean_waves_SHORE_FETCH_LAST) - 1u);
    var scales = lerp(wp_naval_ocean_waves_waves.shore_fetch[below], wp_naval_ocean_waves_waves.shore_fetch[below + 1u], entry - float(below));
    
    let fill = 1.0 - exp(-max(fetch.y, 0.0) * wp_naval_ocean_waves_waves.shore.z);
    scales.w = min(fill / (1.0 - exp(-wp_naval_ocean_waves_SHORE_OPEN_KM * wp_naval_ocean_waves_waves.shore.z)), 1.0);
    let arriving = length(wp_naval_ocean_waves_waves.shore_waves * scales);
    
    scales = min(scales, wp_naval_ocean_waves_SHORE_BREAKING * max(depth, 0.0) / max(wp_naval_ocean_waves_waves.shore_waves, float4(1e-3)));
    return wp_naval_ocean_waves_Shore(scales, depth, arriving);
}



float wp_naval_ocean_waves_shore_whitecaps(wp_naval_ocean_waves_Shore shore) {
    let open = dot(wp_naval_ocean_waves_waves.shore_waves.xyz, wp_naval_ocean_waves_waves.shore_waves.xyz);
    if (wp_naval_ocean_waves_waves.shore.x < 0.5 || open <= 0.0) {
        return 1.0;
    }
    let kept = shore.scales.xyz * wp_naval_ocean_waves_waves.shore_waves.xyz;
    return dot(kept, kept) / open;
}


float wp_naval_ocean_waves_shore_slope(float2 xz, float bed) {
    let size = float2(wp_dims(wp_naval_ocean_waves_shore_heights));
    let uv = (xz - wp_naval_ocean_waves_waves.shore_heights.xy) * wp_naval_ocean_waves_waves.shore_heights.zw;
    let du = float2(1.0 / size.x, 0.0);
    let dv = float2(0.0, 1.0 / size.y);
    let right = wp_naval_ocean_waves_shore_height(uv + du);
    let left = wp_naval_ocean_waves_shore_height(uv - du);
    let next = wp_naval_ocean_waves_shore_height(uv + dv);
    let prev = wp_naval_ocean_waves_shore_height(uv - dv);
    let forward_valid = float2(right.y, next.y) >= float2(0.5);
    let backward_valid = float2(left.y, prev.y) >= float2(0.5);
    let forward = select(forward_valid, float2(right.x, next.x), float2(bed));
    let backward = select(backward_valid, float2(left.x, prev.x), float2(bed));
    
    let steps = float2(select(forward_valid.x && backward_valid.x, 2.0, 1.0),
        select(forward_valid.y && backward_valid.y, 2.0, 1.0));
    return length((forward - backward) * size * wp_naval_ocean_waves_waves.shore_heights.zw / steps);
}








float2 wp_naval_ocean_waves_surf(float2 xz, wp_naval_ocean_waves_Shore shore, float across, float along) {
    let breaking = shore.arriving / wp_naval_ocean_waves_SHORE_BREAKING;
    let frequency = wp_naval_ocean_waves_waves.shore.y;
    if (breaking < 0.1 || shore.depth <= 0.0 || shore.depth >= breaking || frequency <= 0.0) {
        return float2(0.0);
    }
    let depth = shore.depth;
    let slope = clamp(wp_naval_ocean_waves_shore_slope(xz, -depth), wp_naval_ocean_waves_SURF_GENTLEST, 1.0);
    let phase = wp_naval_ocean_waves_waves.shore.w + frequency * 2.0 * sqrt(depth) / (slope * sqrt(wp_naval_ocean_waves_SURF_GRAVITY));
    let spacing = 6.2831853 * sqrt(wp_naval_ocean_waves_SURF_GRAVITY * depth) / frequency;
    let resolved = smoothstep(2.0, 6.0, spacing / max(across, 1e-3));
    let wp_line = lerp(wp_naval_ocean_waves_SURF_LINE_MEAN, smoothstep(0.35, 0.85, 0.5 + 0.5 * cos(phase)), resolved);
    let which = floor(phase / 6.2831853 + 0.5);
    let tear = wp_naval_ocean_noise_value_noise(xz / wp_naval_ocean_waves_SURF_TEAR + float2(which * 7.31, which * 3.17), 613u);
    let tear_shown = (1.0 - smoothstep(wp_naval_ocean_waves_SURF_TEAR * 0.25, wp_naval_ocean_waves_SURF_TEAR * 0.6, along)) * resolved;
    let fresh = wp_line * lerp(wp_naval_ocean_waves_SURF_TORN_MEAN, smoothstep(0.2, 0.5, tear), tear_shown);
    let zone = smoothstep(1.0, 0.75, depth / breaking);
    return float2(lerp(wp_naval_ocean_waves_SURF_RESIDUE, 1.0, fresh), fresh) * zone;
}


float2 wp_naval_ocean_waves_surf_at(float2 xz, float across, float along) {
    if (wp_naval_ocean_waves_waves.shore.x < 0.5) {
        return float2(0.0);
    }
    return wp_naval_ocean_waves_surf(xz, wp_naval_ocean_waves_shore_at(xz), across, along);
}



float4 wp_naval_ocean_waves_long_wave(Texture2DArray<float4> map, float2 xz, float fine) {
    let level = clamp(max(fine, wp_naval_ocean_waves_hull_sea.origin.z), 0.0, wp_naval_ocean_waves_waves.info.x);
    let at = wp_naval_ocean_waves_scatter(xz, 0);
    return wp_naval_ocean_waves_mix_zero(wp_naval_ocean_waves_copies_level(map, at, 0, level), at) * wp_naval_ocean_waves_hull_sea.origin.w;
}


bool wp_naval_ocean_waves_hull_sea_everywhere() {
    return wp_naval_ocean_waves_hull_sea.count.y > 0.5;
}



float wp_naval_ocean_waves_hull_weight(float2 xz) {
    if (wp_naval_ocean_waves_hull_sea_everywhere()) {
        return 1.0;
    }
    var keep = 1.0;
    let count = int(wp_naval_ocean_waves_hull_sea.count.x);
    for (var i = 0; i < count; i++) {
        let a = wp_naval_ocean_waves_hull_sea.slots[i * 2];
        let b = wp_naval_ocean_waves_hull_sea.slots[i * 2 + 1];
        let relative = xz - a.xy;
        let t = clamp(dot(relative, a.zw), -b.x, b.x);
        let distance = length(relative - a.zw * t);
        keep *= 1.0 - b.w * (1.0 - smoothstep(b.y, b.z, distance));
    }
    return 1.0 - keep;
}


float3 wp_naval_ocean_waves_hull_weight_gradient(float2 xz) {
    if (wp_naval_ocean_waves_hull_sea_everywhere()) {
        return float3(1.0, 0.0, 0.0);
    }
    var keep = 1.0;
    var gradient = float2(0.0);
    let count = int(wp_naval_ocean_waves_hull_sea.count.x);
    for (var i = 0; i < count; i++) {
        let a = wp_naval_ocean_waves_hull_sea.slots[i * 2];
        let b = wp_naval_ocean_waves_hull_sea.slots[i * 2 + 1];
        let relative = xz - a.xy;
        let t = clamp(dot(relative, a.zw), -b.x, b.x);
        let offset = relative - a.zw * t;
        let distance = length(offset);
        let span = max(b.z - b.y, 1e-3);
        let s = clamp((distance - b.y) / span, 0.0, 1.0);
        let w = b.w * (1.0 - s * s * (3.0 - 2.0 * s));
        let rate = b.w * s * (1.0 - s) * -6.0 / span / max(distance, 1e-3);
        gradient = gradient * (1.0 - w) - offset * rate * keep;
        keep *= 1.0 - w;
    }
    return float3(1.0 - keep, -gradient);
}


struct wp_naval_ocean_waves_HullBlend {
    float lowpass;
    float sea;
    float2 lowpass_gradient;
    float2 sea_gradient;
};wp_naval_ocean_waves_HullBlend wp_naval_ocean_waves_hull_blend(float w, float2 gradient) {
    let n = rsqrt(1.0 - w * 2.0 + w * w * 2.0);
    let dn = (1.0 - w * 2.0) * n * n * n;
    return wp_naval_ocean_waves_HullBlend(n * (1.0 - w) - 1.0, n * w, gradient * (dn * (1.0 - w) - n), gradient * (dn * w + n));
}










float wp_naval_ocean_waves_swell_keep(int j, float free) {
    let share = select(j == 0, wp_naval_ocean_waves_hull_sea.count.z, wp_naval_ocean_waves_hull_sea.count.w) * (1.0 - wp_naval_ocean_waves_hull_sea.clock.x);
    return sqrt(max(1.0 - free * free * (1.0 - share), 0.0));
}




float wp_naval_ocean_waves_swell_freedom(float2 at) {
    if (!wp_naval_ocean_waves_hull_sea_everywhere()) {
        return 0.0;
    }
    var free = 1.0;
    let count = int(wp_naval_ocean_waves_hull_sea.count.x);
    for (var i = 0; i < count; i++) {
        let a = wp_naval_ocean_waves_hull_sea.slots[i * 2];
        let b = wp_naval_ocean_waves_hull_sea.slots[i * 2 + 1];
        let relative = at - a.xy;
        let t = clamp(dot(relative, a.zw), -b.x, b.x);
        free *= smoothstep(b.y, b.z, length(relative - a.zw * t));
    }
    return lerp(free, 1.0, wp_naval_ocean_waves_hull_sea.clock.x);
}



float wp_naval_ocean_waves_swell_component_height(float4 wave, float2 relative, float scale, float spacing) {
    let k = length(wave.xy);
    let fade = select(spacing > 0.0, 1.0 - smoothstep(wp_naval_ocean_waves_PI / 2.0, wp_naval_ocean_waves_PI, spacing * k), 1.0);
    return wave.z * scale * fade * sin(dot(wave.xy, relative) + wave.w);
}




float wp_naval_ocean_waves_hull_height(float2 at, float spacing, float shelter) {
    let relative = at - wp_naval_ocean_waves_hull_sea.origin.xy;
    let free = wp_naval_ocean_waves_swell_freedom(at);
    var height = 0.0;
    for (var j = 0; j < 2; j++) {
        height += wp_naval_ocean_waves_swell_component_height(wp_naval_ocean_waves_hull_sea.waves[j], relative, wp_naval_ocean_waves_swell_keep(j, free), spacing);
    }
    if (free > 0.0) {
        for (var i = 0; i < 16; i++) {
            height += wp_naval_ocean_waves_swell_component_height(wp_naval_ocean_waves_hull_sea.swell[i], relative, free, spacing);
        }
    }
    return height * lerp(1.0, shelter, free);
}




float4 wp_naval_ocean_waves_swell_component_surface(float4 wave, float2 relative, float scale, float footprint) {
    let k = length(wave.xy);
    let amplitude = wave.z * scale;
    let phase = dot(wave.xy, relative) + wave.w;
    let resolved = exp(pow(footprint * k, 2.0) / -8.0);
    let steepness = amplitude * k;
    return float4(amplitude * sin(phase), wave.xy * (amplitude * cos(phase) * resolved),
        steepness * steepness * 0.5 * (1.0 - resolved * resolved));
}




float4 wp_naval_ocean_waves_hull_sea_surface(float2 at, float footprint, float shelter) {
    let relative = at - wp_naval_ocean_waves_hull_sea.origin.xy;
    let free = wp_naval_ocean_waves_swell_freedom(at);
    var result = float4(0.0);
    for (var j = 0; j < 2; j++) {
        result += wp_naval_ocean_waves_swell_component_surface(wp_naval_ocean_waves_hull_sea.waves[j], relative, wp_naval_ocean_waves_swell_keep(j, free), footprint);
    }
    if (free > 0.0) {
        for (var i = 0; i < 16; i++) {
            result += wp_naval_ocean_waves_swell_component_surface(wp_naval_ocean_waves_hull_sea.swell[i], relative, free, footprint);
        }
    }
    let kept = lerp(1.0, shelter, free);
    return result * float4(kept, kept, kept, kept * kept);
}


bool wp_naval_ocean_waves_hull_sea_active() {
    return wp_naval_ocean_waves_hull_sea.count.x > 0.5 || wp_naval_ocean_waves_hull_sea_everywhere();
}




float3 wp_naval_ocean_waves_displacement(float2 xz, float spacing) {
    let shore = wp_naval_ocean_waves_shore_at(xz);
    var sum = float3(0.0);
    for (var i = 0; i < int(wp_naval_ocean_waves_waves.info.y); i++) {
        let level = clamp(log2(spacing * wp_naval_ocean_waves_waves.texels[i]), 0.0, wp_naval_ocean_waves_waves.info.x);
        let fade = 1.0 - smoothstep(wp_naval_ocean_waves_waves.longest[i] * 0.25, wp_naval_ocean_waves_waves.longest[i] * 0.5, spacing);
        let at = wp_naval_ocean_waves_scatter(xz, i);
        sum += wp_naval_ocean_waves_mix_zero(wp_naval_ocean_waves_copies_level(wp_naval_ocean_waves_field_displacement, at, i, level), at).xyz * (fade * shore.scales[i]);
    }
    if (!wp_naval_ocean_waves_hull_sea_active()) {
        return sum;
    }
    let long_fade = 1.0 - smoothstep(wp_naval_ocean_waves_waves.longest[0] * 0.25, wp_naval_ocean_waves_waves.longest[0] * 0.5, spacing);
    let long = wp_naval_ocean_waves_long_wave(wp_naval_ocean_waves_field_displacement, xz, log2(spacing * wp_naval_ocean_waves_waves.texels[0])).xyz * (long_fade * shore.scales.x);
    let blend = wp_naval_ocean_waves_hull_blend(wp_naval_ocean_waves_hull_weight(xz), float2(0.0));
    let moved = sum + long * blend.lowpass;
    return float3(moved.x, moved.y + blend.sea * wp_naval_ocean_waves_hull_height(xz + moved.xz, spacing, shore.scales.w), moved.z);
}




struct wp_naval_ocean_waves_HullSurface {
    float2 slope;
    float3 strain;
    float2 world;
    float variance;
};wp_naval_ocean_waves_HullSurface wp_naval_ocean_waves_hull_surface(float2 xz, float2 at, float footprint, wp_naval_ocean_waves_Shore shore) {
    let weight = wp_naval_ocean_waves_hull_weight_gradient(xz);
    let blend = wp_naval_ocean_waves_hull_blend(weight.x, weight.yz);
    let level = log2(footprint * wp_naval_ocean_waves_waves.texels[0]);
    let derivatives = wp_naval_ocean_waves_long_wave(wp_naval_ocean_waves_field_derivatives, xz, level) * shore.scales.x;
    let extras = wp_naval_ocean_waves_long_wave(wp_naval_ocean_waves_field_extras, xz, level) * shore.scales.x;
    let height = wp_naval_ocean_waves_long_wave(wp_naval_ocean_waves_field_displacement, xz, level).y * shore.scales.x;
    let sea = wp_naval_ocean_waves_hull_sea_surface(at, footprint, shore.scales.w);
    return wp_naval_ocean_waves_HullSurface(
        derivatives.xy * blend.lowpass,
        float3(derivatives.zw, extras.x) * blend.lowpass,
        sea.yz * blend.sea + blend.lowpass_gradient * height + blend.sea_gradient * sea.x,
        sea.w * blend.sea * blend.sea,
    );
}


float2 wp_naval_ocean_waves_horizontal(float2 at, float4 scales) {
    var sum = float2(0.0);
    for (var i = 0; i < int(wp_naval_ocean_waves_waves.info.y); i++) {
        let copies = wp_naval_ocean_waves_scatter(at, i);
        sum += wp_naval_ocean_waves_mix_zero(wp_naval_ocean_waves_copies_level(wp_naval_ocean_waves_field_displacement, copies, i, 0.0), copies).xz * scales[i];
    }
    return sum;
}






float wp_naval_ocean_waves_drawn_height_at(float2 xz, float spacing) {
    var grid = xz;
    var moved = wp_naval_ocean_waves_displacement(grid, spacing);
    for (var step = 0; step < wp_naval_ocean_waves_INVERSION_STEPS; step++) {
        let target_point = xz - moved.xz;
        if (step == 0) {
            grid = target_point;
        } else {
            grid += (target_point - grid) * wp_naval_ocean_waves_INVERSION_DAMPING;
        }
        moved = wp_naval_ocean_waves_displacement(grid, spacing);
    }
    return moved.y;
}




float wp_naval_ocean_waves_height_at(float2 xz) {
    let shore = wp_naval_ocean_waves_shore_at(xz);
    let hulls = wp_naval_ocean_waves_hull_blend(wp_naval_ocean_waves_hull_weight(xz), float2(0.0));
    let lowpass = hulls.lowpass * shore.scales.x;
    var long = wp_naval_ocean_waves_long_wave(wp_naval_ocean_waves_field_displacement, xz, 0.0).xz * lowpass;
    var grid = xz;
    for (var step = 0; step < wp_naval_ocean_waves_INVERSION_STEPS; step++) {
        let target_point = xz - (wp_naval_ocean_waves_horizontal(grid, shore.scales) + long);
        if (step == 0) {
            grid = target_point;
            long = wp_naval_ocean_waves_long_wave(wp_naval_ocean_waves_field_displacement, grid, 0.0).xz * lowpass;
        } else {
            grid += (target_point - grid) * wp_naval_ocean_waves_INVERSION_DAMPING;
        }
    }
    var height = 0.0;
    for (var i = 0; i < int(wp_naval_ocean_waves_waves.info.y); i++) {
        let at = wp_naval_ocean_waves_scatter(grid, i);
        height += wp_naval_ocean_waves_mix_zero(wp_naval_ocean_waves_copies_level(wp_naval_ocean_waves_field_displacement, at, i, 0.0), at).y * shore.scales[i];
    }
    return height + wp_naval_ocean_waves_long_wave(wp_naval_ocean_waves_field_displacement, grid, 0.0).y * lowpass
        + wp_naval_ocean_waves_hull_height(xz, 0.0, shore.scales.w) * hulls.sea;
}























[[vk::binding(15, 1)]] StructuredBuffer<uint> wp_naval_ocean_screen_reflection_reflection_tiles : register(t15, space1);


static const int wp_naval_ocean_screen_reflection_REFINEMENTS = 8;

static const int wp_naval_ocean_screen_reflection_SEARCHES = 3;

static const int wp_naval_ocean_screen_reflection_MARCH_BATCH = 4;

static const uint wp_naval_ocean_screen_reflection_REFLECTION_TILE = 16u;

static const float wp_naval_ocean_screen_reflection_THICKNESS = 0.02;

static const float wp_naval_ocean_screen_reflection_SUBMERGED = 0.5;


static const float wp_naval_ocean_screen_reflection_WATERLINE_BELOW = 0.05;
static const float wp_naval_ocean_screen_reflection_WATERLINE_ABOVE = 0.35;

static const float wp_naval_ocean_screen_reflection_WATERLINE_SPACING = 0.5;

static const float wp_naval_ocean_screen_reflection_EDGE = 0.06;

static const float wp_naval_ocean_screen_reflection_SMEAR_LIMIT = 0.04;




static const float wp_naval_ocean_screen_reflection_SMEAR_SLACK = 0.5;
static const float wp_naval_ocean_screen_reflection_SMEAR_TILT = 0.1;
static const float wp_naval_ocean_screen_reflection_SMEAR_DEPTH = 0.005;

static const float wp_naval_ocean_screen_reflection_SMEAR_LOWEST = -0.2;
static const float wp_naval_ocean_screen_reflection_SMEAR_HIGHEST = 1.3;




struct wp_naval_ocean_screen_reflection_ScreenReflection {
    float3 color;
    float confidence;
};struct wp_naval_ocean_screen_reflection_Ray {
    float2 s_start;
    float2 s_stop;
    float3 q_start;
    float3 q_stop;
    float k_start;
    float k_stop;
};struct wp_naval_ocean_screen_reflection_Probe {
    float along;
    float scene;
    bool sky;
    bool behind;
};float wp_naval_ocean_screen_reflection_depth_at(Texture2D<float> depth, float2 uv) {
    let size = int2(wp_dims(depth));
    let texel = clamp(int2(floor(uv * float2(size))), int2(0), size - int2(1));
    return wp_load(depth, texel, 0);
}


float wp_naval_ocean_screen_reflection_view_distance(float depth) {
    return wp_naval_camera_camera.near * wp_naval_camera_camera.far / (depth * (wp_naval_camera_camera.far - wp_naval_camera_camera.near) + wp_naval_camera_camera.near);
}


float wp_naval_ocean_screen_reflection_along_at(wp_naval_ocean_screen_reflection_Ray ray, float t) {
    return -lerp(ray.q_start.z, ray.q_stop.z, t) / lerp(ray.k_start, ray.k_stop, t);
}


float wp_naval_ocean_screen_reflection_depth_along(wp_naval_ocean_screen_reflection_Ray ray, Texture2D<float> depth, float t) {
    return wp_naval_ocean_screen_reflection_depth_at(depth, lerp(ray.s_start, ray.s_stop, t) * wp_naval_camera_camera.viewport.zw);
}



wp_naval_ocean_screen_reflection_Probe wp_naval_ocean_screen_reflection_probe_at(wp_naval_ocean_screen_reflection_Ray ray, float t, float depth) {
    var wp_out: wp_naval_ocean_screen_reflection_Probe = (wp_naval_ocean_screen_reflection_Probe)0;
    wp_out.along = wp_naval_ocean_screen_reflection_along_at(ray, t);
    wp_out.scene = wp_naval_ocean_screen_reflection_view_distance(depth);
    
    wp_out.sky = wp_out.scene >= wp_naval_camera_camera.far * 0.999;
    wp_out.behind = wp_out.along > wp_out.scene && !wp_out.sky;
    return wp_out;
}


bool wp_naval_ocean_screen_reflection_crossed(wp_naval_ocean_screen_reflection_Probe inner, bool edge, float front_scene) {
    return inner.behind || (edge && inner.along > front_scene);
}


float wp_naval_ocean_screen_reflection_world_height(float3 wp_point) {
    let world = (mul(float4(wp_point, 1.0), wp_naval_camera_camera.inverse_view)).xyz;
    let across = world.xz - wp_naval_camera_camera.position.xz;
    return world.y + wp_naval_camera_camera.curvature * dot(across, across);
}




float wp_naval_ocean_screen_reflection_seen(Texture2D<float> depth, float2 uv, float3 origin, float3 up, float water, float3 expected, float rise) {
    let unprojected = mul(float4(uv.x * 2.0 - 1.0, uv.y * -2.0 + 1.0, wp_naval_ocean_screen_reflection_depth_at(depth, uv), 1.0), wp_naval_camera_camera.inverse_projection);
    let wp_point = unprojected.xyz / unprojected.w;
    let above = smoothstep(water - wp_naval_ocean_screen_reflection_WATERLINE_BELOW, water + wp_naval_ocean_screen_reflection_WATERLINE_ABOVE, wp_naval_ocean_screen_reflection_world_height(wp_point));
    let slack = wp_naval_ocean_screen_reflection_SMEAR_SLACK + abs(rise) * wp_naval_ocean_screen_reflection_SMEAR_TILT - expected.z * wp_naval_ocean_screen_reflection_SMEAR_DEPTH;
    let met = 1.0 - smoothstep(slack, slack * 2.0, distance(expected, wp_point));
    return select(-wp_point.z < wp_naval_camera_camera.far * 0.999, smoothstep(-wp_naval_ocean_screen_reflection_SUBMERGED, 0.0, dot(wp_point - origin, up)) * above * met, 0.0);
}


uint wp_naval_ocean_screen_reflection_tiles_at(int x, int y, int width) {
    return wp_naval_ocean_screen_reflection_reflection_tiles[2 + y * width + x];
}




bool wp_naval_ocean_screen_reflection_surface_between(Texture2D<float> depth, float2 a, float2 b) {
    let size = int2(wp_dims(depth));
    let tile = int(wp_naval_ocean_screen_reflection_REFLECTION_TILE);
    let counts = (size + int2(tile - 1)) / tile;
    let width = int(wp_naval_ocean_screen_reflection_reflection_tiles[0]);
    if (width != counts.x + 1 || int(wp_naval_ocean_screen_reflection_reflection_tiles[1]) != counts.y + 1) {
        return true;
    }
    let scale = wp_naval_camera_camera.viewport.zw * float2(size);
    let low = clamp(int2(floor(min(a, b) * scale)) - 1, int2(0), size - 1);
    let high = clamp(int2(floor(max(a, b) * scale)) + 1, int2(0), size - 1);
    let first = low / tile;
    let last = high / tile + 1;
    
    let marked = wp_naval_ocean_screen_reflection_tiles_at(last.x, last.y, width) - wp_naval_ocean_screen_reflection_tiles_at(first.x, last.y, width) - wp_naval_ocean_screen_reflection_tiles_at(last.x, first.y, width)
        + wp_naval_ocean_screen_reflection_tiles_at(first.x, first.y, width);
    return marked != 0u;
}

float2 wp_naval_ocean_screen_reflection_pixel_of(float4 clip, float k) {
    return float2(clip.x * k * 0.5 + 0.5, clip.y * k * -0.5 + 0.5) * wp_naval_camera_camera.viewport.xy;
}

float wp_naval_ocean_screen_reflection_exit_axis(float d, float start, float stop, float extent) {
    return select(abs(d) < 1e-3, 1.0, (clamp(stop, 0.5, extent - 0.5) - start) / d);
}







wp_naval_ocean_screen_reflection_ScreenReflection wp_naval_ocean_screen_reflection_screen_space_reflection(Texture2D<float4> color_copy, SamplerState color_sampler, Texture2D<float> depth_copy, float3 position, float3 direction, bool enabled, float max_distance, int steps, float3 blur_up, float spread, float blur_centre) {
    var result: wp_naval_ocean_screen_reflection_ScreenReflection = (wp_naval_ocean_screen_reflection_ScreenReflection)0;
    result.color = float3(0.0);
    result.confidence = 0.0;
    let up = (wp_naval_camera_camera.view * float4(0.0, 1.0, 0.0, 0.0)).xyz;
    
    let reflected = normalize(direction);
    let mirrored = reflected - up * (min(dot(reflected, up), 0.0) * 2.0);
    
    
    let facing = 1.0 - smoothstep(0.0, 0.5, mirrored.z);
    if (!enabled || dot(mirrored, up) <= 0.0 || steps <= 0 || facing <= 0.0) {
        return result;
    }
    let origin = position;
    
    let to_near = (wp_naval_camera_camera.near * -1.001 - origin.z) / mirrored.z;
    let length_along = select(mirrored.z > 1e-6, min(to_near, max_distance), max_distance);
    let end = origin + mirrored * length_along;
    let clip_start = mul(float4(origin, 1.0), wp_naval_camera_camera.projection);
    let clip_end = mul(float4(end, 1.0), wp_naval_camera_camera.projection);
    let k_start = 1.0 / clip_start.w;
    let k_end = 1.0 / clip_end.w;
    let s_start = wp_naval_ocean_screen_reflection_pixel_of(clip_start, k_start);
    let s_end = wp_naval_ocean_screen_reflection_pixel_of(clip_end, k_end);
    
    let delta = s_end - s_start;
    let size = wp_naval_camera_camera.viewport.xy;
    let exit = clamp(min(wp_naval_ocean_screen_reflection_exit_axis(delta.x, s_start.x, s_end.x, size.x), wp_naval_ocean_screen_reflection_exit_axis(delta.y, s_start.y, s_end.y, size.y)), 0.0, 1.0);
    var ray: wp_naval_ocean_screen_reflection_Ray = (wp_naval_ocean_screen_reflection_Ray)0;
    ray.s_start = s_start;
    ray.s_stop = s_start + delta * exit;
    ray.q_start = origin * k_start;
    ray.q_stop = lerp(ray.q_start, end * k_end, exit);
    ray.k_start = k_start;
    ray.k_stop = lerp(k_start, k_end, exit);
    
    
    if (!wp_naval_ocean_screen_reflection_surface_between(depth_copy, ray.s_start, ray.s_stop)) {
        return result;
    }

    
    var hit = -1.0;
    var front = true;
    var last_front = 0.0;
    var front_scene = wp_naval_camera_camera.far;
    var searches = 0;
    var traced = false;
    
    
    for (var first = 0; first < steps && !traced; first += wp_naval_ocean_screen_reflection_MARCH_BATCH) {
        var depths = float4(
            wp_naval_ocean_screen_reflection_depth_along(ray, depth_copy, float(first + 1) / float(steps)),
            wp_naval_ocean_screen_reflection_depth_along(ray, depth_copy, float(first + 2) / float(steps)),
            wp_naval_ocean_screen_reflection_depth_along(ray, depth_copy, float(first + 3) / float(steps)),
            wp_naval_ocean_screen_reflection_depth_along(ray, depth_copy, float(first + 4) / float(steps)),
        );
        for (var k = 0; k < wp_naval_ocean_screen_reflection_MARCH_BATCH; k += 1) {
            let i = first + k;
            if (i >= steps) {
                break;
            }
            let t = float(i + 1) / float(steps);
            let wp_sample_value = wp_naval_ocean_screen_reflection_probe_at(ray, t, depths[k]);
            
            
            let edge = wp_sample_value.along > front_scene && wp_sample_value.scene > front_scene * (1.0 + wp_naval_ocean_screen_reflection_THICKNESS);
            if (front && (wp_sample_value.behind || edge) && searches < wp_naval_ocean_screen_reflection_SEARCHES) {
                searches += 1;
                var low = last_front;
                var high = t;
                
                var refined = wp_sample_value;
                
                
                
                for (var r = 0; r < wp_naval_ocean_screen_reflection_REFINEMENTS; r += 2) {
                    let middle = (low + high) * 0.5;
                    let lower = (low + middle) * 0.5;
                    let upper = (middle + high) * 0.5;
                    let at_middle = wp_naval_ocean_screen_reflection_depth_along(ray, depth_copy, middle);
                    let at_lower = wp_naval_ocean_screen_reflection_depth_along(ray, depth_copy, lower);
                    let at_upper = wp_naval_ocean_screen_reflection_depth_along(ray, depth_copy, upper);
                    let centre = wp_naval_ocean_screen_reflection_probe_at(ray, middle, at_middle);
                    if (wp_naval_ocean_screen_reflection_crossed(centre, edge, front_scene)) {
                        high = middle;
                        refined = centre;
                        let quarter = wp_naval_ocean_screen_reflection_probe_at(ray, lower, at_lower);
                        if (wp_naval_ocean_screen_reflection_crossed(quarter, edge, front_scene)) {
                            high = lower;
                            refined = quarter;
                        } else {
                            low = lower;
                        }
                    } else {
                        low = middle;
                        let quarter = wp_naval_ocean_screen_reflection_probe_at(ray, upper, at_upper);
                        if (wp_naval_ocean_screen_reflection_crossed(quarter, edge, front_scene)) {
                            high = upper;
                            refined = quarter;
                        } else {
                            low = upper;
                        }
                    }
                }
                
                let span = refined.along - wp_naval_ocean_screen_reflection_along_at(ray, low);
                if (refined.behind && refined.along - refined.scene < refined.scene * wp_naval_ocean_screen_reflection_THICKNESS + span) {
                    hit = high;
                    traced = true;
                    break;
                }
            }
            front = !wp_sample_value.behind;
            if (front) {
                last_front = t;
                front_scene = select(wp_sample_value.sky, wp_naval_camera_camera.far, wp_sample_value.scene);
            }
        }
    }
    if (hit < 0.0) {
        return result;
    }
    let uv = lerp(ray.s_start, ray.s_stop, hit) / size;
    let wp_point = lerp(ray.q_start, ray.q_stop, hit) / lerp(ray.k_start, ray.k_stop, hit);
    
    let unprojected = mul(float4(uv.x * 2.0 - 1.0, uv.y * -2.0 + 1.0, wp_naval_ocean_screen_reflection_depth_at(depth_copy, uv), 1.0), wp_naval_camera_camera.inverse_projection);
    let wall = unprojected.xyz / unprojected.w;
    
    let struck = (mul(float4(wall, 1.0), wp_naval_camera_camera.inverse_view)).xz;
    let water = wp_naval_ocean_waves_displacement(struck, wp_naval_ocean_screen_reflection_WATERLINE_SPACING).y + wp_naval_ocean_wake_wake_height(struck);
    let edges = smoothstep(0.0, wp_naval_ocean_screen_reflection_EDGE, min(uv.x, 1.0 - uv.x)) * smoothstep(0.0, wp_naval_ocean_screen_reflection_EDGE, min(uv.y, 1.0 - uv.y));
    let range = 1.0 - smoothstep(0.7, 1.0, distance(wp_point, origin) / max_distance);
    
    
    let reach = wall - origin;
    let climb = dot(reach, up);
    let across = max(length(reach - up * climb), 1e-3);
    let elevation = atan2(climb, across);
    let deviation = across * tan(clamp(elevation + spread, wp_naval_ocean_screen_reflection_SMEAR_LOWEST, wp_naval_ocean_screen_reflection_SMEAR_HIGHEST)) - climb;
    let lifted = mul(float4(wall + up * deviation, 1.0), wp_naval_camera_camera.projection);
    let smear = float2(lifted.x / lifted.w * 0.5 + 0.5, lifted.y / lifted.w * -0.5 + 0.5) - uv;
    let shortened = min(1.0, wp_naval_ocean_screen_reflection_SMEAR_LIMIT / max(length(smear), 1e-6));
    
    let taps = wp_array_070a0c395f(float2(-1.5, 0.1344), float2(-0.5, 0.3656), float2(0.5, 0.3656), float2(1.5, 0.1344));
    var cover = 0.0;
    var color = float3(0.0);
    for (var j = 0; j < 4; j += 1) {
        let turn = (taps[j].x + blur_centre) * shortened;
        let rise = across * tan(clamp(elevation + spread * turn, wp_naval_ocean_screen_reflection_SMEAR_LOWEST, wp_naval_ocean_screen_reflection_SMEAR_HIGHEST)) - climb;
        let expected = wall + up * rise;
        let clip = mul(float4(expected, 1.0), wp_naval_camera_camera.projection);
        let at = clamp(float2(clip.x / clip.w * 0.5 + 0.5, clip.y / clip.w * -0.5 + 0.5), float2(0.0), float2(1.0));
        let share = wp_naval_ocean_screen_reflection_seen(depth_copy, at, origin, up, water, expected, rise) * taps[j].y;
        cover += share;
        color += wp_sample_level(color_copy, color_sampler, at, 0.0).rgb * share;
    }
    result.color = color / max(cover, 1e-4);
    result.confidence = edges * range * facing * cover;
    return result;
}











static const float wp_naval_ocean_reflection_WATER_F0 = 0.02;
static const float wp_naval_ocean_reflection_INV_SQRT_2PI = 0.3989422804014327;
static const float wp_naval_ocean_reflection_PI = 3.141592653589793;

static const float wp_naval_ocean_reflection_COX_MUNK_ALONG = 3.16e-3;
static const float wp_naval_ocean_reflection_COX_MUNK_ACROSS = 1.92e-3;
static const float wp_naval_ocean_reflection_COX_MUNK_ACROSS_CALM = 3e-3;

static const float wp_naval_ocean_reflection_FOOTPRINT = 0.25;
static const float wp_naval_ocean_reflection_FOOTPRINT_LIMIT = 0.1;

static const float wp_naval_ocean_reflection_SUN_DISC_VARIANCE = 9.37890625e-6;

static const float wp_naval_ocean_reflection_TAP_BLUR = 0.5;
static const float wp_naval_ocean_reflection_TAP_SPREAD = 0.3;

static const float wp_naval_ocean_reflection_TRACE_BELOW = 1.0;


float wp_naval_ocean_reflection_schlick(float cosine) {
    return wp_naval_ocean_reflection_WATER_F0 + (1.0 - wp_naval_ocean_reflection_WATER_F0) * pow(1.0 - clamp(cosine, 1e-4, 1.0), 5.0);
}

float wp_naval_ocean_reflection_along_wind_share(float wind_speed) {
    let u = max(wind_speed, 0.0);
    let along = u * wp_naval_ocean_reflection_COX_MUNK_ALONG;
    let across = u * wp_naval_ocean_reflection_COX_MUNK_ACROSS + wp_naval_ocean_reflection_COX_MUNK_ACROSS_CALM;
    return along / (along + across);
}



float wp_naval_ocean_reflection_footprint_variance(float3 normal) {
    let slope = normal.xz / max(normal.y, 0.05);
    let across = ddx(slope);
    let down = ddy(slope);
    return min((dot(across, across) + dot(down, down)) * wp_naval_ocean_reflection_FOOTPRINT, wp_naval_ocean_reflection_FOOTPRINT_LIMIT);
}


float2 wp_naval_ocean_reflection_wind_variances(float total, float wind_speed) {
    let along = wp_naval_ocean_reflection_along_wind_share(wind_speed);
    return float2(total * along, total * (1.0 - along));
}

float wp_naval_ocean_reflection_azimuth_variance(float2 variances, float2 wind, float2 azimuth) {
    let along = dot(azimuth, wind);
    return lerp(variances.y, variances.x, along * along);
}


float wp_naval_ocean_reflection_inverse_mills(float t) {
    let bound = abs(t) * (2.319 / 1.4142135623730951) + sqrt(t * t * (1.52 / 2.0) + 4.0);
    let density = exp(t * t * -0.5);
    return select(t >= 0.0, density * wp_naval_ocean_reflection_INV_SQRT_2PI / (1.0 - density / bound), bound * wp_naval_ocean_reflection_INV_SQRT_2PI);
}

struct wp_naval_ocean_reflection_VisibleSlopes {
    float mean;
    float variance;
};wp_naval_ocean_reflection_VisibleSlopes wp_naval_ocean_reflection_visible_slopes(float cotangent, float variance) {
    let sigma = sqrt(max(variance, 1e-8));
    let t = max(cotangent / sigma, -2.0);
    let mills = wp_naval_ocean_reflection_inverse_mills(t);
    let total = max(mills + t, 1e-3);
    let mean = max(sigma / total, -cotangent + sigma * 0.05);
    let spread = variance * (1.0 + mills / total - 1.0 / (total * total));
    return wp_naval_ocean_reflection_VisibleSlopes(mean, min(max(spread, 0.0), variance));
}


float wp_naval_ocean_reflection_beckmann_lambda(float cosine, float variance) {
    let c = clamp(cosine, 1e-4, 1.0);
    let t = max(c / (sqrt(max(1.0 - c * c, 1e-8)) * sqrt(max(variance, 1e-8))), 1e-3);
    let bound = t * (2.319 / 1.4142135623730951) + sqrt(t * t * (1.52 / 2.0) + 4.0);
    return max(exp(t * t * -0.5) * (wp_naval_ocean_reflection_INV_SQRT_2PI - t / bound) / t, 0.0);
}


float wp_naval_ocean_reflection_mean_fresnel(float cosine, float sigma) {
    let grazing = pow(1.0 - clamp(cosine, 1e-4, 1.0), exp(sigma * -2.69) * 5.0);
    return wp_naval_ocean_reflection_WATER_F0 + (1.0 - wp_naval_ocean_reflection_WATER_F0) * grazing / (pow(sigma, 1.5) * 22.7 + 1.0);
}



float wp_naval_ocean_reflection_pmrem_roughness(float angle) {
    var blur = wp_array_b7a4d0e81d(
        float2(0.0185, 0.1), float2(0.0412, 0.15), float2(0.0827, 0.2), float2(0.1175, 0.3),
        float2(0.1775, 0.4), float2(0.2583, 0.5), float2(0.356, 0.6), float2(0.466, 0.7),
        float2(0.579, 0.8), float2(0.7208, 1.0),
    );
    var roughness = blur[0].y;
    for (var i = 1; i < 10; i++) {
        let lower = blur[i - 1];
        let upper = blur[i];
        roughness += clamp((angle - lower.x) / (upper.x - lower.x), 0.0, 1.0) * (upper.y - lower.y);
    }
    return roughness;
}

struct wp_naval_ocean_reflection_ReflectionLobe {
    float3 facet;
    float3 direction;
    float3 up;
    float in_plane;
    float across;
    float sigma_view;
    float3 traced;
};float wp_naval_ocean_reflection_fresnel_falloff(float cosine) {
    let c = clamp(cosine, 0.0, 1.0);
    return pow(1.0 - c, 4.0) * (5.0 * (1.0 - wp_naval_ocean_reflection_WATER_F0)) / wp_naval_ocean_reflection_schlick(c);
}



wp_naval_ocean_reflection_ReflectionLobe wp_naval_ocean_reflection_reflection_lobe(float3 view, float3 normal, float2 variances, float2 wind) {
    let cosine = dot(normal, view);
    let tangent = view - normal * cosine;
    let sine = max(length(tangent), 1e-5);
    let toward = tangent / sine;
    let azimuth = normalize(float2(toward.x, toward.z) + float2(1e-6, 0.0));
    let in_plane_variance = wp_naval_ocean_reflection_azimuth_variance(variances, wind, azimuth);
    let across_variance = max(variances.x + variances.y - in_plane_variance, 0.0);
    let shift = wp_naval_ocean_reflection_fresnel_falloff(cosine) * in_plane_variance;
    let visible = wp_naval_ocean_reflection_visible_slopes(cosine / sine - shift, in_plane_variance);
    let facet = normalize(normal + toward * (visible.mean - shift));
    let direction = reflect(-view, facet);
    let up = normalize(facet - direction * dot(facet, direction) + float3(0.0, 1e-6, 0.0));
    
    let mean = visible.mean - shift;
    let turn = 2.0 / (mean * mean + 1.0);
    let in_plane = sqrt(visible.variance) * turn;
    let below = in_plane * wp_naval_ocean_reflection_TRACE_BELOW;
    return wp_naval_ocean_reflection_ReflectionLobe(
        facet,
        direction,
        up,
        in_plane,
        sqrt(across_variance) * max(dot(facet, view), 0.0) * 2.0,
        sqrt(in_plane_variance),
        direction * cos(below) - up * sin(below),
    );
}


float3 wp_naval_ocean_reflection_lobe_tap(Texture2D<float4> atlas, SamplerState atlas_sampler, wp_naval_ocean_sky_environment_SkyEnvironment env, wp_naval_ocean_reflection_ReflectionLobe lobe, float turn, float2 level) {
    let ray = lobe.direction * cos(turn) + lobe.up * sin(turn);
    return wp_naval_ocean_sky_environment_env_radiance_level(atlas, atlas_sampler, env, normalize(float3(ray.x, max(ray.y, 0.0), ray.z)), level);
}



float3 wp_naval_ocean_reflection_sky_lobe(Texture2D<float4> atlas, SamplerState atlas_sampler, wp_naval_ocean_sky_environment_SkyEnvironment env, wp_naval_ocean_reflection_ReflectionLobe lobe) {
    let blur = max(lobe.across, lobe.in_plane * wp_naval_ocean_reflection_TAP_BLUR);
    let tap_step = sqrt(max((lobe.in_plane * lobe.in_plane - blur * blur) * 2.0, 0.0));
    let elongated = tap_step > blur * wp_naval_ocean_reflection_TAP_SPREAD;
    let level = wp_naval_ocean_sky_environment_env_level(env, wp_naval_ocean_reflection_pmrem_roughness(select(elongated, blur, max(lobe.in_plane, lobe.across))));
    if (!elongated) {
        return wp_naval_ocean_reflection_lobe_tap(atlas, atlas_sampler, env, lobe, 0.0, level);
    }
    var sky = wp_naval_ocean_reflection_lobe_tap(atlas, atlas_sampler, env, lobe, -tap_step, level) * 0.25;
    sky += wp_naval_ocean_reflection_lobe_tap(atlas, atlas_sampler, env, lobe, 0.0, level) * 0.5;
    sky += wp_naval_ocean_reflection_lobe_tap(atlas, atlas_sampler, env, lobe, tap_step, level) * 0.25;
    return sky;
}



float wp_naval_ocean_reflection_glitter_density(float3 normal, float3 view, float3 sun, float2 variances, float2 wind) {
    let half_vector = normalize(sun + view);
    let flat_wind = float3(wind.x, 0.0, wind.y);
    let along = normalize(flat_wind - normal * dot(normal, flat_wind));
    let across = cross(normal, along);
    let cosine = max(dot(normal, half_vector), 1e-3);
    let slope_along = dot(half_vector, along) / cosine;
    let slope_across = dot(half_vector, across) / cosine;
    let along_variance = variances.x + wp_naval_ocean_reflection_SUN_DISC_VARIANCE;
    let across_variance = variances.y + wp_naval_ocean_reflection_SUN_DISC_VARIANCE;
    return exp((slope_along * slope_along / along_variance + slope_across * slope_across / across_variance) * -0.5)
        / (sqrt(along_variance * across_variance) * 2.0 * wp_naval_ocean_reflection_PI);
}




float3 wp_naval_ocean_reflection_sun_glitter(float3 normal, float3 view, float3 sun, float3 irradiance, float2 variances, float2 wind) {
    let half_vector = normalize(sun + view);
    let cosine = max(dot(normal, half_vector), 1e-3);
    let density = wp_naval_ocean_reflection_glitter_density(normal, view, sun, variances, wind);
    let to_view = dot(normal, view);
    let to_sun = dot(normal, sun);
    let spread = variances + float2(wp_naval_ocean_reflection_SUN_DISC_VARIANCE);
    let view_heading = normalize(float2(view.x, view.z) + float2(1e-6, 0.0));
    let sun_heading = normalize(float2(sun.x, sun.z) + float2(1e-6, 0.0));
    let masking = 1.0 / (1.0 + wp_naval_ocean_reflection_beckmann_lambda(to_view, wp_naval_ocean_reflection_azimuth_variance(spread, wind, view_heading))
        + wp_naval_ocean_reflection_beckmann_lambda(to_sun, wp_naval_ocean_reflection_azimuth_variance(spread, wind, sun_heading)));
    let above = smoothstep(0.0, 0.02, to_sun) * smoothstep(-0.02, 0.03, sun.y);
    let cosine2 = cosine * cosine;
    return irradiance * (wp_naval_ocean_reflection_schlick(dot(view, half_vector)) * density * masking * above / (max(to_view, 0.01) * (cosine2 * cosine2) * 4.0));
}










float wp_naval_ocean_reflection_glitter_glints(float2 xz, float area, float density, float time) {
    let level = log2(sqrt(max(area, 1e-8)));
    let lower = floor(level);
    let size = exp2(lower);
    let glints = lerp(wp_naval_ocean_reflection_glint_cell(xz, size, density, time), wp_naval_ocean_reflection_glint_cell(xz, size * 2.0, density, time), level - lower);
    return lerp(1.0, glints, smoothstep(wp_naval_ocean_reflection_GLINT_FADE_START, wp_naval_ocean_reflection_GLINT_FADE_END, sqrt(area)));
}


static const float wp_naval_ocean_reflection_GLINT_FACETS = 400.0;

static const float wp_naval_ocean_reflection_GLINT_DISC_SLOPES = 1.17e-4;

static const float wp_naval_ocean_reflection_GLINT_TWINKLE = 4.0;
static const float wp_naval_ocean_reflection_GLINT_HOLD = 0.6;

static const float wp_naval_ocean_reflection_GLINT_DENSE = 4096.0;
static const float wp_naval_ocean_reflection_GLINT_FEWEST = 1e-5;

static const float wp_naval_ocean_reflection_GLINT_FADE_START = 0.1;
static const float wp_naval_ocean_reflection_GLINT_FADE_END = 0.4;


float wp_naval_ocean_reflection_glint_cell(float2 xz, float size, float density, float time) {
    let expected = density * wp_naval_ocean_reflection_GLINT_DISC_SLOPES * wp_naval_ocean_reflection_GLINT_FACETS * size * size;
    if (expected > wp_naval_ocean_reflection_GLINT_DENSE || expected < wp_naval_ocean_reflection_GLINT_FEWEST) {
        return 1.0;
    }
    let cell = floor(xz / size);
    let clock = time * wp_naval_ocean_reflection_GLINT_TWINKLE + wp_naval_ocean_reflection_glint_hash(cell, 17u);
    let slot = floor(clock);
    let now = wp_naval_ocean_reflection_glint_count(expected, cell, wp_naval_ocean_reflection_glint_salt(slot));
    let next = wp_naval_ocean_reflection_glint_count(expected, cell, wp_naval_ocean_reflection_glint_salt(slot + 1.0));
    return lerp(now, next, smoothstep(wp_naval_ocean_reflection_GLINT_HOLD, 1.0, clock - slot)) / expected;
}

uint wp_naval_ocean_reflection_glint_salt(float slot) {
    return uint(int(slot) & 0xffff) * 977u + 3u;
}


float wp_naval_ocean_reflection_glint_hash(float2 cell, uint salt) {
    var h = (asuint(int(cell.x)) * 0x8da6b343u) ^ (asuint(int(cell.y)) * 0xd8163841u) ^ (salt * 0xcb1ab31fu);
    h ^= h >> 16u;
    h *= 0x7feb352du;
    h ^= h >> 15u;
    h *= 0x846ca68bu;
    h ^= h >> 16u;
    return (float(h >> 8u) + 0.5) / 16777216.0;
}


float wp_naval_ocean_reflection_glint_count(float expected, float2 cell, uint salt) {
    let u = wp_naval_ocean_reflection_glint_hash(cell, salt);
    if (expected > 10.0) {
        let v = wp_naval_ocean_reflection_glint_hash(cell, salt + 7919u);
        return max(expected + sqrt(expected) * sqrt(-2.0 * log(u)) * cos(2.0 * wp_naval_ocean_reflection_PI * v), 0.0);
    }
    var p = exp(-expected);
    var cdf = p;
    var k = 0.0;
    for (var i = 1; i < 40; i++) {
        if (u <= cdf) {
            break;
        }
        p *= expected / float(i);
        cdf += p;
        k = float(i);
    }
    return k;
}

float wp_naval_ocean_reflection_luminance(float3 color) {
    return dot(color, float3(0.2126, 0.7152, 0.0722));
}


float3 wp_naval_ocean_reflection_soft_knee(float3 radiance, float knee) {
    return radiance / (1.0 + wp_naval_ocean_reflection_luminance(radiance) / max(knee, 1e-4));
}




float3 wp_naval_ocean_reflection_luminance_ceiling(float3 radiance, float ceiling) {
    return radiance * min(1.0, ceiling / max(wp_naval_ocean_reflection_luminance(radiance), 1e-6));
}

























struct wp_naval_ocean_sky_environment_SkyEnvironment {
    float2 texel_size;
    float max_mip;
    float generation;
    float3 light_direction;
    float light_intensity;
    float3 light_color;
    float night;
    float3 sun_direction;
    float moon_phase;
    float3 moon_direction;
    float moon_illumination;
};static const float wp_naval_ocean_sky_environment_PI = 3.141592653589793;


static const float wp_naval_ocean_sky_environment_CUBEUV_R0 = 1.0;
static const float wp_naval_ocean_sky_environment_CUBEUV_M0 = -2.0;
static const float wp_naval_ocean_sky_environment_CUBEUV_R1 = 0.8;
static const float wp_naval_ocean_sky_environment_CUBEUV_M1 = -1.0;
static const float wp_naval_ocean_sky_environment_CUBEUV_R4 = 0.4;
static const float wp_naval_ocean_sky_environment_CUBEUV_M4 = 2.0;
static const float wp_naval_ocean_sky_environment_CUBEUV_R5 = 0.305;
static const float wp_naval_ocean_sky_environment_CUBEUV_M5 = 3.0;
static const float wp_naval_ocean_sky_environment_CUBEUV_R6 = 0.21;
static const float wp_naval_ocean_sky_environment_CUBEUV_M6 = 4.0;
static const float wp_naval_ocean_sky_environment_CUBEUV_MIN_MIP_LEVEL = 4.0;
static const float wp_naval_ocean_sky_environment_CUBEUV_MIN_TILE_SIZE = 16.0;


float wp_naval_ocean_sky_environment_cube_uv_face(float3 direction) {
    let a = abs(direction);
    if (a.x > a.z) {
        if (a.x > a.y) {
            return select(direction.x > 0.0, 0.0, 3.0);
        }
        return select(direction.y > 0.0, 1.0, 4.0);
    }
    if (a.z > a.y) {
        return select(direction.z > 0.0, 2.0, 5.0);
    }
    return select(direction.y > 0.0, 1.0, 4.0);
}


float2 wp_naval_ocean_sky_environment_cube_uv_face_uv(float3 direction, float face) {
    var uv: float2 = (float2)0;
    if (face == 0.0) {
        uv = float2(direction.z, direction.y) / abs(direction.x);
    } else if (face == 1.0) {
        uv = float2(-direction.x, -direction.z) / abs(direction.y);
    } else if (face == 2.0) {
        uv = float2(-direction.x, direction.y) / abs(direction.z);
    } else if (face == 3.0) {
        uv = float2(-direction.z, direction.y) / abs(direction.x);
    } else if (face == 4.0) {
        uv = float2(-direction.x, direction.z) / abs(direction.y);
    } else {
        uv = float2(direction.x, direction.y) / abs(direction.z);
    }
    return 0.5 * (uv + 1.0);
}



float wp_naval_ocean_sky_environment_cube_uv_roughness_to_mip(float roughness) {
    if (roughness >= wp_naval_ocean_sky_environment_CUBEUV_R1) {
        return (wp_naval_ocean_sky_environment_CUBEUV_R0 - roughness) * (wp_naval_ocean_sky_environment_CUBEUV_M1 - wp_naval_ocean_sky_environment_CUBEUV_M0) / (wp_naval_ocean_sky_environment_CUBEUV_R0 - wp_naval_ocean_sky_environment_CUBEUV_R1) + wp_naval_ocean_sky_environment_CUBEUV_M0;
    } else if (roughness >= wp_naval_ocean_sky_environment_CUBEUV_R4) {
        return (wp_naval_ocean_sky_environment_CUBEUV_R1 - roughness) * (wp_naval_ocean_sky_environment_CUBEUV_M4 - wp_naval_ocean_sky_environment_CUBEUV_M1) / (wp_naval_ocean_sky_environment_CUBEUV_R1 - wp_naval_ocean_sky_environment_CUBEUV_R4) + wp_naval_ocean_sky_environment_CUBEUV_M1;
    } else if (roughness >= wp_naval_ocean_sky_environment_CUBEUV_R5) {
        return (wp_naval_ocean_sky_environment_CUBEUV_R4 - roughness) * (wp_naval_ocean_sky_environment_CUBEUV_M5 - wp_naval_ocean_sky_environment_CUBEUV_M4) / (wp_naval_ocean_sky_environment_CUBEUV_R4 - wp_naval_ocean_sky_environment_CUBEUV_R5) + wp_naval_ocean_sky_environment_CUBEUV_M4;
    } else if (roughness >= wp_naval_ocean_sky_environment_CUBEUV_R6) {
        return (wp_naval_ocean_sky_environment_CUBEUV_R5 - roughness) * (wp_naval_ocean_sky_environment_CUBEUV_M6 - wp_naval_ocean_sky_environment_CUBEUV_M5) / (wp_naval_ocean_sky_environment_CUBEUV_R5 - wp_naval_ocean_sky_environment_CUBEUV_R6) + wp_naval_ocean_sky_environment_CUBEUV_M5;
    }
    return -2.0 * log2(1.16 * roughness);
}



struct wp_naval_ocean_sky_environment_CubeUvPoint {
    float2 uv;
    float face;
};wp_naval_ocean_sky_environment_CubeUvPoint wp_naval_ocean_sky_environment_cube_uv_point(float3 direction) {
    let face = wp_naval_ocean_sky_environment_cube_uv_face(direction);
    return wp_naval_ocean_sky_environment_CubeUvPoint(wp_naval_ocean_sky_environment_cube_uv_face_uv(direction, face), face);
}


float2 wp_naval_ocean_sky_environment_cube_uv_point_texel(wp_naval_ocean_sky_environment_CubeUvPoint wp_point, float mip_int_in, float max_mip) {
    var face = wp_point.face;
    let filter_int = max(wp_naval_ocean_sky_environment_CUBEUV_MIN_MIP_LEVEL - mip_int_in, 0.0);
    let mip_int = max(mip_int_in, wp_naval_ocean_sky_environment_CUBEUV_MIN_MIP_LEVEL);
    let face_size = exp2(mip_int);
    var uv = wp_point.uv * (face_size - 2.0) + 1.0;
    if (face > 2.0) {
        uv.y += face_size;
        face -= 3.0;
    }
    uv.x += face * face_size;
    uv.x += filter_int * 3.0 * wp_naval_ocean_sky_environment_CUBEUV_MIN_TILE_SIZE;
    uv.y += 4.0 * (exp2(max_mip) - face_size);
    return uv;
}


float2 wp_naval_ocean_sky_environment_cube_uv_texel(float3 direction, float mip_int_in, float max_mip) {
    return wp_naval_ocean_sky_environment_cube_uv_point_texel(wp_naval_ocean_sky_environment_cube_uv_point(direction), mip_int_in, max_mip);
}

float3 wp_naval_ocean_sky_environment_cube_uv_point_bilinear(Texture2D<float4> atlas, SamplerState atlas_sampler, wp_naval_ocean_sky_environment_SkyEnvironment env, wp_naval_ocean_sky_environment_CubeUvPoint wp_point, float mip_int) {
    let uv = wp_naval_ocean_sky_environment_cube_uv_point_texel(wp_point, mip_int, env.max_mip) * env.texel_size;
    return wp_sample_level(atlas, atlas_sampler, uv, 0.0).rgb;
}

float3 wp_naval_ocean_sky_environment_cube_uv_bilinear(Texture2D<float4> atlas, SamplerState atlas_sampler, wp_naval_ocean_sky_environment_SkyEnvironment env, float3 direction, float mip_int) {
    return wp_naval_ocean_sky_environment_cube_uv_point_bilinear(atlas, atlas_sampler, env, wp_naval_ocean_sky_environment_cube_uv_point(direction), mip_int);
}



float2 wp_naval_ocean_sky_environment_env_level(wp_naval_ocean_sky_environment_SkyEnvironment env, float roughness) {
    let mip = clamp(wp_naval_ocean_sky_environment_cube_uv_roughness_to_mip(roughness), wp_naval_ocean_sky_environment_CUBEUV_M0, env.max_mip);
    return float2(floor(mip), frac(mip));
}


float3 wp_naval_ocean_sky_environment_env_radiance_level(Texture2D<float4> atlas, SamplerState atlas_sampler, wp_naval_ocean_sky_environment_SkyEnvironment env, float3 direction, float2 level) {
    let wp_point = wp_naval_ocean_sky_environment_cube_uv_point(direction);
    let color0 = wp_naval_ocean_sky_environment_cube_uv_point_bilinear(atlas, atlas_sampler, env, wp_point, level.x);
    if (level.y == 0.0) {
        return color0;
    }
    let color1 = wp_naval_ocean_sky_environment_cube_uv_point_bilinear(atlas, atlas_sampler, env, wp_point, level.x + 1.0);
    return lerp(color0, color1, level.y);
}




float3 wp_naval_ocean_sky_environment_env_radiance(Texture2D<float4> atlas, SamplerState atlas_sampler, wp_naval_ocean_sky_environment_SkyEnvironment env, float3 direction, float roughness) {
    return wp_naval_ocean_sky_environment_env_radiance_level(atlas, atlas_sampler, env, direction, wp_naval_ocean_sky_environment_env_level(env, roughness));
}




float3 wp_naval_ocean_sky_environment_env_irradiance(Texture2D<float4> atlas, SamplerState atlas_sampler, wp_naval_ocean_sky_environment_SkyEnvironment env, float3 normal) {
    return wp_naval_ocean_sky_environment_env_radiance(atlas, atlas_sampler, env, normal, 1.0) * wp_naval_ocean_sky_environment_PI;
}




float3 wp_naval_ocean_sky_environment_env_reflection_direction(float3 normal, float3 view, float roughness) {
    let mirror = reflect(-view, normal);
    let r2 = roughness * roughness;
    return normalize(lerp(mirror, normal, r2 * r2));
}









float wp_naval_ocean_noise_noise_hash(int x, int y, uint seed_mix) {
    let h0 = (asuint(x) * 0x27d4eb2du) ^ (asuint(y) * 0x165667b1u) ^ seed_mix;
    let h1 = (h0 ^ (h0 >> 15u)) * 0x85ebca6bu;
    let h2 = (h1 ^ (h1 >> 13u)) * 0xc2b2ae35u;
    return float(h2 ^ (h2 >> 16u)) * (1.0 / 4294967296.0);
}

uint wp_naval_ocean_noise_noise_seed(uint seed) {
    return seed * 0x9e3779b9u;
}


float wp_naval_ocean_noise_value_noise(float2 p, uint seed) {
    let mixed = wp_naval_ocean_noise_noise_seed(seed);
    let cell = floor(p);
    let f = p - cell;
    let s = f * f * (3.0 - 2.0 * f);
    let x = int(cell.x);
    let y = int(cell.y);
    let top = lerp(wp_naval_ocean_noise_noise_hash(x, y, mixed), wp_naval_ocean_noise_noise_hash(x + 1, y, mixed), s.x);
    let bottom = lerp(wp_naval_ocean_noise_noise_hash(x, y + 1, mixed), wp_naval_ocean_noise_noise_hash(x + 1, y + 1, mixed), s.x);
    return lerp(top, bottom, s.y);
}


















struct wp_naval_clouds_shadow_CloudShadow {
    float3 sun_direction;
    float strength;
    float2 wind_offset;
    float2 camera;
    float size;
    float enabled;
    float2 padding;
    float4 clearing;
};static const float wp_naval_clouds_shadow_EXTENT = 40000.0;
static const float wp_naval_clouds_shadow_EDGE = 0.15;

static const float wp_naval_clouds_shadow_FLOOR = 0.0;


float3 wp_naval_clouds_shadow_shadow_uv(wp_naval_clouds_shadow_CloudShadow params, float3 position) {
    let sun = params.sun_direction;
    let ground = position.xz - sun.xz * (position.y / max(sun.y, 0.02));
    let edge = max(abs(ground.x - params.camera.x), abs(ground.y - params.camera.y)) / (wp_naval_clouds_shadow_EXTENT / 2.0);
    return float3((ground - params.wind_offset) / wp_naval_clouds_shadow_EXTENT, edge);
}

float wp_naval_clouds_shadow_shade(wp_naval_clouds_shadow_CloudShadow params, float value, float edge) {
    let t = clamp((edge - 1.0) / (1.0 - wp_naval_clouds_shadow_EDGE - 1.0), 0.0, 1.0);
    let fade = t * t * (3.0 - 2.0 * t);
    return lerp(1.0, lerp(wp_naval_clouds_shadow_FLOOR, 1.0, value), params.strength * fade * params.enabled);
}


float wp_naval_clouds_shadow_clear_berth(wp_naval_clouds_shadow_CloudShadow params, float3 position, float shadow) {
    if (params.clearing.w <= 0.0) {
        return shadow;
    }
    let clear = 1.0 - smoothstep(params.clearing.z, params.clearing.w, distance(position.xz, params.clearing.xy));
    return lerp(shadow, 1.0, clear);
}



float wp_naval_clouds_shadow_cloud_shadow(Texture2D<float4> map, SamplerState map_sampler, wp_naval_clouds_shadow_CloudShadow params, float3 position) {
    let at = wp_naval_clouds_shadow_shadow_uv(params, position);
    let size = params.size;
    let coord = at.xy * size - 0.5;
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
    let a = wp_sample_level(map, map_sampler, float2(p1.x, p1.y), 0.0).r;
    let b = wp_sample_level(map, map_sampler, float2(p0.x, p1.y), 0.0).r;
    let c = wp_sample_level(map, map_sampler, float2(p1.x, p0.y), 0.0).r;
    let d = wp_sample_level(map, map_sampler, float2(p0.x, p0.y), 0.0).r;
    return wp_naval_clouds_shadow_clear_berth(params, position, wp_naval_clouds_shadow_shade(params, lerp(lerp(a, b, g0.x), lerp(c, d, g0.x), g0.y), at.z));
}


float wp_naval_clouds_shadow_cloud_shadow_fast(Texture2D<float4> map, SamplerState map_sampler, wp_naval_clouds_shadow_CloudShadow params, float3 position) {
    let at = wp_naval_clouds_shadow_shadow_uv(params, position);
    return wp_naval_clouds_shadow_clear_berth(params, position, wp_naval_clouds_shadow_shade(params, wp_sample_level(map, map_sampler, at.xy, 0.0).r, at.z));
}













struct wp_naval_motion_CameraMotion {
    float4x4 unjittered_view_projection;
    float4x4 previous_view_projection;
    float2 jitter;
    float2 padding;
};[[vk::binding(5, 0)]] ConstantBuffer<wp_naval_motion_CameraMotion> wp_naval_motion_camera_motion : register(b5, space0);

float4 wp_naval_motion_surface_motion(float3 current_world, float3 previous_world, float response) {
    let now = mul(float4(current_world, 1.0), wp_naval_motion_camera_motion.previous_view_projection);
    let before = mul(float4(previous_world, 1.0), wp_naval_motion_camera_motion.previous_view_projection);
    return float4(now.xy / now.w - before.xy / before.w, response, 1.0);
}

float4 wp_naval_motion_motion_response(float response) {
    return float4(0.0, 0.0, response, 0.0);
}



















struct wp_naval_shadow_ShadowMap {
    float4x4 matrix;
    float4 params;
    float4 state;
    float4 hulls;
};static const uint wp_naval_shadow_SHADOW_MAPS = 8u;
static const uint wp_naval_shadow_SHADOW_LAND_FIRST = 5u;



static const let wp_naval_shadow_SHADOW_ORDER = wp_array_3ae58f7b00(0u, 2u, 1u, 3u, 4u);
static const uint wp_naval_shadow_SHADOW_HELD = 3u;

struct wp_naval_shadow_Shadows {
    wp_naval_shadow_ShadowMap maps[8];
    float4 focus;
    float4 settings;
    float4 toward_light;
    float4 seam;
};[[vk::binding(1, 0)]] ConstantBuffer<wp_naval_shadow_Shadows> wp_naval_shadow_shadows : register(b1, space0);


[[vk::binding(2, 0)]] Texture2DArray<float> wp_naval_shadow_shadow_cascades : register(t2, space0);
[[vk::binding(3, 0)]] Texture2D<float> wp_naval_shadow_shadow_wide : register(t3, space0);

[[vk::binding(4, 0)]] SamplerComparisonState wp_naval_shadow_shadow_sampler : register(s4, space0);


struct wp_naval_shadow_SunOccluders {
    float4 axis_u;
    float4 axis_v;
    float4 axis_d;
    float4 params;
};[[vk::binding(8, 0)]] StructuredBuffer<uint> wp_naval_shadow_sun_occluder_texels : register(t8, space0);
[[vk::binding(9, 0)]] ConstantBuffer<wp_naval_shadow_SunOccluders> wp_naval_shadow_sun_occluders : register(b9, space0);
static const int wp_naval_shadow_SUN_OCCLUDER_SIZE = 256;


static const float wp_naval_shadow_SHADOW_EDGE_START = 0.9;
static const float wp_naval_shadow_SHADOW_EDGE_END = 0.98;

bool wp_naval_shadow_shadows_enabled() {
    return wp_naval_shadow_shadows.settings.z > 0.5;
}


bool wp_naval_shadow_shadow_land_on() {
    return wp_naval_shadow_shadows.settings.w > 0.5;
}


float3 wp_naval_shadow_shadow_light_direction() {
    return wp_naval_shadow_shadows.toward_light.xyz;
}



float3 wp_naval_shadow_shadow_coord(uint index, float3 position, float3 normal) {
    let map = wp_naval_shadow_shadows.maps[index];
    let projected = mul(float4(position + normal * map.params.z, 1.0), map.matrix);
    let coord = projected.xyz / projected.w;
    return float3(coord.xy, coord.z + map.params.w);
}




static const float wp_naval_shadow_SHADOW_FILTER_SCALE = 1.5;

float wp_naval_shadow_shadow_bspline(float x) {
    let a = abs(x);
    if (a < 1.0) {
        return (4.0 - 6.0 * a * a + 3.0 * a * a * a) / 6.0;
    }
    let b = max(2.0 - a, 0.0);
    return b * b * b / 6.0;
}



float wp_naval_shadow_shadow_filter_combine(float4 gathers[9], float2 f) {
    var g = gathers;
    var wx: float[6] = (float[6])0;
    var wy: float[6] = (float[6])0;
    var sx = 0.0;
    var sy = 0.0;
    for (var k = 0; k < 6; k++) {
        wx[k] = wp_naval_shadow_shadow_bspline((float(k) - 2.0 - f.x) / wp_naval_shadow_SHADOW_FILTER_SCALE);
        wy[k] = wp_naval_shadow_shadow_bspline((float(k) - 2.0 - f.y) / wp_naval_shadow_SHADOW_FILTER_SCALE);
        sx += wx[k];
        sy += wy[k];
    }
    var sum = 0.0;
    for (var by = 0; by < 3; by++) {
        for (var bx = 0; bx < 3; bx++) {
            
            let c = g[by * 3 + bx];
            let x0 = wx[bx * 2];
            let x1 = wx[bx * 2 + 1];
            let y0 = wy[by * 2];
            let y1 = wy[by * 2 + 1];
            sum += (c.w * x0 + c.z * x1) * y0 + (c.x * x0 + c.y * x1) * y1;
        }
    }
    return sum / (sx * sy);
}

float wp_naval_shadow_shadow_filter_wide(float3 coord, float size) {
    let p = coord.xy * size - 0.5;
    let base = floor(p);
    let uv = (base + 1.0) / size;
    let z = coord.z;
    return wp_naval_shadow_shadow_filter_combine(wp_array_6e5ea2a2e1(
        textureGatherCompare(wp_naval_shadow_shadow_wide, wp_naval_shadow_shadow_sampler, uv, z, int2(-2, -2)),
        textureGatherCompare(wp_naval_shadow_shadow_wide, wp_naval_shadow_shadow_sampler, uv, z, int2(0, -2)),
        textureGatherCompare(wp_naval_shadow_shadow_wide, wp_naval_shadow_shadow_sampler, uv, z, int2(2, -2)),
        textureGatherCompare(wp_naval_shadow_shadow_wide, wp_naval_shadow_shadow_sampler, uv, z, int2(-2, 0)),
        textureGatherCompare(wp_naval_shadow_shadow_wide, wp_naval_shadow_shadow_sampler, uv, z, int2(0, 0)),
        textureGatherCompare(wp_naval_shadow_shadow_wide, wp_naval_shadow_shadow_sampler, uv, z, int2(2, 0)),
        textureGatherCompare(wp_naval_shadow_shadow_wide, wp_naval_shadow_shadow_sampler, uv, z, int2(-2, 2)),
        textureGatherCompare(wp_naval_shadow_shadow_wide, wp_naval_shadow_shadow_sampler, uv, z, int2(0, 2)),
        textureGatherCompare(wp_naval_shadow_shadow_wide, wp_naval_shadow_shadow_sampler, uv, z, int2(2, 2)),
    ), p - base);
}

float wp_naval_shadow_shadow_filter_cascade(int layer, float3 coord, float size) {
    let p = coord.xy * size - 0.5;
    let base = floor(p);
    let uv = (base + 1.0) / size;
    let z = coord.z;
    return wp_naval_shadow_shadow_filter_combine(wp_array_6e5ea2a2e1(
        textureGatherCompare(wp_naval_shadow_shadow_cascades, wp_naval_shadow_shadow_sampler, uv, layer, z, int2(-2, -2)),
        textureGatherCompare(wp_naval_shadow_shadow_cascades, wp_naval_shadow_shadow_sampler, uv, layer, z, int2(0, -2)),
        textureGatherCompare(wp_naval_shadow_shadow_cascades, wp_naval_shadow_shadow_sampler, uv, layer, z, int2(2, -2)),
        textureGatherCompare(wp_naval_shadow_shadow_cascades, wp_naval_shadow_shadow_sampler, uv, layer, z, int2(-2, 0)),
        textureGatherCompare(wp_naval_shadow_shadow_cascades, wp_naval_shadow_shadow_sampler, uv, layer, z, int2(0, 0)),
        textureGatherCompare(wp_naval_shadow_shadow_cascades, wp_naval_shadow_shadow_sampler, uv, layer, z, int2(2, 0)),
        textureGatherCompare(wp_naval_shadow_shadow_cascades, wp_naval_shadow_shadow_sampler, uv, layer, z, int2(-2, 2)),
        textureGatherCompare(wp_naval_shadow_shadow_cascades, wp_naval_shadow_shadow_sampler, uv, layer, z, int2(0, 2)),
        textureGatherCompare(wp_naval_shadow_shadow_cascades, wp_naval_shadow_shadow_sampler, uv, layer, z, int2(2, 2)),
    ), p - base);
}



float wp_naval_shadow_shadow_compare(uint index, float3 coord, bool soft) {
    let size = wp_naval_shadow_shadows.maps[index].params.x;
    if (index == 1u) {
        if (soft) {
            return wp_naval_shadow_shadow_filter_wide(coord, size);
        }
        return wp_compare_level(wp_naval_shadow_shadow_wide, wp_naval_shadow_shadow_sampler, coord.xy, coord.z);
    }
    let layer = select(index == 0u, 0, int(index) - 1);
    if (soft) {
        return wp_naval_shadow_shadow_filter_cascade(layer, coord, size);
    }
    return wp_compare_level(wp_naval_shadow_shadow_cascades, wp_naval_shadow_shadow_sampler, coord.xy, layer, coord.z);
}




float wp_naval_shadow_shadow_map_visibility(uint index, float3 position, float3 normal) {
    let coord = wp_naval_shadow_shadow_coord(index, position, normal);
    if (any(coord.xy < float2(0.0)) || any(coord.xy > float2(1.0)) || coord.z > 1.0) {
        return 1.0;
    }
    let filtered = wp_naval_shadow_shadow_compare(index, coord, wp_naval_shadow_shadows.settings.y > 0.5);
    return lerp(1.0, filtered, wp_naval_shadow_shadows.settings.x);
}




float wp_naval_shadow_shadow_cover(uint index, float3 position) {
    let projected = wp_naval_shadow_shadows.maps[index].mul(float4(position, 1.0), matrix);
    let coord = projected.xyz / projected.w;
    let edge = max(abs(coord.x - 0.5), abs(coord.y - 0.5)) * 2.0;
    let depth = select(coord.z >= 0.0 && coord.z <= 1.0, 1.0, 0.0);
    var cover = (1.0 - smoothstep(wp_naval_shadow_SHADOW_EDGE_START, wp_naval_shadow_SHADOW_EDGE_END, edge)) * depth;
    if (index == 0u) {
        cover *= 1.0 - smoothstep(0.0, 1.0, dot(wp_naval_shadow_shadows.seam.xyz, position) + wp_naval_shadow_shadows.seam.w);
    }
    return cover;
}




float wp_naval_shadow_shadow_near_share(float3 position) {
    return wp_naval_shadow_shadow_cover(0u, position) * wp_naval_shadow_shadows.maps[0].state.x;
}



float wp_naval_shadow_occluder_half(uint bits) {
    let magnitude = bits & 0x7fffu;
    return select(magnitude < 0x400u, 0.0, asfloat((magnitude + 0x1c000u) << 13u));
}



float wp_naval_shadow_occluder_texel(int x, int y, float depth) {
    let index = clamp(y, 0, wp_naval_shadow_SUN_OCCLUDER_SIZE - 1) * wp_naval_shadow_SUN_OCCLUDER_SIZE + clamp(x, 0, wp_naval_shadow_SUN_OCCLUDER_SIZE - 1);
    let pair = wp_naval_shadow_sun_occluder_texels[wp_naval_shadow_SUN_OCCLUDER_SIZE * wp_naval_shadow_SUN_OCCLUDER_SIZE + index / 2];
    let optical = wp_naval_shadow_occluder_half(select((index & 1) == 1, pair >> 16u, pair & 0xffffu));
    
    if (optical <= 0.0) {
        return 1.0;
    }
    let span = wp_naval_shadow_sun_occluder_texels[index];
    let front = wp_naval_shadow_sun_occluders.params.x - wp_naval_shadow_occluder_half(span & 0xffffu);
    let back = wp_naval_shadow_sun_occluders.params.y + wp_naval_shadow_occluder_half(span >> 16u);
    let share = clamp((depth - front) / max(back - front, 1.0), 0.0, 1.0);
    return exp(-optical * share);
}



float wp_naval_shadow_occluder_transmittance(float3 position) {
    if (wp_naval_shadow_sun_occluders.params.w < 0.5) {
        return 1.0;
    }
    let uv = float2(dot(position, wp_naval_shadow_sun_occluders.axis_u.xyz) + wp_naval_shadow_sun_occluders.axis_u.w,
        dot(position, wp_naval_shadow_sun_occluders.axis_v.xyz) + wp_naval_shadow_sun_occluders.axis_v.w);
    let edge = min(min(uv.x, 1.0 - uv.x), min(uv.y, 1.0 - uv.y));
    if (edge <= 0.0) {
        return 1.0;
    }
    let depth = dot(position, wp_naval_shadow_sun_occluders.axis_d.xyz) + wp_naval_shadow_sun_occluders.axis_d.w;
    let p = uv * float(wp_naval_shadow_SUN_OCCLUDER_SIZE) - 0.5;
    let base = int2(floor(p));
    let f = p - floor(p);
    let top = lerp(wp_naval_shadow_occluder_texel(base.x, base.y, depth), wp_naval_shadow_occluder_texel(base.x + 1, base.y, depth), f.x);
    let bottom = lerp(wp_naval_shadow_occluder_texel(base.x, base.y + 1, depth), wp_naval_shadow_occluder_texel(base.x + 1, base.y + 1, depth), f.x);
    
    return lerp(1.0, lerp(top, bottom, f.y), clamp(edge * 32.0, 0.0, 1.0) * wp_naval_shadow_shadows.settings.x);
}






float wp_naval_shadow_sun_shadow(float3 position, float3 normal) {
    if (!wp_naval_shadow_shadows_enabled()) {
        return 1.0;
    }
    return wp_naval_shadow_sun_shadow_maps(position, normal) * wp_naval_shadow_occluder_transmittance(position);
}



float wp_naval_shadow_sun_shadow_maps(float3 position, float3 normal) {
    if (!wp_naval_shadow_shadows_enabled()) {
        return 1.0;
    }
    
    var weights = wp_array_ef3af5ffeb(0.0, 0.0, 0.0, 0.0, 0.0);
    var rest = 1.0;
    var beyond = 1.0;
    for (var k = 0u; k < 5u; k++) {
        let i = wp_naval_shadow_SHADOW_ORDER[k];
        let share = wp_naval_shadow_shadow_cover(i, position) * wp_naval_shadow_shadows.maps[i].state.x;
        weights[k] = rest * share;
        rest *= 1.0 - share;
        if (k + 1u == wp_naval_shadow_SHADOW_HELD) {
            beyond = rest;
        }
    }
    
    
    var held = 0.0;
    var outside = rest;
    for (var k = 0u; k < 5u; k++) {
        if (weights[k] > 0.0) {
            let part = weights[k] * wp_naval_shadow_shadow_map_visibility(wp_naval_shadow_SHADOW_ORDER[k], position, normal);
            if (k < wp_naval_shadow_SHADOW_HELD) {
                held += part;
            } else {
                outside += part;
            }
        }
    }
    
    
    if (beyond > 0.0 && wp_naval_shadow_shadow_land_on()) {
        outside = min(outside, beyond * wp_naval_shadow_shadow_land(position, normal));
    }
    return held + outside;
}






float wp_naval_shadow_shadow_land_compare(uint index, float3 coord) {
    let layer = int(index) - 1;
    let d = 0.5 * wp_naval_shadow_shadows.maps[index].params.y;
    let z = coord.z;
    return 0.25 * (wp_compare_level(wp_naval_shadow_shadow_cascades, wp_naval_shadow_shadow_sampler, coord.xy + float2(-d, -d), layer, z)
        + wp_compare_level(wp_naval_shadow_shadow_cascades, wp_naval_shadow_shadow_sampler, coord.xy + float2(d, -d), layer, z)
        + wp_compare_level(wp_naval_shadow_shadow_cascades, wp_naval_shadow_shadow_sampler, coord.xy + float2(-d, d), layer, z)
        + wp_compare_level(wp_naval_shadow_shadow_cascades, wp_naval_shadow_shadow_sampler, coord.xy + float2(d, d), layer, z));
}



float wp_naval_shadow_shadow_land_visibility(uint index, float3 position, float3 normal) {
    let coord = wp_naval_shadow_shadow_coord(index, position, normal);
    if (any(coord.xy < float2(0.0)) || any(coord.xy > float2(1.0)) || coord.z > 1.0) {
        return 1.0;
    }
    var filtered: float = (float)0;
    if (wp_naval_shadow_shadows.settings.y > 0.5) {
        filtered = wp_naval_shadow_shadow_land_compare(index, coord);
    } else {
        filtered = wp_compare_level(wp_naval_shadow_shadow_cascades, wp_naval_shadow_shadow_sampler, coord.xy, int(index) - 1, coord.z);
    }
    return lerp(1.0, filtered, wp_naval_shadow_shadows.settings.x);
}



float wp_naval_shadow_shadow_land(float3 position, float3 normal) {
    var rest = 1.0;
    var result = 0.0;
    for (var i = wp_naval_shadow_SHADOW_LAND_FIRST; i < wp_naval_shadow_SHADOW_MAPS; i++) {
        if (wp_naval_shadow_shadows.maps[i].state.x < 0.5) {
            continue;
        }
        let share = wp_naval_shadow_shadow_cover(i, position);
        if (share > 0.0) {
            result += rest * share * wp_naval_shadow_shadow_land_visibility(i, position, normal);
            rest *= 1.0 - share;
            if (rest <= 0.0) {
                break;
            }
        }
    }
    return result + rest;
}




float wp_naval_shadow_shadow_land_share(float3 position) {
    if (!wp_naval_shadow_shadows_enabled() || !wp_naval_shadow_shadow_land_on()) {
        return 0.0;
    }
    var beyond = 1.0;
    for (var k = 0u; k < wp_naval_shadow_SHADOW_HELD; k++) {
        let i = wp_naval_shadow_SHADOW_ORDER[k];
        beyond *= 1.0 - wp_naval_shadow_shadow_cover(i, position) * wp_naval_shadow_shadows.maps[i].state.x;
    }
    var rest = 1.0;
    for (var i = wp_naval_shadow_SHADOW_LAND_FIRST; i < wp_naval_shadow_SHADOW_MAPS; i++) {
        if (wp_naval_shadow_shadows.maps[i].state.x > 0.5) {
            rest *= 1.0 - wp_naval_shadow_shadow_cover(i, position);
        }
    }
    return beyond * (1.0 - rest);
}




float wp_naval_shadow_water_shadow_map(uint index, float3 position, bool soft) {
    let coord = wp_naval_shadow_shadow_coord(index, position, float3(0.0, 1.0, 0.0));
    if (any(coord < float3(0.0)) || any(coord > float3(1.0))) {
        return 1.0;
    }
    if (wp_naval_shadow_shadows.maps[index].hulls.z > 0.5) {
        return lerp(1.0, wp_naval_shadow_water_view_shadow(index, coord), wp_naval_shadow_shadows.settings.x);
    }
    return lerp(1.0, wp_naval_shadow_shadow_compare(index, coord, soft), wp_naval_shadow_shadows.settings.x);
}








float wp_naval_shadow_water_view_shadow(uint index, float3 coord) {
    let map = wp_naval_shadow_shadows.maps[index];
    let layer = int(index) - 1;
    let p = coord.xy * map.params.x - 0.5;
    let base = floor(p);
    let f = p - base;
    let uv = (base + 1.0) / map.params.x;
    let lit = textureGatherCompare(wp_naval_shadow_shadow_cascades, wp_naval_shadow_shadow_sampler, uv, layer, coord.z);
    let past_first = textureGatherCompare(wp_naval_shadow_shadow_cascades, wp_naval_shadow_shadow_sampler, uv, layer, map.hulls.x);
    let past_last = textureGatherCompare(wp_naval_shadow_shadow_cascades, wp_naval_shadow_shadow_sampler, uv, layer, map.hulls.y);
    
    
    let visible = float4(1.0) - (float4(1.0) - lit) * past_first * (float4(1.0) - past_last);
    
    return lerp(lerp(visible.w, visible.z, f.x), lerp(visible.x, visible.y, f.x), f.y);
}











float wp_naval_shadow_water_sun_shadow(float3 position, uint quality) {
    if (!wp_naval_shadow_shadows_enabled() || quality == 0u) {
        return 1.0;
    }
    
    
    
    var rest = 1.0;
    var result = 0.0;
    
    var held = 0.0;
    var beyond = 1.0;
    for (var k = 0u; k < 5u; k++) {
        let i = wp_naval_shadow_SHADOW_ORDER[k];
        if (rest > 0.0 && wp_naval_shadow_shadows.maps[i].state.x >= 0.5) {
            let share = wp_naval_shadow_shadow_cover(i, position);
            if (share > 0.0) {
                result += rest * share * wp_naval_shadow_water_shadow_map(i, position, wp_naval_shadow_water_shadow_soft(i, quality));
                rest *= 1.0 - share;
            }
        }
        if (k + 1u == wp_naval_shadow_SHADOW_HELD) {
            held = result;
            beyond = rest;
        }
        if (rest <= 0.0 && k + 1u >= wp_naval_shadow_SHADOW_HELD) {
            break;
        }
    }
    
    
    var outside = result - held + rest;
    if (beyond > 0.0 && wp_naval_shadow_shadow_land_on()) {
        outside = min(outside, beyond * wp_naval_shadow_water_land_shadow(position));
    }
    return (held + outside) * wp_naval_shadow_occluder_transmittance(position);
}


float wp_naval_shadow_water_land_shadow(float3 position) {
    var rest = 1.0;
    var result = 0.0;
    for (var i = wp_naval_shadow_SHADOW_LAND_FIRST; i < wp_naval_shadow_SHADOW_MAPS; i++) {
        if (wp_naval_shadow_shadows.maps[i].state.x < 0.5) {
            continue;
        }
        let share = wp_naval_shadow_shadow_cover(i, position);
        if (share > 0.0) {
            result += rest * share * wp_naval_shadow_water_shadow_map(i, position, false);
            rest *= 1.0 - share;
            if (rest <= 0.0) {
                break;
            }
        }
    }
    return result + rest;
}




bool wp_naval_shadow_water_shadow_soft(uint index, uint quality) {
    return ((index == 0u || index == 2u) && quality >= 2u) || (index == 1u && quality >= 3u);
}







struct wp_naval_camera_Camera {
    float4x4 view;
    float4x4 projection;
    float4x4 view_projection;
    float4x4 inverse_view;
    float4x4 inverse_projection;
    float4x4 inverse_view_projection;
    float3 position;
    float time;
    float4 viewport;
    float near;
    float far;
    float tan_half_fov_y;
    float aspect;
    float dt;
    uint frame;
    float curvature;
    uint padding;
};[[vk::binding(0, 0)]] ConstantBuffer<wp_naval_camera_Camera> wp_naval_camera_camera : register(b0, space0);





float3 wp_naval_camera_curved(float3 world) {
    let across = world.xz - wp_naval_camera_camera.position.xz;
    return float3(world.x, world.y - wp_naval_camera_camera.curvature * dot(across, across), world.z);
}

float4 wp_naval_camera_world_to_clip(float3 world) {
    return mul(float4(wp_naval_camera_curved(world), 1.0), wp_naval_camera_camera.view_projection);
}



float2 wp_naval_camera_ndc_from_pixel(float2 pixel) {
    let uv = pixel * wp_naval_camera_camera.viewport.zw;
    return float2(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);
}


float3 wp_naval_camera_view_ray(float2 ndc) {
    let near_point = mul(float4(ndc, 1.0, 1.0), wp_naval_camera_camera.inverse_view_projection);
    return normalize(near_point.xyz / near_point.w - wp_naval_camera_camera.position);
}




float wp_naval_camera_view_depth(float depth) {
    return wp_naval_camera_camera.far * wp_naval_camera_camera.near / (depth * (wp_naval_camera_camera.far - wp_naval_camera_camera.near) + wp_naval_camera_camera.near);
}


























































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
    wp_naval_lights_PointLights lights;
    wp_naval_ocean_water_properties_WaterField water;
};[[vk::binding(0, 1)]] ConstantBuffer<Surface> surface : register(b0, space1);
[[vk::binding(1, 1)]] Texture2D<float4> foam_map : register(t1, space1);
[[vk::binding(2, 1)]] SamplerState foam_sampler : register(s2, space1);

[[vk::binding(3, 1)]] Texture2D<float4> scene_color : register(t3, space1);
[[vk::binding(4, 1)]] Texture2D<float> scene_depth : register(t4, space1);

[[vk::binding(11, 1)]] Texture2D<float4> cloud_map : register(t11, space1);
[[vk::binding(12, 1)]] SamplerState cloud_sampler : register(s12, space1);
[[vk::binding(13, 1)]] ConstantBuffer<wp_naval_clouds_shadow_CloudShadow> cloud_params : register(b13, space1);

[[vk::binding(14, 1)]] Texture2D<float4> underwater_probe : register(t14, space1);

[[vk::binding(0, 3)]] Texture2D<float4> sky_atlas : register(t0, space3);
[[vk::binding(1, 3)]] SamplerState sky_sampler : register(s1, space3);
[[vk::binding(2, 3)]] ConstantBuffer<wp_naval_ocean_sky_environment_SkyEnvironment> sky_env : register(b2, space3);

static const int CASCADES = 3;

static const int REFLECTION_STEPS = 16;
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
    let across = grid - wp_naval_camera_camera.position.xz;
    let range = length(across);
    if (skirt > 0.5 && wp_naval_camera_camera.curvature > 0.0) {
        let sea_horizon = sqrt(max(wp_naval_camera_camera.position.y, 0.0) / wp_naval_camera_camera.curvature);
        if (sea_horizon > range && range > 1.0) {
            
            
            let edge = BEYOND_DEPTH * wp_naval_camera_camera.far;
            let first = clamp(sqrt(max(edge * edge - wp_naval_camera_camera.position.y * wp_naval_camera_camera.position.y, 0.0)), range, sea_horizon);
            let reach = first * pow(sea_horizon / first, (skirt - 1.0) / (SKIRT_ROWS - 1.0));
            grid = wp_naval_camera_camera.position.xz + across * (reach / range);
        }
    }
    
    
    
    
    
    var spacing = select(horizon, wp_input.level.y, cell * (morph + 1.0));
    if (horizon && wp_naval_camera_camera.curvature > 0.0) {
        let seen = sqrt(max(wp_naval_camera_camera.position.y, 0.0) / wp_naval_camera_camera.curvature) + sqrt(CREST_BEYOND / wp_naval_camera_camera.curvature);
        let wp_out = grid - wp_naval_camera_camera.position.xz;
        let reach = length(wp_out);
        if (reach > seen) {
            grid = wp_naval_camera_camera.position.xz + wp_out * (seen / reach);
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
        grid = wp_naval_camera_camera.position.xz + float2(sin(bearing), cos(bearing)) * reach;
        spacing = reach * max(surface.fan.y, surface.detail.w * reach);
    }
    let offset = ninja_displacement(grid, spacing);
    var world = float3(grid.x + offset.x, offset.y, grid.y + offset.z);
    
    
    
    
    
    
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
        let da = ninja_displacement(pa, spacing);
        let db = ninja_displacement(pb, spacing);
        let dc = ninja_displacement(pc, spacing);
        let coarse_world = (float3(pa.x + da.x, da.y, pa.y + da.z) * wa
            + float3(pb.x + db.x, db.y, pb.y + db.z) * wb
            + float3(pc.x + dc.x, dc.y, pc.y + dc.z) * wc);
        world = lerp(world, coarse_world, coarse);
    }
    var wp_output: VertexOut = (VertexOut)0;
    wp_output.clip = wp_naval_camera_world_to_clip(world);
    {
        
        
        
        let wp_line = wp_naval_camera_curved(world) - wp_naval_camera_camera.position;
        let limit = wp_naval_camera_camera.far * (BEYOND_DEPTH + (0.9995 - BEYOND_DEPTH) * max(skirt, 0.0) / SKIRT_ROWS);
        if (length(wp_line) > limit) {
            wp_output.clip = mul(float4(wp_naval_camera_camera.position + wp_line * (limit / length(wp_line)), 1.0), wp_naval_camera_camera.view_projection);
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
    let wind = wp_naval_ocean_waves_waves.wind.xy;
    let along = dot(xz, wind);
    let across = dot(xz, float2(-wind.y, wind.x));
    let size = wp_naval_ocean_waves_waves.gusts.z;
    let travel = wp_naval_ocean_waves_waves.wind.z * wp_naval_ocean_waves_waves.gusts.y * wp_naval_ocean_waves_waves.gusts.w;
    var gust = 0.0;
    var variance = 0.0;
    for (var i = 0; i < 3; i++) {
        let octave = octaves[i];
        let width = size * octave.y;
        let shown = (1.0 - smoothstep(width * GUST_FADE_START, width * GUST_FADE_END, length)) * octave.z;
        let cell = float2((along - travel * octave.w) / (size * octave.x), across / width);
        gust += (wp_naval_ocean_noise_value_noise(cell, 301u + uint(i)) - 0.5) * shown;
        variance += shown * shown;
    }
    gust /= GUST_SUM_DEVIATION;
    variance /= GUST_TOTAL_WEIGHT;
    let strength = wp_naval_ocean_waves_waves.gusts.x;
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
    let wind = wp_naval_ocean_waves_waves.wind.xy;
    let crestward = float2(-wind.y, wind.x);
    let grazing = smoothstep(ANISOTROPY / 2.0, ANISOTROPY, wide / max(min(across, down), 1e-6));
    let gain = gust_gain(xz, wide);
    let top = wp_naval_ocean_waves_waves.info.x;
    let shore = wp_naval_ocean_waves_shore_at(xz);
    
    var hulls = wp_naval_ocean_waves_HullSurface(float2(0.0), float3(0.0), float2(0.0), 0.0);
    if (wp_naval_ocean_waves_hull_sea_active()) {
        hulls = wp_naval_ocean_waves_hull_surface(xz, at, footprint, shore);
    }
    var slope = float2(0.0);
    var strain = float3(0.0);
    var foam = 0.0;
    var fresh = 0.0;
    var foam_soft = 0.0;
    var bubbles = 0.0;
    let still = 1.0 - calm;
    var variance = wp_naval_ocean_waves_waves.tail.x * still * gain;
    var unresolved = wp_naval_ocean_waves_waves.tail.y * still * gain;
    for (var i = 0; i < CASCADES; i++) {
        let tile = wp_naval_ocean_waves_waves.tile[i];
        let copies = wp_naval_ocean_waves_scatter(xz, i);
        
        let level = log2(footprint * wp_naval_ocean_waves_waves.texels[i]);
        let detail = 1.0 - smoothstep(top - 1.0, top, level);
        let read_derivatives = wp_naval_ocean_waves_copies_grad(wp_naval_ocean_waves_field_derivatives, copies, i, ddx / tile, ddy / tile);
        let read_extras = wp_naval_ocean_waves_copies_grad(wp_naval_ocean_waves_field_extras, copies, i, ddx / tile, ddy / tile);
        
        
        let kept = shore.scales[i];
        let derivatives = wp_naval_ocean_waves_mix_zero(read_derivatives, copies) * kept;
        let means = wp_naval_ocean_waves_mix_mean(read_extras, copies) * float4(1.0, kept * kept, 1.0, kept * kept);
        let extras = float4(wp_naval_ocean_waves_mix_zero(read_extras, copies).x * kept, means.y, means.z, means.w);
        
        let crests = select(i > 0, smoothstep(GATE_NONE, GATE_FULL, -(strain.x + strain.y) * wp_naval_ocean_waves_waves.gates[i]), 1.0);
        let shown = crests * wp_naval_ocean_waves_breaking_group(xz, extras.y, extras.w, i) * detail;
        foam = max(foam, extras.y * shown);
        fresh = max(fresh, extras.w * shown);
        
        let spread = wp_naval_ocean_waves_mix_mean(wp_naval_ocean_waves_copies_grad(wp_naval_ocean_waves_field_extras, copies, i, crestward * max(wide, CREST_SPREAD) / tile,
            wind * max(wide, CROSS_SPREAD) / tile), copies) * (kept * kept);
        let spread_shown = crests * wp_naval_ocean_waves_breaking_group(xz, spread.y, spread.w, i) * detail;
        bubbles = max(bubbles, spread.w * spread_shown);
        foam_soft = max(foam_soft, spread.y * spread_shown);
        let roughened = 1.0 + (gain - 1.0) * wp_naval_ocean_waves_waves.gust_shares[i];
        let stilled = 1.0 - calm * wp_naval_ocean_waves_waves.slick_shares[i];
        slope += derivatives.xy * detail * stilled * sqrt(roughened);
        strain += float3(derivatives.zw, extras.x) * detail;
        let filtered = wp_naval_ocean_waves_mix_variance(read_extras, read_derivatives, copies);
        
        let share = wp_naval_ocean_waves_waves.slope_lengths[i] / max(wide, 1e-3);
        let settled = lerp(filtered, wp_naval_ocean_waves_waves.slopes[i] * max(1.0 - share, 0.0), (1.0 - smoothstep(SETTLE_FULL, SETTLE_START, share)) * grazing);
        let cascade_variance = lerp(wp_naval_ocean_waves_waves.slopes[i], settled, detail) * stilled * roughened * kept * kept;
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
        let ripple_level = max(log2(footprint * wp_naval_ocean_waves_waves.tail.w), 0.0);
        let ripple_shown = 1.0 - smoothstep(top - 1.0, top, ripple_level);
        let read = wp_sample(wp_naval_ocean_waves_field_derivatives, wp_naval_ocean_waves_field_sampler, xz / wp_naval_ocean_waves_waves.tail.z + 0.5 / wp_naval_ocean_waves_waves.info.z, finest);
        let drawn = -max(1.0 - ripple_level / top, 0.0) * ripple_shown;
        let kept = shore.scales[finest];
        ripple_slope = read.xy * ripple_shown * still * sqrt(gain) * kept;
        ripple_variance = min(wp_naval_ocean_waves_waves.slopes[finest], wp_naval_ocean_waves_waves.tail.x) * drawn * still * gain * kept * kept;
        ripple_unresolved = min(wp_naval_ocean_waves_waves.slopes[finest], wp_naval_ocean_waves_waves.tail.y) * drawn * still * gain * kept * kept;
    }
    
    let surf_cover = wp_naval_ocean_waves_surf_at(at, wide, footprint);
    bubbles = max(bubbles, surf_cover.x);
    
    let gathered = 1.0 / clamp(jacobian, FOAM_JACOBIAN_MIN, FOAM_JACOBIAN_MAX);
    return WaveSample(
        world + ripple_slope + hulls.world,
        jacobian,
        foam * gathered,
        fresh * gathered,
        foam_soft * gathered,
        wp_naval_ocean_waves_waves.info.w * wp_naval_ocean_waves_shore_whitecaps(shore),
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
    return wp_naval_aerial_aerial_apply(color, world);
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
    return wp_naval_ocean_sky_environment_env_radiance(sky_atlas, sky_sampler, sky_env, normalize(float3(direction.x, max(direction.y, 0.0), direction.z)), roughness);
}

float3 underside(float3 view, float3 normal, float3 pigment, float3 absorption, float3 sun_direction, float3 sun_color) {
    let incident = -view;
    let down = -normal;
    let refracted = refract(incident, down, WATER_IOR);
    let mirrored = wp_naval_ocean_underwater_ray_water_path_light(reflect(incident, down), 0.0, MIRRORED_DEEP, pigment, absorption, sun_direction, sun_color);
    let window = lerp(sky_reflection(refracted, 0.0) * WINDOW_GAIN, mirrored, water_fresnel(max(dot(refracted, normal), 0.0)));
    return select(dot(refracted, refracted) > 1e-6, window, mirrored);
}




struct JkaWaterBoundary {
    float4 bounds;
    float4 depth;
    uint4 counts;
    float4 scale;
    uint4 tiles;
    uint4 pvs[8];
    float4 triangles[512];
    float4 sky[16];
    uint4 candidates[128];
    float4 sky_uv;
    float4 sky_plane;
    float4 shelf;
};[[vk::binding(16, 1)]] ConstantBuffer<JkaWaterBoundary> jka_boundary : register(b16, space1);
[[vk::binding(22, 1)]] Texture2D<float4> jka_sky_roof : register(t22, space1);




bool jka_water_is_admitted_exterior(float2 grid) {
    let p = grid * jka_boundary.scale.x;
    let exterior = any(p < jka_boundary.bounds.xy) || any(p > jka_boundary.bounds.zw);
    return exterior && jka_boundary.counts.y > 0u && jka_water_contains(grid);
}



static const float JKA_WATER_COVER_REACH = 2048.0;





bool jka_water_covered(float2 grid, float height) {
    if (jka_boundary.sky_uv.z <= 0.0) { return false; }
    let uv = (grid * jka_boundary.scale.x - jka_boundary.sky_uv.xy) * jka_boundary.sky_uv.zw;
    if (any(uv < float2(0.0)) || any(uv >= float2(1.0))) { return false; }
    let cover = wp_load(jka_sky_roof, int2(uv * float2(wp_dims(jka_sky_roof))), 0).xy;
    let above = select(cover.x > height, cover.x, cover.y);
    return above > height && above < height + JKA_WATER_COVER_REACH;
}

float jka_water_sky_admission(float2 grid) {
    if (jka_water_is_admitted_exterior(grid)) { return 1.0; }
    return select(jka_water_covered(grid, jka_boundary.sky_plane.x + 8.0), 0.0, 1.0);
}
float jka_water_sun_admission(float2 grid) {
    return jka_water_sky_admission(grid);
}

bool jka_water_column_contains(float3 position) {
    return (jka_boundary.depth.y < 0.5 || position.y >= jka_boundary.depth.x)
        && jka_water_contains(position.xz);
}

bool jka_water_contains(float2 grid) {
    
    if (jka_boundary.counts.w == 2u) { return true; }
    let p = grid * jka_boundary.scale.x;
    let bounds = jka_boundary.bounds;
    if (any(p < bounds.xy) || any(p > bounds.zw)) {
        
        var found_x = false;
        var found_z = false;
        let xs = select(p.x < bounds.x, 1u, select(p.x > bounds.z, 2u, 0u));
        let zs = select(p.y < bounds.y, 3u, select(p.y > bounds.w, 4u, 0u));
        let xc = select(xs == 1u, bounds.x, bounds.z);
        let zc = select(zs == 3u, bounds.y, bounds.w);
        for (var i = 0u; i < jka_boundary.counts.y; i += 1u) {
            let s = jka_boundary.sky[i];
            let side = uint(s.w);
            if ((side == 1u && p.x <= s.x + 2.0 && p.y >= s.y && p.y <= s.z)
                || (side == 2u && p.x >= s.x - 2.0 && p.y >= s.y && p.y <= s.z)
                || (side == 3u && p.y <= s.x + 2.0 && p.x >= s.y && p.x <= s.z)
                || (side == 4u && p.y >= s.x - 2.0 && p.x >= s.y && p.x <= s.z)) {
                return true;
            }
            if (side == xs && zc >= s.y - 2.0 && zc <= s.z + 2.0) { found_x = true; }
            if (side == zs && xc >= s.y - 2.0 && xc <= s.z + 2.0) { found_z = true; }
        }
        return xs != 0u && zs != 0u && found_x && found_z;
    }
    let uv = clamp((p - bounds.xy) / max(bounds.zw - bounds.xy, float2(1e-4)),
        float2(0.0), float2(0.999999));
    if (jka_boundary.counts.z != 0u) {
        let xy = uint2(floor(uv * 32.0));
        let row = jka_boundary.pvs[xy.y >> 2u][xy.y & 3u];
        if ((row & (1u << xy.x)) == 0u) { return false; }
    }
    if (jka_boundary.counts.w == 1u || jka_boundary.counts.x == 0u) { return true; }
    let xy = uint2(floor(uv * 8.0));
    let tile = xy.y * 8u + xy.x;
    let code = (jka_boundary.tiles[tile >> 4u] >> ((tile & 15u) * 2u)) & 3u;
    if (code == 1u) { return false; }
    if (code == 2u) { return true; }
    let tolerance = jka_boundary.scale.y;
    for (var i = 0u; i < jka_boundary.counts.x; i += 1u) {
        if (jka_boundary.counts.w == 3u) {
            let word = tile * 8u + (i >> 5u);
            if ((jka_boundary.candidates[word >> 2u][word & 3u] & (1u << (i & 31u))) == 0u) { continue; }
        }
        let t0 = jka_boundary.triangles[i * 2u];
        let t1 = jka_boundary.triangles[i * 2u + 1u];
        let a = t0.xy;
        let b = t0.zw;
        let c = t1.xy;
        if (any(p < min(a, min(b, c)) - float2(tolerance))
            || any(p > max(a, max(b, c)) + float2(tolerance))) { continue; }
        let ab = b - a;
        let bc = c - b;
        let ca = a - c;
        let e0 = (ab.x * (p.y - a.y) - ab.y * (p.x - a.x)) / max(length(ab), 1e-4);
        let e1 = (bc.x * (p.y - b.y) - bc.y * (p.x - b.x)) / max(length(bc), 1e-4);
        let e2 = (ca.x * (p.y - c.y) - ca.y * (p.x - c.x)) / max(length(ca), 1e-4);
        if (all(float3(e0, e1, e2) >= float3(-tolerance))
            || all(float3(e0, e1, e2) <= float3(tolerance))) { return true; }
    }
    return false;
}




float3 jka_surface_legacy_fog(float3 color, float3 world) {
    let mode = surface.fog.x;
    if (mode < 0.5) { return color; }
    let delta = world - wp_naval_camera_camera.position;
    let depth = max(surface.fog_color.w, 1e-4);
    var amount = 0.0;
    if (mode < 1.5) {
        let forward = normalize((mul(float4(0.0, 0.0, -1.0, 0.0), wp_naval_camera_camera.inverse_view)).xyz);
        let scaled = max(dot(delta, forward), 0.0) / depth * surface.fog.y;
        amount = 1.0 - exp(-5.5412635 * scaled * scaled);
    } else {
        amount = 1.0 - exp(-length(delta) / depth * surface.fog.y * 0.26);
    }
    return lerp(color, surface.fog_color.rgb, clamp(amount, 0.0, 1.0));
}





float jka_crest_scale_from_bounds(float4 bounds, float fft_mix, float analytic, float mode) {
    if (mode < 0.5) { return 1.0; }
    let band_bound = dot(bounds.xyz, float3(1.732051, 1.732051, 1.0));
    var bound = band_bound;
    var budget = 0.9;
    if (mode > 2.5) {
        bound = max(band_bound, bounds.w);
        
        
        
        if (fft_mix > 0.0 && bound <= 0.0) { return 0.00006103515625; }
    } else if (mode > 1.5) {
        if (bounds.w > 0.0) { bound = bounds.w; }
        budget = 1.15;
    }
    return min(1.0, budget / max(bound * fft_mix + analytic, 1e-5));
}





float jka_crest_jacobian(float3 strain) {
    return (1.0 + strain.x) * (1.0 + strain.y) - strain.z * strain.z;
}
float jka_crest_spilling_cue(float jacobian, float height_metres, float significant_height) {
    let high = smoothstep(0.0, 0.22, height_metres / max(significant_height, 0.1));
    return (1.0 - smoothstep(0.15, 0.7, jacobian)) * high;
}




[[vk::binding(9, 2)]] StructuredBuffer<float4> jka_crest_bounds : register(t9, space2);

float jka_crest_scale(float4 wave, float4 motion, float mode) {
    return jka_crest_scale_from_bounds(jka_crest_bounds[0], motion.z,
        abs(wave.w * wave.z * motion.y), mode);
}






struct NinjaRiverSimChannels {
    float2 velocity;
    float density;
    float wetmap;
    float pressure;
    float divergence;
};NinjaRiverSimChannels ninja_river_sim_channels(float4 vd, float4 pd, float inverse_density_on_alpha) {
    
    
    return NinjaRiverSimChannels(vd.rg, select(inverse_density_on_alpha > 0.0, vd.a, vd.b),
        (1.0 - inverse_density_on_alpha) * vd.a, pd.r, pd.g);
}

struct NinjaRiverFlowParams {
    float strength;
    float speed;
    float uv_tile;
    float2 uv_tile_xy;
    float2 panning;
    float velocity_clamp;
    float velocity_masked_by_density;
    float density_clamp;
    float density_pow;
    float density_mult;
    float density_mask_pow;
    float normal_const;
    float normal_velocity_boost;
};struct NinjaRiverFlowResolved {
    float min_density_mask_const_b;
    bool input_range_is_0_to_1;
    float subtract_3_const_b;
    float sample0_bias;
    float sample0_scale;
    float sample1_bias;
    float sample1_scale;
    float uv_offset_randomize;
    float3 color_add;
    bool density_invert;
};struct NinjaRiverFlow {
    float3 raw;
    float3 masked;
    float combined_density;
};struct NinjaRiverFlowPhases {
    float2 uv0;
    float2 uv1;
    float blend;
};float2 ninja_river_flow_base_uv(float2 world_xy_cm, float pan_time, NinjaRiverFlowParams p, NinjaRiverFlowResolved r) {
    let tiling = p.uv_tile * p.uv_tile_xy;
    return (world_xy_cm * 0.0001 + p.panning * pan_time) * tiling
        + float2(r.uv_offset_randomize);
}


NinjaRiverFlowPhases ninja_river_flow_phases(float2 base_uv, float phase_time, float2 velocity, float density, NinjaRiverFlowParams p, NinjaRiverFlowResolved r) {
    let mask = min(max(1.0 - p.velocity_masked_by_density, density), r.min_density_mask_const_b);
    let v = clamp(velocity, float2(-p.velocity_clamp), float2(p.velocity_clamp));
    let wp_naval_ocean_waves_displacement = p.strength * (mask * -v);
    let t = phase_time * p.speed;
    let phase0 = frac(t);
    let phase1 = frac(t + 0.5);
    let uv = select(r.input_range_is_0_to_1, base_uv * 2.0 - float2(r.subtract_3_const_b), base_uv);
    let uv0 = ((uv + wp_naval_ocean_waves_displacement * (phase0 - 0.5)) + float2(r.sample0_bias)) * r.sample0_scale;
    let uv1 = ((uv + wp_naval_ocean_waves_displacement * (phase1 - 0.5)) + float2(r.sample1_bias)) * r.sample1_scale;
    return NinjaRiverFlowPhases(uv0, uv1, abs((phase0 - 0.5) * 2.0));
}



float3 ninja_river_flow_raw(Texture2D<float4> tex, SamplerState samp, NinjaRiverFlowPhases phases) {
    let a = wp_sample(tex, samp, phases.uv0).rgb;
    let b = wp_sample(tex, samp, phases.uv1).rgb;
    return lerp(a, b, phases.blend);
}




NinjaRiverFlow ninja_river_large_white_flow(float3 raw, float density, float masked_tile_density, NinjaRiverFlowParams p, NinjaRiverFlowResolved r) {
    let d = min(density + masked_tile_density, p.density_clamp);
    return ninja_river_flow_density(raw, d, d, p, r, 1.0);
}




NinjaRiverFlow ninja_river_flow_density(float3 raw, float d, float combined_density, NinjaRiverFlowParams p, NinjaRiverFlowResolved r, float water_depth_factor) {
    let base = select(r.density_invert, float3(1.0) - raw, raw);
    let f = max(r.color_add, pow(base, float3(p.density_pow)) * p.density_mult)
        * water_depth_factor * pow(d, p.density_mask_pow);
    return NinjaRiverFlow(raw, f, combined_density);
}




float3 ninja_river_height_normal_samples(float center, float x, float y, float intensity) {
    return cross(float3(1.0, 0.0, (x - center) * intensity),
        float3(0.0, 1.0, (y - center) * intensity));
}

float3 ninja_river_height_normal(Texture2D<float4> tex, SamplerState samp, float2 uv, float offset, float intensity, float4 channel) {
    let c = dot(wp_sample(tex, samp, uv), channel);
    let x = dot(wp_sample(tex, samp, uv + float2(offset, 0.0)), channel);
    let y = dot(wp_sample(tex, samp, uv + float2(0.0, offset)), channel);
    return ninja_river_height_normal_samples(c, x, y, intensity);
}



float3 ninja_river_height_normal_level(Texture2D<float4> tex, SamplerState samp, float2 uv, float offset, float intensity, float4 channel) {
    let c = dot(wp_sample_level(tex, samp, uv, 0.0), channel);
    let x = dot(wp_sample_level(tex, samp, uv + float2(offset, 0.0), 0.0), channel);
    let y = dot(wp_sample_level(tex, samp, uv + float2(0.0, offset), 0.0), channel);
    return ninja_river_height_normal_samples(c, x, y, intensity);
}




float ninja_river_sine_height(float sample_r, float frequency, float weight, float limit, float sine_period, float4 channel) {
    let angle = max(min(sample_r * frequency, limit), -limit);
    let h = sample_r * weight + sin(angle * (6.283185307179586 / sine_period));
    return dot(float4(h), channel);
}

float3 ninja_river_sine_height_normal(Texture2D<float4> tex, SamplerState samp, float2 uv, float offset, float intensity, float4 channel, float frequency, float weight, float limit, float sine_period) {
    let c = ninja_river_sine_height(wp_sample(tex, samp, uv).r, frequency, weight, limit, sine_period, channel);
    let x = ninja_river_sine_height(wp_sample(tex, samp, uv + float2(offset, 0.0)).r, frequency, weight, limit, sine_period, channel);
    let y = ninja_river_sine_height(wp_sample(tex, samp, uv + float2(0.0, offset)).r, frequency, weight, limit, sine_period, channel);
    return ninja_river_height_normal_samples(c, x, y, intensity);
}



float2 ninja_river_tile1_uv(float2 mesh_uv, float2 tile_xy, float tiling, float2 offset, float2 pan, float time) {
    return mesh_uv * (tiling * tile_xy * tile_xy) + offset + pan * time;
}
float2 ninja_river_tile2_uv(float2 mesh_uv, float2 tile_xy, float tiling, float2 pan, float time) {
    return mesh_uv * (tiling * tile_xy) + pan * time;
}



float3 ninja_river_tile_normal(float3 n1, float3 n2, float tile2_mult, float2 velocity, float masked_by_velocity, float density_multiplier, float height_mask) {
    let vmask = max(1.0 - saturate(abs(velocity.x * velocity.y)), 1.0 - masked_by_velocity);
    return (n1 + n2 * tile2_mult) * density_multiplier * vmask * height_mask;
}

struct NinjaRiverNormalTerms {
    float3 combined;
    float flatten_amount;
    float3 additional;
};NinjaRiverNormalTerms ninja_river_normal_terms(float3 base_sim_normal, float3 tile_normal, NinjaRiverFlow flow, float2 velocity, NinjaRiverFlowParams p, float speed_power_const_exponent) {
    let speed = length(velocity);
    let rg = pow(flow.raw.rg, float2(0.45)) * 2.0 - float2(1.0);
    let density_mask = saturate(pow(flow.combined_density, p.density_pow));
    let strength = pow(speed, speed_power_const_exponent) * (p.normal_velocity_boost * 0.5) + p.normal_const;
    let combined = base_sim_normal + tile_normal + float3(rg * density_mask * strength, 1.0);
    let s = saturate(speed);
    return NinjaRiverNormalTerms(combined, 0.5, combined * float3(s, s, 1.0));
}



float ninja_river_edge_mask(float2 uv, float exponent, float horizontal, float vertical, float sine_period) {
    let w = pow(sin(uv * (0.5 * 6.283185307179586 / sine_period)), float2(exponent));
    return min(max(w.x, 1.0 - horizontal), max(w.y, 1.0 - vertical));
}




float ninja_river_wetmap_foam(float wetmap, float raw_flow_b, float edge_mask, float nearest_surface_cm, float foam_color, float detail_pow, float detail_mult) {
    let distance_nonnegative = max(nearest_surface_cm, 0.0);
    var r = 1.0;
    if (distance_nonnegative > 0.0) {
        r = saturate(2.0 / distance_nonnegative);
    }
    let band = edge_mask * (((1.0 - r) * r) * 50.0)
        * (saturate(wetmap) * (1.0 - saturate(pow(wetmap, 0.05))));
    return band * foam_color + band * (pow(raw_flow_b, detail_pow) * detail_mult);
}

struct NinjaRiverColorParams {
    float sim_velocity_mult;
    float sim_velocity_pow;
    float sim_velocity_clamp;
    float flow_velocity_pow;
    float flow_velocity_mult;
    float flow_velocity_clamp;
    float low_velocity_pow;
    float low_velocity_mult;
    float color_mult;
    float color_pow;
    float color_velocity_mult;
    float color_velocity_pow;
    float color_velocity_clamp;
    float color_velocity_fade_distance_cm;
    float foam_color;
    float foam_detail_pow;
    float foam_detail_mult;
};float ninja_river_velocity_flow_color(NinjaRiverSimChannels sim, float flow_b, NinjaRiverColorParams p) {
    let v = abs(sim.velocity.x * sim.velocity.y);
    let drive = min(pow((max(sim.divergence, 0.0) * 2.0 + v * 0.25)
        * p.sim_velocity_mult, p.sim_velocity_pow), p.sim_velocity_clamp);
    return min(pow(drive * flow_b, p.flow_velocity_pow) * p.flow_velocity_mult,
        p.flow_velocity_clamp) + pow(flow_b, p.low_velocity_pow) * p.low_velocity_mult;
}



NinjaRiverFlowParams ninja_lake_flow_params() {
    return NinjaRiverFlowParams(
        0.4,   
        1.3,   
        40.0,  
        float2(1.0, 1.0),
        float2(0.0, -0.008), 
        5.0,   
        0.0,   
        1.0,   
        1.6,   
        80.0,  
        1.0,   
        -0.3,  
        -1.0   
    );
}


NinjaRiverFlowResolved ninja_lake_flow_resolved() {
    return NinjaRiverFlowResolved(1.0, false, 1.0, 1.0, 0.5, 1.0, 0.5, 0.0, float3(0.002), false);
}
NinjaRiverColorParams ninja_lake_color_params() {
    
    
    
    return NinjaRiverColorParams(1.4, 2.4, 5.0, 1.4, 100.0, 100.0, 1.0, 0.0,
        0.5, 1.0, 0.04, 2.0, 10.0, 2000.0, 0.5, 2.0, 8.0);
}



float2 ninja_lake_foam_terms(NinjaRiverSimChannels sim, float flow_b, float density) {
    let c = ninja_lake_color_params();
    let amplified = ninja_river_velocity_flow_color(sim, flow_b, c);
    let body = 0.1875 * amplified * (pow(max(density, 0.0), c.color_pow) * c.color_mult);
    let tint = min(pow(abs(sim.velocity.x * sim.velocity.y), c.color_velocity_pow) * c.color_velocity_mult,
        c.color_velocity_clamp);
    return float2(body, tint);
}








float ninja_dense_wake_coverage_from_raw(NinjaRiverSimChannels sim, float3 raw) {
    let p = ninja_lake_flow_params();
    let r = ninja_lake_flow_resolved();
    let divergence_mask = saturate((1.0 - pow(saturate(-sim.divergence), 0.1)) * 4.0);
    let flow = ninja_river_flow_density(raw, 1.0, 1.0, p, r, divergence_mask);
    return saturate(ninja_lake_foam_terms(sim, flow.masked.b, 1.0).x);
}



float4 ninja_dense_wake_over(float3 color, float opacity, float wake, float3 foam_color) {
    let base = saturate(opacity);
    let w = saturate(wake);
    if (w <= 0.0) { return float4(color, base); }
    let retained = base * (1.0 - w);
    let coverage = w + retained;
    return float4((foam_color * w + color * retained) / coverage, coverage);
}




float3 ninja_river_large_white_color(NinjaRiverSimChannels sim, NinjaRiverFlow flow, NinjaRiverColorParams p, float3 color1, float camera_distance_cm, bool amplify_flow, bool add_velocity, float wetmap_foam, float altitude_luma) {
    var f = flow.masked.b;
    if (amplify_flow) { f = ninja_river_velocity_flow_color(sim, f, p); }
    var result = color1 * (f + pow(flow.combined_density, p.color_pow) * p.color_mult);
    if (add_velocity) {
        let v = min(pow(abs(sim.velocity.x * sim.velocity.y), p.color_velocity_pow)
            * p.color_velocity_mult, p.color_velocity_clamp);
        let fade = 1.0 - saturate((camera_distance_cm - p.color_velocity_fade_distance_cm)
            / p.color_velocity_fade_distance_cm);
        result += float3(v * fade);
    }
    return (result + float3(wetmap_foam)) * altitude_luma;
}

struct NinjaRiverRoughnessParams {
    float flow_mult;
    float flow_clamp;
    float main_roughness;
    float map_tiling;
    float map_clamp;
    float map_pow;
    float map_kill_radius_cm;
};float2 ninja_river_roughness_uv(float2 world_xy_cm, NinjaRiverRoughnessParams p) {
    return world_xy_cm * 0.0001 * p.map_tiling;
}




float ninja_river_large_white_roughness(float sim_density, float masked_flow_b, float final_graph_normal_x, float roughness_tex_r, float pixel_depth_cm, float two_sided_sign, float fluid_sim_roughness_mult, NinjaRiverRoughnessParams p) {
    let detail = min(pow(max(final_graph_normal_x, roughness_tex_r), p.map_pow), p.map_clamp)
        * saturate(pixel_depth_cm * (0.01 / p.map_kill_radius_cm));
    let flow = min(masked_flow_b * p.flow_mult, p.flow_clamp);
    return min(max(sim_density * fluid_sim_roughness_mult, flow + p.main_roughness + detail), two_sided_sign);
}






float ninja_river_medium_white_distance_density(float combined_density, float signed_distance_cm, float radius_cm, float exponent, float multiplier, float high_clamp) {
    let distance_density = min(pow(saturate(radius_cm / signed_distance_cm), exponent) * multiplier, high_clamp);
    return max(combined_density, distance_density);
}



float3 ninja_river_distance_color(float nearest_surface_cm, float radius_cm, float exponent, float multiplier, float high_clamp, float3 hue) {
    let d = max(nearest_surface_cm, 0.0);
    var q = 1.0;
    if (d > 0.0) { q = saturate(radius_cm / d); }
    return hue * min(pow(q, exponent) * multiplier, high_clamp);
}



float ninja_river_clear_tile_strength(float strength, float tile_density, float tile_mask_strength) {
    return strength * (tile_mask_strength * tile_density);
}
float2 ninja_river_clear_tile_uv_scale(float2 tiling, float tile_density, float threshold, float masked_tile) {
    return tiling - float2(round(saturate(tile_density * threshold)) * masked_tile);
}



float ninja_river_clear_water_depth(float scene_depth_without_water_cm, float pixel_depth_cm, float graph_wpo_correction_cm, float soften_depth_range, float soften_exponent) {
    return pow(saturate((scene_depth_without_water_cm - pixel_depth_cm - graph_wpo_correction_cm)
        / soften_depth_range), soften_exponent);
}
float ninja_river_clear_roughness(float raw_roughness, float water_depth_factor) {
    return max(pow(1.0 - water_depth_factor, 10.0), raw_roughness);
}


NinjaRiverFlowParams ninja_river_large_white_1_flow() {
    return NinjaRiverFlowParams(
        2.0, 
        1.2, 
        25.0, 
        float2(1.0, 1.0), 
        float2(-0.005, 0.005), 
        5.0, 
        0.7, 
        1.0, 
        2.0, 
        2000.0, 
        3.0, 
        -10.0, 
        -2.0, 
    );
}
NinjaRiverColorParams ninja_river_large_white_1_color() {
    return NinjaRiverColorParams(
        1.0, 
        10.0, 
        1.0, 
        0.75, 
        2.0, 
        10.0, 
        0.5, 
        0.1, 
        2.0, 
        3.0, 
        0.08, 
        1.0, 
        2.0, 
        10000.0, 
        0.1, 
        0.65, 
        40.0, 
    );
}
NinjaRiverRoughnessParams ninja_river_large_white_1_roughness() {
    return NinjaRiverRoughnessParams(
        1.0, 
        0.2, 
        0.03, 
        0.5, 
        0.1, 
        1.5, 
        200.0, 
    );
}
NinjaRiverFlowParams ninja_river_large_white_2_flow() {
    return NinjaRiverFlowParams(
        2.0, 
        1.2, 
        25.0, 
        float2(1.0, 1.0), 
        float2(-0.005, 0.005), 
        5.0, 
        0.7, 
        1.0, 
        2.0, 
        2000.0, 
        3.0, 
        2.0, 
        4.0, 
    );
}
NinjaRiverColorParams ninja_river_large_white_2_color() {
    return NinjaRiverColorParams(
        1.0, 
        3.0, 
        1.0, 
        0.5, 
        4.0, 
        10.0, 
        0.5, 
        0.25, 
        1.0, 
        2.0, 
        0.05, 
        1.0, 
        0.5, 
        10000.0, 
        0.1, 
        0.5, 
        50.0, 
    );
}
NinjaRiverRoughnessParams ninja_river_large_white_2_roughness() {
    return NinjaRiverRoughnessParams(
        5.0, 
        0.2, 
        0.01, 
        0.5, 
        0.1, 
        1.5, 
        200.0, 
    );
}
NinjaRiverFlowParams ninja_river_large_white_3_flow() {
    return NinjaRiverFlowParams(
        2.0, 
        1.2, 
        25.0, 
        float2(1.0, 1.0), 
        float2(-0.005, 0.005), 
        3.0, 
        0.7, 
        1.0, 
        1.6, 
        2000.0, 
        4.0, 
        2.0, 
        2.0, 
    );
}
NinjaRiverColorParams ninja_river_large_white_3_color() {
    return NinjaRiverColorParams(
        1.0, 
        4.0, 
        1.0, 
        0.3, 
        1.0, 
        10.0, 
        0.5, 
        0.5, 
        -0.5, 
        2.0, 
        0.08, 
        1.0, 
        2.0, 
        10000.0, 
        0.1, 
        0.5, 
        50.0, 
    );
}
NinjaRiverRoughnessParams ninja_river_large_white_3_roughness() {
    return NinjaRiverRoughnessParams(
        10.0, 
        0.2, 
        0.02, 
        0.5, 
        0.1, 
        1.5, 
        200.0, 
    );
}
NinjaRiverFlowParams ninja_river_large_white_4_flow() {
    return NinjaRiverFlowParams(
        1.5, 
        1.5, 
        25.0, 
        float2(1.0, 1.0), 
        float2(-0.005, 0.005), 
        4.0, 
        0.7, 
        10.0, 
        1.6, 
        500.0, 
        2.5, 
        -5.0, 
        -1.0, 
    );
}
NinjaRiverColorParams ninja_river_large_white_4_color() {
    return NinjaRiverColorParams(
        1.0, 
        2.0, 
        1.0, 
        0.5, 
        1.0, 
        10.0, 
        1.0, 
        0.0, 
        -0.5, 
        1.0, 
        0.1, 
        1.0, 
        2.0, 
        10000.0, 
        0.1, 
        1.0, 
        8.0, 
    );
}
NinjaRiverRoughnessParams ninja_river_large_white_4_roughness() {
    return NinjaRiverRoughnessParams(
        2.0, 
        0.2, 
        0.02, 
        0.5, 
        0.1, 
        1.5, 
        200.0, 
    );
}












struct NinjaCoastFrame {
    float clamp_cm;
    float sim_z_cm;
    float2 tile_rotation;
};struct NinjaCoastMaterial {
    float3 base_color;
    float3 emissive;
    float3 normal;
    float roughness;
    float opacity;
    float specular;
    float refraction;
    float2 sim_velocity;
    float tile_density;
};struct NinjaCoastVolume {
    float3 scattering;
    float3 absorption;
    float phase;
    float3 color_scale;
};float ninja_coast_pow(float x, float y) { return pow(max(x, 0.0), y); }
float3 ninja_coast_pow3(float3 x, float y) { return pow(max(x, float3(0.0)), float3(y)); }

float ninja_coast_signed_pow(float x, float y) { return sign(x) * pow(abs(x), y); }






float ninja_coast_nearest_surface_cm(float3 world_cm, float4 bed, NinjaCoastFrame f) {
    if (bed.w < 0.5) { return 1.0e4; }
    let nz = sqrt(max(1.0 - dot(bed.yz, bed.yz), 1.0e-4));
    return (world_cm.z - (f.clamp_cm + bed.x)) * nz;
}



float2 ninja_coast_tile_frame(float2 world_xy_cm, NinjaCoastFrame f) {
    let c = f.tile_rotation;
    return float2(c.x * world_xy_cm.x + c.y * world_xy_cm.y, -c.y * world_xy_cm.x + c.x * world_xy_cm.y);
}
float2 ninja_coast_tile1_uv(float2 world_xy_cm, float time, NinjaCoastFrame f) {
    return ninja_coast_tile_frame(world_xy_cm, f) * 0.0001 + float2(-0.03, 0.03) * time; 
}
float2 ninja_coast_tile2_uv(float2 world_xy_cm, float time, NinjaCoastFrame f) {
    return ninja_coast_tile_frame(world_xy_cm, f) * 0.0001 * 1.4 + float2(0.01, 0.04) * time; 
}

float ninja_coast_tile_camera_fade(float camera_cm) {
    return saturate((camera_cm - 2000.0) / 2000.0 * 2.0);
}



float ninja_coast_tile_density(float t1_r, float t2_r, float camera_cm) {
    let combined = ninja_coast_pow(t1_r + 0.5 * ninja_coast_pow(t2_r, 0.2), 8.0) * 0.5;
    return combined * ninja_coast_tile_camera_fade(camera_cm);
}









float3 ninja_coast_wpo_cm(Texture2D<float4> vd, Texture2D<float4> pd, Texture2D<float4> painter, Texture2D<float4> terrain, Texture2D<float4> tile1, Texture2D<float4> tile2, SamplerState clamp_sampler, SamplerState wrap_sampler, float2 uv, float3 mesh_cm, float3 eye_cm, float time, NinjaCoastFrame f, bool tile_map) {
    let n = float3(0.0, 0.0, 1.0); 
    let v = wp_sample_level(vd, clamp_sampler, uv, 0.0);
    let pressure = wp_sample_level(pd, clamp_sampler, uv, 0.0).r; 
    
    let height_field = wp_sample_level(painter, clamp_sampler, uv, 0.0).a * 100.0;
    let bed = wp_sample_level(terrain, clamp_sampler, uv, 0.0);
    
    let kill_min = 10000.0 - f.sim_z_cm; 
    let below = 1.0 - smoothstep(kill_min, kill_min + 20.0, height_field);
    
    
    let above = select(10000.0 < mesh_cm.z, 1.0, 0.0);
    let dynamic_max = max(below, above) * (max(ninja_coast_nearest_surface_cm(mesh_cm, bed, f), 0.0) * 0.5);
    
    let distort = clamp(n * (ninja_coast_signed_pow(1.0 - pressure, 1.0) * 10.0) + n * 10.0,
        float3(-200.0), float3(dynamic_max - 14.0)); 
    let mesh = n * (-20.0 * ninja_coast_pow(1.0 - v.b, 1.0)) - distort; 
    
    let wp_naval_camera_camera = distance(mesh_cm, eye_cm);
    var tile = float3(0.0);
    if (tile_map) {
        let t1 = wp_sample_level(tile1, wrap_sampler, ninja_coast_tile1_uv(mesh_cm.xy, time, f), 0.0).r;
        let t2 = wp_sample_level(tile2, wrap_sampler, ninja_coast_tile2_uv(mesh_cm.xy, time, f), 0.0).r;
        tile = clamp(n * (20.0 * ninja_coast_signed_pow(ninja_coast_tile_density(t1, t2, wp_naval_camera_camera), 0.4)),
            float3(-100.0), float3(100.0)); 
    }
    
    let motion = float3(v.rg * -2.0, length(v.rg) * -2.0);
    let distorted = (mesh + tile) * n - motion;
    
    return distorted + n * (height_field - (mesh_cm.z - f.sim_z_cm));
}


float3 ninja_coast_flatten_normal(float3 n, float flatness) {
    return lerp(n, float3(0.0, 0.0, 1.0), flatness);
}
float3 ninja_coast_blend_normals(float3 base, float3 additional) {
    let b = float3(base.xy, base.z + 1.0);
    let a = float3(-additional.xy, additional.z);
    return normalize(b * dot(b, a) - b.z * a);
}

NinjaRiverFlowParams ninja_coast_flow_params() {
    return NinjaRiverFlowParams(
        0.35, 
        0.8,  
        30.0, 
        float2(1.0, 1.0),
        float2(0.0, 0.01), 
        5.0,  
        0.0,  
        1.0,  
        1.2,  
        80.0, 
        1.0,  
        -0.5, 
        -0.25 
    );
}


NinjaRiverFlowResolved ninja_coast_flow_resolved() {
    return NinjaRiverFlowResolved(1.0, false, 1.0, 1.0, 0.5, 1.0, 0.5, 0.0, float3(0.002), false);
}
NinjaRiverColorParams ninja_coast_color_params() {
    return NinjaRiverColorParams(1.0, 2.0, 5.0, 1.0, 5.0, 100.0, 0.5, 1.0,
        0.2, 1.0, 0.02, 1.7, 10.0, 2000.0, 0.5, 2.0, 8.0);
}








static const uint NINJA_COAST_LITE_FLOW = 128u;
static const uint NINJA_COAST_LITE_TILE_NORMALS = 256u;

static const uint NINJA_COAST_PROBE_TILE_DENSITY = 512u;
static const uint NINJA_COAST_PROBE_ROUGHNESS_MAP = 1024u;

static const uint NINJA_COAST_LITE_NO_TILE_MAP = 2048u;

NinjaCoastMaterial ninja_coast_shade(Texture2D<float4> vd, Texture2D<float4> pd, Texture2D<float4> terrain, Texture2D<float4> flow_map, Texture2D<float4> roughness_map, Texture2D<float4> tile1, Texture2D<float4> tile2, SamplerState clamp_sampler, SamplerState wrap_sampler, float2 uv, float3 world_cm, float3 eye_cm, float pixel_depth_cm, float time, float two_sided_sign, NinjaCoastFrame f, float share, uint lite, float tile_gain, float open_crest) {
    
    
    
    
    var vd_s = float4(0.0);
    var pd_s = float4(0.0);
    var nearest = 1.0e4;
    var sim_raw = float3(0.0, 0.0, 1.0);
    if (share > 0.0) {
        vd_s = wp_sample_level(vd, clamp_sampler, uv, 0.0);
        pd_s = wp_sample_level(pd, clamp_sampler, uv, 0.0);
        let bed = wp_sample_level(terrain, clamp_sampler, uv, 0.0);
        nearest = lerp(1.0e4, ninja_coast_nearest_surface_cm(world_cm, bed, f), share);
        
        
        sim_raw = ninja_river_height_normal_level(pd, clamp_sampler, uv, 0.001, -10.0, float4(0.0, 1.0, 0.0, 0.0));
    }
    let sim = ninja_river_sim_channels(vd_s * share, pd_s * share, 0.0);
    let wp_naval_camera_camera = distance(world_cm, eye_cm);
    let uv1 = ninja_coast_tile1_uv(world_cm.xy, time, f);
    let uv2 = ninja_coast_tile2_uv(world_cm.xy, time, f);
    var t1_r = 0.3;
    var t2_r = 0.3;
    if ((lite & (NINJA_COAST_PROBE_TILE_DENSITY | NINJA_COAST_LITE_NO_TILE_MAP)) == 0u) {
        t1_r = wp_sample(tile1, wrap_sampler, uv1).r;
        t2_r = wp_sample(tile2, wrap_sampler, uv2).r;
    }
    
    var tile_density = ninja_coast_tile_density(t1_r, t2_r, wp_naval_camera_camera) * tile_gain;
    if ((lite & NINJA_COAST_LITE_NO_TILE_MAP) != 0u) { tile_density = 0.0; }
    
    let density = min(sim.density + tile_density, 1.0);
    
    
    let df_ratio = select(nearest <= 0.0, select(nearest == 0.0, 1.0, 0.0), saturate(8.0 / nearest));
    let distance_field = min(ninja_coast_pow(df_ratio, 2.0) * 5.0, 8.0);
    let flow_density = max(density, distance_field); 

    let p = ninja_coast_flow_params();
    let r = ninja_coast_flow_resolved();
    let phases = ninja_river_flow_phases(ninja_river_flow_base_uv(world_cm.xy, time, p, r), time,
        sim.velocity, flow_density, p, r);
    var raw = wp_sample_level(flow_map, wrap_sampler, float2(0.5), 32.0).rgb;
    if ((lite & NINJA_COAST_LITE_FLOW) == 0u) { raw = ninja_river_flow_raw(flow_map, wrap_sampler, phases); }
    
    let divergence_mask = saturate((1.0 - ninja_coast_pow(saturate(-sim.divergence), 0.1)) * 4.0);
    let pressure_mask = ninja_coast_pow(saturate(sim.pressure * 0.25), 4.0);
    let camera_mask = ninja_coast_pow(1.0 - saturate((wp_naval_camera_camera - 10000.0) / 10000.0), 0.5);
    let flow = ninja_river_flow_density(raw, flow_density, density, p, r,
        divergence_mask * pressure_mask * camera_mask);

    
    let sim_normal = float3(sim_raw.xy * share, sim_raw.z);
    
    
    
    
    
    let tile_fade = lerp(1.0, ninja_coast_tile_camera_fade(wp_naval_camera_camera), share);
    var tile_normal = float3(0.0, 0.0, 1.5) * tile_fade;
    if ((lite & NINJA_COAST_LITE_TILE_NORMALS) == 0u) {
        let n1 = ninja_river_height_normal(tile1, wrap_sampler, uv1, 0.002, 14.0, float4(1.0, 0.0, 0.0, 0.0));
        let n2 = ninja_river_height_normal(tile2, wrap_sampler, uv2, 0.002, 14.0, float4(1.0, 0.0, 0.0, 0.0));
        tile_normal = (n1 + n2 * 0.5) * tile_fade;
    }
    let terms = ninja_river_normal_terms(sim_normal, tile_normal, flow, sim.velocity, p, 2.0);
    
    let normal = ninja_coast_blend_normals(ninja_coast_flatten_normal(terms.combined, terms.flatten_amount),
        terms.additional) * two_sided_sign;

    
    let c = ninja_coast_color_params();
    var rough_tex = float4(0.3);
    if ((lite & NINJA_COAST_PROBE_ROUGHNESS_MAP) == 0u) {
        rough_tex = wp_sample(roughness_map, wrap_sampler, world_cm.xy * 0.0001 * 0.4); 
    }
    
    let boost = max(1.0 - saturate((wp_naval_camera_camera - 10000.0) / 5000.0), 0.1)
        * ninja_coast_pow(saturate((wp_naval_camera_camera - 2000.0) / 2000.0), 2.0)
        * (20.0 * (tile_density * raw.b)) * saturate(ninja_coast_pow3(rough_tex.rgb, 1.2) * 2.0);
    
    
    
    
    
    
    var open_boost = float3(0.0);
    var open_body = 0.0;
    if (open_crest > 0.0) {
        open_body = saturate(open_crest * 0.25);
        let lace = saturate(raw.b * 2.0) * saturate(ninja_coast_pow3(rough_tex.rgb, 1.2) * 6.0);
        open_boost = 20.0 * open_crest * lace + float3(open_body);
    }
    
    let edge = ninja_river_edge_mask(uv, 1.0, 1.0, 1.0, 1.0);
    let wet_foam = ninja_river_wetmap_foam(sim.wetmap, raw.b, edge, nearest, c.foam_color,
        c.foam_detail_pow, c.foam_detail_mult);
    
    let near = 1.0 - saturate((wp_naval_camera_camera - c.color_velocity_fade_distance_cm) / c.color_velocity_fade_distance_cm);
    let proximity = min(5.0 * saturate(1.0 / max(nearest, 1.0e-6)), 1.0); 
    let velocity_tint = near * proximity * min(ninja_coast_pow(abs(sim.velocity.x * sim.velocity.y),
        c.color_velocity_pow) * c.color_velocity_mult, c.color_velocity_clamp);
    
    let amplified = ninja_river_velocity_flow_color(sim, flow.masked.b, c);
    let body = float3(0.6) * (amplified * (ninja_coast_pow(density, c.color_pow) * c.color_mult));
    let raw_color = float3(boost) + float3(wet_foam) + float3(velocity_tint) + body + open_boost; 

    
    
    
    let detail = min(ninja_coast_pow(max(normal.x, rough_tex.r), 1.0), 0.16)
        * saturate(pixel_depth_cm * (0.01 / 70.0));
    let surface_roughness = min(flow.masked.b * 0.4, 0.3) + max(tile_density * 0.02 + detail + 0.03, -999.0);
    let roughness = min(max(sim.density * 0.05, surface_roughness), two_sided_sign);

    
    
    var opacity = (1.0 - proximity) * ((min(ninja_coast_pow(density, 0.7), 1.0) - 0.5) * 0.5);
    
    
    opacity = max(opacity, max(saturate(max(open_boost.r, max(open_boost.g, open_boost.b)) * 0.5 - 0.3) * 0.8 / 0.7,
        open_body * 0.25));
    
    return NinjaCoastMaterial(saturate(raw_color), raw_color * 0.025, normal,
        saturate(roughness), saturate(opacity), 0.5, ninja_coast_refraction_ior(normal, density, wp_naval_camera_camera),
        sim.velocity, tile_density);
}







float ninja_coast_refraction_ior(float3 normal, float density, float camera_cm) {
    let fade = 1.0 - saturate((camera_cm - 2000.0) / 2000.0);
    let source = ninja_coast_pow(normal.x * normal.y, 0.25) * fade + fade * density; 
    return source * (0.01 * fade) + max(1.0, 1.0 - fade);
}



struct NinjaCoastCaustics {
    float2 flow_uv;
    float divergence;
    float shallow;
    float tile_mask;
    float fade;
};NinjaCoastCaustics ninja_coast_caustics_inputs(Texture2D<float4> pd, SamplerState clamp_sampler, float2 uv, float3 world_cm, float3 eye_cm, float pixel_depth_cm, float scene_depth_cm, float extent_cm, NinjaCoastMaterial m, float share) {
    let behind = pixel_depth_cm - scene_depth_cm;                   
    let camera_vector = normalize(eye_cm - world_cm);               
    let projected = camera_vector * behind + world_cm;              
    
    let pd_uv = uv + (projected.xy - world_cm.xy) / extent_cm + float2(0.1 * (m.refraction - 1.0));
    var divergence = 0.0;
    if (share > 0.0) { divergence = wp_sample_level(pd, clamp_sampler, pd_uv, 0.0).g * share; }
    
    let tile_refraction = 0.002 * m.tile_density * 0.1;
    
    let flow_uv = projected.xy * 0.003 + float2(ninja_coast_pow(tile_refraction, 0.8) + 0.1 * divergence);
    
    let shallow = saturate((1.0 - pow(0.1, 0.01)) * abs(behind));
    let fade = 1.0 - saturate((distance(world_cm, eye_cm) - 3000.0) / 2000.0);
    return NinjaCoastCaustics(flow_uv, divergence, shallow, 1.0 - saturate(tile_refraction * 10.0), fade);
}











float3 ninja_coast_color_scale(Texture3D<float4> caustics, SamplerState wrap_sampler, NinjaCoastCaustics c, NinjaCoastMaterial m, float share, float time, float2 ddx, float2 ddy) {
    let base = float3(1.1);
    if (c.fade <= 0.0) { return base; }
    let strength = -0.5 * clamp(m.sim_velocity * share, float2(-3.0), float2(3.0)); 
    let phase0 = frac(time);
    let phase1 = frac(time + 0.5);
    let offset = float3(-0.05, 0.0, 1.2) * time;
    let uv0 = (c.flow_uv + strength * (phase0 - 0.5) + float2(1.0)) * 0.5;
    let uv1 = (c.flow_uv + strength * (phase1 - 0.5) + float2(1.0)) * 0.5;
    let gx = float3(ddx * 0.5, 0.0);
    let gy = float3(ddy * 0.5, 0.0);
    let a = wp_sample_grad(caustics, wrap_sampler, float3(uv0, 0.0) + offset, gx, gy).rgb;
    let b = wp_sample_grad(caustics, wrap_sampler, float3(uv1, 0.0) + offset, gx, gy).rgb;
    let flow = lerp(a, b, abs((phase0 - 0.5) * 2.0));
    let tile = flow * 2.0 * c.tile_mask + float3(4.0 * c.divergence);
    return base + max(tile * c.shallow, float3(-0.1)) * c.fade;
}




NinjaCoastVolume ninja_coast_volume() {
    return NinjaCoastVolume(float3(0.0005), 0.0048 * float3(1.0, 0.168087, 0.234213),
        0.0, float3(1.1));
}









struct NinjaWhitewaterParticle {
    float3 position;
    float age;
    float3 velocity;
    float lifetime;
    float4 color;
    float4 initial_color;
    float2 sprite_size;
    float initial_size;
    uint unique_id;
};float ninja_ww_sphere_mask(float2 uv) {
    let normalized = length(uv - float2(0.5)) / 0.5;
    return saturate((1.0 - normalized) / (1.0 - -3.0));
}








struct NinjaWhitewaterShade {
    float3 emissive;
    float opacity;
};NinjaWhitewaterShade ninja_ww_shade(float4 color, float2 uv, float camera_distance_cm, float3 atmospheric_light, bool front) {
    let near = saturate((camera_distance_cm - 200.0) / 500.0);
    let far = 1.0 - saturate((camera_distance_cm - 3500.0) / 5000.0);
    let opacity = color.a * ninja_ww_sphere_mask(uv) * min(near, far);
    let light = clamp(atmospheric_light, float3(0.0), float3(1.0));
    let lit = select(front, color.rgb, color.rgb * 0.15);
    return NinjaWhitewaterShade(light * lit, opacity);
}




struct RiverSlwParameters {
    float4 scattering;
    float4 absorption;
    float4 albedo;
    float4 shading;
    float4 fresnel;
    float4 refraction;
    float4 critical;
    float4 depth_bias;
};struct RiverSlwCoefficients {
    float3 scattering;
    float3 absorption;
    float phase_g;
    float3 color_scale;
};RiverSlwCoefficients river_slw_coefficients(RiverSlwParameters p, float3 river_scattering, float2 water_info_velocity, float two_sided_sign) {
    let blend=saturate(length(water_info_velocity)/p.fresnel.z);
    let front=saturate(two_sided_sign);
    let base=0.0+p.scattering.rgb*p.scattering.a;
    let river=0.0+blend*(river_scattering-0.0);
    let scattering=1.0*((base+river)/1000.0*front);
    let absorption=1.0*((1.0/p.absorption.rgb)/p.absorption.a*front);
    return RiverSlwCoefficients(scattering,absorption,p.fresnel.y,float3(1.0));
}
float river_slw_fresnel(float n_dot_v, float exponent) {
    let base=max(abs(1.0-max(n_dot_v,0.0)),1.0e-4);
    return pow(max(base,0.0),exponent)*(1.0-0.0)+0.0;
}
struct RiverSlwSurface {
    float3 base_color;
    float metallic;
    float specular;
    float roughness;
    float opacity;
    float2 refraction;
};RiverSlwSurface river_slw_surface(RiverSlwParameters p, float n_dot_v, float two_sided_sign, float pixel_depth) {
    let f=river_slw_fresnel(n_dot_v,p.fresnel.x);
    let specular=lerp(p.shading.x, p.shading.y, f);
    let roughness=lerp(p.shading.z, p.shading.w, f);
    let front=saturate(two_sided_sign);
    let critical=p.critical.x-n_dot_v;
    let tir=lerp(saturate(critical/p.critical.y), 0.0, front);
    let refraction=lerp(p.refraction.x, p.refraction.y, saturate(pixel_depth/p.refraction.z));
    let bottom=lerp(1.0, refraction, p.refraction.w);
    let lip=lerp(bottom, p.critical.w, 1.0-saturate(critical/p.critical.z));
    return RiverSlwSurface(p.albedo.rgb/p.albedo.w,0.0,lerp(specular, 1.0, tir),roughness,lerp(0.0, 1.0, tir),
        float2(lerp(lip, refraction, front),p.depth_bias.x));
}
float river_slw_ior(float specular) {
    let f0=0.08*specular;
    return 2.0/(1.0-sqrt(min(f0,0.99)))-1.0;
}

float4 river_slw_refract(float3 v, float3 n, float eta) {
    let cos_i=dot(v,n);
    let cos_t2=1.0-eta*eta*(1.0-cos_i*cos_i);
    if (cos_t2<0.0) {return float4(reflect(-v,n),0.0);}
    let cos_t=-select(cos_i>=0.0, 1.0, -1.0)*sqrt(cos_t2);
    return float4((eta*cos_i+cos_t)*n-eta*v,1.0);
}
float river_slw_isotropic_phase() {return 1.0/(4.0*3.1415926535897932);}
float river_slw_schlick_phase(float g, float cos_theta) {
    let k=1.55*g-0.55*g*g*g;
    let factor=1.0+k*cos_theta;
    return (1.0-k*k)/(4.0*3.1415926535897932*factor*factor);
}
float3 river_slw_env_brdf(float3 specular_color, float2 gf) {
    return specular_color*gf.x+saturate(50.0*specular_color.g)*gf.y;
}
struct RiverSlwBilateral {
    float scene_depth;
    float4 weights;
    float4 refraction_mask;
};RiverSlwBilateral river_slw_bilateral(float2 uv_in, float2 size, float4 depth4, float4 mask4, float water_depth, float slope) {
    let uv=uv_in+(0.5/256.0)*(1.0/size);
    let fr=frac(uv*size-0.5);
    let bilinear=float4((1.0-fr.x)*fr.y,fr.x*fr.y,fr.x*(1.0-fr.y),(1.0-fr.x)*(1.0-fr.y));
    let is_water=mask4>=float4(128.0/255.0);
    let bilateral=select((depth4+slope)>=float4(water_depth), float4(1.0), float4(0.0));
    var weights=bilinear*(bilateral*select(is_water, float4(1.0), float4(0.0)));
    let sum=weights.x+weights.y+weights.z+weights.w;
    weights*=select(sum>1e-5, 1.0/sum, 0.0);
    let mask=select(is_water, (mask4-128.0/255.0)/(127.0/255.0), float4(0.0));
    return RiverSlwBilateral(dot(depth4,weights),weights,mask);
}
float2 river_slw_uv_distortion(float3 view_normal, float3 view_vertex_normal, float2 refraction, float2 view_to_buffer, float4 distortion, float behind_depth, float surface_depth) {
    let uv=(view_vertex_normal.xy-view_normal.xy)*(refraction.x-1.0)*view_to_buffer;
    return river_slw_scale_distortion(uv,refraction.y,distortion,behind_depth-surface_depth);
}



float2 river_slw_ior_uv_distortion(float3 view_normal, float ior, float4 distortion, float behind_depth, float surface_depth) {
    return river_slw_scale_distortion(view_normal.xy*(ior-1.0),0.0,distortion,behind_depth-surface_depth);
}

float2 river_slw_scale_distortion(float2 uv_in, float depth_bias, float4 distortion, float depth_gap) {
    var uv=uv_in;
    uv*=distortion.zw*float2(0.00023,-0.00023)*float2(distortion.x,distortion.y*distortion.x);
    let bias=-depth_bias;
    let range=clamp(abs(bias*0.5),0.0,50.0);
    let inv_width=1.0/max(1.0,range);
    uv*=saturate(depth_gap*inv_width+bias);
    uv*=4.0;
    return uv*saturate(depth_gap*1.0/30.0);
}
struct RiverSlwVolume {
    float3 luminance;
    float3 water_to_scene;
    float3 water_to_scene_to_light;
    float3 in_scattering;
};RiverSlwVolume river_slw_volume(RiverSlwCoefficients c, float water_surface_depth, float behind_depth, float3 behind_luminance, float one_over_pre_exposure, float surface_z, float behind_z, float3 camera_vector, float3 normal, float ior, float3 light_direction, float3 sun, float3 ambient, float3 env_brdf, float shadow, float3 light_function, float visibility) {
    var wp_out=RiverSlwVolume(float3(0.0),float3(1.0),float3(1.0),float3(0.0));
    if (!(visibility>0.0)) {return wp_out;}
    let depth=max(0.0,behind_depth-water_surface_depth);
    let scattering=max(float3(0.0),c.scattering);
    let absorption=max(float3(0.0),c.absorption);
    let phase_g=clamp(c.phase_g,-1.0,1.0);
    let scale_behind=lerp(float3(1.0), max(float3(0.0),c.color_scale), saturate(depth*0.02));
    let extinction=scattering+absorption;
    let extinction_safe=max(extinction,float3(1e-5));
    var phase=0.0;
    let ray=river_slw_refract(camera_vector,normal,1.0/ior);
    if (ray.w>0.0) {phase=river_slw_schlick_phase(phase_g,dot(-light_direction,ray.xyz));}
    let to_top=max(0.0,surface_z-behind_z);
    let mean_to_light=exp(-to_top*extinction);
    let behind=behind_luminance*(mean_to_light*one_over_pre_exposure);
    let sun_scatter=phase*sun;
    let amb_scatter=river_slw_isotropic_phase()*ambient;
    let transmittance=exp(-(extinction*depth));
    let incoming=amb_scatter+sun_scatter*light_function*shadow*1.0;
    let amount=saturate(scattering*(1.0-transmittance)/extinction_safe);
    let scattered=incoming*amount*(1.0-env_brdf);
    wp_out.luminance=visibility*(scattered+transmittance*(behind*scale_behind));
    wp_out.in_scattering=visibility*scattered;
    wp_out.water_to_scene=transmittance;
    wp_out.water_to_scene_to_light=transmittance*mean_to_light;
    return wp_out;
}




struct RiverSlwDirect {
    float3 diffuse;
    float3 specular;
};RiverSlwDirect river_slw_direct(float3 n, float3 v, float3 l, float3 diffuse_color, float3 specular_color, float roughness) {
    var wp_out=RiverSlwDirect(float3(0.0),float3(0.0));
    let n_dot_l=saturate(dot(n,l));
    if (!(n_dot_l>0.0)) {return wp_out;}
    let h=normalize(v+l);
    let n_dot_h=dot(n,h);let v_dot_h=dot(v,h);
    let n_dot_v=saturate(abs(dot(n,v))+1e-5);
    wp_out.diffuse=diffuse_color*(1.0/3.1415926535897932)*(1.0*n_dot_l);
    let a2=roughness*roughness*roughness*roughness;
    let d0=(n_dot_h*a2-n_dot_h)*n_dot_h+1.0;
    let d=a2/(3.1415926535897932*d0*d0);
    let a=sqrt(a2);
    let vis=0.5/(n_dot_l*(n_dot_v*(1.0-a)+a)+n_dot_v*(n_dot_l*(1.0-a)+a));
    let fc=pow(1.0-v_dot_h,5.0);
    let f=saturate(50.0*specular_color.g)*fc+(1.0-fc)*specular_color;
    wp_out.specular=(1.0*n_dot_l)*((d*vis)*f);
    return wp_out;
}





struct JkaHybridSwell {
    float4 direction_wave;
    float4 motion_mix;
    float4 breaker;
};[[vk::binding(17, 1)]] ConstantBuffer<JkaHybridSwell> jka_hybrid : register(b17, space1);




struct JkaInteractionDomain {
    float4 region;
    float4 bounds;
    float4 controls;
    float4 identity;
};struct JkaInteractionDomains {
    JkaInteractionDomain domains[4];
};[[vk::binding(23, 1)]] Texture2DArray<float4> jka_interaction_field : register(t23, space1);
[[vk::binding(24, 1)]] ConstantBuffer<JkaInteractionDomains> jka_interactions : register(b24, space1);

float3 jka_player_interaction(float2 grid) {
    if (jka_interactions.domains[0].controls.w < 0.5) { return float3(0.0); }
    let pos = grid * jka_boundary.scale.x;
    for (var i = 0u; i < 4u; i++) {
        let domain = jka_interactions.domains[i];
        if (domain.controls.x < 0.5
            || abs(domain.region.w - jka_boundary.sky_plane.x) > 0.5
            || any(abs(domain.bounds - jka_boundary.bounds) > float4(0.1))) { continue; }
        let uv = (pos - domain.region.xy) * domain.region.z;
        if (any(uv < float2(0.0)) || any(uv > float2(1.0))) { return float3(0.0); }
        return wp_sample_level(jka_interaction_field, wp_naval_ocean_wake_wake_sampler, uv, int(i), 0.0).xyz
            * domain.controls.z;
    }
    return float3(0.0);
}

float3 jka_hybrid_raw_displacement(float2 grid, float spacing) {
    var base = float3(0.0);
    if (jka_hybrid.motion_mix.z > 0.0) {
        base = wp_naval_ocean_waves_displacement(grid, spacing) * jka_hybrid.motion_mix.z;
    }
    let a = jka_hybrid.direction_wave.w * wp_naval_ocean_waves_shore_at(grid).scales.w;
    if (a <= 0.0) { return base; }
    let phase = dot(grid, jka_hybrid.direction_wave.xy) * jka_hybrid.direction_wave.z
        - jka_hybrid.motion_mix.x * jka_hybrid.motion_mix.w;
    let horizontal = a * jka_hybrid.motion_mix.y * cos(phase);
    return base + float3(jka_hybrid.direction_wave.x * horizontal,
        a * sin(phase), jka_hybrid.direction_wave.y * horizontal);
}

float jka_hybrid_crest_scale() {
    return jka_crest_scale(jka_hybrid.direction_wave, jka_hybrid.motion_mix, jka_hybrid.breaker.x);
}

float3 jka_hybrid_displacement(float2 grid, float spacing) {
    let raw = jka_hybrid_raw_displacement(grid, spacing);
    let scale = jka_hybrid_crest_scale();
    let player = jka_player_interaction(grid);
    return raw * float3(scale, 1.0, scale)
        + float3(0.0, player.x / jka_boundary.scale.x, 0.0);
}



float3 jka_hybrid_parent_displacement(float2 grid, float spacing) {
    if (jka_hybrid.breaker.x > 0.5) { return jka_hybrid_displacement(grid, spacing); }
    let player = jka_player_interaction(grid);
    return wp_naval_ocean_waves_displacement(grid, spacing)
        + float3(0.0, player.x / jka_boundary.scale.x, 0.0);
}

float3 jka_hybrid_strain(float2 grid) {
    let a = jka_hybrid.direction_wave.w * wp_naval_ocean_waves_shore_at(grid).scales.w;
    let direction = jka_hybrid.direction_wave.xy;
    let phase = dot(grid, direction) * jka_hybrid.direction_wave.z
        - jka_hybrid.motion_mix.x * jka_hybrid.motion_mix.w;
    let rate = -a * jka_hybrid.motion_mix.y * jka_hybrid.direction_wave.z * sin(phase);
    return float3(direction.x * direction.x, direction.y * direction.y, direction.x * direction.y) * rate;
}

float2 jka_hybrid_slope(float2 grid) {
    let a = jka_hybrid.direction_wave.w * wp_naval_ocean_waves_shore_at(grid).scales.w;
    if (a <= 0.0) { return float2(0.0); }
    let phase = dot(grid, jka_hybrid.direction_wave.xy) * jka_hybrid.direction_wave.z
        - jka_hybrid.motion_mix.x * jka_hybrid.motion_mix.w;
    return jka_hybrid.direction_wave.xy * (a * jka_hybrid.direction_wave.z * cos(phase));
}




float jka_refraction_depth(float2 uv) {
    let size=int2(wp_dims(scene_depth));
    return wp_load(scene_depth, clamp(int2(uv*float2(size)),int2(0),size-1), 0);
}
float3 jka_refraction_uv(float3 wp_point) {
    let clip=wp_naval_camera_world_to_clip(wp_point);
    let ndc=clip.xy/max(clip.w,1e-6);
    return float3(ndc.x*0.5+0.5,0.5-ndc.y*0.5,clip.w);
}


float jka_refraction_crossing(float3 origin, float3 direction, float previous, float along) {
    var low=previous;var high=along;
    for(var step=0u;step<5u;step+=1u) {
        let middle=(low+high)*0.5;
        let probe=origin+direction*middle;
        let screen=jka_refraction_uv(probe);
        let d=jka_refraction_depth(screen.xy);
        let receiver=wp_naval_camera_camera.near*wp_naval_camera_camera.far/(d*(wp_naval_camera_camera.far-wp_naval_camera_camera.near)+wp_naval_camera_camera.near);
        let probe_depth=-(wp_naval_camera_camera.view*float4(wp_naval_camera_curved(probe),1.0)).z;
        if (d>0.0 && probe_depth>=receiver) {high=middle;} else {low=middle;}
    }
    return high;
}
float4 jka_refracted_scene(float3 origin, float3 incident, float3 normal, float eta, float reach, bool below) {
    if (surface.reflections.w < 0.5 || surface.reflections.z <= 0.0) {
        return float4(0.0,0.0,0.0,-1.0);
    }
    if (dot(incident,normal)>=-1e-4 || -(wp_naval_camera_camera.view*float4(wp_naval_camera_curved(origin),1.0)).z>=wp_naval_camera_camera.far*0.999) {
        return float4(0.0,0.0,0.0,-1.0);
    }
    if (surface.reflections.w < 1.5) {
        
        
        let size = float2(wp_dims(scene_depth));
        let uv = jka_refraction_uv(origin).xy;
        let edge = smoothstep(0.0, 0.06, min(min(uv.x, uv.y), min(1.0-uv.x, 1.0-uv.y)));
        let vertical = float3(0.0, select(below, 1.0, -1.0), 0.0);
        let tilt = (mul(float4(normal-vertical, 0.0), wp_naval_camera_camera.view_projection)).xy * float2(1.0,-1.0);
        let column = select(below, reach*0.5, reach);
        let offset = clamp(tilt, float2(-1.0), float2(1.0)) * surface.reflections.z * edge * min(column/1.6, 1.0);
        var bent_uv = clamp(uv+offset, 0.5/size, 1.0-0.5/size);
        let depth = jka_refraction_depth(bent_uv);
        let receiver = wp_naval_camera_camera.near*wp_naval_camera_camera.far/(depth*(wp_naval_camera_camera.far-wp_naval_camera_camera.near)+wp_naval_camera_camera.near);
        let surface_depth = -(wp_naval_camera_camera.view*float4(wp_naval_camera_curved(origin),1.0)).z;
        if (depth > 0.0 && receiver <= surface_depth+0.025) { bent_uv = uv; }
        return float4(wp_sample_level(scene_color, wp_naval_ocean_wake_wake_sampler, bent_uv, 0.0).rgb,column);
    }
    let bend=refract(incident,normal,eta);
    if (dot(bend,bend)<1e-6) {return float4(0.0,0.0,0.0,-1.0);}
    let direction=normalize(lerp(incident, bend, clamp(surface.reflections.z/0.1,0.0,1.0)));
    let limit=min(max(reach,2.0),min(wp_naval_camera_camera.far,100.0));
    var previous=0.02;
    for(var i=1u;i<=24u;i+=1u) {
        let fraction=float(i)/24.0;
        let along=max(fraction*fraction*limit,0.03);
        let wp_point=origin+direction*along;
        let projected=jka_refraction_uv(wp_point);
        if (projected.z<=0.0 || projected.z>=wp_naval_camera_camera.far || any(projected.xy<float2(0.002)) || any(projected.xy>float2(0.998))) {break;}
        let depth=jka_refraction_depth(projected.xy);
        let scene=wp_naval_camera_camera.near*wp_naval_camera_camera.far/(depth*(wp_naval_camera_camera.far-wp_naval_camera_camera.near)+wp_naval_camera_camera.near);
        let ray=-(wp_naval_camera_camera.view*float4(wp_naval_camera_curved(wp_point),1.0)).z;
        if (depth>0.0 && ray>=scene) {
            let high=jka_refraction_crossing(origin,direction,previous,along);
            let hit=origin+direction*high;
            let screen=jka_refraction_uv(hit);
            let d=jka_refraction_depth(screen.xy);
            let receiver=wp_naval_camera_camera.near*wp_naval_camera_camera.far/(d*(wp_naval_camera_camera.far-wp_naval_camera_camera.near)+wp_naval_camera_camera.near);
            let actual=-(wp_naval_camera_camera.view*float4(wp_naval_camera_curved(hit),1.0)).z;
            
            if (abs(actual-receiver)>max(0.15,receiver*0.005)) {return float4(0.0,0.0,0.0,-1.0);}
            let ndc=float4(screen.x*2.0-1.0,1.0-screen.y*2.0,d,1.0);
            let unprojected=mul(ndc, wp_naval_camera_camera.inverse_view_projection);
            var world=unprojected.xyz/unprojected.w;
            let across=world.xz-wp_naval_camera_camera.position.xz;
            world.y+=wp_naval_camera_camera.curvature*dot(across,across);
            if (below && (!jka_water_contains(world.xz) || world.y>origin.y+0.1)) {return float4(0.0,0.0,0.0,-1.0);}
            if (!below && world.y<origin.y-0.1) {return float4(0.0,0.0,0.0,-1.0);}
            
            let edge=min(min(screen.x,screen.y),min(1.0-screen.x,1.0-screen.y));
            if (edge<0.02) {return float4(0.0,0.0,0.0,-1.0);}
            return float4(wp_sample_level(scene_color, wp_naval_ocean_wake_wake_sampler, screen.xy, 0.0).rgb,distance(origin,world));
        }
        previous=along;
    }
    return float4(0.0,0.0,0.0,-1.0);
}







float4 jka_underwater_reflection(float3 origin, float3 view, float3 up) {
    if (surface.shadows.y < 0.5) {return float4(0.0);}
    let facing=clamp(abs(dot(view,up)),0.00002,1.0);
    var fresnel=0.02+0.98*pow(1.0-facing,5.0);
    if (1.333*1.333*(1.0-facing*facing)>1.0) {fresnel=1.0;}
    let direction=reflect(-view,up);
    
    if (direction.y>-1e-3 || -(wp_naval_camera_camera.view*float4(wp_naval_camera_curved(origin),1.0)).z>=wp_naval_camera_camera.far*0.999) {return float4(0.0);}
    let limit=min(wp_naval_camera_camera.far,100.0);
    var previous=0.02;
    for(var i=1u;i<=24u;i+=1u) {
        let fraction=float(i)/24.0;
        let along=max(fraction*fraction*limit,0.03);
        let wp_point=origin+direction*along;
        let projected=jka_refraction_uv(wp_point);
        if (projected.z<=0.0 || projected.z>=wp_naval_camera_camera.far || any(projected.xy<float2(0.002)) || any(projected.xy>float2(0.998))) {break;}
        let depth=jka_refraction_depth(projected.xy);
        let scene=wp_naval_camera_camera.near*wp_naval_camera_camera.far/(depth*(wp_naval_camera_camera.far-wp_naval_camera_camera.near)+wp_naval_camera_camera.near);
        let ray=-(wp_naval_camera_camera.view*float4(wp_naval_camera_curved(wp_point),1.0)).z;
        if (depth>0.0 && ray>=scene) {
            let high=jka_refraction_crossing(origin,direction,previous,along);
            let screen=jka_refraction_uv(origin+direction*high);
            let d=jka_refraction_depth(screen.xy);
            let receiver=wp_naval_camera_camera.near*wp_naval_camera_camera.far/(d*(wp_naval_camera_camera.far-wp_naval_camera_camera.near)+wp_naval_camera_camera.near);
            let actual=-(wp_naval_camera_camera.view*float4(wp_naval_camera_curved(origin+direction*high),1.0)).z;
            
            if (abs(actual-receiver)>max(0.15,receiver*0.005)) {return float4(0.0);}
            let edge=min(min(screen.x,screen.y),min(1.0-screen.x,1.0-screen.y));
            let confidence=smoothstep(0.02,0.08,edge);
            return float4(wp_sample_level(scene_color, wp_naval_ocean_wake_wake_sampler, screen.xy, 0.0).rgb,fresnel*confidence);
        }
        previous=along;
    }
    return float4(0.0);
}





struct JkaFastWave {
    float3 normal;
    float foam;
    float variance;
    float jacobian;
    float raw_jacobian;
};JkaFastWave jka_fast_wave_grad(float2 xz, float calm, float2 dx, float2 dy, float fft_detail) {
    let footprint = max(min(length(dx), length(dy)), max(length(dx), length(dy)) / ANISOTROPY);
    let coast = wp_naval_ocean_waves_shore_at(xz);
    var slope = float2(0.0);
    var strain = float3(0.0);
    var foam = 0.0;
    var variance = wp_naval_ocean_waves_waves.tail.x;
    for (var i = 0; i < CASCADES; i++) {
        let level = log2(max(footprint * wp_naval_ocean_waves_waves.texels[i], 1e-6));
        let detail = (1.0 - smoothstep(wp_naval_ocean_waves_waves.info.x - 1.0, wp_naval_ocean_waves_waves.info.x, level))
            * clamp(fft_detail * float(CASCADES) - float(i), 0.0, 1.0);
        if (detail <= 0.0) {
            let kept = coast.scales[i];
            variance += wp_naval_ocean_waves_waves.slopes[i] * kept * kept;
            continue;
        }
        let copies = wp_naval_ocean_waves_scatter(xz, i);
        
        
        let dr = wp_naval_ocean_waves_copies_grad(wp_naval_ocean_waves_field_derivatives, copies, i, dx / wp_naval_ocean_waves_waves.tile[i], dy / wp_naval_ocean_waves_waves.tile[i]);
        let er = wp_naval_ocean_waves_copies_grad(wp_naval_ocean_waves_field_extras, copies, i, dx / wp_naval_ocean_waves_waves.tile[i], dy / wp_naval_ocean_waves_waves.tile[i]);
        let kept = coast.scales[i];
        let d = wp_naval_ocean_waves_mix_zero(dr, copies) * kept;
        let e = wp_naval_ocean_waves_mix_mean(er, copies);
        let cross_strain = wp_naval_ocean_waves_mix_zero(er, copies).x * kept;
        slope += d.xy * detail * (1.0 - calm * wp_naval_ocean_waves_waves.slick_shares[i]);
        strain += float3(d.zw, cross_strain) * detail;
        foam = max(foam, e.y * kept * kept * detail);
        variance += lerp(wp_naval_ocean_waves_waves.slopes[i], max(e.z - dot(d.xy, d.xy), 0.0), detail) * kept * kept;
    }
    slope = slope * jka_hybrid.motion_mix.z + jka_hybrid_slope(xz);
    let raw_strain = strain * jka_hybrid.motion_mix.z + jka_hybrid_strain(xz);
    strain = raw_strain * jka_hybrid_crest_scale();
    var raw_jacobian = 1.0;
    if (false) { raw_jacobian = jka_crest_jacobian(raw_strain); }
    let xx = 1.0 + strain.x;
    let zz = 1.0 + strain.y;
    let determinant = xx * zz - strain.z * strain.z;
    let normal = normalize(float3(-(zz * slope.x - strain.z * slope.y),
        determinant, -(xx * slope.y - strain.z * slope.x)) + float3(0.0, 1e-6, 0.0));
    return JkaFastWave(normal, foam / clamp(determinant, FOAM_JACOBIAN_MIN, FOAM_JACOBIAN_MAX), variance, determinant, raw_jacobian);
}




float3 jka_fast_sun(float3 up, float3 view, float3 light, float3 radiance, float alpha) {
    let half_vector = normalize(light + view + float3(0.0, 1e-6, 0.0));
    let nv = max(dot(up, view), 0.00002);
    let nl = max(dot(up, light), 0.00002);
    let nh = max(dot(up, half_vector), 0.0);
    let a2 = alpha * alpha;
    let denominator = nh * nh * (a2 - 1.0) + 1.0;
    let distribution = a2 / max(3.14159265359 * denominator * denominator, 1e-6);
    let visibility = 2.0 * nl / max(nl * sqrt(a2 + (1.0 - a2) * nv * nv)
        + nv * sqrt(a2 + (1.0 - a2) * nl * nl), 1e-5);
    let fresnel = 0.02 + 0.98 * pow(1.0 - nv, 5.0);
    
    
    return radiance * (fresnel * distribution * visibility * 0.25 * nv / (nv + 0.025));
}

wp_naval_ocean_foam_FoamPatterns jka_fast_patterns(float2 xz, float stretch, float3 sun) {
    if (jka_hybrid.breaker.z > 0.5) {
        return wp_naval_ocean_foam_foam_patterns(foam_map, foam_sampler, surface.foam.z, xz, wp_naval_ocean_waves_waves.sea.z, stretch, sun);
    }
    let heading = float2(cos(wp_naval_ocean_waves_waves.sea.z), sin(wp_naval_ocean_waves_waves.sea.z));
    let uv = float2(dot(xz, heading) / stretch, dot(xz, float2(-heading.y, heading.x))) / 40.0;
    let pattern = wp_sample(foam_map, foam_sampler, uv);
    let blur = smoothstep(0.5, 3.0, max(length(ddx(uv)), length(ddy(uv))) * 512.0);
    return wp_naval_ocean_foam_FoamPatterns(pattern, blur, pattern.r, blur, pattern.b, pattern.g, pattern, blur, pattern.a);
}

float4 jka_fast_fragment(VertexOut wp_input, bool front, float ninja_wake_foam) {
    let jka_admission = jka_water_sky_admission(wp_input.grid);
    let xz = wp_input.grid;
    let footprint = max(length(ddx(xz)), length(ddy(xz)));
    let wake = wp_naval_ocean_wake_wake_surface(xz, wp_input.world, footprint);
    let wp_sample_value = ninja_cached_wave(xz, wake.slick, ddx(xz), ddy(xz), ninja_host.detail.y);
    let to_camera = wp_naval_camera_camera.position.xyz - wp_input.world;
    let distance = max(length(to_camera), 1e-5);
    let view = to_camera / distance;
    let pixel_size = distance * 2.0 * wp_naval_camera_camera.tan_half_fov_y * wp_naval_camera_camera.viewport.w / sqrt(max(abs(view.y), 0.05));
    let rain = wp_naval_ocean_rain_rain_surface(xz, wp_naval_ocean_waves_waves.wind.z, surface.weather.x, pixel_size);
    let wake_slope = -wake.normal.xz / max(wake.normal.y, 0.05) + jka_player_interaction(xz).yz;
    var up = normalize(wp_sample_value.normal - float3(wake_slope.x + rain.slope.x, 0.0,
        wake_slope.y + rain.slope.y) * abs(wp_sample_value.normal.y));
    if (dot(up, view) < 0.0) { up = -up; }
    var alpha = clamp(sqrt(max(wp_sample_value.variance + rain.variance + wake.variance, 0.0025)), 0.05, 0.6);
    alpha = lerp(alpha, max(alpha, 0.3), ninja_wake_foam);
    let reflectance = 0.02 + 0.98 * pow(1.0 - max(dot(up, view), 0.0), 5.0);
    let direction = reflect(-view, up);
    let sun_direction = sky_env.light_direction;
    let sun_intensity = sky_env.light_intensity;
    let sun_radiance = sky_env.light_color * sun_intensity;
    let shadow = wp_naval_shadow_water_sun_shadow(wp_input.world, uint(surface.shadows.x)) * wp_naval_clouds_shadow_cloud_shadow(cloud_map, cloud_sampler, cloud_params, wp_input.world);
    let lit = lerp(1.0, shadow, clamp(sun_intensity / 2.0, 0.0, 1.0));
    let beam = clamp((shadow - CLOUD_SHADOW_FLOOR) / (1.0 - CLOUD_SHADOW_FLOOR), 0.0, 1.0);
    let daylight = wp_naval_ocean_sky_environment_env_irradiance(sky_atlas, sky_sampler, sky_env, float3(0.0, 1.0, 0.0));
    
    
    
    let sky = wp_naval_ocean_sky_environment_env_radiance(sky_atlas, sky_sampler, sky_env,
        normalize(float3(direction.x, max(direction.y, 0.0), direction.z)), alpha)
        * (jka_admission * jka_hybrid.breaker.w);
    var reflected = sky;
    let to_view = wp_naval_camera_camera.view;
    let traced = wp_naval_ocean_screen_reflection_screen_space_reflection(scene_color, wp_naval_ocean_wake_wake_sampler, scene_depth,
        (to_view * float4(wp_naval_camera_curved(wp_input.world), 1.0)).xyz,
        (to_view * float4(direction, 0.0)).xyz, surface.reflections.x > 0.5,
        surface.reflections.y, REFLECTION_STEPS,
        (to_view * float4(up, 0.0)).xyz, alpha, wp_naval_ocean_reflection_TRACE_BELOW);
    reflected = lerp(sky, traced.color, traced.confidence);
    let pixel = int2(wp_input.clip.xy);
    let depth = wp_load(scene_depth, pixel, 0);
    let scene_view_z = -wp_naval_camera_camera.near * wp_naval_camera_camera.far / (depth * (wp_naval_camera_camera.far - wp_naval_camera_camera.near) + wp_naval_camera_camera.near);
    let ray_view_z = (wp_naval_camera_camera.view * float4(-view, 0.0)).z;
    let receiver_range = scene_view_z / min(ray_view_z, -1e-4);
    let column = select(depth <= 0.0 || receiver_range + 0.03 < distance, OPEN_DEEP, max(receiver_range - distance, 0.0));
    let optics = wp_naval_ocean_water_properties_sample_water(surface.water, xz, surface.absorption.rgb);
    let absorption = optics.absorption;
    let backscatter = optics.backscatter;
    let attenuation = select(surface.water.absorption.w > 0.5, wp_naval_ocean_water_properties_water_beam(optics) - backscatter, absorption);
    var deep = wp_naval_ocean_water_body_upwelling(wp_naval_ocean_water_body_subsurface_reflectance(absorption, backscatter), sun_direction, sun_radiance, daylight, lit)
        * (surface.transmission.rgb / float3(0.06662593864377289,0.0953074666309647,0.1119324278369056)) * NINJA_COAST_DEEP_TINT;
    deep.r += max(deep.g, deep.b) * ninja_host.detail.w;
    let bent = jka_refracted_scene(wp_input.world, -view, up, 1.0 / 1.333, column * 2.0, true);
    let transmitted = select(bent.a >= 0.0, bent.rgb, wp_load(scene_color, pixel, 0).rgb);
    let through = select(bent.a >= 0.0, bent.a, column);
    let body = wp_naval_ocean_water_body_water_body(transmitted, deep, wp_naval_ocean_water_body_column_transmittance(attenuation, backscatter, through, view));
    let water = lerp(body, reflected, reflectance);
    let stretch = surface.foam.x * 2.0 + 1.0;
    var patterns = jka_fast_patterns(xz, stretch, sun_direction);
    if (ninja_host.detail.z > 0.5) {
        let heading = float2(cos(wp_naval_ocean_waves_waves.sea.z), sin(wp_naval_ocean_waves_waves.sea.z));
        let uv = float2(dot(xz, heading) / stretch, dot(xz, float2(-heading.y, heading.x))) / 40.0;
        let density = wp_sample(ninja_flow, ninja_repeat, uv).b;
        
        
        
        let lace = 0.50 * smoothstep(0.0, 0.006, density)
            + 0.25 * smoothstep(0.006, 0.030, density)
            + 0.15 * smoothstep(0.030, 0.065, density)
            + 0.10 * smoothstep(0.065, 0.42, density);
        patterns.pattern.r = lace;
        patterns.streaks = lace;
    }
    let pattern = patterns.pattern;
    let blur = patterns.blur;
    let foam_light = wp_naval_ocean_foam_foam_radiance(daylight / 3.14159265359, sun_radiance, up, sun_direction, lit);
    var crest_cover = wp_sample_value.foam;
    if (false) {
        crest_cover = max(crest_cover, jka_crest_spilling_cue(wp_sample_value.raw_jacobian, wp_input.world.y, wp_naval_ocean_waves_waves.sea.x));
    }
    let cover = max(crest_cover * surface.crest_foam.a, wake.foam);
    var crest_foam = wp_naval_ocean_foam_foam_share(cover, pattern.r, blur, 0.08);
    let breakers = wp_naval_ocean_waves_surf_at(wp_input.world.xz, footprint, footprint).x;
    if (breakers > 0.0) {
        crest_foam = max(crest_foam, wp_naval_ocean_foam_foam_share(breakers, pattern.r, blur, SURF_EDGE) * surface.crest_foam.a);
    }
    let shore_foam = wp_naval_ocean_foam_foam_share(pow(1.0 - smoothstep(0.0, SHORE_DEPTH, column), 2.0) * SHORE_COVER,
        pattern.r, blur, SHORE_EDGE) * surface.shoreline_foam.a;
    let windrow = wp_naval_ocean_foam_windrow_opacity(surface.foam.y, patterns.lines, max(surface.foam.z, 0.001),
        patterns.gather, pattern.r, patterns.streaks, max(blur, patterns.streaks_blur), wp_sample_value.jacobian);
    
    
    let old = wp_sample_grad(wp_naval_ocean_waves_field_displacement, wp_naval_ocean_waves_field_sampler, wp_naval_ocean_waves_field_uv(xz, 1), 1, ddx(xz) / wp_naval_ocean_waves_waves.tile.y, ddy(xz) / wp_naval_ocean_waves_waves.tile.y).w;
    let wind = wp_naval_ocean_waves_waves.wind.xy;
    let patches = wp_naval_ocean_noise_value_noise(float2(dot(xz, wind) / STREAK_PATCH_ALONG,
        dot(xz, float2(-wind.y, wind.x)) / STREAK_PATCH_ACROSS), 907u);
    let streaks = wp_naval_ocean_foam_gale_streaks(old * smoothstep(0.25, 0.6, patches), patterns.streaks, pattern.r,
        max(blur, patterns.streaks_blur), 0.5);
    let windrows = clamp(max(windrow, streaks) * surface.crest_foam.a * jka_hybrid.breaker.y, 0.0, 1.0);
    var foam = clamp(max(crest_foam, shore_foam) * jka_hybrid.breaker.y, 0.0, 1.0);
    var sun = jka_fast_sun(up, view, sun_direction, sun_radiance, alpha) * beam;
    var above = water + sun;
    above = wp_naval_ocean_foam_foam_over(above, water, foam_light * surface.surface_foam.rgb * wp_naval_ocean_foam_thin_foam(absorption), reflected, reflectance, windrows);
    above = lerp(above, foam_light * lerp(surface.crest_foam.rgb, surface.shoreline_foam.rgb, shore_foam), clamp(foam, 0.0, 1.0));
    
    
    above = lerp(above, foam_light * float3(jka_admission), ninja_wake_foam);
    foam = max(foam, ninja_wake_foam); 
    var color = jka_surface_legacy_fog(apply_fog(above, wp_input.world), wp_input.world);
    let submerged = select(false, surface.pigment.w > 1.5, surface.pigment.w > 0.5 && wp_load(underwater_probe, int2(0, 0), 0).g > 0.0);
    if (!front && submerged) {
        let pigment = select(surface.water.absorption.w > 0.5, wp_naval_ocean_water_properties_water_pigment(optics, surface.absorption.rgb, surface.pigment.rgb), surface.pigment.rgb);
        color = underside(view, -up, pigment, select(surface.water.absorption.w > 0.5, wp_naval_ocean_water_properties_water_beam(optics), absorption), sun_direction, sky_env.light_color);
        let mirror = jka_underwater_reflection(wp_input.world, view, up);
        color = lerp(color, mirror.rgb, mirror.a);
        let window_scene = jka_refracted_scene(wp_input.world, -view, up, 1.333, 100.0, false);
        let window_ray = refract(-view, up, 1.333);
        if (window_scene.a >= 0.0) {
            color += (window_scene.rgb - sky_reflection(window_ray, 0.0)) * WINDOW_GAIN * (1.0 - water_fresnel(max(dot(window_ray, -up), 0.0)));
        }
    }
    return float4(color, 1.0);
}





struct NinjaCoastHost {
    float4 domain;
    float4 config;
    float4 mesh;
    float4 look;
    float4 lod;
    float4 lod2;
    float4 shore;
    float4 detail;
};
[[vk::binding(0, 4)]] ConstantBuffer<NinjaCoastHost> ninja_host : register(b0, space4);
[[vk::binding(1, 4)]] Texture2D<float4> ninja_vd : register(t1, space4);
[[vk::binding(2, 4)]] Texture2D<float4> ninja_pd : register(t2, space4);
[[vk::binding(3, 4)]] Texture2D<float4> ninja_painter : register(t3, space4);
[[vk::binding(4, 4)]] Texture2D<float4> ninja_terrain : register(t4, space4);
[[vk::binding(5, 4)]] Texture2D<float4> ninja_flow : register(t5, space4);
[[vk::binding(6, 4)]] Texture2D<float4> ninja_rough : register(t6, space4);
[[vk::binding(7, 4)]] Texture2D<float4> ninja_tile1 : register(t7, space4);
[[vk::binding(8, 4)]] Texture2D<float4> ninja_tile2 : register(t8, space4);
[[vk::binding(9, 4)]] SamplerState ninja_clamp : register(s9, space4);
[[vk::binding(10, 4)]] SamplerState ninja_repeat : register(s10, space4);
[[vk::binding(11, 4)]] Texture2D<float4> ninja_gf : register(t11, space4);
[[vk::binding(12, 4)]] Texture2D<float4> ninja_capture : register(t12, space4);
[[vk::binding(13, 4)]] Texture2D<float4> ninja_wet_noise : register(t13, space4); 
[[vk::binding(14, 4)]] Texture3D<float4> ninja_caustics : register(t14, space4); 


[[vk::binding(15, 4)]] Texture2D<float4> ninja_host_foam : register(t15, space4);

float3 ninja_debug(float2 uv, uint mode) {
    let vd = wp_sample_level(ninja_vd, ninja_clamp, uv, 0.0);
    let pd = wp_sample_level(ninja_pd, ninja_clamp, uv, 0.0);
    let cap = wp_sample_level(ninja_capture, ninja_clamp, uv, 0.0);
    let bed = wp_sample_level(ninja_terrain, ninja_clamp, uv, 0.0);
    switch (mode) {
        case 1u: { return float3(saturate(vd.b), saturate(vd.a), 0.0); }
        case 2u: { return float3(0.5 + 0.25 * vd.r, 0.5 + 0.25 * vd.g, 0.5); }
        case 3u: { return float3(saturate(pd.r * 0.25), saturate(pd.g * 4.0), saturate(-pd.g * 4.0)); }
        case 4u: { return float3(0.5 + 0.5 * cap.x, 0.5 + 0.5 * cap.y, saturate(cap.w)); }
        default: {
            if (bed.w < 0.5) { return float3(1.0, 0.0, 1.0); }
            return select(bed.x >= 0.0, float3(0.1, saturate(bed.x / 200.0), 0.0), float3(0.0, 0.1, saturate(-bed.x / 500.0)));
        }
    }
}
float2 ninja_uv(float2 xz) {
    let uv = (xz - ninja_host.domain.xy) / ninja_host.domain.z;
    return float2(uv.x, -uv.y) + 0.5;
}
float ninja_domain_share(float2 uv) {
    
    return 1.0 - smoothstep(0.45, 0.5, max(abs(uv.x - 0.5), abs(uv.y - 0.5)));
}






static const float2 NINJA_COAST_EYE_FADE_M = float2(25.0, 45.0);
float ninja_coast_wake_share(float2 uv, float3 world) {
    let eye = 1.0 - smoothstep(NINJA_COAST_EYE_FADE_M.x, NINJA_COAST_EYE_FADE_M.y, distance(world, wp_naval_camera_camera.position));
    return ninja_domain_share(uv) * eye;
}
float ninja_share(float2 uv, float3 world) {
    let share = ninja_coast_wake_share(uv, world);
    if (share <= 0.0) { return 0.0; }
    return share * ninja_shore_weight(uv);
}





float ninja_shore_weight_at(float2 uv, float2 xz) {
    let depth_cm = ninja_host.shore.x;
    if (depth_cm <= 0.0) { return 1.0; }
    if (all(uv > float2(0.0)) && all(uv < float2(1.0))) {
        let bed = wp_sample_level(ninja_terrain, ninja_clamp, uv, 0.0);
        if (bed.w > 0.5) { return 1.0 - smoothstep(depth_cm, depth_cm * ninja_host.detail.x, -bed.x); }
    }
    if (wp_naval_ocean_waves_waves.shore.x < 0.5) { return 0.0; }
    let depth = wp_naval_ocean_waves_shore_at(xz).depth * 100.0;
    return 1.0 - smoothstep(depth_cm, depth_cm * ninja_host.detail.x, depth);
}
float ninja_shore_weight(float2 uv) {
    let depth_cm = ninja_host.shore.x;
    if (depth_cm <= 0.0) { return 1.0; }
    let bed = wp_sample_level(ninja_terrain, ninja_clamp, uv, 0.0);
    if (bed.w < 0.5) { return 0.0; }
    return 1.0 - smoothstep(depth_cm, depth_cm * ninja_host.detail.x, -bed.x);
}








float ninja_coast_sky_admission(float2 grid, float height_m) {
    if (jka_water_is_admitted_exterior(grid)) { return 1.0; }
    let ground = jka_boundary.sky_plane.x + max(height_m, 0.0) * jka_boundary.scale.x;
    return select(jka_water_covered(grid, ground + 40.0), 0.0, 1.0);
}







static const float NINJA_COAST_RUNUP_CM = 150.0;

static const float NINJA_COAST_SCENE_LIGHT = 0.25;


static const float NINJA_COAST_OPEN_DEEP_CM = 1.0e6;


static const float NINJA_COAST_DRY_BED_CM = 250.0;

static const float NINJA_COAST_DRY_SINK_CM = 100.0;
struct NinjaCoastBehind {
    float depth;
    float4 weights;
    bool received;
};NinjaCoastBehind ninja_coast_behind(float2 screen, float2 size, float pixel_depth, float open_deep) {
    let raw = wp_gather(scene_depth, wp_naval_ocean_wake_wake_sampler, screen);
    let linear = select(raw <= float4(0.0), float4(open_deep), 100.0 * wp_naval_camera_camera.near * wp_naval_camera_camera.far / (raw * (wp_naval_camera_camera.far - wp_naval_camera_camera.near) + wp_naval_camera_camera.near));
    let gathered = river_slw_bilateral(screen, size, linear, float4(1.0), pixel_depth, 0.0);
    let weights = gathered.weights * gathered.refraction_mask;
    let received = dot(weights, float4(1.0)) > 0.0;
    return NinjaCoastBehind(select(received, gathered.scene_depth, open_deep), weights, received);
}
bool ninja_coast_contains(float2 grid) {
    if (jka_water_contains(grid)) { return true; }
    let uv = ninja_uv(grid);
    if (any(uv <= float2(0.0)) || any(uv >= float2(1.0))) { return false; }
    let bed = wp_sample_level(ninja_terrain, ninja_clamp, uv, 0.0);
    return bed.w > 0.5 && bed.x <= NINJA_COAST_RUNUP_CM
        && ninja_coast_sky_admission(grid, bed.x * 0.01) > 0.5;
}
NinjaCoastFrame ninja_frame() {
    return NinjaCoastFrame(ninja_host.config.y, ninja_host.config.z, ninja_coast_swell_rotation());
}




float2 ninja_coast_swell_rotation() {
    let travel = ninja_host.mesh.yz;
    let w = float2(travel.x, -travel.y);
    if (dot(w, w) < 1e-8) { return float2(1.0, 0.0); }
    let s = normalize(w);
    let r = float2(0.70710678, -0.70710678);
    return float2(dot(r, s), r.x * s.y - r.y * s.x);
}


float3 ninja_cm(float3 p) {
    return float3(p.x * 100.0, -p.z * 100.0, p.y * 100.0 + ninja_host.config.y);
}




float jka_foam_hash(int2 c, uint seed) {
    var h = (asuint(c.x) * 0x27d4eb2du) ^ (asuint(c.y) * 0x165667b1u) ^ (seed * 0x9e3779b9u);
    h = (h ^ (h >> 15u)) * 0x85ebca6bu;
    h = (h ^ (h >> 13u)) * 0xc2b2ae35u;
    return float(h ^ (h >> 16u)) * (1.0 / 4294967296.0);
}
float jka_foam_noise(float2 p, uint seed) {
    let i = int2(floor(p));
    let f = frac(p);
    let s = f * f * (3.0 - 2.0 * f);
    return lerp(lerp(jka_foam_hash(i, seed), jka_foam_hash(i + int2(1, 0), seed), s.x), lerp(jka_foam_hash(i + int2(0, 1), seed), jka_foam_hash(i + int2(1, 1), seed), s.x), s.y);
}


float ninja_coast_host_foam(float3 world, bool front) {
    if (!front) { return 0.0; }
    let uv = ninja_uv(world.xz);
    if (any(uv <= float2(0.0)) || any(uv >= float2(1.0))) { return 0.0; }
    let amount = wp_sample_level(ninja_host_foam, ninja_clamp, uv, 0.0).r * ninja_domain_share(uv);
    if (amount <= 0.01) { return 0.0; }
    let cm = float2(world.x, -world.z) * 100.0;
    let t = wp_naval_camera_camera.time;
    let n1 = jka_foam_noise(cm * 0.022 + float2(t * 0.11, t * 0.07), 71u);
    let n2 = jka_foam_noise(cm * 0.061 - float2(t * 0.19, 0.0), 72u);
    let n3 = jka_foam_noise(cm * 0.16 + float2(0.0, t * 0.3), 73u);
    let n = saturate((n1 * 0.5 + n2 * 0.33 + n3 * 0.17 - 0.5) * 2.6 + 0.5);
    let threshold = 1.0 - saturate(amount * 1.15);
    
    let cover = smoothstep(threshold - 0.1, threshold + 0.1, n) * smoothstep(0.02, 0.15, amount);
    let bubbles = jka_foam_noise(cm * 0.45 + float2(t * 0.5, -t * 0.4), 74u);
    return cover * lerp(0.72, 0.96, bubbles) * lerp(0.8, 1.0, saturate(amount));
}
float ninja_coast_wake_coverage(float3 world, bool front) {
    let options = uint(ninja_host.mesh.w + 0.5);
    if (!front || (options & 4u) == 0u) { return 0.0; }
    let uv = ninja_uv(world.xz);
    var share = ninja_coast_wake_share(uv, world);
    if (share <= 0.0) { return 0.0; }
    if ((options & 8u) == 0u) { share *= ninja_shore_weight(uv); }
    if (share <= 0.0) { return 0.0; }
    let sim = ninja_river_sim_channels(wp_sample_level(ninja_vd, ninja_clamp, uv, 0.0),
        wp_sample_level(ninja_pd, ninja_clamp, uv, 0.0), 0.0);
    
    
    if (max(sim.divergence, 0.0) * 2.0 + abs(sim.velocity.x * sim.velocity.y) * 0.25 <= 0.0) { return 0.0; }
    let p = ninja_lake_flow_params();
    let r = ninja_lake_flow_resolved();
    let phases = ninja_river_flow_phases(ninja_river_flow_base_uv(ninja_cm(world).xy, wp_naval_camera_camera.time, p, r),
        wp_naval_camera_camera.time, sim.velocity, 1.0, p, r);
    let raw = ninja_river_flow_raw(ninja_flow, ninja_repeat, phases);
    return ninja_dense_wake_coverage_from_raw(sim, raw) * share;
}
float3 ninja_displacement(float2 grid, float spacing) {
    var d = float3(0.0);
    let uv0 = ninja_uv(grid);
    let share0 = ninja_domain_share(uv0);
    
    if (ninja_host.config.x > 0.5 && (uint(ninja_host.lod.w + 0.5) & 2048u) == 0u) {
        let raw = wp_naval_ocean_waves_displacement(grid, spacing);
        let scale = jka_crest_scale_from_bounds(jka_crest_bounds[0], 1.0, 0.0, 3.0);
        
        let bed = wp_sample_level(ninja_terrain, ninja_clamp, uv0, 0.0);
        let wet = lerp(1.0, select(bed.w > 0.5, smoothstep(0.0, 100.0, -bed.x), 1.0), share0);
        d = float3(raw.x * scale, raw.y, raw.z * scale) * wet;
    }
    let p = float3(grid.x + d.x, d.y, grid.y + d.z);
    let uv = ninja_uv(p.xz);
    
    
    let share = ninja_share(uv, p);
    if (share <= 0.0) { return d; }
    let f = ninja_frame();
    
    
    let mesh = float3(p.x * 100.0, -p.z * 100.0, ninja_host.mesh.x);
    let wpo = ninja_coast_wpo_cm(ninja_vd, ninja_pd, ninja_painter, ninja_terrain, ninja_tile1, ninja_tile2,
        ninja_clamp, ninja_repeat, uv, mesh, ninja_cm(wp_naval_camera_camera.position), wp_naval_camera_camera.time, f,
        (uint(ninja_host.mesh.w + 0.5) & 1u) == 0u);
    var rise = mesh.z + wpo.z - f.clamp_cm;
    
    
    
    
    
    let bed = wp_sample_level(ninja_terrain, ninja_clamp, uv, 0.0);
    if (bed.w > 0.5 && bed.x > NINJA_COAST_DRY_BED_CM) {
        rise = min(rise, -NINJA_COAST_DRY_SINK_CM);
    }
    return d + float3(wpo.x, rise, -wpo.y) * (0.01 * share);
}








float2 ninja_coast_wave_slope_grad(float2 xz, float2 at, float cap_in, bool strain_in, uint probe2, float2 gradient_x, float2 gradient_y, float fft_detail) {
    
    
    var cap = cap_in;
    if ((probe2 & 1u) != 0u) { cap = 1.0; }
    let with_strain = strain_in && (probe2 & 2u) == 0u;
    var ddx = gradient_x;
    var ddy = gradient_y;
    var aniso = ANISOTROPY;
    if (cap > 0.0) {
        aniso = cap;
        let lx = length(ddx);
        let ly = length(ddy);
        if (lx > ly * cap) { ddy = ddy * (lx / max(ly * cap, 1e-9)); }
        else if (ly > lx * cap) { ddx = ddx * (ly / max(lx * cap, 1e-9)); }
    }
    let across = length(ddx);
    let down = length(ddy);
    let footprint = max(min(across, down), max(across, down) / aniso);
    let wide = max(across, down);
    var gain = 1.0;
    if ((probe2 & 128u) == 0u) { gain = gust_gain(xz, wide); }
    let top = wp_naval_ocean_waves_waves.info.x;
    var shore = wp_naval_ocean_waves_Shore(float4(1.0), 1.0e4, 0.0);
    if ((probe2 & 256u) == 0u) { shore = wp_naval_ocean_waves_shore_at(xz); }
    var hulls = wp_naval_ocean_waves_HullSurface(float2(0.0), float3(0.0), float2(0.0), 0.0);
    if (wp_naval_ocean_waves_hull_sea_active()) {
        hulls = wp_naval_ocean_waves_hull_surface(xz, at, footprint, shore);
    }
    var slope = float2(0.0);
    var strain = float3(0.0);
    for (var i = 0; i < CASCADES; i++) {
        let level = log2(footprint * wp_naval_ocean_waves_waves.texels[i]);
        let detail = (1.0 - smoothstep(top - 1.0, top, level))
            * clamp(fft_detail * float(CASCADES) - float(i), 0.0, 1.0);
        if (detail > 0.0 && ((probe2 >> (3u + uint(i))) & 1u) == 0u) {
            let tile = wp_naval_ocean_waves_waves.tile[i];
            var copies = wp_naval_ocean_waves_scatter(xz, i);
            if ((probe2 & 4u) != 0u) { copies.weights = float3(1.0, 0.0, 0.0); }
            let read_derivatives = wp_naval_ocean_waves_copies_grad(wp_naval_ocean_waves_field_derivatives, copies, i, ddx / tile, ddy / tile);
            let kept = shore.scales[i];
            let derivatives = wp_naval_ocean_waves_mix_zero(read_derivatives, copies) * kept;
            var extras_x = 0.0;
            var strain_zw = float2(0.0);
            if (with_strain) {
                let read_extras = wp_naval_ocean_waves_copies_grad(wp_naval_ocean_waves_field_extras, copies, i, ddx / tile, ddy / tile);
                extras_x = wp_naval_ocean_waves_mix_zero(read_extras, copies).x * kept;
                strain_zw = derivatives.zw;
            }
            let roughened = 1.0 + (gain - 1.0) * wp_naval_ocean_waves_waves.gust_shares[i];
            let stilled = 1.0 - 0.0 * wp_naval_ocean_waves_waves.slick_shares[i];
            slope += derivatives.xy * detail * stilled * sqrt(roughened);
            strain += float3(strain_zw, extras_x) * detail;
        }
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
    if (CASCADES > 1 && (probe2 & 64u) == 0u) {
        let finest = CASCADES - 1;
        let ripple_level = max(log2(footprint * wp_naval_ocean_waves_waves.tail.w), 0.0);
        let ripple_shown = (1.0 - smoothstep(top - 1.0, top, ripple_level))
            * clamp(fft_detail * float(CASCADES) - float(finest), 0.0, 1.0);
        if (ripple_shown > 0.0) {
            let ripple_uv = xz / wp_naval_ocean_waves_waves.tail.z + 0.5 / wp_naval_ocean_waves_waves.info.z;
            let read = wp_sample_grad(wp_naval_ocean_waves_field_derivatives, wp_naval_ocean_waves_field_sampler, ripple_uv, finest, ddx / wp_naval_ocean_waves_waves.tail.z, ddy / wp_naval_ocean_waves_waves.tail.z);
            ripple_slope = read.xy * ripple_shown * sqrt(gain) * shore.scales[finest];
        }
    }
    return world + ripple_slope + hulls.world;
}


float2 ninja_coast_wave_slope(float2 xz, float2 at, float cap, bool strain, uint probe2) {
    return ninja_coast_wave_slope_grad(xz, at, cap, strain, probe2, ddx(xz), ddy(xz), ninja_host.detail.y);
}

static const float NINJA_COAST_FAR_ROUGHNESS = 0.12;
NinjaCoastMaterial ninja_coast_far_flat(float sign_face) {
    return NinjaCoastMaterial(float3(0.0), float3(0.0), float3(0.0, 0.0, sign_face),
        NINJA_COAST_FAR_ROUGHNESS, 0.0, 0.5, 1.0, float2(0.0), 0.0);
}
NinjaCoastMaterial ninja_coast_mix_material(NinjaCoastMaterial a, NinjaCoastMaterial b, float t) {
    return NinjaCoastMaterial(lerp(a.base_color, b.base_color, t), lerp(a.emissive, b.emissive, t),
        lerp(a.normal, b.normal, t), lerp(a.roughness, b.roughness, t), lerp(a.opacity, b.opacity, t),
        lerp(a.specular, b.specular, t), lerp(a.refraction, b.refraction, t), lerp(a.sim_velocity, b.sim_velocity, t),
        lerp(a.tile_density, b.tile_density, t));
}

float3 ninja_coast_normal(VertexOut wp_input, uint probe, uint probe2, float fft_share, uint fft_lite) {
    var up = float3(0.0, 1.0, 0.0);
    let statistics = fft_lite == 4u;
    if (ninja_host.config.x > 0.5 && (probe & 4u) == 0u && (fft_share > 0.0 || (fft_lite > 0u && !statistics))) {
        var ws_slope = float2(0.0);
        if (fft_share > 0.0) {
            if ((probe & 512u) != 0u) { ws_slope = wave_surface(wp_input.grid, 0.0, wp_input.world.xz).slope; }
            else {
                ws_slope = ninja_cached_shore_slope(wp_input.grid, wp_input.world.xz, probe2, ddx(wp_input.grid), ddy(wp_input.grid));
            }
            ws_slope *= fft_share;
        }
        if (fft_share < 1.0 && fft_lite > 0u && !statistics) {
            
            let lite = ninja_coast_wave_slope(wp_input.grid, wp_input.world.xz, select(fft_lite >= 3u, 2.0, 4.0), fft_lite == 1u, probe2);
            ws_slope += lite * (1.0 - fft_share);
        }
        let uv0 = ninja_uv(wp_input.grid);
        let domain = ninja_domain_share(uv0);
        var wet = 1.0;
        if (domain > 0.0) {
            let bed = wp_sample_level(ninja_terrain, ninja_clamp, uv0, 0.0);
            wet = lerp(1.0, select(bed.w > 0.5, smoothstep(0.0, 100.0, -bed.x), 1.0), domain);
        }
        up = normalize(float3(-ws_slope.x * wet, 1.0, -ws_slope.y * wet));
    }
    return up;
}




[shader("fragment")]
[[vk::location(0)]] float4 fragment(VertexOut wp_input, bool front : SV_IsFrontFace) : SV_Target0 {
    
    if ((uint(ninja_host.lod.w + 0.5) & 4096u) != 0u) { return float4(0.0, 0.0, 0.0, 1.0); }
    let to_eye = wp_naval_camera_camera.position - wp_input.world;
    let v = normalize(to_eye);
    let p = ninja_cm(wp_input.world);
    let eye = ninja_cm(wp_naval_camera_camera.position);
    let uv = ninja_uv(wp_input.world.xz);
    let pixel_depth = max(-(wp_naval_camera_camera.view * float4(wp_naval_camera_curved(wp_input.world), 1.0)).z * 100.0, 0.001);
    let sign_face = select(front, 1.0, -1.0);
    
    
    let size = float2(wp_dims(scene_depth));
    let uv_min = 0.55 / size;
    let uv_max = 1.0 - 0.55 / size;
    let screen = clamp(wp_input.clip.xy / size, uv_min, uv_max);
    let open_deep = pixel_depth + NINJA_COAST_OPEN_DEEP_CM;
    let probe = uint(ninja_host.lod.w + 0.5);
    let probe2 = uint(ninja_host.lod2.w + 0.5);
    let eye_m = length(to_eye);
    
    let options = uint(ninja_host.mesh.w + 0.5);
    
    
    
    let split = coast_deep_split(front);
    
    
    
    let tile_on = (options & 1u) == 0u;
    let open_foam_on = !split && ninja_host.shore.y > 0.0 && ninja_host.config.x > 0.5 && front;
    var shore_w = 1.0;
    if (tile_on || open_foam_on || split) { shore_w = ninja_shore_weight_at(uv, wp_input.grid); }
    if (split && shore_w <= 0.0) { discard; }
    
    
    
    
    
    
    
    
    
    var fft_share = 1.0;
    if (ninja_host.lod2.x > 0.0) { fft_share = 1.0 - smoothstep(ninja_host.lod2.x * 0.75, ninja_host.lod2.x, eye_m); }
    var fft_lite = uint(ninja_host.lod2.y + 0.5);
    if ((probe & 1024u) != 0u) { fft_share = 0.0; fft_lite = max(fft_lite, 1u); }
    let statistics = fft_lite == 4u;
    let up = ninja_coast_normal(wp_input, probe, probe2, fft_share, fft_lite);
    var tile_gain = 0.0;
    if (tile_on) { tile_gain = shore_w; }
    var open_crest = 0.0;
    if (open_foam_on) {
        let hs = max(wp_naval_ocean_waves_waves.sea.x, 0.05);
        
        
        open_crest = smoothstep(0.0, 0.3 * hs, wp_input.world.y) * (1.0 - shore_w) * ninja_host.shore.y;
    }
    let tile_lite = select(tile_gain <= 0.0, 2048u, 0u) | select((options & 2u) != 0u, 256u, 0u);
    var direct_pixel = NinjaCoastBehind(open_deep, float4(0.0), false);
    if ((probe & 8u) == 0u) { direct_pixel = ninja_coast_behind(screen, size, pixel_depth, open_deep); }
    var far = 0.0;
    if (ninja_host.lod.x > 0.0) { far = smoothstep(ninja_host.lod.x, ninja_host.lod.x * 1.5, eye_m); }
    if ((probe & 2u) != 0u) { far = 1.0; }
    let far_detail = uint(ninja_host.lod.y + 0.5);
    var far_attrs = ninja_coast_far_flat(sign_face);
    if (far > 0.0 && far_detail > 0u && (probe & 2u) == 0u) {
        
        far_attrs = ninja_coast_shade(ninja_vd, ninja_pd, ninja_terrain, ninja_flow, ninja_rough, ninja_tile1,
            ninja_tile2, ninja_clamp, ninja_repeat, uv, p, eye, pixel_depth, wp_naval_camera_camera.time, sign_face,
            ninja_frame(), 0.0, select(far_detail >= 2u, 128u, 384u) | tile_lite, tile_gain, open_crest);
    }
    let share = ninja_share(uv, wp_input.world);
    var attrs = far_attrs;
    if (far < 1.0) {
        let near_attrs = ninja_coast_shade(ninja_vd, ninja_pd, ninja_terrain, ninja_flow, ninja_rough, ninja_tile1,
            ninja_tile2, ninja_clamp, ninja_repeat, uv, p, eye, pixel_depth, wp_naval_camera_camera.time, sign_face,
            ninja_frame(), share, (probe & 384u) | ((probe2 >> 8u) & 1536u) | tile_lite, tile_gain, open_crest);
        attrs = ninja_coast_mix_material(near_attrs, far_attrs, far);
    }
    
    
    let wake_foam = max(ninja_coast_wake_coverage(wp_input.world, front), ninja_coast_host_foam(wp_input.world, front));
    let combined = ninja_dense_wake_over(attrs.base_color, attrs.opacity, wake_foam, float3(1.0));
    attrs.base_color = combined.rgb;
    attrs.opacity = combined.a;
    attrs.roughness = lerp(attrs.roughness, max(attrs.roughness, 0.3), wake_foam);
    let tangent = normalize(float3(1.0, 0.0, 0.0) - up * up.x);
    let bitangent = cross(up, tangent);
    
    
    
    
    let n = normalize(tangent * attrs.normal.x + bitangent * attrs.normal.y + up * attrs.normal.z) * sign_face;
    let caustics_in = ninja_coast_caustics_inputs(ninja_pd, ninja_clamp, uv, p, eye, pixel_depth,
        direct_pixel.depth, ninja_host.domain.z * 100.0, attrs, share);
    let caustics_dx = ddx(caustics_in.flow_uv);
    let caustics_dy = ddy(caustics_in.flow_uv);
    if (!ninja_coast_contains(wp_input.grid)) { discard; }
    let debug = uint(ninja_host.config.w + 0.5);
    if (debug >= 1u && debug <= 5u) {
        return float4(ninja_debug(uv, debug) * ninja_domain_share(uv), 1.0);
    }
    var rough = max(attrs.roughness, 0.001);
    if (statistics && fft_share < 1.0 && ninja_host.config.x > 0.5 && (probe & 4u) == 0u) {
        
        
        let scales = wp_naval_ocean_waves_shore_at(wp_input.grid).scales.xyz;
        let unresolved = dot(wp_naval_ocean_waves_waves.slopes.xyz, scales * scales) * (1.0 - fft_share * fft_share);
        rough = min(1.0, sqrt(rough * rough + unresolved));
    }
    let coverage = saturate(attrs.opacity);
    let f0 = float3(0.08 * attrs.specular);
    
    
    var gf = float2(0.5, 0.02);
    if ((probe2 & 16384u) == 0u) { gf = wp_sample_level(ninja_gf, ninja_clamp, float2(max(dot(n,v),0.0), rough), 0.0).rg; }
    let brdf = river_slw_env_brdf(f0, gf);
    let l = sky_env.light_direction;
    var admission = 1.0;
    if ((probe2 & 32768u) == 0u) { admission = ninja_coast_sky_admission(wp_input.grid, wp_input.world.y); }
    let sun = sky_env.light_color * sky_env.light_intensity * admission;
    var shadow = 1.0;
    if ((probe & 16u) == 0u) {
        if ((probe2 & 2048u) == 0u) { shadow = wp_naval_shadow_water_sun_shadow(wp_input.world, uint(surface.shadows.x)); }
        if ((probe2 & 1024u) == 0u) { shadow *= wp_naval_clouds_shadow_cloud_shadow(cloud_map, cloud_sampler, cloud_params, wp_input.world); }
    }
    var ambient = float3(0.05) * admission;
    if ((probe & 32u) == 0u && (probe2 & 4096u) == 0u) { ambient = wp_naval_ocean_sky_environment_env_irradiance(sky_atlas, sky_sampler, sky_env, n) * admission; }
    
    
    
    
    
    
    
    
    let scene_light = NINJA_COAST_SCENE_LIGHT;
    let diffuse = attrs.base_color * coverage * scene_light;
    let direct = river_slw_direct(n, v, l, diffuse, f0, rough);
    
    
    
    
    
    
    var behind_pixel = direct_pixel;
    var behind_screen = screen;
    if ((probe & 8u) == 0u && attrs.refraction != 1.0) {
        let view_normal = normalize((wp_naval_camera_camera.view * float4(n, 0.0)).xyz);
        let aspect = wp_naval_camera_camera.viewport.x * wp_naval_camera_camera.viewport.w;
        let distortion_params = float4(1.0 / (aspect * wp_naval_camera_camera.tan_half_fov_y), aspect, wp_naval_camera_camera.viewport.x, wp_naval_camera_camera.viewport.y);
        let distortion = river_slw_ior_uv_distortion(view_normal, attrs.refraction, distortion_params,
            direct_pixel.depth, pixel_depth);
        if (any(distortion != float2(0.0))) {
            let distorted_screen = clamp(screen + distortion, uv_min, uv_max);
            let distorted = ninja_coast_behind(distorted_screen, size, pixel_depth, open_deep);
            if (distorted.received) {
                behind_pixel = distorted;
                behind_screen = distorted_screen;
            }
        }
    }
    let weights = behind_pixel.weights;
    
    
    var behind = float3(0.0);
    if (behind_pixel.received && (probe2 & 512u) == 0u) {
        behind = float3(dot(wp_gather(0, scene_color, wp_naval_ocean_wake_wake_sampler, behind_screen), weights),
            dot(wp_gather(1, scene_color, wp_naval_ocean_wake_wake_sampler, behind_screen), weights),
            dot(wp_gather(2, scene_color, wp_naval_ocean_wake_wake_sampler, behind_screen), weights));
    }
    let behind_depth = behind_pixel.depth;
    let behind_z = eye.z + (p.z - eye.z) * behind_depth / pixel_depth;
    let c = ninja_coast_volume();
    
    let color_scale = ninja_coast_color_scale(ninja_caustics, ninja_repeat, caustics_in, attrs, share,
        wp_naval_camera_camera.time, caustics_dx, caustics_dy);
    
    let clarity = max(ninja_host.look.w, 0.1);
    let coeff = RiverSlwCoefficients(c.scattering * ninja_host.look.rgb / clarity, c.absorption / clarity, c.phase, color_scale);
    var vol_luminance = float3(0.0);
    if ((probe & 64u) == 0u) {
        vol_luminance = river_slw_volume(coeff, pixel_depth, behind_depth, behind, 1.0, p.z, behind_z,
            v, n, river_slw_ior(attrs.specular), l, sun * scene_light, ambient * scene_light, brdf, shadow, float3(1.0), 1.0-coverage).luminance;
    }
    let ray = reflect(-v,n);
    var sky = float3(0.1) * admission;
    if ((probe & 32u) == 0u && (probe2 & 8192u) == 0u) { sky = wp_naval_ocean_sky_environment_env_radiance(sky_atlas, sky_sampler, sky_env, ray, rough) * admission; }
    var reflected = sky;
    
    var ssr_share = 1.0;
    if (ninja_host.lod.z > 0.0) { ssr_share = 1.0 - smoothstep(ninja_host.lod.z * 0.75, ninja_host.lod.z, eye_m); }
    if ((probe & 1u) != 0u) { ssr_share = 0.0; }
    if (ssr_share > 0.0) {
        let trace = wp_naval_ocean_screen_reflection_screen_space_reflection(scene_color, wp_naval_ocean_wake_wake_sampler, scene_depth,
            (wp_naval_camera_camera.view * float4(wp_naval_camera_curved(wp_input.world),1.0)).xyz,
            (wp_naval_camera_camera.view * float4(ray,0.0)).xyz, surface.reflections.x > 0.5,
            surface.reflections.y, REFLECTION_STEPS, (wp_naval_camera_camera.view * float4(n,0.0)).xyz, rough, wp_naval_ocean_reflection_TRACE_BELOW);
        reflected = lerp(sky, trace.color, trace.confidence * ssr_share);
    }
    let layer = diffuse * ambient / 3.141592653589793 + direct.diffuse * sun * shadow + attrs.emissive;
    let color = layer + direct.specular * sun * shadow + vol_luminance + reflected * brdf;
    
    if (debug == 6u) { return float4(jka_surface_legacy_fog(apply_fog(vol_luminance,wp_input.world),wp_input.world),1.0); }
    if (debug == 7u) { return float4(jka_surface_legacy_fog(apply_fog(layer,wp_input.world),wp_input.world),1.0); }
    if (debug == 8u) {
        return float4(saturate((behind_depth - pixel_depth) / 2000.0),
            select(dot(weights, float4(1.0)) > 0.0, 1.0, 0.0), saturate(coverage * 4.0), 1.0);
    }
    var final_color = color;
    if ((probe2 & 65536u) == 0u) { final_color = jka_surface_legacy_fog(apply_fog(color,wp_input.world),wp_input.world); }
    return float4(final_color, select(split, saturate(shore_w), 1.0));
}


bool coast_deep_split(bool front) {
    return ninja_host.lod2.z > 0.0 && front && ninja_host.config.w < 0.5;
}
bool ninja_deep_visible(VertexOut wp_input, bool front) {
    if (!coast_deep_split(front)) { return false; }
    let probe = uint(ninja_host.lod.w + 0.5);
    if ((probe & 8192u) != 0u) { return true; }
    return ninja_shore_weight_at(ninja_uv(wp_input.world.xz), wp_input.grid) < 1.0
        && ninja_coast_contains(wp_input.grid);
}







[shader("fragment")]
[[vk::location(0)]] float4 deep_fragment(VertexOut wp_input, bool front : SV_IsFrontFace) : SV_Target0 {
    
    
    let probe = uint(ninja_host.lod.w + 0.5);
    if (!ninja_deep_visible(wp_input, front)) { discard; }
    let wake_foam = max(ninja_coast_wake_coverage(wp_input.world, front), ninja_coast_host_foam(wp_input.world, front));
    if ((probe & 16384u) != 0u) { return float4(0.0, 0.0, 0.1, 1.0); }
    return jka_fast_fragment(wp_input, front, wake_foam);
}





static const float3 NINJA_COAST_DEEP_TINT = float3(8.4, 12.5, 3.9);











[shader("vertex")]
float4 ninja_wet_vertex(uint i : SV_VertexID) : SV_Position {
    let p = wp_array_e1a1b28256(float2(-1.0, -1.0), float2(3.0, -1.0), float2(-1.0, 3.0));
    return float4(p[i], 0.0, 1.0);
}
float3 ninja_wet_env(float3 n, float3 v, float rough) {
    let gf = wp_sample_level(ninja_gf, ninja_clamp, float2(max(dot(n, v), 0.0), rough), 0.0).rg;
    let ray = reflect(-v, n);
    
    return wp_naval_ocean_sky_environment_env_radiance(sky_atlas, sky_sampler, sky_env, ray, rough) * (0.04 * gf.x + gf.y);
}
[shader("fragment")]
[[vk::location(0)]] float4 ninja_wet_fragment(float4 pixel : SV_Position) : SV_Target0 {
    let px = int2(pixel.xy);
    let depth = wp_load(scene_depth, px, 0);
    let ndc = pixel.xy * wp_naval_camera_camera.viewport.zw;
    let clip = mul(float4(ndc.x * 2.0 - 1.0, 1.0 - ndc.y * 2.0, depth, 1.0), wp_naval_camera_camera.inverse_view_projection);
    var world = clip.xyz / clip.w;
    let across = world.xz - wp_naval_camera_camera.position.xz;
    world.y += wp_naval_camera_camera.curvature * dot(across, across);
    
    let dx = ddx(world);
    let dy = ddy(world);
    if (depth <= 0.0) { discard; }
    let uv = ninja_uv(world.xz);
    let share = ninja_share(uv, world);
    if (share <= 0.0) { discard; }
    var n = cross(dx, dy);
    let nl = length(n);
    if (nl < 1.0e-7) { discard; }
    n = n / nl;
    let v = normalize(wp_naval_camera_camera.position - world);
    n = select(dot(n, v) >= 0.0, n, -n);
    
    
    
    let bed = wp_sample_level(ninja_terrain, ninja_clamp, uv, 0.0);
    let above_bed = world.y * 100.0 - bed.x;
    let receiver = select(bed.w > 0.5, 1.0 - smoothstep(15.0, 40.0, abs(above_bed)), 0.0) * share;
    if (receiver <= 0.0) { discard; }
    let vd = wp_sample_level(ninja_vd, ninja_clamp, uv, 0.0);
    let density = vd.b;
    let wet = vd.a;
    
    
    let slope = saturate(pow(max(1.0 - n.y, 0.0), 0.35));
    let color = max(clamp(1.0 - wet, 0.7, 1.0), slope);
    
    
    let world_cm = ninja_cm(world);
    let noise = wp_sample_level(ninja_wet_noise, ninja_repeat, world_cm.xy * 0.01, 0.0).r;
    let rough = max(noise * 0.2, max(1.0 - min(1.0 - density, wet), 0.05));
    let gloss = max(ninja_wet_env(n, v, rough) - ninja_wet_env(n, v, 1.0), float3(0.0))
        * ninja_coast_sky_admission(world.xz, world.y) * (1.0 - slope);
    return float4(gloss * receiver, lerp(1.0, color, receiver));
}
[shader("fragment")]
[[vk::location(0)]] float4 ninja_wire(VertexOut wp_input) : SV_Target0 {
    if (!ninja_coast_contains(wp_input.grid)) { discard; }
    return float4(0.0, 0.9, 1.0, 1.0);
}






struct NinjaWhitewaterDraw {
    float4 clamp_cm;
};[[vk::binding(16, 4)]] StructuredBuffer<NinjaWhitewaterParticle> ninja_ww_particles : register(t16, space4);
[[vk::binding(17, 4)]] ConstantBuffer<NinjaWhitewaterDraw> ninja_ww_draw : register(b17, space4);
struct NinjaWhitewaterOut {
    float4 clip : SV_Position;
    [[vk::location(0)]] float2 uv : TEXCOORD0;
    [[vk::location(1)]] float4 color : TEXCOORD1;
    [[vk::location(2)]] float3 world : TEXCOORD2;
};[shader("vertex")]
NinjaWhitewaterOut ninja_ww_vertex(uint vertex : SV_VertexID, uint instance : SV_InstanceID) {
    let p = ninja_ww_particles[instance];
    var corners = wp_array_0b58d1317d(float2(0.0, 0.0), float2(1.0, 0.0), float2(1.0, 1.0),
        float2(0.0, 0.0), float2(1.0, 1.0), float2(0.0, 1.0));
    let corner = corners[vertex];
    
    let centre = float3(p.position.x, p.position.z - ninja_ww_draw.clamp_cm.x, -p.position.y) * 0.01;
    let velocity = float3(p.velocity.x, p.velocity.z, -p.velocity.y);
    let facing = normalize(wp_naval_camera_camera.position - centre);
    let camera_up = (mul(float4(0.0, 1.0, 0.0, 0.0), wp_naval_camera_camera.inverse_view)).xyz;
    let up = select(dot(velocity, velocity) < 1e-8, camera_up, -velocity * rsqrt(max(dot(velocity, velocity), 1e-12)));
    let right_raw = cross(facing, up);
    let right = select(dot(right_raw, right_raw) < 1e-10, normalize(cross(facing, camera_up)), normalize(right_raw));
    let size = p.sprite_size * 0.01;
    let world = centre + right * ((corner.x - 0.5) * size.x) + up * ((corner.y - 0.5) * size.y);
    return NinjaWhitewaterOut(wp_naval_camera_world_to_clip(world), corner, p.color, world);
}
[shader("fragment")]
[[vk::location(0)]] float4 ninja_ww_fragment(NinjaWhitewaterOut wp_input) : SV_Target0 {
    
    let distance_cm = distance(wp_input.world, wp_naval_camera_camera.position) * 100.0;
    
    let shade = ninja_ww_shade(wp_input.color, wp_input.uv, distance_cm, sky_env.light_color * sky_env.light_intensity, true);
    
    let debug = uint(ninja_ww_draw.clamp_cm.y + 0.5);
    if (debug == 9u) { return float4(saturate(wp_input.color.rgb / 300.0), 1.0); }
    if (debug == 10u) {
        let light = sky_env.light_color * sky_env.light_intensity;
        if (any(light != light)) { return float4(1.0, 0.0, 0.0, 1.0); }
        return float4(saturate(light / 4.0), 1.0);
    }
    if (debug == 11u) { return float4(saturate(shade.emissive), 1.0); }
    if (shade.opacity <= 0.0) { discard; }
    
    
    
    
    
    let added = shade.emissive * (NINJA_WW_DISPLAY * shade.opacity);
    let shown = (added * (2.51 * added + 0.03)) / (added * (2.43 * added + 0.59) + 0.14);
    let coverage = saturate(max(shown.r, max(shown.g, shown.b)));
    if (coverage <= 0.0) { discard; }
    let color = jka_surface_legacy_fog(apply_fog(shown / coverage, wp_input.world), wp_input.world);
    
    let alpha = coverage * saturate(ninja_ww_draw.clamp_cm.z);
    if (alpha <= 0.0) { discard; }
    return float4(color, alpha);
}






static const float NINJA_WW_DISPLAY = 0.07;


struct NinjaWaveClipmap {
    float4 window;
    float4 detail;
};[[vk::binding(0, 0)]] ConstantBuffer<NinjaWaveClipmap> ninja_wave_bake : register(b0, space0);
[[vk::binding(1, 0)]] [vk::image_format("rgba16f")] RWTexture2DArray<float4> ninja_wave_output : register(u1, space0);
[[vk::binding(2, 0)]] Texture2DArray<float4> ninja_wave_previous_mip : register(t2, space0);

[[vk::binding(0, 5)]] ConstantBuffer<NinjaWaveClipmap> ninja_wave_clip : register(b0, space5);
[[vk::binding(1, 5)]] Texture2DArray<float4> ninja_wave_cache : register(t1, space5);
[[vk::binding(2, 5)]] SamplerState ninja_wave_sampler : register(s2, space5);

float2 ninja_wave_center(float4 window, float cell) {
    return floor(window.xy / cell + 0.5) * cell;
}

float2 ninja_wave_slope(JkaFastWave wp_sample_value) {
    return -wp_sample_value.normal.xz / max(wp_sample_value.normal.y, 0.05);
}

[shader("compute")]
[numthreads(8, 8, 1)]
void ninja_wave_bake_main(uint3 id : SV_DispatchThreadID) {
    let width = float(wp_dims(ninja_wave_output).x);
    let window = ninja_wave_bake.window;
    let levels = uint(window.w);
    let extent = window.z * exp2(float(id.z % levels));
    let cell = extent / width;
    let xz = ninja_wave_center(window, cell) + (float2(id.xy) + 0.5) * cell - 0.5 * extent;
    let dx = float2(cell, 0.0);
    let dy = float2(0.0, cell);
    if (id.z >= levels) {
        let slope = ninja_coast_wave_slope_grad(xz, xz, 0.0, true, 0u, dx, dy, ninja_wave_bake.detail.x);
        wp_store(ninja_wave_output, int2(id.xy), id.z, float4(slope, 0.0, 0.0));
        return;
    }
    let wave = jka_fast_wave_grad(xz, 0.0, dx, dy, ninja_wave_bake.detail.x);
    let slope = ninja_wave_slope(wave);
    
    wp_store(ninja_wave_output, int2(id.xy), id.z, float4(slope, wave.variance + dot(slope, slope), wave.foam));
}

[shader("compute")]
[numthreads(8, 8, 1)]
void ninja_wave_mip(uint3 id : SV_DispatchThreadID) {
    if (any(id.xy >= wp_dims(ninja_wave_output))) { return; }
    let lo = int2(id.xy * 2u);
    let sum = wp_load(ninja_wave_previous_mip, lo, id.z, 0)
        + wp_load(ninja_wave_previous_mip, lo + int2(1, 0), id.z, 0)
        + wp_load(ninja_wave_previous_mip, lo + int2(0, 1), id.z, 0)
        + wp_load(ninja_wave_previous_mip, lo + int2(1, 1), id.z, 0);
    wp_store(ninja_wave_output, int2(id.xy), id.z, sum * 0.25);
}

float4 ninja_wave_read(float2 xz, float2 dx, float2 dy, uint layer, uint offset) {
    let window = ninja_wave_clip.window;
    let extent = window.z * exp2(float(layer));
    let width = float(wp_dims(ninja_wave_cache).x);
    let uv = (xz - ninja_wave_center(window, extent / width)) / extent + 0.5;
    return wp_sample_grad(ninja_wave_cache, ninja_wave_sampler, uv, layer + offset, dx / extent, dy / extent);
}

float ninja_wave_bound(float2 xz, float2 dx, float2 dy) {
    let delta = abs(xz - ninja_wave_clip.window.xy);
    return max(delta.x, delta.y) + max(length(dx), length(dy));
}

uint ninja_wave_level(float bound, float extent) {
    return uint(ceil(log2(max(bound / (extent * 0.48), 1.0))));
}

JkaFastWave ninja_cached_wave(float2 xz, float calm, float2 dx, float2 dy, float fft_detail) {
    let window = ninja_wave_clip.window;
    let bound = ninja_wave_bound(xz, dx, dy);
    let layer = ninja_wave_level(bound, window.z);
    if (calm > 0.0 || layer >= uint(window.w)) {
        return jka_fast_wave_grad(xz, calm, dx, dy, fft_detail);
    }
    
    
    let extent = window.z * exp2(float(layer));
    let share = smoothstep(0.42, 0.48, bound / extent);
    var packed = ninja_wave_read(xz, dx, dy, layer, 0u);
    if (share > 0.0 && layer + 1u < uint(window.w)) {
        packed = lerp(packed, ninja_wave_read(xz, dx, dy, layer + 1u, 0u), share);
    }
    let normal = normalize(float3(-packed.x, 1.0, -packed.y));
    let variance = max(packed.z - dot(packed.xy, packed.xy), 0.0);
    
    
    if (share > 0.0 && layer + 1u == uint(window.w)) {
        let direct = jka_fast_wave_grad(xz, calm, dx, dy, fft_detail);
        return JkaFastWave(normalize(lerp(normal, direct.normal, share)),
            lerp(packed.w, direct.foam, share), lerp(variance, direct.variance, share),
            lerp(1.0, direct.jacobian, share), 1.0);
    }
    return JkaFastWave(normal, packed.w, variance, 1.0, 1.0);
}

float2 ninja_cached_shore_slope(float2 xz, float2 at, uint probe2, float2 dx, float2 dy) {
    let window = ninja_wave_clip.window;
    let levels = uint(window.w);
    let bound = ninja_wave_bound(xz, dx, dy);
    let layer = ninja_wave_level(bound, window.z);
    let fft_detail = ninja_wave_clip.detail.x;
    if (layer >= levels || (probe2 & 511u) != 0u || wp_naval_ocean_waves_hull_sea_active()) {
        return ninja_coast_wave_slope_grad(xz, at, 0.0, true, probe2, dx, dy, fft_detail);
    }
    let slope = ninja_wave_read(xz, dx, dy, layer, levels).xy;
    let extent = window.z * exp2(float(layer));
    let share = smoothstep(0.42, 0.48, bound / extent);
    if (share <= 0.0) { return slope; }
    if (layer + 1u < levels) {
        return lerp(slope, ninja_wave_read(xz, dx, dy, layer + 1u, levels).xy, share);
    }
    return lerp(slope, ninja_coast_wave_slope_grad(xz, at, 0.0, true, probe2, dx, dy, fft_detail), share);
}

func wp_array_070a0c395f(a0: float2, a1: float2, a2: float2, a3: float2) -> float2[4] { var a: float2[4] = {a0, a1, a2, a3}; return a; }
func wp_array_b7a4d0e81d(a0: float2, a1: float2, a2: float2, a3: float2, a4: float2, a5: float2, a6: float2, a7: float2, a8: float2, a9: float2) -> float2[10] { var a: float2[10] = {a0, a1, a2, a3, a4, a5, a6, a7, a8, a9}; return a; }
func wp_array_3ae58f7b00(a0: uint, a1: uint, a2: uint, a3: uint, a4: uint) -> uint[5] { var a: uint[5] = {a0, a1, a2, a3, a4}; return a; }
func wp_array_6e5ea2a2e1(a0: float4, a1: float4, a2: float4, a3: float4, a4: float4, a5: float4, a6: float4, a7: float4, a8: float4) -> float4[9] { var a: float4[9] = {a0, a1, a2, a3, a4, a5, a6, a7, a8}; return a; }
func wp_array_ef3af5ffeb(a0: float, a1: float, a2: float, a3: float, a4: float) -> float[5] { var a: float[5] = {a0, a1, a2, a3, a4}; return a; }
func wp_array_9ae7192ab7(a0: float4, a1: float4, a2: float4) -> float4[3] { var a: float4[3] = {a0, a1, a2}; return a; }
func wp_array_e1a1b28256(a0: float2, a1: float2, a2: float2) -> float2[3] { var a: float2[3] = {a0, a1, a2}; return a; }
func wp_array_0b58d1317d(a0: float2, a1: float2, a2: float2, a3: float2, a4: float2, a5: float2) -> float2[6] { var a: float2[6] = {a0, a1, a2, a3, a4, a5}; return a; }
