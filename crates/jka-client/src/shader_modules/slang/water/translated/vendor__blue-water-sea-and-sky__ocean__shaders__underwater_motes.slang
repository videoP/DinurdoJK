// WP04 translated source fragment: vendor/blue-water-sea-and-sky/ocean/shaders/underwater_motes.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.





struct Underwater {
    float4 pigment;
    float4 absorption;
    float4 transmission;
    float4 sun_direction;
    float4 sun_color;
    WaterField water;
};[[vk::binding(0, 1)]] ConstantBuffer<Underwater> water : register(b0, space1);
[[vk::binding(2, 1)]] Texture2D<float4> depth_probe : register(t2, space1);
[[vk::binding(3, 1)]] SamplerState probe_sampler : register(s3, space1);


static const float CUBE = 18.0;

static const float RADIUS = 0.012;
static const float SMALLEST = 1.2;
static const float LARGEST = 3.0;

static const float2 NEAR = float2(0.7, 1.8);
static const float2 FAR = float2(6.0, 9.0);

static const float LIGHT = 2.5;
static const float OPACITY = 0.6;

struct MoteOut {
    float4 clip : SV_Position;
    [[vk::location(0)]] float2 offset : TEXCOORD0;
    [[vk::location(1)]] float4 light : TEXCOORD1;
};float3 hash3(uint index) {
    var state = index * 747796405u + 2891336453u;
    var wp_out = float3(0.0);
    for (var i = 0; i < 3; i++) {
        state = state * 747796405u + 2891336453u;
        let word = ((state >> ((state >> 28u) + 4u)) ^ state) * 277803737u;
        wp_out[i] = float((word >> 22u) ^ word) / 4294967296.0;
    }
    return wp_out;
}

[shader("vertex")]
MoteOut mote_vertex(uint vertex : SV_VertexID, uint instance : SV_InstanceID) {
    var corners = wp_array_0b58d1317d(
        float2(-1.0, -1.0), float2(1.0, -1.0), float2(1.0, 1.0),
        float2(-1.0, -1.0), float2(1.0, 1.0), float2(-1.0, 1.0),
    );
    let corner = corners[vertex];
    let eye = camera.position;
    
    let home = hash3(instance) * CUBE;
    let world = eye + (frac((home - eye) / CUBE + 0.5) - 0.5) * CUBE;
    let range = length(world - eye);
    let centre = world_to_clip(world);
    let pixels = RADIUS * camera.viewport.y / (2.0 * camera.tan_half_fov_y * max(range, 0.1));
    let radius = clamp(pixels, SMALLEST, LARGEST);
    
    let uv = centre.xy / max(centre.w, 1e-4) * float2(0.5, -0.5) + 0.5;
    let under = smoothstep(0.0, 0.4, wp_sample_level(depth_probe, probe_sampler, uv, 0.0).r);
    let shown = smoothstep(NEAR.x, NEAR.y, range) * (1.0 - smoothstep(FAR.x, FAR.y, range)) * under * min(pixels / SMALLEST, 1.0);
    
    let depth = max(wp_load(depth_probe, int2(0, 0), 0).g, 0.0) * water.absorption.w;
    let view = (world - eye) / max(range, 1e-3);
    let optics = sample_water(water.water, world.xz, water.absorption.rgb);
    let beam = select(water.water.absorption.w > 0.5, water_beam(optics), water.absorption.rgb);
    let pigment = select(water.water.absorption.w > 0.5, water_pigment(optics, water.absorption.rgb, water.pigment.rgb), water.pigment.rgb);
    let glow = water_light(view, pigment, water.sun_direction.xyz, water.sun_color.rgb)
        * exp(-diffuse_attenuation(beam) * depth);
    var wp_out: MoteOut = (MoteOut)0;
    wp_out.clip = centre + float4(corner * (radius * 2.0) * camera.viewport.zw * centre.w, 0.0, 0.0);
    wp_out.offset = corner;
    wp_out.light = float4(glow * LIGHT, shown * OPACITY * step(1e-3, centre.w));
    return wp_out;
}


[shader("fragment")]
[[vk::location(0)]] float4 mote_fragment(MoteOut wp_in) : SV_Target0 {
    let soft = 1.0 - smoothstep(0.35, 1.0, length(wp_in.offset));
    return float4(wp_in.light.rgb * (wp_in.light.a * soft), 0.0);
}

func wp_array_0b58d1317d(a0: float2, a1: float2, a2: float2, a3: float2, a4: float2, a5: float2) -> float2[6] { var a: float2[6] = {a0, a1, a2, a3, a4, a5}; return a; }
