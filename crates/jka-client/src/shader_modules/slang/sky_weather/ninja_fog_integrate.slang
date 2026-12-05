// WP05 source port; offline compiler/reflection and runtime parity pending.
// Reference: renderer/ninja_fog_volume_common.wgsl + ninja_fog_integrate.wgsl (apply variant includes depth source)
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

// FinalIntegrationCS (UE 5.6 VolumetricFog.usf) and the CombineVolumetricFog
// lookup (HeightFogCommon.ush / HeightFogPixelShader.usf) for the Ninja fog volume.
// Prefixed by ninja_fog_volume_common.wgsl.


[[vk::binding(1, 0)]] Texture3D<float4> nv_light_scattering;
[[vk::binding(2, 0)]] [vk::image_format("rgba16f")] RWTexture3D<float4> nv_integrated_out;

[shader("compute")]
[numthreads(8,  8,  1)]
void ninja_final_integration(uint3 gid : SV_DispatchThreadID) {
    if (gid.x >= nv.grid.x || gid.y >= nv.grid.y) {
        return;
    }
    var accumulated_lighting = float3(0.0);
    var accumulated_transmittance = 1.0;
    var previous = nv_cell_world(float3(float(gid.x), float(gid.y), 0.0), float3(0.5, 0.5, 0.0));
    var accumulated_depth = 0.0;
    for (var layer = 0u; layer < nv.grid.z; layer = layer + 1u) {
        let coordinate = uint3(gid.xy, layer);
        let scattering_and_extinction = nv_light_scattering.Load(int4(coordinate, 0));
        let position = nv_cell_world(float3(coordinate), float3(0.5));
        let step_length = length(position - previous);
        previous = position;
        let transmittance = exp(-scattering_and_extinction.w * step_length);
        accumulated_depth += step_length;
        let fade_in = clamp(accumulated_depth * nv.misc.z, 0.0, 1.0);
        // Energy-conserving integration (Frostbite), as UE.
        let integrated = fade_in
            * (scattering_and_extinction.rgb - scattering_and_extinction.rgb * transmittance)
            / max(scattering_and_extinction.w, 0.00001);
        accumulated_lighting += integrated * accumulated_transmittance;
        accumulated_transmittance *= lerp(1.0, transmittance, fade_in);
        nv_integrated_out[coordinate] = float4(accumulated_lighting, accumulated_transmittance);
    }
}
