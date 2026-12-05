// WP01 full source candidate; fast_private.wgsl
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

struct VertexIn {
    [[vk::location(0)]] float3 position : TEXCOORD0;
    [[vk::location(1)]] float2 uv : TEXCOORD1;
    [[vk::location(2)]] float2 lightmap_uv : TEXCOORD2;
    [[vk::location(5)]] float3 normal : TEXCOORD5;
    [[vk::location(3)]] float4 color : TEXCOORD3;
    [[vk::location(4)]] float static_ao : TEXCOORD4;
};

struct VertexOut {
    float4 clip_position : SV_Position;
    [[vk::location(0)]] centroid float2 uv : TEXCOORD0;
    [[vk::location(1)]] centroid float2 lightmap_uv : TEXCOORD1;
    [[vk::location(2)]] float4 color : TEXCOORD2;
    [[vk::location(3)]] float4 sky_dir_ao : TEXCOORD3;
    [[vk::location(4)]] float3 world_position : TEXCOORD4;
    [[vk::location(5)]] float3 world_normal : TEXCOORD5;
    [[vk::location(6)]] nointerpolation uint shell_kind : TEXCOORD6;
    [[vk::location(7)]] float shell_coverage : TEXCOORD7;
};

struct AdditiveVertexOut {
    float4 clip_position : SV_Position;
    [[vk::location(0)]] centroid float2 uv : TEXCOORD0;
    [[vk::location(1)]] centroid float2 additive_uv1 : TEXCOORD1;
    [[vk::location(2)]] float4 color : TEXCOORD2;
    [[vk::location(3)]] centroid float2 additive_uv2 : TEXCOORD3;
    [[vk::location(4)]] float3 world_position : TEXCOORD4;
    [[vk::location(5)]] float3 world_normal : TEXCOORD5;
    [[vk::location(6)]] nointerpolation uint shell_kind : TEXCOORD6;
    [[vk::location(7)]] float shell_coverage : TEXCOORD7;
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

struct NinjaSnowShading {
    float3 color_scale;
    float3 normal;
    float roughness;
};

struct VanillaWakePlanes {
    float4 info;
    float4 planes[8];
};

struct NinjaSnowHumpy1Parallax {
    float2 offset;
    float intersection;
    float height_ratio;
    bool hit;
    bool valid;
};

struct NinjaSnowHumpy1Surface {
    float3 base_color;
    float3 emissive;
    float3 normal_raw;
    float roughness_raw;
    float specular;
    float opacity_raw;
    NinjaSnowHumpy1Parallax parallax;
    float pixel_depth_offset_cm;
    bool pixel_depth_offset_valid;
};

struct NinjaSnowHumpy1Inputs {
    float2 sim_uv;
    float2 sim_dx;
    float2 sim_dy;
    float2 tile1_uv;
    float2 tile1_dx;
    float2 tile1_dy;
    float2 tile2_uv;
    float2 tile2_dx;
    float2 tile2_dy;
    float3 world_position_cm;
    float3 world_dx_cm;
    float3 world_dy_cm;
    float3 camera_vector_ws;
    float3 camera_direction_ws;
    float3 vertex_normal_ws;
    float3 camera_parallax_basis;
    float3x3 world_to_tangent;
    float two_sided_sign;
    float inverse_density_on_alpha;
    float roughness_distance_fade;
    bool finite_sim_domain;
    bool sim_ready;
};

struct NinjaSnowMaterialProfile {
    float parallax_height;
    float parallax_max_steps;
    float parallax_tolerance;
    float tile2_gain;
    float tiles_power;
    float tiles_gain;
    float3 color_low;
    float3 color_high;
    float color_power;
    float normal_offset;
    float normal_intensity;
    float sim_normal_balance;
    float tile_normal_offset;
    float tile_normal_intensity;
    float tile_normal_mask_power;
    float fluid_roughness;
    float tile_roughness;
    float base_roughness;
    float emissive;
};

NinjaSnowShading djk_make_NinjaSnowShading(float3 v_color_scale, float3 v_normal, float v_roughness) { NinjaSnowShading r = (NinjaSnowShading)0; r.color_scale = v_color_scale; r.normal = v_normal; r.roughness = v_roughness; return r; }

NinjaSnowHumpy1Parallax djk_make_NinjaSnowHumpy1Parallax(float2 v_offset, float v_intersection, float v_height_ratio, bool v_hit, bool v_valid) { NinjaSnowHumpy1Parallax r = (NinjaSnowHumpy1Parallax)0; r.offset = v_offset; r.intersection = v_intersection; r.height_ratio = v_height_ratio; r.hit = v_hit; r.valid = v_valid; return r; }

NinjaSnowHumpy1Surface djk_make_NinjaSnowHumpy1Surface(float3 v_base_color, float3 v_emissive, float3 v_normal_raw, float v_roughness_raw, float v_specular, float v_opacity_raw, NinjaSnowHumpy1Parallax v_parallax, float v_pixel_depth_offset_cm, bool v_pixel_depth_offset_valid) { NinjaSnowHumpy1Surface r = (NinjaSnowHumpy1Surface)0; r.base_color = v_base_color; r.emissive = v_emissive; r.normal_raw = v_normal_raw; r.roughness_raw = v_roughness_raw; r.specular = v_specular; r.opacity_raw = v_opacity_raw; r.parallax = v_parallax; r.pixel_depth_offset_cm = v_pixel_depth_offset_cm; r.pixel_depth_offset_valid = v_pixel_depth_offset_valid; return r; }

NinjaSnowHumpy1Inputs djk_make_NinjaSnowHumpy1Inputs(float2 v_sim_uv, float2 v_sim_dx, float2 v_sim_dy, float2 v_tile1_uv, float2 v_tile1_dx, float2 v_tile1_dy, float2 v_tile2_uv, float2 v_tile2_dx, float2 v_tile2_dy, float3 v_world_position_cm, float3 v_world_dx_cm, float3 v_world_dy_cm, float3 v_camera_vector_ws, float3 v_camera_direction_ws, float3 v_vertex_normal_ws, float3 v_camera_parallax_basis, float3x3 v_world_to_tangent, float v_two_sided_sign, float v_inverse_density_on_alpha, float v_roughness_distance_fade, bool v_finite_sim_domain, bool v_sim_ready) { NinjaSnowHumpy1Inputs r = (NinjaSnowHumpy1Inputs)0; r.sim_uv = v_sim_uv; r.sim_dx = v_sim_dx; r.sim_dy = v_sim_dy; r.tile1_uv = v_tile1_uv; r.tile1_dx = v_tile1_dx; r.tile1_dy = v_tile1_dy; r.tile2_uv = v_tile2_uv; r.tile2_dx = v_tile2_dx; r.tile2_dy = v_tile2_dy; r.world_position_cm = v_world_position_cm; r.world_dx_cm = v_world_dx_cm; r.world_dy_cm = v_world_dy_cm; r.camera_vector_ws = v_camera_vector_ws; r.camera_direction_ws = v_camera_direction_ws; r.vertex_normal_ws = v_vertex_normal_ws; r.camera_parallax_basis = v_camera_parallax_basis; r.world_to_tangent = v_world_to_tangent; r.two_sided_sign = v_two_sided_sign; r.inverse_density_on_alpha = v_inverse_density_on_alpha; r.roughness_distance_fade = v_roughness_distance_fade; r.finite_sim_domain = v_finite_sim_domain; r.sim_ready = v_sim_ready; return r; }

[[vk::binding(0, 0)]] ConstantBuffer<Camera> camera : register(b0, space0);

[[vk::binding(0, 1)]] Texture2D<float4> base_texture : register(t0, space1);

[[vk::binding(1, 1)]] SamplerState base_sampler : register(s1, space1);

[[vk::binding(2, 1)]] Texture2D<float4> lightmap_texture : register(t2, space1);

[[vk::binding(3, 1)]] SamplerState lightmap_sampler : register(s3, space1);

[[vk::binding(4, 1)]] ConstantBuffer<Material> material : register(b4, space1);

[[vk::binding(5, 1)]] Texture2D<float4> sky_rt : register(t5, space1);

[[vk::binding(6, 1)]] Texture2D<float4> sky_bk : register(t6, space1);

[[vk::binding(11, 1)]] SamplerState sky_sampler : register(s11, space1);

[[vk::binding(32, 1)]] ConstantBuffer<Material> additive_stage1 : register(b32, space1);

[[vk::binding(33, 1)]] ConstantBuffer<Material> additive_stage2 : register(b33, space1);

[[vk::binding(24, 1)]] SamplerState additive_clamp_sampler : register(s24, space1);

[[vk::binding(31, 1)]] SamplerState additive_repeat_sampler : register(s31, space1);

static const uint CLASSIC_FULLBRIGHT = 1u;

static const uint CLASSIC_VERTEX_LIGHT = 2u;

static const uint CLASSIC_LIGHTMAP_ONLY = 4u;

#ifndef DJK_LEGACY_WORLD_ENCODED_BLEND
#define DJK_LEGACY_WORLD_ENCODED_BLEND false
#endif
static const bool LEGACY_WORLD_ENCODED_BLEND = DJK_LEGACY_WORLD_ENCODED_BLEND;

#ifndef DJK_JK2_LEGACY_COLOR
#define DJK_JK2_LEGACY_COLOR false
#endif
static const bool JK2_LEGACY_COLOR = DJK_JK2_LEGACY_COLOR;

static const uint MATERIAL_FLAG_RGB_VERTEX = 0x00000001u;

static const uint MATERIAL_FLAG_IMPLICIT_LIGHTMAP = 0x00000002u;

static const uint MATERIAL_FLAG_VERTEX_LIT = 0x00020000u;

static const uint MATERIAL_FLAG_RGB_ONE_MINUS_VERTEX = 0x00080000u;

static const uint MATERIAL_FLAG_ALPHA_VERTEX = 0x00100000u;

static const uint MATERIAL_FLAG_ALPHA_ONE_MINUS_VERTEX = 0x00200000u;

static const uint MATERIAL_FLAG_EXPLICIT_LIGHTMAP = 0x00800000u;

static const uint MATERIAL_FLAG_HAS_LIGHTMAP = 0x01000000u;

static const uint MATERIAL_FLAG_OPAQUE_STAGE = 0x02000000u;

static const uint MATERIAL_FLAG_RGB_WAVE = 0x08000000u;

static const uint MATERIAL_FLAG_ALPHA_WAVE = 0x10000000u;

static const uint MATERIAL_FLAG_LEGACY_SRGB = 0x20000000u;

static const uint MATERIAL_FLAG_MASK_TEXTURE_ALPHA = 0x40000000u;

static const uint MATERIAL_SURFACE_KIND_MASK = 0x00001f00u;

static const uint MATERIAL_FLAG_GLASS = 0x00020000u;

static const uint MATERIAL_FLAG_FOLIAGE_WIND = 0x00040000u;

static const uint MATERIAL_FLAG_BAKED_ADDITIVE = 0x00080000u;

static const uint MATERIAL_FLAG_ADDITIVE_ONE = 0x00200000u;

static const uint MATERIAL_FLAG_ADDITIVE_CLAMP = 0x01000000u;

static const uint MATERIAL_FLAG_REVERSE_LIGHTMAP_DIFFUSE = 0x02000000u;

static const uint MATERIAL_FLAG_VANILLA_WATER_WAKE = 0x04000000u;

static const uint MATERIAL_FLAG_LEGACY_CONSTANT_TINT = 0x08000000u;

static const uint MATERIAL_FLAG_ENCODED_MODULATION = 0x10000000u;

static const uint MATERIAL_SURFACE_KIND_SHIFT = 8u;

[[vk::binding(1, 0)]] Texture2D<float4> foliage_wind_noise : register(t1, space0);

[[vk::binding(2, 0)]] SamplerState foliage_wind_sampler : register(s2, space0);

static const uint MAX_SURFACE_DEFORMATION_STAMPS = 32u;

static const uint FOOTPRINT_MODE_2D = 1u;

static const uint FOOTPRINT_MODE_3D = 2u;

static const uint FOOTPRINT_MODE_NINJA = 3u;

static const uint FOOTPRINT_MODE_NINJA_COMPOSITE = 4u;

static const uint MATERIAL_SNOW_WORD = 14u;

static const float JKA_MARK_RADIUS = 6.0;

[[vk::binding(21, 1)]] ConstantBuffer<SurfaceDeformationUniform> surface_deformation : register(b21, space1);

[[vk::binding(22, 1)]] Texture2D<float4> stock_footstep_l : register(t22, space1);

[[vk::binding(23, 1)]] Texture2D<float4> stock_footstep_r : register(t23, space1);

#define stock_footstep_sampler additive_clamp_sampler

[[vk::binding(25, 1)]] Texture2D<float4> snowflow_field_0 : register(t25, space1);

[[vk::binding(26, 1)]] Texture2D<float4> snowflow_field_1 : register(t26, space1);

[[vk::binding(27, 1)]] SamplerState snowflow_field_sampler : register(s27, space1);

[[vk::binding(3, 0)]] Texture2DArray<float4> vanilla_wake_atlas : register(t3, space0);

[[vk::binding(4, 0)]] ConstantBuffer<VanillaWakePlanes> vanilla_wake_planes : register(b4, space0);

static const NinjaSnowMaterialProfile NINJA_SNOW_HUMPY1 = {
    0.0018, 64.0, 0.99, 1.0, 0.4, 1.2,
    float3(0.351104, 0.411240, 0.552557), float3(0.499378, 0.561585, 0.708333), 1.0,
    0.0005, 3.0, 1.0, 0.01, 1.0, 4.0, 1.6, 0.6, 0.3, 0.1
};

static const NinjaSnowMaterialProfile NINJA_SNOW_COMPOSITE = {
    0.003, 32.0, 1.0, 0.3, 1.0, 1.0,
    float3(0.347954, 0.487595, 0.661458), float3(0.330083, 0.578744, 0.708333), 0.5,
    0.0006, 6.0, 2.0, 0.02, 4.0, 2.0, 2.0, 0.7, 0.0, 0.14
};

Material djk_value_material() { Material m; m.header = material.header; m.vector_s = material.vector_s; m.vector_t = material.vector_t; m.mods[0] = material.mods[0]; m.mods[1] = material.mods[1]; m.mods[2] = material.mods[2]; m.mods[3] = material.mods[3]; m.mods[4] = material.mods[4]; m.mods[5] = material.mods[5]; m.mods[6] = material.mods[6]; m.mods[7] = material.mods[7]; m.color = material.color; m.params = material.params; m.pbr_params0 = material.pbr_params0; m.pbr_params1 = material.pbr_params1; m.reflection_probe = material.reflection_probe; m.planar_plane = material.planar_plane; m.wave_rgb = material.wave_rgb; m.wave_alpha = material.wave_alpha; m.wave_funcs = material.wave_funcs; m.ocean_color = material.ocean_color; m.ocean_material = material.ocean_material; m.ocean_waves = material.ocean_waves; m.ocean_blend_color = material.ocean_blend_color; m.deform_move_vector = material.deform_move_vector; m.deform_move_wave = material.deform_move_wave; return m; }

Material djk_value_additive_stage1() { Material m; m.header = additive_stage1.header; m.vector_s = additive_stage1.vector_s; m.vector_t = additive_stage1.vector_t; m.mods[0] = additive_stage1.mods[0]; m.mods[1] = additive_stage1.mods[1]; m.mods[2] = additive_stage1.mods[2]; m.mods[3] = additive_stage1.mods[3]; m.mods[4] = additive_stage1.mods[4]; m.mods[5] = additive_stage1.mods[5]; m.mods[6] = additive_stage1.mods[6]; m.mods[7] = additive_stage1.mods[7]; m.color = additive_stage1.color; m.params = additive_stage1.params; m.pbr_params0 = additive_stage1.pbr_params0; m.pbr_params1 = additive_stage1.pbr_params1; m.reflection_probe = additive_stage1.reflection_probe; m.planar_plane = additive_stage1.planar_plane; m.wave_rgb = additive_stage1.wave_rgb; m.wave_alpha = additive_stage1.wave_alpha; m.wave_funcs = additive_stage1.wave_funcs; m.ocean_color = additive_stage1.ocean_color; m.ocean_material = additive_stage1.ocean_material; m.ocean_waves = additive_stage1.ocean_waves; m.ocean_blend_color = additive_stage1.ocean_blend_color; m.deform_move_vector = additive_stage1.deform_move_vector; m.deform_move_wave = additive_stage1.deform_move_wave; return m; }

Material djk_value_additive_stage2() { Material m; m.header = additive_stage2.header; m.vector_s = additive_stage2.vector_s; m.vector_t = additive_stage2.vector_t; m.mods[0] = additive_stage2.mods[0]; m.mods[1] = additive_stage2.mods[1]; m.mods[2] = additive_stage2.mods[2]; m.mods[3] = additive_stage2.mods[3]; m.mods[4] = additive_stage2.mods[4]; m.mods[5] = additive_stage2.mods[5]; m.mods[6] = additive_stage2.mods[6]; m.mods[7] = additive_stage2.mods[7]; m.color = additive_stage2.color; m.params = additive_stage2.params; m.pbr_params0 = additive_stage2.pbr_params0; m.pbr_params1 = additive_stage2.pbr_params1; m.reflection_probe = additive_stage2.reflection_probe; m.planar_plane = additive_stage2.planar_plane; m.wave_rgb = additive_stage2.wave_rgb; m.wave_alpha = additive_stage2.wave_alpha; m.wave_funcs = additive_stage2.wave_funcs; m.ocean_color = additive_stage2.ocean_color; m.ocean_material = additive_stage2.ocean_material; m.ocean_waves = additive_stage2.ocean_waves; m.ocean_blend_color = additive_stage2.ocean_blend_color; m.deform_move_vector = additive_stage2.deform_move_vector; m.deform_move_wave = additive_stage2.deform_move_wave; return m; }

float tc_stretch_wave(uint kind, float phase);

float wave_noise(float t);

float wave_value(uint func, float4 p, float time);

float rgb_wave_glow(uint func, float4 p, float time);

bool jk2_encoded_wave();

float rgb_wave_color(uint func, float4 p, float time);

float shader_stage_time();

float4 apply_wave_gens(float4 color);

float2 apply_tc_mods(float2 base_uv, float3 world_pos);

float2 generated_uv(VertexIn input);

float4 baked_additive_vertex_gain(float4 color, float packed_rgb);

VertexOut fast_world_vertex(VertexIn input, uint instance_index);

VertexIn autosprite_input(VertexIn original);

float3 billboard_oct_decode(float2 e);

VertexIn autosprite2_input(VertexIn original);

VertexIn moved_shader_input(VertexIn original);

float4 legacy_additive_source(float4 source, float waveform, bool has_wave);

float4 encoded_world_output(float4 color);

float4 legacy_rgb_output(float4 color);

bool uses_legacy_constant_tint(uint flags_w);

float4 legacy_constant_sample(float4 texel, float3 rgb, bool encoded_tint);

bool encoded_modulation_stage();

float4 legacy_encoded_modulate(float4 encoded_texel, float4 stage);

float4 base_texel_linear(float4 texel);

float3 legacy_rgb_encode(float3 value);

float3 legacy_rgb_decode(float3 value);

float3 jk2_fast_encode(float3 djk_linear);

float3 jk2_fast_decode(float3 encoded);

float3 implicit_lightmap_rgb(float3 diffuse, float3 lightmap);

float4 classic_three_stage_rgb(VertexOut input);

float additive_time(Material m);

float2 additive_transform_uv(float2 raw, Material m);

float2 additive_untransform_uv(float2 modified, Material m);

AdditiveVertexOut additive_vertex_output(VertexOut base, uint count);

float4 additive_stage_tint(Material m, float4 vertex_color, bool encoded_tint);

float4 additive_weighted_sample(float4 texel, Material m, float4 vertex_color, bool texel_encoded);

float4 additive_fused_contributions(AdditiveVertexOut input, uint count);

float4 competitive_one_stage_lit(VertexOut input, uint classic);

float3 foliage_noise_position(float3 position, float4 wind, float variation);

float3 foliage_wind_position(float3 position, uint material_word, float4 wind);

uint surface_material_id(uint material_word);

bool is_authored_snow(uint material_word);

bool ninja_snow_composite_mode();

float ninja_snow_weight(float3 position);

bool ninja_snow_receiver_active(uint shell_kind, uint material_word, uint tc_gen, uint flags);

float4 ninja_snow_apply_albedo(float4 base, NinjaSnowShading snow);

bool xz_inside_bounds(float2 position, float4 bounds);

float3x3 footprint_basis(LegacyStampGpu stamp);

float4 sample_stock_footprint(uint kind, float2 uv);

float4 shade_stock_2d_footprints(float3 world_position, float4 color);

float2 snowflow_uv(float2 world_xz);

float snowflow_falloff(float2 world_xz);

float4 snowflow_sample_uv(float2 uv);

float4 snowflow_sample(float2 world_xz);

float snowflow_hash21(float2 p);

float2 snowflow_grad2(float2 i);

float snowflow_noise2(float2 p);

float snowflow_filtered_height(float2 world_xz);

float3 snowflow_deformed_normal(float3 world_position, float3 base_normal);

float4 deform_surface_deformation_vertex(float3 position, float3 normal, uint material_word, uint instance_index, bool allow_shell);

float3 surface_deformation_vertex_normal(float3 position, float3 normal, uint material_word, uint instance_index, bool allow_shell);

bool surface_deformation_should_discard(float3 world_position, uint material_word, float3 world_normal, uint shell_kind, float shell_coverage, float2 pixel_position, bool allow_shell);

float4 shade_snowflow_state(float3 world_position, float4 color);

float4 shade_surface_deformation(float3 world_position, float3 world_normal, uint material_word, uint tc_gen, uint shell_kind, float shell_darkness, float4 color);

float2 vanilla_wake_slope(float3 position, uint flags_w, uint flags_z, uint tcgen);

float2 vanilla_wake_uv(float2 uv, float2 slope);

float4 ninja_snow_humpy1_tile_uvs(float2 world_xy_cm);

float3 ninja_snow_humpy1_wpo_cm(Texture2D<float4> tile1, SamplerState tile1_sampler, float2 tile_uv, float3 vertex_normal_ws);

float ninja_snow_density_channel(float4 sampled, float inverse_density_on_alpha);

float ninja_snow_sim_density(Texture2D<float4> tex, SamplerState samp, float2 uv, float2 dx, float2 dy, NinjaSnowHumpy1Inputs p);

NinjaSnowHumpy1Parallax ninja_snow_humpy1_parallax(Texture2D<float4> sim, SamplerState sim_sampler, NinjaSnowHumpy1Inputs p, float tile1_density, NinjaSnowMaterialProfile profile);

float3 ninja_snow_height_normal(Texture2D<float4> tex, SamplerState tex_sampler, float2 uv, float2 dx, float2 dy, float distance, float intensity, float inverse_density_on_alpha);

NinjaSnowHumpy1Surface ninja_snow_surface_shade(Texture2D<float4> sim, SamplerState sim_sampler, Texture2D<float4> tile1, SamplerState tile1_sampler, Texture2D<float4> tile2, SamplerState tile2_sampler, Texture2D<float4> roughness, SamplerState roughness_sampler, NinjaSnowHumpy1Inputs p, NinjaSnowMaterialProfile profile);

float4 ninja_snow_composite_tile_uvs(float2 world_xy_cm);

float ninja_snow_composite_snow_weight(float3 vertex_normal_ws);

float3 ninja_snow_composite_wpo_cm(Texture2D<float4> tile1, SamplerState tile1_sampler, float2 tile_uv, float3 vertex_normal_ws);

NinjaSnowHumpy1Surface ninja_snow_composite_material(NinjaSnowHumpy1Surface surface, float3 vertex_normal_ws);

float3 ninja_snow_ue(float3 v);

float3 ninja_snow_jka(float3 v);

float3 ninja_snow_vertex_offset(float3 position, float3 normal);

NinjaSnowShading ninja_snow_material(float3 position, float3 normal, float3 eye, float3 direction);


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
    if (((material.header.z & MATERIAL_FLAG_RGB_WAVE) != 0u)) {
        let g = rgb_wave_color(material.wave_funcs.x, material.wave_rgb, time);
        djk_out = float4(float3(g), djk_out.a);
    }
    if (((material.header.z & MATERIAL_FLAG_ALPHA_WAVE) != 0u)) {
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
    if ((material.header.x == 1u)) {
        uv = input.lightmap_uv;
    }
    if ((material.header.x == 2u)) {
        uv = float2(
            dot(input.position, material.vector_s.xyz),
            dot(input.position, material.vector_t.xyz)
        );
    }
    if ((material.header.x == 3u)) {
        
        
        
        let n = normalize(input.normal);
        let view = normalize(camera.camera_pos_time.xyz - input.position);
        let reflected = reflect(-view, n);
        
        
        uv = float2(0.5 - reflected.z * 0.5, 0.5 - reflected.y * 0.5);
    }

    return apply_tc_mods(uv, input.position);
}


float4 baked_additive_vertex_gain(float4 color, float packed_rgb) {
let packed = uint(round(packed_rgb));
    let authored = float3(float((packed >> 16u) & 255u),
        float((packed >> 8u) & 255u), float(packed & 255u)) / 255.0;
    
    
    
    
    let gain = color.rgb / max(authored, float3(1.0 / 255.0));
    return float4(clamp(gain, float3(0.0), float3(1.0)), color.a);
}


VertexOut fast_world_vertex(VertexIn input, uint instance_index) {
VertexOut output = (VertexOut)0;
    let deformation = deform_surface_deformation_vertex(
        input.position,
        input.normal,
        material.header.w,
        instance_index,
        true
    );
    let world_position = foliage_wind_position(deformation.xyz, material.header.w, camera.foliage_wind);
    output.clip_position = mul(float4(world_position, 1.0), camera.view_proj);
    output.uv = generated_uv(input);
    output.lightmap_uv = input.lightmap_uv;
    output.color = input.color;
    if (((material.header.w & MATERIAL_FLAG_BAKED_ADDITIVE) != 0u)) {
        output.color = baked_additive_vertex_gain(input.color, input.lightmap_uv.x);
    }
    
    
    
    let cached_static_ao = djk_select(1.0, input.static_ao, (camera.render_flags.y & 1u) != 0u);
    output.sky_dir_ao = float4(world_position - camera.camera_pos_time.xyz, cached_static_ao);
    output.world_position = world_position;
    output.world_normal = surface_deformation_vertex_normal(
        input.position, input.normal, material.header.w, instance_index, true
    );
    
    
    
    
    let shell_kind = djk_select(0u, 1u, instance_index != 0u);
    output.shell_kind = shell_kind | (camera.render_flags.z << 1u);
    output.shell_coverage = deformation.w;
    return output;
}


VertexIn autosprite_input(VertexIn original) {
var input = original;
    if ((original.normal.z == -1337.0)) {
        let right = normalize(float3(
            camera.unjittered_view_proj[0].x,
            camera.unjittered_view_proj[1].x,
            camera.unjittered_view_proj[2].x));
        let up = normalize(float3(
            camera.unjittered_view_proj[0].y,
            camera.unjittered_view_proj[1].y,
            camera.unjittered_view_proj[2].y));
        input.position = original.position + right * original.normal.x + up * original.normal.y;
        input.normal = -normalize(camera.camera_forward.xyz);
    }
    return input;
}


float3 billboard_oct_decode(float2 e) {
var n = float3(e, 1.0 - abs(e.x) - abs(e.y));
    if ((n.z < 0.0)) {
        n.x = (1.0 - abs(e.y)) * djk_select(-1.0, 1.0, e.x >= 0.0);
        n.y = (1.0 - abs(e.x)) * djk_select(-1.0, 1.0, e.y >= 0.0);
    }
    return normalize(n);
}


VertexIn autosprite2_input(VertexIn original) {
var input = original;
    var major = original.normal;
    var half_width = original.lightmap_uv.x;
    var prepared = original.lightmap_uv.y == -1337.0;
    
    
    if ((!prepared && original.normal.z > 2048.0)) {
        major = billboard_oct_decode(original.normal.xy);
        half_width = original.normal.z - 8192.0;
        prepared = true;
    }
    if ((prepared)) {
        let minor = cross(major, camera.camera_forward.xyz);
        let length_sq = dot(minor, minor);
        if ((length_sq > 0.000001)) {
            input.position = original.position + minor * (half_width * rsqrt(length_sq));
            input.normal = normalize(cross(major, minor));
        } else {
            input.normal = normalize(major);
        }
    }
    return input;
}


[shader("vertex")]
VertexOut vs_autosprite(VertexIn input, uint instance_index : SV_InstanceID) {
return fast_world_vertex(autosprite_input(input), instance_index);
}


[shader("vertex")]
VertexOut vs_autosprite2(VertexIn input, uint instance_index : SV_InstanceID) {
return fast_world_vertex(autosprite2_input(input), instance_index);
}


VertexIn moved_shader_input(VertexIn original) {
var input = original;
    let scale = wave_value(material.wave_funcs.z, material.deform_move_wave, shader_stage_time());
    input.position += material.deform_move_vector.xyz * scale;
    return input;
}


[shader("vertex")]
VertexOut vs_move(VertexIn input, uint instance_index : SV_InstanceID) {
return fast_world_vertex(moved_shader_input(input), instance_index);
}


[shader("vertex")]
VertexOut vs_move_legacy(VertexIn input, [[vk::location(6)]] uint legacy_dlight_surface_id : TEXCOORD6, uint instance_index : SV_InstanceID) {
return fast_world_vertex(moved_shader_input(input), instance_index);
}


[shader("vertex")]
VertexOut vs_main(VertexIn input, uint instance_index : SV_InstanceID) {
return fast_world_vertex(input, instance_index);
}


float4 legacy_additive_source(float4 source, float waveform, bool has_wave) {
if ((!has_wave)) {
        return source;
    }
    if ((waveform <= 0.0)) {
        return float4(float3(0.0), source.a);
    }
    
    
    
    let texel_linear = max(source.rgb / waveform, float3(0.0));
    let vertex_wave_byte = round(clamp(waveform, 0.0, 1.0) * 255.0) / 255.0;
    return float4(legacy_rgb_decode(legacy_rgb_encode(texel_linear) * vertex_wave_byte), source.a);
}


float4 encoded_world_output(float4 color) {
if ((LEGACY_WORLD_ENCODED_BLEND)) {
        return float4(legacy_rgb_encode(color.rgb), color.a);
    }
    return color;
}


float4 legacy_rgb_output(float4 color) {
if (((material.header.z & MATERIAL_FLAG_LEGACY_SRGB) != 0u && !encoded_modulation_stage())) {
        let has_wave = (material.header.z & MATERIAL_FLAG_RGB_WAVE) != 0u && !jk2_encoded_wave();
        var wave = 1.0;
        if ((has_wave)) {
            wave = rgb_wave_glow(material.wave_funcs.x, material.wave_rgb, shader_stage_time());
        }
        let source = legacy_additive_source(color, wave, has_wave);
        if ((LEGACY_WORLD_ENCODED_BLEND)) {
            return float4(legacy_rgb_encode(source.rgb), source.a);
        }
        return source;
    }
    return encoded_world_output(color);
}


bool uses_legacy_constant_tint(uint flags_w) {
return LEGACY_WORLD_ENCODED_BLEND && !JK2_LEGACY_COLOR
        && (flags_w & MATERIAL_FLAG_LEGACY_CONSTANT_TINT) != 0u;
}


float4 legacy_constant_sample(float4 texel, float3 rgb, bool encoded_tint) {
if ((encoded_tint)) {
        let tint = floor(clamp(rgb, float3(0.0), float3(1.0)) * 255.0) / 255.0;
        return float4(legacy_rgb_decode(legacy_rgb_encode(texel.rgb) * tint), texel.a);
    }
    return texel;
}


bool encoded_modulation_stage() {
return (material.header.w & MATERIAL_FLAG_ENCODED_MODULATION) != 0u;
}


float4 legacy_encoded_modulate(float4 encoded_texel, float4 stage) {
let rgb = encoded_texel.rgb * clamp(stage.rgb, float3(0.0), float3(1.0));
    return float4(legacy_rgb_decode(rgb), encoded_texel.a * stage.a);
}


float4 base_texel_linear(float4 texel) {
if ((encoded_modulation_stage())) {
        return float4(legacy_rgb_decode(texel.rgb), texel.a);
    }
    return texel;
}


float3 legacy_rgb_encode(float3 value) {
let v = max(value, float3(0.0));
    return djk_select(1.055 * pow(v, float3(1.0 / 2.4)) - float3(0.055),
                  12.92 * v, v <= float3(0.0031308));
}


float3 legacy_rgb_decode(float3 value) {
let v = max(value, float3(0.0));
    return djk_select(pow((v + float3(0.055)) / 1.055, float3(2.4)),
                  v / 12.92, v <= float3(0.04045));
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


float3 implicit_lightmap_rgb(float3 diffuse, float3 lightmap) {
if ((JK2_LEGACY_COLOR)) {
        return jk2_fast_decode(jk2_fast_encode(diffuse) * jk2_fast_encode(lightmap));
    }
    return diffuse * lightmap;
}


float4 classic_three_stage_rgb(VertexOut input) {
let wake_uv = vanilla_wake_uv(input.uv, vanilla_wake_slope(input.world_position, material.header.w, material.header.z, material.header.x));
    
    var diffuse = textureSample(base_texture, base_sampler, wake_uv).rgb;
    if ((ninja_snow_composite_mode() && ((input.shell_kind >> 1u) & CLASSIC_LIGHTMAP_ONLY) == 0u &&
        ninja_snow_receiver_active(input.shell_kind & 1u, material.header.w, material.header.x, material.header.z))) {
        let snow = ninja_snow_material(input.world_position, input.world_normal, camera.camera_pos_time.xyz, camera.camera_forward.xyz);
        diffuse *= snow.color_scale;
    }
    let lightmap = textureSample(lightmap_texture, lightmap_sampler, input.lightmap_uv).rgb;
    let overlay_sample = textureSample(sky_rt, sky_sampler, wake_uv);
    
    let vertex_alpha = clamp(input.color.a * overlay_sample.a, 0.0, 1.0);
    let encoded = lerp(
        legacy_rgb_encode(diffuse) * legacy_rgb_encode(lightmap),
        legacy_rgb_encode(overlay_sample.rgb), vertex_alpha);
    return float4(legacy_rgb_decode(encoded), 1.0);
}


[shader("fragment")]
float4 fs_legacy_srgb_three_stage(VertexOut input) : SV_Target0 {
if (((camera.render_flags.y & (1u << 23u)) != 0u)) {
        return competitive_one_stage_lit(input, input.shell_kind >> 1u);
    }
    let shell_kind = input.shell_kind & 1u;
    if ((surface_deformation_should_discard(input.world_position, material.header.w,
        input.world_normal, shell_kind, input.shell_coverage, input.clip_position.xy, true))) {
        discard;
    }
    return encoded_world_output(classic_three_stage_rgb(input));
}


float additive_time(Material m) {
let elapsed = camera.camera_pos_time.w - m.params.w;
    return djk_select(elapsed, min(elapsed, m.vector_t.w), m.vector_t.w > 0.0);
}


float2 additive_transform_uv(float2 raw, Material m) {
var uv = raw;
    let time = additive_time(m);
    for (var i = 0u; i < 4u; i = i + 1u) {
        if ((i >= m.header.y)) { break; }
        let a = m.mods[i * 2u];
        let b = m.mods[i * 2u + 1u];
        let kind = uint(a.x + 0.5);
        if ((kind == 1u)) {
            let scroll = a.yz * time;
            uv += scroll - floor(scroll);
        } else if ((kind == 2u)) {
            uv *= a.yz;
        } else if ((kind == 3u)) {
            let radians = -a.y * time * 0.017453292519943295;
            let c = cos(radians);
            let sn = sin(radians);
            let p = uv - float2(0.5);
            uv = float2(p.x * c - p.y * sn, p.x * sn + p.y * c) + float2(0.5);
        } else if ((kind == 4u)) {
            uv = float2(uv.x * a.y + uv.y * a.z + a.w,
                           uv.x * b.x + uv.y * b.y + b.z);
        }
    }
    return uv;
}


float2 additive_untransform_uv(float2 modified, Material m) {
var uv = modified;
    let time = additive_time(m);
    for (var j = 0u; j < 4u; j = j + 1u) {
        if ((j >= m.header.y)) { break; }
        let i = m.header.y - 1u - j;
        let a = m.mods[i * 2u];
        let b = m.mods[i * 2u + 1u];
        let kind = uint(a.x + 0.5);
        if ((kind == 1u)) {
            let scroll = a.yz * time;
            uv -= scroll - floor(scroll);
        } else if ((kind == 2u)) {
            uv /= a.yz;
        } else if ((kind == 3u)) {
            let radians = a.y * time * 0.017453292519943295;
            let c = cos(radians);
            let sn = sin(radians);
            let p = uv - float2(0.5);
            uv = float2(p.x * c - p.y * sn, p.x * sn + p.y * c) + float2(0.5);
        } else if ((kind == 4u)) {
            let determinant = a.y * b.y - a.z * b.x;
            let p = uv - float2(a.w, b.z);
            uv = float2((p.x * b.y - p.y * a.z) / determinant,
                           (p.y * a.y - p.x * b.x) / determinant);
        }
    }
    return uv;
}


AdditiveVertexOut additive_vertex_output(VertexOut base, uint count) {
AdditiveVertexOut djk_out = (AdditiveVertexOut)0;
    djk_out.clip_position = base.clip_position;
    djk_out.uv = base.uv;
    djk_out.color = base.color;
    djk_out.world_position = base.world_position;
    djk_out.world_normal = base.world_normal;
    djk_out.shell_kind = base.shell_kind;
    djk_out.shell_coverage = base.shell_coverage;
    let raw_uv = additive_untransform_uv(base.uv, djk_value_material());
    djk_out.additive_uv1 = additive_transform_uv(raw_uv, djk_value_additive_stage1());
    djk_out.additive_uv2 = float2(0.0);
    if ((count == 3u)) {
        djk_out.additive_uv2 = additive_transform_uv(raw_uv, djk_value_additive_stage2());
    }
    return djk_out;
}


[shader("vertex")]
AdditiveVertexOut vs_additive_fused2(VertexIn input, uint instance_index : SV_InstanceID) {
return additive_vertex_output(fast_world_vertex(input, instance_index), 2u);
}


[shader("vertex")]
AdditiveVertexOut vs_additive_fused3(VertexIn input, uint instance_index : SV_InstanceID) {
return additive_vertex_output(fast_world_vertex(input, instance_index), 3u);
}


float4 additive_stage_tint(Material m, float4 vertex_color, bool encoded_tint) {
var color = float4(djk_select(m.color.rgb, float3(1.0), encoded_tint), m.color.a);
    if (((m.header.z & MATERIAL_FLAG_RGB_VERTEX) != 0u)) {
        color = float4(color.rgb * vertex_color.rgb, color.a);
    } else if (((m.header.z & MATERIAL_FLAG_RGB_ONE_MINUS_VERTEX) != 0u)) {
        color = float4(color.rgb * (float3(1.0) - vertex_color.rgb), color.a);
    }
    if (((m.header.z & MATERIAL_FLAG_ALPHA_VERTEX) != 0u)) {
        color.a *= vertex_color.a;
    } else if (((m.header.z & MATERIAL_FLAG_ALPHA_ONE_MINUS_VERTEX) != 0u)) {
        color.a *= (1.0 - vertex_color.a);
    }
    if (((m.header.z & MATERIAL_FLAG_RGB_WAVE) != 0u)) {
        let wave = rgb_wave_color(m.wave_funcs.x, m.wave_rgb, additive_time(m));
        color = float4(float3(wave), color.a);
    }
    if (((m.header.z & MATERIAL_FLAG_ALPHA_WAVE) != 0u)) {
        color.a = clamp(wave_value(m.wave_funcs.y, m.wave_alpha, additive_time(m)), 0.0, 1.0);
    }
    if (((m.header.w & MATERIAL_FLAG_BAKED_ADDITIVE) != 0u)) { color = float4(color.rgb * vertex_color.rgb, color.a); }
    return color;
}


float4 additive_weighted_sample(float4 texel, Material m, float4 vertex_color, bool texel_encoded) {
float4 djk_sample = (float4)0;
    if (((m.header.w & MATERIAL_FLAG_ENCODED_MODULATION) != 0u)) {
        
        var encoded = texel.rgb;
        if ((!texel_encoded)) { encoded = legacy_rgb_encode(texel.rgb); }
        let tint = additive_stage_tint(m, vertex_color, false);
        djk_sample = float4(encoded * clamp(tint.rgb, float3(0.0), float3(1.0)), texel.a * tint.a);
        if ((!LEGACY_WORLD_ENCODED_BLEND)) { djk_sample = float4(legacy_rgb_decode(djk_sample.rgb), djk_sample.a); }
    } else {
    var linear_texel = texel;
    if ((texel_encoded)) { linear_texel = float4(legacy_rgb_decode(texel.rgb), texel.a); }
    let encoded_tint = uses_legacy_constant_tint(m.header.w);
    djk_sample = legacy_constant_sample(linear_texel, m.color.rgb, encoded_tint) * additive_stage_tint(m, vertex_color, encoded_tint);
    if (((m.header.z & MATERIAL_FLAG_LEGACY_SRGB) != 0u)) {
        let has_wave = (m.header.z & MATERIAL_FLAG_RGB_WAVE) != 0u && !jk2_encoded_wave();
        var wave = 1.0;
        if ((has_wave)) {
            wave = rgb_wave_glow(m.wave_funcs.x, m.wave_rgb, additive_time(m));
        }
        djk_sample = legacy_additive_source(djk_sample, wave, has_wave);
    }
    
    if ((LEGACY_WORLD_ENCODED_BLEND)) {
        djk_sample = float4(legacy_rgb_encode(djk_sample.rgb), djk_sample.a);
    }
    }
    
    
    
    
    let weight = djk_select(djk_sample.a, 1.0, (m.header.w & MATERIAL_FLAG_ADDITIVE_ONE) != 0u);
    return float4(djk_sample.rgb * weight, djk_sample.a * weight);
}


float4 additive_fused_contributions(AdditiveVertexOut input, uint count) {
let base = textureSample(base_texture, base_sampler, vanilla_wake_uv(input.uv, vanilla_wake_slope(input.world_position, material.header.w, material.header.z, material.header.x)));
    var total = additive_weighted_sample(base, djk_value_material(), input.color, encoded_modulation_stage());
    
    
    
    
    let uv1 = vanilla_wake_uv(input.additive_uv1, vanilla_wake_slope(input.world_position, additive_stage1.header.w, additive_stage1.header.z, additive_stage1.header.x));
    if (((additive_stage1.header.w & MATERIAL_FLAG_ADDITIVE_CLAMP) != 0u)) {
        total += additive_weighted_sample(textureSample(sky_rt, additive_clamp_sampler, uv1), djk_value_additive_stage1(), input.color, false);
    } else {
        total += additive_weighted_sample(textureSample(sky_rt, additive_repeat_sampler, uv1), djk_value_additive_stage1(), input.color, false);
    }
    if ((count >= 3u)) {
        let uv2 = vanilla_wake_uv(input.additive_uv2, vanilla_wake_slope(input.world_position, additive_stage2.header.w, additive_stage2.header.z, additive_stage2.header.x));
        if (((additive_stage2.header.w & MATERIAL_FLAG_ADDITIVE_CLAMP) != 0u)) {
            total += additive_weighted_sample(textureSample(sky_bk, additive_clamp_sampler, uv2), djk_value_additive_stage2(), input.color, false);
        } else {
            total += additive_weighted_sample(textureSample(sky_bk, additive_repeat_sampler, uv2), djk_value_additive_stage2(), input.color, false);
        }
    }
    return total;
}


[shader("fragment")]
float4 fs_additive_fused2(AdditiveVertexOut input) : SV_Target0 {
if ((surface_deformation_should_discard(input.world_position, material.header.w,
        input.world_normal, input.shell_kind & 1u, input.shell_coverage, input.clip_position.xy,
        true))) { discard; }
    return additive_fused_contributions(input, 2u);
}


[shader("fragment")]
float4 fs_additive_fused3(AdditiveVertexOut input) : SV_Target0 {
if ((surface_deformation_should_discard(input.world_position, material.header.w, input.world_normal, input.shell_kind & 1u, input.shell_coverage, input.clip_position.xy, true))) { discard; }
    return additive_fused_contributions(input, 3u);
}


float4 competitive_one_stage_lit(VertexOut input, uint classic) {
let texel = base_texel_linear(textureSample(base_texture, base_sampler, input.uv));
    let alpha = texel.a * material.color.a;
    if (((material.params.x > 0.0 && alpha < material.params.x
        || material.params.x < 0.0 && alpha >= -material.params.x))) { discard; }
    let flags = material.header.z;
    let fullbright = (classic & CLASSIC_FULLBRIGHT) != 0u;
    let vertex_lit = (classic & CLASSIC_VERTEX_LIGHT) != 0u;
    let debug_lightmap = (classic & CLASSIC_LIGHTMAP_ONLY) != 0u;
    var light = float3(1.0);
    if ((!fullbright)) {
        if ((vertex_lit)) {
            light = djk_select(input.color.rgb, float3(1.0), debug_lightmap);
        } else if (((flags & (MATERIAL_FLAG_IMPLICIT_LIGHTMAP | MATERIAL_FLAG_HAS_LIGHTMAP)) != 0u && input.lightmap_uv.x >= 0.0)) {
            light = textureSample(lightmap_texture, lightmap_sampler, input.lightmap_uv).rgb;
        } else if (((flags & MATERIAL_FLAG_VERTEX_LIT) != 0u)) {
            light = input.color.rgb;
        }
    }
    if ((debug_lightmap)) { return float4(light, alpha); }
    return float4(texel.rgb * djk_select(light, float3(1.0), (flags & MATERIAL_FLAG_EXPLICIT_LIGHTMAP) != 0u), alpha);
}


[shader("fragment")]
float4 fs_main(VertexOut input) : SV_Target0 {
let shell_kind = input.shell_kind & 1u;
    let classic_flags = input.shell_kind >> 1u;
    if (((camera.render_flags.y & (1u << 23u)) != 0u)) {
        return competitive_one_stage_lit(input, classic_flags);
    }
    if ((surface_deformation_should_discard(
        input.world_position, material.header.w, input.world_normal, shell_kind, input.shell_coverage, input.clip_position.xy, true
    ))) {
        discard;
    }
    if (((material.header.w & MATERIAL_FLAG_GLASS) != 0u)) {
        let to_eye = normalize(camera.camera_pos_time.xyz - input.world_position);
        let facing = abs(dot(normalize(input.world_normal), to_eye));
        let f0 = clamp(material.ocean_color.a, 0.02, 0.18);
        let fresnel = f0 + (1.0 - f0) * pow(1.0 - clamp(facing, 0.0, 1.0), 5.0);
        return float4(lerp(float3(0.65), material.ocean_color.rgb, 0.35), 0.08 + 0.55 * fresnel);
    }
    let classic_fullbright = (classic_flags & CLASSIC_FULLBRIGHT) != 0u;
    let classic_vertex_light = (classic_flags & CLASSIC_VERTEX_LIGHT) != 0u;
    let classic_lightmap_only = (classic_flags & CLASSIC_LIGHTMAP_ONLY) != 0u;
    let explicit_lightmap_stage = (material.header.z & MATERIAL_FLAG_EXPLICIT_LIGHTMAP) != 0u;
    let has_lightmap = (material.header.z & MATERIAL_FLAG_HAS_LIGHTMAP) != 0u;
    let opaque_stage = (material.header.z & MATERIAL_FLAG_OPAQUE_STAGE) != 0u;

    let encoded_tint = uses_legacy_constant_tint(material.header.w);
    var stage_color = float4(djk_select(material.color.rgb, float3(1.0), encoded_tint), material.color.a);
    if (((material.header.z & MATERIAL_FLAG_RGB_VERTEX) != 0u)) {
        stage_color = float4(stage_color.rgb * input.color.rgb, stage_color.a);
    } else if (((material.header.z & MATERIAL_FLAG_RGB_ONE_MINUS_VERTEX) != 0u)) {
        stage_color = float4(
            stage_color.rgb * (float3(1.0) - input.color.rgb),
            stage_color.a);
    }
    if (((material.header.z & MATERIAL_FLAG_ALPHA_VERTEX) != 0u)) {
        stage_color.a = stage_color.a * input.color.a;
    } else if (((material.header.z & MATERIAL_FLAG_ALPHA_ONE_MINUS_VERTEX) != 0u)) {
        stage_color.a = stage_color.a * (1.0 - input.color.a);
    }
    stage_color = apply_wave_gens(stage_color);
    if (((material.header.w & MATERIAL_FLAG_BAKED_ADDITIVE) != 0u)) { stage_color = float4(stage_color.rgb * input.color.rgb, stage_color.a); }

    let wake_slope = vanilla_wake_slope(input.world_position, material.header.w, material.header.z, material.header.x);
    var source_sample = textureSample(base_texture, base_sampler, vanilla_wake_uv(input.uv, wake_slope));

    if ((explicit_lightmap_stage)) {
        if ((classic_fullbright || (classic_vertex_light && classic_lightmap_only))) {
            source_sample = float4(1.0);
        } else if ((classic_vertex_light)) {
            source_sample = float4(input.color.rgb, source_sample.a);
        }
    }

    if ((classic_lightmap_only && has_lightmap
        && !explicit_lightmap_stage
        && (material.header.z & MATERIAL_FLAG_IMPLICIT_LIGHTMAP) == 0u)) {
        if ((opaque_stage)) {
            source_sample = float4(1.0);
            stage_color = float4(1.0);
        } else {
            discard;
        }
    }

    float4 base = (float4)0;
    if ((encoded_modulation_stage())) {
        base = legacy_encoded_modulate(source_sample, stage_color);
    } else {
        base = legacy_constant_sample(source_sample, material.color.rgb, encoded_tint) * stage_color;
    }
    if ((!classic_lightmap_only && ninja_snow_receiver_active(shell_kind, material.header.w, material.header.x, material.header.z))) {
        let snow = ninja_snow_material(input.world_position, input.world_normal, camera.camera_pos_time.xyz, camera.camera_forward.xyz);
        base = ninja_snow_apply_albedo(base, snow);
    }
    
    
    
    
    let mask_alpha = djk_select(base.a, source_sample.a * material.color.a,
        (material.header.z & MATERIAL_FLAG_MASK_TEXTURE_ALPHA) != 0u);
    if (((material.params.x > 0.0 && mask_alpha < material.params.x || material.params.x < 0.0 && mask_alpha >= -material.params.x))) {
        discard;
    }

    
    
    
    if (((material.header.z & MATERIAL_FLAG_IMPLICIT_LIGHTMAP) != 0u && input.lightmap_uv.x >= 0.0)) {
        var lightmap_color = textureSample(lightmap_texture, lightmap_sampler, input.lightmap_uv).rgb;
        if ((classic_fullbright)) {
            lightmap_color = float3(1.0);
        } else if ((classic_vertex_light)) {
            lightmap_color = djk_select(input.color.rgb, float3(1.0), classic_lightmap_only);
        }
        if ((classic_lightmap_only)) {
            base = float4(lightmap_color, base.a);
        } else {
            base = float4(implicit_lightmap_rgb(base.rgb, lightmap_color), base.a);
        }
    }

    if ((classic_lightmap_only && (material.header.z & MATERIAL_FLAG_VERTEX_LIT) != 0u && !has_lightmap)) {
        base = float4(djk_select(input.color.rgb, float3(1.0), classic_vertex_light), base.a);
    }

    
    if ((classic_flags == 0u
        && (material.header.x == 1u || (material.header.z & MATERIAL_FLAG_IMPLICIT_LIGHTMAP) != 0u || (material.header.z & MATERIAL_FLAG_VERTEX_LIT) != 0u))) {
        let static_ao = clamp(input.sky_dir_ao.w, 0.0, 1.0);
        base = float4(base.rgb * static_ao, base.a);
    }
    let result = shade_surface_deformation(
        input.world_position,
        input.world_normal,
        material.header.w,
        material.header.x,
        shell_kind,
        input.shell_coverage,
        base
    );
    return legacy_rgb_output(result);
}


[shader("fragment")]
float4 fs_wireframe() : SV_Target0 {
return float4(0.0, 1.0, 0.0, 1.0);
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


bool ninja_snow_receiver_active(uint shell_kind, uint material_word, uint tc_gen, uint flags) {
if ((!is_authored_snow(material_word) || tc_gen == 1u)) { return false; }
    if ((ninja_snow_composite_mode())) {
        return shell_kind == 0u && surface_deformation.snowflow_header.z != 0u && ((flags & MATERIAL_FLAG_OPAQUE_STAGE) != 0u || (material_word & MATERIAL_FLAG_REVERSE_LIGHTMAP_DIFFUSE) != 0u) && (flags & MATERIAL_FLAG_EXPLICIT_LIGHTMAP) == 0u;
    }
    return shell_kind == 1u && surface_deformation.header.y == FOOTPRINT_MODE_NINJA
        && surface_deformation.snowflow_header.y != 0u;
}


float4 ninja_snow_apply_albedo(float4 base, NinjaSnowShading snow) {
return float4(base.rgb * snow.color_scale, base.a);
}


bool xz_inside_bounds(float2 position, float4 bounds) {
return position.x >= bounds.x && position.y >= bounds.y && position.x <= bounds.z && position.y <= bounds.w;
}


float3x3 footprint_basis(LegacyStampGpu stamp) {
let n = normalize(stamp.normal_depth.xyz);
    var forward = stamp.forward_half_length.xyz - n * dot(stamp.forward_half_length.xyz, n);
    if ((dot(forward, forward) < 1e-5)) {
        let helper = djk_select(float3(1.0,0.0,0.0), float3(0.0,0.0,1.0), abs(n.x) > 0.8);
        forward = cross(n, helper);
    }
    forward = normalize(forward);
    return float3x3(normalize(cross(n, forward)), forward, n);
}


float4 sample_stock_footprint(uint kind, float2 uv) {
if ((kind == 0u)) { return textureSampleLevel(stock_footstep_l, stock_footstep_sampler, uv, 0.0); }
    return textureSampleLevel(stock_footstep_r, stock_footstep_sampler, uv, 0.0);
}


float4 shade_stock_2d_footprints(float3 world_position, float4 color) {
if ((surface_deformation.header.x == 0u || !xz_inside_bounds(world_position.xz, surface_deformation.legacy_bounds))) {
        return color;
    }
    var out_color = color;
    let count = min(surface_deformation.header.x, MAX_SURFACE_DEFORMATION_STAMPS);
    let available = surface_deformation.header.z;
    for (var i = 0u; i < count; i = i + 1u) {
        let stamp = surface_deformation.stamps[i];
        let coarse = world_position.xz - stamp.position_half_width.xz;
        if ((abs(coarse.x) > 8.5 || abs(coarse.y) > 12.5 || abs(world_position.y - stamp.position_half_width.y) > 5.0)) { continue; }
        let kind = min(stamp.foot_kind.x, 1u);
        if (((available & (1u << kind)) == 0u)) { continue; }
        let basis = footprint_basis(stamp);
        let delta = world_position - stamp.position_half_width.xyz;
        if ((abs(dot(delta, basis[2])) > 3.0)) { continue; }
        let local = float2(dot(delta,basis[0]), dot(delta,basis[1])) / JKA_MARK_RADIUS;
        if ((abs(local.x) > 1.0 || abs(local.y) > 1.0)) { continue; }
        let mark = sample_stock_footprint(kind, float2(0.5 + local.x*0.5, 0.5 - local.y*0.5));
        let blend_mode = (surface_deformation.header.w >> (kind * 4u)) & 0x0fu;
        if ((blend_mode == 1u)) { out_color = float4(out_color.rgb * mark.rgb, out_color.a); }
        else if ((blend_mode == 2u)) { out_color = float4(out_color.rgb * (float3(1.0)-mark.rgb), out_color.a); }
        else if ((blend_mode == 3u)) { out_color = float4(out_color.rgb + mark.rgb, out_color.a); }
        else { out_color = float4(lerp(out_color.rgb, mark.rgb, clamp(mark.a,0.0,1.0)), out_color.a); }
    }
    return out_color;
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


float snowflow_hash21(float2 p) {
var p3 = frac(float3(p.x, p.y, p.x) * 0.1031);
    p3 += dot(p3, p3.yzx + 33.33);
    return frac((p3.x + p3.y) * p3.z);
}


float2 snowflow_grad2(float2 i) {
let a = snowflow_hash21(i) * 6.28318530718;
    return float2(cos(a), sin(a));
}


float snowflow_noise2(float2 p) {
let i = floor(p);
    let f = p - i;
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let ga = snowflow_grad2(i + float2(0.0, 0.0));
    let gb = snowflow_grad2(i + float2(1.0, 0.0));
    let gc = snowflow_grad2(i + float2(0.0, 1.0));
    let gd = snowflow_grad2(i + float2(1.0, 1.0));
    let va = dot(ga, f - float2(0.0, 0.0));
    let vb = dot(gb, f - float2(1.0, 0.0));
    let vc = dot(gc, f - float2(0.0, 1.0));
    let vd = dot(gd, f - float2(1.0, 1.0));
    return va + (vb - va) * u.x + (vc - va) * u.y
        + (va - vb - vc + vd) * u.x * u.y;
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


bool surface_deformation_should_discard(float3 world_position, uint material_word, float3 world_normal, uint shell_kind, float shell_coverage, float2 pixel_position, bool allow_shell) {
if ((shell_kind == 0u)) { return false; }
    if ((ninja_snow_composite_mode())) { return true; }
    if ((surface_deformation.header.y == FOOTPRINT_MODE_NINJA)) {
        return !allow_shell || surface_deformation.snowflow_header.y == 0u ||
            !is_authored_snow(material_word) || normalize(world_normal).y <= 0.25 ||
            ninja_snow_weight(world_position) <= 0.0;
    }
    if ((!allow_shell || surface_deformation.header.y != FOOTPRINT_MODE_3D ||
        !is_authored_snow(material_word) || normalize(world_normal).y <= 0.25 ||
        snowflow_falloff(world_position.xz) <= 0.0)) { return true; }
    
    
    
    
    
    return false;
}


float4 shade_snowflow_state(float3 world_position, float4 color) {
let weight = snowflow_falloff(world_position.xz);
    if ((weight <= 0.001)) { return color; }

    
    
    
    let d_uv = snowflow_uv(world_position.xz);
    let center = snowflow_sample_uv(d_uv);
    if ((max(max(center.r, center.g), center.b) < 0.00001)) { return color; }
    let ddx_w = ddx(world_position);
    let ddy_w = ddy(world_position);
    let footprint_min = max(min(length(ddx_w.xz), length(ddy_w.xz)), 1e-4);
    let deform_texel = surface_deformation.snowflow_params.w;
    let step = max(deform_texel * 2.0, footprint_min * 1.4);
    let e_uv = step / surface_deformation.snowflow_params.z;
    let dx_a = snowflow_sample_uv(d_uv + float2(e_uv, 0.0));
    let dx_b = snowflow_sample_uv(d_uv - float2(e_uv, 0.0));
    let dz_a = snowflow_sample_uv(d_uv + float2(0.0, e_uv));
    let dz_b = snowflow_sample_uv(d_uv - float2(0.0, e_uv));
    let wide = clamp(footprint_min / (deform_texel * 4.0), 0.0, 1.0) * 0.8;
    let state = lerp(center, (center + dx_a + dx_b + dz_a + dz_b) * 0.2, wide);

    let metres_per_unit = surface_deformation.snowflow_params2.x;
    let deform_depth = state.r * metres_per_unit * weight;
    let deform_berm = state.g * metres_per_unit * weight;
    let compression = clamp(state.b, 0.0, 1.0) * weight;

    
    
    var rgb = color.rgb;
    
    
    
    let trough_dark = clamp(deform_depth * 1.15 + compression * 0.20, 0.0, 1.0);
    rgb *= lerp(float3(1.0), float3(0.84, 0.87, 0.92), trough_dark * 0.40);
    if ((deform_berm > 0.002)) {
        let loose = clamp(deform_berm * 5.0, 0.0, 1.0);
        rgb *= lerp(float3(1.0), float3(1.047, 1.040, 1.021), loose * 0.55);
        
        
        
        
        
        let slope_x = ((dx_a.g - dx_a.r) - (dx_b.g - dx_b.r)) / max(2.0 * step, 1e-4);
        let slope_z = ((dz_a.g - dz_a.r) - (dz_b.g - dz_b.r)) / max(2.0 * step, 1e-4);
        let berm_slope = smoothstep(0.06, 0.62, length(float2(slope_x, slope_z))) * weight;
        rgb *= lerp(float3(1.0), float3(0.72, 0.77, 0.86), berm_slope * 0.68);

        
        let inner_berm = clamp(loose * (deform_depth * 2.2 + compression * 0.9), 0.0, 1.0);
        rgb *= lerp(float3(1.0), float3(0.86, 0.89, 0.94), inner_berm * 0.34);
        let world_m = world_position.xz * metres_per_unit;
        let chunk = snowflow_noise2(world_m * 34.0) * 0.5 + 0.5;
        rgb *= 1.0 - loose * 0.10 * chunk;
    }
    
    rgb *= lerp(float3(1.0), float3(0.725, 0.751, 0.799), compression * 0.85);
    let ao = 1.0 - clamp(deform_depth * 1.9, 0.0, 1.0) * 0.38;
    let cave_tint = lerp(float3(1.0), float3(0.55,0.72,1.0), (1.0-ao)*0.95);
    rgb *= ao * cave_tint;
    return float4(rgb, color.a);
}


float4 shade_surface_deformation(float3 world_position, float3 world_normal, uint material_word, uint tc_gen, uint shell_kind, float shell_darkness, float4 color) {
if ((tc_gen == 1u)) { return color; }
    if ((surface_deformation.header.y == FOOTPRINT_MODE_2D)) {
        if ((!is_authored_snow(material_word))) { return color; }
        return shade_stock_2d_footprints(world_position, color);
    }
    if ((surface_deformation.header.y == FOOTPRINT_MODE_3D && is_authored_snow(material_word))) {
        
        
        
        
        return shade_stock_2d_footprints(world_position, shade_snowflow_state(world_position, color));
    }
    return color;
}


float2 vanilla_wake_slope(float3 position, uint flags_w, uint flags_z, uint tcgen) {
if ((flags_w & MATERIAL_FLAG_VANILLA_WATER_WAKE) == 0u ||
       (flags_z & MATERIAL_FLAG_EXPLICIT_LIGHTMAP) != 0u || tcgen == 1u ||
       vanilla_wake_planes.info.w <= 0.0) { return float2(0.0); }
    let uv = (position.xz - vanilla_wake_planes.info.xy) * vanilla_wake_planes.info.z;
    if (any(uv <= float2(0.0)) || any(uv >= float2(1.0))) { return float2(0.0); }
    let edge = min(min(uv.x, 1.0-uv.x), min(uv.y, 1.0-uv.y));
    for (var layer = 0u; layer < uint(vanilla_wake_planes.info.w); layer++) {
        if (abs(position.y - vanilla_wake_planes.planes[layer].x) <= 2.0) {
            return textureSampleLevel(vanilla_wake_atlas, base_sampler, uv, int(layer), 0.0).rg * smoothstep(0.0, 0.08, edge);
        }
    }
    return float2(0.0);
}


float2 vanilla_wake_uv(float2 uv, float2 slope) {
return uv + slope * 0.12;
}


float4 ninja_snow_humpy1_tile_uvs(float2 world_xy_cm) {
let uv = world_xy_cm * 0.0001;
    return float4(uv * 2.0, uv * 32.0);
}


float3 ninja_snow_humpy1_wpo_cm(Texture2D<float4> tile1, SamplerState tile1_sampler, float2 tile_uv, float3 vertex_normal_ws) {
let d = textureSampleLevel(tile1, tile1_sampler, tile_uv, 0.0).r;
    
    let positive = max(d, 0.0);
    let negative = max(-d, 0.0);
    let h = (positive * positive - negative * negative) * 30.0;
    return clamp(vertex_normal_ws * h, float3(-100.0), float3(100.0)) * vertex_normal_ws;
}


float ninja_snow_density_channel(float4 sampled, float inverse_density_on_alpha) {
return djk_select(sampled.b, sampled.a, inverse_density_on_alpha > 0.0);
}


float ninja_snow_sim_density(Texture2D<float4> tex, SamplerState samp, float2 uv, float2 dx, float2 dy, NinjaSnowHumpy1Inputs p) {
if ((p.finite_sim_domain)) {
        if ((!p.sim_ready || any(uv < float2(0.0)) || any(uv > float2(1.0)))) {
            return 1.0;
        }
        let half_texel = 0.5 / float2(textureDimensions(tex));
        let clamped = clamp(uv, half_texel, float2(1.0) - half_texel);
        return ninja_snow_density_channel(textureSampleGrad(tex, samp, clamped, dx, dy), p.inverse_density_on_alpha);
    }
    return ninja_snow_density_channel(textureSampleGrad(tex, samp, uv, dx, dy), p.inverse_density_on_alpha);
}


NinjaSnowHumpy1Parallax ninja_snow_humpy1_parallax(Texture2D<float4> sim, SamplerState sim_sampler, NinjaSnowHumpy1Inputs p, float tile1_density, NinjaSnowMaterialProfile profile) {
let tolerance = profile.parallax_tolerance;
    let curvature = max(abs(p.vertex_normal_ws.x), abs(p.vertex_normal_ws.y));
    let base = 1.0 - clamp(tile1_density * (1.0 - pow(tolerance, 0.01)) + curvature, 0.0, 1.0);
    let height_ratio = pow(base, 1.0 / tolerance) * profile.parallax_height;
    let step_count = lerp(profile.parallax_max_steps, 8.0, abs(dot(p.camera_vector_ws, p.vertex_normal_ws)));
    let stepsize = 1.0 / step_count;
    
    if (p.camera_parallax_basis.z == 0.0) {
        return djk_make_NinjaSnowHumpy1Parallax(float2(0.0), 0.0, height_ratio, false, false);
    }
    let uv_dist = -p.camera_parallax_basis.xy / p.camera_parallax_basis.z * height_ratio * stepsize;
    var rayheight = 1.0;
    var oldray = 1.0;
    var oldtex = 1.0;
    var offset = float2(0.0);
    let max_steps = int(floor(step_count));
    for (var i = 0; i < max_steps + 2; i += 1) {
        let texatray = ninja_snow_sim_density(sim, sim_sampler, p.sim_uv + offset, p.sim_dx, p.sim_dy, p);
        if (rayheight < texatray) {
            let denom = (oldray - oldtex) + (texatray - rayheight);
            if (denom == 0.0) {
                return djk_make_NinjaSnowHumpy1Parallax(offset, 0.0, height_ratio, false, false);
            }
            let xintersect = (texatray - rayheight) / denom;
            let yintersect = oldray * xintersect + rayheight * (1.0 - xintersect);
            offset -= xintersect * uv_dist;
            return djk_make_NinjaSnowHumpy1Parallax(offset, yintersect, height_ratio, true, true);
        }
        oldray = rayheight;
        rayheight -= stepsize;
        offset += uv_dist;
        oldtex = texatray;
    }
    return djk_make_NinjaSnowHumpy1Parallax(offset, 0.0, height_ratio, false, true);
}


float3 ninja_snow_height_normal(Texture2D<float4> tex, SamplerState tex_sampler, float2 uv, float2 dx, float2 dy, float distance, float intensity, float inverse_density_on_alpha) {
let c = ninja_snow_density_channel(textureSampleGrad(tex, tex_sampler, uv, dx, dy), inverse_density_on_alpha);
    let x = ninja_snow_density_channel(textureSampleGrad(tex, tex_sampler, uv + float2(distance, 0.0), dx, dy), inverse_density_on_alpha);
    let y = ninja_snow_density_channel(textureSampleGrad(tex, tex_sampler, uv + float2(0.0, distance), dx, dy), inverse_density_on_alpha);
    return cross(float3(1.0, 0.0, (x-c)*intensity), float3(0.0, 1.0, (y-c)*intensity));
}


NinjaSnowHumpy1Surface ninja_snow_surface_shade(Texture2D<float4> sim, SamplerState sim_sampler, Texture2D<float4> tile1, SamplerState tile1_sampler, Texture2D<float4> tile2, SamplerState tile2_sampler, Texture2D<float4> roughness, SamplerState roughness_sampler, NinjaSnowHumpy1Inputs p, NinjaSnowMaterialProfile profile) {
let d1 = textureSampleGrad(tile1, tile1_sampler, p.tile1_uv, p.tile1_dx, p.tile1_dy).r;
    let d2 = textureSampleGrad(tile2, tile2_sampler, p.tile2_uv, p.tile2_dx, p.tile2_dy).r;
    let pom = ninja_snow_humpy1_parallax(sim, sim_sampler, p, d1, profile);
    let uv = p.sim_uv + pom.offset;
    let uv_dx = ddx(uv);
    let uv_dy = ddy(uv);
    let density = ninja_snow_sim_density(sim, sim_sampler, uv, uv_dx, uv_dy, p);
    
    let tile_density = pow(d1 + d2 * profile.tile2_gain, profile.tiles_power) * profile.tiles_gain;
    let combined = min(density + density * tile_density, 1.0);
    let color_amount = djk_select(pow(max(combined, 0.0), profile.color_power), combined, profile.color_power == 1.0);
    let color = lerp(profile.color_low, profile.color_high, color_amount);

    let sim_x = ninja_snow_sim_density(sim, sim_sampler, uv + float2(profile.normal_offset, 0.0), uv_dx, uv_dy, p);
    let sim_y = ninja_snow_sim_density(sim, sim_sampler, uv + float2(0.0, profile.normal_offset), uv_dx, uv_dy, p);
    let sim_normal = cross(float3(1.0, 0.0, (sim_x-density)*profile.normal_intensity),
        float3(0.0, 1.0, (sim_y-density)*profile.normal_intensity));
    let tile_n1 = ninja_snow_height_normal(tile1, tile1_sampler, p.tile1_uv, p.tile1_dx, p.tile1_dy, profile.tile_normal_offset, profile.tile_normal_intensity, 0.0);
    let tile_n2 = ninja_snow_height_normal(tile2, tile2_sampler, p.tile2_uv, p.tile2_dx, p.tile2_dy, profile.tile_normal_offset, profile.tile_normal_intensity, 0.0);
    let balance = max(1.0 - profile.sim_normal_balance * 0.25, 0.5);
    let base_normal = float3(sim_normal.xy / balance, sim_normal.z * 0.5 * profile.sim_normal_balance + 2.0);
    let normal = (mul((base_normal + (tile_n1 + tile_n2) * pow(density, profile.tile_normal_mask_power)), p.world_to_tangent)) * p.two_sided_sign;
    let rough_uv = (p.world_position_cm.xy * 0.0001 + pom.offset) * 24.0;
    let r = textureSample(roughness, roughness_sampler, rough_uv).r;
    let detail = min(max(normal.x, r), 1.0) * p.roughness_distance_fade;
    let rough = min(max((1.0-density) * profile.fluid_roughness, max((1.0-tile_density)*profile.tile_roughness + profile.base_roughness + detail, -999.0)), p.two_sided_sign);

    
    
    var pdo = 0.0;
    var pdo_valid = false;
    let world_dx = length(p.world_dx_cm);
    let world_dy = length(p.world_dy_cm);
    let cos_angle = abs(dot(p.camera_direction_ws, p.camera_vector_ws));
    if (pom.hit && pom.valid && world_dx > 0.0 && world_dy > 0.0 && cos_angle > 0.0) {
        let uv_per_cm = max(length(p.sim_dx) / world_dx, length(p.sim_dy) / world_dy);
        if (uv_per_cm > 0.0) {
            pdo = length(float3(pom.offset, (1.0-pom.intersection)*pom.height_ratio)) / (uv_per_cm / cos_angle);
            pdo_valid = true;
        }
    }
    return djk_make_NinjaSnowHumpy1Surface(color, color * profile.emissive, normal, rough, 1.0,
        combined, pom, pdo, pdo_valid);
}


float4 ninja_snow_composite_tile_uvs(float2 world_xy_cm) {
let uv = world_xy_cm * 0.0001;
    return float4(uv, uv * 64.0);
}


float ninja_snow_composite_snow_weight(float3 vertex_normal_ws) {
let up = max(vertex_normal_ws.z, 0.0);
    return smoothstep(0.07, 0.20, up * up * up + (1.0 - 1.2) * 0.42);
}


float3 ninja_snow_composite_wpo_cm(Texture2D<float4> tile1, SamplerState tile1_sampler, float2 tile_uv, float3 vertex_normal_ws) {
let density = textureSampleLevel(tile1, tile1_sampler, tile_uv, 0.0).r;
    let signed_height = sign(density) * pow(abs(density), 4.0) * 80.0;
    let tile_offset = clamp(vertex_normal_ws * (signed_height - 20.0),
        float3(-100.0), float3(100.0));
    let snow = (tile_offset + vertex_normal_ws * 20.0) * vertex_normal_ws;
    let rock = vertex_normal_ws * -10.0;
    return lerp(rock, snow, ninja_snow_composite_snow_weight(vertex_normal_ws));
}


NinjaSnowHumpy1Surface ninja_snow_composite_material(NinjaSnowHumpy1Surface surface, float3 vertex_normal_ws) {
var snow = surface;
    let weight = ninja_snow_composite_snow_weight(vertex_normal_ws);
    let rock_color = float3(0.130208, 0.112244, 0.097656);
    snow.base_color = lerp(rock_color, snow.base_color, weight);
    snow.emissive = lerp(rock_color * 0.2, snow.emissive, weight);
    snow.normal_raw = lerp(float3(0.0, 0.0, 1.0), snow.normal_raw, weight);
    snow.roughness_raw = lerp(0.7, snow.roughness_raw, weight);
    snow.specular = lerp(0.5, snow.specular, weight);
    snow.opacity_raw = lerp(1.0, snow.opacity_raw, weight);
    snow.pixel_depth_offset_cm *= weight;
    return snow;
}


float3 ninja_snow_ue(float3 v) {
return float3(v.x, -v.z, v.y);
}


float3 ninja_snow_jka(float3 v) {
return float3(v.x, v.z, -v.y);
}


float3 ninja_snow_vertex_offset(float3 position, float3 normal) {
let world_cm = ninja_snow_ue(position) * 2.54;
    let n = ninja_snow_ue(normal);
    if ((ninja_snow_composite_mode())) {
        
        
        let tile = ninja_snow_composite_tile_uvs(world_cm.xy);
        let offset_cm = ninja_snow_composite_wpo_cm(
            snowflow_field_1, snowflow_field_sampler, tile.xy, n);
        return ninja_snow_jka(offset_cm) / 2.54;
    }
    let tile = ninja_snow_humpy1_tile_uvs(world_cm.xy);
    let offset_cm = ninja_snow_humpy1_wpo_cm(snowflow_field_1, snowflow_field_sampler, tile.xy, n);
    return ninja_snow_jka(offset_cm) / 2.54;
}


NinjaSnowShading ninja_snow_material(float3 position, float3 normal, float3 eye, float3 direction) {
let world_cm = ninja_snow_ue(position) * 2.54;
    let n = normalize(ninja_snow_ue(normal));
    
    
    let axis = djk_select(float3(1.0, 0.0, 0.0), float3(0.0, 1.0, 0.0), abs(n.x) > 0.9999);
    let tangent = normalize(axis - n * dot(axis, n));
    let frame = float3x3(tangent, cross(n, tangent), n);
    let world_to_tangent = transpose(frame);
    let view = normalize(ninja_snow_ue(eye - position));
    let sim = (position.xz - surface_deformation.snowflow_params.xy) / surface_deformation.snowflow_params.z;
    let sim_uv = float2(0.5 + sim.x, 0.5 - sim.y);
    let composite = ninja_snow_composite_mode();
    let tile = djk_select(ninja_snow_humpy1_tile_uvs(world_cm.xy), ninja_snow_composite_tile_uvs(world_cm.xy), composite);
    var profile = NINJA_SNOW_HUMPY1;
    if ((composite)) { profile = NINJA_SNOW_COMPOSITE; }
    let input = djk_make_NinjaSnowHumpy1Inputs(
        sim_uv, ddx(sim_uv), ddy(sim_uv),
        tile.xy, ddx(tile.xy), ddy(tile.xy),
        tile.zw, ddx(tile.zw), ddy(tile.zw),
        world_cm, ddx(world_cm), ddy(world_cm),
        view, ninja_snow_ue(direction), n, mul(view, world_to_tangent),
        world_to_tangent, 1.0, djk_select(0.0, 1.0, composite), 1.0,
        composite, surface_deformation.snowflow_header.y != 0u
    );
    var snow = ninja_snow_surface_shade(
        snowflow_field_0, stock_footstep_sampler,
        snowflow_field_1, snowflow_field_sampler,
        stock_footstep_l, snowflow_field_sampler,
        stock_footstep_r, snowflow_field_sampler, input, profile
    );
    if ((composite)) {
        snow = ninja_snow_composite_material(snow, n);
    }
    let perturbed = normalize(ninja_snow_jka(mul(snow.normal_raw, frame)));
    if ((composite)) {
        
        
        
        return djk_make_NinjaSnowShading(snow.base_color / profile.color_high, perturbed,
            clamp(snow.roughness_raw, 0.02, 1.0));
    }
    
    let weight = ninja_snow_weight(position);
    let color_scale = lerp(float3(1.0), snow.base_color / profile.color_high, weight);
    return djk_make_NinjaSnowShading(color_scale, normalize(lerp(normal, perturbed, weight)), clamp(snow.roughness_raw, 0.02, 1.0));
}
