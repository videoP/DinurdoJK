// Sea fog that rolls in over the shore (r_rollingFog). It lies on the sea, comes ashore with a ragged front and
// trails off inland. Its billows are a flat pattern, so rolling_fog_layer_fs writes them into a small texture once a
// frame, and the fog over a place falls off with height by a polynomial, so a few long slices of the ray add it up exactly. Height, light and droplet phase are Ponlai's sea fog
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
    float4 sky;    // rgb mean sky light, used where atlas.w is 0; w 1 under a painted sky, which nothing grades
    float4 atlas;  // xy texel size, z top mip, w 1 with an atlas
    float4 levels[3]; // squares of the layer texture around the eye: xy corner (m), z texel (m)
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
[[vk::binding(11, 0)]] Texture2D<float4> layer_texture; // r banks, g billows, b wisps; the levels side by side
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
static const float STEP_BIAS = 200.0; // map units
static const int SLICES = 8;
// Metres at which the air has taken all but a third of the fog's own look, and the sea's horizon shows instead.
static const float FADE = 1100.0;
// As in rolling_fog.rs: texels a side of a level, and how much coarser each is than the last.
static const float LAYER_SIDE = 384.0;
static const float LAYER_RATIO = 4.25;
static const float WHITEST = 0.62; // linear
// Share of a slice that the billows are blurred over. Below 1 they stay crisp from afar.
static const float CRISP = 0.07;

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

// One texel of the layer: the billows where it lies, as fine as it can hold.
[shader("fragment")]
float4 rolling_fog_layer_fs(FogOut input) : SV_Target0 {
    int index = int(input.position.x / LAYER_SIDE);
    float4 level = fog.levels[index];
    float2 at = level.xy + (input.position.xy - float2(float(index) * LAYER_SIDE, 0.0)) * level.z;
    float2 inland = coast_map.SampleLevel(fog_clamp, (at / M - fog.window.xy) * fog.window.zw, 0.0).ba;
    return float4(flowing(at, inland, BANK_SCALE, level.z).r, flowing(at, inland, BILLOW_SCALE, level.z), 1.0);
}

float3 layer_level(float2 at, int index) {
    float4 level = fog.levels[index];
    float2 texel = clamp((at - level.xy) / level.z, 0.5, LAYER_SIDE - 0.5);
    return layer_texture.SampleLevel(fog_clamp, float2((texel.x + float(index) * LAYER_SIDE) / (3.0 * LAYER_SIDE), texel.y / LAYER_SIDE), 0.0).rgb;
}

// Banks, billows and wisps at a place (m), blurred over `width`. Each level gives way to the next well inside its edge.
float3 layer_at(float2 at, float width) {
    float2 away = abs(at - view.camera.xz * M);
    float half_side = 0.5 * LAYER_SIDE * fog.levels[0].z;
    float wanted = max(max(away.x, away.y) / (0.6 * half_side), width / (1.5 * fog.levels[0].z));
    float level = clamp(log2(max(wanted, 1.0)) / log2(LAYER_RATIO), 0.0, 2.0);
    int index = min(int(level), 1);
    float next = saturate((level - float(index)) * 3.0);
    if (next <= 0.0) { return layer_level(at, index); }
    if (next >= 1.0) { return layer_level(at, index + 1); }
    return lerp(layer_level(at, index), layer_level(at, index + 1), next);
}

// The falloff k * k * (3 - 2 * k), added up from the top (k = 0) down.
float fallen(float k) { return k * k * k * (1.0 - 0.5 * k); }

struct Slice {
    float amount; // optical depth
    float density; // 1/m where its fog is
    float top;    // of the fog here, metres over the sea
    float height; // where in it the slice's fog is
    float crest;  // how far it is on a billow's crest, 0..1
};

// The fog on a piece of the ray around render position `p`, `run` metres long, that goes from height `from` to `to`.
// `width` is what the billows are blurred over.
Slice slice_at(float3 p, float from, float to, float run, float width) {
    Slice none = { 0.0, 0.0, 0.0, 0.0, 0.0 };
    float4 coast = coast_map.SampleLevel(fog_clamp, (p.xz - fog.window.xy) * fog.window.zw, 0.0);
    float inland = -coast.r;
    if (inland > fog.roll.x + FRONT + 0.5 * TONGUES) { return none; }
    // None under a roof, or in the ground.
    float foot = coast.g < 0.3 ? 0.0 : coast.g - 0.5;
    float low = max(min(from, to), foot);
    float high = max(max(from, to), foot);
    if (high <= foot && foot > 0.0) { return none; }

    float3 shape = layer_at(p.xz * M - coast.ba * (0.5 * (low + high) * TOPPLE), width);
    float bank = smoothstep(0.2, 0.8, shape.r);
    float cover = 1.0 - smoothstep(-FRONT, FRONT, inland - fog.roll.x + (0.5 - bank) * TONGUES);
    if (cover <= 0.0) { return none; }
    // Thick over the sea, lower and thinner the farther it has come over land.
    float landed = smoothstep(-90.0, 70.0, inland);
    float crest = smoothstep(0.25, 0.75, shape.g);
    float top = fog.shape.y * lerp(1.0, 0.3, landed) * lerp(0.55, 1.1, bank) * lerp(0.35, 1.0, cover) * lerp(0.5, 1.0, crest);
    if (low >= top) { return none; }
    float wisps = lerp(1.0, 1.7 * smoothstep(0.2, 0.8, shape.b), lerp(0.35, 0.9, landed));
    float thick = fog.shape.z * cover * wisps * lerp(1.0, 0.4, landed) * lerp(0.6, 1.2, bank);

    // Along a slope the fog is what lies between the two heights; along the level it is the same all the way.
    float climb = abs(to - from);
    float height = 0.5 * (low + min(high, top));
    float k = saturate(1.0 - height / top);
    float share = k * k * (3.0 - 2.0 * k);
    float filled = climb > 0.1 ? top * (fallen(saturate(1.0 - low / top)) - fallen(saturate(1.0 - high / top))) / climb : share;
    Slice o = { thick * filled * run, thick * share, top, height, crest };
    return o;
}

