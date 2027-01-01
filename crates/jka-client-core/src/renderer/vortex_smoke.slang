// r_vehicleVortexSmoke: smoke in the vortices off a vehicle's wingtips. Fluid Ninja's solver (jka_ninja::TrailSmoke)
// moves it as a flat sheet along the path. A ribbon that faces the eye shows that sheet, and over it the same smoke
// wound once around the vortex, which widens and turns with age: four reads of the field for a pixel.
struct Params {
    float4x4 inverse_view_projection;
    float4x4 view_projection;
    float4 eye;      // render units
    float4 target;   // 2 / size, exponent into the target's space, its largest value
    float4 to_sun;   // w: how much of the densest smoke shows, 1 as made
    float4 sun;
    float4 sky;
};
[[vk::binding(0, 0)]] ConstantBuffer<Params> params;
#ifdef DJK_MSAA_DEPTH
[[vk::binding(1, 0)]] DepthTexture2DMS scene_depth;
#else
[[vk::binding(1, 0)]] DepthTexture2D scene_depth;
#endif
[[vk::binding(2, 0)]] Texture2D<float4> field;
[[vk::binding(3, 0)]] SamplerState field_clamp;

static const float PI = 3.14159265;
static const float OPACITY = 2.2;       // optical depth of the densest smoke
static const float MOST = 0.75;         // opacity it never passes

struct RibbonIn {
    [[vk::location(0)]] float4 a : A;            // render units; w: along the field
    [[vk::location(1)]] float4 b : B;
    [[vk::location(2)]] float4 tangent_a : C;    // w: half the width
    [[vk::location(3)]] float4 tangent_b : D;
    [[vk::location(4)]] float4 smoke : E;        // how far it has turned, and how much shows, at a and b
    [[vk::location(5)]] float4 lane : F;         // its start and height in the field, cells of the field per unit over its length
};
struct RibbonOut {
    float4 clip : SV_Position;
    [[vk::location(0)]] float3 world : TEXCOORD0;
    [[vk::location(1)]] float3 tangent : TEXCOORD1;
    [[vk::location(2)]] float3 side : TEXCOORD2;
    [[vk::location(3)]] float2 across : TEXCOORD3; // from the middle, and half the width there
    [[vk::location(4)]] float3 smoke : TEXCOORD4;  // along the field, turned, shows
    [[vk::location(5)]] nointerpolation float3 lane : TEXCOORD5;
};

[shader("vertex")]
RibbonOut vs_smoke(RibbonIn input, uint index : SV_VulkanVertexID) {
    static const float2 corners[6] = {
        float2(-1.0, 0.0), float2(1.0, 0.0), float2(1.0, 1.0), float2(-1.0, 0.0), float2(1.0, 1.0), float2(-1.0, 1.0) };
    float2 corner = corners[index % 6u];
    bool end = corner.y > 0.5;
    float4 at = end ? input.b : input.a;
    float4 tangent = end ? input.tangent_b : input.tangent_a;
    float3 side = cross(tangent.xyz, params.eye.xyz - at.xyz);
    side = dot(side, side) > 1e-8 ? normalize(side) : float3(1.0, 0.0, 0.0);
    RibbonOut result;
    result.world = at.xyz + side * (corner.x * tangent.w);
    result.clip = mul(float4(result.world, 1.0), params.view_projection);
    result.tangent = tangent.xyz;
    result.side = side;
    result.across = float2(corner.x * tangent.w, tangent.w);
    result.smoke = end ? float3(at.w, input.smoke.y, input.smoke.w) : float3(at.w, input.smoke.x, input.smoke.z);
    result.lane = input.lane.xyz;
    return result;
}

float load_depth(float2 position) {
#ifdef DJK_MSAA_DEPTH
    return scene_depth.Load(int2(position), 0);
#else
    return scene_depth.Load(int3(int2(position), 0));
#endif
}
float smoke_field(float3 lane, float along, float across) {
    return max(field.SampleLevel(field_clamp, float2(along, lane.x + lane.y * across), 0.0).z, 0.0);
}
// The sheet as it lies: its ragged edges are those of the ribbon.
float sheet(float3 lane, float along, float x) { return smoke_field(lane, along, 0.5 + 0.44 * clamp(x, -1.1, 1.1)); }
// The near side of the roll, the same on both sides of its seam.
float roll(float3 lane, float along, float x, float turned) {
    float around = (asin(clamp(x, -1.0, 1.0)) - turned) / PI;
    around = abs(around - 2.0 * floor(around * 0.5) - 1.0);
    return smoke_field(lane, along, 0.2 + 0.6 * around);
}

[shader("fragment")]
float4 fs_smoke(RibbonOut input) : SV_Target0 {
    float x = input.across.x / max(input.across.y, 1e-3);
    if (abs(x) >= 1.0 || input.smoke.z <= 0.0) { discard; }
    float flat_smoke = sheet(input.lane, input.smoke.x, x);
    if (flat_smoke < 0.01) { discard; }
    float3 ray = input.world - params.eye.xyz;
    float range = length(ray);
    ray /= max(range, 1e-3);
    float3 tangent = normalize(input.tangent);
    float3 side = normalize(input.side);
    float round = sqrt(1.0 - x * x);
    // Towards the sun, over the ribbon.
    float2 sunwards = float2(dot(params.to_sun.xyz, tangent), dot(params.to_sun.xyz, side)) * 0.3;
    float along = input.smoke.x + sunwards.x * input.across.y * input.lane.z;
    float folds = roll(input.lane, input.smoke.x, x, input.smoke.y);
    float folds_before = roll(input.lane, along, x + sunwards.y, input.smoke.y);
    float sheet_before = sheet(input.lane, along, x + sunwards.y);
    float slant = max(sqrt(max(1.0 - pow(dot(ray, tangent), 2.0), 0.0)), 0.5);
    float thick = pow(flat_smoke, 0.75) * (0.35 + folds) * sqrt(round) / slant;
    float alpha = MOST * (1.0 - exp(-OPACITY / MOST * params.to_sun.w * thick)) * input.smoke.z;
    // Softened where something stands in it, and at the eye.
    float depth = load_depth(input.clip.xy);
    if (depth > 0.0) {
        float2 ndc = input.clip.xy * params.target.xy * float2(1.0, -1.0) + float2(-1.0, 1.0);
        float4 h = mul(float4(ndc, depth, 1.0), params.inverse_view_projection);
        alpha *= saturate((distance(h.xyz / h.w, params.eye.xyz) - range) / input.across.y * 0.5 + 0.5);
    }
    alpha *= smoothstep(12.0, 80.0, range);
    if (alpha < 0.002) { discard; }
    // Lit as the round roll it is, its folds by what lies before them.
    float3 normal = side * x - ray * round;
    float facing = saturate(0.55 + 0.45 * dot(normal, params.to_sun.xyz));
    float open = exp(-0.9 * sheet_before) * saturate(1.0 + 1.6 * (folds - folds_before));
    float cosine = dot(ray, params.to_sun.xyz);
    float phase = (1.0 - 0.25) / (4.0 * PI * pow(1.25 - cosine, 1.5));
    float3 color = params.sun.rgb * (facing * open * (0.22 + 0.7 * phase) + 0.03) + params.sky.rgb * (0.6 + 0.4 * facing);
    color = min(pow(max(color, 0.0), float3(params.target.z)), params.target.w);
    return float4(color * alpha, alpha);
}
