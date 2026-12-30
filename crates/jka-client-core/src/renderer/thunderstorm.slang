// Lightning over the finished scene (thunderstorm.rs): its light on the map, its glow in the clouds, its channels.
// The channel's core and halo are ported from web/bolts.js of "Tornado (three.js)", Copyright (c) 2026 crossps, MIT.
// `flash_light` and the channel's leader are ported from Ponlai (Clouds.ts `flashAt`, Lightning.ts),
// Copyright (c) 2026 Hubery, Copyright (c) 2026 Anthony Ibrahim, MIT.
struct Bolt { float4 anchor, state, color; }; // xyz origin, w cloud base; age, channel, branches, leader; rgb
struct Params {
    float4x4 inverse_view_projection;
    float4x4 view_projection;
    float4 eye;         // xyz, w metres a pixel covers one metre off
    float4 target;      // xy 2 / target size, z 1 = linear, 1 / 2.2 = display values, w largest value it holds
    float4 roof;        // sky cover field: xy origin, zw scale (0 = none)
    float4 land;        // rgb light on the map, w unused
    float4 toward;      // xyz toward the light, w cloud base height
    float4 cloud_wind;  // the cached clouds' shell offset, w its height
    float4 cloud;       // x 1 = `clouds` holds cached clouds, y cloud cover without them, z flash brightness
    float4 flash_at[4]; // xyz, w reach
    float4 flash_color[4];
    Bolt bolts[2];
};
[[vk::binding(0, 0)]] ConstantBuffer<Params> params;
#ifdef DJK_MSAA_DEPTH
[[vk::binding(1, 0)]] DepthTexture2DMS scene_depth;
#else
[[vk::binding(1, 0)]] DepthTexture2D scene_depth;
#endif
[[vk::binding(2, 0)]] Texture2D<float4> sky_cover;
[[vk::binding(3, 0)]] SamplerState linear_clamp;
[[vk::binding(4, 0)]] Texture2DArray<float4> clouds;

static const float UNITS = 40.0;          // map units per metre
static const float PLANET = 6360000.0;    // metres
static const float WORLD_GAIN = 2.6;      // the map's own light, times this at `land` 1
static const float SKY_GAIN = 5.0;        // the drawn clouds' own light,
static const float SKY_GLOW = 0.30;       // and what is added over them
static const float CORE = 4.0;
static const float CHANNEL_AIR = 16000.0; // metres over which rain and haze dim a channel by e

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

struct ScreenOut { float4 clip : SV_Position; [[vk::location(0)]] nointerpolation float repeat : TEXCOORD0; };
[shader("vertex")]
ScreenOut vs_screen(uint index : SV_VulkanVertexID, uint instance : SV_VulkanInstanceID) {
    float2 uv = float2(float((index << 1) & 2), float(index & 2));
    ScreenOut result;
    result.clip = float4(uv * float2(2.0, -2.0) + float2(-1.0, 1.0), 0.0, 1.0);
    result.repeat = float(instance);
    return result;
}

// 1 under the open sky. As blue_water_air.wgsl `air_sheltered`: the nearest drawn underside over the point.
float open_at(float3 q) {
    float2 uv = (q.xz - params.roof.xy) * params.roof.zw;
    if (params.roof.z <= 0.0 || any(uv < 0.0) || any(uv >= 1.0)) { return 1.0; }
    uint width, height;
    sky_cover.GetDimensions(width, height);
    float2 cover = sky_cover.Load(int3(int2(uv * float2(float(width), float(height))), 0)).xy;
    float low = q.y + 8.0;
    float above = cover.x > low ? cover.x : cover.y;
    return above > low && above < low + 2048.0 ? 0.0 : 1.0;
}
float open_sky(float3 q) {
    return (2.0 * open_at(q) + open_at(q + float3(40.0, 0.0, 0.0)) + open_at(q - float3(40.0, 0.0, 0.0))
        + open_at(q + float3(0.0, 0.0, 40.0)) + open_at(q - float3(0.0, 0.0, 40.0))) / 6.0;
}

