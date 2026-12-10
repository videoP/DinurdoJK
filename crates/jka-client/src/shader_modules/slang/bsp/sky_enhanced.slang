// WP01 full source candidate; sky_enhanced.wgsl
// WGSL column vectors represented as Slang rows. Compile with -matrix-layout-row-major.
// Only requested BSP entry points emitted; shared helpers retain original code.
#include "full_compat.slang"

struct Camera {
    float4x4 view_proj;
    float4 camera_pos_time;
    float4 clip_plane;
    uint4 render_flags;
    float4 camera_forward;
    float4x4 unjittered_view_proj;
    float4x4 previous_unjittered_view_proj;
    float4 jump_shade;
    float4 foliage_wind;
};

struct Material {
    uint4 header;
    float4 vector_s;
    float4 vector_t;
    float4 mods[8];
    float4 color;
    float4 params;
    float4 pbr_params0;
    float4 pbr_params1;
    float4 reflection_probe;
    float4 planar_plane;
    float4 wave_rgb;
    float4 wave_alpha;
    uint4 wave_funcs;
    float4 ocean_color;
    float4 ocean_material;
    float4 ocean_waves;
    float4 ocean_blend_color;
    float4 deform_move_vector;
    float4 deform_move_wave;
};

struct PointLight {
    float4 position_radius;
    float4 color_intensity;
    float4 emitter;
    float4 shape;
    float4 shadow;
};

struct LightingSettings {
    uint4 values;
    uint4 local_shadows;
    uint4 feature_flags;
    float4 map_ambient;
    float4 map_minlight;
    float4 baked_sun_direction_strength;
    float4 baked_sun_radiance;
    float4x4 original_sun_shadow_view_proj;
    float4 original_sun_shadow_params;
    float4 baked_indirect_adjust;
    float4 baked_indirect_curve;
    uint4 baked_sun_debug_mode;
    float4 runtime_sun_direction;
    float4 runtime_sun_radiance;
};

struct StaticLightGridSettings {
    float4 origin_enabled;
    float4 inv_size;
    float4 bounds;
};

struct VoxelProbeGiSettings {
    float4 origin_enabled;
    float4 inv_cell;
    float4 bounds_strength;
};

struct OceanRenderSettings {
    float4 map_scales[3];
    float4 water_color;
    float4 foam_color;
    float4 ocean_info;
    float4 surface;
    float4 clipmap;
    float4 sun_direction_intensity;
    float4 sun_color;
    float4 sky_ambient;
    float4 spray_info;
    float4 spray_bounds[8];
    float4 spray_planes[8];
    float4 swell;
    float4 swell_motion;
    float4 wind_motion;
    float4 authored_bounds;
    float4 authored_plane;
    float4 mask_ranges[8];
    float4 mask_bounds[8];
    uint4 mask_tiles[8];
    float4 mask_triangles[512];
    float4 sky_segments[16];
    float4 appearance_a;
    float4 appearance_b;
    float4 appearance_c;
    float4 hybrid_eye;
    float4 native_frames[10];
    float4 native_clipmap;
    float4 native_detail;
    uint4 mask_fine_tiles[128];
};

struct OceanInteractionDomain {
    float4 region;
    float4 bounds;
    float4 controls;
    float4 identity;
};

struct OceanInteractionDomains {
    OceanInteractionDomain domains[4];
};

struct CoastalParams {
    float4 grid;
    uint4 control;
    float4 limits;
};

struct CoastalPresentation {
    float4 previous;
    float4 current;
    float4 slopes;
    float4 accounting;
};

struct CoastalSample {
    float4 field;
    float2 slope;
};

struct VertexIn {
    [[vk::location(0)]] float3 position : TEXCOORD0;
    [[vk::location(1)]] float2 uv : TEXCOORD1;
    [[vk::location(2)]] float2 lightmap_uv : TEXCOORD2;
    [[vk::location(5)]] float3 normal : TEXCOORD5;
    [[vk::location(3)]] float4 color : TEXCOORD3;
    [[vk::location(4)]] float static_ao : TEXCOORD4;
};

struct VertexOut {
    [[vk::invariant]] precise float4 clip_position : SV_Position;
    [[vk::location(0)]] centroid float2 uv : TEXCOORD0;
    [[vk::location(1)]] centroid float2 lightmap_uv : TEXCOORD1;
    [[vk::location(2)]] float4 color : TEXCOORD2;
    [[vk::location(3)]] float4 sky_dir_ao : TEXCOORD3;
    [[vk::location(4)]] float3 world_position : TEXCOORD4;
    [[vk::location(5)]] float3 world_normal : TEXCOORD5;
    [[vk::location(6)]] nointerpolation uint shell_kind : TEXCOORD6;
    [[vk::location(7)]] float shell_coverage : TEXCOORD7;
    [[vk::location(8)]] float ocean_wave_height : TEXCOORD8;
    [[vk::location(9)]] float2 ocean_uv_m : TEXCOORD9;
    [[vk::location(10)]] nointerpolation float ocean_vertex : TEXCOORD10;
    [[vk::location(11)]] float4 pbr_lightgrid_direction : TEXCOORD11;
    [[vk::location(12)]] float4 pbr_lightgrid_lighting : TEXCOORD12;
    [[vk::location(13)]] float3 vertex_dlight : TEXCOORD13;
    [[vk::location(14)]] nointerpolation uint legacy_dlight_bits : TEXCOORD14;
    [[vk::location(15)]] nointerpolation float4 baked_sun_fit : TEXCOORD15;
};

struct VertexLightgridSample {
    float4 direction;
    float4 lighting;
};

struct SkyBoxOut {
    float4 clip_position : SV_Position;
    [[vk::location(0)]] float2 uv : TEXCOORD0;
    [[vk::location(1)]] float direction_z : TEXCOORD1;
};

struct SkyCloudOut {
    float4 clip_position : SV_Position;
    [[vk::location(0)]] float2 uv : TEXCOORD0;
    [[vk::location(1)]] nointerpolation float4 color : TEXCOORD1;
    [[vk::location(2)]] float direction_z : TEXCOORD2;
};

struct LegacyStampGpu {
    float4 position_half_width;
    float4 forward_half_length;
    float4 normal_depth;
    uint4 foot_kind;
};

struct SurfaceDeformationUniform {
    uint4 header;
    uint4 snowflow_header;
    float4 snowflow_params;
    float4 snowflow_params2;
    float4 legacy_bounds;
    LegacyStampGpu stamps[32];
};

#ifndef DJK_ENABLE_PBR
#define DJK_ENABLE_PBR false
#endif
static const bool ENABLE_PBR = DJK_ENABLE_PBR;

#ifndef DJK_ENABLE_MAP_LIGHT_SIMULATION
#define DJK_ENABLE_MAP_LIGHT_SIMULATION false
#endif
static const bool ENABLE_MAP_LIGHT_SIMULATION = DJK_ENABLE_MAP_LIGHT_SIMULATION;

#ifndef DJK_ENABLE_LEGACY_DLIGHTS
#define DJK_ENABLE_LEGACY_DLIGHTS false
#endif
static const bool ENABLE_LEGACY_DLIGHTS = DJK_ENABLE_LEGACY_DLIGHTS;

#ifndef DJK_ENABLE_VERTEX_DLIGHTS
#define DJK_ENABLE_VERTEX_DLIGHTS false
#endif
static const bool ENABLE_VERTEX_DLIGHTS = DJK_ENABLE_VERTEX_DLIGHTS;

#ifndef DJK_ENABLE_CLUSTERED_LITE_DLIGHTS
#define DJK_ENABLE_CLUSTERED_LITE_DLIGHTS false
#endif
static const bool ENABLE_CLUSTERED_LITE_DLIGHTS = DJK_ENABLE_CLUSTERED_LITE_DLIGHTS;

#ifndef DJK_ENABLE_VOXEL_GI
#define DJK_ENABLE_VOXEL_GI false
#endif
static const bool ENABLE_VOXEL_GI = DJK_ENABLE_VOXEL_GI;

#ifndef DJK_ENABLE_PLANAR_REFLECTIONS
#define DJK_ENABLE_PLANAR_REFLECTIONS false
#endif
static const bool ENABLE_PLANAR_REFLECTIONS = DJK_ENABLE_PLANAR_REFLECTIONS;

#ifndef DJK_ENABLE_BAKED_SUN_RELIGHT
#define DJK_ENABLE_BAKED_SUN_RELIGHT false
#endif
static const bool ENABLE_BAKED_SUN_RELIGHT = DJK_ENABLE_BAKED_SUN_RELIGHT;

#ifndef DJK_ENABLE_DELUXE
#define DJK_ENABLE_DELUXE true
#endif
static const bool ENABLE_DELUXE = DJK_ENABLE_DELUXE;

#ifndef DJK_ENABLE_DYNAMIC_LIGHT_DEBUG
#define DJK_ENABLE_DYNAMIC_LIGHT_DEBUG true
#endif
static const bool ENABLE_DYNAMIC_LIGHT_DEBUG = DJK_ENABLE_DYNAMIC_LIGHT_DEBUG;

#ifndef DJK_ENABLE_SKY_DEBUG
#define DJK_ENABLE_SKY_DEBUG true
#endif
static const bool ENABLE_SKY_DEBUG = DJK_ENABLE_SKY_DEBUG;

#ifndef DJK_ENABLE_SURFACE_DEFORMATION
#define DJK_ENABLE_SURFACE_DEFORMATION true
#endif
static const bool ENABLE_SURFACE_DEFORMATION = DJK_ENABLE_SURFACE_DEFORMATION;

#ifndef DJK_MATERIAL_KEY_FLAGS
#define DJK_MATERIAL_KEY_FLAGS 0u
#endif
static const uint MATERIAL_KEY_FLAGS = DJK_MATERIAL_KEY_FLAGS;

