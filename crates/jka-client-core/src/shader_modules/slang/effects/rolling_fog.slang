// Sea fog that rolls in over the shore (r_rollingFog), marched in the manner of lava_fog.slang. It lies on the sea,
// comes ashore with a ragged front and trails off inland. Height, light and droplet phase are Ponlai's sea fog
// (vendor/ponlai haze-look.json `seaFog`, haze-light `hazeDropletPhase`).
// Lengths are metres unless named otherwise.

struct CloudView {
    column_major float4x4 view_proj;
    column_major float4x4 inv_view_proj;
    float4 camera; // xyz render position
};

struct RollingFog {
    float4 window; // xy corner of the coast map (map units), zw 1 / its extent
    float4 shape;  // x sea level (map units), y height of the layer, z density (1/m), w range (map units)
    float4 roll;   // x how far inland the front is, y z the flow's two phases, w their cycle count
    float4 to_sun;
    float4 sun;    // rgb
    float4 sky;    // rgb mean sky light, used where atlas.w is 0
    float4 atlas;  // xy texel size, z top mip, w 1 with an atlas
};

[[vk::binding(0, 0)]] ConstantBuffer<CloudView> view;
#ifdef DJK_MSAA
[[vk::binding(1, 0)]] Texture2DMS<float> scene_depth;
#else
[[vk::binding(1, 0)]] Texture2D<float> scene_depth;
#endif
[[vk::binding(2, 0)]] ConstantBuffer<RollingFog> fog;
// r distance to the shore, seaward positive; g top of what covers this place over the sea; ba way to the land
[[vk::binding(3, 0)]] Texture2D<float4> coast_map;
[[vk::binding(4, 0)]] Texture2D<float4> noise_texture; // r hills, g wisps
[[vk::binding(5, 0)]] SamplerState fog_repeat;
[[vk::binding(6, 0)]] SamplerState fog_clamp;
[[vk::binding(7, 0)]] Texture2D<float4> sky_atlas;
[[vk::binding(8, 0)]] ConstantBuffer<DjkWaterGrade> water_grade;
[[vk::binding(9, 0)]] Texture3D<float4> water_grade_lut;
[[vk::binding(10, 0)]] Texture2D<float4> picture; // the march, at half the screen's size each way
// DJK_WATER_GRADE

static const float M = 0.0254; // metres per map unit
static const float NOISE_TEXELS = 256.0;
// Repeats per metre of the banks and of the billows on them.
static const float BANK_SCALE = 0.009;
static const float BILLOW_SCALE = 0.033;
// How far a phase of the flow carries the noise, as in rolling_fog.rs.
static const float TRAVEL = 30.0;
// The top runs ahead of the bottom, which drags over the ground: the billows topple forward.
static const float TOPPLE = 0.8;
// Width of the front, and how far its tongues reach past each other.
static const float FRONT = 22.0;
static const float TONGUES = 34.0;
static const float CONTACT = 1.0;
static const float STEP_BIAS = 80.0; // map units
static const int STEPS = 16;
// Share of a step that the noise is blurred over. Below 1 the billows stay crisp from afar.
static const float CRISP = 0.4;

struct FogOut { float4 position : SV_Position; };

[shader("vertex")]
FogOut rolling_fog_vs(uint vertex_index : SV_VulkanVertexID) {
    FogOut o;
    o.position = float4(float((vertex_index << 1u) & 2u) * 2.0 - 1.0, 1.0 - float(vertex_index & 2u) * 2.0, 0.5, 1.0);
    return o;
}

// Nearest of the samples (reversed depth).
float device_depth(int2 pixel, out float2 size) {
    uint width, height;
#ifdef DJK_MSAA
    uint samples;
    scene_depth.GetDimensions(width, height, samples);
    size = float2(float(width), float(height));
    float nearest = 0.0;
    for (uint i = 0u; i < samples; i++) { nearest = max(nearest, scene_depth.Load(pixel, int(i))); }
    return nearest;
#else
    scene_depth.GetDimensions(width, height);
    size = float2(float(width), float(height));
    return scene_depth.Load(int3(pixel, 0));
#endif
}

float3 unproject(float2 ndc, float depth) {
    float4 at = mul(view.inv_view_proj, float4(ndc, depth, 1.0));
    return at.xyz / at.w;
}

