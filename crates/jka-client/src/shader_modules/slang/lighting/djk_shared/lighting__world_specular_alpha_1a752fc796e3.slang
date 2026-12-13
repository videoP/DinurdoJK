
// TaystJK rd-vanilla RB_CalcSpecularAlpha: the legacy BSP light position
// (-960, 1980, 96) is converted from JKA XYZ to render-space [x,z,-y].
// Generate the byte-normalized fourth-power alpha at each vertex, then interpolate.
float world_specular_alpha(float3 position, float3 normal, float3 viewer) {
    let light_delta = float3(-960.0, 96.0, -1980.0) - position;
    let view_delta = viewer - position;
    let light = light_delta * rsqrt(max(dot(light_delta, light_delta), 1e-12));
    let view = view_delta * rsqrt(max(dot(view_delta, view_delta), 1e-12));
    let n = normal * rsqrt(max(dot(normal, normal), 1e-12));
    let reflected = 2.0 * dot(n, light) * n - light;
    let l = clamp(dot(reflected, view), 0.0, 1.0);
    let l2 = l * l;
    return floor(l2 * l2 * 255.0) / 255.0;
}
