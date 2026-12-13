

uint pack_rgbe(float3 value) {
let rgb = clamp(value, float3(0), float3(asfloat(0x477f8000u)));
    let max_channel = max(max(asfloat(0x37800000u), rgb.r), max(rgb.g, rgb.b));
    let bias_bits = (asuint(max_channel) + 0x07804000u) & 0x7f800000u;
    let bits = asuint(rgb + asfloat(bias_bits));
    let exponent = (bias_bits << 4u) + 0x10000000u;
    return exponent | (bits.b << 18u) | (bits.g << 9u) | (bits.r & 0x1ffu);
}


float3 unpack_rgbe(uint value) {
let rgb = float3(uint3(value, value >> 9u, value >> 18u) & uint3(0x1ffu));
    return ldexp(rgb, int3(int(value >> 27u) - 24));
}


float3 unpack_r11g11b10(uint value) {
let r = (value << 4u) & 0x7ff0u;
    let g = (value >> 7u) & 0x7ff0u;
    let b = (value >> 17u) & 0x7fe0u;
    return float3(djk_unpack2x16float(r | (g << 16u)), djk_unpack2x16float(b).x);
}


uint4 pack_variance(Variance v) {
return uint4(pack_rgbe(v.mean_vbbr.xyz), pack_rgbe(v.short_mean_inconsistency.xyz),
        pack_rgbe(v.variance.xyz), djk_pack2x16float(float2(v.mean_vbbr.w, v.short_mean_inconsistency.w)));
}


Variance unpack_variance(uint4 v) {
let scalars = djk_unpack2x16float(v.w);
    return djk_make_Variance(float4(unpack_rgbe(v.x), scalars.x),
        float4(unpack_rgbe(v.y), scalars.y), float4(unpack_rgbe(v.z), 0));
}


float4 ray_direction_depth(uint4 ray) {
let zd = djk_unpack2x16float(ray.y);
    return float4(djk_unpack2x16float(ray.x), zd.x, zd.y * MAP_UNITS_PER_METRE);
}
