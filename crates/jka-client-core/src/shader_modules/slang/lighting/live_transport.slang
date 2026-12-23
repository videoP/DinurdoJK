// Precomputed light transport for the live world lane: the passes that only
// sum stored form factors. See live_transport_trace.slang for the data.
struct TlParams {
    uint4 range;    // first item, item count, links per item, iteration
    uint4 info;     // y patch count, z radiosity half to read
    float4 settings; // z output scale
    float4 sun;     // solve: sun irradiance
};
struct TlReceiver { float4 position_layer; float4 normal_xy; };
[[vk::binding(0, 0)]] ConstantBuffer<TlParams> tl : register(b0, space0);
[[vk::binding(1, 0)]] StructuredBuffer<uint> links : register(t1, space0);
[[vk::binding(2, 0)]] StructuredBuffer<TlReceiver> receivers : register(t2, space0);
[[vk::binding(3, 0)]] RWStructuredBuffer<uint2> radiosity : register(u3, space0);
[[vk::binding(4, 0)]] [[vk::image_format("rgba16f")]] RWTexture2DArray<float4> page_out : register(u4, space0);
[[vk::binding(5, 0)]] [[vk::image_format("rgba16f")]] RWTexture3D<float4> volume_out : register(u5, space0);
[[vk::binding(6, 0)]] StructuredBuffer<float4> light : register(t6, space0);

// Irradiance / pi of one item; w 0 when nothing is linked.
float4 gather(uint item) {
    uint half_start = tl.info.z * (tl.info.y + 32u);
    uint base = item * tl.range.z;
    float3 sum = float3(0.0, 0.0, 0.0);
    uint count = 0u;
    for (; count < tl.range.z; count++) {
        uint link = links[base + count];
        if (link == 0u) break;
        uint2 word = radiosity[half_start + (link >> 14u)];
        sum += float3(f16tof32(word.x & 65535u), f16tof32(word.x >> 16u), f16tof32(word.y)) * float(link & 16383u);
    }
    return float4(sum * (1.0 / 16383.0), count != 0u ? 1.0 : 0.0);
}

// One bounce between patches. Iteration 0 only has the direct light.
[shader("compute")]
[numthreads(64, 1, 1)]
void tl_solve(uint3 id : SV_DispatchThreadID) {
    if (id.x >= tl.range.y) return;
    uint node = tl.range.x + id.x;
    uint nodes = tl.info.y;
    float3 value = tl.sun.rgb * light[node].x + light[nodes + node].rgb;
    if (tl.range.w != 0u) value += gather(node).rgb;
    value = clamp(value * light[2u * nodes + node].rgb, float3(0.0, 0.0, 0.0), float3(65504.0, 65504.0, 65504.0));
    radiosity[(1u - tl.info.z) * (nodes + 32u) + node] =
        uint2(f32tof16(value.r) | (f32tof16(value.g) << 16u), f32tof16(value.b));
}

float4 receiver_value(uint item) {
    float4 value = gather(item);
    return float4(min(value.rgb * tl.settings.z, float3(65504.0, 65504.0, 65504.0)), value.a);
}
int3 receiver_texel(uint item) {
    TlReceiver receiver = receivers[item];
    uint xy = asuint(receiver.normal_xy.w);
    return int3(int(xy & 65535u), int(xy >> 16u), int(asuint(receiver.position_layer.w)));
}
[shader("compute")]
[numthreads(64, 1, 1)]
void tl_gather_page(uint3 id : SV_DispatchThreadID) {
    if (id.x >= tl.range.y) return;
    uint item = tl.range.x + id.x;
    page_out[receiver_texel(item)] = receiver_value(item);
}
[shader("compute")]
[numthreads(64, 1, 1)]
void tl_gather_volume(uint3 id : SV_DispatchThreadID) {
    if (id.x >= tl.range.y) return;
    uint item = tl.range.x + id.x;
    volume_out[receiver_texel(item)] = receiver_value(item);
}
