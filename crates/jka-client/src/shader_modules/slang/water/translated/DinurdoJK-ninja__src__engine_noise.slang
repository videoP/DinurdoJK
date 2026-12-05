// WP04 translated source fragment: DinurdoJK-ninja/src/engine_noise.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.













static const float UE_NOISE_TILE_SIZE = 300.0;

float3 ue_noise_tile_wrap(float3 v) {
    return frac(v / UE_NOISE_TILE_SIZE) * UE_NOISE_TILE_SIZE;
}

uint3 ue_rand3d_pcg16(int3 p) {
    var v = asuint(p);
    v = v * 1664525u + uint3(1013904223u);
    v.x += v.y * v.z;
    v.y += v.z * v.x;
    v.z += v.x * v.y;
    v.x += v.y * v.z;
    v.y += v.z * v.x;
    v.z += v.x * v.y;
    return v >> uint3(16u);
}


float3 ue_gradient(uint r) {
    let masked = uint3(r) & uint3(0x8000u, 0x4000u, 0x2000u);
    return float3(masked) * float3(1.0 / 16384.0, 1.0 / 8192.0, 1.0 / 4096.0) - float3(1.0);
}

float2 ninja_engine_vector_noise(float3 v) {
    
    
    let tet = floor(v + v.x / 3.0 + v.y / 3.0 + v.z / 3.0);
    let base = tet - tet.x / 6.0 - tet.y / 6.0 - tet.z / 6.0;
    let f = v - base;
    let g = step(f.yzx, f.xyz);
    let h = float3(1.0) - g.zxy;
    let a1 = min(g, h) - float3(1.0 / 6.0);
    let a2 = max(g, h) - float3(1.0 / 3.0);
    var corners = wp_array_cfdd4dbe90(base, base + a1, base + a2, base + float3(0.5));

    var grad_x = float4(0.0);
    var grad_y = float4(0.0);
    var d = float4(0.0);
    for (var c = 0; c < 4; c += 1) {
        let fv = v - corners[c];
        let rand = ue_rand3d_pcg16(int3(floor(ue_noise_tile_wrap(6.0 * corners[c] + float3(0.5)))));
        grad_x[c] = dot(ue_gradient(rand.x), fv);
        grad_y[c] = dot(ue_gradient(rand.y), fv);
        d[c] = dot(fv, fv);
    }
    
    let scale = 1024.0 / 375.0;
    let s = saturate(2.0 * d);
    let sv = float4(1.0 * scale) + s * (float4(-3.0 * scale) + s * (float4(3.0 * scale) - s * scale));
    return float2(dot(sv, grad_x), dot(sv, grad_y));
}

func wp_array_cfdd4dbe90(a0: float3, a1: float3, a2: float3, a3: float3) -> float3[4] { var a: float3[4] = {a0, a1, a2, a3}; return a; }
