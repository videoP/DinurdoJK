// WP04 source candidate, offline assembled before translation.
// Direct declaration candidate; host composition must be matched
#include "../translated/wp04_compat.slang"






[[vk::binding(0, 6)]] StructuredBuffer<RiverSprayParticle> river_spray_particles : register(t0, space6);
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
RiverSprayOut vs_spray(uint vertex : SV_VertexID, uint instance : SV_InstanceID) {
    var wp_out: RiverSprayOut = (RiverSprayOut)0;
    let p = river_spray_particles[instance];
    var corners = wp_array_0b58d1317d(float2(0.0, 0.0), float2(1.0, 0.0), float2(0.0, 1.0),
                                      float2(1.0, 0.0), float2(1.0, 1.0), float2(0.0, 1.0));
    let uv = corners[vertex % 6u];
    let alpha = river_spray_alpha(p.misc.y); 
    if (p.state.x != 0 || !river_spray_finite3(p.position_age.xyz) || alpha <= 0.0) {
        wp_out.clip = float4(2.0, 2.0, 2.0, 1.0); 
        return wp_out;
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
    wp_out.clip = mul(float4(map.x, map.z, -map.y, 1.0), camera.view_proj);
    wp_out.uv = uv;
    wp_out.world = world;
    wp_out.alpha_random = float2(alpha, p.misc.z);
    wp_out.tangent_right = right;
    wp_out.tangent_up = up;
    return wp_out;
}


float river_spray_sphere_mask(float2 a, float2 b, float radius, float hardness) {
    let normalized = length(a - b) / max(0.00001, radius);
    return saturate((1.0 - normalized) / max(1.0 - hardness, 0.00001));
}

[shader("fragment")]
[[vk::location(0)]] float4 fs_spray(RiverSprayOut wp_input) : SV_Target0 {
    let m = RIVER_SPRAY_MATERIAL; 
    let k = RIVER_SPRAY_MASK;     
    
    let noise_uv = wp_input.uv * m.z + float2(wp_input.alpha_random.y);
    let noise = wp_sample(river_spray_noise, river_spray_sampler, noise_uv).r;
    let normal_map = wp_sample(river_spray_normals, river_spray_sampler, noise_uv).xy;
    let mask_uv = wp_input.uv + float2((noise - m.w) * m.y);
    let opacity = river_spray_sphere_mask(mask_uv, float2(0.5), k.x, k.y) * m.x * wp_input.alpha_random.x;
    if (opacity <= 0.0) {
        discard;
    }
    
    
    
    let x = (wp_input.uv.x - 0.5) * 2.0;
    let y = (wp_input.uv.y - 0.5) * 2.0;
    let z2 = k.z * k.z - x * x - y * y;
    var base = float3(0.0, 0.0, 1.0);
    if (z2 >= 0.0) {
        base = float3(x, y, sqrt(z2));
    }
    let wp_sample_value = normal_map * 2.0 - 1.0;
    let detail = float3(wp_sample_value, sqrt(saturate(1.0 - dot(wp_sample_value, wp_sample_value))));
    let flattened = lerp(detail, float3(0.0, 0.0, 1.0), k.w);
    let t = float3(base.xy, base.z + 1.0);
    let u = float3(-flattened.xy, flattened.z);
    let tangent_normal = normalize(normalize(t * dot(t, u) - (base.z + 1.0) * u));
    
    let facing = -river_view.forward.xyz;
    let n = normalize(wp_input.tangent_right * tangent_normal.x + wp_input.tangent_up * tangent_normal.y + facing * tangent_normal.z);

    let diffuse_color = RIVER_SPRAY_BASE_COLOR; 
    var indirect: float3 = (float3)0;
    if (river_view.sun_illuminance.w > 0.5) {
        indirect = river_slw_sky_indirect(env_irradiance(env_map, env_sampler, env, river_slw_render_vector(n)));
    } else {
        
        let uv = (wp_input.world.xy - body.origin.xy) / body.grid.xy + 0.5;
        let ambient = wp_sample_level(ambient_texture, ambient_sampler, uv, 0.0);
        let directed = wp_sample_level(directed_texture, ambient_sampler, uv, 0.0);
        indirect = river_slw_classic_indirect(ambient, directed, n);
    }
    let l = river_view.sun_direction.xyz;
    let map_position = wp_input.world / RIVER_CM_PER_UNIT;
    let shadow = cascaded_shadow_visibility(float3(map_position.x, map_position.z, -map_position.y), river_slw_render_vector(n));
    let sun = river_view.sun_illuminance.rgb * shadow * max(0.25 + 0.5 * dot(n, l), 0.0);
    let color = diffuse_color * indirect + diffuse_color * (1.0 / 3.14159265358979) * sun;
    return float4(color, saturate(opacity));
}

func wp_array_0b58d1317d(a0: float2, a1: float2, a2: float2, a3: float2, a4: float2, a5: float2) -> float2[6] { var a: float2[6] = {a0, a1, a2, a3, a4, a5}; return a; }
