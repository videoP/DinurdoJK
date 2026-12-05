// WP05 composed source translation; no native compiler/reflection results yet.
// Origin: sky_weather.bsp_lean.wgsl.vs_sky_legacy
// Original upstream licenses apply (vendor/blue-water-sea-and-sky/LICENSE and shader notices).
// Matrices: transposed Slang representation, row_major ABI; WGSL M*v = mul(v,M).
typedef float4 DjkArray_float4_8[8];

struct VertexIn {
    [[vk::location(0)]] float3 position : TEXCOORD0;
    [[vk::location(1)]] float2 uv : TEXCOORD1;
    [[vk::location(2)]] float2 lightmap_uv : TEXCOORD2;
    [[vk::location(5)]] float3 normal : TEXCOORD5;
    [[vk::location(3)]] float4 color : TEXCOORD3;
    [[vk::location(4)]] float static_ao : TEXCOORD4;
};

struct VertexOut {
    precise float4 clip_position : SV_Position;
    [[vk::location(0)]] centroid float2 uv : TEXCOORD0;
    [[vk::location(1)]] centroid float2 lightmap_uv : TEXCOORD1;
    [[vk::location(2)]] float4 color : TEXCOORD2;
    [[vk::location(3)]] float4 sky_dir_ao : TEXCOORD3;
    [[vk::location(4)]] float3 world_position : TEXCOORD4;
    [[vk::location(5)]] float3 world_normal : TEXCOORD5;
    [[vk::location(6)]] nointerpolation uint shell_kind : TEXCOORD6;
    [[vk::location(7)]] float shell_coverage : TEXCOORD7;
    [[vk::location(8)]] float4 pbr_lightgrid_direction : TEXCOORD8;
    [[vk::location(9)]] float4 pbr_lightgrid_lighting : TEXCOORD9;
    [[vk::location(10)]] float3 vertex_dlight : TEXCOORD10;
    [[vk::location(11)]] nointerpolation uint legacy_dlight_bits : TEXCOORD11;
    [[vk::location(15)]] nointerpolation float4 baked_sun_fit : TEXCOORD15;
};

#ifndef DJK_ENABLE_PLANAR_REFLECTIONS
#define DJK_ENABLE_PLANAR_REFLECTIONS false
#endif
static const bool ENABLE_PLANAR_REFLECTIONS = DJK_ENABLE_PLANAR_REFLECTIONS;

struct Camera {
    row_major float4x4 view_proj;
    float4 camera_pos_time;
    float4 clip_plane;
    uint4 render_flags;
    float4 camera_forward;
    row_major float4x4 unjittered_view_proj;
    row_major float4x4 previous_unjittered_view_proj;
    float4 jump_shade;
    float4 foliage_wind;
};

[[vk::binding(0, 0)]] ConstantBuffer<Camera> camera;

#ifndef DJK_ENABLE_SURFACE_DEFORMATION
#define DJK_ENABLE_SURFACE_DEFORMATION true
#endif
static const bool ENABLE_SURFACE_DEFORMATION = DJK_ENABLE_SURFACE_DEFORMATION;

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

[[vk::binding(21, 1)]] ConstantBuffer<SurfaceDeformationUniform> surface_deformation;

static const uint FOOTPRINT_MODE_NINJA_COMPOSITE = 4u;

bool ninja_snow_composite_mode() {
    return surface_deformation.header.y == FOOTPRINT_MODE_NINJA_COMPOSITE;
}

static const uint MATERIAL_SURFACE_KIND_SHIFT = 8u;

uint surface_material_id(uint material_word) { return (material_word & MATERIAL_SURFACE_KIND_MASK) >> MATERIAL_SURFACE_KIND_SHIFT; }

static const uint MATERIAL_SNOW_WORD = 14u;

bool is_authored_snow(uint material_word) { return surface_material_id(material_word) == MATERIAL_SNOW_WORD; }

static const uint FOOTPRINT_MODE_NINJA = 3u;

