

float2 tuft_sprite_uv(float2 uv, uint2 size) {
let half_texel = 0.5 / float(max(size.y, 1u));
    return float2(uv.x, clamp(uv.y, half_texel, 1.0 - half_texel));
}


float3 tuft_offset(float3 card, float height, float width_ratio, float random, float yaw_random, float camera_distance_m, float2 impulse_bend, float2 wind) {
let scale = lerp(0.8, 1.2, random);
    let distance_source = camera_distance_m / ((36.0 / 7.0) * grass.params.x);
    let taper = clamp((768.0 - distance_source) / (768.0 * 0.3), 0.0, 1.0);
    let bladeheight = height * scale * taper;
    let yaw = yaw_random * 6.283185307;
    let sn = sin(yaw);
    let cs = cos(yaw);
    let lateral = float3(cs*card.x - sn*card.z, 0.0, sn*card.x + cs*card.z) * height * width_ratio * scale * 0.5;
    let wind_offset = wind * bladeheight * card.y * card.y;
    var result = lateral + float3(wind_offset.x, bladeheight * card.y - 0.197 * height, wind_offset.y);
    let bendangle = min(length(impulse_bend), 1.483529864);
    if ((bendangle > 0.0001 && card.y > 0.0)) {
        let benddir = impulse_bend / bendangle;
        let arcangle = bendangle * card.y;
        let arcradius = bladeheight / bendangle;
        let horizontaloffset = benddir * (arcradius * (1.0 - cos(arcangle)));
        let bentheight = arcradius * sin(arcangle);
        result += float3(horizontaloffset.x, bentheight - bladeheight * card.y, horizontaloffset.y);
    }
    return result;
}
