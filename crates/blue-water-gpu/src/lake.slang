// Lakes and ponds: the Blue Water lake vertex stage with the Source water material (Water_DX90 port).
// Drawn by blue-water-gpu/src/lakes.rs, which appends the Fluid Ninja wake (`ninja_lake_wake`) or its inert stand-in.
// DJK_ROW_MAJOR
#include "full_compat.slang"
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
struct Lake {
    float4 offset;
    float4 wind;
    float4 mask;
    float4 land;
    float4 sea;
    float4 fresh_absorption;
    float4 fresh_backscatter;
    float4 salt_absorption;
    float4 salt_backscatter;
    float4 photo;
    float4 photo_haze;
    float4 frames[10];
    float4 clipmap;
    float4 deformation;
    float4 tint;
    float4 reflection;
    float4 base_color;
    float4 appearance;
    float4 transmission;
    float4 shallow_color;
    float4 deep_color;
    float4 ripples;
    float4 underwater;
};
struct VertexIn {
    [[vk::location(0)]] float3 position : TEXCOORD0;
    [[vk::location(1)]] float4 lake : TEXCOORD1;
};
struct VertexOut {
    float4 clip : SV_Position;
    [[vk::location(0)]] float3 world : TEXCOORD0;
    [[vk::location(1)]] float2 depth : TEXCOORD1;
    [[vk::location(2)]] float4 lake : TEXCOORD2;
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
static const float PI = 3.141592653589793;
static const float COARSE_RISE = 10.0;
static const float COARSE_SHARE = 0.03;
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
static const float JKA_WATER_COVER_REACH = 2048.0;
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
float mask_led(float distance);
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
float2 lake_wake(float2 world);
float2 source_water_amounts();
float3 source_water_coast_sample(float2 uv, float2 gx, float2 gy, bool loaded);
float3 source_water_normal(float2 world, bool beneath, float2 ninja);
float source_water_fog(float below, float3 ray);
float3 source_water_fog_mix(float t);
float source_water_open_shelf(bool open);
float3 source_water_reflection(float3 world, float3 up, float2 offset, float3 fallback);
float4 source_water_beneath(VertexOut input, float3 n);
bool jka_water_is_admitted_exterior(float2 grid);
bool jka_water_covered(float2 grid, float height);
float jka_water_sky_admission(float2 grid);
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
float mask_led(float distance) {
return 0.0;
}
[shader("vertex")]
VertexOut vertex(VertexIn input) {
let world = jka_lake_world(input);
    let drawn = curved(world);
    let to = drawn - camera.position;
    let distance = max(length(to), 1e-3);
    let share = mask_led(distance);
    
    
    
    let rise = max(abs(to.y) / distance, 0.02);
    let over = max(share * COARSE_RISE, lake.sea.x - input.position.y);
    let pull = min(over / rise, djk_select(0.5, COARSE_SHARE, lake.sea.x <= input.position.y) * distance);
    let pulled = camera.position + to * (1.0 - pull / distance);
    VertexOut output = (VertexOut)0;
    output.clip = jka_lake_project(drawn);
    output.world = world;
    output.depth = float2(-(mul(float4(drawn, 1.0), camera.view)).z, share);
    output.lake = input.lake;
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
    
    
    let time = camera.time * lake.deformation.w;
    let first = textureSampleLevel(jka_lake_noise, jka_lake_repeat,
        xz / 32.0 + time * lake.wind.xy * 0.025, 0.0).rgb;
    let second = textureSampleLevel(jka_lake_noise, jka_lake_repeat,
        float2(xz.y, -xz.x) / 40.0 + time * float2(-0.019, 0.031), 0.0).rgb;
    let field = first * 0.6 + float3(second.x, -second.z * 0.8, second.y * 0.8) * 0.4;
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
if (lake.deformation.y < 0.5) { return input.position; }
    let level = uint(input.lake.z);
    let frame = lake.frames[level];
    
    if (input.lake.w > 0.5) {
        return float3(frame.x + input.position.x, 0.0, frame.y + input.position.z);
    }
    let finer = lake.frames[max(level, 1u) - 1u];
    let lattice = input.position.xz * frame.w;
    let inner = max(abs(lattice.x), abs(lattice.y)) <= lake.clipmap.x * 0.25 && level > 0u;
    let index = lattice + djk_select(float2(0.0), (finer.xy - frame.xy) * frame.w, inner);
    let snapped = frame.xy + index * frame.z;
    let reach = max(abs(snapped.x - lake.clipmap.y), abs(snapped.y - lake.clipmap.z))
        / (frame.z * lake.clipmap.x * 0.5);
    let receding = djk_select(0.0, lake.clipmap.w, level == uint(lake.deformation.z));
    let morph = max(smoothstep(0.6, 0.85, reach), receding);
    let odd = index - floor(index * 0.5) * 2.0;
    let grid = snapped - odd * morph * frame.z;
    return float3(grid.x, jka_lake_surface(grid).x, grid.y);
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
float2 lake_wake(float2 world) {
if (lake.ripples.w < 0.0) { return float2(0.0); }
    let ripple_uv = (world-lake.ripples.xy)*lake.ripples.z;
    if (any(ripple_uv <= float2(0.0)) || any(ripple_uv >= float2(1.0))) { return float2(0.0); }
    let edge = min(min(ripple_uv.x,1.0-ripple_uv.x),min(ripple_uv.y,1.0-ripple_uv.y));
    return textureSampleLevel(lake_wake_atlas,mask_sampler,ripple_uv,int(lake.ripples.w),0.0).rg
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
float3 source_water_normal(float2 world, bool beneath, float2 ninja) {
let oriented = lake.wind.w > 0.5;
    let dir = lake.wind.xy;
    let local = djk_select(world,
        float2(dot(world, dir), dot(world, float2(-dir.y, dir.x))), oriented);
    let lx = ddx(local);
    let ly = ddy(local);
    let t = camera.time * lake.deformation.w;
    float3 n = (float3)0;
    let loaded = textureDimensions(source_water_frames).x > 1u;
    
    let tc = local / SOURCE_WATER_COAST_TILE_M;
    let gx = lx / SOURCE_WATER_COAST_TILE_M;
    let gy = ly / SOURCE_WATER_COAST_TILE_M;
    let f45 = float2(tc.x + tc.y, tc.y - tc.x);
    let scroll = djk_select(float2(0.90630779, 0.42261826) * 0.02,
        float2(0.70710678, 0.70710678) * 0.05, beneath);
    let n0 = source_water_coast_sample(tc + scroll * t, gx, gy, loaded);
    let n1 = source_water_coast_sample(f45 * 0.1 + float2(0.01, 0.01) * t,
        float2(gx.x + gx.y, gx.y - gx.x) * 0.1, float2(gy.x + gy.y, gy.y - gy.x) * 0.1, loaded);
    let n2 = source_water_coast_sample(float2(tc.y, tc.x) * 0.45 + float2(-0.025, 0.025) * t,
        gx.yx * 0.45, gy.yx * 0.45, loaded);
    n = 0.33 * (n0 + n1 + n2) * 2.0 - 1.0;
    if (oriented) {
        n = float3(dir.x * n.x - dir.y * n.y, dir.y * n.x + dir.x * n.y, n.z);
    }
    
    let relief = jka_lake_surface(world).yz;
    let wake = lake_wake(world) + ninja;
    return float3(n.xy - relief + wake, n.z);
}
float source_water_fog(float below, float3 ray) {
let path = below * length(ray) / max(abs(ray.y), 1e-3);
    return saturate(path / max(lake.transmission.w, 0.001));
}
float3 source_water_fog_mix(float t) {
let c = lake.deep_color.rgb;
    let peak = max(max(c.r, c.g), max(c.b, 1e-4));
    let rate = float3(1.0) + 4.0 * (float3(1.0) - saturate(c / peak));
    return float3(1.0) - exp2(-4.321928 * max(t, 0.0) * rate);
}
float source_water_open_shelf(bool open) {
return djk_select(0.0, 1.0, open && jka_boundary.shelf.w > 0.0);
}
float3 source_water_reflection(float3 world, float3 up, float2 offset, float3 fallback) {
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
// from below also mirrors what is under it, fully past Snell's window (48.6 degrees). The marched
// ray heads down through the opaque depth copy; what it misses is the water's own color.
static const float SOURCE_MIRROR_RANGE = 60.0;
float2 source_mirror_uv(float3 p, out float ray_depth) {
    let clip = mul(float4(p, 1.0), camera.view_projection);
    ray_depth = -(mul(float4(p, 1.0), camera.view)).z;
    return clip.xy / max(clip.w, 1e-4) * float2(0.5, -0.5) + float2(0.5);
}
float source_mirror_depth(float2 uv) {
    let pixel = clamp(int2(uv * camera.viewport.xy), int2(0), int2(camera.viewport.xy) - 1);
    let depth = textureLoad(scene_depth, pixel, 0);
    return djk_select(1e9, view_depth(depth), depth > 0.0);
}
// What a ray that leaves the screen meets: unseen, so the average of the submerged scene around the
// edge it left by, through that much water. Where nothing submerged is seen there, a dim bed at the
// pool's own depth: endless water would glow brighter than anything in it.
float3 source_mirror_offscreen(float3 world, float3 ray, float2 uv) {
    let water = lake.deep_color.rgb;
    let bed_distance = lake.underwater.z / max(-ray.y, 1e-3);
    let unseen = djk_select(water, lerp(water * 0.25, water,
        source_water_fog_mix(bed_distance / max(lake.transmission.w, 0.001))), lake.underwater.z > 0.0);
    let center = clamp(uv, float2(0.07), float2(0.93));
    var sum = float3(0.0);
    for (var i = 0; i < 9; i += 1) {
        let at = center + float2(float(i % 3) - 1.0, float(i / 3) - 1.0) * float2(0.05);
        let pixel = clamp(int2(at * camera.viewport.xy), int2(0), int2(camera.viewport.xy) - 1);
        let depth = textureLoad(scene_depth, pixel, 0);
        var color = unseen;
        if (depth > 0.0) {
            let seen_h = mul(float4(at * float2(2.0, -2.0) + float2(-1.0, 1.0), depth, 1.0), camera.inverse_view_projection);
            let seen = seen_h.xyz / seen_h.w;
            if (seen.y < world.y) {
                let fog = source_water_fog_mix(length(seen - world) / max(lake.transmission.w, 0.001));
                color = lerp(textureLoad(scene_color, pixel, 0).rgb, water, fog);
            }
        }
        sum += color;
    }
    return sum / 9.0;
}
// `ripple`: HL2's screen shift, so the mirror wobbles as the rest of its surface does.
float3 source_water_mirror(float3 world, float3 ray, float2 screen, float2 ripple) {
    let toward = (mul(float4(ray, 0.0), camera.view)).z;
    var a = 0.0;
    var b = 0.0;
    var hit = false;
    var z = 0.0;
    var uv = screen;
    for (var i = 1; i <= 20; i += 1) {
        a = b;
        let f = float(i) / 20.0;
        b = f * f * SOURCE_MIRROR_RANGE;
        let next = source_mirror_uv(world + ray * b, z);
        if (z < 0.05) { break; }
        uv = next;
        if (any(uv < float2(0.0)) || any(uv > float2(1.0))) { break; }
        let behind = z - source_mirror_depth(uv);
        // Behind what is visible there, but not far behind it (the ray passes behind a player).
        // Rays back toward the camera could only meet the unseen backs of things.
        if (toward < 0.5 && behind > 0.0 && behind < max((b - a) * 1.3, 0.3)) { hit = true; break; }
    }
    var weight = 0.0;
    var color = float3(0.0);
    if (hit) {
        for (var k = 0; k < 5; k += 1) {
            let m = (a + b) * 0.5;
            let at = source_mirror_uv(world + ray * m, z);
            if (z > source_mirror_depth(at)) { b = m; } else { a = m; }
        }
        uv = source_mirror_uv(world + ray * b, z);
        let gap = abs(z - source_mirror_depth(uv));
        let edge = min(min(uv.x, 1.0 - uv.x), min(uv.y, 1.0 - uv.y));
        weight = (1.0 - smoothstep(max(b * 0.02, 0.15), max(b * 0.04, 0.3), gap))
            * smoothstep(0.0, 0.12, edge) * (1.0 - smoothstep(0.1, 0.5, toward));
        let size = int2(camera.viewport.xy);
        var pixel = clamp(int2(uv * camera.viewport.xy), int2(0), size - 1);
        let shifted_uv = clamp(uv + ripple, float2(0.0), float2(1.0));
        let shifted = clamp(int2(shifted_uv * camera.viewport.xy), int2(0), size - 1);
        let depth = textureLoad(scene_depth, shifted, 0);
        if (depth > 0.0) {
            let seen_h = mul(float4(shifted_uv * float2(2.0, -2.0) + float2(-1.0, 1.0), depth, 1.0), camera.inverse_view_projection);
            if (seen_h.y / seen_h.w < world.y) { pixel = shifted; }
        }
        color = lerp(textureLoad(scene_color, pixel, 0).rgb, lake.deep_color.rgb,
            source_water_fog_mix(b / max(lake.transmission.w, 0.001)));
        if (weight > 0.99) { return color; }
    }
    return lerp(source_mirror_offscreen(world, ray, uv), color, weight);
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
        if (fresnel > 0.02) {
            var mirrored = reflect(ray, up);
            mirrored.y = min(mirrored.y, -0.005);
            color = lerp(color, source_water_mirror(input.world, normalize(mirrored), uv, n.xy * amount * 0.5), fresnel);
        }
    }
    return float4(color, 1.0);
}
[shader("fragment")]
float4 jka_source_water_fragment(VertexOut input) : SV_Target0 {
if (!jka_water_contains(input.world.xz)) { discard; }
    let below = camera.position.y < input.world.y;
    let source_beneath = lake.underwater.x > 0.5 && below;
    
    var ninja = jka_lake_ninja_wake(input.world.xz);
    ninja.z = max(ninja.z, jka_lake_host_foam(input.world.xz));
    let n = source_water_normal(input.world.xz, source_beneath, ninja.xy);
    if (source_beneath) {
        return source_water_beneath(input, n);
    }
    let up = normalize(float3(n.x, n.z, n.y));
    let view = normalize(camera.position - input.world);
    let size = int2(textureDimensions(scene_depth));
    let pixel = clamp(int2(input.clip.xy), int2(0), size - 1);
    let behind = behind_at(pixel, input.world, input.depth.x);
    
    
    let shelf = source_water_open_shelf(behind.open);
    let shelf_path = jka_boundary.shelf.w / max(abs(normalize(input.world - camera.position).y), 1e-3)
        / max(lake.transmission.w, 0.001);
    let fog_unwarped = lerp(djk_select(
        saturate(max(behind.in_front, 0.0) / max(lake.transmission.w, 0.001)), 1.0, behind.open),
        saturate(shelf_path), shelf);
    
    let amounts = source_water_amounts() * fog_unwarped;
    let scale = amounts.x;
    let uv = input.clip.xy / float2(size);
    
    let refract_uv = clamp(uv + n.xy * scale, float2(0.0), float2(1.0));
    let shifted = clamp(int2(refract_uv * float2(size)), int2(0), size - 1);
    var refract_pixel = pixel;
    var fog = fog_unwarped;
    var fog_color_mix = djk_select(
        source_water_fog_mix(max(behind.in_front, 0.0) / max(lake.transmission.w, 0.001)),
        float3(1.0), behind.open);
    let depth = textureLoad(scene_depth, shifted, 0);
    if (depth <= 0.0) {
        refract_pixel = shifted;
        fog = 1.0;
        fog_color_mix = float3(1.0);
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
            fog_color_mix = source_water_fog_mix(
                below * length(hit - camera.position) / max(abs(hit.y - camera.position.y), 1e-3)
                    / max(lake.transmission.w, 0.001));
        }
    }
    if (shelf > 0.0) {
        fog = saturate(shelf_path);
        fog_color_mix = source_water_fog_mix(shelf_path);
    }
    
    
    var water_body_light = float3(1.0);
    if (lake.underwater.w > 0.5) {
        let sky_diffuse = env_irradiance(sky_atlas, sky_sampler, sky_env, float3(0.0, 1.0, 0.0));
        let incident = sky_diffuse + sky_env.light_color * sky_env.light_intensity * max(sky_env.light_direction.y, 0.0);
        water_body_light = lerp(float3(1.0), min(incident / PI, float3(1.0)), jka_water_sky_admission(input.world.xz));
    }
    var refraction = lerp(textureLoad(scene_color, refract_pixel, 0).rgb, jka_boundary.shelf.rgb * water_body_light, shelf);
    refraction = lerp(refraction, lake.deep_color.rgb * water_body_light, fog_color_mix);

    let sky_dir = reflect(-view, up);
    let sky = env_radiance(sky_atlas, sky_sampler, sky_env,
        normalize(float3(sky_dir.x, max(sky_dir.y, 0.0), sky_dir.z)),
        clamp(lake.appearance.x, 0.08, 1.0)) * jka_water_sky_admission(input.world.xz);
    let reflection = source_water_reflection(input.world, up,
        float2(n.x, -n.y) * amounts.y, sky);

    
    
    let n_dot_v = saturate(dot(view, float3(n.x, n.z, n.y)));
    let grazing = pow(1.0 - n_dot_v, 5.0);
    let fresnel = grazing * saturate((fog - 0.05) * 20.0);
    var water = lerp(refraction, reflection, fresnel);
    
    
    
    
    if (ninja.z > 0.0) {
        let sun_direction = sky_env.light_direction;
        let sun_intensity = sky_env.light_intensity;
        let sun_radiance = sky_env.light_color * sun_intensity;
        let shadow = water_sun_shadow(input.world, min(uint(lake.wind.w), SHADOW_QUALITY))
            * cloud_shadow(cloud_map, cloud_sampler, cloud_params, input.world);
        let lit = lerp(1.0, shadow, clamp(sun_intensity / 2.0, 0.0, 1.0));
        let admission = jka_water_sky_admission(input.world.xz);
        let daylight = env_irradiance(sky_atlas, sky_sampler, sky_env, float3(0.0, 1.0, 0.0)) * admission;
        let foam_light = (daylight + sun_radiance * max(dot(up, sun_direction), 0.0) * lit) * (1.0 / PI);
        water = lerp(water, foam_light, saturate(ninja.z));
    }
    if (lake.offset.z > 0.5) { water = aerial_apply(water, input.world); }
    // The ungraded map shows through what the fog, the mirror and the foam leave of the refraction.
    let seen = (1.0 - dot(fog_color_mix, float3(1.0 / 3.0))) * (1.0 - fresnel) * (1.0 - saturate(ninja.z)) * (1.0 - shelf);
    return float4(djkWaterGrade(water, float3(0.0), 1.0 - seen, sky_sampler), 1.0);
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
float jka_water_sky_admission(float2 grid) {
if (jka_water_is_admitted_exterior(grid)) { return 1.0; }
    return djk_select(1.0, 0.0, jka_water_covered(grid, jka_boundary.sky_plane.x + 8.0));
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
