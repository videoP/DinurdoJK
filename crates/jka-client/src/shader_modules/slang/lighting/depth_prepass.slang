// World depth, motion, reflection-policy and sky-normal prepass. Loaded by
// renderer/screen_slang.rs; depth_prepass.wgsl is the fallback and must match.
#include "abi.slang"
static const uint MATERIAL_FLAG_EMISSIVE_MAP = 0x00000100u;
static const uint MATERIAL_FLAG_EXPLICIT_LIGHTMAP = 0x00800000u;
static const uint MATERIAL_FLAG_GLASS = 0x00020000u;
static const uint MATERIAL_FLAG_GLOBAL_FOG = 0x04000000u;
static const uint MATERIAL_FLAG_HAS_LIGHTMAP = 0x01000000u;
static const uint MATERIAL_FLAG_IMPLICIT_LIGHTMAP = 0x00000002u;
static const uint MATERIAL_FLAG_PLANAR_ENVIRONMENT = 0x00002000u;
static const uint MATERIAL_FLAG_PLANAR_REFLECTION = 0x00001000u;
static const uint MATERIAL_FLAG_REFLECTION_PROBE = 0x00000800u;
static const uint MATERIAL_FLAG_RGB_VERTEX = 0x00000001u;
static const uint MATERIAL_FLAG_SSR = 0x00400000u;
static const uint MATERIAL_FLAG_THERMAL_LAVA = 0x00000008u;
static const uint MATERIAL_FLAG_THERMAL_SURFACELIGHT = 0x00000020u;
static const uint MATERIAL_FLAG_WATER_PRIMARY = 0x00010000u;
static const uint MATERIAL_FLAG_WORLD_SPECULAR_ALPHA = 0x20000000u;
static const uint MATERIAL_SURFACE_KIND_MASK = 0x00001f00u;
static const uint MATERIAL_SURFACE_KIND_SHIFT = 8u;
// TaystJK RB_CalcStretchTexCoords: reciprocal waveform scaled about (0.5, 0.5).
// Only evaluated for kind 6 (tcMod stretch).
float tc_stretch_wave(uint kind, float phase) {
    let x = frac(phase);
    if (kind == 0u) { return sin(x * 6.28318530718); }
    if (kind == 1u) { return select(x < 0.25, 4.0*x, select(x >= 0.75, 4.0*x - 4.0, 2.0 - 4.0*x)); }
    if (kind == 2u) { return select(x < 0.5, 1.0, -1.0); }
    if (kind == 3u) { return x; }
    if (kind == 4u) { return 1.0 - x; }
    // Stable noise approximation for GF_NOISE, where the reference uses a LUT.
    let n0 = floor(phase);
    let t = frac(phase);
    let a = frac(sin(n0 * 127.1) * 43758.5453) * 2.0 - 1.0;
    let b = frac(sin((n0 + 1.0) * 127.1) * 43758.5453) * 2.0 - 1.0;
    return lerp(a, b, t*t*(3.0 - 2.0*t));
}


struct Camera {
    float4 view_proj[4];
    float4 camera_pos_time;
    float4 clip_plane;
    uint4 render_flags;
    float4 camera_forward;
    float4 unjittered_view_proj[4];
    float4 previous_unjittered_view_proj[4];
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
};

struct PlanarReflectionSettings {
    float4 planes[4];
    float4 viewport;
    float4 debug;
};

[[vk::binding(0, 0)]] ConstantBuffer<Camera> camera : register(b0, space0);
[[vk::binding(0, 1)]] Texture2D<float4> base_texture : register(t0, space1);
[[vk::binding(1, 1)]] SamplerState base_sampler : register(s1, space1);
[[vk::binding(4, 1)]] ConstantBuffer<Material> material : register(b4, space1);
[[vk::binding(2, 2)]] ConstantBuffer<PlanarReflectionSettings> planar_reflection : register(b2, space2);

struct VertexIn {
    [[vk::location(0)]] float3 position : POSITION;
    [[vk::location(1)]] float2 uv : TEXCOORD1;
    [[vk::location(2)]] float2 lightmap_uv : TEXCOORD2;
    [[vk::location(5)]] float3 normal : TEXCOORD5;
    [[vk::location(3)]] float4 color : TEXCOORD3;
};


