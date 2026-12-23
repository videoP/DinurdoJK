
struct JkaPackedSample {
    float foam;
    float fresh;
    float foam_soft;
    float whitecap_share;
    float bubbles;
    float jacobian;
    float2 breakers;
};struct JkaPackedWake {
    float foam;
    float bubbles;
    float young;
};struct JkaPackedContact {
    float sky_share;
};uint jka_pack_bf16(float2 v) {
    let r = asuint(v) + uint2(0x8000u);
    return (r.x >> 16u) | (r.y & 0xffff0000u);
}
float2 jka_unpack_bf16(uint p) {
    return asfloat(uint2(p << 16u, p & 0xffff0000u));
}
