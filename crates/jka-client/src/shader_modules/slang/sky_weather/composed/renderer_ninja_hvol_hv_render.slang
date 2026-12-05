// WP05 composed source translation; no native compiler/reflection results yet.
// Origin: sky_weather.renderer.ninja_hvol.wgsl.hv_render
// Original upstream licenses apply (vendor/blue-water-sea-and-sky/LICENSE and shader notices).
// Matrices: transposed Slang representation, row_major ABI; WGSL M*v = mul(v,M).
typedef float4 DjkArray_float4_4[4];
typedef float4 DjkArray_float4_64[64];
uint2 djk_dimensions(RWTexture2D<float4> tex) { uint w,h; tex.GetDimensions(w,h); return uint2(w,h); }
void djk_store(RWTexture2D<float4> tex, int2 coord, float4 val) { tex[coord] = val; }
uint2 djk_dimensions(Texture2D<float4> tex, uint lod = 0) { uint w,h, levels; tex.GetDimensions(lod,w,h,levels); return uint2(w,h); }
float4 djk_load(Texture2D<float4> tex, int2 coord, int lod) { return tex.Load(int3(coord,lod)); }
uint3 djk_dimensions(Texture3D<float4> tex, uint lod = 0) { uint w,h,d, levels; tex.GetDimensions(lod,w,h,d,levels); return uint3(w,h,d); }
float4 djk_load(Texture3D<float4> tex, int3 coord, int lod) { return tex.Load(int4(coord,lod)); }

[[vk::binding(5, 2)]] [vk::image_format("rgba16f")] RWTexture2D<float4> hv_radiance;

struct NinjaVolumeParams {
    row_major float4x4 unjittered_inv_view_proj;
    row_major float4x4 prev_view_proj;
    row_major float4x4 view_proj;
    float4 jitter[4];
    uint4 grid;
    float4 grid_z;
    float4 view;
    float4 misc;
    uint4 frame;
};

[[vk::binding(0, 2)]] ConstantBuffer<NinjaVolumeParams> nv;

[[vk::binding(1, 2)]] Texture2D<float4> hv_depth;

float3 nv_world_ray(float2 uv) {

    let ndc = float4(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0);
    var far = mul(ndc, nv.unjittered_inv_view_proj);
    far = far / max(abs(far.w), 1.0e-6);
    return normalize(far.xyz - nv.view.xyz);
}

static const float NINJA_CM_PER_MAP_UNIT = 2.54;

float hv_max_distance() { return 30000.0 / NINJA_CM_PER_MAP_UNIT; }

float3 nv_forward() {
    return nv_world_ray(float2(0.5, 0.5));
}

static const float3 HV_EXTENT_CM = float3(3200.0, 1500.0, 3200.0);

static const float3 HV_HALF_EXTENT = HV_EXTENT_CM / (2.0 * NINJA_CM_PER_MAP_UNIT);

float3 hv_box_half_extent() { return HV_HALF_EXTENT; }

float2 fog_ray_box(float3 origin, float3 ray, float3 mins, float3 maxs) {
    var enter = 0.0;
    var leave = 1.0e30;
    for (var axis = 0u; axis < 3u; axis = axis + 1u) {
        let d = ray[axis];
        if (abs(d) < 1.0e-6) {
            if (origin[axis] < mins[axis] || origin[axis] > maxs[axis]) {
                return float2(1.0, 0.0);
            }
        } else {
            let t0 = (mins[axis] - origin[axis]) / d;
            let t1 = (maxs[axis] - origin[axis]) / d;
            enter = max(enter, min(t0, t1));
            leave = min(leave, max(t0, t1));
        }
    }
    return float2(enter, leave);
}

struct NinjaFogVolume {
    float4 base_width;
    float4 height_cover_time;
    float4 sky_rgb;
    uint4 preset;
    float4 ground_bounds;
    float4 sim_centre;
};

[[vk::binding(0, 1)]] ConstantBuffer<NinjaFogVolume> ninja_fog;

float3 hv_box_centre() { return ninja_fog.sim_centre.xyz; }