#ifndef DJK_MATERIAL_KEY_FLAGS_MASK
#define DJK_MATERIAL_KEY_FLAGS_MASK 0u
#endif
static const uint MATERIAL_KEY_FLAGS_MASK = DJK_MATERIAL_KEY_FLAGS_MASK;

#ifndef DJK_MATERIAL_KEY_FLAGS_W
#define DJK_MATERIAL_KEY_FLAGS_W 0u
#endif
static const uint MATERIAL_KEY_FLAGS_W = DJK_MATERIAL_KEY_FLAGS_W;

#ifndef DJK_MATERIAL_KEY_FLAGS_W_MASK
#define DJK_MATERIAL_KEY_FLAGS_W_MASK 0u
#endif
static const uint MATERIAL_KEY_FLAGS_W_MASK = DJK_MATERIAL_KEY_FLAGS_W_MASK;

#ifndef DJK_MATERIAL_KEY_TC_GEN
#define DJK_MATERIAL_KEY_TC_GEN 4294967295u
#endif
static const uint MATERIAL_KEY_TC_GEN = DJK_MATERIAL_KEY_TC_GEN;

#ifndef DJK_MATERIAL_KEY_ALPHA_FUNC
#define DJK_MATERIAL_KEY_ALPHA_FUNC 0u
#endif
static const uint MATERIAL_KEY_ALPHA_FUNC = DJK_MATERIAL_KEY_ALPHA_FUNC;

#ifndef DJK_PBR_VERTEX_LIGHTGRID
#define DJK_PBR_VERTEX_LIGHTGRID false
#endif
static const bool PBR_VERTEX_LIGHTGRID = DJK_PBR_VERTEX_LIGHTGRID;

[[vk::binding(0, 0)]] ConstantBuffer<Camera> camera : register(b0, space0);

[[vk::binding(0, 1)]] Texture2D<float4> base_texture : register(t0, space1);

[[vk::binding(1, 1)]] SamplerState base_sampler : register(s1, space1);

[[vk::binding(4, 1)]] ConstantBuffer<Material> material : register(b4, space1);

[[vk::binding(5, 1)]] Texture2D<float4> sky_rt : register(t5, space1);

[[vk::binding(6, 1)]] Texture2D<float4> sky_bk : register(t6, space1);

[[vk::binding(7, 1)]] Texture2D<float4> sky_lf : register(t7, space1);

[[vk::binding(8, 1)]] Texture2D<float4> sky_ft : register(t8, space1);

[[vk::binding(9, 1)]] Texture2D<float4> sky_up : register(t9, space1);

[[vk::binding(10, 1)]] Texture2D<float4> sky_dn : register(t10, space1);

[[vk::binding(11, 1)]] SamplerState sky_sampler : register(s11, space1);

[[vk::binding(0, 2)]] StructuredBuffer<PointLight> dynamic_lights : register(t0, space2);

uint djk_length_dynamic_lights() { uint n, stride; dynamic_lights.GetDimensions(n,stride); return n; }

[[vk::binding(2, 2)]] ConstantBuffer<LightingSettings> lighting_settings : register(b2, space2);

[[vk::binding(6, 2)]] Texture3D<float4> static_lightgrid_direction : register(t6, space2);

[[vk::binding(8, 2)]] SamplerState static_lightgrid_sampler : register(s8, space2);

[[vk::binding(9, 2)]] ConstantBuffer<StaticLightGridSettings> static_lightgrid : register(b9, space2);

[[vk::binding(12, 2)]] ConstantBuffer<VoxelProbeGiSettings> voxel_gi : register(b12, space2);

[[vk::binding(16, 2)]] StructuredBuffer<uint> legacy_dlight_surface_masks : register(t16, space2);

uint djk_length_legacy_dlight_surface_masks() { uint n, stride; legacy_dlight_surface_masks.GetDimensions(n,stride); return n; }

[[vk::binding(0, 6)]] Texture2DArray<float4> ocean_displacement : register(t0, space6);

[[vk::binding(12, 6)]] Texture2DArray<float4> ocean_displacement_medium : register(t12, space6);

[[vk::binding(13, 6)]] Texture2DArray<float4> ocean_displacement_far : register(t13, space6);

[[vk::binding(2, 6)]] SamplerState ocean_sampler : register(s2, space6);

[[vk::binding(3, 6)]] ConstantBuffer<OceanRenderSettings> ocean : register(b3, space6);

[[vk::binding(6, 6)]] Texture2DArray<float4> ocean_interaction_field : register(t6, space6);

[[vk::binding(7, 6)]] ConstantBuffer<OceanInteractionDomains> ocean_interaction : register(b7, space6);

[[vk::binding(9, 6)]] ConstantBuffer<CoastalParams> coastal_params : register(b9, space6);

[[vk::binding(10, 6)]] StructuredBuffer<int4> coastal_lookup : register(t10, space6);

uint djk_length_coastal_lookup() { uint n, stride; coastal_lookup.GetDimensions(n,stride); return n; }

[[vk::binding(11, 6)]] ByteAddressBuffer coastal_surface : register(t11, space6);

static const uint MATERIAL_FLAG_RGB_VERTEX = 0x00000001u;

static const uint MATERIAL_FLAG_IMPLICIT_LIGHTMAP = 0x00000002u;

static const uint MATERIAL_FLAG_NORMAL_MAP = 0x00000008u;

static const uint MATERIAL_FLAG_ROUGHNESS_MAP = 0x00000010u;

static const uint MATERIAL_FLAG_METALLIC_MAP = 0x00000040u;

static const uint MATERIAL_FLAG_SPECULAR_MAP = 0x00000080u;

static const uint MATERIAL_FLAG_VERTEX_LIT = 0x00020000u;

static const uint MATERIAL_FLAG_RGB_ONE_MINUS_VERTEX = 0x00080000u;

static const uint MATERIAL_FLAG_ALPHA_VERTEX = 0x00100000u;

static const uint MATERIAL_FLAG_ALPHA_ONE_MINUS_VERTEX = 0x00200000u;

static const uint MATERIAL_FLAG_RGB_WAVE = 0x08000000u;

static const uint MATERIAL_FLAG_ALPHA_WAVE = 0x10000000u;

static const uint MATERIAL_FLAG_SKYBOX = 0x00000001u;

static const uint MATERIAL_SURFACE_KIND_MASK = 0x00001f00u;

static const uint MATERIAL_FLAG_FOLIAGE_WIND = 0x00040000u;

static const uint MATERIAL_FLAG_BAKED_ADDITIVE = 0x00080000u;

static const uint MATERIAL_FLAG_WORLD_SPECULAR_ALPHA = 0x20000000u;

static const uint MATERIAL_SURFACE_KIND_SHIFT = 8u;

[[vk::binding(1, 0)]] Texture2D<float4> foliage_wind_noise : register(t1, space0);

[[vk::binding(2, 0)]] SamplerState foliage_wind_sampler : register(s2, space0);

static const uint FOOTPRINT_MODE_3D = 2u;

static const uint FOOTPRINT_MODE_NINJA = 3u;

static const uint FOOTPRINT_MODE_NINJA_COMPOSITE = 4u;

static const uint MATERIAL_SNOW_WORD = 14u;

[[vk::binding(21, 1)]] ConstantBuffer<SurfaceDeformationUniform> surface_deformation : register(b21, space1);

[[vk::binding(25, 1)]] Texture2D<float4> snowflow_field_0 : register(t25, space1);

[[vk::binding(26, 1)]] Texture2D<float4> snowflow_field_1 : register(t26, space1);

[[vk::binding(27, 1)]] SamplerState snowflow_field_sampler : register(s27, space1);

CoastalPresentation djk_coastal_record(uint k) { uint at = 16u + k*64u; CoastalPresentation r; r.previous=asfloat(coastal_surface.Load4(at)); r.current=asfloat(coastal_surface.Load4(at+16u)); r.slopes=asfloat(coastal_surface.Load4(at+32u)); r.accounting=asfloat(coastal_surface.Load4(at+48u)); return r; }

Material djk_value_material() { Material m; m.header = material.header; m.vector_s = material.vector_s; m.vector_t = material.vector_t; m.mods[0] = material.mods[0]; m.mods[1] = material.mods[1]; m.mods[2] = material.mods[2]; m.mods[3] = material.mods[3]; m.mods[4] = material.mods[4]; m.mods[5] = material.mods[5]; m.mods[6] = material.mods[6]; m.mods[7] = material.mods[7]; m.color = material.color; m.params = material.params; m.pbr_params0 = material.pbr_params0; m.pbr_params1 = material.pbr_params1; m.reflection_probe = material.reflection_probe; m.planar_plane = material.planar_plane; m.wave_rgb = material.wave_rgb; m.wave_alpha = material.wave_alpha; m.wave_funcs = material.wave_funcs; m.ocean_color = material.ocean_color; m.ocean_material = material.ocean_material; m.ocean_waves = material.ocean_waves; m.ocean_blend_color = material.ocean_blend_color; m.deform_move_vector = material.deform_move_vector; m.deform_move_wave = material.deform_move_wave; return m; }

float tc_stretch_wave(uint kind, float phase);

uint material_flags();

uint material_flags_w();

uint material_tc_gen();

bool material_alpha_rejects(float alpha);

uint coastal_hash(int2 coordinate);

uint coastal_cell(int2 coordinate);

bool coastal_open_at(int2 coordinate, uint axis);

bool coastal_connected(int2 a, int2 b);

bool ocean_sky_exterior(float2 position);

CoastalSample sample_coastal(float3 position);

float4 sample_ocean_interaction(float3 position);

float world_specular_alpha(float3 position, float3 normal, float3 viewer);

float wave_noise(float t);

float wave_value(uint func, float4 p, float time);

