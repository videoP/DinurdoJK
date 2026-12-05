// WP05 composed source translation; no native compiler/reflection results yet.
// Origin: sky_weather.clouds.shaders.haze.wgsl.haze_fragment
// Original upstream licenses apply (vendor/blue-water-sea-and-sky/LICENSE and shader notices).
// Matrices: transposed Slang representation, row_major ABI; WGSL M*v = mul(v,M).
uint2 djk_dimensions(Texture2D<float4> tex, uint lod = 0) { uint w,h, levels; tex.GetDimensions(lod,w,h,levels); return uint2(w,h); }
float4 djk_load(Texture2D<float4> tex, int2 coord, int lod) { return tex.Load(int3(coord,lod)); }
uint2 djk_dimensions(Texture2D<float> tex, uint lod = 0) { uint w,h, levels; tex.GetDimensions(lod,w,h,levels); return uint2(w,h); }
float djk_load(Texture2D<float> tex, int2 coord, int lod) { return tex.Load(int3(coord,lod)); }

struct HazeVertex {
    float4 position : SV_Position;
    [[vk::location(0)]] float3 ray : TEXCOORD0;
    [[vk::location(1)]] float3 tint : TEXCOORD1;
};

[[vk::binding(0, 2)]] Texture2D<float4> scene_color;

struct PostUniforms {
    row_major float4x4 inverse_projection;
    row_major float4x4 camera_world;
    float haze_strength;
    float haze_height;
    float haze_ceiling;
    float lightning;
    float grey;
    float padding_a;
    float padding_b;
    float padding_c;
    float3 bolt_direction;
    float spare;
    float3 forward;
    float spare_too;
};

[[vk::binding(0, 0)]] ConstantBuffer<PostUniforms> post;

static const float LONGEST = 30000.0;

[[vk::binding(1, 2)]] Texture2D<float> scene_depth;

static const float RAIN_VISIBILITY = 1800.0;

float luminance(float3 c) {
    return dot(c, float3(0.2126, 0.7152, 0.0722));
}

static const float DESATURATE = 0.35;

float phase(float cosine, float g) {
    return (1.0 - g * g) / (4.0 * 3.141592653589793) / pow(max(1.0 + g * g - cosine * 2.0 * g, 1e-4), 1.5);
}

static const float AIR_LIGHTNING_G = 0.6;

static const float AIR_LIGHTNING = 0.12;

static const float LIFT = 0.18;

[shader("fragment")]
float4 haze_fragment(HazeVertex djk_in) : SV_Target0 {
    let pixel = int2(djk_in.position.xy);
    var color = djk_load(scene_color, pixel, 0);
    if (post.haze_strength > 0.0) {
        let ray = normalize(djk_in.ray);
        var rain = min(select(ray.y < 0.0, post.haze_height / max(-ray.y, 1e-4), post.haze_ceiling / max(ray.y, 0.02)), LONGEST);

        let depth_size = djk_dimensions(scene_depth);
        let depth = djk_load(scene_depth, min(uint2(djk_in.position.xy), depth_size - 1u), 0);
        if (depth > 0.0) {
            let uv = djk_in.position.xy / float2(depth_size);
            let h = mul(float4(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, depth, 1.0), post.inverse_projection);
            rain = min(rain, length(h.xyz / h.w));
        }
        let veil = (1.0 - exp(rain / -RAIN_VISIBILITY)) * post.haze_strength;
        let grey = lerp(color.rgb, float3(luminance(color.rgb)), veil * DESATURATE);
        var lit = djk_in.tint;
        if (post.lightning > 0.0) {
            lit += float3(0.8, 0.87, 1.0) * (post.lightning * phase(dot(ray, post.bolt_direction), AIR_LIGHTNING_G) * AIR_LIGHTNING);
        }
        color = float4(lerp(grey, lit, veil * LIFT), color.a);
    }
    return color;
}
