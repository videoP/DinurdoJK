// WP05 source port; offline compiler/reflection and runtime parity pending.
// Reference: renderer/ninja_fog_volume_common.wgsl + ninja_fog_apply_msaa.wgsl (apply variant includes depth source)
uint2 djk_dimensions(Texture2DMS<float> tex) { uint w,h,samples; tex.GetDimensions(w,h,samples); return uint2(w,h); }
uint djk_samples(Texture2DMS<float> tex) { uint w,h,samples; tex.GetDimensions(w,h,samples); return samples; }
// Shared parameters for the Ninja fog port of UE 5.6 volumetric fog
// (VolumetricFog.usf / VolumetricFogVoxelization.usf / HeightFogCommon.ush).
// World units are JKA map units; UE centimetre constants are converted by the host.

struct NinjaVolumeParams {
    column_major float4x4 unjittered_inv_view_proj; // UnjitteredClipToTranslatedWorld (world here)
    column_major float4x4 prev_view_proj;           // UnjitteredPrevTranslatedWorldToClip
    column_major float4x4 view_proj;
    float4 jitter[4];           // FrameJitterOffsets[0..HistoryMissSuperSampleCount)
    uint4 grid;                       // ViewGridSize xyz, HistoryMissSuperSampleCount
    float4 grid_z;                     // GridZParams B, O, S; HistoryWeight (0 without history)
    float4 view;                       // camera position, VolumetricFog.MaxDistance
    float4 misc;                       // viewport size, VolumetricFogNearFadeInDistanceInv, PhaseG
    uint4 frame;                       // frame index, HVOL downsample

};

[[vk::binding(0, 0)]] ConstantBuffer<NinjaVolumeParams> nv;
// r.VolumetricFog.GridPixelSize at runtime in the demo (Fog_Mist sets 5).
static const float NINJA_VOLUME_GRID_PIXEL_SIZE = 5.0;

float3 nv_world_ray(float2 uv) {
    // Reversed-Z: unproject on the far plane, as froxel_fog.wgsl world_ray.
    let ndc = float4(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0);
    var far = mul(nv.unjittered_inv_view_proj, ndc);
    far = far / max(abs(far.w), 1.0e-6);
    return normalize(far.xyz - nv.view.xyz);
}

float3 nv_forward() {
    return nv_world_ray(float2(0.5, 0.5));
}

// Common.ush ComputeDepthFromZSlice.
float nv_depth_from_zslice(float zslice) {
    return (exp2(zslice / nv.grid_z.z) - nv.grid_z.y) / nv.grid_z.x;
}

// HeightFogCommon.ush ComputeNormalizedZSliceFromDepth.
float nv_normalized_zslice(float scene_depth) {
    return log2(scene_depth * nv.grid_z.x + nv.grid_z.y) * nv.grid_z.z / float(nv.grid.z);
}

// VolumetricFog.usf ComputeCellTranslatedWorldPosition. SceneDepth is view
// depth; the position lies on the unjittered ray through the cell's NDC.
float3 nv_cell_world(float3 grid_coordinate, float3 cell_offset) {
    let volume_uv = (grid_coordinate.xy + cell_offset.xy) / float2(nv.grid.xy);
    let scene_depth = nv_depth_from_zslice(max(grid_coordinate.z + cell_offset.z, 0.0));
    let ray = nv_world_ray(volume_uv);
    return nv.view.xyz + ray * (scene_depth / dot(ray, nv_forward()));
}

[[vk::binding(3, 0)]] Texture2DMS<float> ninja_fog_scene_depth;

float ninja_fog_device_depth(int2 pixel) {
    var nearest = 0.0;
    let sample_count = djk_samples(ninja_fog_scene_depth);
    for (var sample = 0u; sample < sample_count; sample += 1u) {
        nearest = max(nearest, ninja_fog_scene_depth.Load(pixel, int(sample)));
    }
    return nearest;
}

// CombineVolumetricFog for the Ninja fog volume (UE 5.6 HeightFogPixelShader.usf,
// r.VolumetricFog.UpsampleJitterMultiplier 0): a trilinear lookup of the
// integrated volume, composited as scene * transmittance + in-scattering.
// Prefixed by ninja_fog_volume_common.wgsl.


[[vk::binding(1, 0)]] Texture3D<float4> nv_integrated;
[[vk::binding(2, 0)]] SamplerState nv_integrated_sampler;

struct NinjaApplyOut {
    float4 position : SV_Position;
    [[vk::location(0)]] float2 uv : TEXCOORD0;

};

[shader("vertex")]
NinjaApplyOut ninja_apply_vs(uint index : SV_VertexID) {
    let uv = float2(float((index << 1u) & 2u), float(index & 2u));
    NinjaApplyOut result_out;
    result_out.position = float4(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0);
    result_out.uv = uv;
    return result_out;
}

[shader("fragment")]
float4 ninja_apply_fs(NinjaApplyOut input) : SV_Target0 {
    let uv = input.uv;
    let dims = djk_dimensions(ninja_fog_scene_depth);
    let pixel = int2(clamp(uv, float2(0.0), float2(0.999999)) * float2(dims));
    let device_depth = ninja_fog_device_depth(pixel);
    // HeightFogPixelShader evaluates the integrated fog at the opaque
    // SceneDepth. Clear reverse-Z pixels sample the last fog slice.
    var scene_depth = 1.0e7;
    if (device_depth > 0.0) {
        let clip = float4(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, device_depth, 1.0);
        let world = mul(nv.unjittered_inv_view_proj, clip);
        if (world.w > 0.0) {
            scene_depth = dot(world.xyz / world.w - nv.view.xyz, nv_forward());
        }
    }
    // SVPos * VolumetricFogSVPosToVolumeUV, clamped to VolumetricFogUVMax.
    let viewport = nv.misc.xy;
    let resource_size = float2(nv.grid.xy) * NINJA_VOLUME_GRID_PIXEL_SIZE;
    let uv_max = (float2(nv.grid.xy) - 0.5) / float2(nv.grid.xy);
    let volume_uv = float3(
        min(uv * viewport / resource_size, uv_max),
        nv_normalized_zslice(scene_depth));
    let lookup = nv_integrated.SampleLevel(nv_integrated_sampler, volume_uv, 0.0);
    // Blend: dst * src.a + src.rgb.
    return float4(lookup.rgb, lookup.a);
}
