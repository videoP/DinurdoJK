// WP04 source candidate. Reference: vendor/blue-water-sea-and-sky/ocean/shaders/resolve.wgsl
// Preserve physical Vulkan bindings; DXIL register assignment is provisional until WGPU root-signature reflection.
// Not compiler- or runtime-validated. Original WGSL remains authoritative.
struct CascadeParams {
    float4 a;
    float4 b;
    float4 c;
    float4 d;
};

struct FieldParams {
    float4 time;
    float4 wind;
    CascadeParams cascades[3];
    float4 cascade_on;
};

struct PassParams {
    uint radix;
    uint span;
    uint horizontal;
    uint evolve;
};

struct Pair {
    float4 a;
    float4 b;
};

[[vk::binding(0, 0)]] ConstantBuffer<FieldParams> field : register(b0, space0);
[[vk::binding(1, 0)]] ConstantBuffer<PassParams> pass_params : register(b1, space0);
[[vk::binding(2, 0)]] StructuredBuffer<Pair> source : register(t2, space0);
[[vk::binding(3, 0)]] Texture2DArray<float4> previous_extras : register(t3, space0);
[[vk::binding(4, 0)]] [vk::image_format("rgba16f")] RWTexture2DArray<float4> displacement : register(u4, space0);
[[vk::binding(5, 0)]] [vk::image_format("rgba16f")] RWTexture2DArray<float4> derivatives : register(u5, space0);
[[vk::binding(6, 0)]] [vk::image_format("rgba16f")] RWTexture2DArray<float4> extras : register(u6, space0);

[[vk::binding(7, 0)]] Texture2DArray<float4> previous_displacement : register(t7, space0);

static const float TAU = 6.283185307179586;

static const float BREAKING_RAMP = 3.0;

static const float STREAKS_MOST = 1.5;

Pair make_pair(float4 a, float4 b) { Pair p; p.a = a; p.b = b; return p; }

float4 rotate(float4 value, float c, float s) {
    return value * c + float4(-value.y, value.x, -value.w, value.z) * s;
}

float2 previous_foam(int2 pixel, int layer, int n) {
    let at = (pixel + int2(n)) % int2(n);
    return previous_extras.Load(int4(at, layer, 0)).yw;
}

float previous_streaks(float2 at, int layer, int n) {
    let base = floor(at);
    let f = at - base;
    let i = int2(base);
    let s00 = previous_displacement.Load(int4(((i % n) + n) % n, layer, 0)).w;
    let s10 = previous_displacement.Load(int4((((i + int2(1, 0)) % n) + n) % n, layer, 0)).w;
    let s01 = previous_displacement.Load(int4((((i + int2(0, 1)) % n) + n) % n, layer, 0)).w;
    let s11 = previous_displacement.Load(int4((((i + int2(1, 1)) % n) + n) % n, layer, 0)).w;
    return lerp(lerp(s00, s10, f.x), lerp(s01, s11, f.x), f.y);
}

float streaks(int2 pixel, int layer, int n, CascadeParams cascade, float foam, float elapsed) {
    let p = float2(pixel);

    let k = cascade.d.xy * (TAU / float(n));
    let across = cascade.d.xy / max(length(cascade.d.xy), 1e-3);
    let along = round(float2(-across.y, across.x)) * (TAU / float(n));
    let wander = dot(along, p) + field.time.w;
    let phase = dot(k, p) + cascade.d.w * sin(wander);
    let gradient = k + along * (cascade.d.w * cos(wander));
    let slope = length(gradient);

    let turned = round(float2(cascade.d.x * 0.99 - cascade.d.y * 0.14, cascade.d.x * 0.14 + cascade.d.y * 0.99) * 0.62);
    let k2 = turned * (TAU / float(n));
    let phase2 = dot(k2, p) - 0.5 * cascade.d.w * sin(wander * 2.0 + 1.3);
    let slope2 = max(length(k2), 1e-6);
    let gather = gradient * (-sin(phase) * cascade.d.z / max(slope, 1e-6)) + k2 * (-sin(phase2) * 0.5 * cascade.d.z / slope2);
    let carried = previous_streaks(p - (cascade.c.xy + gather) * elapsed, layer, n);

    let squeeze = cos(phase) * cascade.d.z * slope + cos(phase2) * 0.5 * cascade.d.z * slope2;
    return min(carried * exp((squeeze - 1.0 / cascade.c.z) * elapsed) + foam * cascade.c.w * elapsed, STREAKS_MOST);
}

[shader("compute")]
[numthreads(8, 8, 1)]
void resolve(uint3 id : SV_DispatchThreadID) {
    let n = int(field.wind.z);
    let width = n * int(field.wind.w);
    let pixel = int2(id.xy);
    let layer = int(id.z);
    if (pixel.x >= n || pixel.y >= n || layer >= int(field.wind.w)) {
        return;
    }

    // Inactive cascade must clear all three outputs, including old foam.
    if (field.cascade_on[layer] < 0.5) {
        displacement[int3(pixel, layer)] = float4(0.0);
        derivatives[int3(pixel, layer)] = float4(0.0);
        extras[int3(pixel, layer)] = float4(0.0);
        return;
    }
    let radix = int(pass_params.radix);
    let span = int(pass_params.span);
    let j = pixel.y;
    let block = radix * span;
    let first = (j / block) * span + j % span;
    let angle = float(j % block) * (TAU / float(block));
    var ab = float4(0.0);
    var cd = float4(0.0);
    for (var r = 0; r < radix; r++) {
        let value = source[(first + r * (n / radix)) * width + layer * n + pixel.x];
        let turn = angle * float(r);
        let c = cos(turn);
        let s = sin(turn);
        ab += rotate(value.a, c, s);
        cd += rotate(value.b, c, s);
    }

    let cascade = field.cascades[layer];
    let wx = field.wind.x;
    let wz = field.wind.y;
    let compression = -(cd.z * wx * wx + ab.w * wx * wz * 2.0 + cd.w * wz * wz);
    let face = -(cd.x * wx + cd.y * wz);
    let indicator = compression * cascade.b.x + face * cascade.b.y;
    let threshold = cascade.a.z;
    let ramp = (BREAKING_RAMP / 2.0) / max(threshold, 1.0);
    let injection = smoothstep(threshold - ramp, threshold + ramp, indicator);

    let centre = previous_foam(pixel, layer, n);
    let along_x = previous_foam(pixel + int2(-1, 0), layer, n) + previous_foam(pixel + int2(1, 0), layer, n) - centre * 2.0;
    let along_z = previous_foam(pixel + int2(0, -1), layer, n) + previous_foam(pixel + int2(0, 1), layer, n) - centre * 2.0;
    let spread = centre + along_x * cascade.b.z + along_z * cascade.b.w;
    let elapsed = field.time.z;
    var foam = centre.x;
    var bubbles = centre.y;
    if (elapsed > 0.0) {
        foam = max(spread.x * exp(-elapsed / cascade.a.y), injection);
        bubbles = max(spread.y * exp(-elapsed / cascade.a.w), injection);
    }

    var streak = 0.0;
    if (cascade.c.z > 0.0) {
        streak = streaks(pixel, layer, n, cascade, foam, elapsed);
    }
    displacement[int3(pixel, layer)] = float4(ab.xyz, streak);
    derivatives[int3(pixel, layer)] = cd;
    extras[int3(pixel, layer)] = float4(ab.w, foam, cd.x * cd.x + cd.y * cd.y, bubbles);
}
