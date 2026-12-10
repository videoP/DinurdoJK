// WP02 standalone source candidate; derived from live WGSL and composed helpers.
// See RESULTS.md for origin, ABI and unverified backend status.
[[vk::binding(0, 0)]] Texture2DMS<float4> image : register(t0, space0);

uint djk_samples_image() { uint w,h,count; image.GetDimensions(w,h,count); return count; }

[shader("vertex")]
float4 vertex(uint i : SV_VulkanVertexID) : SV_Position {
    float2 p[3] = {float2(-1.0,-1.0), float2(3.0,-1.0), float2(-1.0,3.0)};
    return float4(p[i],0.0,1.0);
}

[shader("fragment")]
float4 resolve(float4 p : SV_Position) : SV_Target0 {
    let pixel = int2(p.xy);
    let count = djk_samples_image();
    var sum = float4(0.0);
    for (var s = 0u; s < count; s = s + 1u) {
        sum = sum + image.Load(pixel, int(s));
    }
    return sum / float(count);
}