// As ponlai/bsp_display.slang `sample_upper` and `shell_direction`: the cached clouds' share of the sky toward `d`.
float cloud_opacity(float3 d) {
    if (params.cloud.x < 0.5) { return params.cloud.y; }
    float height = max(params.cloud_wind.w, 1.0);
    float3 e = params.cloud_wind.xyz;
    if (d.y > 0.0 && height - e.y >= 0.05 * height) {
        float b = dot(e, d) + PLANET * d.y;
        float c = dot(e, e) + 2.0 * PLANET * (e.y - height) - height * height;
        float disc = b * b - c;
        if (disc > 0.0) { d = normalize(e + d * max(-b + sqrt(disc), 0.0)); }
    }
    float3 a = abs(d);
    float2 uv;
    uint layer;
    if (a.x >= a.y && a.x >= a.z) {
        if (d.x >= 0.0) { uv = float2(-d.z, -d.y) / a.x; layer = 0; } else { uv = float2(d.z, -d.y) / a.x; layer = 1; }
    } else if (a.y >= a.z) { uv = float2(d.x, d.z) / a.y; layer = 2; }
    else if (d.z >= 0.0) { uv = float2(d.x, -d.y) / a.z; layer = 3; }
    else { uv = float2(-d.x, -d.y) / a.z; layer = 4; }
    float2 st = uv * 0.5 + 0.5;
    if (layer != 2) {
        uint w, h, l;
        clouds.GetDimensions(w, h, l);
        st.y = min(st.y, (ceil(float(h) * 0.5) - 0.5) / float(h));
    }
    return saturate(1.0 - clouds.SampleLevel(linear_clamp, float3(st, float(layer + 5)), 0.0).a);
}

// The strikes' light where a ray enters the cloud deck: an inverse-square core softened so that a source never
// blows out, times an exponential reach standing in for the cloud the light crosses.
float3 flash_light(float3 d) {
    if (d.y <= 0.0) { return float3(0.0); }
    float height = max((params.toward.w - params.eye.y) / UNITS + 150.0, 50.0);
    float b = d.y * PLANET;
    float t = -b + sqrt(b * b + 2.0 * PLANET * height + height * height);
    float3 p = params.eye.xyz + d * (t * UNITS);
    float3 sum = float3(0.0);
    for (int i = 0; i < 4; i++) {
        float reach = max(params.flash_at[i].w, 1.0);
        float r = distance(p, params.flash_at[i].xyz);
        float core = reach * 0.2;
        sum += params.flash_color[i].rgb * (exp(-r / reach) / (r * r / (core * core) + 1.0));
    }
    return sum * smoothstep(0.0, 0.04, d.y) * params.cloud.z;
}

// What the scene is multiplied by, less 1 (blended as scene * value + scene). A target that cannot hold more than 1
// takes a stronger light in several draws, each at most doubling.
float4 brighten(float2 position, float depth, float repeat) {
    float3 world = unproject(position, max(depth, 1e-7));
    float3 across = cross(ddx(world), ddy(world));
    float3 gain;
    if (depth > 0.0) {
        float3 to_eye = params.eye.xyz - world;
        float3 n = dot(across, across) > 0.0 ? normalize(across) : float3(0.0, 1.0, 0.0);
        if (dot(n, to_eye) < 0.0) { n = -n; }
        float lit = 0.35 + 0.65 * max(dot(n, params.toward.xyz), 0.0);
        gain = params.land.rgb * (WORLD_GAIN * lit * params.cloud.z * open_sky(world + n * 24.0));
    } else {
        float3 d = normalize(world - params.eye.xyz);
        gain = flash_light(d) * (SKY_GAIN * cloud_opacity(d));
    }
    float3 factor = pow(1.0 + gain, float3(params.target.z));
    if (params.target.w > 1.0) { return float4(repeat < 0.5 ? factor - 1.0 : float3(0.0), 0.0); }
    return float4(clamp(factor / exp2(repeat), 1.0, 2.0) - 1.0, 0.0);
}
// The glow of the clouds themselves, which a dark sky has nothing to multiply.
float4 glow(float2 position, float depth) {
    if (depth > 0.0) { return float4(0.0); }
    float3 d = normalize(unproject(position, 1e-7) - params.eye.xyz);
    float3 light = flash_light(d) * (SKY_GLOW * cloud_opacity(d));
    return float4(pow(max(light, 0.0), float3(params.target.z)), 0.0);
}

