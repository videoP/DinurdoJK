// Hardware RT dynamic lights on models. Ported from WGSL;
// edit this file. Loaded by renderer/lighting/rt_models.rs.
// DJK_ROW_MAJOR
// DJK_RAY_QUERY
#include "full_compat.slang"
#include "djk_shared/shadows__RayIntersection_9c0064aa7745.slang"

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

struct EntityLightingSettings {
    uint4 values;
    float4 legacy_fog_color_depth;
    float4 legacy_fog_params;
    float4 cloud_shadow_sun;
    float4 weather_sun_direction;
    float4 weather_sun_radiance;
    float4 studio_lights[128];
    float4 studio_ambient;
    float4 studio_sun;
    float4 studio_sun_direction;
    float4 sky_world[8];
    float4 local_fogs[48];
};

struct VertexIn {
    [[vk::location(0)]] float3 position : TEXCOORD0;
    [[vk::location(1)]] float3 normal : TEXCOORD1;
    [[vk::location(2)]] float2 uv : TEXCOORD2;
    [[vk::location(3)]] float4 color : TEXCOORD3;
    [[vk::location(7)]] float4 raw_color : TEXCOORD7;
    [[vk::location(4)]] float depth_hack : TEXCOORD4;
    [[vk::location(5)]] float water_wetness : TEXCOORD5;
    [[vk::location(6)]] float foliage_wind : TEXCOORD6;
};

struct VertexOut {
    float4 clip_position : SV_Position;
    [[vk::location(0)]] float2 uv : TEXCOORD0;
    [[vk::location(1)]] float3 normal : TEXCOORD1;
    [[vk::location(2)]] float4 color : TEXCOORD2;
    [[vk::location(3)]] float3 world_position : TEXCOORD3;
    [[vk::location(8)]] float4 raw_color : TEXCOORD8;
    [[vk::location(4)]] float water_wetness : TEXCOORD4;
    [[vk::location(5)]] nointerpolation float legacy_blob : TEXCOORD5;
    [[vk::location(6)]] float3 predator_local : TEXCOORD6;
    [[vk::location(7)]] nointerpolation float2 predator_grid : TEXCOORD7;
};

struct ModelCelestialShadows {
    float4x4 view_proj[4];
    float4 split_depths;
    float4 light_direction_enabled;
    float4 params;
    float4 camera_forward;
    float4 cascade_texel_sizes;
    float4 bevy_params;
    uint4 dynamic_coverage[4];
};

struct ModelIrradianceVolumeSettings {
    float4x4 light_from_world;
    float4 falloff_intensity;
    float4 volume_enabled_pad;
};

struct PointLight {
    float4 position_radius;
    float4 color_intensity;
    float4 emitter;
    float4 shape;
    float4 shadow;
};

