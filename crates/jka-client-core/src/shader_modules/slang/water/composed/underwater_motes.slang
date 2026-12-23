// WP04 source candidate, offline assembled before translation.
// 
#include "../translated/wp04_compat.slang"
#include "djk_shared/water__wp_naval_ocean_water_properties_WaterArea_ea0214fa8d1b.slang"
#include "djk_shared/water__wp_naval_ocean_water_properties_water_beam_c656666efe95.slang"

static const float wp_naval_ocean_underwater_ray_FORWARD = 0.55;

static const float wp_naval_ocean_underwater_ray_SUNLIT = 0.45;
#include "djk_shared/lighting__wp_naval_ocean_underwater_ray_water_light_380f7e02f2fd.slang"
#include "djk_shared/interface__wp_naval_camera_Camera_ddf35229d8b9.slang"
#include "djk_shared/interface__wp_naval_camera_curved_257ac5ea1b96.slang"
#include "djk_shared/water__Underwater_905fc6b59b0a.slang"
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
#include "djk_shared/interface__MoteOut_435889f55c29.slang"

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
    let pixel = clamp(int2(uv * wp_naval_camera_camera.viewport.xy), int2(0), int2(wp_naval_camera_camera.viewport.xy) - 1);
let bounded = select(jka_water_column_contains(world), step(range, wp_load(jka_water_distance, pixel, 0).r), 0.0);
let shown = bounded * smoothstep(NEAR.x, NEAR.y, range) * (1.0 - smoothstep(FAR.x, FAR.y, range)) * under * min(pixels / SMALLEST, 1.0);
    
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
#include "djk_shared/helpers__smoothstep_53f9e00ce48e.slang"

[[vk::binding(4, 1)]] Texture2D<float4> jka_water_distance : register(t4, space1);


struct JkaWaterBoundary {
    float4 bounds;
    float4 depth;
    uint4 counts;
    float4 scale;
    uint4 tiles;
    uint4 pvs[8];
    float4 triangles[512];
    float4 sky[16];
    uint4 candidates[128];
    float4 sky_uv;
    float4 sky_plane;
    float4 shelf;
};[[vk::binding(16, 1)]] ConstantBuffer<JkaWaterBoundary> jka_boundary : register(b16, space1);
#include "djk_shared/water__jka_water_is_admitted_exterior_207b43b5af21.slang"



static const float JKA_WATER_COVER_REACH = 2048.0;
#include "djk_shared/water__jka_water_covered_75cc9664874b.slang"
#include "djk_shared/helpers__wp_array_0b58d1317d_212df4506d03.slang"