struct BoltIn {
    [[vk::location(0)]] float4 a : TEXCOORD0;         // metres from the anchor, w half-width
    [[vk::location(1)]] float4 b : TEXCOORD1;
    [[vk::location(2)]] float4 tangent_a : TEXCOORD2; // w strength at a
    [[vk::location(3)]] float4 tangent_b : TEXCOORD3; // w strength at b
    [[vk::location(4)]] float4 timing : TEXCOORD4;    // arrival at a and b, 1 main channel, slot + 0.5 for a halo
};
struct BoltOut {
    float4 clip : SV_Position;
    [[vk::location(0)]] float4 shape : TEXCOORD0;     // across -1..1, core share of the ribbon, brightness, arrival
    [[vk::location(1)]] float2 reversed : TEXCOORD1;  // clip z and w before the ribbon is laid on the far plane
    [[vk::location(2)]] nointerpolation float3 kind : TEXCOORD2; // bolt, main channel, halo
};
[shader("vertex")]
BoltOut vs_bolt(BoltIn input, uint index : SV_VulkanVertexID) {
    static const float2 corners[6] = {
        float2(-1.0, 0.0), float2(1.0, 0.0), float2(1.0, 1.0), float2(-1.0, 0.0), float2(1.0, 1.0), float2(-1.0, 1.0) };
    float2 corner = corners[index % 6u];
    bool end = corner.y > 0.5;
    float slot = floor(input.timing.w);
    bool halo = input.timing.w - slot > 0.25;
    Bolt bolt = params.bolts[int(slot)];
    float4 at = end ? input.b : input.a;
    float4 tangent = end ? input.tangent_b : input.tangent_a;
    float3 world = bolt.anchor.xyz + at.xyz * UNITS;
    float3 view = params.eye.xyz - world;
    float range = length(view) / UNITS;
    // A thin channel is widened to about a pixel and dimmed for it; the halo is nine cores wide.
    float core = max(at.w, range * params.eye.w * 0.62);
    float ribbon = core * (halo ? 9.0 : 2.4);
    float3 side = cross(tangent.xyz, view);
    side = dot(side, side) > 1e-8 ? normalize(side) : float3(1.0, 0.0, 0.0);
    world += side * (corner.x * ribbon * UNITS);
    float hidden = smoothstep(bolt.anchor.w - 145.0 * UNITS, bolt.anchor.w - 10.0 * UNITS, world.y);
    BoltOut result;
    result.clip = mul(float4(world, 1.0), params.view_projection);
    result.reversed = result.clip.zw;
    result.clip.z = 0.0;
    result.shape = float4(corner.x, core / ribbon,
        tangent.w * min(1.0, at.w / core * 1.7 + 0.12) * lerp(1.0, 0.16, hidden) * exp(-range / CHANNEL_AIR),
        end ? input.timing.y : input.timing.x);
    result.kind = float3(slot, input.timing.z, halo ? 1.0 : 0.0);
    return result;
}
float4 bolt_color(BoltOut input, float depth) {
    if (depth > max(input.reversed.x / input.reversed.y, 0.0)) { discard; }
    Bolt bolt = params.bolts[int(input.kind.x + 0.5)];
    float age = bolt.state.x;
    if (age < input.shape.w) { discard; }
    float lit = input.kind.y > 0.5 ? bolt.state.y : bolt.state.z;
    // The leader is faint, brightest at its tips.
    lit = max(lit, (exp((input.shape.w - age) / 0.015) * 0.1 + 0.012) * bolt.state.w);
    lit *= input.shape.z;
    float x = abs(input.shape.x);
    float3 color;
    if (input.kind.z > 0.5) {
        color = bolt.color.rgb * (exp(-x * 5.0) * (1.0 - x) * 0.19 * CORE * 0.2);
    } else {
        float across = x / input.shape.y;
        color = lerp(bolt.color.rgb, float3(1.0), 0.72) * (exp(-across * across * 1.3) * CORE);
    }
    return float4(min(pow(max(color * lit, 0.0), float3(params.target.z)), params.target.w), 0.0);
}

#ifdef DJK_MSAA_DEPTH
[shader("fragment")]
float4 fs_brighten(ScreenOut input, uint sample_index : SV_SampleIndex) : SV_Target0 {
    return brighten(input.clip.xy, load_depth(input.clip.xy, sample_index), input.repeat);
}
[shader("fragment")]
float4 fs_glow(ScreenOut input, uint sample_index : SV_SampleIndex) : SV_Target0 {
    return glow(input.clip.xy, load_depth(input.clip.xy, sample_index));
}
[shader("fragment")]
float4 fs_bolt(BoltOut input, uint sample_index : SV_SampleIndex) : SV_Target0 {
    return bolt_color(input, load_depth(input.clip.xy, sample_index));
}
#else
[shader("fragment")]
float4 fs_brighten(ScreenOut input) : SV_Target0 {
    return brighten(input.clip.xy, load_depth(input.clip.xy, 0u), input.repeat);
}
[shader("fragment")]
float4 fs_glow(ScreenOut input) : SV_Target0 { return glow(input.clip.xy, load_depth(input.clip.xy, 0u)); }
[shader("fragment")]
float4 fs_bolt(BoltOut input) : SV_Target0 { return bolt_color(input, load_depth(input.clip.xy, 0u)); }
#endif
