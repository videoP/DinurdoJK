// WP02 standalone source candidate; derived from live WGSL and composed helpers.
// See RESULTS.md for origin, ABI and unverified backend status.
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

#ifndef DJK_ENABLE_LEGACY_FOG
#define DJK_ENABLE_LEGACY_FOG false
#endif
static const bool ENABLE_LEGACY_FOG = DJK_ENABLE_LEGACY_FOG;

#ifndef DJK_FORCE_FOG_BLACK
#define DJK_FORCE_FOG_BLACK false
#endif
static const bool FORCE_FOG_BLACK = DJK_FORCE_FOG_BLACK;

#ifndef DJK_SPEC_ERASE_DEPTH_TOLERANCE
#define DJK_SPEC_ERASE_DEPTH_TOLERANCE 0.0
#endif
static const float SPEC_ERASE_DEPTH_TOLERANCE = DJK_SPEC_ERASE_DEPTH_TOLERANCE;

#ifndef DJK_ENABLE_SOURCE_MATERIAL
#define DJK_ENABLE_SOURCE_MATERIAL false
#endif
static const bool ENABLE_SOURCE_MATERIAL = DJK_ENABLE_SOURCE_MATERIAL;

struct BoneMatrix {
    float4 row0;
    float4 row1;
    float4 row2;
};

struct SkinDraw {
    float4 axis0;
    float4 axis1;
    float4 axis2;
    float4 origin;
    float4 color;
    uint4 params;
    float4 classic_ambient;
    float4 classic_directed;
    float4 classic_direction;
    float4 classic_sun_directed;
    float4 classic_sun_direction;
    float4 uv_xform;
    float4 uv_cross;
    float4 spec_light;
    float4 spec_viewer;
    float4 jiggle0;
    float4 jiggle1;
    float4 jiggle2;
    float4 jiggle3;
    float4 jiggle4;
    float4 source_phong;
    float4 source_fresnel;
    float4 water_bands0;
    float4 water_bands1;
    float4 water_base;
};

[[vk::binding(0, 0)]] ConstantBuffer<Camera> camera : register(b0, space0);
[[vk::binding(0, 1)]] Texture2D<float4> base_texture : register(t0, space1);
[[vk::binding(1, 1)]] SamplerState base_sampler : register(s1, space1);

[[vk::binding(3, 1)]] Texture2D<float4> normal_texture : register(t3, space1);

[[vk::binding(0, 3)]] Texture2D<float4> gore_damage : register(t0, space3);
[[vk::binding(1, 3)]] Texture2D<float4> gore_detail : register(t1, space3);
[[vk::binding(2, 3)]] Texture2D<float4> gore_metallic : register(t2, space3);
[[vk::binding(3, 3)]] SamplerState gore_sampler : register(s3, space3);
[[vk::binding(10, 3)]] TextureCube<float4> gore_reflection_probe : register(t10, space3);
[[vk::binding(11, 3)]] SamplerState gore_clamp_sampler : register(s11, space3);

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

[[vk::binding(2, 1)]] ConstantBuffer<EntityLightingSettings> entity_lighting : register(b2, space1);
[[vk::binding(0, 2)]] StructuredBuffer<BoneMatrix> bones : register(t0, space2);
[[vk::binding(1, 2)]] StructuredBuffer<SkinDraw> skin_draws : register(t1, space2);

struct SkinMotion {
    float4 axis0;
    float4 axis1;
    float4 axis2;
    float4 origin;
    uint4 params;
};
[[vk::binding(16, 3)]] StructuredBuffer<BoneMatrix> previous_bones : register(t16, space3);
[[vk::binding(17, 3)]] StructuredBuffer<SkinMotion> skin_motion : register(t17, space3);

struct VertexIn {
    [[vk::location(0)]] float3 position : TEXCOORD0;
    [[vk::location(1)]] float3 normal : TEXCOORD1;
    [[vk::location(2)]] float2 uv : TEXCOORD2;
    [[vk::location(3)]] uint4 bone_indices : TEXCOORD3;
    [[vk::location(4)]] float4 weights : TEXCOORD4;
    [[vk::location(5)]] uint weight_count : TEXCOORD5;
    [[vk::location(6)]] uint jiggle_region : TEXCOORD6;
    [[vk::location(7)]] float jiggle_weight : TEXCOORD7;
    [[vk::location(8)]] float jiggle_coord : TEXCOORD8;
};

struct VertexOut {
    float4 clip_position : SV_Position;
    [[vk::location(0)]] float2 uv : TEXCOORD0;
    [[vk::location(1)]] float3 normal : TEXCOORD1;
    [[vk::location(2)]] float4 color : TEXCOORD2;
    [[vk::location(3)]] float3 world_position : TEXCOORD3;
    [[vk::location(4)]] nointerpolation uint draw_index : TEXCOORD4;
    [[vk::location(5)]] float3 predator_local : TEXCOORD5;
    [[vk::location(6)]] nointerpolation float2 predator_grid : TEXCOORD6;
};

struct SourceLighting {
    float3 diffuse;
    float3 specular;
    float3 rim;
};

struct SkinGoreMaterial {
    float3 diffuse;
    float3 reflectance;
    float perceptual_roughness;
    float roughness;
    float grazing;
};

struct PrepassVertexOut {
    float4 clip_position : SV_Position;
    [[vk::location(0)]] float2 uv : TEXCOORD0;
    [[vk::location(1)]] float3 world_position : TEXCOORD1;
    [[vk::location(2)]] float3 normal : TEXCOORD2;
    [[vk::location(3)]] float heat_alpha : TEXCOORD3;
    [[vk::location(4)]] nointerpolation float disintegration_tag : TEXCOORD4;
    [[vk::location(5)]] float3 disintegration_hit : TEXCOORD5;
};

struct PrepassOut {
    [[vk::location(0)]] float linear_depth : SV_Target0;
    [[vk::location(1)]] float2 motion_vector : SV_Target1;
    [[vk::location(2)]] float4 reflection_policy : SV_Target2;
};

struct PrepassMotionVertexOut {
    float4 clip_position : SV_Position;
    [[vk::location(0)]] float2 uv : TEXCOORD0;
    [[vk::location(1)]] float3 world_position : TEXCOORD1;
    [[vk::location(2)]] float3 normal : TEXCOORD2;
    [[vk::location(3)]] float heat_alpha : TEXCOORD3;
    [[vk::location(4)]] float4 current_clip : TEXCOORD4;
    [[vk::location(5)]] float4 previous_clip : TEXCOORD5;
    [[vk::location(6)]] nointerpolation float disintegration_tag : TEXCOORD6;
    [[vk::location(7)]] float3 disintegration_hit : TEXCOORD7;
};

[[vk::binding(1, 0)]] Texture2D<float4> foliage_wind_noise : register(t1, space0);
[[vk::binding(2, 0)]] SamplerState foliage_wind_sampler : register(s2, space0);

struct WeatherSurfaceSettings {
    float4 amount_distance;
    float4 puddle;
    float4 occlusion_uv;
    uint4 occlusion_size;
    float4 look;
    float4 film_fade;
    float4 sun_direction;
    float4 sun_radiance;
    float4 wind;
    float4 wake_info;
    float4 wake_a[24];
    float4 wake_b[24];
};

static const float WEATHER_NO_COVER = -1.0e19;
static const float WEATHER_PI = 3.14159265359;

struct WeatherField {
    float exposure;
    float flat_area;
    float basin;
};

static const float WEATHER_SHELTER_GAIN = 2.0;

struct WeatherPuddle {
    float coverage;
    float depth;
    float damp;
};

#ifndef DJK_ENABLE_MODEL_WET
#define DJK_ENABLE_MODEL_WET true
#endif
static const bool ENABLE_MODEL_WET = DJK_ENABLE_MODEL_WET;

static const float3 MODEL_WET_LUMA = float3(0.2126, 0.7152, 0.0722);

static const bool LEGACY_ENCODED_BLEND = false;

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
[[vk::binding(7, 1)]] Texture2DArray<float> model_celestial_depth : register(t7, space1);
[[vk::binding(8, 1)]] SamplerComparisonState model_celestial_sampler : register(s8, space1);
[[vk::binding(9, 1)]] ConstantBuffer<ModelCelestialShadows> model_celestial : register(b9, space1);

