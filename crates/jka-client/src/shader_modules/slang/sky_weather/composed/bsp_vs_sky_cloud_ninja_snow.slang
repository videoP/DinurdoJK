// WP05 composed source translation; no native compiler/reflection results yet.
// Origin: sky_weather.bsp.wgsl.vs_sky_cloud
// Original upstream licenses apply (vendor/blue-water-sea-and-sky/LICENSE and shader notices).
// Matrices: transposed Slang representation, row_major ABI; WGSL M*v = mul(v,M).
typedef float4 DjkArray_float4_8[8];
typedef uint2 DjkArray_uint2_6[6];
DjkArray_uint2_6 make_DjkArray_uint2_6(uint2 a0, uint2 a1, uint2 a2, uint2 a3, uint2 a4, uint2 a5) { DjkArray_uint2_6 result = {a0, a1, a2, a3, a4, a5}; return result; }

struct SkyCloudOut {
    float4 clip_position : SV_Position;
    [[vk::location(0)]] float2 uv : TEXCOORD0;
    [[vk::location(1)]] nointerpolation float4 color : TEXCOORD1;
    [[vk::location(2)]] float direction_z : TEXCOORD2;
};

float3 sky_box_direction(uint face, float p, float q) {
    switch (face) {
        case 0u: { return float3(1.0, -p, q);  break; }
        case 1u: { return float3(p, 1.0, q);  break; }
        case 2u: { return float3(-1.0, p, q);  break; }
        case 3u: { return float3(-p, -1.0, q);  break; }
        case 4u: { return float3(-q, -p, 1.0);  break; }
        default: { return float3(q, -p, -1.0);  break; }
    }
}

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

float4 sky_box_clip(float3 d) {
    let position = camera.camera_pos_time.xyz + float3(d.x, d.z, -d.y) * 1024.0;
    var clip = mul(float4(position, 1.0), camera.view_proj);
    clip.z = 0.0;
    return clip;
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

static const uint MATERIAL_FLAG_RGB_VERTEX = 0x00000001u;

static const uint MATERIAL_FLAG_RGB_ONE_MINUS_VERTEX = 0x00080000u;

static const uint MATERIAL_FLAG_ALPHA_VERTEX = 0x00100000u;

static const uint MATERIAL_FLAG_ALPHA_ONE_MINUS_VERTEX = 0x00200000u;

static const uint MATERIAL_FLAG_RGB_WAVE = 0x08000000u;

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
    if (func == 0u) {
        v = sin(x * 6.28318530718);
    } else if (func == 1u) {
        v = select(x < 0.25, 4.0 * x, select(x >= 0.75, 4.0 * x - 4.0, 2.0 - 4.0 * x));
    } else if (func == 2u) {
        v = select(x < 0.5, 1.0, -1.0);
    } else if (func == 3u) {
        v = x;
    } else if (func == 4u) {
        v = 1.0 - x;
    } else {
        v = wave_noise((time + p.z) * p.w);
    }
    return p.x + v * p.y;
}

float rgb_wave_glow(uint func, float4 p, float time) {
    var v = wave_value(func, p, time);
    if (func < 5u && (camera.render_flags.y & (131072u | 262144u)) != 0u) {
        v = v * 0.5;
    }
    return clamp(v, 0.0, 1.0);
}

bool jk2_encoded_wave() {
    return (camera.render_flags.y & 524288u) != 0u;
}

float rgb_wave_color(uint func, float4 p, float time) {
    let g = rgb_wave_glow(func, p, time);
    if (jk2_encoded_wave()) {
        return select(g <= 0.04045, g / 12.92, pow((g + 0.055) / 1.055, 2.4));
    }
    return g;
}

static const uint MATERIAL_FLAG_ALPHA_WAVE = 0x10000000u;

float4 apply_wave_gens(float4 color) {
    var djk_out = color;
    let time = shader_stage_time();
    if ((material_flags() & MATERIAL_FLAG_RGB_WAVE) != 0u) {
        let g = rgb_wave_color(material.wave_funcs.x, material.wave_rgb, time);
        djk_out = float4(float3(g), djk_out.a);
    }
    if ((material_flags() & MATERIAL_FLAG_ALPHA_WAVE) != 0u) {
        djk_out.a = clamp(wave_value(material.wave_funcs.y, material.wave_alpha, time), 0.0, 1.0);
    }
    return djk_out;
}

float4 sky_cloud_stage_color(float4 vertex_color) {
    var stage_color = material.color;
    if ((material_flags() & MATERIAL_FLAG_RGB_VERTEX) != 0u) {
        stage_color = float4(stage_color.rgb * vertex_color.rgb, stage_color.a);
    } else if ((material_flags() & MATERIAL_FLAG_RGB_ONE_MINUS_VERTEX) != 0u) {
        stage_color = float4(stage_color.rgb * (float3(1.0) - vertex_color.rgb), stage_color.a);
    }
    if ((material_flags() & MATERIAL_FLAG_ALPHA_VERTEX) != 0u) {
        stage_color.a = stage_color.a * vertex_color.a;
    } else if ((material_flags() & MATERIAL_FLAG_ALPHA_ONE_MINUS_VERTEX) != 0u) {
        stage_color.a = stage_color.a * (1.0 - vertex_color.a);
    }
    return apply_wave_gens(stage_color);
}

[shader("vertex")]
SkyCloudOut vs_sky_cloud(uint vertex_index : SV_VertexID, uint face : SV_InstanceID) {
    let corners = make_DjkArray_uint2_6(
        uint2(0u, 0u), uint2(1u, 0u), uint2(1u, 1u),
        uint2(0u, 0u), uint2(1u, 1u), uint2(0u, 1u));
    let cell = vertex_index / 6u;
    let grid = uint2(cell % 8u, cell / 8u) + corners[vertex_index % 6u];
    let p = float(grid.x) * 0.25 - 1.0;
    let q = float(grid.y) * 0.25 - 1.0;
    let d = sky_box_direction(face, p, q);
    SkyCloudOut djk_out = {};
    djk_out.clip_position = sky_box_clip(d);
    djk_out.uv = apply_tc_mods(sky_cloud_uv(d, material.params.z), float3(0.0));

    djk_out.color = sky_cloud_stage_color(float4(1.0));
    djk_out.direction_z = d.z;
    return djk_out;
}