float lod_of(float width, float scale) { return log2(max(width * scale * NOISE_TEXELS, 1.0)); }

// The noise carried toward the land: two phases of the flow, each faded out where it starts over.
float2 flowing(float2 at, float2 inland, float scale, float width) {
    float2 phase = fog.roll.yz;
    float2 cycle = float2(fog.roll.w, fog.roll.w + step(0.5, phase.x));
    float share = 1.0 - abs(2.0 * phase.x - 1.0);
    float lod = lod_of(width, scale);
    float2 a = noise_texture.SampleLevel(fog_repeat, (at - inland * ((phase.x - 0.5) * TRAVEL)) * scale + frac(cycle.x * float2(0.37, 0.61)), lod).rg;
    float2 b = noise_texture.SampleLevel(fog_repeat, (at - inland * ((phase.y - 0.5) * TRAVEL)) * scale + frac(cycle.y * float2(0.37, 0.61) + 0.5), lod).rg;
    return lerp(b, a, share);
}

// Density (1/m) at a render position, the height of the fog there, and how far it is on a billow's crest (0..1).
// `width` is what the noise is blurred over.
float3 fog_at(float3 p, float width) {
    float h = max((p.y - fog.shape.x) * M, 0.0);
    float4 coast = coast_map.SampleLevel(fog_clamp, (p.xz - fog.window.xy) * fog.window.zw, 0.0);
    float inland = -coast.r;
    if (inland > fog.roll.x + FRONT + 0.5 * TONGUES) { return float3(0.0); }
    // Under a roof, or in the ground.
    float open = coast.g < 0.3 ? 1.0 : smoothstep(coast.g - 1.0, coast.g, h);
    if (open <= 0.0) { return float3(0.0); }

    float2 at = p.xz * M - coast.ba * (h * TOPPLE);
    float bank = smoothstep(0.2, 0.8, flowing(at, coast.ba, BANK_SCALE, width).r);
    float cover = 1.0 - smoothstep(-FRONT, FRONT, inland - fog.roll.x + (0.5 - bank) * TONGUES);
    if (cover <= 0.0) { return float3(0.0); }
    // Thick over the sea, lower and thinner the farther it has come over land.
    float landed = smoothstep(-90.0, 70.0, inland);
    float top = fog.shape.y * lerp(1.0, 0.3, landed) * lerp(0.55, 1.1, bank) * lerp(0.35, 1.0, cover);
    if (h >= top) { return float3(0.0); }
    float2 billow = flowing(at, coast.ba, BILLOW_SCALE, width);
    float crest = smoothstep(0.25, 0.75, billow.r);
    top *= lerp(0.5, 1.0, crest);
    float k = saturate(1.0 - h / top);
    float wisps = lerp(1.0, 1.7 * smoothstep(0.2, 0.8, billow.g), lerp(0.35, 0.9, landed));
    float density = cover * open * k * k * (3.0 - 2.0 * k) * wisps * lerp(1.0, 0.4, landed) * lerp(0.6, 1.2, bank);
    return float3(density * fog.shape.z, top, crest);
}

float lobe(float g, float nu) { return (1.0 - g * g) / (12.566370614 * pow(max(1.0 + g * g - 2.0 * g * nu, 1e-4), 1.5)); }

float3 sky_light() {
    if (fog.atlas.w < 0.5) { return fog.sky.rgb; }
    // `twSampleUpSky`: the roughest level of the atlas, straight up.
    float2 uv = float2(16.0 * 1.5 + 6.0 * 3.0 * 16.0, 4.0 * (exp2(fog.atlas.z) - 16.0) + 16.0 * 0.5) * fog.atlas.xy;
    return sky_atlas.SampleLevel(fog_clamp, uv, 0.0).rgb;
}

