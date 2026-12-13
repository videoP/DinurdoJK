// Ponlai's environment source (upstream Sky.ts `reflectionSource`, an equirect) drawn into level 0
// of the relight environment's CubeUV atlas, texel for texel as Blue Water's environment bake
// writes it (environment_bake.wgsl `bake_main`), so its prefilter and every reader take it as theirs.
// Matches ponlai_relight.wgsl.
struct Params { uint face_size; float read; float night_fill; uint pad1; };
[[vk::binding(0,0)]] Texture2D<float4> source;
[[vk::binding(1,0)]] SamplerState source_sampler;
[[vk::binding(2,0)]] [[vk::image_format("rgba16f")]] RWTexture2D<float4> atlas;
[[vk::binding(3,0)]] ConstantBuffer<Params> params;

// three's `getDirection` (environment.wgsl `cube_uv_direction`). Not normalised.
float3 cube_uv_direction(float2 uv_in, float face) {
    float2 uv = uv_in * 2.0 - 1.0;
    if (face == 0.0) return float3(1.0, uv.y, uv.x);
    if (face == 1.0) return float3(-uv.x, 1.0, -uv.y);
    if (face == 2.0) return float3(-uv.x, uv.y, 1.0);
    if (face == 3.0) return float3(-1.0, uv.y, -uv.x);
    if (face == 4.0) return float3(-uv.x, -1.0, uv.y);
    return float3(uv.x, uv.y, -1.0);
}

[shader("compute")]
[numthreads(8, 8, 1)]
void main(uint3 id : SV_DispatchThreadID) {
    uint s = params.face_size;
    if (id.x >= 3u * s || id.y >= 2u * s) return;
    float face = float(id.x / s + 3u * (id.y / s));
    float2 local = float2(float(id.x % s), float(id.y % s));
    // Texel centres span the face and its one-texel border (three's `_createPlanes` uv range).
    float3 d = normalize(cube_uv_direction((local - 0.5) / float(s - 2u), face));
    // Upstream's `dirToEquirect`.
    float2 e = float2(atan2(d.z, d.x) * 0.15915494309189535 + 0.5, asin(clamp(d.y, -1.0, 1.0)) * 0.3183098861837907 + 0.5);
    float3 rgb = source.SampleLevel(source_sampler, e, 0.0).rgb * params.read + float3(0.006,0.0105,0.02) * params.night_fill * lerp(0.5,1.0,smoothstep(-0.1,0.1,d.y));
    atlas[int2(id.xy)] = float4(rgb, dot(rgb, float3(0.2126, 0.7152, 0.0722)));
}
