

uint pack_r11g11b10(float3 value) {
let rgb = clamp(value, float3(0), float3(asfloat(0x477c0000u)));
    let rg = djk_pack2x16float(rgb.rg);
    let b = djk_pack2x16float(float2(rgb.b, 0));
    return ((((rg & 0xffffu) + 8u) >> 4u) & 0x000007ffu)
        | ((((rg >> 16u) + 8u) << 7u) & 0x003ff800u)
        | (((b + 16u) << 17u) & 0xffc00000u);
}


uint4 pack_ray(float3 direction, float depth, float3 radiance, uint id) {
return uint4(djk_pack2x16float(direction.xy),
        djk_pack2x16float(float2(direction.z, depth / MAP_UNITS_PER_METRE)),
        pack_r11g11b10(radiance), id);
}
