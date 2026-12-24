// receivers. Ported from WGSL; edit this file.
// DJK_ROW_MAJOR
#include "full_compat.slang"

struct Params {
    float4x4 inverse_vp;
    uint2 size;
    uint dispatch_width;
    uint stride;
};

struct Receiver {
    float4 position;
    float4 normal;
};

Receiver djk_make_Receiver(float4 v_position, float4 v_normal) { Receiver r = (Receiver)0; r.position = v_position; r.normal = v_normal; return r; }

[[vk::binding(0, 0)]] ConstantBuffer<Params> params : register(b0, space0);

[[vk::binding(1, 0)]] Texture2D<float> depth : register(t1, space0);

[[vk::binding(2, 0)]] Texture2D<float4> normals : register(t2, space0);

[[vk::binding(3, 0)]] RWStructuredBuffer<Receiver> receivers : register(u3, space0);

uint djk_length_receivers() { uint n, stride; receivers.GetDimensions(n,stride); return n; }

float3 decode_oct(float2 e);


float3 decode_oct(float2 e) {
var n = float3(e,1.0-abs(e.x)-abs(e.y));
    let t = max(-n.z,0.0);
    n.x += djk_select(t,-t,n.x>=0.0);
    n.y += djk_select(t,-t,n.y>=0.0);
    return normalize(n);
}


[shader("compute")]
[numthreads(64, 1, 1)]
void reconstruct(uint3 id : SV_DispatchThreadID) {
let i = id.x + id.y*params.dispatch_width;
    let grid=(params.size+uint2(params.stride-1u))/params.stride;
    if ((i>=grid.x*grid.y)) { return; }
    
    let pixel = uint2(i%grid.x,i/grid.x)*params.stride;
    if ((any(textureDimensions(depth)!=params.size) || any(textureDimensions(normals,0)!=params.size))) {
        receivers[i]=djk_make_Receiver(float4(0),float4(0)); return;
    }
    let d = textureLoad(depth,int2(pixel),0);
    let e = textureLoad(normals,int2(pixel),0).xy;
    if ((!(d>0.0 && d<=1.0 && all(abs(e)<=float2(1.0))))) {
        receivers[i]=djk_make_Receiver(float4(0),float4(0)); return;
    }
    let uv = (float2(pixel)+0.5)/float2(params.size);
    let h = mul(float4(2.0*uv.x-1.0,1.0-2.0*uv.y,d,1.0), params.inverse_vp);
    if ((!(abs(h.w)>1e-12))) { receivers[i]=djk_make_Receiver(float4(0),float4(0)); return; }
    receivers[i]=djk_make_Receiver(float4(h.xyz/h.w,1.0),float4(decode_oct(e),0.0));
}
