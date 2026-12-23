

[shader("fragment")]
[[vk::location(0)]] float4 underwater_dim(VertexOut wp_in) : SV_Target0 {
    return float4(water_at(wp_in.clip, wp_in.uv).dim, 1.0);
}


[shader("fragment")]
[[vk::location(0)]] float4 underwater_light(VertexOut wp_in) : SV_Target0 {
    return float4(water_at(wp_in.clip, wp_in.uv).light, 0.0);
}
