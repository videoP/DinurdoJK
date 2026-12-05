// WP04 source candidate, offline assembled before translation.
// Dependency-expanded declaration candidate; not exact live host composition
#include "../translated/wp04_compat.slang"



struct wp_naval_ocean_water_properties_WaterArea {
    float4 shape;
    float4 absorption;
    float4 backscatter;
};struct wp_naval_ocean_water_properties_WaterField {
    float4 absorption;
    float4 backscatter;
    wp_naval_ocean_water_properties_WaterArea areas[12];
};struct wp_naval_ocean_water_properties_WaterOptics {
    float3 absorption;
    float3 backscatter;
};wp_naval_ocean_water_properties_WaterOptics wp_naval_ocean_water_properties_sample_water(wp_naval_ocean_water_properties_WaterField field, float2 xz, float3 fallback) {
    var wp_out = wp_naval_ocean_water_properties_WaterOptics(fallback, float3(0.00323, 0.00395, 0.00565));
    if (field.absorption.w < 0.5) { return wp_out; }
    wp_out = wp_naval_ocean_water_properties_WaterOptics(field.absorption.rgb, field.backscatter.rgb);
    for (var i = 0u; i < min(uint(field.backscatter.w), 12u); i++) {
        let area = field.areas[i];
        let p = (xz - area.shape.xy) * area.shape.zw;
        let share = (1.0 - smoothstep(0.15, 1.0, dot(p, p))) * area.absorption.w;
        wp_out.absorption = lerp(wp_out.absorption, area.absorption.rgb, share);
        wp_out.backscatter = lerp(wp_out.backscatter, area.backscatter.rgb, share);
    }
    return wp_out;
}


float3 wp_naval_ocean_water_properties_water_beam(wp_naval_ocean_water_properties_WaterOptics optics) {
    return optics.absorption + optics.backscatter * 8.0;
}



float3 wp_naval_ocean_water_properties_water_pigment(wp_naval_ocean_water_properties_WaterOptics optics, float3 fallback, float3 pigment) {
    let old_scatter = float3(0.00323, 0.00395, 0.00565);
    let old_ratio = old_scatter / max(fallback + old_scatter, float3(1e-6));
    let ratio = optics.backscatter / max(optics.absorption + optics.backscatter, float3(1e-6));
    let old_r = old_ratio * (old_ratio * 0.125 + 0.089);
    let r = ratio * (ratio * 0.125 + 0.089);
    return pigment * (r / (1.0 - r * 1.7)) / max(old_r / (1.0 - old_r * 1.7), float3(1e-6));
}







static const float wp_naval_ocean_underwater_ray_REFRACTION = 1.333;

static const float wp_naval_ocean_underwater_ray_FORWARD = 0.55;

static const float wp_naval_ocean_underwater_ray_SUNLIT = 0.45;




float3 wp_naval_ocean_underwater_ray_water_light(float3 view, float3 pigment, float3 sun_direction, float3 sun_color) {
    let bent = float3(sun_direction.x, 0.0, sun_direction.z) / wp_naval_ocean_underwater_ray_REFRACTION;
    let sun_in_water = float3(bent.x, sqrt(max(1.0 - dot(bent, bent), 0.0)), bent.z);
    let g2 = wp_naval_ocean_underwater_ray_FORWARD * wp_naval_ocean_underwater_ray_FORWARD;
    let lobe = (1.0 - g2) / pow(1.0 + g2 - dot(view, sun_in_water) * 2.0 * wp_naval_ocean_underwater_ray_FORWARD, 1.5);
    let tint = sun_color / max(max(sun_color.r, max(sun_color.g, sun_color.b)), 1e-3);
    let daylight = smoothstep(-0.05, 0.25, sun_direction.y) * wp_naval_ocean_underwater_ray_SUNLIT;
    return pigment * (tint * lobe * daylight + 1.0);
}



static const float wp_naval_ocean_underwater_ray_WATER_SCATTERING = 0.07;




float3 wp_naval_ocean_underwater_ray_diffuse_attenuation(float3 beam) {
    return max(beam - float3(wp_naval_ocean_underwater_ray_WATER_SCATTERING), beam * 0.2);
}







float3 wp_naval_ocean_underwater_ray_water_path_light(float3 view, float depth, float distance, float3 pigment, float3 beam, float3 sun_direction, float3 sun_color) {
    let diffuse = wp_naval_ocean_underwater_ray_diffuse_attenuation(beam);
    let rate = max(beam - diffuse * view.y, float3(1e-4));
    let optical = max(rate * distance, float3(1e-4));
    let path = (1.0 - exp(-optical)) / optical * beam * distance;
    return wp_naval_ocean_underwater_ray_water_light(view, pigment, sun_direction, sun_color) * exp(-diffuse * max(depth, 0.0)) * path;
}


