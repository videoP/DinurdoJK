


struct wp_naval_ocean_waves_Scatter {
    float2 uv_a;
    float2 uv_b;
    float2 uv_c;
    float3 weights;
};float2 wp_naval_ocean_waves_scatter_shift(float2 vertex, int i) {
    let x = int(vertex.x);
    let y = int(vertex.y);
    let seed = wp_naval_ocean_noise_noise_seed(wp_naval_ocean_waves_SCATTER_SEED + uint(i));
    return float2(wp_naval_ocean_noise_noise_hash(x, y, seed), wp_naval_ocean_noise_noise_hash(x, y, seed ^ 0x5bd1e995u));
}
