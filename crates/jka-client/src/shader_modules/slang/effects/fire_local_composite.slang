// WP06: runtime-composed source candidate: fire_local_composite
// Independent entry compilation; source ABI only, see port.json.
#include "composed_helpers.slang"
struct Filter {
    float4 axis_tint;
    float4 taps[32];
};
[[vk::binding(0, 0)]] Texture2D<float4> source_image : register(t0, space0);
[[vk::binding(1, 0)]] Texture2D<float4> coarser_bloom : register(t1, space0);
[[vk::binding(2, 0)]] SamplerState bilinear : register(s2, space0);
[[vk::binding(3, 0)]] ConstantBuffer<Filter> blur_uniform : register(b3, space0);

struct Vertex {
    float4 position : SV_Position;
    [[vk::location(0)]] float2 uv : TEXCOORD0;
};
Vertex djk_make_Vertex(float4 p_position, float2 p_uv) { Vertex v; v.position = p_position; v.uv = p_uv; return v; }

[shader("vertex")]
Vertex fullscreen(uint index : SV_VertexID) {
    let uv = float2(float((index << 1u) & 2u), float(index & 2u));
    return djk_make_Vertex(float4(2.0 * uv.x - 1.0, 1.0 - 2.0 * uv.y, 0.0, 1.0), uv);
}

float3 read_source(float2 uv) {
    return source_image.SampleLevel(bilinear, uv, 0.0).rgb;
}

[shader("fragment")]
float4 half_res(Vertex input) : SV_Target0 {
    return float4(read_source(input.uv), 0.0);
}

[shader("fragment")]
float4 extract(Vertex input) : SV_Target0 {
    
    let color = read_source(input.uv);
    let luma = dot(float3(0.2126, 0.7152, 0.0722), color);
    return float4(color * clamp((luma - 1.0) * 0.5, 0.0, 1.0), 0.0);
}

[shader("fragment")]
float4 downsample(Vertex input) : SV_Target0 {
    
    let texel = 1.0 / float2(djk_dimensions(source_image));
    let a = read_source(input.uv - texel);
    let b = read_source(input.uv + texel);
    let c = read_source(input.uv + float2(texel.x, -texel.y));
    let d = read_source(input.uv + float2(-texel.x, texel.y));
    return float4(max((a + b + c + d) * 0.25, float3(0.0)), 0.0);
}

[shader("fragment")]
float4 gaussian(Vertex input) : SV_Target0 {
    var sum = float3(0.0);
    for (var index = 0u; index < 32u; index++) {
        let tap = blur_uniform.taps[index].xy;
        if ((tap.y <= 0.0)) { break; }
        sum += read_source(input.uv + tap.x * blur_uniform.axis_tint.xy) * tap.y;
    }
    if ((blur_uniform.axis_tint.w != 0.0)) {
        sum += coarser_bloom.SampleLevel(bilinear, input.uv, 0.0).rgb;
    }
    return float4(sum, 0.0);
}

static const float3x3 DEMO_RGB_TO_AP1 = transpose(float3x3(float3(0.6130974024, 0.0701937225, 0.0206155929), float3(0.3395231461, 0.9163538791, 0.1095697729), float3(0.0473794514, 0.0134523986, 0.8698146341)));

static const float3x3 DEMO_AP1_TO_RGB = transpose(float3x3(float3(1.7050509926, -0.1302564175, -0.0240033568), float3(-0.6217921205, 1.1408047365, -0.1289689761), float3(-0.0832588722, -0.0105483190, 1.1529723328)));

static const float3x3 DEMO_AP0_TO_AP1 = transpose(float3x3(float3(1.4514393161, -0.0765537733, 0.0083161484), float3(-0.2365107469, 1.1762296998, -0.0060324498), float3(-0.2149285693, -0.0996759264, 0.9977163014)));

static const float3x3 DEMO_AP1_TO_AP0 = transpose(float3x3(float3(0.6954522413, 0.0447945634, -0.0055258826), float3(0.1406786965, 0.8596711184, 0.0040252103), float3(0.1638690622, 0.0955343182, 1.0015006722)));

static const float3x3 DEMO_EXPAND = transpose(float3x3(float3(1.3704123718, -0.0834334917, -0.0257933209), float3(-0.3292921877, 1.0970927480, -0.0986257988), float3(-0.0636831194, -0.0108613795, 1.2036949526)));

static const float3x3 DEMO_BLUE = transpose(float3x3(float3(0.9386393778, 0.0000000001, 0.0000000000), float3(0.0000000001, 0.8307941329, -0.0000000000), float3(0.0613606221, 0.1692058671, 1.0000000000)));

static const float3x3 DEMO_BLUE_INV = transpose(float3x3(float3(1.0653748754, -0.0000003455, 0.0000000199), float3(0.0000014468, 1.2036635244, 0.0000000212), float3(-0.0653710053, -0.2036677199, 0.9999996001)));

static const float3 DEMO_AP1_LUMA = float3(0.2722287168, 0.6740817658, 0.0536895174);

