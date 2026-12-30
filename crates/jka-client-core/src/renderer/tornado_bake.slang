// The tornado's fast path: the storm (tornado_storm.slang) by the angle, distance and height of its own pattern, with
// the light that reaches it, and the bottom of its deck. A few slices and rows a frame; the march turns and lifts them.
// DJK_TORNADO_STORM
[[vk::binding(7, 0)]] [[vk::image_format("rgba8")]] RWTexture3D<float4> baked;
[[vk::binding(8, 0)]] [[vk::image_format("rgba16f")]] RWTexture2DArray<float4> baked_decks;

[shader("compute")]
[numthreads(8, 8, 1)]
void bake_storm(uint3 id : SV_DispatchThreadID) {
    uint3 size;
    baked.GetDimensions(size.x, size.y, size.z);
    uint3 texel = id + uint3(0, 0, uint(params.bake.x));
    if (any(texel >= size)) { return; }
    float3 at = (float3(texel) + 0.5) / float3(size);
    float y = bake_height(at.z);
    float h = shape_height(y);
    float r = at.y * storm_reach(h);
    float angle = at.x * 6.2831853 - params.pose.y - y * 0.0054;
    float3 p = float3(cos(angle) * r, y, sin(angle) * r * params.pose.w);
    p.xz += axis_at(h);
    float ds = 4.0;
    float dust, skin;
    float density = storm(p, ds, false, dust, skin);
    // What lies next to it is as dusty.
    if (density <= 0.0) { dust = 1.0 - smoothstep(2.0, 125.0, y); }
    float3 toward = key_light().toward;
    float depth = 0.0, previous = 0.0;
    for (int k = 0; k < 5; k++) {
        float unused_dust, unused_skin;
        float next = LENGTHS[k];
        depth += storm(p + toward * lerp(previous, next, 0.77), (next - previous) * 0.7, false, unused_dust, unused_skin) * (next - previous);
        previous = next;
        if (depth * SIGMA > 7.0) { break; }
    }
    baked[texel] = float4(sqrt(saturate(density / DENSEST)), exp(-depth * SIGMA * SOFT_LIGHT), dust, skin);
}

[shader("compute")]
[numthreads(8, 8, 1)]
void bake_deck(uint3 id : SV_DispatchThreadID) {
    uint3 size;
    baked_decks.GetDimensions(size.x, size.y, size.z);
    uint2 texel = id.xy + uint2(0, uint(params.bake.y));
    if (any(texel >= size.xy)) { return; }
    float2 p = deck_from_map((float2(texel) + 0.5) / float2(size.xy) * 2.0 - 1.0);
    float R = length(p);
    // Metres in a texel here.
    float fp = min(2.0 / float(size.x) * (R + DECK_WARP) / (1.0 + DECK_WARP / DECK_REACH), 60.0);
    Key key = key_light();
    float mammatus;
    float b = deck_bottom(p, fp, mammatus);
    float3 shares = deck_shares(p, b, fp, 30.0 + R * 0.012, mammatus, 0.5, key);
    float cover = deck_cover(p);
    baked_decks[uint3(texel, uint(params.bake.z))] = float4(b - 660.0, cover, shares.xy);
}