float3x3 hv_box_axes() {
    return float3x3(float3(1.0, 0.0, 0.0), float3(0.0, 1.0, 0.0), float3(0.0, 0.0, 1.0));
}

float3 hv_to_local(float3 world) {
    return mul(hv_box_axes(), (world - hv_box_centre()));
}

static const float3 HV_RESOLUTION = float3(512.0, 240.0, 512.0);

float3 hv_box_resolution() { return HV_RESOLUTION; }

static const float HV_CM_PER_MAP_UNIT = 2.54;

float hv_max_steps() { return 196.0; }

[[vk::binding(2, 2)]] Texture2D<float4> hv_blue_noise;

[[vk::binding(7, 1)]] Texture2D<float4> ninja_fog_ground;

float2 ninja_fog_ground_at(float3 world) {
    let base = ninja_fog.base_width.xyz;
    let cover = ninja_fog.height_cover_time.y;
    let uv = (float2(world.x, -world.z) - ninja_fog.ground_bounds.zw) / cover + 0.5;
    if (any(uv < float2(0.0)) || any(uv > float2(1.0))) {
        return float2(0.0);
    }

    let size = djk_dimensions(ninja_fog_ground);
    let grid = uv * float2(size);
    let cell = min(uint2(grid), size - 1u);
    let plane = djk_load(ninja_fog_ground, cell, 0);
    if (plane.z <= 0.0) {
        return float2(0.0);
    }
    let offset = (grid - float2(cell) - 0.5) * (cover / float2(size));
    let height = base.y + plane.w - dot(plane.xy, offset) / plane.z;
    return float2(height, 1.0);
}

static const float HV_HEIGHT_SUPPORT_CM = 0.01 * 1500.0 + (0.05 + 0.01) * 3200.0;

bool hv_support(float3 world, float pad) {
    let ground = ninja_fog_ground_at(world);
    return ground.y > 0.0
        && abs(world.y - ground.x) <= HV_HEIGHT_SUPPORT_CM / NINJA_CM_PER_MAP_UNIT + pad;
}

struct HvSample {
    float3 extinction;
    float3 emission;
    float3 albedo;
};
HvSample make_HvSample(float3 a0, float3 a1, float3 a2) { HvSample result; result.extinction = a0; result.emission = a1; result.albedo = a2; return result; }

struct LocalFogVolume {
    float4 mins;
    float4 maxs;
    float4 color_depth;
};

struct FroxelSettings {
    row_major float4x4 inv_view_proj;
    float4 camera_pos_time;
    float4 sun_direction_enabled;
    float4 sun_color_intensity;
    float4 fog_params;
    float4 fog_color_anisotropy;
    float4 rain_params;
    float4 rain_occlusion;
    float4 rain_wind;
    row_major float4x4 shadow_view_proj[4];
    float4 split_depths;
    float4 shadow_params;
    uint4 grid;
    uint4 local_fog_count;
    LocalFogVolume local_fogs[16];
};

[[vk::binding(0, 0)]] ConstantBuffer<FroxelSettings> settings;

struct NinjaFogSample {
    float extinction;
    float3 albedo;
    float3 emission;
};
NinjaFogSample make_NinjaFogSample(float a0, float3 a1, float3 a2) { NinjaFogSample result; result.extinction = a0; result.albedo = a1; result.emission = a2; return result; }

[[vk::binding(1, 1)]] Texture2D<float4> ninja_fog_vd;

[[vk::binding(5, 1)]] SamplerState ninja_fog_clamp;

NinjaFogSample ninja_mist_sample(float extinction, float3 albedo, float3 emission) {
    return make_NinjaFogSample(clamp(extinction, 0.0, 65000.0),
        clamp(albedo, float3(0.0), float3(1.0)),
        clamp(emission, float3(0.0), float3(65000.0)));
}

[[vk::binding(3, 1)]] Texture3D<float4> ninja_fog_noise1;

[[vk::binding(6, 1)]] SamplerState ninja_fog_wrap;

