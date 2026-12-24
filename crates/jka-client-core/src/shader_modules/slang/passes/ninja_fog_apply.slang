// Ninja fog composite and snow haze. The renderer prepends NINJA_DEPTH_MSAA for a multisampled scene depth.
// DJK_ROW_MAJOR
#include "full_compat.slang"
struct NinjaVolumeParams {
    float4x4 unjittered_inv_view_proj;
    float4x4 prev_view_proj;
    float4x4 view_proj;
    float4 jitter[4];
    uint4 grid;
    float4 grid_z;
    float4 view;
    float4 misc;
    uint4 frame;
};
struct NinjaVolumeApply {
    float4 grid;
    float4 fog_parameters;
    float4 fog_parameters2;
    float4 fog_parameters3;
    float4 fog_color;
};
struct NinjaApplyOut {
    float4 position : SV_Position;
    [[vk::location(0)]] float2 uv : TEXCOORD0;
};
struct SnowHazeLight {
    float4 sky_min;
    float4 sky_inv_size;
    float4 ambient;
    float4 sun;
    float4 direction;
};
#ifdef NINJA_DEPTH_MSAA
[[vk::binding(3, 0)]] Texture2DMS<float> ninja_fog_scene_depth : register(t3, space0);
float textureLoad(Texture2DMS<float> tex, int2 p, int index) { return tex.Load(p, index); }
uint2 textureDimensions(Texture2DMS<float> tex) { uint w, h, samples; tex.GetDimensions(w, h, samples); return uint2(w, h); }
uint textureNumSamples(Texture2DMS<float> tex) { uint w, h, samples; tex.GetDimensions(w, h, samples); return samples; }
#else
[[vk::binding(3, 0)]] Texture2D<float> ninja_fog_scene_depth : register(t3, space0);
#endif
[[vk::binding(0, 0)]] ConstantBuffer<NinjaVolumeParams> nv : register(b0, space0);
[[vk::binding(1, 0)]] Texture3D<float4> nv_integrated : register(t1, space0);
[[vk::binding(2, 0)]] SamplerState nv_integrated_sampler : register(s2, space0);
[[vk::binding(4, 0)]] ConstantBuffer<NinjaVolumeApply> nv_apply : register(b4, space0);
[[vk::binding(5, 0)]] Texture3D<float4> snow_open_sky : register(t5, space0);
[[vk::binding(6, 0)]] ConstantBuffer<SnowHazeLight> haze : register(b6, space0);
[[vk::binding(7, 0)]] SamplerState snow_open_sky_sampler : register(s7, space0);
static const int SNOW_HAZE_STEPS = 8;
float3 nv_world_ray(float2 uv);
float3 nv_forward();
float nv_normalized_zslice(float scene_depth);
float ninja_fog_device_depth(int2 pixel);
float nv_line_integral_shared(float falloff, float ray_direction_z, float ray_origin_terms);
float4 nv_exponential_height_fog(float3 camera_to_receiver_in, float exclude_distance_in);
float snow_open_air(float3 origin, float3 ray, float span);
float3 nv_world_ray(float2 uv) {
let ndc = float4(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0);
    var far = mul(ndc, nv.unjittered_inv_view_proj);
    far = far / max(abs(far.w), 1.0e-6);
    return normalize(far.xyz - nv.view.xyz);
}
float3 nv_forward() {
return nv_world_ray(float2(0.5, 0.5));
}
float nv_normalized_zslice(float scene_depth) {
return log2(scene_depth * nv.grid_z.x + nv.grid_z.y) * nv.grid_z.z / float(nv.grid.z);
}
#ifdef NINJA_DEPTH_MSAA
float ninja_fog_device_depth(int2 pixel) {
var nearest = 0.0;
    let sample_count = textureNumSamples(ninja_fog_scene_depth);
    for (var djk_sample = 0u; djk_sample < sample_count; djk_sample += 1u) {
        nearest = max(nearest, textureLoad(ninja_fog_scene_depth, pixel, int(djk_sample)));
    }
    return nearest;
}
#else
float ninja_fog_device_depth(int2 pixel) {
return textureLoad(ninja_fog_scene_depth, pixel, 0);
}
#endif
float nv_line_integral_shared(float falloff, float ray_direction_z, float ray_origin_terms) {
let f = max(-127.0, falloff * ray_direction_z);
    let line_integral = (1.0 - exp2(-f)) / f;
    let taylor = log(2.0) - (0.5 * log(2.0) * log(2.0)) * f;
    return ray_origin_terms * djk_select(taylor, line_integral, abs(f) > 0.01);
}
float4 nv_exponential_height_fog(float3 camera_to_receiver_in, float exclude_distance_in) {
let p = nv_apply.fog_parameters;
    let p2 = nv_apply.fog_parameters2;
    let p3 = nv_apply.fog_parameters3;
    let camera_height = nv.view.y;
    let observer_height = min(camera_height, p.z);
    var camera_to_receiver = camera_to_receiver_in;
    camera_to_receiver.y += camera_height - observer_height;
    let length_sqr = dot(camera_to_receiver, camera_to_receiver);
    let length_inv = rsqrt(max(length_sqr, 0.00000001));
    let receiver_length = length_sqr * length_inv;
    var ray_origin_terms = p.x;
    var ray_origin_terms_second = p2.x;
    var ray_length = receiver_length;
    var ray_direction_z = camera_to_receiver.y;
    let exclude_distance = max(exclude_distance_in, p.w);
    if ((exclude_distance > 0.0)) {
        let exclude_time = exclude_distance * length_inv;
        let camera_to_exclusion_z = exclude_time * camera_to_receiver.y;
        let exclusion_z = observer_height + camera_to_exclusion_z;
        ray_length = (1.0 - exclude_time) * receiver_length;
        ray_direction_z = camera_to_receiver.y - camera_to_exclusion_z;
        let exponent = max(-127.0, p.y * (exclusion_z - p3.y));
        ray_origin_terms = p3.x * exp2(-exponent);
        let exponent_second = max(-127.0, p2.y * (exclusion_z - p2.w));
        ray_origin_terms_second = p2.z * exp2(-exponent_second);
    }
    let shared_integral = nv_line_integral_shared(p.y, ray_direction_z, ray_origin_terms)
        + nv_line_integral_shared(p2.y, ray_direction_z, ray_origin_terms_second);
    var fog_factor = max(clamp(exp2(-shared_integral * ray_length), 0.0, 1.0), nv_apply.fog_color.w);
    if ((p3.w > 0.0 && receiver_length > p3.w)) {
        fog_factor = 1.0;
    }
    return float4(nv_apply.fog_color.rgb * (1.0 - fog_factor), fog_factor);
}
[shader("vertex")]
NinjaApplyOut ninja_apply_vs(uint index : SV_VulkanVertexID) {
let uv = float2(float((index << 1u) & 2u), float(index & 2u));
    NinjaApplyOut djk_out = (NinjaApplyOut)0;
    djk_out.position = float4(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0);
    djk_out.uv = uv;
    return djk_out;
}
[shader("fragment")]
float4 ninja_apply_fs(NinjaApplyOut input) : SV_Target0 {
let uv = input.uv;
    let dims = textureDimensions(ninja_fog_scene_depth);
    let pixel = int2(clamp(uv, float2(0.0), float2(0.999999)) * float2(dims));
    let device_depth = ninja_fog_device_depth(pixel);
    var scene_depth = 1.0e7;
    if ((device_depth > 0.0)) {
        let clip = float4(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, device_depth, 1.0);
        let world = mul(clip, nv.unjittered_inv_view_proj);
        if ((world.w > 0.0)) {
            scene_depth = dot(world.xyz / world.w - nv.view.xyz, nv_forward());
        }
    }
    let viewport = nv.misc.xy;
    let resource_size = float2(nv.grid.xy) * nv_apply.grid.x;
    let uv_max = (float2(nv.grid.xy) - 0.5) / float2(nv.grid.xy);
    let volume_uv = float3(
        min(uv * viewport / resource_size, uv_max),
        nv_normalized_zslice(scene_depth)
    );
    let lookup = textureSampleLevel(nv_integrated, nv_integrated_sampler, volume_uv, 0.0);
    if ((nv_apply.grid.y > 0.5)) {
        let ray = nv_world_ray(uv);
        let forward = nv_forward();
        let camera_to_receiver = ray * (scene_depth / max(dot(ray, forward), 1.0e-4));
        let cos_angle = dot(normalize(camera_to_receiver), forward);
        let exclude_distance = djk_select(0.0, nv.view.w / cos_angle, cos_angle > 1.1920929e-7);
        let height_fog = nv_exponential_height_fog(camera_to_receiver, exclude_distance);
        return float4(lookup.rgb + height_fog.rgb * lookup.a, lookup.a * height_fog.a);
    }
    return float4(lookup.rgb, lookup.a);
}
float snow_open_air(float3 origin, float3 ray, float span) {
if ((haze.sky_min.w <= 0.0)) {
        return 1.0;
    }
    var open = 0.0;
    var near = 0.0;
    for (var i = 1; i <= SNOW_HAZE_STEPS; i++) {
        let share = float(i) / float(SNOW_HAZE_STEPS);
        let far = share * share;
        let world = origin + ray * (span * 0.5 * (near + far));
        let uvw = (world - haze.sky_min.xyz) * haze.sky_inv_size.xyz;
        var air = 1.0;
        if ((all(uvw.xz > float2(0.0)) && all(uvw.xz < float2(1.0)))) {
            let lod = log2(max(span * (far - near) / haze.sky_min.w, 1.0));
            air = textureSampleLevel(snow_open_sky, snow_open_sky_sampler, uvw.xzy, lod).x;
        }
        open += air * (far - near);
        near = far;
    }
    return open;
}
[shader("fragment")]
float4 snow_haze_fs(NinjaApplyOut input) : SV_Target0 {
let uv = input.uv;
    let dims = int2(textureDimensions(ninja_fog_scene_depth));
    let depth = ninja_fog_device_depth(clamp(int2(uv * float2(dims)), int2(0), dims - 1));
    let ray = nv_world_ray(uv);
    let limit = nv.view.w / max(dot(ray, nv_forward()), 1.0e-4);
    var distance_to_scene = 1.0e7;
    if ((depth > 0.0)) {
        let djk_point = mul(float4(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, depth, 1.0), nv.unjittered_inv_view_proj);
        if ((djk_point.w > 0.0)) {
            distance_to_scene = length(djk_point.xyz / djk_point.w - nv.view.xyz);
        }
    }
    let span = min(distance_to_scene, limit);
    let exposed = snow_open_air(nv.view.xyz, ray, span);
    if ((exposed < 0.002 && distance_to_scene <= limit)) {
        return float4(0.0, 0.0, 0.0, 1.0);
    }
    let p = nv_apply.fog_parameters;
    let p2 = nv_apply.fog_parameters2;
    let dy = ray.y * span;
    let integral = nv_line_integral_shared(p.y, dy, p.x) + nv_line_integral_shared(p2.y, dy, p2.x);
    let transmission = djk_select(1.0, exp(-integral * (0.5 / log(2.0)) * span * exposed), exposed > 0.0);
    let g = nv.misc.w;
    let phase = (1.0 - g * g) / pow(max(1.0 + g * g - 2.0 * g * dot(ray, -haze.direction.xyz), 0.0001), 1.5);
    let light = haze.ambient.rgb + haze.sun.rgb * phase;
    var result = float4(light * (1.0 - transmission), transmission);
    if ((distance_to_scene > limit)) {
        let far = nv_exponential_height_fog(ray * distance_to_scene, limit);
        result = float4(result.rgb + far.rgb * transmission, transmission * far.a);
    }
    return result;
}