struct VertexOut {
    float4 clip_position : SV_Position;
    [[vk::location(0)]] float3 world_position : TEXCOORD0;
};

struct MaskVertexOut {
    float4 clip_position : SV_Position;
    [[vk::location(0)]] float2 uv : TEXCOORD0;
    [[vk::location(1)]] float alpha_multiplier : TEXCOORD1;
    [[vk::location(2)]] float3 world_position : TEXCOORD2;
};

// Only the live sky variants fetch this second stream. Original normals in
// VertexIn remain authoritative for authored UV generation and materials.
struct SkyVertexIn {
    [[vk::location(0)]] float3 position : POSITION;
    [[vk::location(1)]] float2 uv : TEXCOORD1;
    [[vk::location(2)]] float2 lightmap_uv : TEXCOORD2;
    [[vk::location(5)]] float3 normal : TEXCOORD5;
    [[vk::location(3)]] float4 color : TEXCOORD3;
    [[vk::location(6)]] float3 sky_normal : TEXCOORD6;
};
struct SkyVertexOut {
    float4 clip_position : SV_Position;
    [[vk::location(0)]] float3 world_position : TEXCOORD0;
    [[vk::location(1)]] float3 sky_normal : TEXCOORD1;
};
struct SkyMaskVertexOut {
    float4 clip_position : SV_Position;
    [[vk::location(0)]] float2 uv : TEXCOORD0;
    [[vk::location(1)]] float alpha_multiplier : TEXCOORD1;
    [[vk::location(2)]] float3 world_position : TEXCOORD2;
    [[vk::location(3)]] float3 sky_normal : TEXCOORD3;
};

// TaystJK rd-vanilla RB_CalcSpecularAlpha: the legacy BSP light position
// (-960, 1980, 96) is converted from JKA XYZ to render-space [x,z,-y].
// Generate the byte-normalized fourth-power alpha at each vertex, then interpolate.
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

