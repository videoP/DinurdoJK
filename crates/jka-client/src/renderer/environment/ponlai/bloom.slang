// Ponlai's physical bloom (PhysicalBloom.ts) with the flare it carries (LightShafts.ts `flare`,
// `occlusion`; SkyDome.ts `discCloudTransmittance`), over the frame-graded scene (exposed linear,
// so the bloom's `exposure` is 1). One pass per define: PASS_VISIBILITY (1x1: the flare body's
// visibility), PASS_SKY (level 0's sky mask), PASS_PREFILTER (level 0), PASS_DOWN, PASS_UP.
// DEPTH_MS selects the multisampled scene depth. bloom.wgsl is the fallback and must match.
struct Out { float4 position : SV_Position; [[vk::location(0)]] float2 uv : TEXCOORD0; };
[shader("vertex")] Out vertex(uint i : SV_VertexID) {
    float2 uv = i == 0 ? float2(0., -1.) : (i == 1 ? float2(0., 1.) : float2(2., 1.));
    Out o; o.position = float4(uv.x * 2. - 1., 1. - uv.y * 2., 0., 1.); o.uv = uv; return o;
}
struct Params {
    float4 land;     // threshold, knee, share, cap
    float4 sky;      // skyThreshold, skyKnee, skyShare, skyCap
    float4 flare_at; // the flare's place on screen (uv), the frame's aspect, its width (frame heights)
    float4 flare;    // the flare's exposed colour over the bloom's gain; w: the authored glow's scale
    float4 disc;     // the drawn disk's radius on screen (uv per axis), its angular radius
    float4 body;     // the flare's body direction; w: 1 with authored glow
    float4 render;   // a render pixel's size (uv), the render's size (pixels)
};
float luminance(float3 c) { return dot(c, float3(0.2126, 0.7152, 0.0722)); }

#if defined(PASS_VISIBILITY) || defined(PASS_SKY)
#ifdef DEPTH_MS
float scene_depth_at(Texture2DMS<float> depth, int2 p) { return depth.Load(p, 0); }
#define DEPTH_TEXTURE Texture2DMS<float>
#else
float scene_depth_at(Texture2D<float> depth, int2 p) { return depth.Load(int3(p, 0)); }
#define DEPTH_TEXTURE Texture2D<float>
#endif
#endif

#ifdef PASS_VISIBILITY
// The dome's camera (bsp_display.slang `Camera`), as far as the clouds' fields.
struct Camera { float4x4 vp; float4x4 inverse_vp; float4 viewport_read_sdr; float4 balance0; float4 balance1; float4 balance2; float4 desaturate_cool; float4 cloud_blend; float4 current_wind; float4 previous_wind; };
[[vk::binding(0, 0)]] ConstantBuffer<Camera> camera;
[[vk::binding(1, 0)]] Texture2DArray<float4> sky;
[[vk::binding(2, 0)]] Texture2DArray<float4> previous_sky;
[[vk::binding(3, 0)]] SamplerState sky_sampler;
[[vk::binding(4, 0)]] DEPTH_TEXTURE scene_depth;
[[vk::binding(5, 0)]] ConstantBuffer<Params> params;
// bsp_display.slang `sample_upper` (the cloud layers) and `shell_direction`
float4 sample_clouds(Texture2DArray<float4> tex, float3 d) {
    float3 a = abs(d); float2 uv; uint layer;
    if (a.x >= a.y && a.x >= a.z) {
        if (d.x >= 0.0) { uv = float2(-d.z, -d.y) / a.x; layer = 0; }
        else { uv = float2(d.z, -d.y) / a.x; layer = 1; }
    } else if (a.y >= a.z) { uv = float2(d.x, d.z) / a.y; layer = 2; }
    else {
        if (d.z >= 0.0) { uv = float2(d.x, -d.y) / a.z; layer = 3; }
        else { uv = float2(-d.x, -d.y) / a.z; layer = 4; }
    }
    float2 st = uv * 0.5 + 0.5;
    if (layer != 2) { uint w, h, l; tex.GetDimensions(w, h, l); st.y = min(st.y, (ceil(float(h) * 0.5) - 0.5) / float(h)); }
    return tex.SampleLevel(sky_sampler, float3(st, float(layer + 5)), 0.0);
}
float3 shell_direction(float3 direction, float4 offset_height) {
    float height = max(offset_height.w, 1.0); float3 e = offset_height.xyz;
    if (direction.y <= 0.0 || height - e.y < 0.05 * height) return direction;
    float planet = 6360000.0; float b = dot(e, direction) + planet * direction.y;
    float c = dot(e, e) + 2.0 * planet * (e.y - height) - height * height;
    float disc = b * b - c; if (disc <= 0.0) return direction;
    return normalize(e + direction * max(-b + sqrt(disc), 0.0));
}
// the clouds' transmittance toward `d` (Clouds.ts `sample`'s alpha): none below the horizon
float cloud_transmittance(float3 d) {
    if (camera.cloud_blend.y <= 0.5 || d.y <= 0.0) return 1.0;
    float current = saturate(sample_clouds(sky, shell_direction(d, camera.current_wind)).a);
    if (camera.cloud_blend.x >= 1.0) return current;
    return lerp(saturate(sample_clouds(previous_sky, shell_direction(d, camera.previous_wind)).a), current, camera.cloud_blend.x);
}
[shader("fragment")] float4 fragment(Out input) : SV_Target0 {
    // LightShafts.ts `occlusion`: FLARE_TAPS taps on a Vogel spiral over the drawn disk that read the sky
    float open = 0.0;
    for (int i = 0; i < 16; ++i) {
        float r = sqrt((float(i) + 0.5) / 16.0), a = float(i) * 2.39996323;
        float2 at = params.flare_at.xy + params.disc.xy * float2(r * cos(a), r * sin(a));
        int2 px = int2(clamp(at * params.render.zw, float2(0.0), params.render.zw - 1.0));
        open += scene_depth_at(scene_depth, px) <= 0.0 ? 1.0 : 0.0;
    }
    // SkyDome.ts `discCloudTransmittance`: DISC_SAMPLES over the body's disk
    float3 c = params.body.xyz;
    float3 tangent = normalize(abs(c.y) > 0.99 ? float3(1, 0, 0) : float3(c.z, 0, -c.x));
    float3 bitangent = cross(c, tangent);
    float sum = 0.0;
    for (int j = 0; j < 32; ++j) {
        float r = sqrt((float(j) + 0.5) / 32.0) * params.disc.z, a = float(j) * 2.399963;
        sum += cloud_transmittance(normalize(c + tangent * (cos(a) * r) + bitangent * (sin(a) * r)));
    }
    return float4(open / 16.0 * (sum / 32.0), 0, 0, 1);
}
#endif