float3 ninja_snow_ue(float3 v) {
    return float3(v.x, -v.z, v.y);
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
    let density = tile1.SampleLevel(tile1_sampler, tile_uv, 0.0).r;
    let signed_height = sign(density) * pow(abs(density), 4.0) * 80.0;
    let tile_offset = clamp(vertex_normal_ws * (signed_height - 20.0),
        float3(-100.0), float3(100.0));
    let snow = (tile_offset + vertex_normal_ws * 20.0) * vertex_normal_ws;
    let rock = vertex_normal_ws * -10.0;
    return lerp(rock, snow, ninja_snow_composite_snow_weight(vertex_normal_ws));
}

[[vk::binding(26, 1)]] Texture2D<float4> snowflow_field_1;

[[vk::binding(27, 1)]] SamplerState snowflow_field_sampler;

float3 ninja_snow_jka(float3 v) {
    return float3(v.x, v.z, -v.y);
}

float4 ninja_snow_humpy1_tile_uvs(float2 world_xy_cm) {

    let uv = world_xy_cm * 0.0001;
    return float4(uv * 2.0, uv * 32.0);
}

float3 ninja_snow_humpy1_wpo_cm(Texture2D<float4> tile1, SamplerState tile1_sampler, float2 tile_uv, float3 vertex_normal_ws) {
    let d = tile1.SampleLevel(tile1_sampler, tile_uv, 0.0).r;

    let positive = max(d, 0.0);
    let negative = max(-d, 0.0);
    let h = (positive * positive - negative * negative) * 30.0;
    return clamp(vertex_normal_ws * h, float3(-100.0), float3(100.0)) * vertex_normal_ws;
}

float3 ninja_snow_vertex_offset(float3 position, float3 normal) {
    let world_cm = ninja_snow_ue(position) * 2.54;
    let n = ninja_snow_ue(normal);
    if (ninja_snow_composite_mode()) {

        let tile = ninja_snow_composite_tile_uvs(world_cm.xy);
        let offset_cm = ninja_snow_composite_wpo_cm(
            snowflow_field_1, snowflow_field_sampler, tile.xy, n);
        return ninja_snow_jka(offset_cm) / 2.54;
    }
    let tile = ninja_snow_humpy1_tile_uvs(world_cm.xy);
    let offset_cm = ninja_snow_humpy1_wpo_cm(snowflow_field_1, snowflow_field_sampler, tile.xy, n);
    return ninja_snow_jka(offset_cm) / 2.54;
}

float ninja_snow_weight(float3 position) {
    let radius = surface_deformation.snowflow_params2.z;
    let distance_to_focus = distance(position.xz, surface_deformation.legacy_bounds.xy);
    return 1.0 - smoothstep(radius * 0.8, radius, distance_to_focus);
}

static const uint FOOTPRINT_MODE_3D = 2u;

float snowflow_falloff(float2 world_xz) {
    if (surface_deformation.snowflow_header.y == 0u) { return 0.0; }
    let centre = surface_deformation.snowflow_params.xy;
    let size = surface_deformation.snowflow_params.z;
    let d = abs(world_xz - centre) / (size * 0.5);
    return 1.0 - smoothstep(0.80, 0.96, max(d.x, d.y));
}

float2 snowflow_uv(float2 world_xz) {
    return frac(world_xz / surface_deformation.snowflow_params.z);
}

[[vk::binding(25, 1)]] Texture2D<float4> snowflow_field_0;

float4 snowflow_sample_uv(float2 uv) {
    if (surface_deformation.snowflow_header.x == 0u) {
        return snowflow_field_0.SampleLevel(snowflow_field_sampler, uv, 0.0);
    }
    return snowflow_field_1.SampleLevel(snowflow_field_sampler, uv, 0.0);
}

