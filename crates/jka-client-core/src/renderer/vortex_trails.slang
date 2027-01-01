// Condensation in the vortices off a flying vehicle's wingtips. The pressure deficit about a vortex, A / (r^2 + core^2),
// is aeronautic's (github.com/Romainlg29/aeronautic, MIT, (c) 2026 Romain Le Gall, release-licenses/aeronautic-MIT.txt:
// VaporField SideDeficit); its line integral through the tube is taken in closed form in place of a march.
struct Params {
    float4x4 inverse_view_projection;
    float4x4 view_projection;
    float4 eye;      // render units; w: half a pixel's size at 1 unit
    float4 target;   // 2 / size, exponent into the target's space, its largest value
    float4 to_sun;   // w: the deficit that condenses the day's air
    float4 sun;
    float4 sky;
};
[[vk::binding(0, 0)]] ConstantBuffer<Params> params;
#ifdef DJK_MSAA_DEPTH
[[vk::binding(1, 0)]] DepthTexture2DMS scene_depth;
#else
[[vk::binding(1, 0)]] DepthTexture2D scene_depth;
#endif

static const float UNITS = 40.0;     // map units per metre
static const float PI = 3.14159265;
static const float SPREAD = 0.27;    // how unevenly moist the air is, of the condensing deficit
static const float EDDY_M = 0.6;     // over this distance (VaporLook.EddyM)
static const float EXTINCTION = 75.0; // per metre and unit of deficit past condensing: droplets of 1 um
static const float MOST = 0.3;        // opacity a trail never passes
static const float ANISOTROPY = 0.75; // VaporLook.Anisotropy

struct RibbonIn {
    [[vk::location(0)]] float4 a : A;            // render units; w: seconds since it was shed
    [[vk::location(1)]] float4 b : B;
    [[vk::location(2)]] float4 tangent_a : C;    // w: A (m^2)
    [[vk::location(3)]] float4 tangent_b : D;
    [[vk::location(4)]] float4 core : E;         // core^2 at a and b (m^2)
};
struct RibbonOut {
    float4 clip : SV_Position;
    [[vk::location(0)]] float3 world : TEXCOORD0;
    [[vk::location(1)]] float3 tangent : TEXCOORD1;
    [[vk::location(2)]] float across : TEXCOORD2;
    [[vk::location(3)]] float4 tube : TEXCOORD3; // A, core^2, half the ribbon's width (m), how much of a pixel it fills
};

float visible_radius(float a, float core2, float needed) { return sqrt(max(a / needed - core2, 0.0)); }

[shader("vertex")]
RibbonOut vs_trail(RibbonIn input, uint index : SV_VulkanVertexID) {
    static const float2 corners[6] = {
        float2(-1.0, 0.0), float2(1.0, 0.0), float2(1.0, 1.0), float2(-1.0, 0.0), float2(1.0, 1.0), float2(-1.0, 1.0) };
    float2 corner = corners[index % 6u];
    bool end = corner.y > 0.5;
    float4 at = end ? input.b : input.a;
    float4 tangent = end ? input.tangent_b : input.tangent_a;
    float core2 = end ? input.core.y : input.core.x;
    float3 view = params.eye.xyz - at.xyz;
    float radius = visible_radius(tangent.w, core2, params.to_sun.w * (1.0 - SPREAD));
    float width = max(radius, length(view) * params.eye.w * 1.5 / UNITS);
    float3 side = cross(tangent.xyz, view);
    side = dot(side, side) > 1e-8 ? normalize(side) : float3(1.0, 0.0, 0.0);
    RibbonOut result;
    result.world = at.xyz + side * (corner.x * width * UNITS);
    result.clip = mul(float4(result.world, 1.0), params.view_projection);
    result.tangent = tangent.xyz;
    result.across = corner.x;
    result.tube = float4(tangent.w, core2, width, radius / width);
    return result;
}

