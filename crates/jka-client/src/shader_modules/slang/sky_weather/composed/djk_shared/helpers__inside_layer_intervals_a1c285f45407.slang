
bool inside_layer_intervals(float height) {
    let gt = float3(height) > clouds.min_interval_heights.xyz;
    let lt = float3(height) < clouds.max_interval_heights.xyz;
    return any(gt & lt);
}