float lobe(float g, float nu) { return (1.0 - g * g) / (12.566370614 * pow(max(1.0 + g * g - 2.0 * g * nu, 1e-4), 1.5)); }

float3 sky_light() {
    if (fog.atlas.w < 0.5) { return fog.sky.rgb; }
    // `twSampleUpSky`'s level, the atlas at its roughest: six faces, three to a row, up in the middle of the first.
    // Fog is lit from the horizon as much as from above, which is most of its light at sunrise.
    float2 corner = float2(6.0 * 3.0 * 16.0, 4.0 * (exp2(fog.atlas.z) - 16.0));
    float3 around = float3(0.0);
    for (int i = 0; i < 4; i++) {
        around += sky_atlas.SampleLevel(fog_clamp, (corner + 16.0 * float2((i & 1) != 0 ? 2.5 : 0.5, (i >> 1) != 0 ? 1.5 : 0.5)) * fog.atlas.xy, 0.0).rgb;
    }
    float3 up = sky_atlas.SampleLevel(fog_clamp, (corner + 16.0 * float2(1.5, 0.5)) * fog.atlas.xy, 0.0).rgb;
    return 0.5 * up + 0.125 * around;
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
    float grow = pow((end + STEP_BIAS) / (start + STEP_BIAS), 1.0 / float(SLICES));
    float edge = start + STEP_BIAS;
    float through = 1.0;
    float alpha = 0.0;
    float3 light = float3(0.0);
    for (int i = 0; i < SLICES; i++) {
        float stride = edge * (grow - 1.0);
        float near = edge - STEP_BIAS;
        edge *= grow;
        float t = near + 0.5 * stride;
        float2 heights = max((eye.y + ray.y * float2(near, near + stride) - fog.shape.x) * M, 0.0);
        Slice here = slice_at(eye + ray * t, heights.x, heights.y, stride * M, max(CRISP * stride * level * M, 0.3));
        if (here.amount <= 0.0) { continue; }
        float out_tau = here.density * (here.top - here.height) / max(fog.to_sun.y, 0.05);
        float sun = dot(octaves, exp(-out_tau * float4(1.0, 0.5, 0.25, 0.125)));
        // The sky lights the top of the fog more than its foot, and a crest more than the folds around it.
        float3 lit = (fog.sun.rgb * sun + sky * lerp(0.75, 1.15, saturate(here.height / max(here.top, 1.0)))) * lerp(0.72, 1.12, here.crest);
        float left = through * exp(-here.amount);
        // Far fog goes over into the horizon behind it, which has the air's haze already.
        float far = t * M / FADE;
        float shown = (through - left) * exp(-far * far);
        light += lit * shown;
        alpha += shown;
        through = left;
        if (through < 0.01) { break; }
    }
    if (alpha < 0.002) { return float4(0.0); }
    float3 shown = djkWaterGrade(light / alpha, float3(0.0), 1.0, fog_clamp);
    // A painted sky ends at white, and the fog must stay below it.
    if (fog.sky.w > 0.5) { shown = WHITEST * (1.0 - exp(-shown / WHITEST)); }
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
    float2 at = float2(pixel) * 0.5;
    int2 base = int2(floor(at));
    float2 f = at - float2(base);
    int2 last = int2(int(width), int(height)) - 1;
    int2 cells[4];
    float4 marched[4];
    float4 least = float4(1.0e9);
    float4 most = float4(0.0);
    for (int i = 0; i < 4; i++) {
        cells[i] = min(base + int2(i & 1, i >> 1), last);
        marched[i] = picture.Load(int3(cells[i], 0));
        least = min(least, marched[i]);
        most = max(most, marched[i]);
    }
    if (most.a < 0.002) { discard; }
    // Only where the four differ does it matter which of them lie at this pixel's depth.
    float4 differ = most - least;
    bool edge = max(max(differ.r, differ.g), max(differ.b, differ.a)) > 0.01;
    float here = edge ? nearness(pixel) : 0.0;
    float4 sum = float4(0.0);
    float weights = 0.0;
    for (int i = 0; i < 4; i++) {
        float weight = ((i & 1) != 0 ? f.x : 1.0 - f.x) * ((i >> 1) != 0 ? f.y : 1.0 - f.y);
        if (edge) {
            float there = nearness(cells[i] * 2);
            // 1 where the distances agree within a few percent.
            weight = (weight + 0.02) / (0.02 + abs(here - there) / max(max(here, there), 1.0e-7));
        }
        sum += marched[i] * weight;
        weights += weight;
    }
    sum /= weights;
    if (sum.a < 0.002) { discard; }
    return sum;
}