float load_depth(float2 position, uint sample_index) {
#ifdef DJK_MSAA_DEPTH
    return scene_depth.Load(int2(position), int(sample_index));
#else
    return scene_depth.Load(int3(int2(position), 0));
#endif
}
float3 unproject(float2 position, float depth) {
    float2 ndc = position * params.target.xy * float2(1.0, -1.0) + float2(-1.0, 1.0);
    float4 h = mul(float4(ndc, depth, 1.0), params.inverse_view_projection);
    return h.xyz / h.w;
}
float hash(int3 p) {
    uint h = uint(p.x) * 374761393u + uint(p.y) * 668265263u + uint(p.z) * 2147483647u;
    h = (h ^ (h >> 13)) * 1274126177u;
    return float((h ^ (h >> 16)) & 65535u) / 65535.0;
}
float eddies(float3 p) {
    float3 cell = floor(p);
    float3 f = p - cell;
    f = f * f * (3.0 - 2.0 * f);
    int3 c = int3(cell);
    float low = lerp(lerp(hash(c), hash(c + int3(1, 0, 0)), f.x), lerp(hash(c + int3(0, 1, 0)), hash(c + int3(1, 1, 0)), f.x), f.y);
    float high = lerp(lerp(hash(c + int3(0, 0, 1)), hash(c + int3(1, 0, 1)), f.x), lerp(hash(c + int3(0, 1, 1)), hash(c + int3(1, 1, 1)), f.x), f.y);
    return lerp(low, high, f.z) * 2.0 - 1.0;
}

float4 trail(RibbonOut input, float depth) {
    float3 ray = input.world - params.eye.xyz;
    float range = length(ray);
    ray /= max(range, 1e-3);
    float3 metres = input.world / UNITS;
    float moist = 0.65 * eddies(metres / EDDY_M) + 0.35 * eddies(metres / (0.4 * EDDY_M));
    float needed = params.to_sun.w * (1.0 + SPREAD * moist);
    float strength = input.tube.x;
    float core2 = input.tube.y;
    float radius = visible_radius(strength, core2, needed);
    if (radius <= 0.0) { discard; }
    // A ribbon wider than its tube (a far one) shows the tube's middle, thinned to its share of the width.
    float across = abs(input.across) * (input.tube.w > 0.999 ? input.tube.z : 0.7 * radius);
    if (across >= radius) { discard; }
    float half_chord = sqrt(radius * radius - across * across);
    float s = sqrt(across * across + core2);
    float along = max(sqrt(max(1.0 - pow(dot(ray, normalize(input.tangent)), 2.0), 0.0)), 0.25);
    float path = 2.0 * (strength / s * atan(half_chord / s) - needed * half_chord) / along;
    float alpha = MOST * (1.0 - exp(-EXTINCTION / MOST * max(path, 0.0))) * min(input.tube.w, 1.0);
    // Softened where something stands in it, and at the eye.
    float behind = depth > 0.0 ? distance(unproject(input.clip.xy, depth), params.eye.xyz) - range : 1e6;
    alpha *= saturate(behind / (radius * UNITS) * 0.5 + 0.5) * smoothstep(0.3, 1.5, range / UNITS);
    if (alpha < 0.002) { discard; }
    float g = ANISOTROPY;
    float phase = (1.0 - g * g) / (4.0 * PI * pow(1.0 + g * g - 2.0 * g * dot(ray, params.to_sun.xyz), 1.5));
    // Once scattered, and the light that has lost its direction among the droplets.
    float3 color = params.sun.rgb * (0.6 * min(phase, 0.5) + 0.16) + params.sky.rgb;
    color = min(pow(max(color, 0.0), float3(params.target.z)), params.target.w);
    return float4(color * alpha, alpha);
}

// One look at the depth for the whole pixel: the vapor has no edges to resolve.
[shader("fragment")]
float4 fs_trail(RibbonOut input) : SV_Target0 { return trail(input, load_depth(input.clip.xy, 0u)); }