[shader("fragment")]
float4 rolling_fog_fs(FogOut input) : SV_Target0 {
    float2 size;
    int2 pixel = int2(input.position.xy) * 2;
    float depth = device_depth(pixel, size);
    float2 ndc = (float2(pixel) + 0.5) / size * float2(2.0, -2.0) + float2(-1.0, 1.0);
    float3 eye = view.camera.xyz;
    float3 ray = normalize(unproject(ndc, 0.5) - eye);
    float reach = depth > 0.0 ? distance(unproject(ndc, max(depth, 1.0e-6)), eye) : 1.0e7;

    // The slab between the sea and the fog's highest top.
    float y = abs(ray.y) < 1.0e-6 ? 1.0e-6 : ray.y;
    float2 cross_at = (float2(fog.shape.x, fog.shape.x + 1.1 * fog.shape.y / M) - eye.y) / y;
    float start = max(min(cross_at.x, cross_at.y), 0.0);
    float end = min(min(max(cross_at.x, cross_at.y), reach), fog.shape.w);
    if (end <= start + 0.01) { return float4(0.0); }

    // `hazeDropletPhase`: lobes 0.8, -0.3, 0.3 and octaves 0.5, 0.5, 0.5, the light's way out handled per step.
    float nu = dot(ray, fog.to_sun.xyz);
    float4 octaves;
    float shrink = 1.0;
    for (int o = 0; o < 4; o++) { octaves[o] = shrink * lerp(lobe(0.8 * shrink, nu), lobe(-0.3 * shrink, nu), 0.3); shrink *= 0.5; }
    float3 sky = sky_light() * 0.533;
    // Light that has gone from drop to drop loses the blue of the sky.
    sky = lerp(sky, float3(dot(sky, float3(0.2126, 0.7152, 0.0722))), 0.5);

    float level = length(ray.xz);
    float grow = pow((end + STEP_BIAS) / (start + STEP_BIAS), 1.0 / float(STEPS));
    float edge = start + STEP_BIAS;
    float through = 1.0;
    float3 light = float3(0.0);
    for (int i = 0; i < STEPS; i++) {
        float stride = edge * (grow - 1.0);
        float t = edge - STEP_BIAS + 0.5 * stride;
        edge *= grow;
        float3 p = eye + ray * t;
        float3 here = fog_at(p, max(CRISP * stride * level * M, 0.3));
        if (here.x <= 0.0) { continue; }
        float tau = here.x * stride * M * smoothstep(0.0, CONTACT, (reach - t) * M);
        float h = max((p.y - fog.shape.x) * M, 0.0);
        float out_tau = here.x * max(here.y - h, 0.0) / max(fog.to_sun.y, 0.05);
        float sun = dot(octaves, exp(-out_tau * float4(1.0, 0.5, 0.25, 0.125)));
        // The sky lights the top of the fog more than its foot, and a crest more than the folds around it.
        float3 lit = (fog.sun.rgb * sun + sky * lerp(0.75, 1.15, saturate(h / max(here.y, 1.0)))) * lerp(0.72, 1.12, here.z);
        float left = through * exp(-tau);
        light += lit * (through - left);
        through = left;
        if (through < 0.01) { break; }
    }
    float alpha = 1.0 - through;
    if (alpha < 0.002) { return float4(0.0); }
    float3 shown = djkWaterGrade(light / alpha, float3(0.0), 1.0, fog_clamp);
    return float4(shown * alpha, alpha);
}

// 1 / distance, near enough: the depth is reversed, so it falls with the distance.
float nearness(int2 pixel) {
    float2 size;
    return device_depth(pixel, size);
}

// The picture at full size: of the four marched pixels around this one, those that end at its depth.
[shader("fragment")]
float4 rolling_fog_lay_fs(FogOut input) : SV_Target0 {
    uint width, height;
    picture.GetDimensions(width, height);
    int2 pixel = int2(input.position.xy);
    float here = nearness(pixel);
    float2 at = float2(pixel) * 0.5;
    int2 base = int2(floor(at));
    float2 f = at - float2(base);
    float4 sum = float4(0.0);
    float weights = 0.0;
    for (int i = 0; i < 4; i++) {
        int2 o = int2(i & 1, i >> 1);
        float share = (o.x == 1 ? f.x : 1.0 - f.x) * (o.y == 1 ? f.y : 1.0 - f.y);
        int2 cell = min(base + o, int2(int(width), int(height)) - 1);
        float there = nearness(cell * 2);
        // 1 where the distances agree within a few percent.
        float apart = abs(here - there) / max(max(here, there), 1.0e-7);
        float weight = (share + 0.02) / (0.02 + apart);
        sum += picture.Load(int3(cell, 0)) * weight;
        weights += weight;
    }
    sum /= weights;
    if (sum.a < 0.002) { discard; }
    return sum;
}
