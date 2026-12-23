// River whitewater sprites: Niagara sprite renderer (FaceCamera, unaligned,
// renderer visibility tag 0) with M_SimpleSpray through MI_SimpleSpray.
// Copyright Epic Games, Inc. All Rights Reserved. See river_secondary.rs.
// Lighting deviation (not Unreal): the translucency lighting volume's SH2
// (TLM_VolumetricDirectional) is approximated by the water body's indirect
// term plus the shadowed sun through the SH2 cosine lobe 0.25 + 0.5 N.L.

[[vk::binding(0, 6)]] StructuredBuffer<RiverSprayParticle> river_spray_particles : register(t0, space6);

uint djk_length_river_spray_particles() { uint n, stride; river_spray_particles.GetDimensions(n,stride); return n; }

[[vk::binding(1, 6)]] Texture2D<float4> river_spray_noise : register(t1, space6);

[[vk::binding(2, 6)]] Texture2D<float4> river_spray_normals : register(t2, space6);

[[vk::binding(3, 6)]] SamplerState river_spray_sampler : register(s3, space6);

struct RiverSprayOut {
    float4 clip : SV_Position;
    [[vk::location(0)]] float2 uv : TEXCOORD0;
    [[vk::location(1)]] float3 world : TEXCOORD1;
    [[vk::location(2)]] nointerpolation float2 alpha_random : TEXCOORD2;
    [[vk::location(3)]] nointerpolation float3 tangent_right : TEXCOORD3;
    [[vk::location(4)]] nointerpolation float3 tangent_up : TEXCOORD4;
};

[shader("vertex")]
RiverSprayOut vs_spray(uint vertex : SV_VulkanVertexID, uint instance : SV_VulkanInstanceID) {
    RiverSprayOut djk_out = (RiverSprayOut)0;
    let p = river_spray_particles[instance];
    float2 corners[6] = {float2(0.0, 0.0), float2(1.0, 0.0), float2(0.0, 1.0),
        float2(1.0, 0.0), float2(1.0, 1.0), float2(0.0, 1.0)};
    let uv = corners[vertex % 6u];
    let alpha = river_spray_alpha(p.misc.y);
    if (p.state.x != 0 || !river_spray_finite3(p.position_age.xyz) || alpha <= 0.0) {
        djk_out.clip = float4(2.0, 2.0, 2.0, 1.0);
        return djk_out;
    }


    let camera_right = river_view.right.xyz;
    let camera_up = -river_view.up.xyz;
    let rotation = p.misc.x / 180.0 * 3.14159265358979;
    let s = sin(rotation);
    let c = cos(rotation);
    let right = camera_up * s + camera_right * c;
    let up = camera_up * c - camera_right * s;
    let size = abs(p.size.xy);
    let world = p.position_age.xyz + size.x * (uv.x - 0.5) * right + size.y * (uv.y - 0.5) * up;
    let map = world / RIVER_CM_PER_UNIT;
    djk_out.clip = mul(float4(map.x, map.z, -map.y, 1.0), camera.view_proj);
    djk_out.uv = uv;
    djk_out.world = world;
    djk_out.alpha_random = float2(alpha, p.misc.z);
    djk_out.tangent_right = right;
    djk_out.tangent_up = up;
    return djk_out;
}

// MaterialExpressionSphereMask: saturate((1 - |A-B|/R) / (1 - Hardness)).
float river_spray_sphere_mask(float2 a, float2 b, float radius, float hardness) {
    let normalized = length(a - b) / max(0.00001, radius);
    return saturate((1.0 - normalized) / max(1.0 - hardness, 0.00001));
}

[shader("fragment")]
float4 fs_spray(RiverSprayOut input) : SV_Target0 {
    let m = RIVER_SPRAY_MATERIAL;
    let k = RIVER_SPRAY_MASK;

    let noise_uv = input.uv * m.z + float2(input.alpha_random.y);
    let noise = textureSample(river_spray_noise, river_spray_sampler, noise_uv).r;
    let normal_map = textureSample(river_spray_normals, river_spray_sampler, noise_uv).xy;
    let mask_uv = input.uv + float2((noise - m.w) * m.y);
    let opacity = river_spray_sphere_mask(mask_uv, float2(0.5), k.x, k.y) * m.x * input.alpha_random.x;
    if (opacity <= 0.0) {
        discard;
    }



    let x = (input.uv.x - 0.5) * 2.0;
    let y = (input.uv.y - 0.5) * 2.0;
    let z2 = k.z * k.z - x * x - y * y;
    var base = float3(0.0, 0.0, 1.0);
    if (z2 >= 0.0) {
        base = float3(x, y, sqrt(z2));
    }
    let djk_sample = normal_map * 2.0 - 1.0;
    let detail = float3(djk_sample, sqrt(saturate(1.0 - dot(djk_sample, djk_sample))));
    let flattened = lerp(detail, float3(0.0, 0.0, 1.0), k.w);
    let t = float3(base.xy, base.z + 1.0);
    let u = float3(-flattened.xy, flattened.z);
    let tangent_normal = normalize(normalize(t * dot(t, u) - (base.z + 1.0) * u));

    let facing = -river_view.forward.xyz;
    let n = normalize(input.tangent_right * tangent_normal.x + input.tangent_up * tangent_normal.y + facing * tangent_normal.z);

    let diffuse_color = RIVER_SPRAY_BASE_COLOR;
    float3 indirect = (float3)0;
    if (river_view.sun_illuminance.w > 0.5) {
        indirect = river_slw_sky_indirect(env_irradiance(env_map, env_sampler, env, river_slw_render_vector(n)));
    } else {

        let uv = (input.world.xy - body.origin.xy) / body.grid.xy + 0.5;
        let ambient = textureSampleLevel(ambient_texture, ambient_sampler, uv, 0.0);
        let directed = textureSampleLevel(directed_texture, ambient_sampler, uv, 0.0);
        indirect = river_slw_classic_indirect(ambient, directed, n);
    }
    let l = river_view.sun_direction.xyz;
    let map_position = input.world / RIVER_CM_PER_UNIT;
    let shadow = cascaded_shadow_visibility(float3(map_position.x, map_position.z, -map_position.y), river_slw_render_vector(n));
    let sun = river_view.sun_illuminance.rgb * shadow * max(0.25 + 0.5 * dot(n, l), 0.0);
    let color = diffuse_color * indirect + diffuse_color * (1.0 / 3.14159265358979) * sun;
    return float4(color, saturate(opacity));
}