struct wp_naval_ocean_underwater_ray_ScreenRay {
    float3 view;
    float3 world;
    float3 start;
    float to_near;
};wp_naval_ocean_underwater_ray_ScreenRay wp_naval_ocean_underwater_ray_screen_ray(float2 uv, float4x4 inverse_projection, float4x4 camera_world, float near) {
    
    let on_ray = mul(float4(uv.x * 2.0 - 1.0, uv.y * -2.0 + 1.0, 0.5, 1.0), inverse_projection);
    let view_ray = normalize(on_ray.xyz / on_ray.w);
    let world = normalize((mul(float4(view_ray, 0.0), camera_world)).xyz);
    let to_near = near / -view_ray.z;
    let start = (mul(float4(view_ray * to_near, 1.0), camera_world)).xyz;
    return wp_naval_ocean_underwater_ray_ScreenRay(view_ray, world, start, to_near);
}








struct wp_naval_camera_Camera {
    float4x4 view;
    float4x4 projection;
    float4x4 view_projection;
    float4x4 inverse_view;
    float4x4 inverse_projection;
    float4x4 inverse_view_projection;
    float3 position;
    float time;
    float4 viewport;
    float near;
    float far;
    float tan_half_fov_y;
    float aspect;
    float dt;
    uint frame;
    float curvature;
    uint padding;
};[[vk::binding(0, 0)]] ConstantBuffer<wp_naval_camera_Camera> wp_naval_camera_camera : register(b0, space0);





float3 wp_naval_camera_curved(float3 world) {
    let across = world.xz - wp_naval_camera_camera.position.xz;
    return float3(world.x, world.y - wp_naval_camera_camera.curvature * dot(across, across), world.z);
}

float4 wp_naval_camera_world_to_clip(float3 world) {
    return mul(float4(wp_naval_camera_curved(world), 1.0), wp_naval_camera_camera.view_projection);
}



float2 wp_naval_camera_ndc_from_pixel(float2 pixel) {
    let uv = pixel * wp_naval_camera_camera.viewport.zw;
    return float2(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);
}


float3 wp_naval_camera_view_ray(float2 ndc) {
    let near_point = mul(float4(ndc, 1.0, 1.0), wp_naval_camera_camera.inverse_view_projection);
    return normalize(near_point.xyz / near_point.w - wp_naval_camera_camera.position);
}




float wp_naval_camera_view_depth(float depth) {
    return wp_naval_camera_camera.far * wp_naval_camera_camera.near / (depth * (wp_naval_camera_camera.far - wp_naval_camera_camera.near) + wp_naval_camera_camera.near);
}
















struct Underwater {
    float4 pigment;
    float4 absorption;
    float4 transmission;
    float4 sun_direction;
    float4 sun_color;
    wp_naval_ocean_water_properties_WaterField water;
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
    let eye = wp_naval_camera_camera.position;
    
    let home = hash3(instance) * CUBE;
    let world = eye + (frac((home - eye) / CUBE + 0.5) - 0.5) * CUBE;
    let range = length(world - eye);
    let centre = wp_naval_camera_world_to_clip(world);
    let pixels = RADIUS * wp_naval_camera_camera.viewport.y / (2.0 * wp_naval_camera_camera.tan_half_fov_y * max(range, 0.1));
    let radius = clamp(pixels, SMALLEST, LARGEST);
    
    let uv = centre.xy / max(centre.w, 1e-4) * float2(0.5, -0.5) + 0.5;
    let under = smoothstep(0.0, 0.4, wp_sample_level(depth_probe, probe_sampler, uv, 0.0).r);
    let shown = smoothstep(NEAR.x, NEAR.y, range) * (1.0 - smoothstep(FAR.x, FAR.y, range)) * under * min(pixels / SMALLEST, 1.0);
    
    let depth = max(wp_load(depth_probe, int2(0, 0), 0).g, 0.0) * water.absorption.w;
    let view = (world - eye) / max(range, 1e-3);
    let optics = wp_naval_ocean_water_properties_sample_water(water.water, world.xz, water.absorption.rgb);
    let beam = select(water.water.absorption.w > 0.5, wp_naval_ocean_water_properties_water_beam(optics), water.absorption.rgb);
    let pigment = select(water.water.absorption.w > 0.5, wp_naval_ocean_water_properties_water_pigment(optics, water.absorption.rgb, water.pigment.rgb), water.pigment.rgb);
    let glow = wp_naval_ocean_underwater_ray_water_light(view, pigment, water.sun_direction.xyz, water.sun_color.rgb)
        * exp(-wp_naval_ocean_underwater_ray_diffuse_attenuation(beam) * depth);
    var wp_out: MoteOut = (MoteOut)0;
    wp_out.clip = centre + float4(corner * (radius * 2.0) * wp_naval_camera_camera.viewport.zw * centre.w, 0.0, 0.0);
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
