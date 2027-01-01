// Lakes and ponds: the Blue Water lake vertex stage with the Source water material (Water_DX90 port).
// Drawn by blue-water-gpu/src/lakes.rs, which appends the Fluid Ninja wake (`ninja_lake_wake`) or its inert stand-in.
// DJK_ROW_MAJOR
#include "full_compat.slang"
// LAKE_FROZEN 1: r_waterFrozen's cover (tw_ice.slang, lake_frozen.slang), compiled out otherwise.
#ifndef LAKE_FROZEN
#define LAKE_FROZEN 0
#endif
// LAKE_RIVER 1: a map river (r_rivers 1, lake_river.slang) instead of a pool: its own mesh, normals and foam.
#ifndef LAKE_RIVER
#define LAKE_RIVER 0
#endif
float4 textureGatherCompare(Texture2D<float> tex, SamplerComparisonState samp, float2 uv, float z, int2 offset) { return tex.GatherCmp(samp, uv, z, offset); }
float4 textureGatherCompare(Texture2DArray<float> tex, SamplerComparisonState samp, float2 uv, int layer, float z, int2 offset) { return tex.GatherCmp(samp, float3(uv, float(layer)), z, offset); }
float4 textureGatherCompare(Texture2D<float> tex, SamplerComparisonState samp, float2 uv, float z) { return tex.GatherCmp(samp, uv, z); }
float4 textureGatherCompare(Texture2DArray<float> tex, SamplerComparisonState samp, float2 uv, int layer, float z) { return tex.GatherCmp(samp, float3(uv, float(layer)), z); }
struct Camera {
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
};
struct ShadowMap {
    float4x4 djk_matrix;
    float4 params;
    float4 state;
    float4 hulls;
};
struct Shadows {
    ShadowMap maps[8];
    float4 focus;
    float4 settings;
    float4 toward_light;
    float4 seam;
};
struct SunOccluders {
    float4 axis_u;
    float4 axis_v;
    float4 axis_d;
    float4 params;
};
struct AerialSample {
    float3 inscatter;
    float3 transmittance;
};
struct CloudShadow {
    float3 sun_direction;
    float strength;
    float2 wind_offset;
    float2 camera;
    float size;
    float enabled;
    float2 padding;
    float4 clearing;
};
struct SkyEnvironment {
    float2 texel_size;
    float max_mip;
    float generation;
    float3 light_direction;
    float light_intensity;
    float3 light_color;
    float night;
    float3 sun_direction;
    float moon_phase;
    float3 moon_direction;
    float moon_illumination;
};
struct CubeUvPoint {
    float2 uv;
    float face;
};
static const int CUBE_PROBES = 12; // lakes.rs MAX_CUBEMAP_PROBES
struct Lake {
    float4 offset;
    float4 wind;
    float4 mask;
    float4 land;
    float4 sea;
    float4 fresh_absorption;
    float4 fresh_backscatter;
    float4 light_direction_intensity;
    float4 light_color;
    float4 photo;
    float4 photo_haze;
    float4 lod[10]; // cdlod.slang morph table
    float4 deformation; // wave height (m), on, -, stretch
    float4 tint;
    float4 reflection;
    float4 base_color;
    float4 appearance;
    float4 transmission;
    float4 shallow_color;
    float4 deep_color;
    float4 ripples;
    float4 underwater;
    float4 room;
    float4 cube_boxes[3 * CUBE_PROBES]; // probe, minimum and maximum of each; the first w is their number
    float4 ice; // r_waterFrozen: floe coverage (0 open water), floe size, drift x and z (metres)
    float4 gale; // wind xz unit heading, m/s, spray amount (lake_wind.slang)
    float4 gale_foam; // foam lines' share of the water, drift x and z (metres), r_waterGlow times the dark (LAKE_GLOW)
    float4 river; // LAKE_RIVER: wave height (m), foam amount, ripple strength, metres the water has run
    float4 river_phase; // LAKE_RIVER: radians each of the three wave trains has run
};
struct VertexIn {
    [[vk::location(0)]] float3 grid : TEXCOORD0;
    [[vk::location(1)]] float4 node : TEXCOORD1;
};
struct VertexOut {
    float4 clip : SV_Position;
    [[vk::location(0)]] float3 world : TEXCOORD0;
    [[vk::location(1)]] float2 depth : TEXCOORD1;
#if LAKE_RIVER
    [[vk::location(3)]] float4 stream : TEXCOORD3;
    [[vk::location(4)]] float4 bank : TEXCOORD4;
#endif
};
struct Ripples {
    float2 slope;
    float unresolved;
};
struct Behind {
    float in_front;
    float height;
    bool open;
};
struct JkaNinjaLakeWake {
    float4 window;
    float4 params;
};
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
    float4 vortex[2];
};
CubeUvPoint djk_make_CubeUvPoint(float2 v_uv, float v_face) { CubeUvPoint r = (CubeUvPoint)0; r.uv = v_uv; r.face = v_face; return r; }
Ripples djk_make_Ripples(float2 v_slope, float v_unresolved) { Ripples r = (Ripples)0; r.slope = v_slope; r.unresolved = v_unresolved; return r; }
Behind djk_make_Behind(float v_in_front, float v_height, bool v_open) { Behind r = (Behind)0; r.in_front = v_in_front; r.height = v_height; r.open = v_open; return r; }
[[vk::binding(0, 0)]] ConstantBuffer<Camera> camera : register(b0, space0);
static const uint SHADOW_MAPS = 8u;
static const uint SHADOW_LAND_FIRST = 5u;
static const uint SHADOW_ORDER[5] = {0u, 2u, 1u, 3u, 4u};
static const uint SHADOW_HELD = 3u;
[[vk::binding(1, 0)]] ConstantBuffer<Shadows> shadows : register(b1, space0);
[[vk::binding(2, 0)]] Texture2DArray<float> shadow_cascades : register(t2, space0);
[[vk::binding(3, 0)]] Texture2D<float> shadow_wide : register(t3, space0);
[[vk::binding(4, 0)]] SamplerComparisonState shadow_sampler : register(s4, space0);
[[vk::binding(8, 0)]] StructuredBuffer<uint> sun_occluder_texels : register(t8, space0);
uint djk_length_sun_occluder_texels() { uint n, stride; sun_occluder_texels.GetDimensions(n,stride); return n; }
[[vk::binding(9, 0)]] ConstantBuffer<SunOccluders> sun_occluders : register(b9, space0);
static const int SUN_OCCLUDER_SIZE = 256;
static const float SHADOW_EDGE_START = 0.9;
static const float SHADOW_EDGE_END = 0.98;
static const float SHADOW_FILTER_SCALE = 1.5;
static const float AERIAL_SLICES = 32.0;
static const float AERIAL_NEAR = 20.0;
static const float AERIAL_FAR = 450000.0;
[[vk::binding(6, 0)]] Texture3D<float4> aerial_volume : register(t6, space0);
[[vk::binding(7, 0)]] SamplerState aerial_sampler : register(s7, space0);
static const float EXTENT = 40000.0;
static const float EDGE = 0.15;
static const float FLOOR = 0.0;
static const float naval_ocean_sky_environment_PI = 3.141592653589793;
static const float CUBEUV_R0 = 1.0;
static const float CUBEUV_M0 = -2.0;
static const float CUBEUV_R1 = 0.8;
static const float CUBEUV_M1 = -1.0;
static const float CUBEUV_R4 = 0.4;
static const float CUBEUV_M4 = 2.0;
static const float CUBEUV_R5 = 0.305;
static const float CUBEUV_M5 = 3.0;
static const float CUBEUV_R6 = 0.21;
static const float CUBEUV_M6 = 4.0;
static const float CUBEUV_MIN_MIP_LEVEL = 4.0;
static const float CUBEUV_MIN_TILE_SIZE = 16.0;
[[vk::binding(0, 1)]] ConstantBuffer<Lake> lake : register(b0, space1);
[[vk::binding(1, 1)]] Texture2D<float4> lake_mask : register(t1, space1);
[[vk::binding(2, 1)]] SamplerState mask_sampler : register(s2, space1);
[[vk::binding(3, 1)]] Texture2D<float4> scene_color : register(t3, space1);
[[vk::binding(4, 1)]] Texture2D<float> scene_depth : register(t4, space1);
[[vk::binding(5, 1)]] Texture2D<float4> cloud_map : register(t5, space1);
[[vk::binding(6, 1)]] SamplerState cloud_sampler : register(s6, space1);
[[vk::binding(7, 1)]] ConstantBuffer<CloudShadow> cloud_params : register(b7, space1);
[[vk::binding(0, 2)]] Texture2D<float4> sky_atlas : register(t0, space2);
[[vk::binding(1, 2)]] SamplerState sky_sampler : register(s1, space2);
[[vk::binding(2, 2)]] ConstantBuffer<SkyEnvironment> sky_env : register(b2, space2);
// tw_water_grade.slang
[[vk::binding(3, 2)]] ConstantBuffer<DjkWaterGrade> water_grade : register(b3, space2);
[[vk::binding(4, 2)]] Texture3D<float4> water_grade_lut : register(t4, space2);
[[vk::binding(5, 2)]] Texture3D<float4> twPonlaiHaze : register(t5, space2);
[[vk::binding(6, 2)]] ConstantBuffer<PonlaiSeaHaze> twPonlaiHazeParams : register(b6, space2);
static const float PI = 3.141592653589793;
static const float RIPPLE_RESOLVED = 0.6;
static const uint SHADOW_QUALITY = 1u;
[[vk::binding(10, 1)]] Texture2D<float4> jka_lake_noise : register(t10, space1);
[[vk::binding(11, 1)]] SamplerState jka_lake_repeat : register(s11, space1);
[[vk::binding(12, 1)]] Texture2DArray<float4> jka_lake_planar : register(t12, space1);
[[vk::binding(13, 1)]] SamplerState jka_lake_planar_sampler : register(s13, space1);
[[vk::binding(14, 1)]] Texture2D<float4> lake_fallback_normal : register(t14, space1);
[[vk::binding(15, 1)]] Texture2DArray<float4> lake_wake_atlas : register(t15, space1);
[[vk::binding(23, 1)]] Texture2D<float4> jka_ninja_lake_vd : register(t23, space1);
[[vk::binding(24, 1)]] Texture2D<float4> jka_ninja_lake_pd : register(t24, space1);
[[vk::binding(25, 1)]] Texture2D<float4> jka_ninja_lake_flow : register(t25, space1);
[[vk::binding(26, 1)]] ConstantBuffer<JkaNinjaLakeWake> jka_ninja_lake : register(b26, space1);
[[vk::binding(28, 1)]] Texture2D<float4> jka_wake_foam : register(t28, space1);
[[vk::binding(19, 1)]] Texture2DArray<float4> source_water_frames : register(t19, space1);
static const float SOURCE_WATER_COAST_TILE_M = 19.2;
[[vk::binding(16, 1)]] ConstantBuffer<JkaWaterBoundary> jka_boundary : register(b16, space1);
[[vk::binding(22, 1)]] Texture2D<float4> jka_sky_roof : register(t22, space1);
// The water's light where the map's baked light lights it: without a sun, and rivers of a map that is not relit
// (lake.room.z > 0): rgb E / PI, a 1 where no sky reflects.
[[vk::binding(31, 1)]] Texture2D<float4> jka_room_light : register(t31, space1);
static const float JKA_WATER_COVER_REACH = 2048.0;
// The sky the water sees past its roofs (jka-client-core weather/field/sky_share.rs): R share * known, G known.
[[vk::binding(36, 1)]] Texture2D<float4> jka_sky_share : register(t36, space1);
float3 curved(float3 world);
float4 world_to_clip(float3 world);
float view_depth(float depth);
bool shadows_enabled();
bool shadow_land_on();
float3 shadow_coord(uint index, float3 position, float3 normal);
float shadow_bspline(float x);
float shadow_filter_combine(float4 gathers[9], float2 f);
float shadow_filter_wide(float3 coord, float size);
float shadow_filter_cascade(int layer, float3 coord, float size);
float shadow_compare(uint index, float3 coord, bool soft);
float shadow_cover(uint index, float3 position);
float occluder_half(uint bits);
float occluder_texel(int x, int y, float depth);
float occluder_transmittance(float3 position);
float water_shadow_map(uint index, float3 position, bool soft);
float water_view_shadow(uint index, float3 coord);
float water_sun_shadow(float3 position, uint quality);
float water_land_shadow(float3 position);
bool water_shadow_soft(uint index, uint quality);
float aerial_slice_of(float distance);
float aerial_near_share(float distance);
AerialSample aerial_sample(Texture3D<float4> volume, SamplerState volume_sampler, float2 uv, float distance);
AerialSample aerial_at(float3 world);
float3 aerial_apply(float3 color, float3 world);
float3 shadow_uv(CloudShadow params, float3 position);
float shade(CloudShadow params, float value, float edge);
float clear_berth(CloudShadow params, float3 position, float shadow);
float cloud_shadow(Texture2D<float4> map, SamplerState map_sampler, CloudShadow params, float3 position);
float noise_hash(int x, int y, uint seed_mix);
uint noise_seed(uint seed);
float value_noise(float2 p, uint seed);
float cube_uv_face(float3 direction);
float2 cube_uv_face_uv(float3 direction, float face);
float cube_uv_roughness_to_mip(float roughness);
CubeUvPoint cube_uv_point(float3 direction);
float2 cube_uv_point_texel(CubeUvPoint djk_point, float mip_int_in, float max_mip);
float3 cube_uv_point_bilinear(Texture2D<float4> atlas, SamplerState atlas_sampler, SkyEnvironment env, CubeUvPoint djk_point, float mip_int);
float2 env_level(SkyEnvironment env, float roughness);
float3 env_radiance_level(Texture2D<float4> atlas, SamplerState atlas_sampler, SkyEnvironment env, float3 direction, float2 level);
float3 env_radiance(Texture2D<float4> atlas, SamplerState atlas_sampler, SkyEnvironment env, float3 direction, float roughness);
float3 env_irradiance(Texture2D<float4> atlas, SamplerState atlas_sampler, SkyEnvironment env, float3 normal);
void wavelet(inout Ripples r, float2 xz, float footprint, float2 wind, float variance, float4 turn, float3 shape);
Ripples ripples(float2 xz, float footprint, float2 wind, float variance);
Behind behind_at(int2 pixel, float3 world, float view_z);
float3 jka_lake_surface(float2 xz);
float3 jka_lake_reflection(float3 world, float3 up, float3 fallback);
float3 jka_lake_ssr(float3 world, float3 normal, float3 fallback);
float4 jka_lake_project(float3 world);
float3 jka_lake_world(VertexIn input);
float jka_lake_host_foam(float2 world);
float jka_foam_ride(float2 cm, float2 uv, float t, float fresh, out float4 at);
float jka_host_foam_coverageAt(float2 cm, float t);
float jka_host_foam_coverage(float4 at, float second, float2 cm, float amount, float t);
float jka_lake_broken_foam(float2 cm, float2 uv, float foam, float t);
float4 jka_lake_ninja_wake(float2 world);
float4 lake_wake(float2 world);
float2 source_water_amounts();
float3 source_water_coast_sample(float2 uv, float2 gx, float2 gy, bool loaded);
float3 source_water_normal(float2 world, bool beneath, float2 ninja);
float source_water_fog(float below, float3 ray);
void jka_lake_light(float2 xz, out float3 sun, out float3 sky);
float3 jka_lake_scatter(float3 down, float path, float3 sun, float3 sky);
float source_water_open_shelf(bool open);
float3 source_water_reflection(float3 world, float3 up, float2 offset, float3 fallback);
float4 source_water_beneath(VertexOut input, float3 n);
bool jka_water_is_admitted_exterior(float2 grid);
bool jka_water_covered(float2 grid, float height);
float jka_water_sky_admission(float2 grid);
float jka_water_sun_admission(float2 grid, float sky);
bool jka_water_contains(float2 grid);
float3 curved(float3 world) {
let across = world.xz - camera.position.xz;
    return float3(world.x, world.y - camera.curvature * dot(across, across), world.z);
}
float4 world_to_clip(float3 world) {
return mul(float4(curved(world), 1.0), camera.view_projection);
}
float view_depth(float depth) {
return camera.far * camera.near / (depth * (camera.far - camera.near) + camera.near);
}
bool shadows_enabled() {
return shadows.settings.z > 0.5;
}
bool shadow_land_on() {
return shadows.settings.w > 0.5;
}
float3 shadow_coord(uint index, float3 position, float3 normal) {
let map = shadows.maps[index];
    let projected = mul(float4(position + normal * map.params.z, 1.0), map.djk_matrix);
    let coord = projected.xyz / projected.w;
    return float3(coord.xy, coord.z + map.params.w);
}
float shadow_bspline(float x) {
let a = abs(x);
    if (a < 1.0) {
        return (4.0 - 6.0 * a * a + 3.0 * a * a * a) / 6.0;
    }
    let b = max(2.0 - a, 0.0);
    return b * b * b / 6.0;
}
float shadow_filter_combine(float4 gathers[9], float2 f) {
var g = gathers;
    float wx[6] = {};
    float wy[6] = {};
    var sx = 0.0;
    var sy = 0.0;
    for (var k = 0; k < 6; k++) {
        wx[k] = shadow_bspline((float(k) - 2.0 - f.x) / SHADOW_FILTER_SCALE);
        wy[k] = shadow_bspline((float(k) - 2.0 - f.y) / SHADOW_FILTER_SCALE);
        sx += wx[k];
        sy += wy[k];
    }
    var sum = 0.0;
    for (var by = 0; by < 3; by++) {
        for (var bx = 0; bx < 3; bx++) {
            
            let c = g[by * 3 + bx];
            let x0 = wx[bx * 2];
            let x1 = wx[bx * 2 + 1];
            let y0 = wy[by * 2];
            let y1 = wy[by * 2 + 1];
            sum += (c.w * x0 + c.z * x1) * y0 + (c.x * x0 + c.y * x1) * y1;
        }
    }
    return sum / (sx * sy);
}
float shadow_filter_wide(float3 coord, float size) {
let p = coord.xy * size - 0.5;
    let base = floor(p);
    let uv = (base + 1.0) / size;
    let z = coord.z;
    float4 djk_items[9] = {textureGatherCompare(shadow_wide, shadow_sampler, uv, z, int2(-2, -2)), textureGatherCompare(shadow_wide, shadow_sampler, uv, z, int2(0, -2)), textureGatherCompare(shadow_wide, shadow_sampler, uv, z, int2(2, -2)), textureGatherCompare(shadow_wide, shadow_sampler, uv, z, int2(-2, 0)), textureGatherCompare(shadow_wide, shadow_sampler, uv, z, int2(0, 0)), textureGatherCompare(shadow_wide, shadow_sampler, uv, z, int2(2, 0)), textureGatherCompare(shadow_wide, shadow_sampler, uv, z, int2(-2, 2)), textureGatherCompare(shadow_wide, shadow_sampler, uv, z, int2(0, 2)), textureGatherCompare(shadow_wide, shadow_sampler, uv, z, int2(2, 2))};
    return shadow_filter_combine(djk_items, p - base);
}
float shadow_filter_cascade(int layer, float3 coord, float size) {
let p = coord.xy * size - 0.5;
    let base = floor(p);
    let uv = (base + 1.0) / size;
    let z = coord.z;
    float4 djk_items[9] = {textureGatherCompare(shadow_cascades, shadow_sampler, uv, layer, z, int2(-2, -2)), textureGatherCompare(shadow_cascades, shadow_sampler, uv, layer, z, int2(0, -2)), textureGatherCompare(shadow_cascades, shadow_sampler, uv, layer, z, int2(2, -2)), textureGatherCompare(shadow_cascades, shadow_sampler, uv, layer, z, int2(-2, 0)), textureGatherCompare(shadow_cascades, shadow_sampler, uv, layer, z, int2(0, 0)), textureGatherCompare(shadow_cascades, shadow_sampler, uv, layer, z, int2(2, 0)), textureGatherCompare(shadow_cascades, shadow_sampler, uv, layer, z, int2(-2, 2)), textureGatherCompare(shadow_cascades, shadow_sampler, uv, layer, z, int2(0, 2)), textureGatherCompare(shadow_cascades, shadow_sampler, uv, layer, z, int2(2, 2))};
    return shadow_filter_combine(djk_items, p - base);
}
float shadow_compare(uint index, float3 coord, bool soft) {
let size = shadows.maps[index].params.x;
    if (index == 1u) {
        if (soft) {
            return shadow_filter_wide(coord, size);
        }
        return textureSampleCompareLevel(shadow_wide, shadow_sampler, coord.xy, coord.z);
    }
    let layer = djk_select(int(index) - 1, 0, index == 0u);
    if (soft) {
        return shadow_filter_cascade(layer, coord, size);
    }
    return textureSampleCompareLevel(shadow_cascades, shadow_sampler, coord.xy, layer, coord.z);
}
float shadow_cover(uint index, float3 position) {
let projected = mul(float4(position, 1.0), shadows.maps[index].djk_matrix);
    let coord = projected.xyz / projected.w;
    let edge = max(abs(coord.x - 0.5), abs(coord.y - 0.5)) * 2.0;
    let depth = djk_select(0.0, 1.0, coord.z >= 0.0 && coord.z <= 1.0);
    var cover = (1.0 - smoothstep(SHADOW_EDGE_START, SHADOW_EDGE_END, edge)) * depth;
    if (index == 0u) {
        cover *= 1.0 - smoothstep(0.0, 1.0, dot(shadows.seam.xyz, position) + shadows.seam.w);
    }
    return cover;
}
float occluder_half(uint bits) {
let magnitude = bits & 0x7fffu;
    return djk_select(asfloat((magnitude + 0x1c000u) << 13u), 0.0, magnitude < 0x400u);
}
float occluder_texel(int x, int y, float depth) {
let index = clamp(y, 0, SUN_OCCLUDER_SIZE - 1) * SUN_OCCLUDER_SIZE + clamp(x, 0, SUN_OCCLUDER_SIZE - 1);
    let pair = sun_occluder_texels[SUN_OCCLUDER_SIZE * SUN_OCCLUDER_SIZE + index / 2];
    let optical = occluder_half(djk_select(pair & 0xffffu, pair >> 16u, (index & 1) == 1));
    
    if (optical <= 0.0) {
        return 1.0;
    }
    let span = sun_occluder_texels[index];
    let front = sun_occluders.params.x - occluder_half(span & 0xffffu);
    let back = sun_occluders.params.y + occluder_half(span >> 16u);
    let share = clamp((depth - front) / max(back - front, 1.0), 0.0, 1.0);
    return exp(-optical * share);
}
float occluder_transmittance(float3 position) {
if (sun_occluders.params.w < 0.5) {
        return 1.0;
    }
    let uv = float2(dot(position, sun_occluders.axis_u.xyz) + sun_occluders.axis_u.w,
        dot(position, sun_occluders.axis_v.xyz) + sun_occluders.axis_v.w);
    let edge = min(min(uv.x, 1.0 - uv.x), min(uv.y, 1.0 - uv.y));
    if (edge <= 0.0) {
        return 1.0;
    }
    let depth = dot(position, sun_occluders.axis_d.xyz) + sun_occluders.axis_d.w;
    let p = uv * float(SUN_OCCLUDER_SIZE) - 0.5;
    let base = int2(floor(p));
    let f = p - floor(p);
    let top = lerp(occluder_texel(base.x, base.y, depth), occluder_texel(base.x + 1, base.y, depth), f.x);
    let bottom = lerp(occluder_texel(base.x, base.y + 1, depth), occluder_texel(base.x + 1, base.y + 1, depth), f.x);
    
    return lerp(1.0, lerp(top, bottom, f.y), clamp(edge * 32.0, 0.0, 1.0) * shadows.settings.x);
}
float water_shadow_map(uint index, float3 position, bool soft) {
let coord = shadow_coord(index, position, float3(0.0, 1.0, 0.0));
    if (any(coord < float3(0.0)) || any(coord > float3(1.0))) {
        return 1.0;
    }
    if (shadows.maps[index].hulls.z > 0.5) {
        return lerp(1.0, water_view_shadow(index, coord), shadows.settings.x);
    }
    return lerp(1.0, shadow_compare(index, coord, soft), shadows.settings.x);
}
float water_view_shadow(uint index, float3 coord) {
let map = shadows.maps[index];
    let layer = int(index) - 1;
    let p = coord.xy * map.params.x - 0.5;
    let base = floor(p);
    let f = p - base;
    let uv = (base + 1.0) / map.params.x;
    let lit = textureGatherCompare(shadow_cascades, shadow_sampler, uv, layer, coord.z);
    let past_first = textureGatherCompare(shadow_cascades, shadow_sampler, uv, layer, map.hulls.x);
    let past_last = textureGatherCompare(shadow_cascades, shadow_sampler, uv, layer, map.hulls.y);
    
    
    let visible = float4(1.0) - (float4(1.0) - lit) * past_first * (float4(1.0) - past_last);
    
    return lerp(lerp(visible.w, visible.z, f.x), lerp(visible.x, visible.y, f.x), f.y);
}
float water_sun_shadow(float3 position, uint quality) {
if (!shadows_enabled() || quality == 0u) {
        return 1.0;
    }
    
    
    
    var rest = 1.0;
    var result = 0.0;
    
    var held = 0.0;
    var beyond = 1.0;
    for (var k = 0u; k < 5u; k++) {
        let i = SHADOW_ORDER[k];
        if (rest > 0.0 && shadows.maps[i].state.x >= 0.5) {
            let share = shadow_cover(i, position);
            if (share > 0.0) {
                result += rest * share * water_shadow_map(i, position, water_shadow_soft(i, quality));
                rest *= 1.0 - share;
            }
        }
        if (k + 1u == SHADOW_HELD) {
            held = result;
            beyond = rest;
        }
        if (rest <= 0.0 && k + 1u >= SHADOW_HELD) {
            break;
        }
    }
    
    
    var outside = result - held + rest;
    if (beyond > 0.0 && shadow_land_on()) {
        outside = min(outside, beyond * water_land_shadow(position));
    }
    return (held + outside) * occluder_transmittance(position);
}
float water_land_shadow(float3 position) {
var rest = 1.0;
    var result = 0.0;
    for (var i = SHADOW_LAND_FIRST; i < SHADOW_MAPS; i++) {
        if (shadows.maps[i].state.x < 0.5) {
            continue;
        }
        let share = shadow_cover(i, position);
        if (share > 0.0) {
            result += rest * share * water_shadow_map(i, position, false);
            rest *= 1.0 - share;
            if (rest <= 0.0) {
                break;
            }
        }
    }
    return result + rest;
}
bool water_shadow_soft(uint index, uint quality) {
return ((index == 0u || index == 2u) && quality >= 2u) || (index == 1u && quality >= 3u);
}
float aerial_slice_of(float distance) {
let k = log(max(distance, AERIAL_NEAR) / AERIAL_NEAR) / log(AERIAL_FAR / AERIAL_NEAR) * (AERIAL_SLICES - 1.0);
    return clamp(k, 0.0, AERIAL_SLICES - 1.0);
}
float aerial_near_share(float distance) {
return clamp(distance / AERIAL_NEAR, 0.0, 1.0);
}
AerialSample aerial_sample(Texture3D<float4> volume, SamplerState volume_sampler, float2 uv, float distance) {
let at = clamp(uv, float2(0.0), float2(1.0));
    let k = aerial_slice_of(distance);
    let layers = 2.0 * AERIAL_SLICES;
    let share = aerial_near_share(distance);
    AerialSample air = (AerialSample)0;
    air.inscatter = textureSampleLevel(volume, volume_sampler, float3(at, (k + 0.5) / layers), 0.0).rgb * share;
    let opacity = textureSampleLevel(volume, volume_sampler, float3(at, (AERIAL_SLICES + k + 0.5) / layers), 0.0).rgb;
    air.transmittance = 1.0 - opacity * share;
    return air;
}
AerialSample aerial_at(float3 world) {
let clip = world_to_clip(world);
    let ndc = clip.xy / max(clip.w, 1e-6);
    let uv = float2(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
    return aerial_sample(aerial_volume, aerial_sampler, uv, distance(world, camera.position));
}
float3 aerial_apply(float3 color, float3 world) {
let air = aerial_at(world);
    return color * air.transmittance + air.inscatter;
}
float3 shadow_uv(CloudShadow params, float3 position) {
let sun = params.sun_direction;
    let ground = position.xz - sun.xz * (position.y / max(sun.y, 0.02));
    let edge = max(abs(ground.x - params.camera.x), abs(ground.y - params.camera.y)) / (EXTENT / 2.0);
    return float3((ground - params.wind_offset) / EXTENT, edge);
}
float shade(CloudShadow params, float value, float edge) {
let t = clamp((edge - 1.0) / (1.0 - EDGE - 1.0), 0.0, 1.0);
    let fade = t * t * (3.0 - 2.0 * t);
    return lerp(1.0, lerp(FLOOR, 1.0, value), params.strength * fade * params.enabled);
}
float clear_berth(CloudShadow params, float3 position, float shadow) {
if (params.clearing.w <= 0.0) {
        return shadow;
    }
    let clear = 1.0 - smoothstep(params.clearing.z, params.clearing.w, distance(position.xz, params.clearing.xy));
    return lerp(shadow, 1.0, clear);
}
float cloud_shadow(Texture2D<float4> map, SamplerState map_sampler, CloudShadow params, float3 position) {
let at = shadow_uv(params, position);
    let size = params.size;
    let coord = at.xy * size - 0.5;
    let base = floor(coord);
    let f = coord - base;
    let f2 = f * f;
    let f3 = f2 * f;
    let one = 1.0 - f;
    let w0 = one * one * one / 6.0;
    let w1 = (f3 * 3.0 - f2 * 6.0 + 4.0) / 6.0;
    let w2 = (f3 * -3.0 + f2 * 3.0 + f * 3.0 + 1.0) / 6.0;
    let w3 = f3 / 6.0;
    let g0 = w0 + w1;
    let g1 = w2 + w3;
    let p0 = (base - 0.5 + w1 / g0) / size;
    let p1 = (base + 1.5 + w3 / g1) / size;
    let a = textureSampleLevel(map, map_sampler, float2(p1.x, p1.y), 0.0).r;
    let b = textureSampleLevel(map, map_sampler, float2(p0.x, p1.y), 0.0).r;
    let c = textureSampleLevel(map, map_sampler, float2(p1.x, p0.y), 0.0).r;
    let d = textureSampleLevel(map, map_sampler, float2(p0.x, p0.y), 0.0).r;
    return clear_berth(params, position, shade(params, lerp(lerp(a, b, g0.x), lerp(c, d, g0.x), g0.y), at.z));
}
float noise_hash(int x, int y, uint seed_mix) {
let h0 = (asuint(x) * 0x27d4eb2du) ^ (asuint(y) * 0x165667b1u) ^ seed_mix;
    let h1 = (h0 ^ (h0 >> 15u)) * 0x85ebca6bu;
    let h2 = (h1 ^ (h1 >> 13u)) * 0xc2b2ae35u;
    return float(h2 ^ (h2 >> 16u)) * (1.0 / 4294967296.0);
}
uint noise_seed(uint seed) {
return seed * 0x9e3779b9u;
}
float value_noise(float2 p, uint seed) {
let mixed = noise_seed(seed);
    let cell = floor(p);
    let f = p - cell;
    let s = f * f * (3.0 - 2.0 * f);
    let x = int(cell.x);
    let y = int(cell.y);
    let top = lerp(noise_hash(x, y, mixed), noise_hash(x + 1, y, mixed), s.x);
    let bottom = lerp(noise_hash(x, y + 1, mixed), noise_hash(x + 1, y + 1, mixed), s.x);
    return lerp(top, bottom, s.y);
}
float cube_uv_face(float3 direction) {
let a = abs(direction);
    if (a.x > a.z) {
        if (a.x > a.y) {
            return djk_select(3.0, 0.0, direction.x > 0.0);
        }
        return djk_select(4.0, 1.0, direction.y > 0.0);
    }
    if (a.z > a.y) {
        return djk_select(5.0, 2.0, direction.z > 0.0);
    }
    return djk_select(4.0, 1.0, direction.y > 0.0);
}
float2 cube_uv_face_uv(float3 direction, float face) {
float2 uv = (float2)0;
    if (face == 0.0) {
        uv = float2(direction.z, direction.y) / abs(direction.x);
    } else if (face == 1.0) {
        uv = float2(-direction.x, -direction.z) / abs(direction.y);
    } else if (face == 2.0) {
        uv = float2(-direction.x, direction.y) / abs(direction.z);
    } else if (face == 3.0) {
        uv = float2(-direction.z, direction.y) / abs(direction.x);
    } else if (face == 4.0) {
        uv = float2(-direction.x, direction.z) / abs(direction.y);
    } else {
        uv = float2(direction.x, direction.y) / abs(direction.z);
    }
    return 0.5 * (uv + 1.0);
}
float cube_uv_roughness_to_mip(float roughness) {
if (roughness >= CUBEUV_R1) {
        return (CUBEUV_R0 - roughness) * (CUBEUV_M1 - CUBEUV_M0) / (CUBEUV_R0 - CUBEUV_R1) + CUBEUV_M0;
    } else if (roughness >= CUBEUV_R4) {
        return (CUBEUV_R1 - roughness) * (CUBEUV_M4 - CUBEUV_M1) / (CUBEUV_R1 - CUBEUV_R4) + CUBEUV_M1;
    } else if (roughness >= CUBEUV_R5) {
        return (CUBEUV_R4 - roughness) * (CUBEUV_M5 - CUBEUV_M4) / (CUBEUV_R4 - CUBEUV_R5) + CUBEUV_M4;
    } else if (roughness >= CUBEUV_R6) {
        return (CUBEUV_R5 - roughness) * (CUBEUV_M6 - CUBEUV_M5) / (CUBEUV_R5 - CUBEUV_R6) + CUBEUV_M5;
    }
    return -2.0 * log2(1.16 * roughness);
}
CubeUvPoint cube_uv_point(float3 direction) {
let face = cube_uv_face(direction);
    return djk_make_CubeUvPoint(cube_uv_face_uv(direction, face), face);
}
float2 cube_uv_point_texel(CubeUvPoint djk_point, float mip_int_in, float max_mip) {
var face = djk_point.face;
    let filter_int = max(CUBEUV_MIN_MIP_LEVEL - mip_int_in, 0.0);
    let mip_int = max(mip_int_in, CUBEUV_MIN_MIP_LEVEL);
    let face_size = exp2(mip_int);
    var uv = djk_point.uv * (face_size - 2.0) + 1.0;
    if (face > 2.0) {
        uv.y += face_size;
        face -= 3.0;
    }
    uv.x += face * face_size;
    uv.x += filter_int * 3.0 * CUBEUV_MIN_TILE_SIZE;
    uv.y += 4.0 * (exp2(max_mip) - face_size);
    return uv;
}
float3 cube_uv_point_bilinear(Texture2D<float4> atlas, SamplerState atlas_sampler, SkyEnvironment env, CubeUvPoint djk_point, float mip_int) {
let uv = cube_uv_point_texel(djk_point, mip_int, env.max_mip) * env.texel_size;
    return textureSampleLevel(atlas, atlas_sampler, uv, 0.0).rgb;
}
float2 env_level(SkyEnvironment env, float roughness) {
let mip = clamp(cube_uv_roughness_to_mip(roughness), CUBEUV_M0, env.max_mip);
    return float2(floor(mip), frac(mip));
}
float3 env_radiance_level(Texture2D<float4> atlas, SamplerState atlas_sampler, SkyEnvironment env, float3 direction, float2 level) {
let djk_point = cube_uv_point(direction);
    let color0 = cube_uv_point_bilinear(atlas, atlas_sampler, env, djk_point, level.x);
    if (level.y == 0.0) {
        return color0;
    }
    let color1 = cube_uv_point_bilinear(atlas, atlas_sampler, env, djk_point, level.x + 1.0);
    return lerp(color0, color1, level.y);
}
float3 env_radiance(Texture2D<float4> atlas, SamplerState atlas_sampler, SkyEnvironment env, float3 direction, float roughness) {
return env_radiance_level(atlas, atlas_sampler, env, direction, env_level(env, roughness));
}
float3 env_irradiance(Texture2D<float4> atlas, SamplerState atlas_sampler, SkyEnvironment env, float3 normal) {
return env_radiance(atlas, atlas_sampler, env, normal, 1.0) * naval_ocean_sky_environment_PI;
}
[shader("vertex")]
VertexOut vertex(VertexIn input) {
    let world = jka_lake_world(input);
    let drawn = curved(world);
    VertexOut output = (VertexOut)0;
    output.clip = jka_lake_project(drawn);
    output.world = world;
    output.depth = float2(-(mul(float4(drawn, 1.0), camera.view)).z, 0.0);
    return output;
}
void wavelet(inout Ripples r, float2 xz, float footprint, float2 wind, float variance, float4 turn, float3 shape) {
let heading = float2(wind.x * turn.x - wind.y * turn.y, wind.x * turn.y + wind.y * turn.x);
    let phase = turn.z * dot(heading, xz) - turn.w * camera.time + shape.y;
    let shown = 1.0 - smoothstep(0.1, 0.2, footprint / shape.x);
    let share = variance * RIPPLE_RESOLVED * shape.z;
    
    r.slope += heading * (sqrt(2.0 * share) * cos(phase) * shown);
    r.unresolved -= share * shown;
}
Ripples ripples(float2 xz, float footprint, float2 wind, float variance) {
var r = djk_make_Ripples(float2(0.0), variance);
    wavelet(r, xz, footprint, wind, variance, float4(0.92866, 0.37092, 16.9816, 12.9208), float3(0.37, 0.0, 0.22));
    wavelet(r, xz, footprint, wind, variance, float4(0.86782, -0.49688, 8.8496, 9.3201), float3(0.71, 1.3, 0.24));
    wavelet(r, xz, footprint, wind, variance, float4(0.99281, 0.11971, 4.7963, 6.8600), float3(1.31, 2.9, 0.27));
    wavelet(r, xz, footprint, wind, variance, float4(0.89157, -0.45289, 2.5857, 5.0365), float3(2.43, 4.1, 0.27));
    r.unresolved = max(r.unresolved, variance * 0.05);
    return r;
}
Behind behind_at(int2 pixel, float3 world, float view_z) {
let depth = textureLoad(scene_depth, pixel, 0);
    let ray = normalize(curved(world) - camera.position);
    let axis = max(-(mul(float4(ray, 0.0), camera.view)).z, 1e-3);
    let behind_view = view_depth(depth);
    let drawn = camera.position + ray * (behind_view / axis);
    let across = drawn.xz - camera.position.xz;
    return djk_make_Behind((behind_view - view_z) / axis, drawn.y + camera.curvature * dot(across, across), depth <= 0.0);
}
float3 jka_lake_surface(float2 xz) {
if (lake.deformation.y < 0.5 || lake.deformation.x <= 0.0) { return float3(0.0); }
    let delta = float3(xz.x - camera.position.x, -camera.position.y, xz.y - camera.position.z);
    let range = length(delta);
    let t = clamp((range - 12.0) / 20.0, 0.0, 1.0);
    let kept = 1.0 - t * t * (3.0 - 2.0 * t);
    if (kept <= 0.0) { return float3(0.0); }
    let fade_slope = (-6.0 * t * (1.0 - t) / 20.0) * delta.xz / max(range, 1e-4);
    
    
    // Both layers travel with the wind, the second 20 degrees off it (lakes.rs relief_at).
    // Taller waves are longer (deformation.w), and each layer runs at its own length's deep-water speed,
    // sqrt(g * length / 2 pi): 6.25 m and 7.8 m waves at 3.12 and 3.49 m/s, times the root of the stretch.
    let stretch = max(lake.deformation.w, 1.0);
    let drift = lake.wind.xy / sqrt(stretch);
    let first = textureSampleLevel(jka_lake_noise, jka_lake_repeat,
        xz / (32.0 * stretch) - drift * 0.09762, 0.0).rgb;
    let second = textureSampleLevel(jka_lake_noise, jka_lake_repeat,
        float2(xz.y, -xz.x) / (40.0 * stretch) + float2(drift.x * 0.030582 - drift.y * 0.081791,
            drift.x * 0.081791 + drift.y * 0.030582), 0.0).rgb;
    var field = first * 0.6 + float3(second.x, -second.z * 0.8, second.y * 0.8) * 0.4;
    field.yz /= stretch;
    let uv = (xz - lake.mask.xy) * lake.mask.zw;
    let shore = textureSampleLevel(lake_mask, mask_sampler, uv, 0.0).r;
    let gain = lake.deformation.x * shore;
    return float3(field.x * kept, field.yz * kept + field.x * fade_slope) * gain;
}
float3 jka_lake_reflection(float3 world, float3 up, float3 fallback) {
if (lake.tint.w <= 0.0) { return fallback; }
    if (lake.reflection.y > 0.5 && lake.reflection.y < 1.5) {
        return jka_lake_ssr(world, up, fallback);
    }
    if (lake.reflection.x < 0.0) { return fallback; }
    
    
    let djk_point = world.xz + up.xz * 0.2;
    let projected = mul(float4(djk_point.x, 0.0, djk_point.y, 1.0), camera.view_projection);
    if (projected.w <= 0.0) { return fallback; }
    let uv = projected.xy / projected.w * float2(0.5, -0.5) + float2(0.5);
    if (any(uv <= float2(0.0)) || any(uv >= float2(1.0))) { return fallback; }
    let reflected = textureSampleLevel(jka_lake_planar, jka_lake_planar_sampler, uv, int(lake.reflection.x), 0.0);
    
    return reflected.rgb + fallback * (1.0 - clamp(reflected.a + 1.0, 0.0, 1.0));
}
float3 jka_lake_ssr(float3 world, float3 normal, float3 fallback) {
let reflected = reflect(normalize(world - camera.position), normal);
    let origin = world + normal * 0.08;
    let forward = -(mul(float4(reflected, 0.0), camera.view)).z >= 0.0;
    let count = clamp(uint(lake.reflection.z), 8u, 32u);
    let reach = max(lake.reflection.w, 1.0);
    var previous = 0.0;
    var previous_delta = -1.0;
    for (var i = 1u; i <= count; i += 1u) {
        let fraction = float(i) / float(count);
        
        
        let near_reach = min(reach, 8.0);
        let near_fraction = min(fraction * 1.5, 1.0);
        let far_fraction = max(fraction * 3.0 - 2.0, 0.0);
        let distance = 0.04 + near_reach * near_fraction * near_fraction
            + (reach - near_reach) * far_fraction;
        let djk_point = origin + reflected * distance;
        if (djk_point.y < -0.1) { break; }
        let clip = mul(float4(djk_point, 1.0), camera.view_projection);
        if (clip.w <= 0.0) { break; }
        let uv = clip.xy / clip.w * float2(0.5, -0.5) + float2(0.5);
        if (any(uv < float2(0.001)) || any(uv > float2(0.999))) { break; }
        let pixel = clamp(int2(uv * camera.viewport.xy), int2(0), int2(camera.viewport.xy) - 1);
        let depth = textureLoad(scene_depth, pixel, 0);
        let ray_depth = -(mul(float4(djk_point, 1.0), camera.view)).z;
        let delta = ray_depth - view_depth(depth);
        let crossing = djk_select(delta <= 0.0 && previous_delta > 0.0,
            delta >= 0.0 && previous_delta < 0.0, forward);
        if (depth > 0.0 && crossing) {
            var lo = previous;
            var hi = distance;
            var hit_uv = uv;
            var hit_delta = abs(delta);
            for (var refine = 0u; refine < 5u; refine += 1u) {
                let mid = (lo + hi) * 0.5;
                let p = origin + reflected * mid;
                let c = mul(float4(p, 1.0), camera.view_projection);
                let u = c.xy / c.w * float2(0.5, -0.5) + float2(0.5);
                let xy = clamp(int2(u * camera.viewport.xy), int2(0), int2(camera.viewport.xy) - 1);
                let d = textureLoad(scene_depth, xy, 0);
                let difference = -(mul(float4(p, 1.0), camera.view)).z - view_depth(d);
                if (d > 0.0 && djk_select(difference <= 0.0, difference >= 0.0, forward)) {
                    hi = mid; hit_uv = u; hit_delta = abs(difference);
                }
                else { lo = mid; }
            }
            
            if (hit_delta < 0.15 + distance * 0.03) {
                let xy = clamp(int2(hit_uv * camera.viewport.xy), int2(0), int2(camera.viewport.xy) - 1);
                let edge = min(min(hit_uv.x, 1.0-hit_uv.x), min(hit_uv.y, 1.0-hit_uv.y));
                let confidence = smoothstep(0.0, 0.06, edge) * (1.0 - smoothstep(reach * 0.8, reach, distance));
                return lerp(fallback, textureLoad(scene_color, xy, 0).rgb, confidence);
            }
            break;
        }
        previous = distance;
        previous_delta = djk_select(delta, -1.0, depth <= 0.0);
    }
    return fallback;
}
float4 jka_lake_project(float3 world) {
var clip = mul(float4(world, 1.0), camera.view_projection);
    
    
    
    if (lake.offset.w > 0.5 && clip.w > 0.0) {
        clip.z = max(clip.z, clip.w * 0.000001);
    }
    return clip;
}
float3 jka_lake_world(VertexIn input) {
    let xz = cdlodIsRect(input.node) ? cdlodRect(input.node, input.grid.xz)
        : cdlodMorph(input.node, input.grid.xz, camera.position, 0.0).worldXZ;
    return float3(xz.x, jka_lake_surface(xz).x, xz.y);
}
[shader("fragment")]
float4 jka_lake_wireframe(VertexOut input) : SV_Target0 {
if (!jka_water_contains(input.world.xz)) { discard; }
    return float4(0.1, 0.85, 1.0, 1.0);
}
float jka_lake_host_foam(float2 world) {
if (jka_ninja_lake.window.w < 0.5) { return 0.0; }
    let cm = float2(world.x, -world.y) * 100.0;
    let uv = (cm - jka_ninja_lake.window.xy) * jka_ninja_lake.window.z + float2(0.5);
    if (any(uv <= float2(0.0)) || any(uv >= float2(1.0))) { return 0.0; }
    let amount = textureSampleLevel(jka_wake_foam, mask_sampler, uv, 0.0).r;
    if (amount <= 0.01) { return 0.0; }
    let edge = min(min(uv.x, 1.0 - uv.x), min(uv.y, 1.0 - uv.y));
    float4 at;
    let second = jka_foam_ride(cm, uv, camera.time, 0.0, at);
    return jka_host_foam_coverage(at, second, cm, amount, camera.time) * smoothstep(0.0, 0.1, edge);
}
// The foam pattern is carried by the water: two copies ride the solved flow half a period apart, each
// faded out where it jumps back. `fresh` 1: each jump takes another piece of the pattern, so patches
// travel and dissolve instead of coming back in place. xy / zw: where the copies are read (cm), returns
// the second one's weight.
float jka_foam_ride(float2 cm, float2 uv, float t, float fresh, out float4 at) {
    let v = jka_ninja_lake_vd.SampleLevel(mask_sampler, uv, 0.0).rg * 130.0;
    let flow = v * min(1.0, 200.0 / max(length(v), 1.0));
    let cycle = t * 0.6 + value_noise(cm * 0.003, 77u);
    let phase = frac(cycle);
    let other = frac(phase + 0.5);
    let turn = floor(float2(cycle, cycle + 0.5));
    let piece = (turn - floor(turn / 64.0) * 64.0) * fresh;
    at = float4(cm - flow * ((phase - 0.5) / 0.6) + piece.x * float2(731.0, 417.0),
        cm - flow * ((other - 0.5) / 0.6) + piece.y * float2(-653.0, 859.0));
    return abs(phase * 2.0 - 1.0);
}
float jka_host_foam_coverageAt(float2 cm, float t) {
    let n1 = value_noise(cm * 0.022 + float2(t * 0.11, t * 0.07), 71u);
    let n2 = value_noise(cm * 0.061 - float2(t * 0.19, 0.0), 72u);
    let n3 = value_noise(cm * 0.16 + float2(0.0, t * 0.3), 73u);
    return n1 * 0.5 + n2 * 0.33 + n3 * 0.17;
}
float jka_host_foam_coverage(float4 at, float second, float2 cm, float amount, float t) {
    let n = saturate((lerp(jka_host_foam_coverageAt(at.xy, t), jka_host_foam_coverageAt(at.zw, t), second) - 0.5) * 2.6 + 0.5);
    let threshold = 1.0 - saturate(amount * 1.15);
    let cover = smoothstep(threshold - 0.1, threshold + 0.1, n) * smoothstep(0.02, 0.15, amount);
    let bubbles = value_noise(cm * 0.45 + float2(t * 0.5, -t * 0.4), 74u);
    return cover * lerp(0.72, 0.96, bubbles) * lerp(0.8, 1.0, saturate(amount));
}
// The Lake material's foam is made for a wading pawn and clips to solid white around a large model
// (host, not the material): there it breaks into patches and lace that move with it. Light wakes keep it.
float jka_lake_broken_foam(float2 cm, float2 uv, float foam, float t) {
    let heavy = smoothstep(0.35, 0.9, foam);
    if (heavy <= 0.0) { return foam; }
    float4 at;
    let second = jka_foam_ride(cm, uv, t, 1.0, at);
    let patches = lerp(value_noise(at.xy * 0.0045, 75u) * 0.62 + value_noise(at.xy * 0.012, 76u) * 0.38,
        value_noise(at.zw * 0.0045, 75u) * 0.62 + value_noise(at.zw * 0.012, 76u) * 0.38, second);
    let amount = lerp(0.05, 0.6, smoothstep(0.3, 0.75, patches));
    return lerp(foam, min(foam, jka_host_foam_coverage(at, second, cm, amount, t) * 0.65 + amount * 0.3), heavy);
}
float4 jka_lake_ninja_wake(float2 world) {
if (jka_ninja_lake.window.w < 0.5) { return float4(0.0); }
    
    let cm = float2(world.x, -world.y) * 100.0;
    let uv = (cm - jka_ninja_lake.window.xy) * jka_ninja_lake.window.z + float2(0.5);
    if (any(uv <= float2(0.0)) || any(uv >= float2(1.0))) { return float4(0.0); }
    let w = ninja_lake_wake(jka_ninja_lake_vd, jka_ninja_lake_pd, jka_ninja_lake_flow,
        mask_sampler, jka_lake_repeat, uv, cm, camera.time);
    
    let edge = min(min(uv.x, 1.0 - uv.x), min(uv.y, 1.0 - uv.y));
    let fade = smoothstep(0.0, 0.1, edge);
    return float4(w.x, -w.y, jka_lake_broken_foam(cm, uv, w.z, camera.time), 0.0) * fade;
}
float4 lake_wake(float2 world) {
if (lake.ripples.w < 0.0) { return float4(0.0); }
    let ripple_uv = (world-lake.ripples.xy)*lake.ripples.z;
    if (any(ripple_uv <= float2(0.0)) || any(ripple_uv >= float2(1.0))) { return float4(0.0); }
    let edge = min(min(ripple_uv.x,1.0-ripple_uv.x),min(ripple_uv.y,1.0-ripple_uv.y));
    return textureSampleLevel(lake_wake_atlas,mask_sampler,ripple_uv,int(lake.ripples.w),0.0)
        * smoothstep(0.0,0.08,edge);
}
float2 source_water_amounts() {
return float2(0.5, 0.25) * (lake.transmission.y / 0.026);
}
float3 source_water_coast_sample(float2 uv, float2 gx, float2 gy, bool loaded) {
if (loaded) {
        return textureSampleGrad(source_water_frames, jka_lake_repeat, uv, 0, gx, gy).rgb;
    }
    return textureSampleGrad(lake_fallback_normal, jka_lake_repeat, uv, gx, gy).rgb;
}
// A layer's offset, given for wind along +x, after the wind's drift so far.
float2 source_water_scroll(float2 along_x) {
    return lake.wind.x * along_x + lake.wind.y * float2(-along_x.y, along_x.x);
}
float3 source_water_normal(float2 world, bool beneath, float2 ninja) {
let lx = ddx(world);
    let ly = ddy(world);
    float3 n = (float3)0;
    let loaded = textureDimensions(source_water_frames).x > 1u;
    
    let tc = world / SOURCE_WATER_COAST_TILE_M;
    let gx = lx / SOURCE_WATER_COAST_TILE_M;
    let gy = ly / SOURCE_WATER_COAST_TILE_M;
    let f45 = float2(tc.x + tc.y, tc.y - tc.x);
    // HL2's three scroll directions, turned as one so that together they travel with the wind. Speeds are the
    // deep-water ones of each layer's median ripple: 2.1 m, 15 m and 4.7 m long at 1.83, 4.85 and 2.72 m/s.
    let scroll0 = source_water_scroll(djk_select(float2(-0.09365, 0.01765), float2(-0.09404, -0.01544), beneath));
    let scroll1 = source_water_scroll(float2(-0.14731, -0.20520));
    let scroll2 = source_water_scroll(float2(-0.02296, 0.13983));
    let n0 = source_water_coast_sample(tc + scroll0, gx, gy, loaded);
    let n1 = source_water_coast_sample(f45 * 0.1 + float2(scroll1.x + scroll1.y, scroll1.y - scroll1.x) * 0.1,
        float2(gx.x + gx.y, gx.y - gx.x) * 0.1, float2(gy.x + gy.y, gy.y - gy.x) * 0.1, loaded);
    let n2 = source_water_coast_sample(float2(tc.y, tc.x) * 0.45 + scroll2.yx * 0.45,
        gx.yx * 0.45, gy.yx * 0.45, loaded);
    n = 0.33 * (n0 + n1 + n2) * 2.0 - 1.0;
    
    let relief = jka_lake_surface(world).yz;
    return float3(n.xy - relief + ninja, n.z);
}
// The path over which distortion and the grazing reflection fade in from the shore.
#if LAKE_RIVER
static const float JKA_LAKE_SHORE_FADE_M = 12.0; // rivers are shallow
#else
static const float JKA_LAKE_SHORE_FADE_M = 60.96;
#endif
float source_water_fog(float below, float3 ray) {
let path = below * length(ray) / max(abs(ray.y), 1e-3);
    return saturate(path / JKA_LAKE_SHORE_FADE_M);
}
// The water is Tidewater's (WaterMaterial__depthFull): absorption and scattering per metre in
// lake.fresh_absorption / fresh_backscatter, lit by the sun and the sky (E / PI).
// The atlas carries the map's key. The lake gets the same weather-adjusted key as Tidewater.
float3 jka_lake_sun() {
    return lake.light_color.rgb * lake.light_direction_intensity.w;
}
void jka_lake_light(float2 xz, out float3 sun, out float3 sky) {
    if (lake.room.z > 0.0) {
        sun = float3(0.0);
        sky = jka_room_light.SampleLevel(mask_sampler, (xz - lake.room.xy) * lake.room.zw, 0.0).rgb;
        return;
    }
    let admission = jka_water_sky_admission(xz);
    sun = jka_lake_sun() * jka_water_sun_admission(xz, admission);
    // A closed room has its own light. Under an open roof there is only less of the sky.
    sky = env_irradiance(sky_atlas, sky_sampler, sky_env, float3(0.0, 1.0, 0.0)) / PI * admission
        + 0.3 * (1.0 - smoothstep(0.0, 0.05, admission));
}
// Single scattering toward the eye along `path` metres of the refracted view `down`.
float3 jka_lake_scatter(float3 down, float path, float3 sun, float3 sky) {
    let sigA = lake.fresh_absorption.rgb;
    let sigS = lake.fresh_backscatter.rgb;
    let sigT = max(sigA + sigS, float3(1e-4));
    let toward = lake.light_direction_intensity.xyz;
    let under = -refract(-toward, float3(0.0, 1.0, 0.0), 1.0 / 1.333); // toward the sun from underwater
    let muS = max(under.y, 0.1);
    let muV = max(-down.y, 0.15);
    let sunIn = sun * (1.0 - (0.02 + 0.98 * pow(1.0 - saturate(max(toward.y, 0.02)), 5.0)));
    let g = 0.86;
    let hg = (1.0 - g * g) / (4.0 * PI) / pow(max(1.0 + g * g - 2.0 * g * dot(down, under), 1e-4), 1.5);
    let phase = hg * 0.7 + 0.02387324;
    let bb = sigS * 0.035;
    let multiple = bb * (0.33 * 4.0) / (sigA + bb);
    let kSun = sigT * (1.0 + muV / muS);
    let kSky = sigT * (1.0 + muV / 0.75);
    return sunIn * (sigS * phase + multiple * sigT / PI) * (1.0 - exp(-kSun * path)) / kSun
        + sky * (sigS * 0.25 + multiple * sigT) * (1.0 - exp(-kSky * path)) / kSky;
}
float source_water_open_shelf(bool open) {
return djk_select(0.0, 1.0, open && jka_boundary.shelf.w > 0.0);
}
// What the flat water's top reflects, traced beforehand (under_mirror.rs): the end of the
// wave's reflected ray is seen in the flat water where its mirror image lies.
float3 source_water_top_mirror(float3 world, float3 up, float3 fallback) {
    let ray = reflect(normalize(world - camera.position), up);
    let here = mul(float4(world, 1.0), camera.view_projection);
    if (here.w <= 1e-3) { return fallback; }
    let screen = here.xy / here.w * float2(0.5, -0.5) + 0.5;
    let flat_distance = under_mirror_distance.SampleLevel(mask_sampler, screen, 0.0).x;
    let end = world + float3(ray.x, max(ray.y, 0.005), ray.z) * flat_distance;
    let image = mul(float4(end.x, -end.y, end.z, 1.0), camera.view_projection);
    var uv = screen;
    if (image.w > 1e-3) { uv = clamp(image.xy / image.w * float2(0.5, -0.5) + 0.5, float2(0.001), float2(0.999)); }
    let seen = under_mirror.SampleLevel(mask_sampler, uv, 0.0);
    // A ray heading down runs into the next wave.
    return lerp(fallback, seen.rgb / max(seen.a, 1e-3), seen.a * smoothstep(-0.06, 0.02, ray.y));
}
float3 source_water_reflection(float3 world, float3 up, float2 offset, float3 fallback) {
    if (lake.tint.w <= 0.0) { return fallback; }
    return lerp(fallback, source_water_scene_reflection(world, up, offset, fallback), lake.tint.w);
}
// The image of the map shader's `tcGen environment` stage, looked up as the stock renderer does
// (bsp_tcgen.slang) but with each wave's own ray. lake.reflection.zw: its tcMod scale.
[[vk::binding(32, 1)]] Texture2D<float4> jka_map_environment : register(t32, space1);
float3 source_water_map_environment(float3 world, float3 up) {
    let ray = reflect(normalize(world - camera.position), up);
    let uv = (0.5 - ray.zy * 0.5) * lake.reflection.zw;
    return jka_map_environment.SampleGrad(jka_lake_repeat, uv, ddx(uv), ddy(uv)).rgb;
}
// The pool's parallax-corrected cubemaps: the wave's ray ends on the box around the nearest probe, seen from that
// probe (Lagarde and Zanuttini 2012). Color * coverage and coverage; 0 where only sky is.
[[vk::binding(33, 1)]] TextureCubeArray<float4> jka_pool_cubemap : register(t33, space1);
float4 source_pool_cubemap(float3 pos, float3 R) {
    // A wave's ray heading down sees the horizon: the sky there would show as white streaks indoors.
    let ray = float3(R.x, max(R.y, 0.005), R.z);
    let inverse_ray = 1.0 / float3(abs(ray.x) < 1e-5 ? 1e-5 : ray.x, ray.y, abs(ray.z) < 1e-5 ? 1e-5 : ray.z);
    let pos_dx = ddx(pos); let pos_dy = ddy(pos); let ray_dx = ddx(ray); let ray_dy = ddy(ray);
    // The two nearest probes.
    int2 index = int2(0, 0);
    float2 away = float2(1e9, 1e9);
    let count = int(lake.cube_boxes[0].w);
    for (int i = 0; i < count; i++) {
        let d = distance(lake.cube_boxes[i * 3].xz, pos.xz);
        if (d < away.x) { away = float2(d, away.x); index = int2(i, index.x); }
        else if (d < away.y) { away.y = d; index.y = i; }
    }
    // Half and half on the border between them.
    let near = count < 2 ? 1.0 : 0.5 + 0.5 * smoothstep(0.0, 0.2, (away.y - away.x) / max(away.x + away.y, 1e-3));
    float4 seen = float4(0.0, 0.0, 0.0, 0.0);
    for (int k = 0; k < 2; k++) {
        let share = k == 0 ? near : 1.0 - near;
        if (share <= 0.0) { break; }
        let at = index[k] * 3;
        let low = lake.cube_boxes[at + 1].xyz; let high = lake.cube_boxes[at + 2].xyz;
        let origin = clamp(pos, low, high);
        let ends = max((low - origin) * inverse_ray, (high - origin) * inverse_ray);
        let far = min(ends.x, min(ends.y, ends.z));
        let hit = origin + ray * far - lake.cube_boxes[at].xyz;
        // (derivatives of the ray's end, without the jumps between probes and between the box's sides)
        let hit_dx = pos_dx + ray_dx * far; let hit_dy = pos_dy + ray_dy * far;
        // The cubes are in the map's axes.
        seen += share * jka_pool_cubemap.SampleGrad(jka_lake_repeat, float4(hit.x, -hit.z, hit.y, float(index[k])),
            float3(hit_dx.x, -hit_dx.z, hit_dx.y), float3(hit_dy.x, -hit_dy.z, hit_dy.y));
    }
    return seen;
}
float3 source_water_cubemap(float3 world, float3 up, float3 fallback) {
    let seen = source_pool_cubemap(world, reflect(normalize(world - camera.position), up));
    return fallback * (1.0 - seen.a) + seen.rgb;
}
// lake.reflection.y: 0 sky, 1 SSR, 2 planar, 3 SSR traced beforehand, 4 the map's environment image, 5 the pool's cubemap.
float3 source_water_scene_reflection(float3 world, float3 up, float2 offset, float3 fallback) {
if (lake.reflection.y > 4.5) { return source_water_cubemap(world, up, fallback); }
    if (lake.reflection.y > 3.5) { return source_water_map_environment(world, up); }
    if (lake.reflection.y > 2.5) { return source_water_top_mirror(world, up, fallback); }
    if (lake.reflection.y > 1.5 && lake.reflection.x >= 0.0) {
        let projected = mul(float4(world.x, 0.0, world.z, 1.0), camera.view_projection);
        if (projected.w <= 0.0) { return fallback; }
        let uv = clamp(projected.xy / projected.w * float2(0.5, -0.5) + float2(0.5) + offset,
            float2(0.001), float2(0.999));
        let reflected = textureSampleLevel(jka_lake_planar, jka_lake_planar_sampler, uv,
            int(lake.reflection.x), 0.0);
        return reflected.rgb + fallback * (1.0 - clamp(reflected.a + 1.0, 0.0, 1.0));
    }
    return jka_lake_reflection(world, up, fallback);
}
// r_underwaterReflections (lake.underwater.y). HL2's $bottommaterial only refracts; still water seen
// from below also mirrors what is under it, fully past Snell's window (48.6 degrees). Traced off the flat
// plane or captured beforehand (under_mirror.rs).
[[vk::binding(29, 1)]] Texture2D<float4> under_mirror : register(t29, space1);          // color * weight, weight
[[vk::binding(30, 1)]] Texture2D<float4> under_mirror_distance : register(t30, space1); // metres
// `ray`: the wave's reflected ray. It ends as far off as the flat water's does, and what is seen there is what
// the flat water shows where that point's mirror image lies.
float3 source_water_mirror(float3 world, float3 ray, float2 screen) {
    float3 sun;
    float3 sky;
    jka_lake_light(world.xz, sun, sky);
    let water = jka_lake_scatter(ray, 1e4, sun, sky);
    let extinction = lake.fresh_absorption.rgb + lake.fresh_backscatter.rgb;
    // Where nothing submerged is seen, a dim bed at the pool's own depth: endless water would glow brighter
    // than anything in it.
    let bed_distance = lake.underwater.z / max(-ray.y, 1e-3);
    let unseen = djk_select(water, lerp(water * 0.25, water,
        float3(1.0) - exp(-extinction * bed_distance)), lake.underwater.z > 0.0);
    let flat_distance = under_mirror_distance.SampleLevel(mask_sampler, screen, 0.0).x;
    let image = mul(float4(world + float3(ray.x, -ray.y, ray.z) * flat_distance, 1.0), camera.view_projection);
    var uv = screen;
    if (image.w > 1e-3) { uv = clamp(image.xy / image.w * float2(0.5, -0.5) + 0.5, float2(0.001), float2(0.999)); }
    let seen = under_mirror.SampleLevel(mask_sampler, uv, 0.0);
    let away = under_mirror_distance.SampleLevel(mask_sampler, uv, 0.0).x;
    let color = lerp(seen.rgb / max(seen.a, 1e-3), water, float3(1.0) - exp(-extinction * away));
    return lerp(unseen, color, seen.a * lake.tint.w);
}
// Unpolarized Fresnel from water into air; 1 past the critical angle.
float source_water_beneath_fresnel(float cosine) {
    let c = saturate(cosine);
    let s2 = 1.333 * 1.333 * (1.0 - c * c);
    if (s2 >= 1.0) { return 1.0; }
    let t = sqrt(1.0 - s2);
    let s = (1.333 * c - t) / (1.333 * c + t);
    let p = (c - 1.333 * t) / (c + 1.333 * t);
    return 0.5 * (s * s + p * p);
}
float4 source_water_beneath(VertexOut input, float3 n) {
let size = int2(textureDimensions(scene_depth));
    let pixel = clamp(int2(input.clip.xy), int2(0), size - 1);
    
    let amount = lake.transmission.y / 0.026;
    let uv = input.clip.xy / float2(size);
    let shifted = clamp(int2(clamp(uv + n.xy * amount, float2(0.0), float2(1.0))
        * float2(size)), int2(0), size - 1);
    
    
    
    
    var refract_pixel = pixel;
    let depth = textureLoad(scene_depth, shifted, 0);
    if (depth <= 0.0) {
        refract_pixel = shifted;
    } else {
        let ndc = (float2(shifted) + 0.5) / float2(size)
            * float2(2.0, -2.0) + float2(-1.0, 1.0);
        let hit_h = mul(float4(ndc, depth, 1.0), camera.inverse_view_projection);
        if (hit_h.y / hit_h.w > input.world.y) { refract_pixel = shifted; }
    }
    
    
    
    var color = textureLoad(scene_color, refract_pixel, 0).rgb;
    if (lake.underwater.y > 0.5) {
        let up = normalize(float3(n.x, n.z, n.y));
        let ray = normalize(input.world - camera.position);
        let fresnel = source_water_beneath_fresnel(dot(ray, up));
        if (lake.reflection.y > 3.5 && lake.reflection.y < 4.5) {
            float3 sun;
            float3 sky;
            jka_lake_light(input.world.xz, sun, sky);
            let far = jka_lake_scatter(float3(ray.x, -abs(ray.y), ray.z), 1e4, sun, sky);
            color = lerp(color, lerp(far, source_water_map_environment(input.world, up), lake.tint.w), fresnel);
        } else if (fresnel > 0.02) {
            var mirrored = reflect(ray, up);
            mirrored.y = min(mirrored.y, -0.005);
            color = lerp(color, source_water_mirror(input.world, normalize(mirrored), uv), fresnel);
        }
    }
    return float4(color, 1.0);
}
[shader("fragment")]
float4 jka_source_water_fragment(VertexOut input) : SV_Target0 {
if (!jka_water_contains(input.world.xz)) { discard; }
#if LAKE_RIVER
    // The sheet may run downhill: under it, not just lower than this part of it.
    let below = dot(camera.position - input.world, float3(input.bank.z, 1.0, input.bank.w)) < 0.0;
#else
    let below = camera.position.y < input.world.y;
#endif
    let source_beneath = lake.underwater.x > 0.5 && below;
    
    var ninja = jka_lake_ninja_wake(input.world.xz);
    ninja.z = max(ninja.z, jka_lake_host_foam(input.world.xz));
    // RG holds actor wakes. BA holds rain, including when actor wakes are off.
    let wake = lake_wake(input.world.xz);
#if LAKE_RIVER
    let n = river_normal(input, river_relief(input));
    // Lets the ripples catch sky and sun as rain's do, or flow would hardly show from straight above.
    let rain_slope = 0.6 * n.xy;
#else
    let rain_slope = wake.ba;
    let n = source_water_normal(input.world.xz, source_beneath, ninja.xy + wake.rg + rain_slope);
#endif
#if LAKE_FROZEN
    if (lake.ice.x > 0.0) { return jka_lake_frozen(input, n, below); }
#endif
    if (source_beneath) {
        return source_water_beneath(input, n);
    }
#if LAKE_RIVER
    let up = normalize(float3(n.x + input.bank.z, n.z, n.y + input.bank.w));
#else
    let up = normalize(float3(n.x, n.z, n.y));
#endif
    let view = normalize(camera.position - input.world);
    let size = int2(textureDimensions(scene_depth));
    let pixel = clamp(int2(input.clip.xy), int2(0), size - 1);
    let behind = behind_at(pixel, input.world, input.depth.x);
    
    
    let shelf = source_water_open_shelf(behind.open);
    let shelf_path = jka_boundary.shelf.w / max(abs(normalize(input.world - camera.position).y), 1e-3)
        / JKA_LAKE_SHORE_FADE_M;
    let fog_unwarped = lerp(djk_select(
        saturate(max(behind.in_front, 0.0) / JKA_LAKE_SHORE_FADE_M), 1.0, behind.open),
        saturate(shelf_path), shelf);
    
    let amounts = source_water_amounts() * fog_unwarped;
    let scale = amounts.x;
    let uv = input.clip.xy / float2(size);
    
    let refract_uv = clamp(uv + n.xy * scale, float2(0.0), float2(1.0));
    let shifted = clamp(int2(refract_uv * float2(size)), int2(0), size - 1);
    var refract_pixel = pixel;
    var fog = fog_unwarped;
    // Tidewater: the bed is seen along the refracted ray.
    let bent = refract(-view, up, 1.0 / 1.333);
    let down = normalize(float3(bent.x, min(bent.y, -0.08), bent.z));
    var path = djk_select(max(behind.in_front, 0.0), 400.0, behind.open);
    let depth = textureLoad(scene_depth, shifted, 0);
    if (depth <= 0.0) {
        refract_pixel = shifted;
        fog = 1.0;
        path = 400.0;
    } else {
        let ndc = (float2(shifted) + 0.5) / float2(size)
            * float2(2.0, -2.0) + float2(-1.0, 1.0);
        let hit_h = mul(float4(ndc, depth, 1.0), camera.inverse_view_projection);
        let hit = hit_h.xyz / hit_h.w;
        let across = hit.xz - camera.position.xz;
        let below = input.world.y - (hit.y + camera.curvature * dot(across, across));
        if (below > 0.0) {
            refract_pixel = shifted;
            fog = source_water_fog(below, hit - camera.position);
            path = min(below / -down.y, length(hit - input.world));
        }
    }
    if (shelf > 0.0) {
        fog = saturate(shelf_path);
        path = jka_boundary.shelf.w / -down.y;
    }
    
    
    let in_room = lake.room.z > 0.0;
    let admission = jka_water_sky_admission(input.world.xz);
    var room_light = float4(0.0);
    if (in_room) { room_light = jka_room_light.SampleLevel(mask_sampler, (input.world.xz - lake.room.xy) * lake.room.zw, 0.0); }
    var water_body_light = float3(1.0);
    if (in_room) {
        water_body_light = room_light.rgb;
    } else if (lake.underwater.w > 0.5) {
        let sky_diffuse = env_irradiance(sky_atlas, sky_sampler, sky_env, float3(0.0, 1.0, 0.0));
        let incident = sky_diffuse + jka_lake_sun() * jka_water_sun_admission(input.world.xz, admission) * max(lake.light_direction_intensity.y, 0.0);
        water_body_light = lerp(float3(1.0), min(incident / PI, float3(1.0)), admission);
    }
    var refraction = lerp(textureLoad(scene_color, refract_pixel, 0).rgb, jka_boundary.shelf.rgb * water_body_light, shelf);
    let through = exp(-(lake.fresh_absorption.rgb + lake.fresh_backscatter.rgb) * path);
    float3 sun_light;
    float3 sky_light;
    jka_lake_light(input.world.xz, sun_light, sky_light);
    refraction = refraction * through + jka_lake_scatter(down, path, sun_light, sky_light);

    let sky_dir = reflect(-view, up);
    var sky = env_radiance(sky_atlas, sky_sampler, sky_env,
        normalize(float3(sky_dir.x, max(sky_dir.y, 0.0), sky_dir.z)),
        clamp(lake.appearance.x, 0.08, 1.0)) * admission;
    if (room_light.a > 0.5) { sky = room_light.rgb; }
    let reflection = source_water_reflection(input.world, up,
        float2(n.x, -n.y) * amounts.y, sky);

    
    
#if LAKE_RIVER
    let n_dot_v = saturate(dot(view, up));
#else
    let n_dot_v = saturate(dot(view, float3(n.x, n.z, n.y)));
#endif
    let grazing = pow(1.0 - n_dot_v, 5.0);
    // A deep pool seen from above has nearly constant transmission and almost
    // zero grazing reflection. Let the ripple crests catch a little sky there.
    let crest = smoothstep(0.012, 0.28, length(rain_slope));
    // reflection.y -1: r_waterReflections off, the sky included.
    let fresnel = lerp(grazing * saturate((fog - 0.05) * 20.0), 1.0, 0.14 * crest)
        * step(-0.5, lake.reflection.y);
    var water = lerp(refraction, reflection, fresnel);
    let towards_light = lake.light_direction_intensity.xz;
    let relief = dot(rain_slope, towards_light) / max(0.3, length(towards_light));
    water *= 1.0 + clamp(1.4 * relief, -0.32, 0.32);
    
    
    
    
    // r_lakeWindFoam's lines, lit and laid on as the wake's foam.
#if LAKE_RIVER
    let foam = river_foam(input, behind.open ? 100.0 : input.world.y - behind.height);
#else
    let foam = max(saturate(ninja.z), lake.gale_foam.x > 0.0 ? jka_lake_wind_foam(input.world.xz, in_room ? 0.0 : admission) : 0.0);
#endif
    if (foam > 0.0) {
        let sun_direction = lake.light_direction_intensity.xyz;
        let sun_intensity = lake.light_direction_intensity.w;
        let shadow = water_sun_shadow(input.world, min(uint(lake.wind.w), SHADOW_QUALITY))
            * cloud_shadow(cloud_map, cloud_sampler, cloud_params, input.world);
        let lit = lerp(1.0, shadow, clamp(sun_intensity / 2.0, 0.0, 1.0));
        var daylight = env_irradiance(sky_atlas, sky_sampler, sky_env, float3(0.0, 1.0, 0.0)) * admission;
        // The baked light has the sun in it.
        if (in_room) { daylight = room_light.rgb * PI; }
        let foam_light = (daylight + sun_light * max(dot(up, sun_direction), 0.0) * lit) * (1.0 / PI);
        // Wake foam keeps only a quarter of the sun/sky tint (ninja_wake_foam_white in Coast).
        let foam_grey = 0.5 * (dot(foam_light, float3(0.2126, 0.7152, 0.0722))
            + max(foam_light.r, max(foam_light.g, foam_light.b)));
        water = lerp(water, lerp(foam_light, float3(foam_grey), 0.75), foam);
    }
    if (lake.offset.z > 0.5) { water = aerial_apply(water, input.world); }
    if (twPonlaiHazeParams.flags.x > 0.5 && !in_room && !below && admission > 0.0) {
        water = lerp(water, ponlaiSeaHaze(water, -view, length(camera.position - input.world), camera.position.y, 1.0, sky_sampler),
            smoothstep(0.0, 0.2, admission));
    }
    // The ungraded map shows through what the fog, the mirror and the foam leave of the refraction.
    let seen = dot(through, float3(1.0 / 3.0)) * (1.0 - fresnel) * (1.0 - foam) * (1.0 - shelf);
    water = djkWaterGrade(water, float3(0.0), 1.0 - seen, sky_sampler);
#ifdef LAKE_GLOW
    // After the grade, which would take the blue out of it. Only under open sky: night does not reach a room.
    let bed = behind.open ? 100.0 : max(input.world.y - behind.height, 0.0);
    water += waterGlow(input.world.xz, max(length(fwidth(input.world.xz)), 1e-4), bed, foam,
        length(wake.rg) + length(ninja.xy) + 0.5 * length(wake.ba), camera.time)
        * (lake.gale_foam.w * admission * exp(length(camera.position - input.world) * -0.0017));
#endif
    return float4(water, 1.0);
}
bool jka_water_is_admitted_exterior(float2 grid) {
let p = grid * jka_boundary.scale.x;
    let exterior = any(p < jka_boundary.bounds.xy) || any(p > jka_boundary.bounds.zw);
    return exterior && jka_boundary.counts.y > 0u && jka_water_contains(grid);
}
bool jka_water_covered(float2 grid, float height) {
if (jka_boundary.sky_uv.z <= 0.0) { return false; }
    let uv = (grid * jka_boundary.scale.x - jka_boundary.sky_uv.xy) * jka_boundary.sky_uv.zw;
    if (any(uv < float2(0.0)) || any(uv >= float2(1.0))) { return false; }
    let cover = textureLoad(jka_sky_roof, int2(uv * float2(textureDimensions(jka_sky_roof))), 0).xy;
    let above = djk_select(cover.y, cover.x, cover.x > height);
    return above > height && above < height + JKA_WATER_COVER_REACH;
}
// How much of the sky lights the water here: soft under platforms and bridges, 0 in a closed room.
float jka_water_sky_admission(float2 grid) {
if (jka_water_is_admitted_exterior(grid)) { return 1.0; }
    let uv = (grid * jka_boundary.scale.x - jka_boundary.sky_uv.xy) * jka_boundary.sky_uv.zw;
    if (jka_boundary.sky_uv.z > 0.0 && all(uv >= float2(0.0)) && all(uv < float2(1.0))) {
        let share = jka_sky_share.SampleLevel(mask_sampler, uv, 0.0).xy;
        if (share.y > 0.05) { return saturate(share.x / share.y); }
    }
    return djk_select(1.0, 0.0, jka_water_covered(grid, jka_boundary.sky_plane.x + 8.0));
}
// Whether a roof `over` units above the water covers the cell.
float jka_roof_at(int2 cell, float over) {
    let cover = jka_sky_roof.Load(int3(cell, 0)).xy - jka_boundary.sky_plane.x;
    return any(abs(cover - over) < float2(24.0)) ? 1.0 : 0.0;
}
// How much of the sun comes past the roofs, along its own direction, where `sky` of the sky is seen. Only overhangs
// cast here, by the map's weather grid; walls do not.
float jka_water_sun_admission(float2 grid, float sky) {
    if (sky <= 0.0 || sky > 0.998 || jka_boundary.sky_uv.z <= 0.0) { return sky > 0.0 ? 1.0 : 0.0; }
    let towards = lake.light_direction_intensity.xyz;
    let size = float2(textureDimensions(jka_sky_roof));
    let to_cells = jka_boundary.sky_uv.zw * size;
    let from = (grid * jka_boundary.scale.x - jka_boundary.sky_uv.xy) * to_cells;
    let slope = towards.xz / max(towards.y, 0.05) * to_cells;
    var blocked = 0.0;
    var last = -1.0;
    var height = 8.0;
    for (var i = 0; i < 15 && blocked < 1.0; i += 1) {
        let at = from + slope * height;
        height *= 1.48;
        if (any(at < float2(0.0)) || any(at >= size)) { break; }
        let cover = jka_sky_roof.Load(int3(int2(at), 0)).xy - jka_boundary.sky_plane.x;
        let over = cover.x > 8.0 ? cover.x : cover.y;
        if (over <= 8.0 || over >= JKA_WATER_COVER_REACH || abs(over - last) < 1.0) { continue; }
        last = over;
        // Where the sun's ray is at that roof's height: its cells there, smoothed (a quadratic spline over 3x3).
        let hit = from + slope * over;
        let cell = floor(hit);
        let f = hit - cell;
        let w0 = 0.5 * (1.0 - f) * (1.0 - f);
        let w2 = 0.5 * f * f;
        let w1 = 1.0 - w0 - w2;
        let wx = float3(w0.x, w1.x, w2.x);
        let wy = float3(w0.y, w1.y, w2.y);
        var covered = 0.0;
        for (var y = 0; y < 3; y += 1) {
            for (var x = 0; x < 3; x += 1) {
                covered += wx[x] * wy[y] * jka_roof_at(int2(cell) + int2(x - 1, y - 1), over);
            }
        }
        // The march finds a roof from inside its edge only, so the soft edge lies inside too.
        blocked = max(blocked, smoothstep(0.4, 1.0, covered));
    }
    return (1.0 - blocked) * smoothstep(0.0, 0.2, sky);
}
bool jka_water_contains(float2 grid) {
if (jka_boundary.counts.w == 2u) { return true; }
    let p = grid * jka_boundary.scale.x;
    let bounds = jka_boundary.bounds;
    if (any(p < bounds.xy) || any(p > bounds.zw)) {
        
        var found_x = false;
        var found_z = false;
        let xs = djk_select(djk_select(0u, 2u, p.x > bounds.z), 1u, p.x < bounds.x);
        let zs = djk_select(djk_select(0u, 4u, p.y > bounds.w), 3u, p.y < bounds.y);
        let xc = djk_select(bounds.z, bounds.x, xs == 1u);
        let zc = djk_select(bounds.w, bounds.y, zs == 3u);
        for (var i = 0u; i < jka_boundary.counts.y; i += 1u) {
            let s = jka_boundary.sky[i];
            let side = uint(s.w);
            if (((side == 1u && p.x <= s.x + 2.0 && p.y >= s.y && p.y <= s.z)
                || (side == 2u && p.x >= s.x - 2.0 && p.y >= s.y && p.y <= s.z)
                || (side == 3u && p.y <= s.x + 2.0 && p.x >= s.y && p.x <= s.z)
                || (side == 4u && p.y >= s.x - 2.0 && p.x >= s.y && p.x <= s.z))) {
                return true;
            }
            if (side == xs && zc >= s.y - 2.0 && zc <= s.z + 2.0) { found_x = true; }
            if (side == zs && xc >= s.y - 2.0 && xc <= s.z + 2.0) { found_z = true; }
        }
        return xs != 0u && zs != 0u && found_x && found_z;
    }
    let uv = clamp((p - bounds.xy) / max(bounds.zw - bounds.xy, float2(1e-4)),
        float2(0.0), float2(0.999999));
    if (jka_boundary.counts.z != 0u) {
        let xy = uint2(floor(uv * 32.0));
        let row = jka_boundary.pvs[xy.y >> 2u][xy.y & 3u];
        if ((row & (1u << xy.x)) == 0u) { return false; }
    }
    if (jka_boundary.counts.w == 1u || jka_boundary.counts.x == 0u) { return true; }
    let xy = uint2(floor(uv * 8.0));
    let tile = xy.y * 8u + xy.x;
    let code = (jka_boundary.tiles[tile >> 4u] >> ((tile & 15u) * 2u)) & 3u;
    if (code == 1u) { return false; }
    if (code == 2u) { return true; }
    let tolerance = jka_boundary.scale.y;
    for (var i = 0u; i < jka_boundary.counts.x; i += 1u) {
        if (jka_boundary.counts.w == 3u) {
            let word = tile * 8u + (i >> 5u);
            if ((jka_boundary.candidates[word >> 2u][word & 3u] & (1u << (i & 31u))) == 0u) { continue; }
        }
        let t0 = jka_boundary.triangles[i * 2u];
        let t1 = jka_boundary.triangles[i * 2u + 1u];
        let a = t0.xy;
        let b = t0.zw;
        let c = t1.xy;
        if (any(p < min(a, min(b, c)) - float2(tolerance))
            || any(p > max(a, max(b, c)) + float2(tolerance))) { continue; }
        let ab = b - a;
        let bc = c - b;
        let ca = a - c;
        let e0 = (ab.x * (p.y - a.y) - ab.y * (p.x - a.x)) / max(length(ab), 1e-4);
        let e1 = (bc.x * (p.y - b.y) - bc.y * (p.x - b.x)) / max(length(bc), 1e-4);
        let e2 = (ca.x * (p.y - c.y) - ca.y * (p.x - c.x)) / max(length(ca), 1e-4);
        if (all(float3(e0, e1, e2) >= float3(-tolerance))
            || all(float3(e0, e1, e2) <= float3(tolerance))) { return true; }
    }
    return false;
}
