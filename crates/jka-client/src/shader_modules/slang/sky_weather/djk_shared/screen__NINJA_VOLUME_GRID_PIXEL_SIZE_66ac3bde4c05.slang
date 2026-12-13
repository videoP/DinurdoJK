// r.VolumetricFog.GridPixelSize at runtime in the demo (Fog_Mist sets 5).
static const float NINJA_VOLUME_GRID_PIXEL_SIZE = 5.0;

float3 nv_world_ray(float2 uv) {
    // Reversed-Z: unproject on the far plane, as froxel_fog.wgsl world_ray.
    let ndc = float4(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0);
    var far = mul(nv.unjittered_inv_view_proj, ndc);
    far = far / max(abs(far.w), 1.0e-6);
    return normalize(far.xyz - nv.view.xyz);
}
