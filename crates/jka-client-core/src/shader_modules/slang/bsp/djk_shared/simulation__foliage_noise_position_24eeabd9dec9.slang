

float3 foliage_noise_position(float3 position, float4 wind, float variation) {
let speed = length(wind.xy);
    if ((speed <= 0.00001)) { return position; }
    let direction = wind.xy / speed;
    let root_m = position.xz / 64.0;
    let advected = root_m - wind.zw;
    
    
    let broad = textureSampleLevel(foliage_wind_noise, foliage_wind_sampler,
        advected * 0.025, 0.0).r * 2.0 - 1.0;
    let detail_uv = advected * 0.075
        + float2(variation * 19.17, variation * 7.31)
        + position.y * float2(0.00017, 0.00011);
    let detail = textureSampleLevel(foliage_wind_noise, foliage_wind_sampler,
        detail_uv, 0.0).r * 2.0 - 1.0;
    
    
    
    let response = min(speed * 0.85, 1.4);
    let along = (0.5 + 1.8 * broad + 1.9 * detail) * response;
    let across = 0.75 * detail * response;
    let horizontal = direction * along + float2(-direction.y, direction.x) * across;
    return position + float3(horizontal.x, 0.25 * detail * response, horizontal.y);
}


float3 foliage_wind_position(float3 position, uint material_word, float4 wind) {
if (((material_word & MATERIAL_FLAG_FOLIAGE_WIND) == 0u)) { return position; }
    return foliage_noise_position(position, wind, 0.0);
}
