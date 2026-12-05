// WP04 source candidate, offline assembled before translation.
// Source-key specialization: cost mask, pixel scale, reflection steps, light and pass selection; no runtime superset branch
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
    let offset = jka_hybrid_displacement(grid, spacing);
    var world = float3(grid.x + offset.x, offset.y + wp_naval_ocean_wake_wake_height(grid), grid.y + offset.z);
    
    
    
    
    
    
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
        let da = jka_hybrid_parent_displacement(pa, spacing);
        let db = jka_hybrid_parent_displacement(pb, spacing);
        let dc = jka_hybrid_parent_displacement(pc, spacing);
        let coarse_world = (float3(pa.x + da.x, da.y + wp_naval_ocean_wake_wake_height(pa), pa.y + da.z) * wa
            + float3(pb.x + db.x, db.y + wp_naval_ocean_wake_wake_height(pb), pb.y + db.z) * wb
            + float3(pc.x + dc.x, dc.y + wp_naval_ocean_wake_wake_height(pc), pc.y + dc.z) * wc);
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
    float3 jka_normal;
    float jka_raw_jacobian;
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
    
    var jka_raw_jacobian = 1.0;
    if (jka_hybrid.breaker.x > 0.5) {
        
        
        slope = slope * jka_hybrid.motion_mix.z + jka_hybrid_slope(xz);
        let jka_raw_strain = strain * jka_hybrid.motion_mix.z + jka_hybrid_strain(xz);
        if (jka_hybrid.breaker.x > 2.5) { jka_raw_jacobian = jka_crest_jacobian(jka_raw_strain); }
        strain = jka_raw_strain * jka_hybrid_crest_scale();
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
        float3(-(zz * slope.x - cross_strain * slope.y), jacobian,
            -(xx * slope.y - cross_strain * slope.x))
            - float3(ripple_slope.x + hulls.world.x, 0.0, ripple_slope.y + hulls.world.y) * jacobian,
        jka_raw_jacobian,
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
    return lerp(color, wp_naval_aerial_aerial_apply(color, world), jka_water_sky_admission(world.xz));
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

[shader("fragment")]
[[vk::location(0)]] float4 fragment(VertexOut wp_input, bool front : SV_IsFrontFace) : SV_Target0 {
    if (!jka_water_contains(wp_input.grid)) { discard; }
    let jka_admission = jka_water_sky_admission(wp_input.grid);
    let xz = wp_input.grid;
    
    let footprint = max(fwidth(xz.x), fwidth(xz.y));
    
    let grid_dx = ddx(xz);
    let grid_dy = ddy(xz);
    let pixel_area = abs(grid_dx.x * grid_dy.y - grid_dx.y * grid_dy.x);
    let wake = wp_naval_ocean_wake_wake_surface(xz, wp_input.world, footprint);
    let wp_sample_value = wave_surface(xz, wake.slick, wp_input.world.xz);
    let jka_raw_crest_jacobian = wp_sample_value.jka_raw_jacobian;
    let jka_pk_s0 = jka_pack_bf16(float2(wp_sample_value.foam, wp_sample_value.fresh));
    let jka_pk_s1 = jka_pack_bf16(float2(wp_sample_value.foam_soft, wp_sample_value.whitecap_share));
    let jka_pk_s2 = jka_pack_bf16(float2(wp_sample_value.bubbles, wp_sample_value.jacobian));
    let jka_pk_s3 = jka_pack_bf16(wp_sample_value.breakers);
    let jka_pk_w0 = jka_pack_bf16(float2(wake.foam, wake.young));
    let to_camera = wp_naval_camera_camera.position.xyz - wp_input.world;
    let distance = length(to_camera);
    let view = to_camera / distance;
    
    
    let pixel_size = distance * 2.0 * wp_naval_camera_camera.tan_half_fov_y * wp_naval_camera_camera.viewport.w / sqrt(max(abs(view.y), 0.05));
    let rain = wp_naval_ocean_rain_rain_surface(xz, wp_naval_ocean_waves_waves.wind.z, surface.weather.x, pixel_size);
    
    let legacy_slope = wp_sample_value.slope * jka_hybrid.motion_mix.z + jka_hybrid_slope(xz);
    let player_slope = jka_player_interaction(xz).yz;
    let total = select(jka_hybrid.breaker.x > 0.5, wp_sample_value.slope, legacy_slope) + player_slope - wake.normal.xz / max(wake.normal.y, 0.05);
    
    
    var dry = normalize(float3(-total.x, 1.0, -total.y));
    if (jka_hybrid.breaker.x > 0.5) {
        
        
        let wake_slope = -wake.normal.xz / max(wake.normal.y, 0.05);
        let signed = wp_sample_value.jka_normal - float3(wake_slope.x, 0.0, wake_slope.y) * wp_sample_value.jacobian;
        dry = normalize(signed + float3(0.0, 1e-6, 0.0));
        if (surface.pigment.w < 1.5 && dot(dry, view) < 0.0) { dry = -dry; }
    }
    var up = normalize(float3(-total.x - rain.slope.x, 1.0, -total.y - rain.slope.y));
    if (jka_hybrid.breaker.x > 0.5) {
        up = normalize(dry - float3(rain.slope.x, 0.0, rain.slope.y) * abs(dry.y));
    }
    
    let sun_direction = sky_env.light_direction;
    let sun_intensity = sky_env.light_intensity;
    let sun_radiance = sky_env.light_color * sun_intensity * jka_admission;
    
    let shadow = wp_naval_shadow_water_sun_shadow(wp_input.world, uint(surface.shadows.x)) * wp_naval_clouds_shadow_cloud_shadow(cloud_map, cloud_sampler, cloud_params, wp_input.world);
    let lit = lerp(1.0, shadow, clamp(sun_intensity / 2.0, 0.0, 1.0));
    
    
    let beam = clamp((shadow - CLOUD_SHADOW_FLOOR) / (1.0 - CLOUD_SHADOW_FLOOR), 0.0, 1.0);
    let heading = wp_naval_ocean_waves_waves.sea.z;
    let downwind = float2(cos(heading), sin(heading));
    let wind_speed = wp_naval_ocean_waves_waves.sea.y;
    
    let variances = wp_naval_ocean_reflection_wind_variances(wp_sample_value.unresolved_variance + wp_naval_ocean_reflection_footprint_variance(dry), wind_speed)
        + float2(rain.variance + wake.variance) * 0.5;
    let lobe = wp_naval_ocean_reflection_reflection_lobe(view, up, variances, downwind);
    let daylight = wp_naval_ocean_sky_environment_env_irradiance(sky_atlas, sky_sampler, sky_env, float3(0.0, 1.0, 0.0));
    
    let contact = wp_naval_ocean_wake_shelter_light(wp_naval_ocean_wake_hull_shelter(wp_input.world, lobe.direction, lobe.in_plane), daylight, sun_radiance, sun_direction);

    
    let pixel = int2(wp_input.clip.xy);
    let depth = wp_load(scene_depth, pixel, 0);
    let near = wp_naval_camera_camera.near;
    let far = wp_naval_camera_camera.far;
    let scene_view_z = -near * far / (depth * (far - near) + near);
    let ray_view_z = (wp_naval_camera_camera.view * float4(-view, 0.0)).z;
    
    
    let receiver_range = scene_view_z / min(ray_view_z, -1e-4);
    let column = select(depth <= 0.0 || receiver_range + 0.03 < distance, OPEN_DEEP, max(receiver_range - distance, 0.0));
    let optics = wp_naval_ocean_water_properties_sample_water(surface.water, xz, surface.absorption.rgb);
    let absorption = optics.absorption;
    let backscatter = optics.backscatter;
    let attenuation = select(surface.water.absorption.w > 0.5, wp_naval_ocean_water_properties_water_beam(optics) - backscatter, absorption);
    let pigment = select(surface.water.absorption.w > 0.5, wp_naval_ocean_water_properties_water_pigment(optics, surface.absorption.rgb, surface.pigment.rgb), surface.pigment.rgb);
    
    let deep = wp_naval_ocean_water_body_upwelling(wp_naval_ocean_water_body_subsurface_reflectance(absorption, backscatter), sun_direction, sun_radiance, contact.irradiance, lit) * (surface.transmission.rgb / float3(0.06662593864377289,0.0953074666309647,0.1119324278369056));
    let bent = jka_refracted_scene(wp_input.world, -view, up, 1.0 / 1.333, column * 2.0, true);
    let transmitted = select(bent.a >= 0.0, bent.rgb, wp_load(scene_color, pixel, 0).rgb);
    let through = select(bent.a >= 0.0, bent.a, column);
    let body = wp_naval_ocean_water_body_water_body(transmitted, deep, wp_naval_ocean_water_body_column_transmittance(attenuation, backscatter, through, view));

    
    let reflectance = wp_naval_ocean_reflection_mean_fresnel(dot(up, view), lobe.sigma_view);
    let sky = wp_naval_ocean_wake_shelter_reflect(contact, wp_naval_ocean_reflection_sky_lobe(sky_atlas, sky_sampler, sky_env, lobe)) * (jka_admission * jka_hybrid.breaker.w);
    
    
    let jka_pk_l0 = jka_pack_bf16(float2(lit, beam));
    let jka_pk_l1 = jka_pack_bf16(float2(contact.sky_share, wake.bubbles));
    let jka_pk_b0 = jka_pack_bf16(body.rg);
    let jka_pk_b1 = jka_pack_bf16(float2(body.b, column));
    let jka_pk_a0 = jka_pack_bf16(absorption.rg);
    let jka_pk_a1 = jka_pack_bf16(float2(absorption.b, reflectance));
    let jka_under_beam = select(surface.water.absorption.w > 0.5, wp_naval_ocean_water_properties_water_beam(optics), absorption);
    let jka_pk_u0 = jka_pack_bf16(pigment.rg);
    let jka_pk_u1 = jka_pack_bf16(float2(pigment.b, jka_under_beam.r));
    let jka_pk_u2 = jka_pack_bf16(jka_under_beam.gb);
    let jka_pk_k0 = jka_pack_bf16(min(sky.rg, float2(65000.0)));
    let jka_pk_k1 = jka_pack_bf16(float2(min(sky.b, 65000.0), variances.x));
    let jka_pk_d0 = jka_pack_bf16(min(daylight.rg, float2(65000.0)));
    let jka_pk_d1 = jka_pack_bf16(float2(min(daylight.b, 65000.0), variances.y));
    let to_view = wp_naval_camera_camera.view;
    let traced = wp_naval_ocean_screen_reflection_screen_space_reflection(
        scene_color,
        wp_naval_ocean_wake_wake_sampler,
        scene_depth,
        (to_view * float4(wp_naval_camera_curved(wp_input.world), 1.0)).xyz,
        (to_view * float4(lobe.traced, 0.0)).xyz,
        surface.reflections.x > 0.5,
        surface.reflections.y,
        REFLECTION_STEPS,
        (to_view * float4(lobe.up, 0.0)).xyz,
        lobe.in_plane,
        wp_naval_ocean_reflection_TRACE_BELOW,
    );
    {
    let jka_k1 = jka_unpack_bf16(jka_pk_k1);
    let jka_d1 = jka_unpack_bf16(jka_pk_d1);
    let sky = float3(jka_unpack_bf16(jka_pk_k0), jka_k1.x);
    let variances = float2(jka_k1.y, jka_d1.y);
    let reflected = lerp(sky, traced.color, traced.confidence);
    
    let crest = clamp(wp_input.world.y / max(wp_naval_ocean_waves_waves.sea.x, 0.1), 0.0, 1.0);
    
    let glint = wp_naval_ocean_reflection_luminance_ceiling(
        wp_naval_ocean_reflection_soft_knee(wp_naval_ocean_reflection_sun_glitter(up, view, sun_direction, sun_radiance, variances, downwind), sun_intensity * GLITTER_KNEE)
            * wp_naval_ocean_reflection_glitter_glints(xz, pixel_area, wp_naval_ocean_reflection_glitter_density(up, view, sun_direction, variances, downwind), wp_naval_ocean_waves_waves.wind.z),
        sun_intensity * GLINT_PEAK,
    );
    let direct = glint + crest_transmission(view, sun_direction, sun_radiance, surface.transmission.rgb, crest);

    
    let stretch = surface.foam.x * 2.0 + 1.0;
    let patterns = wp_naval_ocean_foam_foam_patterns(foam_map, foam_sampler, surface.foam.z, xz, heading, stretch, sun_direction);
    {
    let jka_s0 = jka_unpack_bf16(jka_pk_s0);
    let jka_s1 = jka_unpack_bf16(jka_pk_s1);
    let jka_s2 = jka_unpack_bf16(jka_pk_s2);
    let wp_sample_value = JkaPackedSample(jka_s0.x, jka_s0.y, jka_s1.x, jka_s1.y, jka_s2.x, jka_s2.y, jka_unpack_bf16(jka_pk_s3));
    let jka_w0 = jka_unpack_bf16(jka_pk_w0);
    let jka_l0 = jka_unpack_bf16(jka_pk_l0);
    let jka_l1 = jka_unpack_bf16(jka_pk_l1);
    let wake = JkaPackedWake(jka_w0.x, jka_l1.y, jka_w0.y);
    let contact = JkaPackedContact(jka_l1.x);
    let lit = jka_l0.x;
    let beam = jka_l0.y;
    let jka_b1 = jka_unpack_bf16(jka_pk_b1);
    let body = float3(jka_unpack_bf16(jka_pk_b0), jka_b1.x);
    let column = jka_b1.y;
    let jka_a1 = jka_unpack_bf16(jka_pk_a1);
    let absorption = float3(jka_unpack_bf16(jka_pk_a0), jka_a1.x);
    let reflectance = jka_a1.y;
    let jka_u1 = jka_unpack_bf16(jka_pk_u1);
    let pigment = float3(jka_unpack_bf16(jka_pk_u0), jka_u1.x);
    let daylight = float3(jka_unpack_bf16(jka_pk_d0), jka_d1.x);
    let lace = patterns.pattern.r;
    let foam_size = wp_naval_ocean_foam_foam_footprint(xz);
    let whitecaps = wp_naval_ocean_foam_whitecap_foam(wp_sample_value.foam, wp_sample_value.fresh, wp_sample_value.foam_soft, wp_sample_value.whitecap_share, patterns, foam_size, xz);
    let sky_up = wp_naval_ocean_sky_environment_env_radiance(sky_atlas, sky_sampler, sky_env, normalize(float3(up.x, max(up.y, 0.0), up.z)), 1.0);
    let foam_light = wp_naval_ocean_foam_foam_radiance(sky_up * contact.sky_share, sun_radiance, up, sun_direction, lit);
    
    let churned = wp_naval_ocean_foam_churned_water(wake.foam, wake.young, patterns.pattern, patterns.blur);
    let aerated = wp_naval_ocean_foam_aeration_with_wake(wp_sample_value.bubbles * surface.crest_foam.a * (1.0 - whitecaps.averaged), wake.bubbles);
    let water = lerp(wp_naval_ocean_foam_bubble_cloud(body, aerated, foam_light, absorption), reflected, wp_naval_ocean_foam_aerated_reflectance(reflectance, aerated));
    var above = water + direct * beam;

    
    var windrows = wp_naval_ocean_foam_windrow_opacity(surface.foam.y, patterns.lines, surface.foam.z, patterns.gather, lace, patterns.streaks,
        max(patterns.blur, patterns.streaks_blur), wp_sample_value.jacobian) * surface.surface_foam.a;
    
    
    if (CASCADES > 1) {
        let old = wp_sample(wp_naval_ocean_waves_field_displacement, wp_naval_ocean_waves_field_sampler, wp_naval_ocean_waves_field_uv(xz, 1), 1).w;
        let wind = wp_naval_ocean_waves_waves.wind.xy;
        let patches = wp_naval_ocean_noise_value_noise(float2(dot(xz, wind) / STREAK_PATCH_ALONG, dot(xz, float2(-wind.y, wind.x)) / STREAK_PATCH_ACROSS), 907u);
        let gathered = old * smoothstep(0.25, 0.6, patches);
        
        var tear = 0.5;
        if (gathered > 1e-3) {
            let wind_frame = float2(dot(xz, wind) / wp_naval_ocean_foam_STREAK_TEAR_STRETCH, dot(xz, float2(-wind.y, wind.x)));
            tear = wp_naval_ocean_foam_foam_tear(wind_frame, foam_size.size);
        }
        let streaks = wp_naval_ocean_foam_gale_streaks(gathered, patterns.streaks, lace, max(patterns.streaks_blur, patterns.blur), tear);
        windrows = max(windrows, streaks);
    }
    windrows *= surface.crest_foam.a;
    let white = wp_naval_ocean_foam_billows(patterns.pattern.a, patterns.churn_sunward, lace, max(whitecaps.dense, churned.dense), patterns.blur,
        absorption);
    
    
    var shore_tear = 0.5;
    if (column < SHORE_DEPTH) {
        shore_tear = wp_naval_ocean_foam_foam_tear(xz * SHORE_TEAR_SCALE, foam_size.size * SHORE_TEAR_SCALE);
    }
    let shore_thin = 1.0 - smoothstep(0.0, SHORE_DEPTH, column);
    
    
    let against_hull = smoothstep(0.03, 0.2, 1.0 - contact.sky_share) * SHORE_HULL;
    let shore_cover = shore_thin * shore_thin * SHORE_COVER * wp_naval_ocean_foam_torn_cover(shore_tear) * (1.0 - against_hull);
    let shore = wp_naval_ocean_foam_foam_share(shore_cover, lace, patterns.blur, SHORE_EDGE) * surface.shoreline_foam.a;
    above = wp_naval_ocean_foam_foam_over(above, water, foam_light * surface.surface_foam.rgb * wp_naval_ocean_foam_thin_foam(absorption), reflected, reflectance, windrows);
    above = wp_naval_ocean_foam_foam_over(above, water, foam_light * surface.crest_foam.rgb * white, reflected, reflectance,
        max(whitecaps.opacity * surface.crest_foam.a, churned.opacity));
    
    var crest_breaking = 0.0;
    if (jka_hybrid.breaker.x > 1.5) {
        
        
        let crest_j = select(jka_hybrid.breaker.x > 2.5, jka_raw_crest_jacobian, wp_sample_value.jacobian);
        crest_breaking = jka_crest_spilling_cue(crest_j, wp_input.world.y, wp_naval_ocean_waves_waves.sea.x);
    }
    let breakers = wp_naval_ocean_foam_foam_share(max(wp_sample_value.breakers.x, crest_breaking), lace, patterns.blur, SURF_EDGE) * surface.crest_foam.a;
    let breakers_white = wp_naval_ocean_foam_billows(patterns.pattern.a, patterns.churn_sunward, lace, wp_sample_value.breakers.y, patterns.blur,
        absorption);
    above = wp_naval_ocean_foam_foam_over(above, water, foam_light * surface.crest_foam.rgb * breakers_white, reflected, reflectance,
        breakers);
    above = wp_naval_ocean_foam_foam_over(above, water, foam_light * surface.shoreline_foam.rgb * wp_naval_ocean_foam_thin_foam(absorption), reflected, reflectance, shore);
    
    
    
    let submerged = select(jka_hybrid.breaker.x > 0.5, surface.pigment.w > 1.5, surface.pigment.w > 0.5 && wp_load(underwater_probe, int2(0, 0), 0).g > 0.0);
    
    
    
    let veil = exp(-wp_naval_ocean_spray_haze_spray_depth(wp_naval_camera_camera.position.xyz, wp_input.world, float4(surface.weather.yzw, 0.0)));
    if (veil < 1.0) {
        above = lerp(wp_naval_ocean_spray_haze_spray_light(daylight * (1.0 / 3.141592653589793), sun_radiance * lit, view, sun_direction), above, veil);
    }
    var color = jka_surface_legacy_fog(apply_fog(above, wp_input.world), wp_input.world);
    if (!front && (submerged || (jka_hybrid.breaker.x < 0.5 && wp_input.world.y > wp_naval_camera_camera.position.y))) {
        color = underside(view, up, pigment, float3(jka_u1.y, jka_unpack_bf16(jka_pk_u2)), sun_direction, sky_env.light_color);
        let mirror = jka_underwater_reflection(wp_input.world, view, up);
        color = lerp(color, mirror.rgb, mirror.a);
        let window_ray = refract(-view, -up, 1.333);
        let window_scene = jka_refracted_scene(wp_input.world, -view, -up, 1.333, 100.0, false);
        if (window_scene.a >= 0.0) {
            color += (window_scene.rgb - sky_reflection(window_ray, 0.0)) * WINDOW_GAIN * (1.0 - water_fresnel(max(dot(window_ray, up), 0.0)));
        }
        
        
        
        
        let crest_cover = clamp(max(max(whitecaps.opacity * surface.crest_foam.a, churned.opacity), breakers), 0.0, 1.0);
        let afloat = 1.0 - (1.0 - crest_cover * FOAM_BELOW_DENSE) * (1.0 - clamp(max(windrows, shore), 0.0, 1.0) * FOAM_BELOW_THIN)
            * (1.0 - clamp(aerated, 0.0, 1.0) * FOAM_BELOW_BUBBLES);
        let glow = foam_light * lerp(float3(1.0), surface.transmission.rgb, FOAM_BELOW_TINT) * FOAM_BELOW_LIGHT;
        color = lerp(color, glow, afloat);
    }
    return float4(color, 1.0);
    }
    }
}




[shader("fragment")]
[[vk::location(0)]] float4 motion(VertexOut wp_input) : SV_Target0 {
    return wp_naval_motion_motion_response(lerp(0.3, 1.0, smoothstep(0.0, 0.3, surface.weather.x)));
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

struct JkaPackedSample {
    float foam;
    float fresh;
    float foam_soft;
    float whitecap_share;
    float bubbles;
    float jacobian;
    float2 breakers;
};struct JkaPackedWake {
    float foam;
    float bubbles;
    float young;
};struct JkaPackedContact {
    float sky_share;
};uint jka_pack_bf16(float2 v) {
    let r = asuint(v) + uint2(0x8000u);
    return (r.x >> 16u) | (r.y & 0xffff0000u);
}
float2 jka_unpack_bf16(uint p) {
    return asfloat(uint2(p << 16u, p & 0xffff0000u));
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

func wp_array_070a0c395f(a0: float2, a1: float2, a2: float2, a3: float2) -> float2[4] { var a: float2[4] = {a0, a1, a2, a3}; return a; }
func wp_array_b7a4d0e81d(a0: float2, a1: float2, a2: float2, a3: float2, a4: float2, a5: float2, a6: float2, a7: float2, a8: float2, a9: float2) -> float2[10] { var a: float2[10] = {a0, a1, a2, a3, a4, a5, a6, a7, a8, a9}; return a; }
func wp_array_3ae58f7b00(a0: uint, a1: uint, a2: uint, a3: uint, a4: uint) -> uint[5] { var a: uint[5] = {a0, a1, a2, a3, a4}; return a; }
func wp_array_6e5ea2a2e1(a0: float4, a1: float4, a2: float4, a3: float4, a4: float4, a5: float4, a6: float4, a7: float4, a8: float4) -> float4[9] { var a: float4[9] = {a0, a1, a2, a3, a4, a5, a6, a7, a8}; return a; }
func wp_array_ef3af5ffeb(a0: float, a1: float, a2: float, a3: float, a4: float) -> float[5] { var a: float[5] = {a0, a1, a2, a3, a4}; return a; }
func wp_array_9ae7192ab7(a0: float4, a1: float4, a2: float4) -> float4[3] { var a: float4[3] = {a0, a1, a2}; return a; }