float rgb_wave_glow(uint func, float4 p, float time);

bool jk2_encoded_wave();

float rgb_wave_color(uint func, float4 p, float time);

float shader_stage_time();

float4 apply_wave_gens(float4 color);

float2 apply_tc_mods(float2 base_uv, float3 world_pos);

float2 generated_uv(VertexIn input);

bool is_ocean_vertex(VertexIn input);

float2 ocean_clipmap_center(VertexIn input);

float3 ocean_clipmap_position(VertexIn input);

float promoted_ocean_edge_weight(float3 position, float2 mesh_center);

float4 sample_ocean_displacement(float3 position, bool is_ocean, float2 mesh_center);

float3 pbr_lightgrid_uvw(float3 position, float3 origin, float3 inverse_size, float3 bounds);

float3 pbr_lightgrid_direction(float3 encoded, float3 geometric_normal);

VertexLightgridSample sample_vertex_static_lightgrid(float3 world_position, float3 geometric_normal);

float local_light_attenuation(PointLight light, float distance_to_light);

float local_light_surface_scale(PointLight light);

float3 transient_vertex_dlight(float3 world_position, float3 world_normal);

float4 baked_additive_vertex_gain(float4 color, float packed_rgb);

VertexOut world_vertex(VertexIn input, uint instance_index, uint legacy_dlight_surface_id);

VertexOut sky_vertex(VertexIn input, uint instance_index, uint legacy_dlight_surface_id);

float emitter_visibility(PointLight light, float3 direction_to_light);

bool dynamic_light_debug_enabled();

float3 jk2_fast_encode(float3 djk_linear);

float3 jk2_fast_decode(float3 encoded);

float2 sky_uv(float s, float t);

float2 sky_cloud_uv(float3 d, float height);

float4 sky_cloud_stage_color(float4 vertex_color);

float4 vanilla_sky_night_tone(float4 color);

float4 sky_cloud_color(VertexOut input, float3 d);

float4 outer_sky_identity_light(float4 color);

float4 sample_outer_sky(float3 d);

float4 sample_outer_sky_raw(float3 d);

float4 sample_sky_cost_probe(float3 d, uint probe);

bool ocean_connected_sky_below_horizon(float direction_z);

float3 sky_box_direction(uint face, float p, float q);

float4 sky_box_clip(float3 d);

SkyBoxOut sky_box_vertex(uint face, uint vertex_index);

float2 sky_box_uv(float2 uv);

float4 sky_box_color(SkyBoxOut input, float4 color);

float3 foliage_noise_position(float3 position, float4 wind, float variation);

float3 foliage_wind_position(float3 position, uint material_word, float4 wind);

uint surface_material_id(uint material_word);

bool is_authored_snow(uint material_word);

bool ninja_snow_composite_mode();

float ninja_snow_weight(float3 position);

float3 ninja_snow_vertex_offset(float3 position, float3 normal);

float2 snowflow_uv(float2 world_xz);

float snowflow_falloff(float2 world_xz);

float4 snowflow_sample_uv(float2 uv);

float4 snowflow_sample(float2 world_xz);

float snowflow_filtered_height(float2 world_xz);

float3 snowflow_deformed_normal(float3 world_position, float3 base_normal);

float4 deform_surface_deformation_vertex(float3 position, float3 normal, uint material_word, uint instance_index, bool allow_shell);

float3 surface_deformation_vertex_normal(float3 position, float3 normal, uint material_word, uint instance_index, bool allow_shell);

float star_nest_display_to_linear(float channel);

float4 experimental_star_nest_sky(float3 jka_direction);


float tc_stretch_wave(uint kind, float phase) {
let x = frac(phase);
    if ((kind == 0u)) { return sin(x * 6.28318530718); }
    if ((kind == 1u)) { return djk_select(djk_select(2.0 - 4.0*x, 4.0*x - 4.0, x >= 0.75), 4.0*x, x < 0.25); }
    if ((kind == 2u)) { return djk_select(-1.0, 1.0, x < 0.5); }
    if ((kind == 3u)) { return x; }
    if ((kind == 4u)) { return 1.0 - x; }
    
    let n0 = floor(phase);
    let t = frac(phase);
    let a = frac(sin(n0 * 127.1) * 43758.5453) * 2.0 - 1.0;
    let b = frac(sin((n0 + 1.0) * 127.1) * 43758.5453) * 2.0 - 1.0;
    return lerp(a, b, t*t*(3.0 - 2.0*t));
}


uint material_flags() {
return (material.header.z & ~MATERIAL_KEY_FLAGS_MASK) | (MATERIAL_KEY_FLAGS & MATERIAL_KEY_FLAGS_MASK);
}


uint material_flags_w() {
return (material.header.w & ~MATERIAL_KEY_FLAGS_W_MASK) | (MATERIAL_KEY_FLAGS_W & MATERIAL_KEY_FLAGS_W_MASK);
}


uint material_tc_gen() {
if ((MATERIAL_KEY_TC_GEN != 4294967295u)) {
        return MATERIAL_KEY_TC_GEN;
    }
    return material.header.x;
}


bool material_alpha_rejects(float alpha) {
let cutoff = material.params.x;
    if ((MATERIAL_KEY_ALPHA_FUNC == 1u)) {
        return false;
    }
    if ((MATERIAL_KEY_ALPHA_FUNC == 2u)) {
        return alpha < cutoff;
    }
    if ((MATERIAL_KEY_ALPHA_FUNC == 3u)) {
        return alpha >= -cutoff;
    }
    return (cutoff > 0.0 && alpha < cutoff) || (cutoff < 0.0 && alpha >= -cutoff);
}


uint coastal_hash(int2 coordinate) {
return (uint(coordinate.x)*73856093u)^(uint(coordinate.y)*19349663u);
}


uint coastal_cell(int2 coordinate) {
let tile=int2(floor(float2(coordinate)/16.0));
    let local=coordinate-tile*16;
    var index=coastal_hash(tile)&coastal_params.control.y;
    for (var probe=0u;probe<=coastal_params.control.y;probe++) {
        let record=coastal_lookup[index];
        if ((record.w==0)) {return 0xffffffffu;}
        if ((all(record.xy==tile))) {
            let address=uint(record.z+local.y*16+local.x);
            if ((coastal_params.control.w!=0u)) {return asuint(coastal_lookup[address/4u][address%4u]);}
            return address;
        }
        index=(index+1u)&coastal_params.control.y;
    }
    return 0xffffffffu;
}


bool coastal_open_at(int2 coordinate, uint axis) {
let k=coastal_cell(coordinate);if ((k==0xffffffffu)) {return false;}
    return (uint(djk_coastal_record(k).accounting.w)&(1u<<axis))!=0u;
}


bool coastal_connected(int2 a, int2 b) {
let delta=b-a;if ((all(delta==int2(0)))) {return true;}
    let x=djk_select(0u,1u,delta.x>0);let y=djk_select(2u,3u,delta.y>0);
    if ((delta.x==0)) {return coastal_open_at(a,y);}
    if ((delta.y==0)) {return coastal_open_at(a,x);}
    return (coastal_open_at(a,x)&&coastal_open_at(int2(b.x,a.y),y))
        ||(coastal_open_at(a,y)&&coastal_open_at(int2(a.x,b.y),x));
}


bool ocean_sky_exterior(float2 position) {
return ocean.authored_plane.w > 1.5
        && (any(position < ocean.authored_bounds.xy)
            || any(position > ocean.authored_bounds.zw));
}


CoastalSample sample_coastal(float3 position) {
CoastalSample result = (CoastalSample)0;
    result.field=float4(0.0);result.slope=float2(0.0);
    
    if ((ocean_sky_exterior(position.xz) || coastal_params.control.x==0u
        || coastal_surface.Load(0)!=0u || ocean.authored_plane.w<0.5
        || abs(ocean.spray_planes[0].z-coastal_params.grid.w)>0.1
        || abs(position.y-coastal_params.grid.z)>0.5)) {return result;}
    let cell=position.xz*float2(1.0,-1.0)/coastal_params.grid.x-float2(0.5);
    let base=int2(floor(cell));let blend=frac(cell);
    let anchor=int2(floor(cell+float2(0.5)));
    let alpha=coastal_params.limits.x;
    var total=0.0;var retained=0.0;
    for (var corner=0u;corner<4u;corner++) {
        let offset=int2(int(corner&1u),int(corner>>1u));
        if ((!coastal_connected(anchor,base+offset))) {continue;}
        let k=coastal_cell(base+offset);if ((k==0xffffffffu)) {continue;}
        let record=djk_coastal_record(k);
        let djk_sample=lerp(record.previous,record.current,alpha);
        let geometric_weight=djk_select(1.0-blend.x,blend.x,offset.x==1)*djk_select(1.0-blend.y,blend.y,offset.y==1);
        retained+=geometric_weight;
        let w=geometric_weight*djk_sample.w;
        result.field=float4(result.field.xyz+djk_sample.xyz*w,result.field.w);
        result.slope+=lerp(record.slopes.xy,record.slopes.zw,alpha)*w;
        total+=w;
    }
    if ((total>0.00001)) {result.field=float4(result.field.xyz/total,result.field.w);result.slope/=total;}
    result.field.w=total/max(retained,0.00001);
    return result;
}


