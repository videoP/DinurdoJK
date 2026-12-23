

float3 cosine_direction(float3 n, float2 random) {
let phi = random.y * 2.0 * PI;
    let c = sqrt(1.0-random.x);
    let s = sqrt(1.0-c*c);
    return normalize(mul(float3(cos(phi)*s,sin(phi)*s,c), tangent_basis(n)));
}


float3 sanitize_radiance(float3 v) {
let exponent = asuint(v) & uint3(0x7f800000u);
    if (any(exponent == uint3(0x7f800000u))) { return float3(0); }
    return min(v,float3(16000.0));
}
