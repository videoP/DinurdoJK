// Light on the cheap ground fog: the lightmap of the floor under it. The lightmapped
// floors around the player are drawn from above, then softened, since fog spreads light.
// Where a floor has no lightmap the map's light grid stands in.

struct FloorView {
    float4 window; // xy render-space x/z corner, z side, w base height (map units)
};

[[vk::binding(0, 0)]] ConstantBuffer<FloorView> floor_view;
[[vk::binding(1, 0)]] Texture2D<float4> fog_ground;  // r height over the base; repeats every window
[[vk::binding(2, 0)]] Texture2D<float4> light_input; // the lightmap page, then the drawn floors
[[vk::binding(3, 0)]] Texture2D<float4> light_grid;  // rgb display-space light times a; repeats every window
[[vk::binding(4, 0)]] SamplerState light_clamp;
[[vk::binding(5, 0)]] SamplerState light_repeat;

// A surface this far (map units) from the fog's ground is another floor.
static const float SAME_FLOOR = 20.0;

struct FloorOut {
    float4 position : SV_Position;
    [[vk::location(0)]] float3 world : TEXCOORD0;
    [[vk::location(1)]] float2 lightmap_uv : TEXCOORD1;
};

[shader("vertex")]
FloorOut floor_light_vs([[vk::location(0)]] float3 position : TEXCOORD0, [[vk::location(1)]] float2 lightmap_uv : TEXCOORD1) {
    FloorOut o;
    float2 uv = (position.xz - floor_view.window.xy) / floor_view.window.z;
    o.position = float4(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.5, 1.0);
    o.world = position;
    o.lightmap_uv = lightmap_uv;
    return o;
}

[shader("fragment")]
float4 floor_light_fs(FloorOut input) : SV_Target0 {
    uint width, height;
    fog_ground.GetDimensions(width, height);
    int2 cell = int2(floor(input.world.xz / floor_view.window.z * float(width)));
    float ground = fog_ground.Load(int3(cell & int(width - 1u), 0)).r;
    if (abs(input.world.y - floor_view.window.w - ground) > SAME_FLOOR) { discard; }
    return float4(light_input.SampleLevel(light_clamp, input.lightmap_uv, 0.0).rgb, 1.0);
}

struct SoftOut {
    float4 position : SV_Position;
    [[vk::location(0)]] float2 uv : TEXCOORD0;
};

[shader("vertex")]
SoftOut floor_soft_vs(uint vertex_index : SV_VulkanVertexID) {
    SoftOut o;
    o.uv = float2(float((vertex_index << 1u) & 2u), float(vertex_index & 2u));
    o.position = float4(o.uv.x * 2.0 - 1.0, 1.0 - o.uv.y * 2.0, 0.0, 1.0);
    return o;
}

// rgb linear light times a, a how much of it is known.
[shader("fragment")]
float4 floor_soft_fs(SoftOut input) : SV_Target0 {
    uint width, height;
    light_input.GetDimensions(width, height);
    float2 px = 1.5 / float2(float(width), float(height));
    float4 sum = float4(0.0);
    float total = 0.0;
    for (int i = 0; i < 25; i++) {
        float2 at = float2(float(i % 5 - 2), float(i / 5 - 2));
        float weight = exp(-0.35 * dot(at, at));
        sum += light_input.SampleLevel(light_clamp, input.uv + at * px, 0.0) * weight;
        total += weight;
    }
    float known = saturate(sum.a / total * 4.0);
    float3 mapped = sum.rgb / max(sum.a, 1.0e-4);
    float2 metric = floor_view.window.xy / floor_view.window.z + input.uv;
    float4 grid = light_grid.SampleLevel(light_repeat, metric, 0.0);
    // The grid's light is kept as shown on screen.
    float3 around = pow(max(grid.rgb / max(grid.a, 1.0e-3), float3(0.0)), float3(2.2));
    float rest = saturate(grid.a) * (1.0 - known);
    return float4(mapped * known + around * rest, known + rest);
}
