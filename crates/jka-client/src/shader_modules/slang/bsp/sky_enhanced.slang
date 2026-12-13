// WP01 full source candidate; sky_enhanced.wgsl
// WGSL column vectors represented as Slang rows. Compile with -matrix-layout-row-major.
// Only requested BSP entry points emitted; shared helpers retain original code.
#include "full_compat.slang"
#include "djk_shared/interface__Camera_b89b434d6011.slang"
#include "djk_shared/materials__Material_620f86f64d48.slang"
#include "djk_shared/lighting__PointLight_84e6ace4ea39.slang"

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
#include "djk_shared/interface__VertexIn_fb8c6b4c3b4d.slang"
#include "djk_shared/interface__VertexOut_a2adde2883a3.slang"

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
#include "djk_shared/interface__LegacyStampGpu_f977b4c43425.slang"

#ifndef DJK_ENABLE_PBR
#define DJK_ENABLE_PBR false
#endif
static const bool ENABLE_PBR = DJK_ENABLE_PBR;
#include "djk_shared/lighting__ENABLE_MAP_LIGHT_SIMULATION_4dccb629b616.slang"
static const bool ENABLE_LEGACY_DLIGHTS = DJK_ENABLE_LEGACY_DLIGHTS;

#ifndef DJK_ENABLE_VERTEX_DLIGHTS
#define DJK_ENABLE_VERTEX_DLIGHTS false
#endif
static const bool ENABLE_VERTEX_DLIGHTS = DJK_ENABLE_VERTEX_DLIGHTS;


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
#include "djk_shared/lighting__djk_length_dynamic_lights_da5736280a8d.slang"

[[vk::binding(12, 2)]] ConstantBuffer<VoxelProbeGiSettings> voxel_gi : register(b12, space2);
#include "djk_shared/lighting__djk_length_legacy_dlight_surface_masks_127a579a59fd.slang"
#include "djk_shared/helpers__declarations_200bb5a1fcc1.slang"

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
#include "djk_shared/helpers__declarations_cf6d62214218.slang"

static const uint FOOTPRINT_MODE_3D = 2u;

static const uint FOOTPRINT_MODE_NINJA = 3u;

static const uint FOOTPRINT_MODE_NINJA_COMPOSITE = 4u;

static const uint MATERIAL_SNOW_WORD = 14u;
#include "djk_shared/helpers__declarations_da6436bf6782.slang"

CoastalPresentation djk_coastal_record(uint k) { uint at = 16u + k*64u; CoastalPresentation r; r.previous=asfloat(coastal_surface.Load4(at)); r.current=asfloat(coastal_surface.Load4(at+16u)); r.slopes=asfloat(coastal_surface.Load4(at+32u)); r.accounting=asfloat(coastal_surface.Load4(at+48u)); return r; }
#include "djk_shared/bsp_material_value.slang"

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
#include "djk_shared/simulation__deform_surface_deformation_vertex_568254be9a83.slang"

float star_nest_display_to_linear(float channel);

float4 experimental_star_nest_sky(float3 jka_direction);
#include "djk_shared/bsp_tcmod_wave.slang"
#include "djk_shared/materials__material_flags_1a08c89bf4d5.slang"
#include "djk_shared/helpers__coastal_hash_ddc54b210aed.slang"
#include "djk_shared/lighting__world_specular_alpha_b2e8b21445e0.slang"
#include "djk_shared/water__wave_noise_5e083e0f1151.slang"


bool jk2_encoded_wave() {
return (camera.render_flags.y & 524288u) != 0u;
}
#include "djk_shared/water__rgb_wave_color_322b25ebbbdb.slang"
#include "djk_shared/water__apply_wave_gens_02ef0d43f4b2.slang"
#include "djk_shared/bsp_tcmods.slang"
#include "djk_shared/bsp_tcgen.slang"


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
#include "djk_shared/lighting__pbr_lightgrid_uvw_0af937b4b0ab.slang"
#include "djk_shared/lighting__sample_vertex_static_lightgrid_c15561c728f4.slang"
#include "djk_shared/bsp_light_attenuation_enhanced.slang"
#include "djk_shared/lighting__local_light_surface_scale_af2e13e688de.slang"
#include "djk_shared/lighting__transient_vertex_dlight_8ea9b4ca169e.slang"
#include "djk_shared/interface__baked_additive_vertex_gain_ef6f2f5b2dc5.slang"
#include "djk_shared/interface__world_vertex_0cc1d9be1576.slang"
#include "djk_shared/interface__sky_vertex_9ebae43a802e.slang"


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
#include "djk_shared/bsp_emitter_visibility.slang"


bool dynamic_light_debug_enabled() {
return (lighting_settings.feature_flags.z & 0x100u) != 0u;
}
#include "djk_shared/helpers__jk2_fast_encode_2b0052f16a96.slang"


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
#include "djk_shared/helpers__sky_box_direction_065d73294280.slang"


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
#include "djk_shared/simulation__foliage_noise_position_24eeabd9dec9.slang"
#include "djk_shared/materials__surface_material_id_240cf84f3f14.slang"


float3 ninja_snow_vertex_offset(float3 position, float3 normal) {
return float3(0.0);
}
#include "djk_shared/simulation__snowflow_uv_f22a6b55e35d.slang"
#include "djk_shared/simulation__snowflow_sample_d8f361beda5b.slang"
#include "djk_shared/helpers__star_nest_display_to_linear_608aedbc861f.slang"
