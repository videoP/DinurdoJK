

[shader("fragment")]
[[vk::location(0)]] float4 mote_fragment(MoteOut wp_in) : SV_Target0 {
    let soft = 1.0 - smoothstep(0.35, 1.0, length(wp_in.offset));
    return float4(wp_in.light.rgb * (wp_in.light.a * soft), 0.0);
}