float4 sample_ocean_interaction(float3 position) {
if ((ocean_interaction.domains[0].controls.w < 0.5)) { return float4(0.0); }
    let body_bounds = djk_select(ocean.authored_bounds, ocean.spray_bounds[0], ocean.authored_plane.w > 0.5);
    let body_id = djk_select(0.0, ocean.spray_planes[0].z+1.0, ocean.authored_plane.w > 0.5);
    for (var i = 0u; i < 4u; i++) {
        let domain = ocean_interaction.domains[i];
        if ((domain.controls.x < 0.5 || abs(domain.identity.x-body_id) > 0.1 || abs(domain.region.w-position.y) > 0.5
            || any(abs(domain.bounds-body_bounds) > float4(0.1)))) { continue; }
        let uv = (position.xz-domain.region.xy)*domain.region.z;
        if ((any(uv < float2(0.0)) || any(uv > float2(1.0)))) { return float4(0.0); }
        let field = textureSampleLevel(ocean_interaction_field, ocean_sampler, uv, int(i), 0.0);
        return float4(field.xyz*domain.controls.z, domain.controls.y);
    }
    return float4(0.0);
}


float world_specular_alpha(float3 position, float3 normal, float3 viewer) {
let light_delta = float3(-960.0, 96.0, -1980.0) - position;
    let view_delta = viewer - position;
    let light = light_delta * rsqrt(max(dot(light_delta, light_delta), 1e-12));
    let view = view_delta * rsqrt(max(dot(view_delta, view_delta), 1e-12));
    let n = normal * rsqrt(max(dot(normal, normal), 1e-12));
    let reflected = 2.0 * dot(n, light) * n - light;
    let l = clamp(dot(reflected, view), 0.0, 1.0);
    let l2 = l * l;
    return floor(l2 * l2 * 255.0) / 255.0;
}


float wave_noise(float t) {
let i = floor(t);
    let u = frac(t);
    let s = u * u * (3.0 - 2.0 * u);
    let a = frac(sin(i * 127.1) * 43758.5453) * 2.0 - 1.0;
    let b = frac(sin((i + 1.0) * 127.1) * 43758.5453) * 2.0 - 1.0;
    return lerp(a, b, s);
}


float wave_value(uint func, float4 p, float time) {
let x = frac(p.z + time * p.w);
    var v = 0.0;
    if ((func == 0u)) {
        v = sin(x * 6.28318530718);
    } else if ((func == 1u)) {
        v = djk_select(djk_select(2.0 - 4.0 * x, 4.0 * x - 4.0, x >= 0.75), 4.0 * x, x < 0.25);
    } else if ((func == 2u)) {
        v = djk_select(-1.0, 1.0, x < 0.5);
    } else if ((func == 3u)) {
        v = x;
    } else if ((func == 4u)) {
        v = 1.0 - x;
    } else {
        v = wave_noise((time + p.z) * p.w);
    }
    return p.x + v * p.y;
}


float rgb_wave_glow(uint func, float4 p, float time) {
var v = wave_value(func, p, time);
    if ((func < 5u && (camera.render_flags.y & (131072u | 262144u)) != 0u)) {
        v = v * 0.5;
    }
    return clamp(v, 0.0, 1.0);
}


bool jk2_encoded_wave() {
return (camera.render_flags.y & 524288u) != 0u;
}


float rgb_wave_color(uint func, float4 p, float time) {
let g = rgb_wave_glow(func, p, time);
    if ((jk2_encoded_wave())) {
        return djk_select(pow((g + 0.055) / 1.055, 2.4), g / 12.92, g <= 0.04045);
    }
    return g;
}


float shader_stage_time() {
let elapsed = camera.camera_pos_time.w - material.params.w;
    return djk_select(elapsed, min(elapsed, material.vector_t.w), material.vector_t.w > 0.0);
}


float4 apply_wave_gens(float4 color) {
var djk_out = color;
    let time = shader_stage_time();
    if (((material_flags() & MATERIAL_FLAG_RGB_WAVE) != 0u)) {
        let g = rgb_wave_color(material.wave_funcs.x, material.wave_rgb, time);
        djk_out = float4(float3(g), djk_out.a);
    }
    if (((material_flags() & MATERIAL_FLAG_ALPHA_WAVE) != 0u)) {
        djk_out.a = clamp(wave_value(material.wave_funcs.y, material.wave_alpha, time), 0.0, 1.0);
    }
    return djk_out;
}


float2 apply_tc_mods(float2 base_uv, float3 world_pos) {
var uv = base_uv;
    let time = shader_stage_time();
    for (var i = 0u; i < 4u; i = i + 1u) {
        if ((i >= material.header.y)) {
            break;
        }
        let a = material.mods[i * 2u];
        let b = material.mods[i * 2u + 1u];
        let kind = uint(a.x + 0.5);
        if ((kind == 1u)) {
            
            
            
            let scroll = a.yz * time;
            uv = uv + scroll - floor(scroll);
        }
        if ((kind == 2u)) {
            uv = uv * a.yz;
        }
        if ((kind == 3u)) {
            
            let radians = -a.y * time * 0.017453292519943295;
            let c = cos(radians);
            let sn = sin(radians);
            let p = uv - float2(0.5);
            uv = float2(p.x * c - p.y * sn, p.x * sn + p.y * c) + float2(0.5);
        }
        if ((kind == 4u)) {
            uv = float2(
                uv.x * a.y + uv.y * a.z + a.w,
                uv.x * b.x + uv.y * b.y + b.z
            );
        }
        if ((kind == 6u)) {
            let value = a.y + a.z * tc_stretch_wave(uint(b.y + 0.5), djk_select(a.w + time*b.x, (time+a.w)*b.x, uint(b.y + 0.5) == 5u));
            if ((abs(value) > 1.0e-6)) {
                uv = (uv - float2(0.5)) / value + float2(0.5);
            }
        }
        if ((kind == 5u)) {
            let now = a.w + time * b.x;
            let wave = float2(
                sin((now + (world_pos.x + world_pos.y) * 0.0009765625) * 6.28318530718) * a.z,
                sin((now - world_pos.z * 0.0009765625) * 6.28318530718) * a.z
            );
            uv = uv + wave;
        }
    }
    return uv;
}


float2 generated_uv(VertexIn input) {
var uv = input.uv;
    if ((material_tc_gen() == 1u)) {
        uv = input.lightmap_uv;
    }
    if ((material_tc_gen() == 2u)) {
        uv = float2(
            dot(input.position, material.vector_s.xyz),
            dot(input.position, material.vector_t.xyz)
        );
    }
    if ((material_tc_gen() == 3u)) {
        
        
        
        let n = normalize(input.normal);
        let view = normalize(camera.camera_pos_time.xyz - input.position);
        let reflected = reflect(-view, n);
        
        
        uv = float2(0.5 - reflected.z * 0.5, 0.5 - reflected.y * 0.5);
    }

    return apply_tc_mods(uv, input.position);
}


bool is_ocean_vertex(VertexIn input) {
return input.static_ao < -0.5;
}


float2 ocean_clipmap_center(VertexIn input) {
let promoted_dynamic = ocean.authored_plane.w > 0.5;
    let use_uniform_bounds = ocean.authored_plane.x > 0.0 || promoted_dynamic;
    let minimum = djk_select(input.uv, ocean.authored_bounds.xy, use_uniform_bounds);
    let maximum = djk_select(input.lightmap_uv, ocean.authored_bounds.zw, use_uniform_bounds);
    let static_step = djk_select(max(ocean.clipmap.z,1.0),input.color.b,input.color.b > 0.0);
    let step = djk_select(static_step,max(ocean.wind_motion.w,1.0),promoted_dynamic);
    let sky_enabled = promoted_dynamic && ocean.authored_plane.w > 1.5;
    let origin = djk_select(clamp(ocean.clipmap.xy,minimum,maximum),ocean.clipmap.xy,sky_enabled);
    return round(origin / step) * step;
}


float3 ocean_clipmap_position(VertexIn input) {
let promoted_dynamic = ocean.authored_plane.w > 0.5;
    let use_uniform_bounds = ocean.authored_plane.x > 0.0 || promoted_dynamic;
    let minimum = djk_select(input.uv, ocean.authored_bounds.xy, use_uniform_bounds);
    let maximum = djk_select(input.lightmap_uv, ocean.authored_bounds.zw, use_uniform_bounds);
    let static_step = djk_select(max(ocean.clipmap.z,1.0),input.color.b,input.color.b > 0.0);
    let step = djk_select(static_step,max(ocean.wind_motion.w,1.0),promoted_dynamic);
    let sky_enabled = promoted_dynamic && ocean.authored_plane.w > 1.5;
    let centre = ocean_clipmap_center(input);

    var offset = input.position.xz;
    if ((promoted_dynamic)) {
        
        
        
        
        let spacing = max(input.color.r, 1.0e-4);
        let vertex_half = max(abs(input.color.g), 1.0);
        let requested_half = max(ocean.authored_plane.y, 1.0);
        let active_half = djk_select(
            min(requested_half, vertex_half),
            min(max(32.0, requested_half * 0.5), vertex_half),
            input.color.g < 0.0
        );
        let cell = round(input.position.xz / spacing);
        let on_outer_edge = max(abs(cell.x), abs(cell.y)) >= active_half - 0.25;
        if ((on_outer_edge && spacing < step - 0.25)) {
            let parent = spacing * 2.0;
            offset = round(offset / parent) * parent;
        }
    } else {
        let snap = input.color.g;
        if ((snap > 0.0)) {
            offset = round(offset / snap) * snap;
        }
    }
    let unfolded = centre + offset;
    let folded = djk_select(clamp(unfolded, minimum, maximum), unfolded, sky_enabled);
    
    
    let vertex_height = djk_select(input.position.y, ocean.spray_planes[0].x, promoted_dynamic);
    return float3(folded.x, djk_select(vertex_height, ocean.authored_plane.y, ocean.authored_plane.x > 0.0), folded.y);
}


