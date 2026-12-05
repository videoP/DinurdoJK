// WP05 composed source translation; no native compiler/reflection results yet.
// Origin: sky_weather.clouds.shaders.bolt.wgsl.bolt_vertex
// Original upstream licenses apply (vendor/blue-water-sea-and-sky/LICENSE and shader notices).
// Matrices: transposed Slang representation, row_major ABI; WGSL M*v = mul(v,M).
typedef float2 DjkArray_float2_4[4];
typedef uint DjkArray_uint_6[6];
DjkArray_float2_4 make_DjkArray_float2_4(float2 a0, float2 a1, float2 a2, float2 a3) { DjkArray_float2_4 result = {a0, a1, a2, a3}; return result; }
DjkArray_uint_6 make_DjkArray_uint_6(uint a0, uint a1, uint a2, uint a3, uint a4, uint a5) { DjkArray_uint_6 result = {a0, a1, a2, a3, a4, a5}; return result; }

struct BoltVertex {
    float4 position : SV_Position;
    [[vk::location(0)]] float across : TEXCOORD0;
    [[vk::location(1)]] float along : TEXCOORD1;
    [[vk::location(2)]] float pixels : TEXCOORD2;
    [[vk::location(3)]] float sigma : TEXCOORD3;
    [[vk::location(4)]] float halo_sigma : TEXCOORD4;
    [[vk::location(5)]] float core : TEXCOORD5;
    [[vk::location(6)]] float halo : TEXCOORD6;
};

struct BoltUniforms {
    row_major float4x4 view;
    row_major float4x4 projection;
    float3 origin;
    float main;
    float2 screen;
    float branches;
    float padding;
};

[[vk::binding(0, 2)]] ConstantBuffer<BoltUniforms> bolt;

static const float NEAR = 1.0;

static const float MIN_SIGMA = 0.55;

static const float HALO_SIGMA = 5.0;

static const float HALO_WIDTHS = 4.0;

static const float SQRT_PI = 1.7724538509055159;

static const float HALO_SHARE = 0.15;

[shader("vertex")]
BoltVertex bolt_vertex(uint index : SV_VertexID, [[vk::location(0)]] float4 start : TEXCOORD0, [[vk::location(1)]] float4 end : TEXCOORD1) {
    var corners = make_DjkArray_float2_4(float2(-1.0, 0.0), float2(1.0, 0.0), float2(-1.0, 1.0), float2(1.0, 1.0));
    var order = make_DjkArray_uint_6(0u, 1u, 2u, 2u, 1u, 3u);
    let corner = corners[order[index % 6u]];
    let a = (mul(float4(bolt.origin + start.xyz, 0.0), bolt.view)).xyz;
    let b = (mul(float4(bolt.origin + end.xyz, 0.0), bolt.view)).xyz;
    let visible = a.z < -NEAR && b.z < -NEAR;
    let clip_a = mul(float4(a, 1.0), bolt.projection);
    let clip_b = mul(float4(b, 1.0), bolt.projection);
    let half_screen = bolt.screen * 0.5;
    let pixel_a = clip_a.xy / clip_a.w * half_screen;
    let pixel_b = clip_b.xy / clip_b.w * half_screen;
    let delta = pixel_b - pixel_a;
    let pixels = length(delta);
    let direction = select(pixels > 1e-3, delta / max(pixels, 1e-3), float2(0.0, 1.0));
    let normal = float2(-direction.y, direction.x);
    let focal = bolt.projection[1][1] * bolt.screen.y * 0.5;

    let width = start.w * focal / ((-a.z - b.z) * 0.5);
    let core_sigma = max(width * 0.5, MIN_SIGMA);
    let glow_sigma = max(HALO_SIGMA, width * HALO_WIDTHS);
    let reach = max(core_sigma, glow_sigma) * 2.5;
    let pixel = lerp(pixel_a, pixel_b, corner.y) + normal * (corner.x * reach) + direction * ((corner.y * 2.0 - 1.0) * reach);
    let clip = lerp(clip_a, clip_b, corner.y);

    let light = select(end.w > 0.0, bolt.main * end.w, bolt.branches * -end.w);
    BoltVertex djk_out = {};
    djk_out.core = light * width / (core_sigma * SQRT_PI);
    djk_out.halo = light * width * HALO_SHARE / (glow_sigma * SQRT_PI);
    djk_out.across = corner.x * reach;
    djk_out.along = corner.y * pixels + (corner.y * 2.0 - 1.0) * reach;
    djk_out.pixels = pixels;
    djk_out.sigma = core_sigma;
    djk_out.halo_sigma = glow_sigma;

    let depth = max(clip.z, clip.w * 1e-7);
    djk_out.position = select(visible, float4(pixel / half_screen * clip.w, depth, clip.w), float4(0.0, 0.0, 2.0, 1.0));
    return djk_out;
}
