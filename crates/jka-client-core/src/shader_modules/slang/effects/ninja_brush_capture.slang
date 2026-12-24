// Ninja flame brush capture
// DJK_ROW_MAJOR
#include "full_compat.slang"
uint2 textureDimensions(RWTexture2D<float4> tex) { uint w, h; tex.GetDimensions(w, h); return uint2(w, h); }
void textureStore(RWTexture2D<float4> tex, int2 p, float4 v) { tex[p] = v; }
void textureStore(RWTexture2D<float> tex, int2 p, float4 v) { tex[p] = v.x; }
void textureStore(RWTexture2D<float2> tex, int2 p, float4 v) { tex[p] = v.xy; }
void textureStore(RWTexture2D<uint> tex, int2 p, uint4 v) { tex[p] = v.x; }
void textureStore(RWTexture2D<uint4> tex, int2 p, uint4 v) { tex[p] = v; }
void textureStore(RWTexture3D<float4> tex, int3 p, float4 v) { tex[p] = v; }
void textureStore(RWTexture3D<float> tex, int3 p, float4 v) { tex[p] = v.x; }
void textureStore(RWTexture3D<float2> tex, int3 p, float4 v) { tex[p] = v.xy; }
void textureStore(RWTexture3D<uint> tex, int3 p, uint4 v) { tex[p] = v.x; }
void textureStore(RWTexture3D<uint4> tex, int3 p, uint4 v) { tex[p] = v; }
void textureStore(RWTexture2DArray<float4> tex, int2 p, int layer, float4 v) { tex[int3(p, layer)] = v; }
void textureStore(RWTexture2DArray<float> tex, int2 p, int layer, float4 v) { tex[int3(p, layer)] = v.x; }
void textureStore(RWTexture2DArray<uint> tex, int2 p, int layer, uint4 v) { tex[int3(p, layer)] = v.x; }
void textureStore(RWTexture2DArray<uint4> tex, int2 p, int layer, uint4 v) { tex[int3(p, layer)] = v; }

struct CaptureParams {
    float4 centre;
    float4 right;
    float4 up;
    uint4 size;
};

[[vk::binding(0, 0)]] ConstantBuffer<CaptureParams> capture : register(b0, space0);

[[vk::binding(1, 0)]] StructuredBuffer<float4> capture_brushes : register(t1, space0);

uint djk_length_capture_brushes() { uint n, stride; capture_brushes.GetDimensions(n,stride); return n; }

[[vk::binding(2, 0)]] [[vk::image_format("rgba16f")]] RWTexture2D<float4> capture_out : register(u2, space0);


[shader("compute")]
[numthreads(8, 8, 1)]
void capture_main(uint3 id : SV_DispatchThreadID) {
let columns = capture.size.x;
    let rows = capture.size.y;
    if ((id.x >= columns || id.y >= rows)) { return; }
    let u = (float(id.x) + 0.5) / float(columns);
    let v = (float(id.y) + 0.5) / float(rows);
    let width = capture.right.w;
    let height = capture.up.w;
    let djk_point = capture.centre.xyz + capture.up.xyz * (height * 0.5 - v * height)
        + capture.right.xyz * (u * width - width * 0.5);
    
    
    let edge_width = capture.centre.w;
    let edge_scale = 1.0 / max(edge_width, 0.001);
    let axis = max(abs(2.0 * edge_scale * u - edge_scale), abs(2.0 * edge_scale * v - edge_scale));
    let raw_edge = clamp(edge_scale - 0.01 - axis, 0.0, 1.0);
    let edge = djk_select(pow(raw_edge, 0.1), djk_select(0.0, 1.0, raw_edge >= 1.0), edge_width <= 0.05);
    var alpha = 0.0;
    for (var b = 0u; b < capture.size.z; b++) {
        let low = capture_brushes[2u * b];
        let high = capture_brushes[2u * b + 1u];
        if ((any(djk_point < low.xyz) || any(djk_point > high.xyz))) { continue; }
        let first = asuint(low.w);
        let count = asuint(high.w);
        
        
        var nearest = -1e30;
        for (var i = 0u; i < count; i++) {
            let plane = capture_brushes[first + i];
            nearest = max(nearest, dot(plane.xyz, djk_point) - plane.w);
        }
        if ((nearest < 0.0)) { alpha = max(alpha, min(-nearest * edge, 65504.0)); }
    }
    textureStore(capture_out, int2(id.xy), float4(0.0, 0.0, 0.0, alpha));
}