struct ModelIrradianceVolumeSettings {
    float4x4 light_from_world;
    float4 falloff_intensity;
    float4 volume_enabled_pad;
};
[[vk::binding(4, 1)]] Texture3D<float4> entity_irradiance_volume : register(t4, space1);
[[vk::binding(5, 1)]] ConstantBuffer<ModelIrradianceVolumeSettings> entity_irradiance_info : register(b5, space1);
[[vk::binding(6, 1)]] SamplerState entity_irradiance_sampler : register(s6, space1);

[[vk::binding(10, 1)]] Texture3D<float4> entity_indirect_probes : register(t10, space1);
[[vk::binding(11, 1)]] ConstantBuffer<ModelIrradianceVolumeSettings> entity_indirect_info : register(b11, space1);
// Additive diffuse GI, E/pi, with per-face validity in alpha.
float3 model_indirect_probe_light(float3 world_position, float3 normal_in) {
    if (entity_indirect_info.volume_enabled_pad.x < 0.5 || entity_lighting.values.x != 2u || entity_lighting.values.w != 0u) return float3(0.0);
    let probe = mul(entity_indirect_info.light_from_world,float4(world_position,1.0)).xyz;
    if (any(abs(probe)>float3(0.5))) return float3(0.0);
    uint width,height,depth;
    entity_indirect_probes.GetDimensions(width,height,depth);
    let atlas=float3(width,height,depth);
    let lanes=entity_indirect_info.volume_enabled_pad.y > 0.5 ? 2.0 : 1.0;
    let cells=atlas/float3(lanes,2.0,3.0);
    let uvw=clamp((probe+0.5)*cells,float3(0.5),cells-0.5)/atlas;
    let n=normalize(normal_in);
    let neg=select(n<float3(0.0),float3(0.5),float3(0.0));
    let x=entity_indirect_probes.SampleLevel(entity_irradiance_sampler,uvw+float3(0.0,neg.x,0.0),0.0);
    let y=entity_indirect_probes.SampleLevel(entity_irradiance_sampler,uvw+float3(0.0,neg.y,1.0/3.0),0.0);
    let z=entity_indirect_probes.SampleLevel(entity_irradiance_sampler,uvw+float3(0.0,neg.z,2.0/3.0),0.0);
    let w=n*n;
    let first=x.rgb/max(x.a,0.05)*w.x+y.rgb/max(y.a,0.05)*w.y+z.rgb/max(z.a,0.05)*w.z;
    if (lanes < 1.5) return max(first,float3(0.0));
    let dx=entity_indirect_probes.SampleLevel(entity_irradiance_sampler,uvw+float3(0.5,neg.x,0.0),0.0);
    let dy=entity_indirect_probes.SampleLevel(entity_irradiance_sampler,uvw+float3(0.5,neg.y,1.0/3.0),0.0);
    let dz=entity_indirect_probes.SampleLevel(entity_irradiance_sampler,uvw+float3(0.5,neg.z,2.0/3.0),0.0);
    return max(first+dx.rgb/max(dx.a,0.05)*w.x+dy.rgb/max(dy.a,0.05)*w.y+dz.rgb/max(dz.a,0.05)*w.z,float3(0.0));
}


uint3 djk_dims_entity_irradiance_volume() { uint w, h, depth; entity_irradiance_volume.GetDimensions(w, h, depth); return uint3(w, h, depth); }
uint djk_levels_gore_reflection_probe() { uint w, h, mipCount; gore_reflection_probe.GetDimensions(0, w, h, mipCount); return mipCount; }
uint djk_layers_model_celestial_depth() { uint w, h, depth, mipCount; model_celestial_depth.GetDimensions(0, w, h, depth, mipCount); return depth; }

float specular_alpha(SkinDraw draw, float3 world, float3 world_normal) {
    if (draw.spec_light.w == 0.0) {
        return 1.0;
    }
    let normal = normalize(world_normal);
    let light_dir = normalize(draw.spec_light.xyz - world);
    let reflected = normal * (2.0 * dot(normal, light_dir)) - light_dir;
    let viewer = normalize(draw.spec_viewer.xyz - world);
    let l = dot(reflected, viewer);
    if (l < 0.0) {
        return 0.0;
    }
    let l2 = l * l;
    return min(l2 * l2, 1.0);
}

float3 transform_point(BoneMatrix bone, float3 point_) {
    let p = float4(point_, 1.0);
    return float3(dot(bone.row0, p), dot(bone.row1, p), dot(bone.row2, p));
}

float3 transform_vector(BoneMatrix bone, float3 vector_) {
    let v = float4(vector_, 0.0);
    return float3(dot(bone.row0, v), dot(bone.row1, v), dot(bone.row2, v));
}

float3 skin_position(float3 position, uint4 bone_indices, float4 weights, uint weight_count, uint bone_base) {
    let p0 = transform_point(bones[bone_base + bone_indices.x], position);
    if (weight_count <= 1u) {
        return p0;
    }

    let p1 = transform_point(bones[bone_base + bone_indices.y], position);
    if (weight_count == 2u) {
        
        return weights.x * (p0 - p1) + p1;
    }

    let p2 = transform_point(bones[bone_base + bone_indices.z], position);
    if (weight_count == 3u) {
        let residual = 1.0 - weights.x - weights.y;
        return weights.x * p0 + weights.y * p1 + residual * p2;
    }

    let p3 = transform_point(bones[bone_base + bone_indices.w], position);
    let residual = 1.0 - weights.x - weights.y - weights.z;
    return weights.x * p0
        + weights.y * p1
        + weights.z * p2
        + residual * p3;
}

float3 jiggle_offset(SkinDraw draw, uint region) {
    switch (region) {
        case 0u: { return draw.jiggle0.xyz; }
        case 1u: { return draw.jiggle1.xyz; }
        case 2u: { return draw.jiggle2.xyz; }
        case 3u: { return draw.jiggle3.xyz; }
        case 4u: { return draw.jiggle4.xyz; }
        default: { return float3(0.0); }
    }
}

float jiggle_effective_weight(SkinDraw draw, float weight, float coord) {
    if (abs(coord) < 2.0) {
        let bottom = draw.jiggle0.w;
        let top = draw.jiggle1.w;
        let lower = smoothstep(-0.70 + bottom, -0.15 + bottom, coord);
        var upper = 1.0;
        if (top < 0.0) {
            upper = 1.0 - smoothstep(0.65 + top, 1.0 + top, coord);
        }
        return weight * lower * upper;
    }
    return weight;
}

float3 model_to_world(SkinDraw draw, float3 model_position) {
    return float3(
        draw.origin.x + draw.axis0.x * model_position.x + draw.axis1.x * model_position.y + draw.axis2.x * model_position.z,
        draw.origin.y + draw.axis0.y * model_position.x + draw.axis1.y * model_position.y + draw.axis2.y * model_position.z,
        draw.origin.z + draw.axis0.z * model_position.x + draw.axis1.z * model_position.y + draw.axis2.z * model_position.z
    );
}

float3 jka_to_render(float3 world) {
    return float3(world.x, world.z, -world.y);
}