float3 ninja_demo_film(float3 linear_color) {
    var ap1 = mul(DEMO_RGB_TO_AP1, linear_color);
    let luma = dot(ap1, DEMO_AP1_LUMA);
    if ((luma == 0.0)) { return float3(0.0); }
    let chroma = ap1 / luma - float3(1.0);
    let expand = (1.0 - exp2(-4.0 * dot(chroma, chroma))) * (1.0 - exp2(-4.0 * luma * luma));
    ap1 = lerp(ap1, mul(DEMO_EXPAND, ap1), expand);
    ap1 = lerp(ap1, mul(DEMO_BLUE, ap1), 0.6);

    var ap0 = mul(DEMO_AP1_TO_AP0, ap1);
    let hi = max(ap0.r, max(ap0.g, ap0.b));
    let lo = min(ap0.r, min(ap0.g, ap0.b));
    let saturation = (max(hi, 1.0e-10) - max(lo, 1.0e-10)) / max(hi, 0.01);
    let radius = sqrt(max(0.0, ap0.b * (ap0.b - ap0.g) + ap0.g * (ap0.g - ap0.r) + ap0.r * (ap0.r - ap0.b)));
    let yc = (ap0.r + ap0.g + ap0.b + 1.75 * radius) / 3.0;
    let glow_x = (saturation - 0.4) / 0.2;
    let glow_t = max(1.0 - abs(0.5 * glow_x), 0.0);
    let gain = 0.025 * (1.0 + sign(glow_x) * (1.0 - glow_t * glow_t));
    var glow = gain;
    if ((yc >= 0.16)) {
        glow = 0.0;
    } else if ((yc > 0.08 * (2.0 / 3.0))) {
        glow *= 0.08 / yc - 0.5;
    }
    ap0 *= 1.0 + glow;
    var hue = 0.0;
    if ((ap0.r != ap0.g || ap0.g != ap0.b)) {
        hue = degrees(atan2(sqrt(3.0) * (ap0.g - ap0.b), 2.0 * ap0.r - ap0.g - ap0.b));
    }
    let red = smoothstep(0.0, 1.0, 1.0 - abs(2.0 * hue / 135.0));
    ap0.r += red * red * saturation * (0.03 - ap0.r) * (1.0 - 0.82);

    let working = max(mul(DEMO_AP0_TO_AP1, ap0), float3(0.0));
    let pre = lerp(float3(dot(working, DEMO_AP1_LUMA)), working, 0.96);
    let log_color = log2(max(pre, float3(1.0e-20))) * 0.3010299956639812;

    let slope = 0.88;
    let toe_scale = 1.0 - 0.55;
    let shoulder_scale = 1.04 - 0.26;
    let bt = 0.18 / toe_scale - 1.0;
    let toe_match = -0.744727494896694 - 0.5 * log((1.0 + bt) / (1.0 - bt)) * (toe_scale / slope);
    let straight_match = (1.0 - 0.55) / slope - toe_match;
    let shoulder_match = 0.26 / slope - straight_match;
    let straight = slope * (log_color + straight_match);
    let toe = (2.0 * toe_scale) / (1.0 + exp((-2.0 * slope / toe_scale) * (log_color - toe_match)));
    let shoulder = 1.04 - (2.0 * shoulder_scale) / (1.0 + exp((2.0 * slope / shoulder_scale) * (log_color - shoulder_match)));
    let toe_branch = djk_select(straight, toe, log_color < float3(toe_match));
    let shoulder_branch = djk_select(straight, shoulder, log_color > float3(shoulder_match));
    var amount = clamp((log_color - toe_match) / (shoulder_match - toe_match), float3(0.0), float3(1.0));
    if ((shoulder_match < toe_match)) { amount = 1.0 - amount; }
    amount = (3.0 - 2.0 * amount) * amount * amount;
    let mapped = lerp(toe_branch, shoulder_branch, amount);
    var tone = max(lerp(float3(dot(mapped, DEMO_AP1_LUMA)), mapped, 0.93), float3(0.0));
    tone = lerp(tone, mul(DEMO_BLUE_INV, tone), 0.6);
    return max(float3(0.0), mul(DEMO_AP1_TO_RGB, tone));
}

[shader("fragment")]
float4 composite(Vertex input) : SV_Target0 {
                    let fire = source_image.Load(int3(int2(input.position.xy), 0));
                    let bloom = coarser_bloom.SampleLevel(bilinear, input.uv, 0.0).rgb;
                    let color = fire.rgb + bloom;
                    if ((fire.a == 0.0 && all(color == float3(0.0)))) { discard; }
                    return float4(ninja_demo_film(color), fire.a);
                }
                
                [shader("fragment")]
float4 composite_resampled(Vertex input) : SV_Target0 {
                    let fire = source_image.SampleLevel(bilinear, input.uv, 0.0);
                    let bloom = coarser_bloom.SampleLevel(bilinear, input.uv, 0.0).rgb;
                    let color = fire.rgb + bloom;
                    if ((fire.a == 0.0 && all(color == float3(0.0)))) { discard; }
                    return float4(ninja_demo_film(color), fire.a);
                }
