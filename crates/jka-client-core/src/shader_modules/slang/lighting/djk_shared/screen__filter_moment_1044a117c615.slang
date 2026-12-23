

float2 filter_moment(uint id, float2 pixel) {
let uv = (float2(moment_tile(id)) + pixel) / float(MOMENT_TILES * MOMENT_RES);
    return textureSampleLevel(moments_atlas, moments_sampler, uv, 0.0).xy;
}
