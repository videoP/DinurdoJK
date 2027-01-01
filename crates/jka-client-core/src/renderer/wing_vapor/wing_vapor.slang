// r_vehicleWingVapor: vapor over the wings of a vehicle that turns hard. It lies on them as the ground fog lies on the
// ground: a small map seen from above (map.rs) says where the layer starts, how strong it is and how high it reaches,
// and a few pieces of the ray, each summed over its height at once, make up the fog. Two reads for each end of a piece.
// Lengths are metres in the vehicle's frame: x aft, y up, z out along a wing.
struct Params {
    float4x4 inverse_view_projection;
    float4 rect;     // on screen: left, bottom, right, top
    float4 eye;      // w: how much of the layer's strength the turn brings out
    float4 aft;      // the frame's axes in the world; w: opacity
    float4 up;       // w: how far the air has gone by, in repeats of the noise
    float4 across;   // w: its own place in the noise
    float4 low;      // the box; w: 1 / the map's length
    float4 high;     // w: 1 / its breadth
    float4 target;   // 2 / size, exponent into the target's space, its largest value
    float4 to_sun;
    float4 sun;
    float4 sky;
    float4 eye_world; // render units; w: texels of the map in a metre
};
[[vk::binding(0, 0)]] ConstantBuffer<Params> params;
#ifdef DJK_MSAA_DEPTH
[[vk::binding(1, 0)]] DepthTexture2DMS scene_depth;
#else
[[vk::binding(1, 0)]] DepthTexture2D scene_depth;
#endif
[[vk::binding(2, 0)]] Texture2D<float4> wing_map; // r where the layer lies, g its strength, b its reach
[[vk::binding(3, 0)]] SamplerState map_clamp;
[[vk::binding(4, 0)]] Texture3D<float4> noise;
[[vk::binding(5, 0)]] SamplerState noise_repeat;

static const float PI = 3.14159265;
static const float UNITS = 40.0;
static const int PIECES = 6;             // of a ray
static const float MOST = 0.32;           // opacity it never passes
static const float THICKNESS = 6.0;      // optical depth of a metre of it at its densest
static const float PATCHES = 0.65;       // how much the noise takes and gives
// Cells of the noise in a repeat, and their length along the flight and across it, as in mod.rs.
static const float CELLS = 12.0;
static const float NOISE_TEXELS = 64.0;
static const float STREAK = 1.6;
static const float EDDY = 0.6;

[shader("vertex")]
float4 vs_vapor(uint index : SV_VulkanVertexID) : SV_Position {
    static const float2 corners[6] = { float2(0.0, 0.0), float2(1.0, 0.0), float2(0.0, 1.0), float2(0.0, 1.0), float2(1.0, 0.0), float2(1.0, 1.0) };
    return float4(lerp(params.rect.xy, params.rect.zw, corners[index % 6u]), 0.5, 1.0);
}

float load_depth(float2 position) {
#ifdef DJK_MSAA_DEPTH
    return scene_depth.Load(int2(position), 0);
#else
    return scene_depth.Load(int3(int2(position), 0));
#endif
}

struct Layer { float height; float top; float strength; }; // over its foot; how high it is there

Layer layer_at(float3 p, float2 lods) {
    float4 wing = wing_map.SampleLevel(map_clamp, float2((p.x - params.low.x) * params.low.w, abs(p.z) * params.high.w), lods.x);
    float patches = noise.SampleLevel(noise_repeat, float3(p.x / STREAK, p.y / EDDY, p.z / EDDY) / CELLS + float3(-params.up.w, params.across.w, params.across.w), lods.y).r;
    float ratio = wing.g * params.eye.w * (1.0 + PATCHES * (patches * 2.0 - 1.0));
    Layer o;
    o.height = p.y - wing.r;
    // The bell of the field, cut off where nothing condenses.
    o.top = wing.b * sqrt(log(max(ratio, 1.0)));
    o.strength = 1.0 - exp(-0.4 * max(ratio - 1.0, 0.0));
    return o;
}

