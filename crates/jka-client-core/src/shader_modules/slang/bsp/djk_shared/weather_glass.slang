#ifndef DJK_ENABLE_COMPACT_RAIN
#define DJK_ENABLE_COMPACT_RAIN false
#endif
static const bool ENABLE_COMPACT_RAIN = DJK_ENABLE_COMPACT_RAIN;

// World-space rain beads on BSP glass and optional opaque walls. Y is up.
float pane_exposure(float3 world) {
    let uv = (world.xz - weather_surface.occlusion_uv.xy) * weather_surface.occlusion_uv.zw;
    if (any(uv <= float2(0.0)) || any(uv >= float2(1.0))) return 0.0;
    let dims = weather_surface.occlusion_size.xy;
    let p = uv * float2(dims);
    let cell = min(uint2(p), dims - 1u);
    let t = weather_occlusion_height.Load(int3(int2(cell), 0));
    let top = weather_column(weather_occlusion_height, t, p, dims.x).x;
    return 1.0 - smoothstep(6.0, 24.0, top - world.y);
}

float3 pane_random(float2 cell) {
    let p = frac(cell.xyx * float3(0.1031, 0.1030, 0.0973));
    let q = p + dot(p, p.yzx + 33.33);
    return frac((q.xxy + q.yzz) * q.zyx);
}

// xy is the slope in pane coordinates, z is coverage. Soften the boundary
// by a pixel and fade out drops too small to resolve.
float3 pane_bead(float2 delta, float radius, float pixel) {
    let d = length(delta);
    let mask = (1.0 - smoothstep(radius - pixel, radius + pixel, d))
        * (1.0 - smoothstep(radius, 2.5 * radius, pixel));
    return float3(delta / max(radius, d), 1.0) * mask;
}

float4 pane_rain(float3 world, float3 normal, bool glass) {
    let wet = weather_surface.amount_distance.x * weather_surface.amount_distance.w;
    if (wet <= 0.001 || (weather_surface.occlusion_size.z & 1u) == 0u) return float4(0.0);
    let pixel = max(0.001, 0.5 * max(length(ddx(world)), length(ddy(world))));
    let n = normal / max(length(normal), 0.0001);
    var steep = 1.0 - smoothstep(0.55, 0.9, abs(n.y));
    if (!glass) steep *= smoothstep(-0.45, 0.0, n.y);
    if (steep <= 0.0 || pixel >= 1.4 || dot(n,n) < 0.5) return float4(0.0);
    let side = float3(normalize(n.xz), 0.0).xzy * 6.0;
    // Only glass can show rain on the far face from a sheltered room.
    var exposure = pane_exposure(world + side);
    if (glass) exposure = max(exposure, pane_exposure(world - side));
    if (exposure <= 0.0) return float4(0.0);

    // Project gravity into the plane. Fix the horizontal sign across
    // opposite windings so walking around a window never mirrors the drops.
    let down = normalize(n * n.y - float3(0.0, 1.0, 0.0));
    let tangent = cross(n, down);
    let axis = abs(tangent.x) > abs(tangent.z) ? tangent.x : tangent.z;
    let across = tangent * (axis < 0.0 ? -1.0 : 1.0);
    let p = float2(dot(world, across), dot(world, down));
    let time = weather_surface.puddle.y;
    let rain = weather_surface.puddle.z;

    // Small pinned beads grow at staggered intervals, then drain away.
    let grid = p / 3.2;
    let seed = pane_random(floor(grid));
    let age = frac(time * (0.11 + seed.y * 0.12) + seed.x);
    let growth = smoothstep(0.0, 0.28, age) * (1.0 - smoothstep(0.76, 1.0, age));
    let offset = (frac(grid) - 0.5 - (seed.xy - 0.5) * 0.65) * 3.2;
    let bead = pane_bead(offset, 0.12 + 0.23 * seed.z, pixel) * growth;

    // Each stream has its own speed and phase. Its head slides down a
    // winding path, leaving a thinning trail at the same horizontal position.
    let lane = p.x / 8.0;
    let flow = pane_random(float2(floor(lane), 47.0));
    let x = (frac(lane) - 0.25 - flow.x * 0.5) * 8.0
        + 0.64 * sin(p.y * 0.22 + 23.0 * flow.y);
    let travel = time * (5.0 + 12.0 * flow.y) + 0.9 * sin(time * 3.1 + flow.z * 17.0);
    let y = (frac((p.y - travel) / 53.0 + flow.z + 0.5) - 0.5) * 53.0;
    let head = pane_bead(float2(x, y * 0.64), 0.38 + 0.18 * flow.x, pixel);
    let tail = (1.0 - smoothstep(0.0, 0.5, y)) * smoothstep(-22.0, -1.0, y);
    let trail = pane_bead(float2(x, 0.0), 0.10 + 0.13 * tail, pixel) * tail * 0.68;
    let stream = (head + trail * (1.0 - head.z)) * smoothstep(0.0, 0.65, rain);
    let water = stream + bead * (1.0 - stream.z);
    return float4(across * water.x + down * water.y, water.z) * (wet * exposure * steep);
}

float3 pane_highlight(float3 color, float4 water) {
    let glint = max(water.y, 0.0);
    return color * (1.0 - 0.24 * water.w) + float3(0.04 * water.w + 0.74 * glint * glint);
}
