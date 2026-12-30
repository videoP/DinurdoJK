// JKA map skyboxes baked into the original Blue Water CubeUV atlas (map_environment.rs).
[[vk::binding(0, 0)]] Texture2D<float4> sky_rt;
[[vk::binding(1, 0)]] Texture2D<float4> sky_bk;
[[vk::binding(2, 0)]] Texture2D<float4> sky_lf;
[[vk::binding(3, 0)]] Texture2D<float4> sky_ft;
[[vk::binding(4, 0)]] Texture2D<float4> sky_up;
[[vk::binding(5, 0)]] Texture2D<float4> sky_dn;
[[vk::binding(6, 0)]] SamplerState sky_sampler;
// x: night 0..1, y: rain overcast 0..1.
[[vk::binding(7, 0)]] ConstantBuffer<float4> tone;
[[vk::binding(0, 1)]] [[vk::image_format("rgba16f")]] RWTexture2D<float4> destination;

// environment.wgsl cube_uv_direction: the direction through a face's [0, 1] position.
float3 cube_uv_direction(float2 uv_in, uint face) {
    float2 uv = uv_in * 2.0 - 1.0;
    if (face == 0) { return float3(1.0, uv.y, uv.x); }
    if (face == 1) { return float3(-uv.x, 1.0, -uv.y); }
    if (face == 2) { return float3(-uv.x, uv.y, 1.0); }
    if (face == 3) { return float3(-1.0, uv.y, -uv.x); }
    if (face == 4) { return float3(-uv.x, -1.0, uv.y); }
    return float3(uv.x, uv.y, -1.0);
}

float2 sky_uv(float s, float t) {
    return clamp(float2((s + 1.0) * 0.5, (1.0 - t) * 0.5), 0.001, 0.999);
}

float3 face_color(Texture2D<float4> image, float2 uv) {
    uint width, height;
    image.GetDimensions(width, height);
    float mip = max(log2(float(width) / 126.0), 0.0);
    return image.SampleLevel(sky_sampler, uv, mip).rgb;
}

float3 map_sky(float3 d) {
    float3 a = abs(d);
    if (a.x >= a.y && a.x >= a.z) {
        if (d.x >= 0.0) { return face_color(sky_rt, sky_uv(-d.y / a.x, d.z / a.x)); }
        return face_color(sky_lf, sky_uv(d.y / a.x, d.z / a.x));
    }
    if (a.y >= a.x && a.y >= a.z) {
        if (d.y >= 0.0) { return face_color(sky_bk, sky_uv(d.x / a.y, d.z / a.y)); }
        return face_color(sky_ft, sky_uv(-d.x / a.y, d.z / a.y));
    }
    if (d.z >= 0.0) { return face_color(sky_up, sky_uv(-d.y / a.z, -d.x / a.z)); }
    return face_color(sky_dn, sky_uv(-d.y / a.z, d.x / a.z));
}

// sky_lean.slang vanilla_sky_night_tone: the sky box as it is drawn.
float3 drawn_tone(float3 color) {
    float3 luma = float3(0.2126, 0.7152, 0.0722);
    float3 grey = dot(color, luma) * float3(0.90, 0.96, 1.04) * (1.0 - 0.38 * tone.y);
    color = lerp(color, grey, 0.85 * tone.y);
    float3 muted = lerp(color, float3(dot(color, luma)), tone.x * 0.35);
    return muted * lerp(float3(1.0), float3(0.0125, 0.01875, 0.03), tone.x);
}

[shader("compute")]
[numthreads(8, 8, 1)]
void bake(uint3 id : SV_DispatchThreadID) {
    if (id.x >= 384 || id.y >= 256) { return; }
    uint face = id.x / 128 + 3 * (id.y / 128);
    float2 local = float2(id.xy % 128);
    float3 direction = normalize(cube_uv_direction((local - 0.5) / 126.0, face));
    float3 color = drawn_tone(map_sky(float3(direction.x, -direction.z, direction.y)));
    destination[id.xy] = float4(color, dot(color, float3(0.2126, 0.7152, 0.0722)));
}
