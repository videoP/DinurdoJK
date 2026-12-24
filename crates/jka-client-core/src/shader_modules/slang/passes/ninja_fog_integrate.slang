// Ninja fog final integration
// DJK_ROW_MAJOR
#include "full_compat.slang"
uint3 textureDimensions(RWTexture3D<float4> tex) { uint w, h, d; tex.GetDimensions(w, h, d); return uint3(w, h, d); }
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

[[vk::binding(0, 0)]] ConstantBuffer<NinjaVolumeParams> nv : register(b0, space0);

[[vk::binding(1, 0)]] Texture3D<float4> nv_light_scattering : register(t1, space0);

[[vk::binding(2, 0)]] [[vk::image_format("rgba16f")]] RWTexture3D<float4> nv_integrated_out : register(u2, space0);

float3 nv_world_ray(float2 uv);

float3 nv_forward();

float nv_depth_from_zslice(float zslice);


float3 nv_world_ray(float2 uv) {
let ndc = float4(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0);
    var far = mul(ndc, nv.unjittered_inv_view_proj);
    far = far / max(abs(far.w), 1.0e-6);
    return normalize(far.xyz - nv.view.xyz);
}


float3 nv_forward() {
return nv_world_ray(float2(0.5, 0.5));
}


float nv_depth_from_zslice(float zslice) {
return (exp2(zslice / nv.grid_z.z) - nv.grid_z.y) / nv.grid_z.x;
}


[shader("compute")]
[numthreads(8, 8, 1)]
void ninja_final_integration(uint3 gid : SV_DispatchThreadID) {
if ((gid.x >= nv.grid.x || gid.y >= nv.grid.y)) {
        return;
    }
    var accumulated_lighting = float3(0.0);
    var accumulated_transmittance = 1.0;
    
    let ray = nv_world_ray((float2(gid.xy) + 0.5) / float2(nv.grid.xy));
    let forward_cos = dot(ray, nv_forward());
    var previous = nv.view.xyz + ray * (nv_depth_from_zslice(0.0) / forward_cos);
    var accumulated_depth = 0.0;
    for (var layer = 0u; layer < nv.grid.z; layer = layer + 1u) {
        let coordinate = uint3(gid.xy, layer);
        let scattering_and_extinction = textureLoad(nv_light_scattering, coordinate, 0);
        let position = nv.view.xyz + ray * (nv_depth_from_zslice(float(layer) + 0.5) / forward_cos);
        let step_length = length(position - previous);
        previous = position;
        let transmittance = exp(-scattering_and_extinction.w * step_length);
        accumulated_depth += step_length;
        let fade_in = clamp(accumulated_depth * nv.misc.z, 0.0, 1.0);
        
        let integrated = fade_in
            * (scattering_and_extinction.rgb - scattering_and_extinction.rgb * transmittance)
            / max(scattering_and_extinction.w, 0.00001);
        accumulated_lighting += integrated * accumulated_transmittance;
        accumulated_transmittance *= lerp(1.0, transmittance, fade_in);
        textureStore(nv_integrated_out, coordinate, float4(accumulated_lighting, accumulated_transmittance));
    }
}