// The falloff k * k * (3 - 2 * k), added up from the top (k = 0) down.
float fallen(float k) { return k * k * k * (1.0 - 0.5 * k); }

[shader("fragment")]
float4 fs_vapor(float4 position : SV_Position) : SV_Target0 {
    float2 ndc = position.xy * params.target.xy * float2(1.0, -1.0) + float2(-1.0, 1.0);
    float4 seen = mul(float4(ndc, 0.5, 1.0), params.inverse_view_projection);
    float3 ray = normalize(seen.xyz / seen.w - params.eye_world.xyz);
    float3 way = float3(dot(ray, params.aft.xyz), dot(ray, params.up.xyz), dot(ray, params.across.xyz));
    way = lerp(way, float3(1e-6), step(abs(way), float3(1e-6)));
    float3 low = (params.low.xyz - params.eye.xyz) / way;
    float3 high = (params.high.xyz - params.eye.xyz) / way;
    float3 nearer = min(low, high);
    float3 farther = max(low, high);
    float enter = max(max(max(nearer.x, nearer.y), nearer.z), 0.0);
    float leave = min(min(farther.x, farther.y), farther.z);
    if (leave <= enter) { discard; }
    float depth = load_depth(position.xy);
    if (depth > 0.0) {
        float4 h = mul(float4(ndc, depth, 1.0), params.inverse_view_projection);
        leave = min(leave, distance(h.xyz / h.w, params.eye_world.xyz) / UNITS);
        if (leave <= enter) { discard; }
    }

    float cosine = dot(ray, params.to_sun.xyz);
    float phase = (1.0 - 0.25) / (4.0 * PI * pow(1.25 - cosine, 1.5));
    float climb = max(dot(params.to_sun.xyz, params.up.xyz), 0.25);
    float run = (leave - enter) / float(PIECES);
    // Read as blurred as the pieces are long, or their ends would show as stripes along the wing.
    // The noise less so: what it tears has to stay torn.
    float2 lods = max(log2(float2(run * length(way.xz) * params.eye_world.w, run * NOISE_TEXELS / (CELLS * EDDY))) - float2(0.5, 2.0), 0.0);
    Layer a = layer_at(params.eye.xyz + way * enter, lods);
    float through = 1.0;
    float3 light = float3(0.0);
    for (int i = 0; i < PIECES; i++) {
        if (through < 0.01) { break; }
        float t = enter + run * float(i + 1);
        Layer b = layer_at(params.eye.xyz + way * t, lods);
        float top = 0.5 * (a.top + b.top);
        float strength = 0.5 * (a.strength + b.strength);
        float foot = min(a.height, b.height);
        float head = max(a.height, b.height);
        if (strength > 0.0 && top > 0.01 && foot < top && head > 0.0) {
            // What of the layer lies between the two heights, over the piece of the ray that joins them.
            float rise = max(head - foot, 0.02 * top);
            float under = max(foot, 0.0) / top;
            float over = min(max(foot + rise, 0.0) / top, 1.0);
            float share = top * (fallen(1.0 - under) - fallen(1.0 - over)) / rise;
            float amount = THICKNESS * params.aft.w * strength * share * run * smoothstep(0.3, 2.0, t);
            float left = through * exp(-amount);
            // Lit through what lies over it.
            float middle = 0.5 * (under + over);
            float over_it = 0.5 * THICKNESS * params.aft.w * strength * top * (1.0 - middle) * (1.0 - middle) / climb;
            float shade = 0.5 * exp(-over_it) + 0.5 * exp(-0.25 * over_it); // straight, and from drop to drop
            float3 color = params.sun.rgb * (shade * (0.22 + 0.7 * phase) + 0.05) + params.sky.rgb * (0.6 + 0.4 * middle);
            light += color * (through - left);
            through = left;
        }
        a = b;
    }
    float covered = 1.0 - through;
    if (covered < 0.003) { discard; }
    float alpha = MOST * (1.0 - pow(max(through, 1e-4), 1.0 / MOST));
    float3 color = min(pow(max(light / covered, 0.0), float3(params.target.z)), params.target.w);
    return float4(color * alpha, alpha);
}
