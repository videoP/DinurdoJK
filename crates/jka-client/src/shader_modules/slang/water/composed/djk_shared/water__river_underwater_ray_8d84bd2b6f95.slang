
float3 river_underwater_ray(float2 uv) {
    let ndc = uv * float2(2.0, -2.0) + float2(-1.0, 1.0);
    return river_view.forward.xyz + river_view.right.xyz * ndc.x / river_view.distortion.x
        + river_view.up.xyz * ndc.y / (river_view.distortion.x * river_view.distortion.y);
}