// JaPro: subtract the remap offset, then apply a positive clampTime.
// vector_t.w is reserved for the limit; zero leaves the clock unbounded.
float shader_stage_time() {
    let elapsed = camera.camera_pos_time.w - material.params.w;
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
        let view = normalize(camera.camera_pos_time.xyz - input.position);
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

[shader("vertex")] VertexOut vs_main(VertexIn input) {
    VertexOut result;
    result.clip_position = project(camera.view_proj, float4(input.position, 1.0));
    result.world_position = input.position;
    return result;
}

[shader("vertex")] MaskVertexOut vs_mask(VertexIn input) {
    MaskVertexOut result;
    result.clip_position = project(camera.view_proj, float4(input.position, 1.0));
    result.uv = generated_uv(input);
    result.world_position = input.position;
    result.alpha_multiplier = material.color.a;
    if ((material.header.w & MATERIAL_FLAG_WORLD_SPECULAR_ALPHA) != 0u) {
        result.alpha_multiplier *= world_specular_alpha(input.position, input.normal, camera.camera_pos_time.xyz);
    } else if ((material.header.z & MATERIAL_FLAG_RGB_VERTEX) != 0u) {
        result.alpha_multiplier *= input.color.a;
    }
    return result;
}

struct FragmentOut {
    float linear_depth : SV_Target0;
    float2 motion_vector : SV_Target1;
    // R: SSR eligible; G: active planar winner this frame;
    // B: cached roughness hint; A: probe available.
    float4 reflection_policy : SV_Target2;
};
struct SkyFragmentOut {
    float linear_depth : SV_Target0;
    float2 motion_vector : SV_Target1;
    float4 reflection_policy : SV_Target2;
    float2 sky_normal : SV_Target3;
};

[shader("vertex")] SkyVertexOut vs_sky(SkyVertexIn input) {
    SkyVertexOut result; result.clip_position = project(camera.view_proj, float4(input.position, 1.0)); result.world_position = input.position; result.sky_normal = input.sky_normal; return result;
}
[shader("vertex")] SkyMaskVertexOut vs_sky_mask(SkyVertexIn input) {
    VertexIn authored; authored.position = input.position; authored.uv = input.uv; authored.lightmap_uv = input.lightmap_uv; authored.normal = input.normal; authored.color = input.color;
    var alpha = material.color.a;
    if ((material.header.z & MATERIAL_FLAG_RGB_VERTEX) != 0u) { alpha *= input.color.a; }
    SkyMaskVertexOut result; result.clip_position = project(camera.view_proj, float4(input.position, 1.0)); result.uv = generated_uv(authored); result.alpha_multiplier = alpha; result.world_position = input.position; result.sky_normal = input.sky_normal; return result;
}
float2 sky_normal_encoded(float3 normal) {
    // Out-of-range sentinel for movers/invalid data. No stale world normal
    // may be applied to main-pass-only surfaces or foreground model pixels.
    if (dot(normal, normal) < 0.5) { return float2(2.0); }
    let n = normal / (abs(normal.x) + abs(normal.y) + abs(normal.z));
    if (n.z < 0.0) {
        return (float2(1.0) - abs(n.yx)) * select(n.xy >= float2(0.0), float2(1.0), float2(-1.0));
    }
    return n.xy;
}
FragmentOut depth_fragment(float3 world_position);
[shader("fragment")] SkyFragmentOut fs_sky(SkyVertexOut input) {
    let base = depth_fragment(input.world_position);
    SkyFragmentOut result; result.linear_depth = base.linear_depth; result.motion_vector = base.motion_vector; result.reflection_policy = base.reflection_policy; result.sky_normal = sky_normal_encoded(input.sky_normal); return result;
}
[shader("fragment")] SkyFragmentOut fs_sky_mask(SkyMaskVertexOut input) {
    let alpha = base_texture.Sample(base_sampler, input.uv).a * input.alpha_multiplier;
    if (material.params.x > 0.0 && alpha < material.params.x || material.params.x < 0.0 && alpha >= -material.params.x) { discard; }
    let base = depth_fragment(input.world_position);
    SkyFragmentOut result; result.linear_depth = base.linear_depth; result.motion_vector = base.motion_vector; result.reflection_policy = base.reflection_policy; result.sky_normal = sky_normal_encoded(input.sky_normal); return result;
}

bool material_matches_planar_plane(float4 selected_plane) {
    let material_len2 = dot(material.planar_plane.xyz, material.planar_plane.xyz);
    if (material_len2 <= 0.5) {
        return false;
    }
    let material_n = normalize(material.planar_plane.xyz);
    let selected_n = normalize(selected_plane.xyz);
    let alignment = dot(material_n, selected_n);
    let plane_delta = select(alignment >= 0.0, abs(material.planar_plane.w - selected_plane.w), abs(material.planar_plane.w + selected_plane.w));
    return abs(alignment) > 0.999 && plane_delta < 2.0;
}


bool active_planar_for_surface(float3 world_position) {
    let planar_candidate = (material.header.z & (MATERIAL_FLAG_PLANAR_REFLECTION | MATERIAL_FLAG_PLANAR_ENVIRONMENT)) != 0u;
    if (!planar_candidate || planar_reflection.viewport.z <= 0.5) {
        return false;
    }
    let promoted_environment = (material.header.z & MATERIAL_FLAG_PLANAR_ENVIRONMENT) != 0u;
    let active_count = min(uint(planar_reflection.viewport.z + 0.5), 4u);
    for (uint slot = 0u; slot < 4u; slot = slot + 1u) {
        if (slot >= active_count) {
            break;
        }
        let selected_plane = planar_reflection.planes[slot];
        if (dot(selected_plane.xyz, selected_plane.xyz) <= 0.5) {
            continue;
        }
        if (promoted_environment) {
            let selected_n = normalize(selected_plane.xyz);
            if (abs(dot(selected_n, world_position) + selected_plane.w) < 0.5) {
                return true;
            }
        } else if (material_matches_planar_plane(selected_plane)) {
            return true;
        }
    }
    return false;
}

float4 reflection_policy(float3 world_position) {
    // R >= 0.5 stays "SSR eligible". The quarter steps additionally mark
    // lightmapped world (0.25 / 0.75): the Blue Water sky world-light pass skips
    // those pixels when the composed lightmap already carries that light.
    let lightmapped = (material.header.z & (MATERIAL_FLAG_IMPLICIT_LIGHTMAP | MATERIAL_FLAG_EXPLICIT_LIGHTMAP | MATERIAL_FLAG_HAS_LIGHTMAP)) != 0u || material.header.x == 1u;
    let ssr_eligible = select((material.header.z & MATERIAL_FLAG_SSR) != 0u, select(lightmapped, 0.75, 1.0), select(lightmapped, 0.25, 0.0));
    let active_planar = select(active_planar_for_surface(world_position), 1.0, 0.0);
    // Alpha is an Rgba8Unorm channel. Pack two exact bits into its four
    // representable thirds: bit 0 = reflection probe, bit 1 = BSP global fog.
    // This avoids allocating another full-resolution policy target merely to
    // reproduce OpenJK's legacy framebuffer-space global fog pass.
    let probe_bit = select((material.header.z & MATERIAL_FLAG_REFLECTION_PROBE) != 0u, 1u, 0u);
    let global_fog_bit = select((material.header.z & MATERIAL_FLAG_GLOBAL_FOG) != 0u, 2u, 0u);
    let packed_policy = float(probe_bit | global_fog_bit) / 3.0;
    return float4(
        ssr_eligible,
        active_planar,
        clamp(material.pbr_params0.w, 0.0, 1.0),
        packed_policy
    );
}

float2 bevy_motion_vector(float3 world_position) {
    // Faithful to Bevy's MOTION_VECTOR_PREPASS convention: motion is computed
    // from unjittered current/previous clip positions and stored as a UV offset.
    let current_clip_t = project(camera.unjittered_view_proj, float4(world_position, 1.0));
    let current_clip = current_clip_t.xy / current_clip_t.w;
    let previous_clip_t = project(camera.previous_unjittered_view_proj, float4(world_position, 1.0));
    let previous_clip = previous_clip_t.xy / previous_clip_t.w;
    return (current_clip - previous_clip) * float2(0.5, -0.5);
}

// Radial distance is not affine across a triangle, so interpolating a
// per-vertex distance overestimates it inside large polygons (a floor triangle
// under a third-person camera could read several times too far). World
// position is affine and interpolates exactly; take the distance per fragment.
float radial_depth(float3 world_position) {
    return distance(world_position, camera.camera_pos_time.xyz);
}

// Only the thermal-specific prepass PSOs call this classifier.  The regular
// prepass retains roughness in policy.b for SSR and does no thermal work.
float thermal_world_material() {
    let kind = (material.header.w & MATERIAL_SURFACE_KIND_MASK) >> MATERIAL_SURFACE_KIND_SHIFT;
    var heat = 0.15; // unknown concrete/stone
    switch (kind) {
        case 1u: case 2u: { heat = 0.24; break; }  // wood
        case 3u: case 4u: { heat = 0.19; break; }  // metal: variable with heating, not automatically hot
        case 5u: case 6u: { heat = 0.11; break; }  // grass / vegetation
        case 7u: { heat = 0.22; break; }      // dirt
        case 8u: { heat = 0.30; break; }      // sand
        case 9u: { heat = 0.20; break; }      // gravel
        case 10u: { heat = 0.07; break; }     // glass
        case 14u: { heat = 0.025; break; }   // snow
        case 17u: { heat = 0.13; break; }    // mud
        case 21u: case 22u: { heat = 0.22; break; } // fabric/canvas
        case 24u: case 25u: { heat = 0.23; break; } // rubber/plastic
        case 27u: { heat = 0.18; break; }    // carpet
        default: break;
    }
    if ((material.header.w & MATERIAL_FLAG_GLASS) != 0u) {
        heat = 0.065; // JKA glass material override
    }
    if ((material.header.z & MATERIAL_FLAG_WATER_PRIMARY) != 0u) {
        heat = 0.055; // promoted JKA water stage
    }
    // An additive or glow stage does NOT heat its entire parent material:
    // landing pads, consoles and similar shaders have a cool opaque base and
    // small animated emissive overlays. Those stages are replayed at their
    // authored UVs/rgbGen/blend into the thermal-only glow capture and sampled
    // per pixel in thermal_glow_heat (post.wgsl). Giving the base draw a heat
    // floor here would falsely heat the entire surface.
    // q3map_surfacelight is an explicit authored whole-surface emitter.
    if ((material.header.w & MATERIAL_FLAG_THERMAL_SURFACELIGHT) != 0u) {
        heat = max(heat, 0.76);
    }
    // Authored surfaceparm lava and compiled CONTENTS_LAVA take priority over
    // generic water, glass and material hints, including emissive stage flags.
    if ((material.header.w & MATERIAL_FLAG_THERMAL_LAVA) != 0u) { return 0.80; }
    // BSP shader emission and stage glow are explicit hints; only the
    // active-only depth variant reads them. This is not a true heat source.
    if ((material.header.z & MATERIAL_FLAG_EMISSIVE_MAP) != 0u) {
        heat = max(heat, 0.72);
    }
    return heat;
}

// Photographic NIR (700-1000 nm) reflectance estimates. This is *not*
// temperature: q3map surface types predict the Wood effect, dark water/glass
// and varying fabric response. Real spectral reflectance requires measured
// material data; RGB alone cannot recover it. The NIR-only prepass writes B
// into the existing policy attachment, so no extra full-screen target exists.
float nir_world_reflectance() {
    let kind = (material.header.w & MATERIAL_SURFACE_KIND_MASK) >> MATERIAL_SURFACE_KIND_SHIFT;
    var reflectance = 0.47;  // unknown masonry/concrete
    switch (kind) {
        case 1u: case 2u: { reflectance = 0.52; break; }  // wood
        case 3u: case 4u: { reflectance = 0.36; break; }  // metal
        case 5u: case 6u: { reflectance = 0.79; break; }  // vegetation: Wood effect
        case 7u: case 9u: case 17u: { reflectance = 0.48; break; } // soil / gravel / mud
        case 8u: { reflectance = 0.68; break; }  // sand
        case 10u: { reflectance = 0.12; break; } // glass
        case 14u: { reflectance = 0.76; break; } // snow
        case 21u: case 22u: { reflectance = 0.27; break; } // cloth: dark dyed fabric preset
        case 24u: case 25u: { reflectance = 0.38; break; } // rubber/plastic
        case 27u: { reflectance = 0.24; break; } // carpet
        default: break;
    }
    if ((material.header.w & MATERIAL_FLAG_GLASS) != 0u) { reflectance = 0.10; }
    if ((material.header.z & MATERIAL_FLAG_WATER_PRIMARY) != 0u) { reflectance = 0.055; } // water
    // Unlike LWIR, emissive/glow/lava *do not* imply strong reflected NIR.
    return reflectance;
}

FragmentOut depth_fragment(float3 world_position) {
    FragmentOut result;
    result.linear_depth = radial_depth(world_position);
    // SSR, fog, AO and depth consumers do not need Bevy motion vectors.
    // Only TAA samples this attachment. Avoid two extra 4x4 matrix transforms
    // per BSP pixel when TAA is off (the attachment remains bound for the
    // other prepass consumers; full MRT specialization can follow separately).
    result.motion_vector = float2(0.0);
    if ((camera.render_flags.y & 4u) != 0u) {
        result.motion_vector = bevy_motion_vector(world_position);
    }
    result.reflection_policy = reflection_policy(world_position);
    return result;
}

[shader("fragment")] FragmentOut fs_main(VertexOut input) {
    return depth_fragment(input.world_position);
}

[shader("fragment")] FragmentOut fs_thermal(VertexOut input) {
    FragmentOut result;
    result.linear_depth = radial_depth(input.world_position);
    // SSR, fog, AO and depth consumers do not need Bevy motion vectors.
    // Only TAA samples this attachment. Avoid two extra 4x4 matrix transforms
    // per BSP pixel when TAA is off (the attachment remains bound for the
    // other prepass consumers; full MRT specialization can follow separately).
    result.motion_vector = float2(0.0);
    if ((camera.render_flags.y & 4u) != 0u) {
        result.motion_vector = bevy_motion_vector(input.world_position);
    }
    result.reflection_policy = reflection_policy(input.world_position);
    result.reflection_policy.b = thermal_world_material();
    return result;
}

[shader("fragment")] FragmentOut fs_mask(MaskVertexOut input) {
    let alpha = base_texture.Sample(base_sampler, input.uv).a * input.alpha_multiplier;
    if ((material.params.x > 0.0 && alpha < material.params.x || material.params.x < 0.0 && alpha >= -material.params.x)) {
        discard;
    }
    FragmentOut result;
    result.linear_depth = radial_depth(input.world_position);
    // SSR, fog, AO and depth consumers do not need Bevy motion vectors.
    // Only TAA samples this attachment. Avoid two extra 4x4 matrix transforms
    // per BSP pixel when TAA is off (the attachment remains bound for the
    // other prepass consumers; full MRT specialization can follow separately).
    result.motion_vector = float2(0.0);
    if ((camera.render_flags.y & 4u) != 0u) {
        result.motion_vector = bevy_motion_vector(input.world_position);
    }
    result.reflection_policy = reflection_policy(input.world_position);
    return result;
}

[shader("fragment")] FragmentOut fs_thermal_mask(MaskVertexOut input) {
    let alpha = base_texture.Sample(base_sampler, input.uv).a * input.alpha_multiplier;
    if ((material.params.x > 0.0 && alpha < material.params.x || material.params.x < 0.0 && alpha >= -material.params.x)) {
        discard;
    }
    FragmentOut result;
    result.linear_depth = radial_depth(input.world_position);
    // SSR, fog, AO and depth consumers do not need Bevy motion vectors.
    // Only TAA samples this attachment. Avoid two extra 4x4 matrix transforms
    // per BSP pixel when TAA is off (the attachment remains bound for the
    // other prepass consumers; full MRT specialization can follow separately).
    result.motion_vector = float2(0.0);
    if ((camera.render_flags.y & 4u) != 0u) {
        result.motion_vector = bevy_motion_vector(input.world_position);
    }
    result.reflection_policy = reflection_policy(input.world_position);
    result.reflection_policy.b = thermal_world_material();
    return result;
}

// NIR uses the normal prepass geometry / alpha coverage and a separate
// lazy pipeline. Dynamic-model B remains 0.81 (prop) or 0.83+ (body).
[shader("fragment")] FragmentOut fs_nir(VertexOut input) {
    FragmentOut result;
    result.linear_depth = radial_depth(input.world_position);
    result.motion_vector = float2(0.0);
    if ((camera.render_flags.y & 4u) != 0u) {
        result.motion_vector = bevy_motion_vector(input.world_position);
    }
    result.reflection_policy = reflection_policy(input.world_position);
    result.reflection_policy.b = nir_world_reflectance();
    return result;
}

[shader("fragment")] FragmentOut fs_nir_mask(MaskVertexOut input) {
    let alpha = base_texture.Sample(base_sampler, input.uv).a * input.alpha_multiplier;
    if (material.params.x > 0.0 && alpha < material.params.x || material.params.x < 0.0 && alpha >= -material.params.x) {
        discard;
    }
    FragmentOut result;
    result.linear_depth = radial_depth(input.world_position);
    result.motion_vector = float2(0.0);
    if ((camera.render_flags.y & 4u) != 0u) {
        result.motion_vector = bevy_motion_vector(input.world_position);
    }
    result.reflection_policy = reflection_policy(input.world_position);
    result.reflection_policy.b = nir_world_reflectance();
    return result;
}

// Rain-only linear-depth prepass. Unlike the general spatial-post prepass,
// these entry points write only radial depth (plus hardware depth).
[shader("fragment")] float fs_rain(VertexOut input) : SV_Target0 {
    return radial_depth(input.world_position);
}

[shader("fragment")] float fs_rain_mask(MaskVertexOut input) : SV_Target0 {
    let alpha = base_texture.Sample(base_sampler, input.uv).a * input.alpha_multiplier;
    if ((material.params.x > 0.0 && alpha < material.params.x || material.params.x < 0.0 && alpha >= -material.params.x)) {
        discard;
    }
    return radial_depth(input.world_position);
}

// Depth-only alpha test for the Hi-Z early pass. Opaque surfaces need no
// fragment stage at all (`vs_main` alone); this is only for alpha-tested ones.
[shader("fragment")] void fs_depth_mask(MaskVertexOut input) {
    let alpha = base_texture.Sample(base_sampler, input.uv).a * input.alpha_multiplier;
    if ((material.params.x > 0.0 && alpha < material.params.x || material.params.x < 0.0 && alpha >= -material.params.x)) {
        discard;
    }
}