#ifdef PASS_SKY
[[vk::binding(0, 0)]] DEPTH_TEXTURE scene_depth;
[[vk::binding(1, 0)]] ConstantBuffer<Params> params;
// the sky (no surface: the cleared reversed depth) at screen uv `at`, at its render pixel
float is_sky(float2 at) { return scene_depth_at(scene_depth, int2(clamp(at * params.render.zw, float2(0.0), params.render.zw - 1.0))) <= 0.0 ? 1.0 : 0.0; }
// PhysicalBloom.ts `skyMask`: 1 where any of the texel's four render pixels is sky
[shader("fragment")] float4 fragment(Out input) : SV_Target0 {
    float s = 0.0;
    for (int i = 0; i < 4; ++i) s = max(s, is_sky(input.uv + params.render.xy * float2((i & 1) == 0 ? -0.5 : 0.5, i < 2 ? -0.5 : 0.5)));
    return float4(s, 0, 0, 1);
}
#endif

#if defined(PASS_PREFILTER) || defined(PASS_DOWN)
// The 13-tap downsample's taps (texels off the destination texel's centre) and their shares
static const float3 TAPS[13] = {
    float3(0, 0, 0.125), float3(-1, -1, 0.125), float3(1, -1, 0.125), float3(-1, 1, 0.125), float3(1, 1, 0.125),
    float3(0, -2, 0.0625), float3(-2, 0, 0.0625), float3(2, 0, 0.0625), float3(0, 2, 0.0625),
    float3(-2, -2, 0.03125), float3(2, -2, 0.03125), float3(-2, 2, 0.03125), float3(2, 2, 0.03125),
};
#endif

