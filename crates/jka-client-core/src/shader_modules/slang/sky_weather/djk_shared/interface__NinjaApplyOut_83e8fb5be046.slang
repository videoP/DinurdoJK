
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
