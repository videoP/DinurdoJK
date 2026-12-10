// WP06: port of world_flare_occlusion_msaa.wgsl, including referenced named WGSL sections.
// Live on Vulkan. Keep in step with world_flare_occlusion.wgsl (MSAA), the other-backend path.
struct FlareCamera {
    column_major float4x4 view_proj;
    float4 right;
    float4 up;
    float4 eye;
    float4 viewport_time;
    uint4 frame;
};
struct Flare {
    float4 origin_radius;
    float4 color;
    float4 normal;
    float4 fog;
};
struct FlareState {
    uint visible;
    uint last_frame;
    float fade_start;
    float pad;
};
[[vk::binding(0, 0)]] ConstantBuffer<FlareCamera> camera : register(b0, space0);
[[vk::binding(1, 0)]] StructuredBuffer<Flare> flares : register(t1, space0);
[[vk::binding(2, 0)]] Texture2DMS<float> scene_depth : register(t2, space0);
[[vk::binding(3, 0)]] RWStructuredBuffer<FlareState> states : register(u3, space0);

#ifndef DJK_MSAA_SAMPLES
#define DJK_MSAA_SAMPLES 4
#endif
float nearest_depth(int2 pixel) {
    float d = 0.0;
    for (int i = 0; i < DJK_MSAA_SAMPLES; ++i)
        d = max(d, scene_depth.Load(pixel, i));
    return d;
}

[shader("compute")]
[numthreads(64,1,1)]
void cs_main(uint3 index : SV_DispatchThreadID) {
    let i = index.x;
    if (i >= camera.frame.y) { return; }
    let flare = flares[i];
    let id = uint(flare.normal.w);
    let projected = mul(camera.view_proj, float4(flare.origin_radius.xyz + flare.normal.xyz * 3.0, 1.0));
    var passes = false;
    if (projected.w > 0.0) {
        let ndc = projected.xyz / projected.w;
        if (abs(ndc.x) <= 1.0 && abs(ndc.y) <= 1.0 && ndc.z >= 0.0 && ndc.z <= 1.0) {
            let coord = float2((ndc.x * 0.5 + 0.5) * camera.viewport_time.x,
                                    (0.5 - ndc.y * 0.5) * camera.viewport_time.y);
            let size = int2(camera.viewport_time.xy);
            let pixel = clamp(int2(coord), int2(0), size - int2(1));

            passes = ndc.z >= nearest_depth(pixel) - 0.000015;
        }
    }
    let prior = states[id];
    if (passes) {
        if (prior.visible == 0u || prior.last_frame != camera.frame.x - 1u) {
            states[id].fade_start = camera.viewport_time.z;
        }
        states[id].visible = 1u;
    } else {

        states[id].visible = 0u;
    }
    states[id].last_frame = camera.frame.x;
}