#ifdef PASS_PREFILTER
[[vk::binding(0, 0)]] Texture2D<float4> source;
[[vk::binding(1, 0)]] Texture2D<float4> mask;
[[vk::binding(2, 0)]] Texture2D<float4> authored;
[[vk::binding(3, 0)]] Texture2D<float4> visibility;
[[vk::binding(4, 0)]] SamplerState linear_sampler;
[[vk::binding(5, 0)]] ConstantBuffer<Params> params;
// PhysicalBloom.ts `bloomKnee`: the soft knee and the cap on the exposed colour
float3 bloom_knee(float3 x, float T, float K, float k, float cap) {
    float b = max(x.r, max(x.g, x.b));
    float knee = clamp(b - T, 0.0, K * 2.0);
    float q = knee * knee / (K * 4.0);
    float3 y = x * (max(q, b - T - K) * k / max(b, 1e-6));
    float Y = luminance(y);
    return y * (cap * rsqrt(cap * cap + Y * Y));
}
// PhysicalBloom.ts `prefilter`: the taps' Karis averages, the land's and the sky's, each through
// its own threshold and cap, with the flare (and the authored glow) after them
[shader("fragment")] float4 fragment(Out input) : SV_Target0 {
    float2 at = input.uv;
    float3 land = 0.0, sky = 0.0; float lw = 0.0, sw = 0.0;
    for (int i = 0; i < 13; ++i) {
        float2 p = at + params.render.xy * TAPS[i].xy;
        float3 c = source.SampleLevel(linear_sampler, p, 0.0).rgb;
        float is_sky = mask.SampleLevel(linear_sampler, p, 0.0).r > 0.0 ? 1.0 : 0.0;
        float w = TAPS[i].z / (luminance(c) + 1.0);
        float ws = w * is_sky, wl = w - ws;
        land += c * wl; lw += wl; sky += c * ws; sw += ws;
    }
    float3 land_glow = bloom_knee(land / max(lw, 1e-30), params.land.x, max(params.land.y, 1e-4), params.land.z, params.land.w);
    float3 sky_glow = bloom_knee(sky / max(sw, 1e-30), params.sky.x, max(params.sky.y, 1e-4), params.sky.z, params.sky.w);
    float3 result = (land_glow * lw + sky_glow * sw) / (lw + sw);
    // LightShafts.ts `flare`: a Lorentzian in frame heights round the body's place on screen
    float2 offset = (at - params.flare_at.xy) * float2(params.flare_at.z, 1.0);
    float w = params.flare_at.w;
    result += params.flare.rgb * (visibility.Load(int3(0, 0, 0)).r / (dot(offset, offset) / (w * w) + 1.0));
    if (params.body.w > 0.5) result += authored.SampleLevel(linear_sampler, at, 0.0).rgb * params.flare.w;
    return float4(result, 1.0);
}
#endif

#ifdef PASS_DOWN
[[vk::binding(0, 0)]] Texture2D<float4> source;
[[vk::binding(1, 0)]] SamplerState linear_sampler;
// PhysicalBloom.ts `downsample`: the 13 taps of the level above at its texel
[shader("fragment")] float4 fragment(Out input) : SV_Target0 {
    uint w, h; source.GetDimensions(w, h);
    float2 texel = 1.0 / float2(w, h);
    float3 sum = 0.0;
    for (int i = 0; i < 13; ++i) sum += source.SampleLevel(linear_sampler, input.uv + texel * TAPS[i].xy, 0.0).rgb * TAPS[i].z;
    return float4(sum, 1.0);
}
#endif

#ifdef PASS_UP
struct Level { float4 values; }; // the level's weight, the smaller's (1 unless the widest), the output's factor
[[vk::binding(0, 0)]] Texture2D<float4> small;
[[vk::binding(1, 0)]] Texture2D<float4> base;
[[vk::binding(2, 0)]] SamplerState linear_sampler;
[[vk::binding(3, 0)]] ConstantBuffer<Level> level;
// PhysicalBloom.ts `upsample`: the level's own image at its weight and the tent of the level below's
[shader("fragment")] float4 fragment(Out input) : SV_Target0 {
    uint w, h; small.GetDimensions(w, h);
    float2 texel = 1.0 / float2(w, h), at = input.uv;
    float3 s = small.SampleLevel(linear_sampler, at, 0.0).rgb * 4.0;
    s += (small.SampleLevel(linear_sampler, at + texel * float2(-1, 0), 0.0).rgb + small.SampleLevel(linear_sampler, at + texel * float2(1, 0), 0.0).rgb
        + small.SampleLevel(linear_sampler, at + texel * float2(0, -1), 0.0).rgb + small.SampleLevel(linear_sampler, at + texel * float2(0, 1), 0.0).rgb) * 2.0;
    s += small.SampleLevel(linear_sampler, at + texel * float2(-1, -1), 0.0).rgb + small.SampleLevel(linear_sampler, at + texel * float2(1, -1), 0.0).rgb
        + small.SampleLevel(linear_sampler, at + texel * float2(-1, 1), 0.0).rgb + small.SampleLevel(linear_sampler, at + texel * float2(1, 1), 0.0).rgb;
    s = s / 16.0 * level.values.y;
    return float4((base.SampleLevel(linear_sampler, at, 0.0).rgb * level.values.x + s) * level.values.z, 0.0);
}
#endif