float promoted_ocean_edge_weight(float3 position, float2 mesh_center) {
if ((floor(ocean.appearance_a.w) < 0.5 || ocean.authored_plane.w < 0.5)) { return 1.0; }
    
    
    let radius = ocean.appearance_c.w;
    if ((radius <= 0.0)) { return 1.0; }
    
    
    
    let seam_cell = min(max(ocean.wind_motion.w, 1.0), radius / max(ocean.authored_plane.y, 1.0));
    let seam_fade = max(seam_cell * 2.0, 1.0);
    let outer_distance = radius - max(abs(position.x-mesh_center.x),
        abs(position.z-mesh_center.y));
    return smoothstep(0.0, seam_fade, outer_distance);
}


float4 sample_ocean_displacement(float3 position, bool is_ocean, float2 mesh_center) {
if ((!is_ocean)) {
        return float4(0.0);
    }
    let edge_weight = promoted_ocean_edge_weight(position, mesh_center);
    if ((edge_weight <= 0.0)) { return float4(0.0); }
    let units_per_meter = max(ocean.ocean_info.z, 0.001);
    let camera_distance_m = distance(position, camera.camera_pos_time.xyz) / units_per_meter;
    
    
    let distance_factor = min(exp(-(camera_distance_m - 150.0) * 0.007), 1.0);
    let world_m = position.xz / units_per_meter;
    var displacement_m = float3(0.0);
    var crest_scale = 1.0;
    
    
    
    
    
    var medium_weight = 0.0;
    var far_weight = 0.0;
    if ((ocean.appearance_c.y > 0.5)) {
        let half_cells = djk_select(128.0, max(ocean.authored_plane.y,1.0), ocean.authored_plane.w > 0.5);
        let base_spacing = ocean.appearance_c.z;
        let square_radius = max(abs(position.x-mesh_center.x),abs(position.z-mesh_center.y));
        let near_seam = half_cells * base_spacing * 2.0;
        let middle_seam = half_cells * base_spacing * 4.0;
        
        medium_weight = smoothstep(near_seam,near_seam+base_spacing*16.0,square_radius);
        far_weight = smoothstep(middle_seam,middle_seam+base_spacing*32.0,square_radius);
    }
    if (ocean.map_scales[0].z > 0.0) {
    for (var i = 0u; i < 3u; i = i + 1u) {
        let scale = ocean.map_scales[i];
        let uv=world_m * float2(1.0,-1.0) * scale.xy;
        float4 djk_sample = (float4)0;
        
        
        
        if ((far_weight >= 1.0)) {
            djk_sample=textureSampleLevel(ocean_displacement_far,ocean_sampler,uv,int(i),0.0);
        } else if ((medium_weight >= 1.0 && far_weight <= 0.0)) {
            djk_sample=textureSampleLevel(ocean_displacement_medium,ocean_sampler,uv,int(i),0.0);
        } else if ((medium_weight <= 0.0)) {
            djk_sample=textureSampleLevel(ocean_displacement,ocean_sampler,uv,int(i),0.0);
        } else {
            let medium=textureSampleLevel(ocean_displacement_medium,ocean_sampler,uv,int(i),0.0);
            if ((far_weight > 0.0)) {
                let far=textureSampleLevel(ocean_displacement_far,ocean_sampler,uv,int(i),0.0);
                djk_sample=lerp(medium,far,far_weight);
            } else {
                let live=textureSampleLevel(ocean_displacement,ocean_sampler,uv,int(i),0.0);
                djk_sample=lerp(live,medium,medium_weight);
            }
        }
        displacement_m += djk_sample.xyz * float3(1.0,1.0,-1.0) * scale.z;
        if (djk_sample.w < 0.0) { crest_scale = -djk_sample.w; }
    }
    }
    displacement_m.x *= ocean.swell_motion.z;
    displacement_m.z *= ocean.swell_motion.z;
    let phase = dot(world_m, ocean.swell.xy) * ocean.swell.z - ocean.swell_motion.x * ocean.swell_motion.w;
    let horizontal = ocean.swell.w * ocean.swell_motion.y * cos(phase) * crest_scale;
    displacement_m += float3(ocean.swell.x * horizontal, ocean.swell.w * sin(phase), ocean.swell.y * horizontal);
    let coastal=sample_coastal(position);
    
    
    displacement_m=lerp(displacement_m,float3(0.0,coastal.field.x/units_per_meter,0.0),coastal.field.w);
    
    
    let interaction = sample_ocean_interaction(position);
    displacement_m.y += interaction.x / units_per_meter;
    
    
    if ((ocean.hybrid_eye.y > 0.5)) {
        let eye_distance_m = distance(position.xz, camera.camera_pos_time.xz) / units_per_meter;
        displacement_m.y += ocean.hybrid_eye.x * (1.0 - smoothstep(0.0, 60.0, eye_distance_m));
    }
    
    
    return float4(displacement_m * distance_factor * edge_weight,
        displacement_m.y * edge_weight);
}


float3 pbr_lightgrid_uvw(float3 position, float3 origin, float3 inverse_size, float3 bounds) {
let grid = clamp((position - origin) * inverse_size, float3(0.0), max(bounds - float3(1.0), float3(0.0)));
    return (grid + float3(0.5)) / max(bounds, float3(1.0));
}


float3 pbr_lightgrid_direction(float3 encoded, float3 geometric_normal) {
let direction = encoded * 2.0 - float3(1.0);
    if ((dot(direction, direction) > 1e-5)) {
        let normalized = normalize(direction);
        if ((dot(normalized, geometric_normal) > 0.2)) { return normalized; }
    }
    return geometric_normal;
}


VertexLightgridSample sample_vertex_static_lightgrid(float3 world_position, float3 geometric_normal) {
VertexLightgridSample result = (VertexLightgridSample)0;
    result.direction = float4(0.0);
    result.lighting = float4(0.0);
    let has_pbr_brdf_map = (material_flags() & (MATERIAL_FLAG_NORMAL_MAP | MATERIAL_FLAG_ROUGHNESS_MAP | MATERIAL_FLAG_METALLIC_MAP | MATERIAL_FLAG_SPECULAR_MAP)) != 0u;
    if ((!PBR_VERTEX_LIGHTGRID
        || !ENABLE_PBR
        || !ENABLE_DELUXE
        || static_lightgrid.origin_enabled.w < 0.5
        || (material_flags() & (MATERIAL_FLAG_IMPLICIT_LIGHTMAP | MATERIAL_FLAG_VERTEX_LIT)) == 0u
        || !has_pbr_brdf_map)) {
        return result;
    }
    let jka_position = float3(world_position.x, -world_position.z, world_position.y);
    let uvw = pbr_lightgrid_uvw(jka_position, static_lightgrid.origin_enabled.xyz,
        static_lightgrid.inv_size.xyz, static_lightgrid.bounds.xyz);
    let sampled = textureSampleLevel(static_lightgrid_direction, static_lightgrid_sampler, uvw, 0.0);
    if ((sampled.a > 0.0)) {
        
        
        
        let direction = pbr_lightgrid_direction(sampled.rgb, geometric_normal);
        result.direction = float4(direction, 1.0);
    }
    return result;
}


float local_light_attenuation(PointLight light, float distance_to_light) {
let radius = max(light.position_radius.w, 1.0);
    if ((light.shadow.y < 0.0)) {
        
        let ratio = distance_to_light / radius;
        return pow(max(1.0 - ratio * ratio, 0.0), -light.shadow.y);
    }
    if ((light.shadow.w >= 0.5 && !ENABLE_CLUSTERED_LITE_DLIGHTS)) {
        
        
        
        let x = distance_to_light / radius;
        if ((lighting_settings.map_minlight.w > 0.5)) {
            
            
            
            let x2 = x * x;
            let window = clamp(1.0 - x2 * x2, 0.0, 1.0);
            return window * window * (0.25 / (0.25 + x2)) * 2.04;
        }
        return max(1.0 - x * x, 0.0);
    }
    let edge = max(1.0 - distance_to_light / radius, 0.0);
    return edge * edge;
}


float local_light_surface_scale(PointLight light) {
if ((light.shadow.y < 0.0)) {
        return 0.318309886; 
    }
    if ((ENABLE_MAP_LIGHT_SIMULATION && light.shadow.y > 0.5)) {
        return 1.0;
    }
    if ((ENABLE_CLUSTERED_LITE_DLIGHTS && light.shadow.w >= 0.5)) {
        return 2.20;
    }
    return 0.35;
}


float3 transient_vertex_dlight(float3 world_position, float3 world_normal) {
if ((!ENABLE_VERTEX_DLIGHTS || camera.render_flags.x != 0u || lighting_settings.values.y == 0u)) {
        return float3(0.0);
    }
    let start = min(lighting_settings.local_shadows.w, lighting_settings.values.y);
    let end = min(lighting_settings.values.y, start + 32u);
    let normal = normalize(world_normal);
    var result = float3(0.0);
    for (var i = start; i < end; i += 1u) {
        let light = dynamic_lights[i];
        if ((light.shadow.w < 0.5)) { continue; }
        let delta = light.position_radius.xyz - world_position;
        let distance_to_light = length(delta);
        let radius = max(light.position_radius.w, 1.0);
        if ((distance_to_light <= 0.0001 || distance_to_light >= radius)) { continue; }
        let light_direction = delta / distance_to_light;
        let ndotl = max(dot(normal, light_direction), 0.0);
        if ((ndotl <= 0.0)) { continue; }
        let emission_visibility = emitter_visibility(light, light_direction);
        if ((emission_visibility <= 0.0)) { continue; }
        if ((light.shadow.y < 0.0)) {
            result += light.color_intensity.rgb * light.color_intensity.a
                * local_light_attenuation(light, distance_to_light) * ndotl * local_light_surface_scale(light);
            continue;
        }
        let falloff = max(1.0 - distance_to_light / radius, 0.0);
        result += light.color_intensity.rgb * light.color_intensity.a
            * (falloff * falloff) * ndotl * emission_visibility * 2.20;
    }
    return result;
}


