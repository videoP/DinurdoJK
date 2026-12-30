// r_waterCausticsNoise: Tidewater's caustic maps drawn as cell noise instead of refracted waves.
// The lines are where two moving cells meet. The sizes and brightness are fitted to the maps the
// waves give (caustic_noise.rs). One full-screen draw per map; x and y are its two focal depths.
struct CausticNoisePlane {
    float4 cells; // xy cells per tile of the bright and the faint net, z warp waves per tile, w warp size
    float4 lines; // x light between the lines, y brightness and z width of the bright net, w brightness of the faint one
    float4 more;  // x width of the faint net, y unevenness of the bright one, z seed
};
struct CausticNoise {
    CausticNoisePlane planes[2];
    float4 phase; // x bright net, y faint net; both repeat after 10 pi
    float4 drift; // tiles moved, xy bright net, zw faint net
    float4 texel; // x one texel of the map
};
[[vk::binding(0, 0)]] ConstantBuffer<CausticNoise> noise;

static const float NOISE_TAU = 6.283185307;

[shader("vertex")] float4 vs(uint vi : SV_VulkanVertexID) : SV_Position {
    return float4(float2(float((vi << 1u) & 2u), float(vi & 2u)) * 2.0 - 1.0, 0.0, 1.0);
}

// pcg2d, two values in 0..1.
float2 cellHash(int2 cell, uint seed) {
    var v = uint2(cell) + uint2(seed * 1973u, seed * 9277u);
    v = v * 1664525u + 1013904223u;
    v.x += v.y * 1664525u; v.y += v.x * 1664525u;
    v ^= v >> 16u;
    v.x += v.y * 1664525u; v.y += v.x * 1664525u;
    v ^= v >> 16u;
    return float2(v) * (1.0 / 4294967296.0);
}

// Distances to the three nearest cell points, in cells. Repeats every tile and every 10 pi of phase.
float3 cellDistances(float2 uv, float count, float phase, uint seed) {
    let p = uv * count;
    let corner = floor(p);
    let part = p - corner;
    let n = int(count);
    var near = float3(9.0);
    for (int y = -1; y <= 1; y += 1) {
        for (int x = -1; x <= 1; x += 1) {
            let cell = ((int2(corner) + int2(x, y)) % n + n) % n;
            let h = cellHash(cell, seed);
            // Fifths, so that every point is back after 10 pi.
            let rate = (4.0 + floor(h.yx * 4.0)) * 0.2;
            let to = float2(float(x), float(y)) + 0.5 + 0.45 * sin(phase * rate + NOISE_TAU * h) - part;
            let d = dot(to, to);
            if (d < near.x) { near = float3(d, near.xy); }
            else if (d < near.y) { near = float3(near.x, d, near.y); }
            else if (d < near.z) { near.z = d; }
        }
    }
    return sqrt(near);
}

// Bends the straight cell edges.
float warpWave(float2 p, float k, float phase, float shift) {
    return sin(NOISE_TAU * (k * p.x + (k - 1.0) * p.y) + phase + shift)
        + sin(NOISE_TAU * (k * p.y - (k - 2.0) * p.x) - phase * 0.8 + shift * 2.1);
}
float2 warped(float2 uv, float k, float size, float phase) {
    return uv + size * float2(warpWave(uv, k, phase, 0.0), warpWave(uv.yx, k, phase, 1.7));
}

float causticLine(float gap, float width) {
    let l = width / (width + gap);
    return l * l;
}

float focused(CausticNoisePlane plane, float2 uv) {
    let seed = uint(plane.more.z);
    let a = cellDistances(warped(uv - noise.drift.xy, plane.cells.z, plane.cells.w, noise.phase.x),
        plane.cells.x, noise.phase.x, seed);
    let b = cellDistances(warped(uv - noise.drift.zw, plane.cells.z, plane.cells.w, noise.phase.y).yx,
        plane.cells.y, noise.phase.y, seed + 1u);
    let uneven = exp((b.x - 0.45) * plane.more.y * 2.0);
    // The bright net, its knots where three cells meet, and the faint net.
    return plane.lines.x
        + plane.lines.y * (causticLine(a.y - a.x, plane.lines.z) * uneven + 0.6 * causticLine(a.z - a.x, plane.lines.z))
        + plane.lines.w * causticLine(b.y - b.x, plane.more.x);
}

[shader("fragment")] float4 fs(float4 position : SV_Position) : SV_Target0 {
    let uv = position.xy * noise.texel.x;
    return float4(focused(noise.planes[0], uv), focused(noise.planes[1], uv), 0.0, 1.0);
}
