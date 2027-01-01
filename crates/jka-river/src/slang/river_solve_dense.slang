// river_solve_probe.slang over one dense grid (river_gpu.rs).

[[vk::binding(0, 0)]] Texture2DArray<float4> current_state : register(t0, space0);

[[vk::binding(1, 0)]] Texture2DArray<float4> prior_state : register(t1, space0);

bool probe_inside(uint3 pixel) { return all(pixel.xy < textureDimensions(current_state)); }

// Height, depth and velocity.
float4 probe_state(uint3 pixel) {
    let at = int2(pixel.xy);
    return float4(textureLoad(current_state, at, 0, 0).x, textureLoad(current_state, at, 1, 0).x,
    textureLoad(current_state, at, 2, 0).x, textureLoad(current_state, at, 3, 0).x);
}

float4 probe_snapshot(uint3 pixel) {
    let at = int2(pixel.xy);
    return float4(textureLoad(prior_state, at, 0, 0).x, textureLoad(prior_state, at, 1, 0).x,
    textureLoad(prior_state, at, 2, 0).x, textureLoad(prior_state, at, 3, 0).x);
}

uint probe_block(uint3 group) {
    return group.y * ((textureDimensions(current_state).x + 7u) / 8u) + group.x;
}