float ninja_mist_flow(float3 coord, float3 dx, float3 dy, float3 scale, float2 velocity, float strength, float speed, float time) {
    let root = sqrt(scale);
    let phase = frac(time * (speed * 0.7) * root);
    let next = frac(phase + float3(0.5));
    let displacement = -float3(velocity, 0.0) * root * (0.5 * 0.8 * strength);
    let a = ninja_fog_noise1.SampleGrad(ninja_fog_wrap, coord + displacement * (phase - 0.5), dx, dy).r;
    let b = ninja_fog_noise1.SampleGrad(ninja_fog_wrap, coord + displacement * (next - 0.5), dx, dy).r;
    return lerp(a, b, abs(phase.x * 2.0 - 1.0));
}

float ninja_fog_pow(float v, float p) {

    if (v <= 2.980233e-8) {
        return 0.0;
    }
    return pow(v, p);
}

[[vk::binding(8, 1)]] Texture2D<float4> ninja_mist_passive_density;

[[vk::binding(9, 1)]] Texture2D<float4> ninja_mist_passive_velocity;

NinjaFogSample ninja_mist_material(float3 world, float ground, float3 eye, float3 sun, float3 ddx, float3 ddy, bool hvol) {
    let axes = float3(1.0, -1.0, 1.0) * NINJA_CM_PER_MAP_UNIT;
    let p = mul(axes, world.xzy);
    let dx = mul(axes, ddx.xzy);
    let dy = mul(axes, ddy.xzy);
    let local = mul(axes, (world - ninja_fog.sim_centre.xyz).xzy);
    let height = (world.y - ground) * NINJA_CM_PER_MAP_UNIT;
    let time = ninja_fog.height_cover_time.z;
    let sky = ninja_fog.sky_rgb.xyz;
    let grey = float3((sky.r + sky.g + sky.b) / 3.0);

    if (hvol) {
        let extent = float3(3200.0, 3200.0, 1500.0);
        let uvw = local / extent + 0.5;
        let xy = clamp(10.0 * (float2(0.5) - abs(uvw.xy - 0.5)), float2(0.0), float2(1.0));
        let edge = min(xy.x, xy.y) * clamp(2.0 * (1.0 - uvw.z) * (1.0 - uvw.z), 0.0, 1.0);
        let vd = ninja_fog_vd.SampleLevel(ninja_fog_clamp, uvw.xy, 0.0);
        let z = height / extent.z - 0.01;
        let ratio = extent.z / extent.x;
        let soften = 0.02 / ratio;
        let extrusion = clamp((abs(z) - (0.05 / ratio) * vd.b) / soften + 0.5, 0.0, 1.0);
        let volume = 0.65 * vd.b * (1.0 - extrusion);
        if (volume <= 0.0 || edge <= 0.0) {
            return ninja_mist_sample(0.0, float3(0.8), float3(0.0));
        }
        let scale = float3(7.0, 7.0, 7.0 * ratio);
        let multiplier = scale / extent;
        let noise = ninja_mist_flow(p * multiplier + float3(-0.05 * time, 0.0, 0.0),
            dx * multiplier, dy * multiplier, scale, vd.rg,
            0.4 * lerp(1.0, clamp(vd.b, 0.0, 1.0), 0.5), 0.6, time);
        let raw_noise = 0.5 * ninja_fog_pow(noise, 15.0);
        let density = (volume - raw_noise) * edge;
        let ao = ninja_fog_pow(ninja_fog_pow(density, 0.75)
            * (1.0 - ninja_fog_pow(density, 1.4)), 0.95) - 0.5 * min(0.05, raw_noise);
        let ambient = float3(0.3, 0.238416, 0.223390);
        let gradient = clamp(1.0 - 0.5 * (0.085 - z) / 0.17, 0.0, 1.0);
        let emissive = ambient * lerp(2.0 * density, ao, 0.25) * gradient * lerp(grey, sky, 0.4);
        return ninja_mist_sample(density, float3(0.8), emissive);
    }

    let extent = 20000.0;
    let uv = p.xy * (3.0 / extent) + time * float2(0.015, -0.01);
    let du = dx.xy * (3.0 / extent);
    let dv = dy.xy * (3.0 / extent);
    let d = ninja_mist_passive_density.SampleGrad(ninja_fog_wrap, uv, du, dv).r;
    let vx = ninja_mist_passive_velocity.SampleGrad(ninja_fog_wrap, uv, du, dv).rg;
    let z = height / extent - 0.001;
    let volume = ninja_fog_pow(d, 0.4) * 16.0
        * (1.0 - clamp((abs(z) - 0.2 * d) / 0.01 + 0.5, 0.0, 1.0));
    let scale = float3(8.0, 8.0, 0.8);
    let multiplier = scale / extent;
    let noise = ninja_mist_flow(p * multiplier + time * float3(0.15, 0.0, -0.02),
        dx * multiplier, dy * multiplier, scale, vx,
        0.2 * lerp(1.0, clamp(d, 0.0, 1.0), -1.0), 0.2, time);
    let raw_noise = 0.6 * (ninja_fog_pow(noise, -4.0) - 1.4);
    let xy = clamp(10.0 * (float2(0.5) - abs(local.xy / extent)), float2(0.0), float2(1.0));
    let distance_cm = distance(world, eye) * NINJA_CM_PER_MAP_UNIT;
    let camera_fade = clamp((distance_cm - 1000.0) / 1500.0, 0.0, 1.0);
    let density = lerp(-2.0, volume - raw_noise, min(xy.x, xy.y)) * camera_fade;
    let gradient = clamp(1.0 - (0.105 - z) / 0.21, 0.0, 1.0);
    let sx = ninja_mist_passive_density.SampleGrad(ninja_fog_wrap, uv + float2(0.005, 0.0), du, dv).r;
    let sy = ninja_mist_passive_density.SampleGrad(ninja_fog_wrap, uv + float2(0.0, 0.005), du, dv).r;
    let normal = float3(10.0 * float2(d - sx, d - sy), 1.0);
    let light = sun.xzy * float3(1.0, -1.0, 1.0);
    let albedo = float3(0.609375, 0.549160, 0.472054) * ninja_fog_pow(volume, 0.25) * gradient
        + float3(dot(normal, light));
    let emissive = 2.0 * float3(0.185350, 0.266661, 0.300000) * density * gradient * lerp(grey, sky, 0.5);
    return ninja_mist_sample(density, albedo, emissive);
}

