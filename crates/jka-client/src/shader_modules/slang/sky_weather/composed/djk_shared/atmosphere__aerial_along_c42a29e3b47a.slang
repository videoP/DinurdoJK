
AerialSample aerial_along(float2 uv, float distance) {
    let slices = uint(AERIAL_SLICES);
    let k = aerial_slice_of(distance);
    let near = uint(floor(k));
    let far = min(near + 1u, slices - 1u);
    let f = k - floor(k);
    let inscatter = lerp(aerial_layer(uv, near), aerial_layer(uv, far), f).rgb;
    let opacity = lerp(aerial_layer(uv, slices + near), aerial_layer(uv, slices + far), f).rgb;
    let share = aerial_near_share(distance);
    return make_AerialSample(inscatter * share, 1.0 - opacity * share);
}