float4 baked_additive_vertex_gain(float4 color, float packed_rgb) {
let packed = uint(round(packed_rgb));
    let authored = float3(float((packed >> 16u) & 255u),
        float((packed >> 8u) & 255u), float(packed & 255u)) / 255.0;
    
    
    
    
    let gain = color.rgb / max(authored, float3(1.0 / 255.0));
    return float4(clamp(gain, float3(0.0), float3(1.0)), color.a);
}


VertexOut world_vertex(VertexIn input, uint instance_index, uint legacy_dlight_surface_id) {
VertexOut output = (VertexOut)0;
    
    
    let allow_shell = !ENABLE_PLANAR_REFLECTIONS || camera.render_flags.x == 0u;
    let ocean_vertex = is_ocean_vertex(input);
    var source_position = input.position;
    var source_normal = input.normal;
    var ocean_grid_center = float2(0.0);
    if ((ocean_vertex)) {
        ocean_grid_center = ocean_clipmap_center(input);
        source_position = ocean_clipmap_position(input);
        source_normal = float3(0.0, 1.0, 0.0);
    }
    var deformation = float4(source_position, 0.0);
    if ((ENABLE_SURFACE_DEFORMATION)) {
        deformation = deform_surface_deformation_vertex(
            source_position,
            source_normal,
            material_flags_w(),
            instance_index,
            allow_shell
        );
    }
    let ocean_sample = sample_ocean_displacement(deformation.xyz, ocean_vertex, ocean_grid_center);
    let ocean_displacement_m = ocean_sample.xyz;
    let world_position = foliage_wind_position(
        deformation.xyz + ocean_displacement_m * max(ocean.ocean_info.z, 0.001),
        material_flags_w(), camera.foliage_wind);
    output.clip_position = mul(float4(world_position, 1.0), camera.view_proj);
    if ((ocean_vertex && output.clip_position.w > 0.0)) {
        
        
        
        
        
        output.clip_position.z = max(output.clip_position.z, output.clip_position.w * 0.000001);
    }
    output.uv = float2(0.0);
    if ((!ocean_vertex)) {
        output.uv = generated_uv(input);
    }
    output.lightmap_uv = input.lightmap_uv;
    output.color = input.color;
    if (((material_flags_w() & MATERIAL_FLAG_BAKED_ADDITIVE) != 0u)) {
        output.color = baked_additive_vertex_gain(input.color, input.lightmap_uv.x);
    }
    output.sky_dir_ao = float4(world_position - camera.camera_pos_time.xyz, input.static_ao);
    if ((ENABLE_VOXEL_GI && voxel_gi.origin_enabled.w > 4.5)) {
        
        output.sky_dir_ao = float4(0.0,0.0,0.0,input.static_ao);
    }
    output.world_position = world_position;
    output.world_normal = normalize(source_normal);
    if ((ENABLE_SURFACE_DEFORMATION)) {
        output.world_normal = surface_deformation_vertex_normal(
            source_position, source_normal, material_flags_w(), instance_index, allow_shell
        );
    }
    if (((material_flags_w() & MATERIAL_FLAG_WORLD_SPECULAR_ALPHA) != 0u)) {
        output.color.a = world_specular_alpha(world_position, output.world_normal, camera.camera_pos_time.xyz);
    }
    output.baked_sun_fit = float4(0.0);
    if ((ENABLE_BAKED_SUN_RELIGHT && instance_index == 0u)) {
        let surface_count = djk_length_legacy_dlight_surface_masks() / 5u;
        if ((legacy_dlight_surface_id < surface_count)) {
            let base = surface_count + legacy_dlight_surface_id * 4u;
            output.baked_sun_fit = asfloat(uint4(
                legacy_dlight_surface_masks[base], legacy_dlight_surface_masks[base + 1u],
                legacy_dlight_surface_masks[base + 2u], legacy_dlight_surface_masks[base + 3u]));
        }
    }
    output.vertex_dlight = transient_vertex_dlight(world_position, output.world_normal);
    output.shell_kind = djk_select(0u, 1u, instance_index != 0u);
    output.shell_coverage = deformation.w;
    output.ocean_wave_height = ocean_sample.w;
    output.ocean_uv_m = deformation.xz / max(ocean.ocean_info.z, 0.001);
    
    
    let ocean_mask_slot = djk_select(input.color.a, ocean.spray_planes[0].z, ocean.authored_plane.w > 0.5);
    output.ocean_vertex = djk_select(0.0, 2.0 + ocean_mask_slot, ocean_vertex);
    let vertex_lightgrid = sample_vertex_static_lightgrid(world_position, output.world_normal);
    output.pbr_lightgrid_direction = vertex_lightgrid.direction;
    output.pbr_lightgrid_lighting = vertex_lightgrid.lighting;
    
    
    
    
    
    var legacy_dlight_bits = 0u;
    if ((ENABLE_LEGACY_DLIGHTS)) {
        legacy_dlight_bits = 0xffffffffu;
        if ((instance_index == 0u && legacy_dlight_surface_id != 0xffffffffu)) {
            if ((legacy_dlight_surface_id < djk_length_legacy_dlight_surface_masks())) {
                legacy_dlight_bits = legacy_dlight_surface_masks[legacy_dlight_surface_id];
            } else {
                legacy_dlight_bits = 0u;
            }
        }
    }
    output.legacy_dlight_bits = legacy_dlight_bits;
    return output;
}


VertexOut sky_vertex(VertexIn input, uint instance_index, uint legacy_dlight_surface_id) {
var output = world_vertex(input, instance_index, legacy_dlight_surface_id);
    output.clip_position.z = 0.0;
    return output;
}


[shader("vertex")]
VertexOut vs_sky(VertexIn input, uint instance_index : SV_InstanceID) {
var output=sky_vertex(input, instance_index, 0xffffffffu);
    output.sky_dir_ao=float4(output.world_position-camera.camera_pos_time.xyz,output.sky_dir_ao.w);
    return output;
}


[shader("vertex")]
VertexOut vs_sky_legacy(VertexIn input, [[vk::location(6)]] uint legacy_dlight_surface_id : TEXCOORD6, uint instance_index : SV_InstanceID) {
var output=sky_vertex(input, instance_index, legacy_dlight_surface_id);
    output.sky_dir_ao=float4(output.world_position-camera.camera_pos_time.xyz,output.sky_dir_ao.w);
    return output;
}


float emitter_visibility(PointLight light, float3 direction_to_light) {
if ((light.shadow.w >= 0.5 && light.emitter.w > 2.5)) {
        let cone_cos = dot(normalize(light.emitter.xyz), -direction_to_light);
        let inner = clamp(light.shape.x, -1.0, 1.0);
        let outer = clamp(light.shape.y, -1.0, inner);
        if ((inner - outer <= 1.0e-5)) {
            return djk_select(0.0, 1.0, cone_cos >= inner);
        }
        return smoothstep(outer, inner, cone_cos);
    }
    if ((light.emitter.w < 0.5)) {
        return 1.0;
    }
    let facing = dot(normalize(light.emitter.xyz), -direction_to_light);
    if ((light.emitter.w > 1.5)) {
        return abs(facing);
    }
    return max(facing, 0.0);
}


bool dynamic_light_debug_enabled() {
return (lighting_settings.feature_flags.z & 0x100u) != 0u;
}


float3 jk2_fast_encode(float3 djk_linear) {
let x = clamp(djk_linear, float3(0.0), float3(1.0));
    let root = sqrt(x);
    let fourth = sqrt(root);
    let eighth = sqrt(fourth);
    let high = 0.662002687 * root + 0.684122060 * fourth
        - 0.323583601 * eighth - 0.022541147 * x;
    return djk_select(high, 12.92 * x, x <= float3(0.0031308));
}


float3 jk2_fast_decode(float3 encoded) {
let x = clamp(encoded, float3(0.0), float3(1.0));
    let high = 0.000945259493 + x * (0.032443209706 + x * (
        0.516486173775 + x * (0.700847650651 + x * (
        -0.409055501740 + x * (0.207285015737 - x * 0.048960661348)))));
    return djk_select(high, x / 12.92, x <= float3(0.04045));
}


float2 sky_uv(float s, float t) {
return clamp(float2((s + 1.0) * 0.5, (1.0 - t) * 0.5), float2(0.001), float2(0.999));
}


float2 sky_cloud_uv(float3 d, float height) {
let radius = 4096.0;
    let dd = dot(d, d);
    let discriminant = d.z * d.z * radius * radius + dd * (2.0 * radius * height + height * height);
    let p = (-2.0 * d.z * radius + 2.0 * sqrt(discriminant)) / (2.0 * dd);
    var v = d * p;
    v.z = v.z + radius;
    v = normalize(v);
    return float2(acos(clamp(v.x, -1.0, 1.0)), acos(clamp(v.y, -1.0, 1.0)));
}


float4 sky_cloud_stage_color(float4 vertex_color) {
var stage_color = material.color;
    if (((material_flags() & MATERIAL_FLAG_RGB_VERTEX) != 0u)) {
        stage_color = float4(stage_color.rgb * vertex_color.rgb, stage_color.a);
    } else if (((material_flags() & MATERIAL_FLAG_RGB_ONE_MINUS_VERTEX) != 0u)) {
        stage_color = float4(stage_color.rgb * (float3(1.0) - vertex_color.rgb), stage_color.a);
    }
    if (((material_flags() & MATERIAL_FLAG_ALPHA_VERTEX) != 0u)) {
        stage_color.a = stage_color.a * vertex_color.a;
    } else if (((material_flags() & MATERIAL_FLAG_ALPHA_ONE_MINUS_VERTEX) != 0u)) {
        stage_color.a = stage_color.a * (1.0 - vertex_color.a);
    }
    return apply_wave_gens(stage_color);
}