HvSample hv_sample(float3 world, float3 eye, float3 ray_dx, float3 ray_dy) {
    let ground = ninja_fog_ground_at(world);
    let sun = -settings.sun_direction_enabled.xyz;
    let djk_sample = ninja_mist_material(world, ground.x, eye, sun, ray_dx, ray_dy, true);
    return make_HvSample(float3(djk_sample.extinction), djk_sample.emission, djk_sample.albedo);
}

[[vk::binding(4, 2)]] Texture3D<float4> hv_cache;

[[vk::binding(6, 2)]] SamplerState hv_cache_sampler;

static const float HV_ISOTROPIC_PHASE = 1.0 / (4.0 * 3.141592653589793);

groupshared DjkArray_float4_64 hv_tile;

[[vk::binding(7, 2)]] Texture2D<float4> hv_history;

static const float HV_HISTORY_WEIGHT = 0.9;

[shader("compute")]
[numthreads(8, 8, 1)]
void hv_render(uint3 gid : SV_DispatchThreadID, uint3 lid : SV_GroupThreadID) {
    let size = djk_dimensions(hv_radiance);

    let inside = all(gid.xy < size);
    let pixel = min(gid.xy, size - 1u) * nv.frame.y;
    let uv = (float2(pixel) + 0.5) / nv.misc.xy;
    let depth_size = djk_dimensions(hv_depth);
    let depth_pixel = min(uint2(uv * float2(depth_size)), depth_size - 1u);
    let ray = nv_world_ray(uv);
    let eye = nv.view.xyz;
    let radial = djk_load(hv_depth, depth_pixel, 0).x;
    let limit = min(radial, hv_max_distance() / dot(ray, nv_forward()));

    let half = hv_box_half_extent();
    let bounds = fog_ray_box(hv_to_local(eye), mul(hv_box_axes(), ray), -half, half);
    let entry = max(bounds.x, 0.0);
    let end = min(bounds.y, limit);
    var radiance = float3(0.0);
    var transmittance = float3(1.0);

    var depth_sum = 0.0;
    var depth_weight = 0.0;
    if (inside && end > entry) {

        let local_ray = mul(hv_box_axes(), ray);
        let candidates = half / (hv_box_resolution() * max(abs(local_ray), float3(1.0e-8)));
        var step = max(min(candidates.x, min(candidates.y, candidates.z)), 0.01 / HV_CM_PER_MAP_UNIT);
        let diagonal = length(2.0 * half);
        if (uint(diagonal / step) > uint(hv_max_steps())) {
            step = diagonal / hv_max_steps();
        }

        step *= float(max(nv.frame.w, 1u));
        let span = end - entry;
        let count = max(uint(ceil(span / step)), 1u);
        let blue_coord = uint2(pixel.x & 127u, (nv.frame.x & 7u) * 128u + (pixel.y & 127u));
        let jitter = djk_load(hv_blue_noise, blue_coord, 0).r;
        let ray_dx = nv_world_ray(uv + float2(1.0 / nv.misc.x, 0.0)) - ray;
        let ray_dy = nv_world_ray(uv + float2(0.0, 1.0 / nv.misc.y)) - ray;
        for (var i = 0u; i < count; i++) {
            let hit = entry + step * (jitter + float(i));
            let world = eye + ray * hit;
            if (!hv_support(world, 0.0)) {
                continue;
            }
            let djk_sample = hv_sample(world, eye, ray_dx * hit, ray_dy * hit);
            let local_uv = 0.5 * hv_to_local(world) / half + 0.5;
            let light = hv_cache.SampleLevel(hv_cache_sampler, local_uv, 0.0).rgb;

            let step_cm = select(i == count - 1u, span - step * float(i), step) * HV_CM_PER_MAP_UNIT;
            radiance += (djk_sample.emission + light * djk_sample.albedo * djk_sample.extinction * HV_ISOTROPIC_PHASE)
                * (step_cm * transmittance);
            let absorbed = dot(transmittance * (float3(1.0) - exp(-djk_sample.extinction * step_cm)),
                float3(0.212639, 0.715169, 0.0721923));
            depth_sum += hit * absorbed;
            depth_weight += absorbed;
            transmittance *= exp(-djk_sample.extinction * step_cm);
            if (all(transmittance < float3(1.0e-7))) {
                transmittance = float3(0.0);
                break;
            }
        }
    }

    let luminance = dot(transmittance, float3(0.212639, 0.715169, 0.0721923));
    var result = float4(radiance, luminance);

    if ((nv.frame.z & 1u) != 0u) {
        let local = lid.y * 8u + lid.x;
        hv_tile[local] = result;
        GroupMemoryBarrierWithGroupSync();
        if (inside && (nv.frame.z & 2u) != 0u) {

            var low = result;
            var high = result;
            for (var dy = -1; dy <= 1; dy++) {
                for (var dx = -1; dx <= 1; dx++) {
                    let x = clamp(int(lid.x) + dx, 0, 7);
                    let y = clamp(int(lid.y) + dy, 0, 7);

                    if (any(uint2(gid.xy) - lid.xy + uint2(uint(x), uint(y)) >= size)) {
                        continue;
                    }
                    let neighbour = hv_tile[uint(y) * 8u + uint(x)];
                    low = min(low, neighbour);
                    high = max(high, neighbour);
                }
            }
            let history_distance = select(depth_weight > 1.0e-4, depth_sum / depth_weight, min(limit, end));
            let previous = mul(float4(eye + ray * max(history_distance, 0.0), 1.0), nv.prev_view_proj);
            if (previous.w > 0.0) {
                let previous_uv = previous.xy / previous.w * float2(0.5, -0.5) + 0.5;
                if (all(previous_uv >= float2(0.0)) && all(previous_uv <= float2(1.0))) {
                    let history = hv_history.SampleLevel(hv_cache_sampler, previous_uv, 0.0);
                    result = lerp(result, clamp(history, low, high), HV_HISTORY_WEIGHT);
                }
            }
        }
    }
    if (inside) {
        djk_store(hv_radiance, gid.xy, result);
    }
}
