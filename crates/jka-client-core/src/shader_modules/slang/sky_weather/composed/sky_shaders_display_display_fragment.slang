// WP05 composed source translation; no native compiler/reflection results yet.
// Origin: sky_weather.sky.shaders.display.wgsl.display_fragment
// Original upstream licenses apply (vendor/blue-water-sea-and-sky/LICENSE and shader notices).
// Matrices: transposed Slang representation, row_major ABI; WGSL M*v = mul(v,M).
float4 djk_load(Texture2D<float4> tex, int2 coord, int lod) { return tex.Load(int3(coord,lod)); }

[[vk::binding(0, 0)]] Texture2D<float4> radiance_map;

static const float LOOK_EXPOSURE = 0.9;

float luminance(float3 c) {
    return dot(c, float3(0.2126, 0.7152, 0.0722));
}

static const float LOOK_SATURATION = 1.0;

static const float MIDDLE_GRAY = 0.18;

static const float LOOK_CONTRAST = 1.25;

float3 display_grade(float3 radiance, float exposure) {
    let exposed = radiance * (exposure * LOOK_EXPOSURE);
    let lum = max(luminance(exposed), 1e-5);
    return max(lerp(float3(lum), exposed, LOOK_SATURATION), float3(0.0)) * pow(lum / MIDDLE_GRAY, LOOK_CONTRAST - 1.0);
}

struct Display {
    float exposure;
    float grade;
    float padding_b;
    float padding_c;
};

[[vk::binding(1, 0)]] ConstantBuffer<Display> display;

float3 agx_contrast(float3 x) {
    let x2 = x * x;
    let x4 = x2 * x2;
    return 15.5 * x4 * x2 - 40.14 * x4 * x + 31.96 * x4 - 6.868 * x2 * x + 0.4298 * x2 + 0.1191 * x - 0.00232;
}

float3 agx(float3 color) {
    let srgb_to_rec2020 = float3x3(
        float3(0.6274, 0.0691, 0.0164), float3(0.3293, 0.9195, 0.0880), float3(0.0433, 0.0113, 0.8956));
    let rec2020_to_srgb = float3x3(
        float3(1.6605, -0.1246, -0.0182), float3(-0.5876, 1.1329, -0.1006), float3(-0.0728, -0.0083, 1.1187));
    let inset = float3x3(
        float3(0.856627153315983, 0.137318972929847, 0.11189821299995),
        float3(0.0951212405381588, 0.761241990602591, 0.0767994186031903),
        float3(0.0482516061458583, 0.101439036467562, 0.811302368396859));
    let outset = float3x3(
        float3(1.1271005818144368, -0.1413297634984383, -0.14132976349843826),
        float3(-0.11060664309660323, 1.157823702216272, -0.11060664309660294),
        float3(-0.016493938717834573, -0.016493938717834257, 1.2519364065950405));
    let min_ev = -12.47393;
    let max_ev = 4.026069;
    var c = mul(color, srgb_to_rec2020);
    c = mul(c, inset);
    c = max(c, float3(1e-10));
    c = log2(c);
    c = clamp((c - min_ev) / (max_ev - min_ev), float3(0.0), float3(1.0));
    c = agx_contrast(c);
    c = mul(c, outset);
    c = pow(max(float3(0.0), c), float3(2.2));
    c = mul(c, rec2020_to_srgb);
    return clamp(c, float3(0.0), float3(1.0));
}

[shader("fragment")]
float4 display_fragment(float4 position : SV_Position) : SV_Target0 {
    let radiance = djk_load(radiance_map, int2(position.xy), 0).rgb;
    let graded = select(display.grade > 0.5, display_grade(radiance, display.exposure), radiance);
    return float4(agx(graded), 1.0);
}