float snowflow_filtered_height(float2 world_xz) {
    let w = snowflow_falloff(world_xz);
    if (w <= 0.0) { return 0.0; }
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

float4 deform_surface_deformation_vertex(float3 position, float3 normal, uint material_word, uint instance_index, bool allow_shell) {

    if (ninja_snow_composite_mode()) {
        return float4(position, 0.0);
    }
    if (!allow_shell || instance_index == 0u ||
        !is_authored_snow(material_word) || normalize(normal).y <= 0.35) {
        return float4(position, 0.0);
    }
    if (surface_deformation.header.y == FOOTPRINT_MODE_NINJA && surface_deformation.snowflow_header.y != 0u) {
        let n = normalize(normal);
        return float4(position + ninja_snow_vertex_offset(position, n) * ninja_snow_weight(position) + n * 0.025, 1.0);
    }
    if (surface_deformation.header.y != FOOTPRINT_MODE_3D) { return float4(position, 0.0); }
    let height = max(snowflow_filtered_height(position.xz), 0.0);
    return float4(position + normalize(normal) * (height + 0.025), 1.0);
}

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

[[vk::binding(4, 1)]] ConstantBuffer<Material> material;

#ifndef DJK_MATERIAL_KEY_FLAGS_W_MASK
#define DJK_MATERIAL_KEY_FLAGS_W_MASK 0u
#endif
static const uint MATERIAL_KEY_FLAGS_W_MASK = DJK_MATERIAL_KEY_FLAGS_W_MASK;

#ifndef DJK_MATERIAL_KEY_FLAGS_W
#define DJK_MATERIAL_KEY_FLAGS_W 0u
#endif
static const uint MATERIAL_KEY_FLAGS_W = DJK_MATERIAL_KEY_FLAGS_W;

uint material_flags_w() {
    return (material.header.w & ~MATERIAL_KEY_FLAGS_W_MASK) | (MATERIAL_KEY_FLAGS_W & MATERIAL_KEY_FLAGS_W_MASK);
}

static const uint MATERIAL_FLAG_FOLIAGE_WIND = 0x00040000u;

[[vk::binding(1, 0)]] Texture2D<float4> foliage_wind_noise;

[[vk::binding(2, 0)]] SamplerState foliage_wind_sampler;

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

float3 foliage_wind_position(float3 position, uint material_word, float4 wind) {
    if ((material_word & MATERIAL_FLAG_FOLIAGE_WIND) == 0u) { return position; }
    return foliage_noise_position(position, wind, 0.0);
}

#ifndef DJK_MATERIAL_KEY_TC_GEN
#define DJK_MATERIAL_KEY_TC_GEN 4294967295u
#endif
static const uint MATERIAL_KEY_TC_GEN = DJK_MATERIAL_KEY_TC_GEN;

uint material_tc_gen() {
    if (MATERIAL_KEY_TC_GEN != 4294967295u) {
        return MATERIAL_KEY_TC_GEN;
    }
    return material.header.x;
}

float shader_stage_time() {
    let elapsed = camera.camera_pos_time.w - material.params.w;
    return select(material.vector_t.w > 0.0, min(elapsed, material.vector_t.w), elapsed);
}

float tc_stretch_wave(uint kind, float phase) {
    let x = frac(phase);
    if (kind == 0u) { return sin(x * 6.28318530718); }
    if (kind == 1u) { return select(x < 0.25, 4.0*x, select(x >= 0.75, 4.0*x - 4.0, 2.0 - 4.0*x)); }
    if (kind == 2u) { return select(x < 0.5, 1.0, -1.0); }
    if (kind == 3u) { return x; }
    if (kind == 4u) { return 1.0 - x; }

    let n0 = floor(phase);
    let t = frac(phase);
    let a = frac(sin(n0 * 127.1) * 43758.5453) * 2.0 - 1.0;
    let b = frac(sin((n0 + 1.0) * 127.1) * 43758.5453) * 2.0 - 1.0;
    return lerp(a, b, t*t*(3.0 - 2.0*t));
}

float2 apply_tc_mods(float2 base_uv, float3 world_pos) {
    var uv = base_uv;
    let time = shader_stage_time();
    for (var i = 0u; i < 4u; i = i + 1u) {
        if (i >= material.header.y) {
            break;
        }
        let a = material.mods[i * 2u];
        let b = material.mods[i * 2u + 1u];
        let kind = uint(a.x + 0.5);
        if (kind == 1u) {

            let scroll = a.yz * time;
            uv = uv + scroll - floor(scroll);
        }
        if (kind == 2u) {
            uv = uv * a.yz;
        }
        if (kind == 3u) {

            let radians = -a.y * time * 0.017453292519943295;
            let c = cos(radians);
            let sn = sin(radians);
            let p = uv - float2(0.5);
            uv = float2(p.x * c - p.y * sn, p.x * sn + p.y * c) + float2(0.5);
        }
        if (kind == 4u) {
            uv = float2(
                uv.x * a.y + uv.y * a.z + a.w,
                uv.x * b.x + uv.y * b.y + b.z
            );
        }
        if (kind == 6u) {
            let value = a.y + a.z * tc_stretch_wave(uint(b.y + 0.5), select(uint(b.y + 0.5) == 5u, (time+a.w)*b.x, a.w + time*b.x));
            if (abs(value) > 1.0e-6) {
                uv = (uv - float2(0.5)) / value + float2(0.5);
            }
        }
        if (kind == 5u) {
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
    if (material_tc_gen() == 1u) {
        uv = input.lightmap_uv;
    }
    if (material_tc_gen() == 2u) {
        uv = float2(
            dot(input.position, material.vector_s.xyz),
            dot(input.position, material.vector_t.xyz)
        );
    }
    if (material_tc_gen() == 3u) {

        let n = normalize(input.normal);
        let view = normalize(camera.camera_pos_time.xyz - input.position);
        let reflected = reflect(-view, n);

        uv = float2(0.5 - reflected.z * 0.5, 0.5 - reflected.y * 0.5);
    }

    return apply_tc_mods(uv, input.position);
}

static const uint MATERIAL_FLAG_BAKED_ADDITIVE = 0x00080000u;

float4 baked_additive_vertex_gain(float4 color, float packed_rgb) {
    let packed = uint(round(packed_rgb));
    let authored = float3(float((packed >> 16u) & 255u),
        float((packed >> 8u) & 255u), float(packed & 255u)) / 255.0;

    let gain = color.rgb / max(authored, float3(1.0 / 255.0));
    return float4(clamp(gain, float3(0.0), float3(1.0)), color.a);
}

float4 snowflow_sample(float2 world_xz) {
    return snowflow_sample_uv(snowflow_uv(world_xz));
}

float3 snowflow_deformed_normal(float3 world_position, float3 base_normal) {
    let w = snowflow_falloff(world_position.xz);
    if (w <= 0.0) { return normalize(base_normal); }
    let step = surface_deformation.snowflow_params.w * 2.0;
    let a = snowflow_sample(world_position.xz + float2(step,0.0));
    let b = snowflow_sample(world_position.xz - float2(step,0.0));
    let c = snowflow_sample(world_position.xz + float2(0.0,step));
    let d = snowflow_sample(world_position.xz - float2(0.0,step));
    let gx = ((a.g-a.r) - (b.g-b.r)) / (2.0*step) * w;
    let gz = ((c.g-c.r) - (d.g-d.r)) / (2.0*step) * w;

    return normalize(base_normal + float3(-gx, 0.0, -gz));
}

float3 surface_deformation_vertex_normal(float3 position, float3 normal, uint material_word, uint instance_index, bool allow_shell) {
    if (!allow_shell || instance_index == 0u || surface_deformation.header.y != FOOTPRINT_MODE_3D ||
        !is_authored_snow(material_word) || normalize(normal).y <= 0.35) {
        return normalize(normal);
    }
    return snowflow_deformed_normal(position, normal);
}

#ifndef DJK_ENABLE_BAKED_SUN_RELIGHT
#define DJK_ENABLE_BAKED_SUN_RELIGHT false
#endif
static const bool ENABLE_BAKED_SUN_RELIGHT = DJK_ENABLE_BAKED_SUN_RELIGHT;

[[vk::binding(16, 2)]] StructuredBuffer<uint> legacy_dlight_surface_masks;
uint djk_count_legacy_dlight_surface_masks() { uint count,stride; legacy_dlight_surface_masks.GetDimensions(count,stride); return count; }

#ifndef DJK_ENABLE_VERTEX_DLIGHTS
#define DJK_ENABLE_VERTEX_DLIGHTS false
#endif
static const bool ENABLE_VERTEX_DLIGHTS = DJK_ENABLE_VERTEX_DLIGHTS;

struct LightingSettings {
    uint4 values;
    uint4 local_shadows;
    uint4 feature_flags;
    float4 map_ambient;
    float4 map_minlight;
    float4 baked_sun_direction_strength;
    float4 baked_sun_radiance;
    row_major float4x4 original_sun_shadow_view_proj;
    float4 original_sun_shadow_params;
    float4 baked_indirect_adjust;
    float4 baked_indirect_curve;
    uint4 baked_sun_debug_mode;
    float4 runtime_sun_direction;
    float4 runtime_sun_radiance;
};

[[vk::binding(2, 2)]] ConstantBuffer<LightingSettings> lighting_settings;

struct PointLight {
    float4 position_radius;
    float4 color_intensity;
    float4 emitter;
    float4 shape;
    float4 shadow;
};

[[vk::binding(0, 2)]] StructuredBuffer<PointLight> dynamic_lights;

float emitter_visibility(PointLight light, float3 direction_to_light) {

    if (light.shadow.w >= 0.5 && light.emitter.w > 2.5) {
        let cone_cos = dot(normalize(light.emitter.xyz), -direction_to_light);
        let inner = clamp(light.shape.x, -1.0, 1.0);
        let outer = clamp(light.shape.y, -1.0, inner);
        if (inner - outer <= 1.0e-5) {
            return select(cone_cos >= inner, 1.0, 0.0);
        }
        return smoothstep(outer, inner, cone_cos);
    }
    if (light.emitter.w < 0.5) {
        return 1.0;
    }
    let facing = dot(normalize(light.emitter.xyz), -direction_to_light);
    if (light.emitter.w > 1.5) {
        return abs(facing);
    }
    return max(facing, 0.0);
}

float local_light_attenuation(PointLight light, float distance_to_light) {

    let radius = max(light.position_radius.w, 1.0);
    if (light.shadow.y < 0.0) {

        let ratio = distance_to_light / radius;
        return pow(max(1.0 - ratio * ratio, 0.0), -light.shadow.y);
    }
    let edge = max(1.0 - distance_to_light / radius, 0.0);
    return edge * edge;
}

#ifndef DJK_ENABLE_MAP_LIGHT_SIMULATION
#define DJK_ENABLE_MAP_LIGHT_SIMULATION false
#endif
static const bool ENABLE_MAP_LIGHT_SIMULATION = DJK_ENABLE_MAP_LIGHT_SIMULATION;

#ifndef DJK_ENABLE_CLUSTERED_LITE_DLIGHTS
#define DJK_ENABLE_CLUSTERED_LITE_DLIGHTS false
#endif
static const bool ENABLE_CLUSTERED_LITE_DLIGHTS = DJK_ENABLE_CLUSTERED_LITE_DLIGHTS;

float local_light_surface_scale(PointLight light) {
    if (light.shadow.y < 0.0) {
        return 0.318309886;
    }
    if (ENABLE_MAP_LIGHT_SIMULATION && light.shadow.y > 0.5) {
        return 1.0;
    }
    if (ENABLE_CLUSTERED_LITE_DLIGHTS && light.shadow.w >= 0.5) {
        return 2.20;
    }
    return 0.35;
}

float3 transient_vertex_dlight(float3 world_position, float3 world_normal) {
    if (!ENABLE_VERTEX_DLIGHTS || camera.render_flags.x != 0u || lighting_settings.values.y == 0u) {
        return float3(0.0);
    }
    let start = min(lighting_settings.local_shadows.w, lighting_settings.values.y);
    let end = min(lighting_settings.values.y, start + 32u);
    let normal = normalize(world_normal);
    var result = float3(0.0);
    for (var i = start; i < end; i += 1u) {
        let light = dynamic_lights[i];
        if (light.shadow.w < 0.5) { continue; }
        let delta = light.position_radius.xyz - world_position;
        let distance_to_light = length(delta);
        let radius = max(light.position_radius.w, 1.0);
        if (distance_to_light <= 0.0001 || distance_to_light >= radius) { continue; }
        let light_direction = delta / distance_to_light;
        let ndotl = max(dot(normal, light_direction), 0.0);
        if (ndotl <= 0.0) { continue; }
        let emission_visibility = emitter_visibility(light, light_direction);
        if (emission_visibility <= 0.0) { continue; }
        if (light.shadow.y < 0.0) {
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

struct VertexLightgridSample {
    float4 direction;
    float4 lighting;
};

#ifndef DJK_MATERIAL_KEY_FLAGS_MASK
#define DJK_MATERIAL_KEY_FLAGS_MASK 0u
#endif
static const uint MATERIAL_KEY_FLAGS_MASK = DJK_MATERIAL_KEY_FLAGS_MASK;

#ifndef DJK_MATERIAL_KEY_FLAGS
#define DJK_MATERIAL_KEY_FLAGS 0u
#endif
static const uint MATERIAL_KEY_FLAGS = DJK_MATERIAL_KEY_FLAGS;

uint material_flags() {
    return (material.header.z & ~MATERIAL_KEY_FLAGS_MASK) | (MATERIAL_KEY_FLAGS & MATERIAL_KEY_FLAGS_MASK);
}

static const uint MATERIAL_FLAG_NORMAL_MAP = 0x00000008u;

static const uint MATERIAL_FLAG_ROUGHNESS_MAP = 0x00000010u;

static const uint MATERIAL_FLAG_METALLIC_MAP = 0x00000040u;

static const uint MATERIAL_FLAG_SPECULAR_MAP = 0x00000080u;

#ifndef DJK_PBR_VERTEX_LIGHTGRID
#define DJK_PBR_VERTEX_LIGHTGRID false
#endif
static const bool PBR_VERTEX_LIGHTGRID = DJK_PBR_VERTEX_LIGHTGRID;

#ifndef DJK_ENABLE_PBR
#define DJK_ENABLE_PBR false
#endif
static const bool ENABLE_PBR = DJK_ENABLE_PBR;

#ifndef DJK_ENABLE_DELUXE
#define DJK_ENABLE_DELUXE true
#endif
static const bool ENABLE_DELUXE = DJK_ENABLE_DELUXE;

struct StaticLightGridSettings {
    float4 origin_enabled;
    float4 inv_size;
    float4 bounds;
};

[[vk::binding(9, 2)]] ConstantBuffer<StaticLightGridSettings> static_lightgrid;

static const uint MATERIAL_FLAG_IMPLICIT_LIGHTMAP = 0x00000002u;

static const uint MATERIAL_FLAG_VERTEX_LIT = 0x00020000u;

float3 pbr_lightgrid_uvw(float3 position, float3 origin, float3 inverse_size, float3 bounds) {
    let grid = clamp((position - origin) * inverse_size, float3(0.0), max(bounds - float3(1.0), float3(0.0)));
    return (grid + float3(0.5)) / max(bounds, float3(1.0));
}

[[vk::binding(6, 2)]] Texture3D<float4> static_lightgrid_direction;

[[vk::binding(8, 2)]] SamplerState static_lightgrid_sampler;

float3 pbr_lightgrid_direction(float3 encoded, float3 geometric_normal) {
    let direction = encoded * 2.0 - float3(1.0);
    if (dot(direction, direction) > 1e-5) {
        let normalized = normalize(direction);
        if (dot(normalized, geometric_normal) > 0.2) { return normalized; }
    }
    return geometric_normal;
}

VertexLightgridSample sample_vertex_static_lightgrid(float3 world_position, float3 geometric_normal) {
    VertexLightgridSample result = {};
    result.direction = float4(0.0);
    result.lighting = float4(0.0);
    let has_pbr_brdf_map = (material_flags() & (MATERIAL_FLAG_NORMAL_MAP | MATERIAL_FLAG_ROUGHNESS_MAP | MATERIAL_FLAG_METALLIC_MAP | MATERIAL_FLAG_SPECULAR_MAP)) != 0u;
    if (!PBR_VERTEX_LIGHTGRID
        || !ENABLE_PBR
        || !ENABLE_DELUXE
        || static_lightgrid.origin_enabled.w < 0.5
        || (material_flags() & (MATERIAL_FLAG_IMPLICIT_LIGHTMAP | MATERIAL_FLAG_VERTEX_LIT)) == 0u
        || !has_pbr_brdf_map) {
        return result;
    }
    let jka_position = float3(world_position.x, -world_position.z, world_position.y);
    let uvw = pbr_lightgrid_uvw(jka_position, static_lightgrid.origin_enabled.xyz,
        static_lightgrid.inv_size.xyz, static_lightgrid.bounds.xyz);
    let sampled = static_lightgrid_direction.SampleLevel(static_lightgrid_sampler, uvw, 0.0);
    if (sampled.a > 0.0) {

        let direction = pbr_lightgrid_direction(sampled.rgb, geometric_normal);
        result.direction = float4(direction, 1.0);
    }
    return result;
}

#ifndef DJK_ENABLE_LEGACY_DLIGHTS
#define DJK_ENABLE_LEGACY_DLIGHTS false
#endif
static const bool ENABLE_LEGACY_DLIGHTS = DJK_ENABLE_LEGACY_DLIGHTS;

VertexOut world_vertex(VertexIn input, uint instance_index, uint legacy_dlight_surface_id) {
    VertexOut output = {};

    let allow_shell = !ENABLE_PLANAR_REFLECTIONS || camera.render_flags.x == 0u;
    var deformation = float4(input.position, 0.0);
    if (ENABLE_SURFACE_DEFORMATION) {
        deformation = deform_surface_deformation_vertex(
            input.position,
            input.normal,
            material_flags_w(),
            instance_index,
            allow_shell
        );
    }
    let world_position = foliage_wind_position(deformation.xyz, material_flags_w(), camera.foliage_wind);
    output.clip_position = mul(float4(world_position, 1.0), camera.view_proj);
    output.uv = generated_uv(input);
    output.lightmap_uv = input.lightmap_uv;
    output.color = input.color;
    if ((material_flags_w() & MATERIAL_FLAG_BAKED_ADDITIVE) != 0u) {
        output.color = baked_additive_vertex_gain(input.color, input.lightmap_uv.x);
    }
    output.sky_dir_ao = float4(world_position - camera.camera_pos_time.xyz, input.static_ao);
    output.world_position = world_position;
    output.world_normal = normalize(input.normal);
    if (ENABLE_SURFACE_DEFORMATION) {
        output.world_normal = surface_deformation_vertex_normal(
            input.position, input.normal, material_flags_w(), instance_index, allow_shell
        );
    }
    output.baked_sun_fit = float4(0.0);
    if (ENABLE_BAKED_SUN_RELIGHT && instance_index == 0u) {
        let surface_count = djk_count_legacy_dlight_surface_masks() / 5u;
        if (legacy_dlight_surface_id < surface_count) {
            let base = surface_count + legacy_dlight_surface_id * 4u;
            output.baked_sun_fit = asfloat(uint4(
                legacy_dlight_surface_masks[base], legacy_dlight_surface_masks[base + 1u],
                legacy_dlight_surface_masks[base + 2u], legacy_dlight_surface_masks[base + 3u]));
        }
    }
    output.vertex_dlight = transient_vertex_dlight(world_position, output.world_normal);
    output.shell_kind = select(instance_index != 0u, 1u, 0u);
    output.shell_coverage = deformation.w;
    let vertex_lightgrid = sample_vertex_static_lightgrid(world_position, output.world_normal);
    output.pbr_lightgrid_direction = vertex_lightgrid.direction;
    output.pbr_lightgrid_lighting = vertex_lightgrid.lighting;

    var legacy_dlight_bits = 0u;
    if (ENABLE_LEGACY_DLIGHTS) {
        legacy_dlight_bits = 0xffffffffu;
        if (instance_index == 0u && legacy_dlight_surface_id != 0xffffffffu) {
            if (legacy_dlight_surface_id < djk_count_legacy_dlight_surface_masks()) {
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
VertexOut vs_sky_legacy(VertexIn input, [[vk::location(6)]] uint legacy_dlight_surface_id : TEXCOORD6, uint instance_index : SV_InstanceID) {
    return sky_vertex(input, instance_index, legacy_dlight_surface_id);
}
