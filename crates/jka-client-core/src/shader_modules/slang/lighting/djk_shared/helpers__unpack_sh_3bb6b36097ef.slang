

SH unpack_sh(PackedSH sh) {
let zw = djk_unpack2x16float(sh[1]);
    let uv = djk_unpack2x16float(sh[4]);
    return djk_make_SH(float4(djk_unpack2x16float(sh[0]), zw.x, 0),
        float4(zw.y, djk_unpack2x16float(sh[2]), 0),
        float4(djk_unpack2x16float(sh[3]), uv.x, 0),
        float4(uv.y, djk_unpack2x16float(sh[5]), 0));
}


float3 unpack_normal(uint2 n) {
return float3(djk_unpack2x16float(n.x), djk_unpack2x16float(n.y).x);
}


float unpack_radius(uint radius) {
return djk_unpack2x16float(radius).x * frame.camera_scale.w;
}