[shader("vertex")]
VertexOut vs_main(VertexIn input, uint draw_index : SV_VulkanInstanceID) {
    let draw = skin_draws[draw_index];
    var model_position = skin_position(
        input.position,
        input.bone_indices,
        input.weights,
        input.weight_count,
        draw.params.x
    );
    if (input.jiggle_weight > 0.0 && input.jiggle_region < 5u) {
        let jiggle_weight = jiggle_effective_weight(draw, input.jiggle_weight, input.jiggle_coord);
        model_position += jiggle_offset(draw, input.jiggle_region) * jiggle_weight;
    }

    let model_normal = transform_vector(
        bones[draw.params.x + input.bone_indices.x],
        input.normal
    );

    let bulge_height = draw.spec_viewer.w;
    if (bulge_height != 0.0) {
        model_position += normalize(model_normal) * bulge_height;
    }

    let world = model_to_world(draw, model_position);
    let world_normal = float3(
        draw.axis0.x * model_normal.x + draw.axis1.x * model_normal.y + draw.axis2.x * model_normal.z,
        draw.axis0.y * model_normal.x + draw.axis1.y * model_normal.y + draw.axis2.y * model_normal.z,
        draw.axis0.z * model_normal.x + draw.axis1.z * model_normal.y + draw.axis2.z * model_normal.z
    );

    let render_position = foliage_model_position(jka_to_render(world), draw.axis0.w, camera.foliage_wind);
    let render_normal = normalize(float3(world_normal.x, world_normal.z, -world_normal.y));

    VertexOut output;
    output.clip_position = mul(camera.view_proj, float4(render_position, 1.0));
    if (SPEC_ERASE_DEPTH_TOLERANCE > 0.0) {
        let toward_eye = camera.camera_pos_time.xyz - render_position;
        let eye_distance = length(toward_eye);
        let shift = min(SPEC_ERASE_DEPTH_TOLERANCE, eye_distance * 0.5);
        let nearer_position = render_position + toward_eye * (shift / max(eye_distance, 0.0001));
        let nearer_clip = mul(camera.view_proj, float4(nearer_position, 1.0));
        
        output.clip_position.z = nearer_clip.z * (output.clip_position.w / nearer_clip.w);
    }

    var base_uv = input.uv;
    if (draw.params.w != 0u) {
        let viewer = normalize(camera.camera_pos_time.xyz - render_position);
        let d = 2.0 * dot(render_normal, viewer);
        let reflected = render_normal * d - viewer;
        base_uv = float2(0.5 - reflected.z * 0.5, 0.5 - reflected.y * 0.5);
    }
    output.uv = base_uv * draw.uv_xform.xy + draw.uv_xform.zw
        + float2(base_uv.y * draw.uv_cross.x, base_uv.x * draw.uv_cross.y);
    
    if (draw.uv_cross.z != 0.0 && !is_disintegration(draw.color.a)) {
        let phase = float2(model_position.x + model_position.z, model_position.y) / 1024.0
            + draw.uv_cross.w;
        output.uv += sin(phase * 6.28318530718) * draw.uv_cross.z;
    }
    if (draw.color.a <= -3.0) { output.uv = input.uv; }
    output.predator_local = select(bool3(is_disintegration(draw.color.a)), draw.uv_cross.xyz, jka_to_render(model_position));
    output.predator_grid = select(bool2(draw.color.a <= -3.0), draw.uv_cross.xy, float2(60.0, 65.0));
    output.normal = render_normal;
    output.draw_index = draw_index;
    var draw_color = draw.color;

    if (!ENABLE_SOURCE_MATERIAL && draw.params.y != 0u && draw.color.a > -3.0) {
        var incoming = 0.0;
        let light_dir = draw.classic_direction.xyz;
        let light_len_sq = dot(light_dir, light_dir);
        if (light_len_sq > 1.0e-8) {
            incoming = max(dot(render_normal, light_dir * rsqrt(light_len_sq)), 0.0);
        }
        
        var sun_incoming = 0.0;
        let sun_dir = draw.classic_sun_direction.xyz;
        let sun_len_sq = dot(sun_dir, sun_dir);
        if (sun_len_sq > 1.0e-8) {
            sun_incoming = max(dot(render_normal, sun_dir * rsqrt(sun_len_sq)), 0.0);
        }
        let lighting = clamp(
            (draw.classic_ambient.xyz
                + incoming * draw.classic_directed.xyz
                + sun_incoming * draw.classic_sun_directed.xyz) / 255.0,
            float3(0.0),
            float3(1.0)
        );
        var applied = lighting;
        if ((draw.params.y & 2u) != 0u) {
            
            applied = select(lighting <= float3(0.04045), lighting / 12.92, pow((lighting + float3(0.055)) / 1.055, float3(2.4)));
        }
        draw_color = float4(draw.color.rgb * applied, draw.color.a);
    }
    if (!is_disintegration(draw.color.a)) {
        draw_color.a = draw_color.a * specular_alpha(draw, world, world_normal);
    }
    output.color = draw_color;
    output.world_position = render_position;
    return output;
}

float model_brightness() {
    
    return asfloat(entity_lighting.values.y);
}

float4 lit_color(float3 normal, float3 world_position, float4 tex_in) {

    if (entity_lighting.values.x == 2u) {
        let probe = model_irradiance_sample(world_position, normal);
        let sky_gain = sky_world_model_gain_with_share(normal, world_position, probe.a);
        return float4(tex_in.rgb * model_brightness() * (sky_gain
            * probe.rgb
            + model_indirect_probe_light(world_position, normal)), tex_in.a);
    }
    let sky_gain = sky_world_model_gain(normal, world_position);
    return float4(tex_in.rgb * model_brightness() * sky_gain, tex_in.a);
}

float openjk_local_fog_alpha(float forward_normalized, float row) {
    float2 xy = clamp(float2(forward_normalized * 32.0, row), float2(0.0), float2(255.0, 31.0));
    float2 base = floor(xy);
    float2 columns = min(base.xx + float2(0.0, 1.0), float2(255.0));
    float2 scales = saturate((base.yy + float2(-0.5, 0.5)) / 30.0);
    float4 indices = floor(saturate(columns.xyxy * (1.0 / 32.0) * scales.xxyy) * 255.0);
    float4 alpha = floor(sqrt(indices / 255.0) * 255.0) / 255.0;
    float2 rows = lerp(alpha.xz, alpha.yw, frac(xy.x));
    return lerp(rows.x, rows.y, frac(xy.y));
}

float entity_fog_encode_channel(float value) {
    float v = max(value, 0.0);
    return v <= 0.0031308 ? 12.92 * v : 1.055 * pow(v, 1.0 / 2.4) - 0.055;
}

float entity_fog_decode_channel(float value) {
    float v = max(value, 0.0);
    return v <= 0.04045 ? v / 12.92 : pow((v + 0.055) / 1.055, 2.4);
}

float3 apply_entity_local_fog(float3 rgb, float3 world_position) {
    uint count = min(uint(entity_lighting.legacy_fog_params.z), 16u);
    float3 camera_position = camera.camera_pos_time.xyz;
    for (uint index = 0u; index < count; index = index + 1u) {
        float4 mins = entity_lighting.local_fogs[index * 3u];
        float4 maxs = entity_lighting.local_fogs[index * 3u + 1u];
        float4 color_depth = entity_lighting.local_fogs[index * 3u + 2u];
        if (any(world_position < mins.xyz) || any(world_position > maxs.xyz)) {
            continue;
        }
        float depth_here = 1.0;
        float eye_depth = 1.0;
        if (abs(mins.w) > 0.5) {
            uint axis = uint(abs(mins.w) + 0.5) - 1u;
            float sign_axis = mins.w > 0.0 ? 1.0 : -1.0;
            depth_here = maxs.w - sign_axis * world_position[axis];
            eye_depth = maxs.w - sign_axis * camera_position[axis];
        }
        float row = depth_here >= 0.0 ? 30.5 : 0.5;
        if (eye_depth < 0.0) {
            row = 0.5;
            if (depth_here >= 1.0) {
                row = 0.5 + 30.0 * depth_here / (depth_here - eye_depth);
            }
        }
        float forward = dot(world_position - camera_position, normalize(camera.camera_forward.xyz));
        float amount = openjk_local_fog_alpha(forward / max(color_depth.w, 1.0) * entity_lighting.legacy_fog_params.y, row);
        float3 encoded = float3(entity_fog_encode_channel(rgb.x), entity_fog_encode_channel(rgb.y), entity_fog_encode_channel(rgb.z));
        float3 fog_encoded = float3(entity_fog_encode_channel(color_depth.x), entity_fog_encode_channel(color_depth.y), entity_fog_encode_channel(color_depth.z));
        float3 mixed = lerp(encoded, fog_encoded, amount);
        return float3(entity_fog_decode_channel(mixed.x), entity_fog_decode_channel(mixed.y), entity_fog_decode_channel(mixed.z));
    }
    return rgb;
}

