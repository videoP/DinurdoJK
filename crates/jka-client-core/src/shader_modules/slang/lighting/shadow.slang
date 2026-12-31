// Cascaded sun shadow casters. Loaded by renderer/screen_slang.rs; shadow.wgsl
// is the fallback and must match.
#include "abi.slang"
static const uint MATERIAL_FLAG_RGB_VERTEX = 1u;
static const uint MATERIAL_FLAG_WORLD_SPECULAR_ALPHA = 0x20000000u;
#include "djk_shared/water__tc_stretch_wave_279235a29a31.slang"


struct ShadowCaster {
    float4 view_proj[4];
    float4 camera_pos_time;
};


struct Material {
    uint4 header;
    float4 vector_s;
    float4 vector_t;
    float4 mods[8];
    float4 color;
    float4 params;
};

[[vk::binding(0, 0)]] ConstantBuffer<ShadowCaster> shadow : register(b0, space0);
[[vk::binding(0, 1)]] Texture2D<float4> base_texture : register(t0, space1);
[[vk::binding(1, 1)]] SamplerState base_sampler : register(s1, space1);
[[vk::binding(4, 1)]] ConstantBuffer<Material> material : register(b4, space1);

struct VertexIn {
    [[vk::location(0)]] float3 position : POSITION;
    [[vk::location(1)]] float2 uv : TEXCOORD0;
    [[vk::location(2)]] float2 lightmap_uv : TEXCOORD1;
    [[vk::location(5)]] float3 normal : NORMAL;
    [[vk::location(3)]] float4 color : COLOR0;
};

struct MaskVertexOut {
    float4 position : SV_Position;
    [[vk::location(0)]] float2 uv : TEXCOORD0;
    [[vk::location(1)]] float alpha_multiplier : TEXCOORD1;
};
#include "djk_shared/lighting__world_specular_alpha_1a752fc796e3.slang"

// JaPro: subtract the remap offset, then apply a positive clampTime.
// vector_t.w is reserved for the limit; zero leaves the clock unbounded.
float shader_stage_time() {
    let elapsed = shadow.camera_pos_time.w - material.params.w;
    return select(material.vector_t.w > 0.0, min(elapsed, material.vector_t.w), elapsed);
}

float2 generated_uv(VertexIn input) {
    var uv = input.uv;
    if (material.header.x == 1u) {
        uv = input.lightmap_uv;
    }
    if (material.header.x == 2u) {
        uv = float2(
            dot(input.position, material.vector_s.xyz),
            dot(input.position, material.vector_t.xyz)
        );
    }
    if (material.header.x == 3u) {
        let n = normalize(input.normal);
        let view = normalize(shadow.camera_pos_time.xyz - input.position);
        let reflected = reflect(-view, n);
        uv = float2(0.5 - reflected.z * 0.5, 0.5 - reflected.y * 0.5);
    }

    let time = shader_stage_time();
    for (uint i = 0u; i < 4u; i = i + 1u) {
        if (i >= material.header.y) {
            break;
        }
        let a = material.mods[i * 2u];
        let b = material.mods[i * 2u + 1u];
        let kind = uint(a.x + 0.5);
        if (kind == 1u) {
            // TaystJK RB_CalcScrollTexCoords wraps the offset before later tcMods.
            // This matters when rotate follows scroll: a whole-texture offset
            // cannot be discarded after the rotation.
            let scroll = a.yz * time;
            uv = uv + scroll - floor(scroll);
        }
        if (kind == 2u) {
            uv = uv * a.yz;
        }
        if (kind == 3u) {
            // TaystJK RB_CalcRotateTexCoords negates degrees-per-second.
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
            // Matches OpenJK's RB_CalcTurbulentTexCoords: driven by vertex
            // world position (scaled), not by the surface's own UV, which
            // aliases badly on any surface that tiles many times.
            let now = a.w + time * b.x;
            let wave = float2(
                sin((now + (input.position.x + input.position.y) * 0.0009765625) * 6.28318530718) * a.z,
                sin((now - input.position.z * 0.0009765625) * 6.28318530718) * a.z
            );
            uv = uv + wave;
        }
    }
    return uv;
}

float encode_sky_depth(float z) {
    return 0.5 + atan(z) / 3.14159265358979323846;
}

[shader("vertex")] float4 vs_main(VertexIn input) : SV_Position {
    return project(shadow.view_proj, float4(input.position, 1.0));
}

struct SkyVertexOut {
    float4 position : SV_Position;
    [[vk::location(0)]] float ndc_z : TEXCOORD0;
};

[shader("vertex")] SkyVertexOut vs_sky(VertexIn input) {
    let clip = project(shadow.view_proj, float4(input.position, 1.0));
    SkyVertexOut output;
    // Sky far outside the cascade's depth range must not be clipped: the
    // rasterized Z is a constant and fs_sky writes the real one.
    output.position = float4(clip.x, clip.y, 0.5 * clip.w, clip.w);
    // The light projection is orthographic, so this is linear over a face.
    output.ndc_z = clip.z / clip.w;
    return output;
}

// The encoding is curved, so it has to run per pixel. Interpolating it between
// the corners of a map-sized sky face put the sky behind the ground.
[shader("fragment")] float fs_sky(SkyVertexOut input) : SV_Depth {
    return encode_sky_depth(input.ndc_z);
}

[shader("vertex")] MaskVertexOut vs_mask(VertexIn input) {
    MaskVertexOut output;
    output.position = project(shadow.view_proj, float4(input.position, 1.0));
    output.uv = generated_uv(input);
    output.alpha_multiplier = material.color.a;
    if ((material.header.w & MATERIAL_FLAG_WORLD_SPECULAR_ALPHA) != 0u) {
        output.alpha_multiplier *= world_specular_alpha(input.position, input.normal, shadow.camera_pos_time.xyz);
    } else if ((material.header.z & MATERIAL_FLAG_RGB_VERTEX) != 0u) {
        output.alpha_multiplier *= input.color.a;
    }
    return output;
}

[shader("fragment")] void fs_mask(MaskVertexOut input) {
    let alpha = base_texture.Sample(base_sampler, input.uv).a * input.alpha_multiplier;
    if ((material.params.x > 0.0 && alpha < material.params.x || material.params.x < 0.0 && alpha >= -material.params.x)) {
        discard;
    }
}

[shader("fragment")] void fs_translucent_shadow(MaskVertexOut input) {
    let alpha = clamp(base_texture.Sample(base_sampler, input.uv).a * input.alpha_multiplier, 0.0, 1.0);
    // Stable 4x4 Bayer coverage converts authored translucency into fractional
    // directional-shadow coverage. PCF then resolves it into smooth partial
    // transmission without needing an additional full-resolution color atlas.
    let x = uint(input.position.x) & 3u;
    let y = uint(input.position.y) & 3u;
    let index = y * 4u + x;
    float bayer[16] = {
         0.0,  8.0,  2.0, 10.0,
        12.0,  4.0, 14.0,  6.0,
         3.0, 11.0,  1.0,  9.0,
        15.0,  7.0, 13.0,  5.0
    };
    let threshold = (bayer[index] + 0.5) / 16.0;
    if (alpha < threshold) {
        discard;
    }
}