float4 vanilla_sky_night_tone(float4 color) {
let night = clamp(lighting_settings.runtime_sun_direction.w, 0.0, 1.0);
    if ((night <= 0.0)) { return color; }
    let luminance = dot(color.rgb, float3(0.2126, 0.7152, 0.0722));
    let muted = lerp(color.rgb, float3(luminance), night * 0.35);
    let night_gain = lerp(float3(1.0), float3(0.0125, 0.01875, 0.03), float3(night));
    return float4(muted * night_gain, color.a);
}


float4 sky_cloud_color(VertexOut input, float3 d) {
let a = abs(d);
    if ((d.z < 0.0 && a.z >= a.x && a.z >= a.y)) {
        discard;
    }
    let uv = apply_tc_mods(sky_cloud_uv(d, material.params.z), float3(0.0));
    let base = textureSample(base_texture, base_sampler, uv) * sky_cloud_stage_color(input.color);
    if (((material.params.x > 0.0 && base.a < material.params.x || material.params.x < 0.0 && base.a >= -material.params.x))) {
        discard;
    }
    return vanilla_sky_night_tone(base);
}


float4 outer_sky_identity_light(float4 color) {
let sky_flags = camera.render_flags.y;
    var compensated = color;
    if (((sky_flags & 131072u) != 0u)) {
        compensated = float4(jk2_fast_decode(jk2_fast_encode(color.rgb) * 0.5), color.a);
    } else if (((sky_flags & 262144u) != 0u)) {
        compensated = float4(color.rgb * 0.5, color.a);
    }
    return vanilla_sky_night_tone(compensated);
}


float4 sample_outer_sky(float3 d) {
return outer_sky_identity_light(sample_outer_sky_raw(d));
}


float4 sample_outer_sky_raw(float3 d) {
let a = abs(d);
    if ((a.x >= a.y && a.x >= a.z)) {
        let inv = 1.0 / max(a.x, 0.0000001);
        if ((d.x >= 0.0)) {
            return textureSample(sky_rt, sky_sampler, sky_uv(-d.y * inv, d.z * inv));
        }
        return textureSample(sky_lf, sky_sampler, sky_uv(d.y * inv, d.z * inv));
    }
    if ((a.y >= a.x && a.y >= a.z)) {
        let inv = 1.0 / max(a.y, 0.0000001);
        if ((d.y >= 0.0)) {
            return textureSample(sky_bk, sky_sampler, sky_uv(d.x * inv, d.z * inv));
        }
        return textureSample(sky_ft, sky_sampler, sky_uv(-d.x * inv, d.z * inv));
    }
    let inv = 1.0 / max(a.z, 0.0000001);
    if ((d.z >= 0.0)) {
        return textureSample(sky_up, sky_sampler, sky_uv(-d.y * inv, -d.x * inv));
    }
    return textureSample(sky_dn, sky_sampler, sky_uv(-d.y * inv, d.x * inv));
}


float4 sample_sky_cost_probe(float3 d, uint probe) {
if ((probe == 1u)) {
        return float4(0.2, 0.4, 0.6, 1.0);
    }
    if ((probe == 2u)) {
        return textureSample(sky_rt, sky_sampler, float2(0.5, 0.5));
    }
    if ((probe == 3u)) {
        let inv = 1.0 / max(abs(d.z), 0.0000001);
        return textureSample(sky_up, sky_sampler, sky_uv(-d.y * inv, -d.x * inv));
    }
    return sample_outer_sky(d);
}


bool ocean_connected_sky_below_horizon(float direction_z) {
return (camera.render_flags.y & 65536u) != 0u && direction_z < 0.0;
}


[shader("fragment")]
float4 fs_sky_outer(VertexOut input) : SV_Target0 {
if (((ENABLE_DYNAMIC_LIGHT_DEBUG && dynamic_light_debug_enabled()))) {
        return float4(0.012, 0.012, 0.012, 1.0);
    }
    let direction = float3(input.sky_dir_ao.x, -input.sky_dir_ao.z, input.sky_dir_ao.y);
    if ((ocean_connected_sky_below_horizon(direction.z))) {
        return float4(0.0, 0.0, 0.0, 1.0);
    }
    if ((ENABLE_SKY_DEBUG)) {
        let probe = (camera.render_flags.y >> 8u) & 3u;
        if ((probe != 0u)) { return sample_sky_cost_probe(direction, probe); }
        if (((camera.render_flags.y & 2u) != 0u)) {
            return experimental_star_nest_sky(normalize(direction));
        }
    }
    return sample_outer_sky(direction);
}


[shader("fragment")]
float4 fs_sky(VertexOut input) : SV_Target0 {
if (((ENABLE_DYNAMIC_LIGHT_DEBUG && dynamic_light_debug_enabled()))) {
        return float4(0.012, 0.012, 0.012, 1.0);
    }
    
    let raw_direction = float3(input.sky_dir_ao.x, -input.sky_dir_ao.z, input.sky_dir_ao.y);
    if ((ocean_connected_sky_below_horizon(raw_direction.z))) {
        
        
        if ((material_tc_gen() == 4u || (material_flags_w() & MATERIAL_FLAG_SKYBOX) == 0u)) { discard; }
        return float4(0.0, 0.0, 0.0, 1.0);
    }
    if ((ENABLE_SKY_DEBUG)) {
        let probe = (camera.render_flags.y >> 8u) & 3u;
        if ((probe != 0u && material_tc_gen() != 4u && (material_flags_w() & MATERIAL_FLAG_SKYBOX) != 0u)) {
            return sample_sky_cost_probe(raw_direction, probe);
        }
    }
    let d = normalize(raw_direction);
    
    
    
    if ((ENABLE_SKY_DEBUG && (camera.render_flags.y & 2u) != 0u)) {
        if ((material_tc_gen() == 4u)) { discard; }
        return experimental_star_nest_sky(d);
    }
    if ((material_tc_gen() == 4u)) {
        
        return sky_cloud_color(input, d);
    }
    if (((material_flags_w() & MATERIAL_FLAG_SKYBOX) == 0u)) {
        
        
        discard;
    }

    return sample_outer_sky(d);
}


float3 sky_box_direction(uint face, float p, float q) {
switch (face) {
        case 0u: { return float3(1.0, -p, q); }   
        case 1u: { return float3(p, 1.0, q); }    
        case 2u: { return float3(-1.0, p, q); }   
        case 3u: { return float3(-p, -1.0, q); }  
        case 4u: { return float3(-q, -p, 1.0); }  
        default: { return float3(q, -p, -1.0); }  
    }
}


float4 sky_box_clip(float3 d) {
let position = camera.camera_pos_time.xyz + float3(d.x, d.z, -d.y) * 1024.0;
    var clip = mul(float4(position, 1.0), camera.view_proj);
    clip.z = 0.0;
    return clip;
}


SkyBoxOut sky_box_vertex(uint face, uint vertex_index) {
float2 corners[6] = {
        float2(-1.0, -1.0), float2(1.0, -1.0), float2(1.0, 1.0),
        float2(-1.0, -1.0), float2(1.0, 1.0), float2(-1.0, 1.0)};
    let pq = corners[vertex_index];
    SkyBoxOut djk_out = (SkyBoxOut)0;
    let direction = sky_box_direction(face, pq.x, pq.y);
    djk_out.clip_position = sky_box_clip(direction);
    djk_out.uv = float2((pq.x + 1.0) * 0.5, (1.0 - pq.y) * 0.5);
    djk_out.direction_z = direction.z;
    return djk_out;
}


[shader("vertex")]
SkyCloudOut vs_sky_cloud(uint vertex_index : SV_VertexID, uint face : SV_InstanceID) {
uint2 corners[6] = {
        uint2(0u, 0u), uint2(1u, 0u), uint2(1u, 1u),
        uint2(0u, 0u), uint2(1u, 1u), uint2(0u, 1u)};
    let cell = vertex_index / 6u;
    let grid = uint2(cell % 8u, cell / 8u) + corners[vertex_index % 6u];
    let p = float(grid.x) * 0.25 - 1.0;
    let q = float(grid.y) * 0.25 - 1.0;
    let d = sky_box_direction(face, p, q);
    SkyCloudOut djk_out = (SkyCloudOut)0;
    djk_out.clip_position = sky_box_clip(d);
    djk_out.uv = apply_tc_mods(sky_cloud_uv(d, material.params.z), float3(0.0));
    
    
    djk_out.color = sky_cloud_stage_color(float4(1.0));
    djk_out.direction_z = d.z;
    return djk_out;
}


[shader("fragment")]
float4 fs_sky_cloud(SkyCloudOut input) : SV_Target0 {
if ((ocean_connected_sky_below_horizon(input.direction_z))) { discard; }
    let base = textureSample(base_texture, base_sampler, input.uv) * input.color;
    if ((material_alpha_rejects(base.a))) {
        discard;
    }
    return vanilla_sky_night_tone(base);
}


[shader("vertex")]
SkyBoxOut vs_sky_box_rt(uint i : SV_VertexID) {
return sky_box_vertex(0u, i);
}


[shader("vertex")]
SkyBoxOut vs_sky_box_bk(uint i : SV_VertexID) {
return sky_box_vertex(1u, i);
}


[shader("vertex")]
SkyBoxOut vs_sky_box_lf(uint i : SV_VertexID) {
return sky_box_vertex(2u, i);
}


[shader("vertex")]
SkyBoxOut vs_sky_box_ft(uint i : SV_VertexID) {
return sky_box_vertex(3u, i);
}


[shader("vertex")]
SkyBoxOut vs_sky_box_up(uint i : SV_VertexID) {
return sky_box_vertex(4u, i);
}


[shader("vertex")]
SkyBoxOut vs_sky_box_dn(uint i : SV_VertexID) {
return sky_box_vertex(5u, i);
}


float2 sky_box_uv(float2 uv) {
return clamp(uv, float2(0.001), float2(0.999));
}