float3 apply_self_legacy_fog(float3 rgb, float3 world_position, bool fog_to_black) {
    if (!ENABLE_LEGACY_FOG) {
        return rgb;
    }
    let mode = max(entity_lighting.legacy_fog_params.x, entity_lighting.legacy_fog_params.w * 3.0);
    if (mode < 0.5) {
        return rgb;
    }
    if (mode > 2.5) {
        if (fog_to_black) {
            return rgb;
        }
        return apply_entity_local_fog(rgb, world_position);
    }
    let authored_depth = max(entity_lighting.legacy_fog_color_depth.a, 0.001);
    let scale = entity_lighting.legacy_fog_params.y;
    var amount = 0.0;
    if (mode < 1.5) {
        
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

    let fog_color = select(bool3(fog_to_black), float3(0.0), entity_lighting.legacy_fog_color_depth.rgb);
    return lerp(rgb, fog_color, clamp(amount, 0.0, 1.0));
}

float4 fogged(float4 color, float3 world_position, bool fog_to_black) {
    return float4(apply_self_legacy_fog(color.rgb, world_position, fog_to_black || FORCE_FOG_BLACK), color.a);
}

[shader("fragment")]
float4 fs_wireframe() : SV_Target0 {
    return float4(0.0, 1.0, 0.0, 1.0);
}

float3 source_tangent_normal(float3 n, float3 position, float2 uv, float3 texel) {
    let dp1 = ddx(position);
    let dp2 = ddy(position);
    let duv1 = ddx(uv);
    let duv2 = ddy(uv);

    let dp2perp = cross(dp2, n);
    let dp1perp = cross(n, dp1);
    let t = dp2perp * duv1.x + dp1perp * duv2.x;
    let b = dp2perp * duv1.y + dp1perp * duv2.y;

    let scale = rsqrt(max(max(dot(t, t), dot(b, b)), 1.0e-12));
    let tangent = texel * 2.0 - 1.0;
    return normalize((t * tangent.x + b * tangent.y) * scale + n * tangent.z);
}

float source_diffuse_term(float3 n, float3 l, bool half_lambert) {
    let n_dot_l = dot(n, l);
    if (half_lambert) {
        let scaled = clamp(n_dot_l * 0.5 + 0.5, 0.0, 1.0);
        return scaled * scaled;
    }
    return clamp(n_dot_l, 0.0, 1.0);
}

float source_fresnel_ranges(float3 n, float3 v, float3 ranges) {
    var f = clamp(1.0 - dot(n, v), 0.0, 1.0);
    f = f * f - 0.5;
    return ranges.y + select(f >= 0.0, ranges.z, ranges.x) * f;
}

float source_fresnel4(float3 n, float3 v) {
    let f = clamp(1.0 - dot(n, v), 0.0, 1.0);
    let f2 = f * f;
    return f2 * f2;
}

SourceLighting source_add_light(SourceLighting sum, float3 n, float3 v, float3 direction, float3 radiance, float4 phong, bool half_lambert) {
    var result_ = sum;
    let length_sq = dot(direction, direction);
    if (length_sq <= 1.0e-8) {
        return result_;
    }
    let l = direction * rsqrt(length_sq);
    let color = radiance / 255.0;
    result_.diffuse += color * source_diffuse_term(n, l, half_lambert);
    if (phong.x > 0.0) {

        let reflected = n * (2.0 * dot(n, v)) - v;
        let l_dot_r = clamp(dot(reflected, l), 0.0, 1.0);
        let n_dot_l = clamp(dot(n, l), 0.0, 1.0);
        result_.specular += color * (pow(l_dot_r, phong.y) * n_dot_l);
        if (phong.z > 0.0) {
            result_.rim += color * (pow(l_dot_r, phong.w) * n_dot_l);
        }
    }
    return result_;
}

float4 source_material_color(VertexOut input, float4 tex) {
    let draw = skin_draws[input.draw_index];

    let normal_texel = normal_texture.Sample(base_sampler, input.uv);
    if (draw.params.y == 0u) {

        return lit_color(input.normal, input.world_position, tex) * input.color;
    }
    let geometric = normalize(input.normal);
    let n = source_tangent_normal(geometric, input.world_position, input.uv, normal_texel.rgb);
    let v = normalize(camera.camera_pos_time.xyz - input.world_position);
    let ambient = draw.classic_ambient.xyz / 255.0;
    let half_lambert = (uint(draw.source_fresnel.w) & 1u) != 0u;

    SourceLighting sum;
    sum.diffuse = ambient;
    sum.specular = float3(0.0);
    sum.rim = float3(0.0);
    sum = source_add_light(
        sum,
        n,
        v,
        draw.classic_direction.xyz,
        draw.classic_directed.xyz,
        draw.source_phong,
        half_lambert
    );
    
    sum = source_add_light(
        sum,
        n,
        v,
        draw.classic_sun_direction.xyz,
        draw.classic_sun_directed.xyz,
        draw.source_phong,
        half_lambert
    );

    var specular = sum.specular
        * (normal_texel.a
            * source_fresnel_ranges(n, v, draw.source_fresnel.xyz)
            * draw.source_phong.x);
    let rim_boost = draw.source_phong.z;
    if (rim_boost > 0.0) {

        let rim_multiply = source_fresnel4(n, v);

        specular = max(specular, sum.rim * rim_multiply);
        specular += (ambient * rim_boost) * clamp(rim_multiply * n.y, 0.0, 1.0);
    }

    let lighting = clamp(sum.diffuse, float3(0.0), float3(1.0));
    let albedo = tex.rgb * model_brightness() * input.color.rgb;
    return float4((albedo * lighting + specular) * sky_world_model_gain(n, input.world_position) + albedo * model_indirect_probe_light(input.world_position, n), tex.a * input.color.a);
}

float4 shaded_color(VertexOut input, float4 tex) {
    if (ENABLE_SOURCE_MATERIAL) {
        return source_material_color(input, tex);
    }
    return lit_color(input.normal, input.world_position, tex) * input.color;
}

float immersion_wetness(VertexOut input) {
    if (!ENABLE_MODEL_WET) { return 0.0; }
    let draw = skin_draws[input.draw_index];
    if (draw.water_base.w < 0.5) { return 0.0; }
    let band = clamp((input.world_position.y - draw.water_base.x) * 0.125, 0.0, 7.0);
    let lo = uint(band);
    let hi = min(lo + 1u, 7u);
    float levels[8] = {draw.water_bands0.x, draw.water_bands0.y, draw.water_bands0.z, draw.water_bands0.w, draw.water_bands1.x, draw.water_bands1.y, draw.water_bands1.z, draw.water_bands1.w};
    return lerp(levels[lo], levels[hi], frac(band));
}

bool is_disintegration(float tag) {
    return (tag >= -22.01 && tag <= -20.99)
        || (tag >= -20.01 && tag <= -18.99);
}

float disintegration_threshold2(float tag) {
    let progress = select(tag > -20.5, tag + 20.0, tag + 22.0);
    let radius = clamp(progress, 0.0, 1.0) * 1500.0 * 0.045;
    return radius * radius;
}

bool disintegration_keep(float tag, float3 world, float3 hit) {
    let diff = hit - world;
    return dot(diff, diff) >= disintegration_threshold2(tag);
}

float4 disintegration_body_color(float4 color, float tag, float3 world, float3 hit) {
    let diff = hit - world;
    let d2 = dot(diff, diff);
    let threshold2 = disintegration_threshold2(tag);
    if (d2 < threshold2) { discard; }
    var shade = 1.0;
    if (d2 < threshold2 + 60.0) {
        shade = 0.0;
    } else if (d2 < threshold2 + 150.0) {
        shade = 111.0 / 255.0;
    } else if (d2 < threshold2 + 180.0) {
        shade = 175.0 / 255.0;
    }
    return float4(color.rgb * shade, 1.0);
}

float4 disintegration_burn_color(float4 color, float tag, float3 world, float3 hit) {
    if (!disintegration_keep(tag, world, hit)) { discard; }
    return float4(color.rgb, clamp(color.a, 0.0, 1.0));
}

[shader("fragment")]
float4 fs_main(VertexOut input) : SV_Target0 {
    let tex = base_texture.Sample(base_sampler, input.uv);
    return fogged(
        model_wet_color_with_water(studio_light_color(shaded_color(input, tex), tex * input.color, input.normal, input.world_position), input.normal, input.world_position, immersion_wetness(input)),
        input.world_position,
        false
    );
}

float4 masked_color(VertexOut input, bool authored_stage) {
    let tex = base_texture.Sample(base_sampler, input.uv);
    if (is_disintegration(input.color.a)) {
        if (tex.a < 0.5) { discard; }
        let lit = fogged(
            model_wet_color_with_water(studio_light_color(shaded_color(input, tex), tex * float4(input.color.rgb, 1.0), input.normal, input.world_position), input.normal, input.world_position, 0.0),
            input.world_position, false);
        return disintegration_body_color(lit, input.color.a,
            input.world_position, input.predator_local);
    }
    let coverage = select(authored_stage, tex.a * input.color.a, tex.a);
    if (coverage < 0.5) {
        discard;
    }
    return fogged(
        model_wet_color_with_water(studio_light_color(shaded_color(input, tex), tex * input.color, input.normal, input.world_position), input.normal, input.world_position, immersion_wetness(input)),
        input.world_position,
        false
    );
}

float gore_overlay(float a, float b) {
    if (a < 0.5) { return 2.0 * a * b; }
    return 1.0 - 2.0 * (1.0 - a) * (1.0 - b);
}

float3 gore_world_normal(float3 geometric, float3 normal_ts, float3 dp_x, float3 dp_y, float2 duv_x, float2 duv_y) {
    let uv_winding = duv_x.x * duv_y.y - duv_x.y * duv_y.x;
    let tangent_raw = (dp_x * duv_y.y - dp_y * duv_x.y) * sign(uv_winding);
    let tangent_plane = tangent_raw - geometric * dot(geometric, tangent_raw);
    let tangent_len_sq = dot(tangent_plane, tangent_plane);
    if (tangent_len_sq <= 1.0e-16) { return geometric; }
    let tangent = tangent_plane * rsqrt(tangent_len_sq);
    let bitangent_raw = (dp_y * duv_x.x - dp_x * duv_y.x) * sign(uv_winding);
    let bitangent = cross(geometric, tangent);
    let handedness = select(dot(bitangent, bitangent_raw) >= 0.0, 1.0, -1.0);
    return normalize(tangent * normal_ts.x + bitangent * (normal_ts.y * handedness)
        + geometric * normal_ts.z);
}

float gore_pow5(float x) {
    let x2 = x * x;
    return x2 * x2 * x;
}

float3 gore_direct(SkinGoreMaterial material, float3 n, float3 v, float nv, float3 toward_light, float3 radiance) {
    let length_sq = dot(toward_light, toward_light);
    if (length_sq <= 1.0e-8 || !any(radiance > float3(0.0))) {
        return float3(0.0);
    }
    let l = toward_light * rsqrt(length_sq);
    let nl = clamp(dot(n, l), 0.0, 1.0);
    let half_vector = l + v;
    let h = half_vector * rsqrt(max(dot(half_vector, half_vector), 1.0e-8));
    let nh = clamp(dot(n, h), 0.0, 1.0);
    let lh = clamp(dot(l, h), 0.0, 1.0);
    let roughness = material.roughness;
    let fd90 = 0.5 + 2.0 * lh * lh * material.perceptual_roughness;
    let diffuse = (1.0 + (fd90 - 1.0) * gore_pow5(1.0 - nl))
        * (1.0 + (fd90 - 1.0) * gore_pow5(1.0 - nv));
    let visibility = 0.5 / (nl * lerp(nv, 1.0, roughness) + nv * lerp(nl, 1.0, roughness) + 1.0e-5);
    let roughness_sq = roughness * roughness;
    let d = 1.0 + nh * nh * (roughness_sq - 1.0);
    let distribution = roughness_sq / (d * d + 1.0e-7);
    let fresnel = lerp(material.reflectance, float3(1.0), gore_pow5(1.0 - lh));
    return radiance * nl * (material.diffuse * diffuse + fresnel * (visibility * distribution));
}

float3 gore_lighting(VertexOut input, SkinGoreMaterial material, float3 n) {
    let draw = skin_draws[input.draw_index];
    let p = input.world_position;
    let v = normalize(camera.camera_pos_time.xyz - p);
    let nv = clamp(abs(dot(n, v)), 0.0, 1.0);
    let studio = entity_lighting.values.w != 0u;
    let has_light_grid = (draw.params.y & 1u) != 0u;
    var ambient = float3(1.0);
    var direct = float3(0.0);
    var probe_light = float3(0.0);
    if (studio) {
        ambient = entity_lighting.studio_ambient.rgb * entity_lighting.studio_ambient.a;
        direct = gore_direct(material, n, v, nv, entity_lighting.studio_sun_direction.xyz,
            entity_lighting.studio_sun.rgb * entity_lighting.studio_sun.a);
    } else if (has_light_grid) {
        ambient = draw.classic_ambient.rgb / 255.0;
        probe_light = max(draw.classic_directed.rgb, draw.classic_sun_directed.rgb) / 255.0;
        direct = gore_direct(material, n, v, nv, draw.classic_direction.xyz, draw.classic_directed.rgb / 255.0)
            + gore_direct(material, n, v, nv, draw.classic_sun_direction.xyz, draw.classic_sun_directed.rgb / 255.0);
    } else if (entity_lighting.values.x == 2u) {
        ambient = model_irradiance_volume_light(p, n);
    }
    for (var i = 0u; i < min(entity_lighting.values.z, 32u); i += 1u) {
        let ci = entity_lighting.studio_lights[i * 4u + 1u];
        let light = studio_light_sample(i, p);
        direct += gore_direct(material, n, v, nv, light.xyz, ci.rgb * ci.a * light.w);
    }

    let reflected = reflect(-v, n);
    let luma = float3(0.2126, 0.7152, 0.0722);

    let demo_indirect_specular = float3(0.16788375, 0.21073635, 0.28994125);
    var environment = demo_indirect_specular * clamp(dot(ambient, luma), 0.0, 1.0);
    if (draw.axis2.w > 0.5 && !studio) {
        let direction_jka = float3(reflected.x, -reflected.z, reflected.y);
        let roughness = material.perceptual_roughness;
        let probe_roughness = roughness * (1.7 - 0.7 * roughness);
        let mip = probe_roughness * float(djk_levels_gore_reflection_probe() - 1u);
        let probe = gore_reflection_probe.SampleLevel(gore_clamp_sampler, direction_jka, mip);

        let local_luma = max(dot(ambient, luma), dot(probe_light, luma));
        environment = probe.rgb * clamp(local_luma / max(probe.a, 0.0001), 0.0, 1.0);
    } else if (!studio && entity_lighting.values.x == 2u && entity_irradiance_info.volume_enabled_pad.x > 0.5) {
        let irradiance = model_irradiance_volume_light(p, reflected);
        environment = demo_indirect_specular * clamp(dot(irradiance, luma), 0.0, 1.0);
    }
    let grazing = 1.0 - nv;
    let grazing_sq = grazing * grazing;
    let env_fresnel = lerp(material.reflectance, float3(material.grazing), grazing_sq * grazing_sq);
    let env_specular = environment * env_fresnel / (1.0 + material.roughness * material.roughness);
    let sky_gain = select(bool3(studio), float3(1.0), sky_world_model_gain(n, p));
    return (ambient * material.diffuse + direct) * sky_gain + env_specular + material.diffuse * model_indirect_probe_light(p, n);
}

[shader("fragment")]
float4 fs_skin_gore(VertexOut input) : SV_Target0 {
    let uv = input.uv;
    let art_uv = uv * 3.0;
    let damage = gore_damage.Sample(gore_clamp_sampler, uv).r;
    let detail = gore_detail.Sample(gore_sampler, uv * 4.0).r;
    let mask = gore_overlay(gore_overlay(damage, detail), detail);
    let hardness = 1.0 - 0.504;
    let coverage = clamp((mask - (0.5 - hardness / 2.0)) / hardness, 0.0, 1.0);
    let edge = clamp(((1.0 - mask) - (0.5 - hardness / 2.0 - 0.124)) / (hardness / 2.0), 0.0, 1.0);
    let uv_dx = ddx(uv);
    let uv_dy = ddy(uv);
    let position_dx = ddx(input.world_position);
    let position_dy = ddy(input.world_position);

    if (mask < 0.1 || coverage < 0.5) { discard; }
    let art_dx = uv_dx * 3.0;
    let art_dy = uv_dy * 3.0;
    let albedo = base_texture.SampleGrad(base_sampler, art_uv, art_dx, art_dy).rgb;
    let metallic_smoothness = gore_metallic.SampleGrad(gore_sampler, art_uv, art_dx, art_dy).ra;
    let packed_normal = normal_texture.SampleGrad(base_sampler, art_uv, art_dx, art_dy).rg;

    let xy = (packed_normal * 2.0 - 1.0) * float2(1.0, -1.0);
    let z = sqrt(1.0 - min(dot(xy, xy), 1.0));
    let n = gore_world_normal(normalize(input.normal), float3(xy * lerp(1.0, -3.0, edge), z),
        position_dx, position_dy, uv_dx, uv_dy);

    let tint = float3(0.60703, 0.22044, 0.22044);
    let edge_color = float3(0.23192, 0.0, 0.0);
    let rgb = albedo * tint * lerp(float3(1.0), edge_color, edge);
    let smoothness = metallic_smoothness.y * lerp(1.0, 0.446, edge);
    let perceptual_roughness = 1.0 - smoothness;
    let one_minus_reflectivity = 0.96 * (1.0 - metallic_smoothness.x);
    SkinGoreMaterial material;
    material.diffuse = rgb * one_minus_reflectivity * model_brightness();
    material.reflectance = lerp(float3(0.04), rgb, metallic_smoothness.x);
    material.perceptual_roughness = perceptual_roughness;
    material.roughness = max(perceptual_roughness * perceptual_roughness, 0.002);
    material.grazing = clamp(smoothness + 1.0 - one_minus_reflectivity, 0.0, 1.0);
    let lit = float4(gore_lighting(input, material, n), coverage);
    return fogged(lit, input.world_position, false);
}

[shader("fragment")]
float4 fs_mask(VertexOut input) : SV_Target0 {
    return masked_color(input, false);
}

[shader("fragment")]
float4 fs_stage_mask_blend(VertexOut input) : SV_Target0 {
    return legacy_effect_output(masked_color(input, true));
}

[shader("fragment")]
float4 fs_unlit(VertexOut input) : SV_Target0 {
    let tex = base_texture.Sample(base_sampler, input.uv);
    if (is_disintegration(input.color.a)) {
        return disintegration_burn_color(
            fogged(float4(tex.rgb * input.color.rgb, tex.a),
                input.world_position, false),
            input.color.a, input.world_position, input.predator_local);
    }
    return legacy_effect_output(fogged(legacy_effect_source(tex, input.color), input.world_position, false));
}

[shader("fragment")]
float4 fs_unlit_fog_black(VertexOut input) : SV_Target0 {
    let tex = base_texture.Sample(base_sampler, input.uv);
    return legacy_effect_output(fogged(legacy_effect_source(tex, input.color), input.world_position, true));
}

float cloud_shadow_facing_code(float3 normal) {
    let sun = entity_lighting.cloud_shadow_sun;
    if (sun.w < 0.5) {
        return 0.0;
    }
    let length_sq = dot(normal, normal);
    if (length_sq < 1.0e-6) {
        return 0.0;
    }
    let facing = smoothstep(0.0, 0.3, dot(normal * rsqrt(length_sq), sun.xyz));
    return (26.0 + 100.0 * facing) / 255.0;
}

float heat_source_alpha(SkinDraw draw, float3 model_position) {
    let index = uint(draw.origin.w);
    if (index == 0u) {
        return -1.0;
    }
    let sources = bones[draw.params.x + index];
    let nearest = min(distance(model_position, sources.row0.xyz), distance(model_position, sources.row1.xyz));
    return min(nearest * length(draw.axis0.xyz) / 36.0, 1.0);
}

PrepassOut prepass_output(float3 world_position, float3 normal, float heat_alpha) {
    PrepassOut result_;
    result_.linear_depth = distance(world_position, camera.camera_pos_time.xyz);
    result_.motion_vector = float2(0.0);
    let thermal = select(heat_alpha >= 0.0, 0.83 + 0.17 * (1.0 - clamp(heat_alpha, 0.0, 1.0)), 0.81);

    result_.reflection_policy = float4(0.125, cloud_shadow_facing_code(normal), thermal, 2.0 / 3.0);
    return result_;
}

[shader("vertex")]
PrepassVertexOut vs_prepass(VertexIn input, uint draw_index : SV_VulkanInstanceID) {
    return prepass_vertex(input, draw_index);
}

PrepassVertexOut prepass_vertex(VertexIn input, uint draw_index) {
    let draw = skin_draws[draw_index];
    let model_position = skin_position(
        input.position,
        input.bone_indices,
        input.weights,
        input.weight_count,
        draw.params.x
    );
    let render_position = foliage_model_position(jka_to_render(model_to_world(draw, model_position)), draw.axis0.w, camera.foliage_wind);
    
    let model_normal = transform_vector(
        bones[draw.params.x + input.bone_indices.x],
        input.normal
    );
    let world_normal = float3(
        draw.axis0.x * model_normal.x + draw.axis1.x * model_normal.y + draw.axis2.x * model_normal.z,
        draw.axis0.y * model_normal.x + draw.axis1.y * model_normal.y + draw.axis2.y * model_normal.z,
        draw.axis0.z * model_normal.x + draw.axis1.z * model_normal.y + draw.axis2.z * model_normal.z
    );
    PrepassVertexOut output;
    output.clip_position = mul(camera.view_proj, float4(render_position, 1.0));
    output.uv = input.uv;
    output.world_position = render_position;
    output.normal = float3(world_normal.x, world_normal.z, -world_normal.y);
    output.heat_alpha = heat_source_alpha(draw, model_position);
    output.disintegration_tag = draw.color.a;
    output.disintegration_hit = draw.uv_cross.xyz;
    return output;
}

[shader("fragment")]
PrepassOut fs_prepass(PrepassVertexOut input) {
    return prepass_output(input.world_position, input.normal, input.heat_alpha);
}

float3 previous_skin_position(float3 position, uint4 bone_indices, float4 weights, uint weight_count, uint bone_base) {
    let p0 = transform_point(previous_bones[bone_base + bone_indices.x], position);
    if (weight_count <= 1u) {
        return p0;
    }
    let p1 = transform_point(previous_bones[bone_base + bone_indices.y], position);
    if (weight_count == 2u) {
        return weights.x * (p0 - p1) + p1;
    }
    let p2 = transform_point(previous_bones[bone_base + bone_indices.z], position);
    if (weight_count == 3u) {
        let residual = 1.0 - weights.x - weights.y;
        return weights.x * p0 + weights.y * p1 + residual * p2;
    }
    let p3 = transform_point(previous_bones[bone_base + bone_indices.w], position);
    let residual = 1.0 - weights.x - weights.y - weights.z;
    return weights.x * p0 + weights.y * p1 + weights.z * p2 + residual * p3;
}

[shader("vertex")]
PrepassMotionVertexOut vs_prepass_motion(VertexIn input, uint draw_index : SV_VulkanInstanceID) {
    let base = prepass_vertex(input, draw_index);
    let motion = skin_motion[draw_index];
    var previous_position = base.world_position;
    if (motion.params.y != 0u) {
        let model_position = previous_skin_position(
            input.position,
            input.bone_indices,
            input.weights,
            input.weight_count,
            motion.params.x
        );
        let world = motion.origin.xyz
            + motion.axis0.xyz * model_position.x
            + motion.axis1.xyz * model_position.y
            + motion.axis2.xyz * model_position.z;
        previous_position = foliage_model_position(jka_to_render(world), motion.axis0.w, camera.foliage_wind);
    }
    PrepassMotionVertexOut output;
    output.clip_position = base.clip_position;
    output.uv = base.uv;
    output.world_position = base.world_position;
    output.normal = base.normal;
    output.heat_alpha = base.heat_alpha;
    output.disintegration_tag = base.disintegration_tag;
    output.disintegration_hit = base.disintegration_hit;
    output.current_clip = mul(camera.unjittered_view_proj, float4(base.world_position, 1.0));
    output.previous_clip = mul(camera.previous_unjittered_view_proj, float4(previous_position, 1.0));
    return output;
}

float2 clip_motion(float4 current, float4 previous) {
    return (current.xy / current.w - previous.xy / previous.w) * float2(0.5, -0.5);
}

[shader("fragment")]
PrepassOut fs_prepass_motion(PrepassMotionVertexOut input) {
    var result_ = prepass_output(input.world_position, input.normal, input.heat_alpha);
    result_.motion_vector = clip_motion(input.current_clip, input.previous_clip);
    return result_;
}

[shader("fragment")]
PrepassOut fs_prepass_mask_motion(PrepassMotionVertexOut input) {
    if (is_disintegration(input.disintegration_tag)
        && !disintegration_keep(input.disintegration_tag,
            input.world_position, input.disintegration_hit)) { discard; }

    if (base_texture.Sample(base_sampler, input.uv).a < 0.5) {
        discard;
    }
    var result_ = prepass_output(input.world_position, input.normal, input.heat_alpha);
    result_.motion_vector = clip_motion(input.current_clip, input.previous_clip);
    return result_;
}

[shader("fragment")]
PrepassOut fs_prepass_mask(PrepassVertexOut input) {
    if (is_disintegration(input.disintegration_tag)
        && !disintegration_keep(input.disintegration_tag,
            input.world_position, input.disintegration_hit)) { discard; }

    if (base_texture.Sample(base_sampler, input.uv).a < 0.5) {
        discard;
    }
    return prepass_output(input.world_position, input.normal, input.heat_alpha);
}

[shader("fragment")]
float fs_rain_prepass(PrepassVertexOut input) : SV_Target0 {
    return distance(input.world_position, camera.camera_pos_time.xyz);
}

[shader("fragment")]
float fs_rain_prepass_mask(PrepassVertexOut input) : SV_Target0 {
    if (is_disintegration(input.disintegration_tag)
        && !disintegration_keep(input.disintegration_tag,
            input.world_position, input.disintegration_hit)) { discard; }

    if (base_texture.Sample(base_sampler, input.uv).a < 0.5) {
        discard;
    }
    return distance(input.world_position, camera.camera_pos_time.xyz);
}

[shader("fragment")]
float4 fs_spec_mask_red() : SV_Target0 { return float4(1.0, 0.045, 0.025, 1.0); }

[shader("fragment")]
float4 fs_spec_mask_blue() : SV_Target0 { return float4(0.035, 0.22, 1.0, 1.0); }

[shader("fragment")]
float4 fs_spec_mask_yellow() : SV_Target0 { return float4(1.0, 0.62, 0.025, 1.0); }

[shader("fragment")]
float4 fs_spec_mask_clear() : SV_Target0 { return float4(0.0); }

[shader("fragment")]
float4 fs_studio_identity() : SV_Target0 { return float4(1.0); }

[shader("fragment")]
float4 fs_studio_identity_alpha(VertexOut input) : SV_Target0 {
    if (base_texture.Sample(base_sampler, input.uv).a < 0.5) { discard; }
    return float4(1.0);
}

[shader("fragment")]
float4 fs_glass_mask(VertexOut input) : SV_Target0 { return glass_mask_value(input.world_position,input.normal,camera.camera_pos_time.xyz,camera.camera_forward.xyz); }

float3 foliage_noise_position(float3 position, float4 wind, float variation) {
    let speed = length(wind.xy);
    if (speed <= 0.00001) { return position; }
    let direction = wind.xy / speed;
    let root_m = position.xz / 64.0;
    let advected = root_m - wind.zw;

    let broad = foliage_wind_noise.SampleLevel(foliage_wind_sampler, advected * 0.025, 0.0).r * 2.0 - 1.0;
    let detail_uv = advected * 0.075
        + float2(variation * 19.17, variation * 7.31)
        + position.y * float2(0.00017, 0.00011);
    let detail = foliage_wind_noise.SampleLevel(foliage_wind_sampler, detail_uv, 0.0).r * 2.0 - 1.0;

    let response = min(speed * 0.85, 1.4);
    let along = (0.5 + 1.8 * broad + 1.9 * detail) * response;
    let across = 0.75 * detail * response;
    let horizontal = direction * along + float2(-direction.y, direction.x) * across;
    return position + float3(horizontal.x, 0.25 * detail * response, horizontal.y);
}

float3 foliage_model_position(float3 position, float tag, float4 wind) {
    if (tag < 0.5) { return position; }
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
    if (n_dot_l <= 0.0) {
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
    if (wet <= 0.001) {
        return 0.0;
    }
    return wet * lerp(0.22, 1.0, smoothstep(-0.55, 0.65, normalize(world_normal).y));
}

float3 model_wet_albedo(float3 dry, float wet) {
    return dry * max(1.0 - 0.38 * wet, 0.08);
}

float4 model_wet_color_with_water(float4 dry, float3 world_normal, float3 world_position, float water_wet) {
    if (!ENABLE_MODEL_WET) {
        return dry;
    }

    let wet = max(model_wetness(world_normal), clamp(water_wet, 0.0, 1.0));
    if (wet <= 0.001) {
        return dry;
    }
    let lit = model_wet_albedo(dry.rgb, wet);
    let n = normalize(world_normal);
    let v = normalize(camera.camera_pos_time.xyz - world_position);
    let n_dot_v = max(dot(n, v), 0.0);

    let fresnel = 0.02 + 0.98 * pow(1.0 - n_dot_v, 5.0);
    var sheen = float3(dot(lit, MODEL_WET_LUMA) * fresnel * wet * 0.55);

    let sun = entity_lighting.weather_sun_radiance.rgb * entity_lighting.weather_sun_direction.w;
    if (max(sun.r, max(sun.g, sun.b)) > 0.001) {
        let l = normalize(-entity_lighting.weather_sun_direction.xyz);
        sheen += sun * (water_specular(n, v, l, 0.22) * wet * 0.6);
    }

    return float4(lit + sheen, dry.a);
}

float3 legacy_effect_encode(float3 color) {
    let c = max(color, float3(0.0));
    return select(c <= float3(0.0031308), c * 12.92, 1.055 * pow(c, float3(1.0/2.4)) - 0.055);
}

float3 legacy_effect_decode(float3 color) {
    let c = max(color, float3(0.0));
    return select(c <= float3(0.04045), c/12.92, pow((c + 0.055)/1.055, float3(2.4)));
}

float4 legacy_effect_source(float4 tex, float4 tint) {
    if (LEGACY_ENCODED_BLEND) {
        
        return float4(legacy_effect_decode(legacy_effect_encode(tex.rgb) * tint.rgb), tex.a*tint.a);
    }
    return tex * tint;
}

float4 legacy_effect_output(float4 color) {
    if (LEGACY_ENCODED_BLEND) { return float4(legacy_effect_encode(color.rgb), color.a); }
    return color;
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
    if (shape.y > 0.5) {
        let cosine = dot(-direction, di.xyz);
        let t = clamp((cosine - shape.x) / max(di.w - shape.x, 0.00001), 0.0, 1.0);
        cone = t * t * (3.0 - 2.0 * t);
    }
    return float4(direction, attenuation * cone);
}

float4 studio_light_color(float4 base, float4 albedo, float3 normal, float3 position) {
    let count = min(entity_lighting.values.z, 32u);

    if (entity_lighting.values.w == 0u && count == 0u) { return base; }
    let n = normalize(normal);
    var radiance = float3(0.0);
    if (entity_lighting.values.w != 0u) {
        let sunlight = max(dot(n, normalize(entity_lighting.studio_sun_direction.xyz)), 0.0);
        radiance += entity_lighting.studio_ambient.rgb * entity_lighting.studio_ambient.a;
        radiance += entity_lighting.studio_sun.rgb * entity_lighting.studio_sun.a * sunlight;
    }
    for (var i = 0u; i < count; i += 1u) {
        let ci = entity_lighting.studio_lights[i * 4u + 1u];
        let light = studio_light_sample(i, position);
        radiance += ci.rgb * ci.a * light.w * max(dot(n, light.xyz), 0.0);
    }
    if (entity_lighting.values.w != 0u) {

        return float4(albedo.rgb * radiance, base.a);
    }
    return float4(base.rgb + albedo.rgb * radiance, base.a);
}

float model_sky_authored_sun_share(float3 world_position, float3 n) {
    if (entity_lighting.values.x != 2u || entity_irradiance_info.volume_enabled_pad.x < 0.5) {
        return 0.0;
    }
    let probe = (mul(entity_irradiance_info.light_from_world, float4(world_position, 1.0))).xyz;
    let falloff = max(entity_irradiance_info.falloff_intensity.xyz, float3(0.0001));
    let weights = clamp((float3(1.0) - 2.0 * abs(probe)) / (2.0 * falloff),
        float3(0.0), float3(1.0));
    if (min(min(weights.x, weights.y), weights.z) <= 0.0) { return 0.0; }
    let resolution = float3(djk_dims_entity_irradiance_volume());
    let cells = resolution / float3(1.0, 2.0, 3.0);
    let stp = clamp((probe + float3(0.5)) * cells, float3(0.5), cells - float3(0.5));
    let uvw = stp / resolution;
    let neg = select(n < float3(0.0), float3(0.5), float3(0.0));
    let x = entity_irradiance_volume.SampleLevel(entity_irradiance_sampler, uvw + float3(0.0, neg.x, 0.0), 0.0).a;
    let y = entity_irradiance_volume.SampleLevel(entity_irradiance_sampler, uvw + float3(0.0, neg.y, 1.0 / 3.0), 0.0).a;
    let z = entity_irradiance_volume.SampleLevel(entity_irradiance_sampler, uvw + float3(0.0, neg.z, 2.0 / 3.0), 0.0).a;
    let w = n*n;
    return clamp((x*w.x+y*w.y+z*w.z)*2.0,0.0,1.0);
}

float3 sky_world_model_gain_with_share(float3 normal, float3 world_position, float authored_share) {
    let direct = entity_lighting.sky_world[6];
    if (direct.w <= 0.0) { return float3(1.0); }
    let n = normal * rsqrt(max(dot(normal, normal), 1e-12));
    let w = n * n;
    let ambient = select(bool3(n.x >= 0.0), entity_lighting.sky_world[0].rgb, entity_lighting.sky_world[1].rgb) * w.x
        + select(bool3(n.y >= 0.0), entity_lighting.sky_world[2].rgb, entity_lighting.sky_world[3].rgb) * w.y
        + select(bool3(n.z >= 0.0), entity_lighting.sky_world[4].rgb, entity_lighting.sky_world[5].rgb) * w.z;
    let incidence = max(dot(n, entity_lighting.sky_world[7].xyz), 0.0);
    var visibility = 1.0;
    if (incidence > 0.0 && any(direct.rgb > float3(0.0))) {
        visibility = model_celestial_visibility(world_position, n);
    }
    let full_gain = clamp(ambient + direct.rgb * incidence * visibility, float3(0.03), float3(4.0));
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
    
    let offset = normal * (model_celestial.bevy_params.y * model_celestial.cascade_texel_sizes[uint(index)])
        - normalize(model_celestial.light_direction_enabled.xyz) * model_celestial.bevy_params.x;
    let clip = mul(model_celestial.view_proj[uint(index)], float4(world + offset, 1.0));
    if (clip.w <= 0.0) { return 1.0; }
    let ndc = clip.xyz / clip.w;
    if (any(abs(ndc.xy) > float2(1.0)) || ndc.z <= 0.0 || ndc.z >= 1.0) { return 1.0; }
    let uv = ndc.xy * float2(0.5, -0.5) + float2(0.5);
    var visibility = model_celestial_depth.SampleCmpLevelZero(model_celestial_sampler, float3(uv, index), ndc.z);
    if (model_celestial.params.w > 1.5 && djk_layers_model_celestial_depth() >= 9u) {
        visibility = min(visibility, model_celestial_depth.SampleCmpLevelZero(model_celestial_sampler, float3(uv, index + 5), ndc.z));
    }
    return visibility;
}

float model_celestial_visibility(float3 world, float3 normal) {
    
    if (model_celestial.light_direction_enabled.w < 0.5 || djk_layers_model_celestial_depth() < 4u) { return 1.0; }
    let depth = max(dot(world - camera.camera_pos_time.xyz, normalize(model_celestial.camera_forward.xyz)), 0.0);
    var index = 0;
    if (depth > model_celestial.split_depths.x) { index = 1; }
    if (depth > model_celestial.split_depths.y) { index = 2; }
    if (depth > model_celestial.split_depths.z) { index = 3; }
    if (depth > model_celestial.split_depths[uint(index)]) { return 1.0; }
    var visibility = model_celestial_cascade(world, normal, index);
    if (index < 3) {
        let far = model_celestial.split_depths[uint(index)];
        let start = (1.0 - model_celestial.bevy_params.z) * far;
        if (depth >= start) {
            visibility = lerp(visibility, model_celestial_cascade(world, normal, index + 1),
                clamp((depth - start) / max(far - start, 1e-5), 0.0, 1.0));
        }
    }
    return lerp(1.0, visibility, clamp(model_celestial.params.z, 0.0, 1.0));
}

float4 model_irradiance_sample(float3 world_position, float3 normal_in) {

    if (entity_irradiance_info.volume_enabled_pad.x < 0.5) {
        return float4(float3(1.0), 0.0);
    }
    let probe_space_pos =
        (mul(entity_irradiance_info.light_from_world, float4(world_position, 1.0))).xyz;
    let falloff = max(entity_irradiance_info.falloff_intensity.xyz, float3(0.0001));
    let axis_weights = clamp(
        (float3(1.0) - 2.0 * abs(probe_space_pos)) / (2.0 * falloff),
        float3(0.0), float3(1.0));
    let weight = min(min(axis_weights.x, axis_weights.y), axis_weights.z);
    if (weight == 0.0) { return float4(float3(1.0), 0.0); }

    let atlas_resolution = float3(djk_dims_entity_irradiance_volume());
    let resolution = atlas_resolution / float3(1.0, 2.0, 3.0);

    let stp = clamp((probe_space_pos + float3(0.5)) * resolution,
                    float3(0.5), resolution - float3(0.5));
    let uvw = stp / atlas_resolution;
    let n = normalize(normal_in);
    let neg_offset = select(n < float3(0.0), float3(0.5), float3(0.0));
    let face_x = entity_irradiance_volume.SampleLevel(entity_irradiance_sampler, uvw + float3(0.0, neg_offset.x, 0.0), 0.0);
    let face_y = entity_irradiance_volume.SampleLevel(entity_irradiance_sampler, uvw + float3(0.0, neg_offset.y, 1.0 / 3.0), 0.0);
    let face_z = entity_irradiance_volume.SampleLevel(entity_irradiance_sampler, uvw + float3(0.0, neg_offset.z, 2.0 / 3.0), 0.0);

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

float3 model_irradiance_volume_light(float3 world_position, float3 normal_in) {
    return model_irradiance_sample(world_position, normal_in).rgb;
}

float4 glass_mask_value(float3 world, float3 normal, float3 eye, float3 forward) {
    let n=select(bool3(length(normal)>0.0001), normal/max(length(normal),0.0001), float3(0.0,0.0,1.0));
    var oct=n.xy/(abs(n.x)+abs(n.y)+abs(n.z));
    if (n.z<0.0) { oct=(1.0-abs(oct.yx))*select(oct>=float2(0.0), float2(1.0), float2(-1.0)); }
    return float4(oct,clamp(dot(world-eye,forward),0.0,60000.0),1.0);
}

// Depth-only alpha-tested entity shadow, geometry/model_passes.wgsl.
[shader("fragment")]
void fs_shadow_mask(PrepassVertexOut input) {
    if (is_disintegration(input.disintegration_tag)
        && !disintegration_keep(input.disintegration_tag, input.world_position, input.disintegration_hit)) { discard; }
    if (base_texture.Sample(base_sampler, input.uv).a < 0.5) { discard; }
}