struct ClusterRecord {
    uint count;
    uint indices[64];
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

struct RtAlphaVertex {
    float4 position_u;
    float4 normal_v;
    float4 lightmap_alpha;
};

struct RtAlphaGeometry {
    uint4 values;
};
#include "djk_shared/materials__RtAlphaMaterial_eb59f30512a9.slang"

struct RtAlphaTexture {
    uint4 values;
};

struct RasterGlassTriangle {
    float4 a;
    float4 b;
    float4 c;
    float4 color_a;
    float4 color_b;
    float4 color_c;
};

struct RasterGlassSlot {
    uint4 header;
    RasterGlassTriangle triangles[64];
};

struct RtShadowReceiverFlags {
    uint4 flags;
};

struct RtRisReservoir {
    PointLight light;
    float3 contribution;
    float3 specular;
    float weight_sum;
    float selected_target_function;
    uint count;
};

#ifndef DJK_ENABLE_LEGACY_FOG
#define DJK_ENABLE_LEGACY_FOG false
#endif
static const bool ENABLE_LEGACY_FOG = DJK_ENABLE_LEGACY_FOG;

#ifndef DJK_FORCE_FOG_BLACK
#define DJK_FORCE_FOG_BLACK false
#endif
static const bool FORCE_FOG_BLACK = DJK_FORCE_FOG_BLACK;

#ifndef DJK_CAPTURE_OPAQUE_ALPHA
#define DJK_CAPTURE_OPAQUE_ALPHA false
#endif
static const bool CAPTURE_OPAQUE_ALPHA = DJK_CAPTURE_OPAQUE_ALPHA;

#ifndef DJK_SPEC_ERASE_DEPTH_TOLERANCE
#define DJK_SPEC_ERASE_DEPTH_TOLERANCE 0.0
#endif
static const float SPEC_ERASE_DEPTH_TOLERANCE = DJK_SPEC_ERASE_DEPTH_TOLERANCE;

[[vk::binding(0, 0)]] ConstantBuffer<Camera> camera : register(b0, space0);

[[vk::binding(0, 1)]] Texture2D<float4> base_texture : register(t0, space1);

[[vk::binding(1, 1)]] SamplerState base_sampler : register(s1, space1);

[[vk::binding(2, 1)]] ConstantBuffer<EntityLightingSettings> entity_lighting : register(b2, space1);

static const uint MATERIAL_FLAG_ALPHA_VERTEX = 0x00100000u;

static const uint MATERIAL_FLAG_ALPHA_ONE_MINUS_VERTEX = 0x00200000u;

[[vk::binding(1, 0)]] Texture2D<float4> foliage_wind_noise : register(t1, space0);

[[vk::binding(2, 0)]] SamplerState foliage_wind_sampler : register(s2, space0);

static const float WEATHER_PI = 3.14159265359;

#ifndef DJK_ENABLE_MODEL_WET
#define DJK_ENABLE_MODEL_WET true
#endif
static const bool ENABLE_MODEL_WET = DJK_ENABLE_MODEL_WET;

static const float3 MODEL_WET_LUMA = float3(0.2126, 0.7152, 0.0722);

[[vk::binding(7, 4)]] Texture2DArray<float> model_celestial_depth : register(t7, space4);

[[vk::binding(8, 4)]] SamplerComparisonState model_celestial_sampler : register(s8, space4);

[[vk::binding(9, 4)]] ConstantBuffer<ModelCelestialShadows> model_celestial : register(b9, space4);

[[vk::binding(4, 4)]] Texture3D<float4> entity_irradiance_volume : register(t4, space4);

[[vk::binding(5, 4)]] ConstantBuffer<ModelIrradianceVolumeSettings> entity_irradiance_info : register(b5, space4);

[[vk::binding(6, 4)]] SamplerState entity_irradiance_sampler : register(s6, space4);

[[vk::binding(10, 4)]] Texture3D<float4> entity_indirect_probes : register(t10, space4);

[[vk::binding(11, 4)]] ConstantBuffer<ModelIrradianceVolumeSettings> entity_indirect_info : register(b11, space4);

[[vk::binding(8, 3)]] RaytracingAccelerationStructure rt_shadow_scene : register(t8, space3);

[[vk::binding(9, 3)]] StructuredBuffer<RtAlphaVertex> rt_alpha_vertices : register(t9, space3);

uint djk_length_rt_alpha_vertices() { uint n, stride; rt_alpha_vertices.GetDimensions(n,stride); return n; }

[[vk::binding(10, 3)]] StructuredBuffer<uint> rt_alpha_indices : register(t10, space3);

uint djk_length_rt_alpha_indices() { uint n, stride; rt_alpha_indices.GetDimensions(n,stride); return n; }

[[vk::binding(11, 3)]] StructuredBuffer<RtAlphaGeometry> rt_alpha_geometries : register(t11, space3);

uint djk_length_rt_alpha_geometries() { uint n, stride; rt_alpha_geometries.GetDimensions(n,stride); return n; }

[[vk::binding(12, 3)]] StructuredBuffer<RtAlphaMaterial> rt_alpha_materials : register(t12, space3);

uint djk_length_rt_alpha_materials() { uint n, stride; rt_alpha_materials.GetDimensions(n,stride); return n; }

[[vk::binding(13, 3)]] StructuredBuffer<RtAlphaTexture> rt_alpha_textures : register(t13, space3);

uint djk_length_rt_alpha_textures() { uint n, stride; rt_alpha_textures.GetDimensions(n,stride); return n; }

[[vk::binding(14, 3)]] StructuredBuffer<uint> rt_alpha_texels : register(t14, space3);

uint djk_length_rt_alpha_texels() { uint n, stride; rt_alpha_texels.GetDimensions(n,stride); return n; }

[[vk::binding(0, 2)]] StructuredBuffer<PointLight> dynamic_lights : register(t0, space2);

uint djk_length_dynamic_lights() { uint n, stride; dynamic_lights.GetDimensions(n,stride); return n; }

[[vk::binding(1, 2)]] StructuredBuffer<ClusterRecord> light_clusters : register(t1, space2);

uint djk_length_light_clusters() { uint n, stride; light_clusters.GetDimensions(n,stride); return n; }

[[vk::binding(2, 2)]] ConstantBuffer<LightingSettings> lighting_settings : register(b2, space2);

[[vk::binding(4, 2)]] TextureCubeArray<float> local_shadow_texture : register(t4, space2);

[[vk::binding(5, 2)]] SamplerComparisonState local_shadow_sampler : register(s5, space2);

static const bool ENABLE_LOCAL_SHADOWS = true;

static const bool ENABLE_RAY_TRACED_SHADOWS = true;


#ifndef DJK_ENABLE_MAP_LIGHT_SIMULATION
#define DJK_ENABLE_MAP_LIGHT_SIMULATION false
#endif
static const bool ENABLE_MAP_LIGHT_SIMULATION = DJK_ENABLE_MAP_LIGHT_SIMULATION;

static const uint CLUSTER_X = 16u;

static const uint CLUSTER_Y = 9u;

static const uint CLUSTER_Z = 24u;

static const float CLUSTER_NEAR = 1.0;

static const float CLUSTER_FAR = 65536.0;

static const float LOCAL_SHADOW_NEAR = 4.0;

[[vk::binding(17, 2)]] StructuredBuffer<RasterGlassSlot> raster_glass_slots : register(t17, space2);

uint djk_length_raster_glass_slots() { uint n, stride; raster_glass_slots.GetDimensions(n,stride); return n; }

[[vk::binding(15, 3)]] ConstantBuffer<RtShadowReceiverFlags> rt_shadow_flags : register(b15, space3);

float4 lit_color(float3 normal, float3 world_position, float4 tex_in);

float openjk_local_fog_alpha(float forward_normalized, float row);

float3 entity_fog_encode(float3 value);

float3 entity_fog_decode(float3 value);

float3 apply_entity_local_fog(float3 rgb, float3 world_position);

float3 apply_self_legacy_fog(float3 rgb, float3 world_position, bool fog_to_black);

float4 fogged(float4 color, float3 world_position, bool fog_to_black);

bool is_disintegration(float tag);

float disintegration_threshold2(float tag);

float4 disintegration_body_color(float4 color, float tag, float3 world, float3 hit);

float4 masked_color(VertexOut input, bool authored_stage);

float3 foliage_noise_position(float3 position, float4 wind, float variation);

float3 foliage_model_position(float3 position, float tag, float4 wind);

float water_ggx_distribution(float n_dot_h, float alpha);

float water_smith_visibility(float n_dot_l, float n_dot_v, float alpha);

float water_specular(float3 normal, float3 view_direction, float3 light_direction, float roughness);

float model_wetness(float3 world_normal);

float3 model_wet_albedo(float3 dry, float wet);

float4 model_wet_color_with_water(float4 dry, float3 world_normal, float3 world_position, float water_wet);

float4 studio_light_sample(uint index, float3 position);

float4 studio_light_color(float4 base, float4 albedo, float3 normal, float3 position);

float model_sky_authored_sun_share(float3 world_position, float3 n);

float3 sky_world_model_gain_with_share(float3 normal, float3 world_position, float authored_share);

float3 sky_world_model_gain(float3 normal, float3 world_position);

float model_celestial_cascade(float3 world, float3 normal, int index);

float model_celestial_visibility(float3 world, float3 normal);

float4 model_irradiance_sample(float3 world_position, float3 normal_in);

float3 model_indirect_probe_light(float3 world_position, float3 normal_in);

float rt_rand_f(inout uint state);

uint rt_sample_count();

uint rt_local_sample_count(PointLight light);

uint rt_emitter_seed(VertexOut input);

PointLight rt_sample_local_emitter_seed(PointLight light, VertexOut input, uint light_index, uint sample_index, uint sample_count, uint seed);

int rt_alpha_repeat_coord(int value, int size);

float4 rt_rgba_texel(RtAlphaTexture djk_texture, int x, int y);

float4 rt_sample_rgba(uint texture_index, float2 uv);

float rt_sample_alpha(uint texture_index, float2 uv);

float rt_tc_stretch_wave(uint kind, float phase);
#include "djk_shared/materials__rt_alpha_generated_uv_61f7baeb84b4.slang"

bool rt_alpha_candidate_blocks(RayIntersection candidate);

float3 rt_candidate_glass_throughput(RayIntersection candidate);

float3 rt_trace_shadow_query(float3 origin, float3 direction_to_light, float max_distance, bool colored);

float3 rt_local_shadow_rgb(PointLight light, float3 world_position, float3 normal);

float rt_trace_shadow_visibility(float3 origin, float3 direction_to_light, float max_distance);

float ray_traced_local_shadow_visibility(PointLight light, float3 world_position, float3 normal);

float rt_trace_local_visibility(PointLight light, float3 world_position, float3 normal);

float sample_local_shadow_visibility(PointLight light, float3 world_position, float3 receiver_normal);

bool baked_local_moving_maybe(PointLight light, float3 position);

float baked_local_moving_visibility(PointLight light, float3 position, float3 normal);

float local_light_shadow_visibility(PointLight light, float3 world_position, float3 receiver_normal);

float3 local_light_shadow_rgb(PointLight light, float3 world_position, float3 receiver_normal);

float q3map_effective_distance(PointLight light, float distance_to_light);

float q3map_surface_angle(PointLight light, float ndotl);

float local_light_attenuation(PointLight light, float distance_to_light);

float q3map_light_scalar(PointLight light, float distance_to_light, float surface_angle);

bool q3map_fast_contribution_visible(float light_scalar);

float local_light_surface_scale(PointLight light);

float emitter_visibility(PointLight light, float3 direction_to_light);

ClusterRecord cluster_for_fragment(VertexOut input);

float3 raster_glass_throughput(PointLight light, float3 receiver);

uint rt_ray_rate();

void rt_ris_update(inout RtRisReservoir reservoir, PointLight light, float3 contribution, float3 specular, inout uint rng);

float rt_ris_unbiased_weight(RtRisReservoir reservoir);

float3 rt_ris_candidate_shadow_rgb(PointLight light, float3 position, float3 normal);

float4 rt_model_color(VertexOut input, float4 tex);


[shader("vertex")]
VertexOut vs_main(VertexIn input) {
VertexOut output = (VertexOut)0;
    
    
    let is_predator = input.color.a <= -3.0;
    let world_position = djk_select(
        foliage_model_position(input.position, input.foliage_wind, camera.foliage_wind),
        input.position, is_predator);
    output.clip_position = mul(float4(world_position, 1.0), camera.view_proj);
    if ((SPEC_ERASE_DEPTH_TOLERANCE > 0.0)) {
        let toward_eye = camera.camera_pos_time.xyz - input.position;
        let eye_distance = length(toward_eye);
        let shift = min(SPEC_ERASE_DEPTH_TOLERANCE, eye_distance * 0.5);
        let nearer_position = input.position + toward_eye * (shift / max(eye_distance, 0.0001));
        let nearer_clip = mul(float4(nearer_position, 1.0), camera.view_proj);
        
        output.clip_position.z = nearer_clip.z * (output.clip_position.w / nearer_clip.w);
    }
    
    
    
    if ((input.depth_hack > 0.5 && !is_predator)) {
        output.clip_position.z = output.clip_position.z * 0.3 + output.clip_position.w * 0.7;
    }
    output.uv = input.uv;
    output.normal = normalize(input.normal);
    output.color = input.color;
    output.raw_color = input.raw_color;
    output.world_position = world_position;
    output.water_wetness = input.water_wetness;
    output.legacy_blob = djk_select(0.0, 1.0, input.depth_hack < 0.0);
    output.predator_local = djk_select(input.position,
        float3(input.depth_hack, input.water_wetness, input.foliage_wind), is_predator);
    output.predator_grid = djk_select(float2(60.0, 65.0), input.color.rg, input.color.a <= -3.0);
    return output;
}


float4 lit_color(float3 normal, float3 world_position, float4 tex_in) {
let brightness = asfloat(entity_lighting.values.y);
    if ((entity_lighting.values.x == 2u)) {
        let probe = model_irradiance_sample(world_position, normal);
        let sky_gain = sky_world_model_gain_with_share(normal, world_position, probe.a);
        return float4(tex_in.rgb * brightness * (sky_gain
            * probe.rgb
            + model_indirect_probe_light(world_position, normal)), tex_in.a);
    }
    let sky_gain = sky_world_model_gain(normal, world_position);
    return float4(tex_in.rgb * brightness * sky_gain, tex_in.a);
}


float openjk_local_fog_alpha(float forward_normalized, float row) {
let xy = clamp(float2(forward_normalized * 32.0, row), float2(0.0), float2(255.0, 31.0));
    let base = floor(xy);
    let columns = min(float2(base.x) + float2(0.0, 1.0), float2(255.0));
    let scales = clamp((float2(base.y) + float2(-0.5, 0.5)) / 30.0, float2(0.0), float2(1.0));
    let indices = floor(min(columns.xyxy * (1.0 / 32.0) * scales.xxyy, float4(1.0)) * 255.0);
    let alpha = floor(sqrt(indices / 255.0) * 255.0) / 255.0;
    let rows = lerp(alpha.xz, alpha.yw, float2(frac(xy.x)));
    return lerp(rows.x, rows.y, frac(xy.y));
}


float3 entity_fog_encode(float3 value) {
let v = max(value, float3(0.0));
    return djk_select(1.055 * pow(v, float3(1.0 / 2.4)) - float3(0.055), 12.92 * v, v <= float3(0.0031308));
}


float3 entity_fog_decode(float3 value) {
let v = max(value, float3(0.0));
    return djk_select(pow((v + float3(0.055)) / 1.055, float3(2.4)), v / 12.92, v <= float3(0.04045));
}


float3 apply_entity_local_fog(float3 rgb, float3 world_position) {
let count = min(uint(entity_lighting.legacy_fog_params.z), 16u);
    let camera_position = camera.camera_pos_time.xyz;
    for (var index = 0u; index < count; index = index + 1u) {
        let mins = entity_lighting.local_fogs[index * 3u];
        let maxs = entity_lighting.local_fogs[index * 3u + 1u];
        let color_depth = entity_lighting.local_fogs[index * 3u + 2u];
        if ((any(world_position < mins.xyz) || any(world_position > maxs.xyz))) {
            continue;
        }
        var depth_here = 1.0;
        var eye_depth = 1.0;
        if ((abs(mins.w) > 0.5)) {
            let axis = uint(abs(mins.w) + 0.5) - 1u;
            let sign_axis = djk_select(-1.0, 1.0, mins.w > 0.0);
            depth_here = maxs.w - sign_axis * world_position[axis];
            eye_depth = maxs.w - sign_axis * camera_position[axis];
        }

        var row = djk_select(0.5, 30.5, depth_here >= 0.0);
        if ((eye_depth < 0.0)) {
            row = 0.5;
            if ((depth_here >= 1.0)) {
                row = 0.5 + 30.0 * depth_here / (depth_here - eye_depth);
            }
        }
        let forward = dot(world_position - camera_position, normalize(camera.camera_forward.xyz));
        let amount = openjk_local_fog_alpha(forward / max(color_depth.w, 1.0) * entity_lighting.legacy_fog_params.y, row);
        return entity_fog_decode(lerp(entity_fog_encode(rgb), entity_fog_encode(color_depth.rgb), amount));
    }
    return rgb;
}


float3 apply_self_legacy_fog(float3 rgb, float3 world_position, bool fog_to_black) {
if ((!ENABLE_LEGACY_FOG)) {
        return rgb;
    }
    let mode = max(entity_lighting.legacy_fog_params.x, entity_lighting.legacy_fog_params.w * 3.0);
    if ((mode < 0.5)) {
        return rgb;
    }
    if ((mode > 2.5)) {
        if (fog_to_black) {
            return rgb;
        }
        return apply_entity_local_fog(rgb, world_position);
    }
    let authored_depth = max(entity_lighting.legacy_fog_color_depth.a, 0.001);
    let scale = entity_lighting.legacy_fog_params.y;
    var amount = 0.0;
    if ((mode < 1.5)) {
        
        let forward_distance = max(
            dot(world_position - camera.camera_pos_time.xyz, normalize(camera.camera_forward.xyz)),
            0.0
        );
        let scaled = forward_distance / authored_depth * scale;
        amount = 1.0 - exp(-5.5412635 * scaled * scaled);
    } else {
        let radial = distance(world_position, camera.camera_pos_time.xyz) / authored_depth;
        amount = 1.0 - exp(-radial * scale * 0.26);
    }
    
    
    let fog_color = djk_select(entity_lighting.legacy_fog_color_depth.rgb, float3(0.0), fog_to_black);
    return lerp(rgb, fog_color, clamp(amount, 0.0, 1.0));
}


float4 fogged(float4 color, float3 world_position, bool fog_to_black) {
return float4(apply_self_legacy_fog(color.rgb, world_position, fog_to_black || FORCE_FOG_BLACK), color.a);
}


bool is_disintegration(float tag) {
return (tag >= -22.01 && tag <= -20.99)
        || (tag >= -20.01 && tag <= -18.99);
}


float disintegration_threshold2(float tag) {
let progress = djk_select(tag + 22.0, tag + 20.0, tag > -20.5);
    let radius = clamp(progress, 0.0, 1.0) * 1500.0 * 0.045;
    return radius * radius;
}


float4 disintegration_body_color(float4 color, float tag, float3 world, float3 hit) {
let diff = hit - world;
    let d2 = dot(diff, diff);
    let threshold2 = disintegration_threshold2(tag);
    if ((d2 < threshold2)) { discard; }
    var shade = 1.0;
    if ((d2 < threshold2 + 60.0)) {
        shade = 0.0;
    } else if ((d2 < threshold2 + 150.0)) {
        shade = 111.0 / 255.0;
    } else if ((d2 < threshold2 + 180.0)) {
        shade = 175.0 / 255.0;
    }
    return float4(color.rgb * shade, 1.0);
}


[shader("fragment")]
float4 fs_main(VertexOut input) : SV_Target0 {
let tex = textureSample(base_texture, base_sampler, input.uv);
    let color = fogged(
        model_wet_color_with_water(rt_model_color(input, tex), input.normal, input.world_position, input.water_wetness),
        input.world_position,
        false
    );
    return float4(color.rgb,djk_select(color.a,1.0,CAPTURE_OPAQUE_ALPHA));
}


float3 legacy_effect_encode(float3 color) {
    let c = max(color, float3(0.0));
    return djk_select(1.055 * pow(c, float3(1.0/2.4)) - 0.055, c * 12.92,
        c <= float3(0.0031308));
}


float3 legacy_effect_decode(float3 color) {
    let c = max(color, float3(0.0));
    return djk_select(pow((c + 0.055)/1.055, float3(2.4)), c/12.92,
        c <= float3(0.04045));
}


float3 model_light_texture(float3 tex, float3 color) {
    if (any(color < float3(0.0))) {
        return legacy_effect_decode(legacy_effect_encode(tex) * abs(color));
    }
    return tex * color;
}


float4 model_lit_surface(VertexOut input, float4 tex, float alpha) {
    if (any(input.color.rgb < float3(0.0))) {
        return lit_color(input.normal, input.world_position, float4(model_light_texture(tex.rgb, input.color.rgb), tex.a))
            * float4(1.0, 1.0, 1.0, alpha);
    }
    return lit_color(input.normal, input.world_position, tex) * float4(input.color.rgb, alpha);
}


float4 masked_color(VertexOut input, bool authored_stage) {
let tex = textureSample(base_texture, base_sampler, input.uv);
    if ((is_disintegration(input.color.a))) {
        if ((tex.a < 0.5)) { discard; }
        let lit = fogged(
            model_wet_color_with_water(studio_light_color(model_lit_surface(input, tex, 1.0), tex * float4(abs(input.color.rgb), 1.0), input.normal, input.world_position), input.normal, input.world_position, 0.0),
            input.world_position, false);
        return disintegration_body_color(lit, input.color.a,
            input.world_position, input.predator_local);
    }
    let coverage = djk_select(tex.a, tex.a * input.color.a, authored_stage);
    if (coverage < 0.5) {
        discard;
    }
    let color = fogged(
        model_wet_color_with_water(rt_model_color(input, tex), input.normal, input.world_position, input.water_wetness),
        input.world_position,
        false
    );
    return float4(color.rgb,djk_select(color.a,1.0,CAPTURE_OPAQUE_ALPHA));
}


[shader("fragment")]
float4 fs_mask(VertexOut input) : SV_Target0 {
return masked_color(input, false);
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


float3 foliage_model_position(float3 position, float tag, float4 wind) {
if ((tag < 0.5)) { return position; }
    return foliage_noise_position(position, wind, max(tag - 1.0, 0.0));
}


float water_ggx_distribution(float n_dot_h, float alpha) {
let a2 = alpha * alpha;
    let d = n_dot_h * n_dot_h * (a2 - 1.0) + 1.0;
    return a2 / max(WEATHER_PI * d * d, 1.0e-6);
}


float water_smith_visibility(float n_dot_l, float n_dot_v, float alpha) {
let a2 = alpha * alpha;
    let gv = n_dot_l * sqrt(n_dot_v * n_dot_v * (1.0 - a2) + a2);
    let gl = n_dot_v * sqrt(n_dot_l * n_dot_l * (1.0 - a2) + a2);
    return 0.5 / max(gv + gl, 1.0e-5);
}


float water_specular(float3 normal, float3 view_direction, float3 light_direction, float roughness) {
let n_dot_l = max(dot(normal, light_direction), 0.0);
    if ((n_dot_l <= 0.0)) {
        return 0.0;
    }
    let n_dot_v = max(dot(normal, view_direction), 1.0e-3);
    let half_vector = normalize(light_direction + view_direction);
    let alpha = max(roughness * roughness, 0.002);
    
    
    let grazing = 1.0 - max(dot(half_vector, view_direction), 0.0);
    let grazing2 = grazing * grazing;
    let fresnel = 0.02 + 0.98 * grazing2 * grazing2 * grazing;
    return water_ggx_distribution(max(dot(normal, half_vector), 0.0), alpha)
        * water_smith_visibility(n_dot_l, n_dot_v, alpha)
        * fresnel * n_dot_l;
}


float model_wetness(float3 world_normal) {
let wet = entity_lighting.weather_sun_radiance.w;
    if ((wet <= 0.001)) {
        return 0.0;
    }
    return wet * lerp(0.22, 1.0, smoothstep(-0.55, 0.65, normalize(world_normal).y));
}


float3 model_wet_albedo(float3 dry, float wet) {
return dry * max(1.0 - 0.38 * wet, 0.08);
}


float4 model_wet_color_with_water(float4 dry, float3 world_normal, float3 world_position, float water_wet) {
if ((!ENABLE_MODEL_WET)) {
        return dry;
    }
    
    
    let wet = max(model_wetness(world_normal), clamp(water_wet, 0.0, 1.0));
    if ((wet <= 0.001)) {
        return dry;
    }
    let lit = model_wet_albedo(dry.rgb, wet);
    let n = normalize(world_normal);
    let v = normalize(camera.camera_pos_time.xyz - world_position);
    let n_dot_v = max(dot(n, v), 0.0);

    let fresnel = 0.02 + 0.98 * pow(1.0 - n_dot_v, 5.0);
    var sheen = float3(dot(lit, MODEL_WET_LUMA) * fresnel * wet * 0.55);

    
    
    
    
    
    let sun = entity_lighting.weather_sun_radiance.rgb * entity_lighting.weather_sun_direction.w;
    if ((max(sun.r, max(sun.g, sun.b)) > 0.001)) {
        let l = normalize(-entity_lighting.weather_sun_direction.xyz);
        sheen += sun * (water_specular(n, v, l, 0.22) * wet * 0.6);
    }
    
    
    return float4(lit + sheen, dry.a);
}


float4 studio_light_sample(uint index, float3 position) {
let pr = entity_lighting.studio_lights[index * 4u];
    let di = entity_lighting.studio_lights[index * 4u + 2u];
    let shape = entity_lighting.studio_lights[index * 4u + 3u];
    let delta = pr.xyz - position;
    let distance = max(length(delta), 0.0001);
    let direction = delta / distance;
    let attenuation = pow(max(1.0 - distance / max(pr.w, 1.0), 0.0), 2.0);
    var cone = 1.0;
    if ((shape.y > 0.5)) {
        let cosine = dot(-direction, di.xyz);
        let t = clamp((cosine - shape.x) / max(di.w - shape.x, 0.00001), 0.0, 1.0);
        cone = t * t * (3.0 - 2.0 * t);
    }
    return float4(direction, attenuation * cone);
}


float4 studio_light_color(float4 base, float4 albedo, float3 normal, float3 position) {
let count = min(entity_lighting.values.z, 32u);
    
    
    if ((entity_lighting.values.w == 0u && count == 0u)) { return base; }
    let n = normalize(normal);
    var radiance = float3(0.0);
    if ((entity_lighting.values.w != 0u)) {
        let sunlight = max(dot(n, normalize(entity_lighting.studio_sun_direction.xyz)), 0.0);
        radiance += entity_lighting.studio_ambient.rgb * entity_lighting.studio_ambient.a;
        radiance += entity_lighting.studio_sun.rgb * entity_lighting.studio_sun.a * sunlight;
    }
    for (var i = 0u; i < count; i += 1u) {
        let ci = entity_lighting.studio_lights[i * 4u + 1u];
        let light = studio_light_sample(i, position);
        radiance += ci.rgb * ci.a * light.w * max(dot(n, light.xyz), 0.0);
    }
    if ((entity_lighting.values.w != 0u)) {
        
        
        
        return float4(albedo.rgb * radiance, base.a);
    }
    return float4(base.rgb + albedo.rgb * radiance, base.a);
}


float model_sky_authored_sun_share(float3 world_position, float3 n) {
if ((entity_lighting.values.x != 2u || entity_irradiance_info.volume_enabled_pad.x < 0.5)) {
        return 0.0;
    }
    let probe = (mul(float4(world_position, 1.0), entity_irradiance_info.light_from_world)).xyz;
    let falloff = max(entity_irradiance_info.falloff_intensity.xyz, float3(0.0001));
    let weights = clamp((float3(1.0) - 2.0 * abs(probe)) / (2.0 * falloff),
        float3(0.0), float3(1.0));
    if ((min(min(weights.x, weights.y), weights.z) <= 0.0)) { return 0.0; }
    let resolution = float3(textureDimensions(entity_irradiance_volume));
    let cells = resolution / float3(1.0, 2.0, 3.0);
    let stp = clamp((probe + float3(0.5)) * cells, float3(0.5), cells - float3(0.5));
    let uvw = stp / resolution;
    let neg = djk_select(float3(0.0), float3(0.5), n < float3(0.0));
    let x = textureSampleLevel(entity_irradiance_volume, entity_irradiance_sampler,
        uvw + float3(0.0, neg.x, 0.0), 0.0).a;
    let y = textureSampleLevel(entity_irradiance_volume, entity_irradiance_sampler,
        uvw + float3(0.0, neg.y, 1.0 / 3.0), 0.0).a;
    let z = textureSampleLevel(entity_irradiance_volume, entity_irradiance_sampler,
        uvw + float3(0.0, neg.z, 2.0 / 3.0), 0.0).a;
    let w = n*n;
    return clamp((x*w.x+y*w.y+z*w.z)*2.0,0.0,1.0);
}


float3 sky_world_model_gain_with_share(float3 normal, float3 world_position, float authored_share) {
let direct = entity_lighting.sky_world[6];
    if ((direct.w <= 0.0)) { return float3(1.0); }
    let n = normal * rsqrt(max(dot(normal, normal), 1e-12));
    let w = n * n;
    let ambient = djk_select(entity_lighting.sky_world[1].rgb, entity_lighting.sky_world[0].rgb, n.x >= 0.0) * w.x
        + djk_select(entity_lighting.sky_world[3].rgb, entity_lighting.sky_world[2].rgb, n.y >= 0.0) * w.y
        + djk_select(entity_lighting.sky_world[5].rgb, entity_lighting.sky_world[4].rgb, n.z >= 0.0) * w.z;
    let incidence = max(dot(n, entity_lighting.sky_world[7].xyz), 0.0);
    var visibility = 1.0;
    if (incidence > 0.0 && any(direct.rgb > float3(0.0))) {
        visibility = model_celestial_visibility(world_position, n);
    }
    let full_gain = clamp(ambient + direct.rgb * incidence * visibility, float3(0.0), float3(4.0));
    var share = 1.0;
    if (entity_lighting.sky_world[7].w > 0.5) {
        share = authored_share;
        if (authored_share < 0.0) { share = model_sky_authored_sun_share(world_position, n); }
    }
    return lerp(float3(1.0), full_gain, direct.w * share);
}


float3 sky_world_model_gain(float3 normal, float3 world_position) {
return sky_world_model_gain_with_share(normal, world_position, -1.0);
}


float model_celestial_cascade(float3 world, float3 normal, int index) {
let settings = model_celestial;
    let offset = normal * (settings.bevy_params.y * settings.cascade_texel_sizes[uint(index)])
        - normalize(settings.light_direction_enabled.xyz) * settings.bevy_params.x;
    let clip = mul(float4(world + offset, 1.0), settings.view_proj[uint(index)]);
    if (clip.w <= 0.0) { return 1.0; }
    let ndc = clip.xyz / clip.w;
    if (any(abs(ndc.xy) > float2(1.0)) || ndc.z <= 0.0 || ndc.z >= 1.0) { return 1.0; }
    let uv = ndc.xy * float2(0.5, -0.5) + float2(0.5);
    var visibility = textureSampleCompareLevel(model_celestial_depth, model_celestial_sampler, uv, index, ndc.z);
    if (settings.params.w > 1.5 && textureNumLayers(model_celestial_depth) >= 9u) {
        visibility = min(visibility, textureSampleCompareLevel(model_celestial_depth, model_celestial_sampler, uv, index + 5, ndc.z));
    }
    return visibility;
}


float model_celestial_visibility(float3 world, float3 normal) {
let settings = model_celestial;
    if (settings.light_direction_enabled.w < 0.5 || textureNumLayers(model_celestial_depth) < 4u) { return 1.0; }
    let depth = max(dot(world - camera.camera_pos_time.xyz, normalize(settings.camera_forward.xyz)), 0.0);
    var index = 0;
    if (depth > settings.split_depths.x) { index = 1; }
    if (depth > settings.split_depths.y) { index = 2; }
    if (depth > settings.split_depths.z) { index = 3; }
    if (depth > settings.split_depths[uint(index)]) { return 1.0; }
    var visibility = model_celestial_cascade(world, normal, index);
    if (index < 3) {
        let far = settings.split_depths[uint(index)];
        let start = (1.0 - settings.bevy_params.z) * far;
        if (depth >= start) {
            visibility = lerp(visibility, model_celestial_cascade(world, normal, index + 1),
                clamp((depth - start) / max(far - start, 1e-5), 0.0, 1.0));
        }
    }
    return lerp(1.0, visibility, clamp(settings.params.z, 0.0, 1.0));
}


float4 model_irradiance_sample(float3 world_position, float3 normal_in) {
if ((entity_irradiance_info.volume_enabled_pad.x < 0.5)) {
        return float4(float3(1.0), 0.0);
    }
    let probe_space_pos =
        (mul(float4(world_position, 1.0), entity_irradiance_info.light_from_world)).xyz;
    let falloff = max(entity_irradiance_info.falloff_intensity.xyz, float3(0.0001));
    let axis_weights = clamp(
        (float3(1.0) - 2.0 * abs(probe_space_pos)) / (2.0 * falloff),
        float3(0.0), float3(1.0));
    let weight = min(min(axis_weights.x, axis_weights.y), axis_weights.z);
    if ((weight == 0.0)) { return float4(float3(1.0), 0.0); }

    let atlas_resolution = float3(textureDimensions(entity_irradiance_volume));
    let resolution = atlas_resolution / float3(1.0, 2.0, 3.0);
    
    
    let stp = clamp((probe_space_pos + float3(0.5)) * resolution,
                    float3(0.5), resolution - float3(0.5));
    let uvw = stp / atlas_resolution;
    let n = normalize(normal_in);
    let neg_offset = djk_select(float3(0.0), float3(0.5), n < float3(0.0));
    let face_x = textureSampleLevel(entity_irradiance_volume, entity_irradiance_sampler,
                                   uvw + float3(0.0, neg_offset.x, 0.0), 0.0);
    let face_y = textureSampleLevel(entity_irradiance_volume, entity_irradiance_sampler,
                                   uvw + float3(0.0, neg_offset.y, 1.0 / 3.0), 0.0);
    let face_z = textureSampleLevel(entity_irradiance_volume, entity_irradiance_sampler,
                                   uvw + float3(0.0, neg_offset.z, 2.0 / 3.0), 0.0);
    
    
    let remove = clamp(entity_lighting.sky_world[6].w, 0.0, 1.0);
    let rgb_x = face_x.rgb * (1.0 - face_x.a * remove);
    let rgb_y = face_y.rgb * (1.0 - face_y.a * remove);
    let rgb_z = face_z.rgb * (1.0 - face_z.a * remove);
    let nn = n * n;
    
    
    
    let rgb = max((rgb_x * nn.x + rgb_y * nn.y + rgb_z * nn.z)
               * entity_irradiance_info.falloff_intensity.w, float3(0.0));
    let share = clamp((face_x.a*nn.x + face_y.a*nn.y + face_z.a*nn.z)*2.0, 0.0, 1.0);
    return float4(rgb, share);
}


float3 model_indirect_probe_light(float3 world_position, float3 normal_in) {
if (entity_indirect_info.volume_enabled_pad.x < 0.5 || entity_lighting.values.x != 2u || entity_lighting.values.w != 0u) { return float3(0.0); }
    let probe = (mul(float4(world_position,1.0), entity_indirect_info.light_from_world)).xyz;
    if (any(abs(probe) > float3(0.5))) { return float3(0.0); }
    let atlas = float3(textureDimensions(entity_indirect_probes));
    let cells = atlas / float3(1.0,2.0,3.0);
    let uvw = clamp((probe+0.5)*cells,float3(0.5),cells-0.5)/atlas;
    let n = normalize(normal_in);
    let neg = djk_select(float3(0.0),float3(0.5),n<float3(0.0));
    let x = textureSampleLevel(entity_indirect_probes,entity_irradiance_sampler,uvw+float3(0.0,neg.x,0.0),0.0);
    let y = textureSampleLevel(entity_indirect_probes,entity_irradiance_sampler,uvw+float3(0.0,neg.y,1.0/3.0),0.0);
    let z = textureSampleLevel(entity_indirect_probes,entity_irradiance_sampler,uvw+float3(0.0,neg.z,2.0/3.0),0.0);
    
    
    let w=n*n;
    return max(x.rgb/max(x.a,0.05)*w.x+y.rgb/max(y.a,0.05)*w.y+z.rgb/max(z.a,0.05)*w.z,float3(0.0));
}
#include "djk_shared/helpers__rt_rand_f_e8d86fbe700d.slang"
#include "djk_shared/materials__rt_alpha_repeat_coord_fbe5fe8928ba.slang"


float3 rt_candidate_glass_throughput(RayIntersection candidate) {
let geometry_index = candidate.instance_custom_data + candidate.geometry_index;
    let geometry = rt_alpha_geometries[geometry_index];
    let material = rt_alpha_materials[geometry.values.z];
    let first_index = geometry.values.y + candidate.primitive_index * 3u;
    let first_vertex = geometry.values.x;
    let i0 = first_vertex + rt_alpha_indices[first_index];
    let i1 = first_vertex + rt_alpha_indices[first_index + 1u];
    let i2 = first_vertex + rt_alpha_indices[first_index + 2u];
    let v0 = rt_alpha_vertices[i0];
    let v1 = rt_alpha_vertices[i1];
    let v2 = rt_alpha_vertices[i2];
    let bary = float3(
        1.0 - candidate.barycentrics.x - candidate.barycentrics.y,
        candidate.barycentrics.x,
        candidate.barycentrics.y
    );
    let object_position = v0.position_u.xyz * bary.x
        + v1.position_u.xyz * bary.y
        + v2.position_u.xyz * bary.z;
    let object_normal = v0.normal_v.xyz * bary.x
        + v1.normal_v.xyz * bary.y
        + v2.normal_v.xyz * bary.z;
    let base_uv = float2(
        v0.position_u.w * bary.x + v1.position_u.w * bary.y + v2.position_u.w * bary.z,
        v0.normal_v.w * bary.x + v1.normal_v.w * bary.y + v2.normal_v.w * bary.z
    );
    let lightmap_uv = v0.lightmap_alpha.xy * bary.x
        + v1.lightmap_alpha.xy * bary.y
        + v2.lightmap_alpha.xy * bary.z;
    let vertex_alpha = v0.lightmap_alpha.z * bary.x
        + v1.lightmap_alpha.z * bary.y
        + v2.lightmap_alpha.z * bary.z;
    let world_position = mul(float4(object_position, 1.0), candidate.object_to_world);
    let world_normal = mul(float4(object_normal, 0.0), candidate.object_to_world);
    let uv = rt_alpha_generated_uv(material, base_uv, lightmap_uv, world_position, world_normal);
    var alpha_multiplier = material.color.a;
    
    
    if (((material.header.z & MATERIAL_FLAG_ALPHA_VERTEX) != 0u)) {
        alpha_multiplier *= vertex_alpha;
    } else if (((material.header.z & MATERIAL_FLAG_ALPHA_ONE_MINUS_VERTEX) != 0u)) {
        alpha_multiplier *= (1.0 - vertex_alpha);
    }
    let sampled = rt_sample_rgba(material.djk_texture.x, uv);
    let alpha = clamp(sampled.a * alpha_multiplier, 0.0, 1.0);
    
    
    let opacity = djk_select(alpha, 0.25, alpha >= 0.98 || material.djk_texture.z != 0u);
    let srgb = clamp(sampled.rgb, float3(0.0), float3(1.0));
    let djk_linear = djk_select(srgb / 12.92, pow((srgb + 0.055) / 1.055, float3(2.4)), srgb > float3(0.04045));
    return clamp(djk_linear * material.color.rgb, float3(0.0), float3(1.0)) * (1.0 - opacity);
}


float3 rt_trace_shadow_query(float3 origin, float3 direction_to_light, float max_distance, bool colored) {
if ((max_distance <= 0.25)) { return float3(1.0); }
    RayQuery<RAY_FLAG_NONE> query;
    let ray_flags = djk_select(0x204u, 0x200u, colored);
    { RayDesc djk_ray; djk_ray.Origin = origin; djk_ray.Direction = direction_to_light; djk_ray.TMin = 0.25; djk_ray.TMax = max_distance; query.TraceRayInline(rt_shadow_scene, ray_flags, 0x03u, djk_ray); };
    var throughput = float3(1.0);
    while (true) {
        let has_candidate = query.Proceed();
        if ((!has_candidate)) { break; }
        RayIntersection candidate = (RayIntersection)0;
if ((query.CandidateType() == CANDIDATE_NON_OPAQUE_TRIANGLE)) { candidate.kind = 1u; candidate.instance_custom_data = query.CandidateInstanceID(); candidate.geometry_index = query.CandidateGeometryIndex(); candidate.primitive_index = query.CandidatePrimitiveIndex(); candidate.barycentrics = query.CandidateTriangleBarycentrics(); candidate.object_to_world = query.CandidateObjectToWorld4x3(); candidate.t = query.CandidateTriangleRayT(); }
        if ((candidate.kind == 1u)) {
            let geometry = rt_alpha_geometries[candidate.instance_custom_data + candidate.geometry_index];
            let material = rt_alpha_materials[geometry.values.z];
            if ((colored && material.djk_texture.y != 0u)) {
                throughput *= rt_candidate_glass_throughput(candidate);
                if ((all(throughput < float3(0.001)))) {
                    throughput = float3(0.0);
                    query.Abort();
                    break;
                }
            } else if ((rt_alpha_candidate_blocks(candidate))) {
                query.CommitNonOpaqueTriangleHit();
                query.Abort();
            }
        }
    }
    RayIntersection hit = (RayIntersection)0;
if ((query.CommittedStatus() != COMMITTED_NOTHING)) { hit.kind = uint(query.CommittedStatus()); hit.instance_custom_data = query.CommittedInstanceID(); hit.geometry_index = query.CommittedGeometryIndex(); hit.primitive_index = query.CommittedPrimitiveIndex(); hit.barycentrics = query.CommittedTriangleBarycentrics(); hit.object_to_world = query.CommittedObjectToWorld4x3(); hit.t = query.CommittedRayT(); }
    return djk_select(throughput, float3(0.0), hit.kind != 0u);
}


float3 rt_local_shadow_rgb(PointLight light, float3 world_position, float3 normal) {
let colored = (lighting_settings.feature_flags.z & 0x200u) != 0u;
    if ((!ENABLE_LOCAL_SHADOWS || camera.render_flags.x != 0u || light.shadow.w < 0.5)) { return float3(1.0); }
    let delta = light.position_radius.xyz - world_position;
    let distance_sq = dot(delta, delta);
    let radius = max(light.position_radius.w, 0.0);
    if ((distance_sq <= 1e-8 || distance_sq >= radius * radius)) { return float3(1.0); }
    let distance = sqrt(distance_sq);
    let direction = djk_select(delta * rsqrt(distance_sq), delta / distance, colored);
    let ndotl = max(dot(normal, direction), 0.0);
    if ((ENABLE_MAP_LIGHT_SIMULATION && light.shadow.y > 0.5)) {
        let scalar = q3map_light_scalar(light, distance, q3map_surface_angle(light, ndotl));
        if ((!q3map_fast_contribution_visible(scalar))) { return float3(1.0); }
    } else if ((ndotl <= 0.0 || light.color_intensity.a == 0.0)) {
        return float3(1.0);
    }
    if ((emitter_visibility(light, direction) <= 0.0)) { return float3(1.0); }
    let surface_normal = normal * rsqrt(max(dot(normal, normal), 1e-12));
    let oriented = djk_select(-surface_normal, surface_normal, dot(surface_normal, direction) >= 0.0);
    let origin = world_position + oriented * min(0.5, distance * 0.25);
    let to_emitter = light.position_radius.xyz - origin;
    let remaining = length(to_emitter);
    if ((remaining <= 0.5)) { return float3(1.0); }
    
    let transmission = rt_trace_shadow_query(origin, to_emitter / remaining, remaining - 0.25, colored);
    if ((!colored)) {
        return transmission;
    }
    if (((lighting_settings.feature_flags.z & 0x400u) != 0u)) {
        return djk_select(float3(1.0), float3(1.0, 0.05, 0.8),
            any(transmission < float3(0.995)));
    }
    if (((lighting_settings.feature_flags.z & 0x800u) != 0u)) {
        return float3(1.0) - transmission;
    }
    return transmission;
}


float rt_trace_shadow_visibility(float3 origin, float3 direction_to_light, float max_distance) {
return rt_trace_shadow_query(origin, direction_to_light, max_distance, false).x;
}


float ray_traced_local_shadow_visibility(PointLight light, float3 world_position, float3 normal) {
if ((!ENABLE_LOCAL_SHADOWS || camera.render_flags.x != 0u || light.shadow.w < 0.5)) {
        return 1.0;
    }
    let delta = light.position_radius.xyz - world_position;
    let distance_squared = dot(delta, delta);
    let radius = max(light.position_radius.w, 0.0);
    if ((distance_squared <= 1e-8 || distance_squared >= radius * radius)) {
        return 1.0;
    }
    let direction = delta * rsqrt(distance_squared);
    
    
    
    let ndotl = max(dot(normal, direction), 0.0);
    if ((ENABLE_MAP_LIGHT_SIMULATION && light.shadow.y > 0.5)) {
        let scalar = q3map_light_scalar(light, sqrt(distance_squared), q3map_surface_angle(light, ndotl));
        if ((!q3map_fast_contribution_visible(scalar))) {
            return 1.0;
        }
    } else if ((ndotl <= 0.0 || light.color_intensity.a == 0.0)) {
        return 1.0;
    }
    if ((emitter_visibility(light, direction) <= 0.0)) {
        return 1.0;
    }
    return rt_trace_local_visibility(light, world_position, normal);
}


float rt_trace_local_visibility(PointLight light, float3 world_position, float3 normal) {
let delta = light.position_radius.xyz - world_position;
    let distance_squared = dot(delta, delta);
    let radius = max(light.position_radius.w, 0.0);
    if ((distance_squared <= 1e-8 || distance_squared >= radius * radius)) { return 1.0; }
    let direction = delta * rsqrt(distance_squared);
    let surface_normal = normal * rsqrt(max(dot(normal, normal), 1e-12));
    let oriented_normal = djk_select(-surface_normal, surface_normal, dot(surface_normal, direction) >= 0.0);
    
    
    let origin = world_position + oriented_normal * min(0.5, sqrt(distance_squared) * 0.25);
    let to_emitter = light.position_radius.xyz - origin;
    let distance = length(to_emitter);
    if ((distance <= 0.5)) {
        return 1.0;
    }
    return rt_trace_shadow_visibility(origin, to_emitter / distance, distance - 0.25);
}


float sample_local_shadow_visibility(PointLight light, float3 world_position, float3 receiver_normal) {
if ((!ENABLE_LOCAL_SHADOWS || lighting_settings.local_shadows.x == 0u || light.shadow.x < 0.5)) {
        return 1.0;
    }
    let from_light = world_position - light.position_radius.xyz;
    let radial_distance = length(from_light);
    let far_plane = max(light.position_radius.w, LOCAL_SHADOW_NEAR + 1.0);
    if ((radial_distance <= LOCAL_SHADOW_NEAR || radial_distance >= far_plane)) {
        return 1.0;
    }
    let abs_delta = abs(from_light);
    let major_distance = max(max(abs_delta.x, abs_delta.y), abs_delta.z);
    if ((major_distance <= LOCAL_SHADOW_NEAR)) {
        return 1.0;
    }
    let direction = from_light / radial_distance;
    let to_light = -direction;
    let slope = 1.0 - max(dot(normalize(receiver_normal), to_light), 0.0);
    
    
    let biased_distance=max(major_distance-(0.5+1.0*slope),LOCAL_SHADOW_NEAR);
    let depth_ref = far_plane / (far_plane - LOCAL_SHADOW_NEAR)
        - (far_plane * LOCAL_SHADOW_NEAR) / ((far_plane - LOCAL_SHADOW_NEAR) * biased_distance);
    let helper = djk_select(float3(1.0, 0.0, 0.0), float3(0.0, 1.0, 0.0), abs(direction.y) < 0.9);
    let tangent = normalize(cross(direction, helper));
    let bitangent = normalize(cross(direction, tangent));
    let spread = 1.6 / float(max(lighting_settings.local_shadows.z, 1u));
    let shadow_index = uint(light.shadow.x - 1.0);
    var visibility = 0.0;
    visibility += textureSampleCompareLevel(local_shadow_texture, local_shadow_sampler, direction + tangent * spread + bitangent * spread, shadow_index, depth_ref);
    visibility += textureSampleCompareLevel(local_shadow_texture, local_shadow_sampler, direction - tangent * spread + bitangent * spread, shadow_index, depth_ref);
    visibility += textureSampleCompareLevel(local_shadow_texture, local_shadow_sampler, direction + tangent * spread - bitangent * spread, shadow_index, depth_ref);
    visibility += textureSampleCompareLevel(local_shadow_texture, local_shadow_sampler, direction - tangent * spread - bitangent * spread, shadow_index, depth_ref);
    return visibility * 0.25;
}


bool baked_local_moving_maybe(PointLight light, float3 position) {
if (!ENABLE_LOCAL_SHADOWS || (lighting_settings.baked_sun_debug_mode.w & 1u) == 0u || light.shadow.x < 0.5) { return false; }
    if (light.shape.x < 0.0) {
        let d=position-light.position_radius.xyz; let a=abs(d);
        var face=djk_select(1u,0u,d.x>=0.0);
        if (a.y>a.x && a.y>=a.z) { face=djk_select(3u,2u,d.y>=0.0); }
        if (a.z>a.x && a.z>a.y) { face=djk_select(5u,4u,d.z>=0.0); }
        let packed = uint(-light.shape.x - 1.0);
        if ((packed & (1u << face)) == 0u) { return false; }
        
        
        
        let octants = (packed >> 6u) & 255u;
        if (octants != 0u) {
            let octant = djk_select(0u, 1u, d.x >= 0.0)
                | djk_select(0u, 2u, d.y >= 0.0)
                | djk_select(0u, 4u, d.z >= 0.0);
            if ((octants & (1u << octant)) == 0u) { return false; }
        }
    }
    return true;
}


float baked_local_moving_visibility(PointLight light, float3 position, float3 normal) {
if (!baked_local_moving_maybe(light,position)) { return 1.0; }
    var moving=light;
    let cubes=textureNumLayers(local_shadow_texture);
    if (cubes < 16u) { return 1.0; }
    moving.shadow.x += 8.0;
    return sample_local_shadow_visibility(moving,position,normal);
}


float local_light_shadow_visibility(PointLight light, float3 world_position, float3 receiver_normal) {
if ((ENABLE_RAY_TRACED_SHADOWS && light.shadow.w >= 0.5)) {
        return ray_traced_local_shadow_visibility(light, world_position, receiver_normal);
    }
    let stationary=sample_local_shadow_visibility(light,world_position,receiver_normal);
    if ((lighting_settings.baked_sun_debug_mode.w & 1u) == 0u) { return stationary; }
    return min(stationary,baked_local_moving_visibility(light,world_position,receiver_normal));
}


float3 local_light_shadow_rgb(PointLight light, float3 world_position, float3 receiver_normal) {
if ((ENABLE_RAY_TRACED_SHADOWS && light.shadow.w >= 0.5)) {
        return rt_local_shadow_rgb(light, world_position, receiver_normal);
    }
    let opaque_visibility = local_light_shadow_visibility(light, world_position, receiver_normal);
    if ((opaque_visibility <= 0.0)) { return float3(0.0); }
    let transmission = raster_glass_throughput(light, world_position);
    if (((lighting_settings.feature_flags.z & 0x400u) != 0u)) {
        return djk_select(float3(1.0), float3(1.0, 0.05, 0.8),
            any(transmission < float3(0.995))) * opaque_visibility;
    }
    if (((lighting_settings.feature_flags.z & 0x800u) != 0u)) {
        return (float3(1.0) - transmission) * opaque_visibility;
    }
    return float3(opaque_visibility) * transmission;
}


float q3map_effective_distance(PointLight light, float distance_to_light) {
let extra_distance = max(light.shadow.z, 0.0);
    return max(16.0, sqrt(distance_to_light * distance_to_light + extra_distance * extra_distance));
}


float q3map_surface_angle(PointLight light, float ndotl) {
if ((light.shadow.y <= 0.5)) {
        return ndotl;
    }
    
    
    if ((light.emitter.w > -1.5)) {
        return 1.0;
    }
    var angle = ndotl;
    if ((light.emitter.w < -2.0001)) {
        let angle_scale = max(-light.emitter.w - 2.0, 1.0e-5);
        angle = min(angle / angle_scale, 1.0);
    }
    return max(angle, 0.0);
}


float local_light_attenuation(PointLight light, float distance_to_light) {
let radius = max(light.position_radius.w, 1.0);
    if ((light.shadow.y < 0.0)) {
        
        let ratio = distance_to_light / radius;
        return pow(max(1.0 - ratio * ratio, 0.0), -light.shadow.y);
    }
    if ((light.shadow.w >= 0.5)) {
        
        
        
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


float q3map_light_scalar(PointLight light, float distance_to_light, float surface_angle) {
let intensity = light.color_intensity.a;
    let distance = q3map_effective_distance(light, distance_to_light);
    if ((light.shadow.y > 1.5)) {
        
        
        return max(intensity * surface_angle / (distance * distance), 0.0);
    }
    if ((light.shadow.y > 0.5)) {
        
        
        
        
        let radius = max(light.position_radius.w, 1.0);
        return intensity * (1.0 / 8000.0) * max(surface_angle - distance / radius, 0.0);
    }
    return 0.0;
}


bool q3map_fast_contribution_visible(float light_scalar) {
return light_scalar > (1.0 / 255.0);
}


float local_light_surface_scale(PointLight light) {
if ((light.shadow.y < 0.0)) {
        return 0.318309886; 
    }
    if ((ENABLE_MAP_LIGHT_SIMULATION && light.shadow.y > 0.5)) {
        return 1.0;
    }
    return 0.35;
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


ClusterRecord cluster_for_fragment(VertexOut input) {
let width = max(lighting_settings.values.z, 1u);
    let height = max(lighting_settings.values.w, 1u);
    let tile_x = min(uint(input.clip_position.x / float(width) * float(CLUSTER_X)), CLUSTER_X - 1u);
    let tile_y = min(uint(input.clip_position.y / float(height) * float(CLUSTER_Y)), CLUSTER_Y - 1u);
    let depth = max(distance(camera.camera_pos_time.xyz, input.world_position), CLUSTER_NEAR);
    let z_fraction = clamp(
        log(depth / CLUSTER_NEAR) / log(CLUSTER_FAR / CLUSTER_NEAR),
        0.0,
        0.999999
    );
    let slice = min(uint(z_fraction * float(CLUSTER_Z)), CLUSTER_Z - 1u);
    let cluster_index = slice * CLUSTER_X * CLUSTER_Y + tile_y * CLUSTER_X + tile_x;
    return light_clusters[cluster_index];
}


float3 raster_glass_throughput(PointLight light, float3 receiver) {
if (((lighting_settings.feature_flags.z & 0x200u) == 0u
        || lighting_settings.local_shadows.x == 0u || light.shadow.x < 0.5)) {
        return float3(1.0);
    }
    let slot_index = uint(light.shadow.x - 1.0);
    if ((slot_index >= djk_length_raster_glass_slots())) { return float3(1.0); }
    let count = min(raster_glass_slots[slot_index].header.x, 64u);
    if ((count == 0u)) { return float3(1.0); }
    let ray = receiver - light.position_radius.xyz;
    let distance = length(ray);
    if ((distance < 0.5 || distance > light.position_radius.w)) { return float3(1.0); }
    let direction = ray / distance;
    var throughput = float3(1.0);
    for (var i = 0u; i < count; i += 1u) {
        let triangle = raster_glass_slots[slot_index].triangles[i];
        let e1 = triangle.b.xyz - triangle.a.xyz;
        let e2 = triangle.c.xyz - triangle.a.xyz;
        let p = cross(direction, e2);
        let determinant = dot(e1, p);
        if ((abs(determinant) <= 0.0000001)) { continue; }
        let inv = 1.0 / determinant;
        let t = light.position_radius.xyz - triangle.a.xyz;
        let u = dot(t, p) * inv;
        if ((u < 0.00001 || u > 0.99999)) { continue; }
        let q = cross(t, e1);
        let v = dot(direction, q) * inv;
        if ((v < 0.00001 || u + v > 0.99999)) { continue; }
        let hit = dot(e2, q) * inv;
        
        
        if ((hit < 0.25 || hit > distance - 0.25)) { continue; }
        let color = triangle.color_a.rgb * (1.0 - u - v)
                  + triangle.color_b.rgb * u + triangle.color_c.rgb * v;
        throughput *= clamp(color, float3(0.0), float3(1.0));
        if ((all(throughput < float3(0.001)))) { return float3(0.0); }
    }
    return throughput;
}


uint rt_ray_rate() {
return clamp(rt_shadow_flags.flags.w, 1u, 4u);
}


void rt_ris_update(inout RtRisReservoir reservoir, PointLight light, float3 contribution, float3 specular, inout uint rng) {
reservoir.count += 1u;
    if ((all(contribution == float3(0.0)) && all(specular == float3(0.0)))) { return; }
    if ((reservoir.weight_sum == 0.0)) {
        
        
        
        
        reservoir.selected_target_function = 1.0;
        reservoir.weight_sum = -1.0;
        reservoir.light = light;
        reservoir.contribution = contribution;
        reservoir.specular = specular;
        return;
    }
    if ((reservoir.weight_sum < 0.0)) {
        let first_target = dot(abs(reservoir.contribution) + abs(reservoir.specular), float3(0.2126, 0.7152, 0.0722));
        reservoir.weight_sum = first_target;
        reservoir.selected_target_function = first_target;
    }
    
    
    let target_function = dot(abs(contribution) + abs(specular), float3(0.2126, 0.7152, 0.0722));
    if ((target_function <= 0.0)) { return; }
    let resampling_weight = target_function;
    reservoir.weight_sum += resampling_weight;
    if ((rt_rand_f(rng) * reservoir.weight_sum < resampling_weight)) {
        reservoir.selected_target_function = target_function;
        reservoir.light = light;
        reservoir.contribution = contribution;
        reservoir.specular = specular;
    }
}


float rt_ris_unbiased_weight(RtRisReservoir reservoir) {
if ((reservoir.selected_target_function <= 0.0)) { return 0.0; }
    if ((reservoir.weight_sum < 0.0)) { return 1.0; }
    return reservoir.weight_sum / reservoir.selected_target_function;
}


float3 rt_ris_candidate_shadow_rgb(PointLight light, float3 position, float3 normal) {
if ((ENABLE_RAY_TRACED_SHADOWS && light.shadow.w >= 0.5)) { return float3(1.0); }
    return local_light_shadow_rgb(light, position, normal);
}


float4 rt_model_color(VertexOut input, float4 tex) {
let base = model_lit_surface(input, tex, input.color.a);
    if ((camera.render_flags.x != 0u || lighting_settings.values.x == 0u || lighting_settings.values.y == 0u)) {
        return base;
    }
    let normal = input.normal * rsqrt(max(dot(input.normal, input.normal), 1e-12));
    let cluster = cluster_for_fragment(input);
    var irradiance = float3(0.0);
    
    RtRisReservoir rt_reservoir = (RtRisReservoir)0;
    var rt_rng = rt_emitter_seed(input) ^ 0x6A09E667u;
    for (var i = 0u; i < min(cluster.count, 64u); i += 1u) {
        let rt_source = dynamic_lights[cluster.indices[i]];
        let rt_count = rt_local_sample_count(rt_source);
        let rt_seed = rt_emitter_seed(input);
        for (var rt_sample_index = 0u; rt_sample_index < rt_count; rt_sample_index += 1u) {
            let rt_light = rt_sample_local_emitter_seed(rt_source, input, cluster.indices[i], rt_sample_index, rt_count, rt_seed);
            var rt_candidate_0 = float3(0.0);
            var rt_candidate_1 = float3(0.0);
            
            while (true) { 
        let light = rt_light;
        let delta = light.position_radius.xyz - input.world_position;
        let distance_squared = dot(delta, delta);
        let radius = max(light.position_radius.w, 0.0);
        if ((distance_squared <= 1e-8 || distance_squared >= radius * radius)) { break; }
        let distance_to_light = sqrt(distance_squared);
        let direction = delta / distance_to_light;
        let ndotl = max(dot(normal, direction), 0.0);
        var scalar = light.color_intensity.a * local_light_attenuation(light, distance_to_light)
            * ndotl * local_light_surface_scale(light);
        if ((ENABLE_MAP_LIGHT_SIMULATION && light.shadow.y > 0.5)) {
            scalar = q3map_light_scalar(light, distance_to_light, q3map_surface_angle(light, ndotl));
            if ((!q3map_fast_contribution_visible(scalar))) { break; }
        }
        scalar *= emitter_visibility(light, direction);
        if ((scalar <= 0.0)) { break; }
        rt_candidate_0 += light.color_intensity.rgb * scalar
            * rt_ris_candidate_shadow_rgb(light, input.world_position, normal);
    
                break;
            }
            if ((!ENABLE_RAY_TRACED_SHADOWS || rt_source.shadow.w < 0.5)) { irradiance += rt_candidate_0;
 } else {
                rt_ris_update(rt_reservoir, rt_light, rt_candidate_0, float3(0.0), rt_rng);
            }
            let rt_last = i + 1u == min(cluster.count, 64u) && rt_sample_index + 1u == rt_count;
            if ((rt_reservoir.count >= rt_ray_rate() || rt_last)) {
                if ((rt_reservoir.selected_target_function > 0.0)) {
                    let rt_visibility = rt_local_shadow_rgb(rt_reservoir.light, input.world_position, normal)
                        * rt_ris_unbiased_weight(rt_reservoir);
                    irradiance += rt_reservoir.contribution * rt_visibility;

                }
                rt_reservoir.count = 0u;
                rt_reservoir.weight_sum = 0.0;
                rt_reservoir.selected_target_function = 0.0;
            }
        }
    }

    return float4(base.rgb + tex.rgb * input.raw_color.rgb * irradiance, base.a);
}