float4 sky_box_color(SkyBoxOut input, float4 color) {
if ((ocean_connected_sky_below_horizon(input.direction_z))) {
        return float4(0.0, 0.0, 0.0, 1.0);
    }
    
    
    return outer_sky_identity_light(color);
}


[shader("fragment")]
float4 fs_sky_box_rt(SkyBoxOut input) : SV_Target0 {
return sky_box_color(input, textureSample(sky_rt, sky_sampler, sky_box_uv(input.uv)));
}


[shader("fragment")]
float4 fs_sky_box_bk(SkyBoxOut input) : SV_Target0 {
return sky_box_color(input, textureSample(sky_bk, sky_sampler, sky_box_uv(input.uv)));
}


[shader("fragment")]
float4 fs_sky_box_lf(SkyBoxOut input) : SV_Target0 {
return sky_box_color(input, textureSample(sky_lf, sky_sampler, sky_box_uv(input.uv)));
}


[shader("fragment")]
float4 fs_sky_box_ft(SkyBoxOut input) : SV_Target0 {
return sky_box_color(input, textureSample(sky_ft, sky_sampler, sky_box_uv(input.uv)));
}


[shader("fragment")]
float4 fs_sky_box_up(SkyBoxOut input) : SV_Target0 {
return sky_box_color(input, textureSample(sky_up, sky_sampler, sky_box_uv(input.uv)));
}


[shader("fragment")]
float4 fs_sky_box_dn(SkyBoxOut input) : SV_Target0 {
return sky_box_color(input, textureSample(sky_dn, sky_sampler, sky_box_uv(input.uv)));
}


float3 foliage_noise_position(float3 position, float4 wind, float variation) {
let speed = length(wind.xy);
    if ((speed <= 0.00001)) { return position; }
    let direction = wind.xy / speed;
    let root_m = position.xz / 64.0;
    let advected = root_m - wind.zw;
    
    
    let broad = textureSampleLevel(foliage_wind_noise, foliage_wind_sampler,
        advected * 0.025, 0.0).r * 2.0 - 1.0;
    let detail_uv = advected * 0.075
        + float2(variation * 19.17, variation * 7.31)
        + position.y * float2(0.00017, 0.00011);
    let detail = textureSampleLevel(foliage_wind_noise, foliage_wind_sampler,
        detail_uv, 0.0).r * 2.0 - 1.0;
    
    
    
    let response = min(speed * 0.85, 1.4);
    let along = (0.5 + 1.8 * broad + 1.9 * detail) * response;
    let across = 0.75 * detail * response;
    let horizontal = direction * along + float2(-direction.y, direction.x) * across;
    return position + float3(horizontal.x, 0.25 * detail * response, horizontal.y);
}


float3 foliage_wind_position(float3 position, uint material_word, float4 wind) {
if (((material_word & MATERIAL_FLAG_FOLIAGE_WIND) == 0u)) { return position; }
    return foliage_noise_position(position, wind, 0.0);
}


uint surface_material_id(uint material_word) {
return (material_word & MATERIAL_SURFACE_KIND_MASK) >> MATERIAL_SURFACE_KIND_SHIFT;
}


bool is_authored_snow(uint material_word) {
return surface_material_id(material_word) == MATERIAL_SNOW_WORD;
}


bool ninja_snow_composite_mode() {
return surface_deformation.header.y == FOOTPRINT_MODE_NINJA_COMPOSITE;
}


float ninja_snow_weight(float3 position) {
let radius = surface_deformation.snowflow_params2.z;
    let distance_to_focus = distance(position.xz, surface_deformation.legacy_bounds.xy);
    return 1.0 - smoothstep(radius * 0.8, radius, distance_to_focus);
}


float3 ninja_snow_vertex_offset(float3 position, float3 normal) {
return float3(0.0);
}


float2 snowflow_uv(float2 world_xz) {
return frac(world_xz / surface_deformation.snowflow_params.z);
}


float snowflow_falloff(float2 world_xz) {
if ((surface_deformation.snowflow_header.y == 0u)) { return 0.0; }
    let centre = surface_deformation.snowflow_params.xy;
    let size = surface_deformation.snowflow_params.z;
    let d = abs(world_xz - centre) / (size * 0.5);
    return 1.0 - smoothstep(0.80, 0.96, max(d.x, d.y));
}


float4 snowflow_sample_uv(float2 uv) {
if ((surface_deformation.snowflow_header.x == 0u)) {
        return textureSampleLevel(snowflow_field_0, snowflow_field_sampler, uv, 0.0);
    }
    return textureSampleLevel(snowflow_field_1, snowflow_field_sampler, uv, 0.0);
}


float4 snowflow_sample(float2 world_xz) {
return snowflow_sample_uv(snowflow_uv(world_xz));
}


float snowflow_filtered_height(float2 world_xz) {
let w = snowflow_falloff(world_xz);
    if ((w <= 0.0)) { return 0.0; }
    let size = surface_deformation.snowflow_params.z;
    let spacing = surface_deformation.snowflow_params2.y;
    let base = snowflow_uv(world_xz);
    let r = spacing / size;
    var acc = 0.0;
    for (var j = -1; j <= 1; j++) {
        for (var i = -1; i <= 1; i++) {
            let wt = float((2 - abs(i)) * (2 - abs(j))) * (1.0 / 16.0);
            let s = snowflow_sample_uv(base + float2(float(i), float(j)) * r);
            acc += (s.g - s.r) * wt;
        }
    }
    return acc * w;
}


float3 snowflow_deformed_normal(float3 world_position, float3 base_normal) {
let w = snowflow_falloff(world_position.xz);
    if ((w <= 0.0)) { return normalize(base_normal); }
    let step = surface_deformation.snowflow_params.w * 2.0;
    let a = snowflow_sample(world_position.xz + float2(step,0.0));
    let b = snowflow_sample(world_position.xz - float2(step,0.0));
    let c = snowflow_sample(world_position.xz + float2(0.0,step));
    let d = snowflow_sample(world_position.xz - float2(0.0,step));
    let gx = ((a.g-a.r) - (b.g-b.r)) / (2.0*step) * w;
    let gz = ((c.g-c.r) - (d.g-d.r)) / (2.0*step) * w;
    
    
    return normalize(base_normal + float3(-gx, 0.0, -gz));
}


float4 deform_surface_deformation_vertex(float3 position, float3 normal, uint material_word, uint instance_index, bool allow_shell) {
if ((ninja_snow_composite_mode())) {
        return float4(position, 0.0);
    }
    if ((!allow_shell || instance_index == 0u ||
        !is_authored_snow(material_word) || normalize(normal).y <= 0.35)) {
        return float4(position, 0.0);
    }
    if ((surface_deformation.header.y == FOOTPRINT_MODE_NINJA && surface_deformation.snowflow_header.y != 0u)) {
        let n = normalize(normal);
        return float4(position + ninja_snow_vertex_offset(position, n) * ninja_snow_weight(position) + n * 0.025, 1.0);
    }
    if ((surface_deformation.header.y != FOOTPRINT_MODE_3D)) { return float4(position, 0.0); }
    let height = max(snowflow_filtered_height(position.xz), 0.0);
    return float4(position + normalize(normal) * (height + 0.025), 1.0);
}


float3 surface_deformation_vertex_normal(float3 position, float3 normal, uint material_word, uint instance_index, bool allow_shell) {
if ((!allow_shell || instance_index == 0u || surface_deformation.header.y != FOOTPRINT_MODE_3D ||
        !is_authored_snow(material_word) || normalize(normal).y <= 0.35)) {
        return normalize(normal);
    }
    return snowflow_deformed_normal(position, normal);
}


float star_nest_display_to_linear(float channel) {
if ((channel <= 0.04045)) {
        return channel / 12.92;
    }
    return pow((channel + 0.055) / 1.055, 2.4);
}


float4 experimental_star_nest_sky(float3 jka_direction) {
let eye = float3(
        camera.camera_pos_time.x,
        -camera.camera_pos_time.z,
        camera.camera_pos_time.y
    ) * 0.00012;
    let t = camera.camera_pos_time.w * 0.003;
    let origin = float3(1.0, 0.5, 0.5) + eye + float3(t * 2.0, t, -0.5);
    let direction = normalize(jka_direction);
    let tile = 0.85;
    let period = tile * 2.0;
    var distance = 0.1;
    var fade = 1.0;
    var radiance = float3(0.0);
    for (var step = 0u; step < 12u; step = step + 1u) {
        var djk_point = origin + distance * direction * 0.5;
        djk_point = abs(float3(tile) - (djk_point - floor(djk_point / period) * period));
        var previous_length = 0.0;
        var accumulated = 0.0;
        for (var i = 0u; i < 10u; i = i + 1u) {
            djk_point = abs(djk_point) / max(dot(djk_point, djk_point), 0.0001) - float3(0.53);
            let current_length = length(djk_point);
            accumulated += abs(current_length - previous_length);
            previous_length = current_length;
        }
        let dark = max(0.0, 0.3 - accumulated * accumulated * 0.001);
        if ((step > 6u)) {
            fade *= 1.0 - dark;
        }
        let contrast = accumulated * accumulated * accumulated;
        radiance += float3(fade);
        radiance += float3(distance, distance * distance,
            distance * distance * distance * distance) * contrast * 0.0015 * fade;
        fade *= 0.73;
        distance += 0.1;
    }
    radiance = lerp(float3(length(radiance)), radiance, 0.85);
    
    
    
    let display_rgb = clamp(radiance * 0.01, float3(0.0), float3(1.0));
    return float4(
        star_nest_display_to_linear(display_rgb.r),
        star_nest_display_to_linear(display_rgb.g),
        star_nest_display_to_linear(display_rgb.b),
        1.0
    );
}
