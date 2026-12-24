// WP06: port of fx_sprite.wgsl, including referenced named WGSL sections.
// Live on Vulkan. Keep in step with fx_sprite.wgsl, the other-backend path.
struct Camera {
    column_major float4x4 view_proj;
    float4 camera_pos_time;
    float4 clip_plane;
    uint4 render_flags;
    float4 camera_forward;
};

#ifndef DJK_ENABLE_LEGACY_FOG
#define DJK_ENABLE_LEGACY_FOG 0
#endif
static const bool ENABLE_LEGACY_FOG = DJK_ENABLE_LEGACY_FOG != 0;

#ifndef DJK_FORCE_FOG_BLACK
#define DJK_FORCE_FOG_BLACK 0
#endif
static const bool FORCE_FOG_BLACK = DJK_FORCE_FOG_BLACK != 0;

[[vk::binding(0, 0)]] ConstantBuffer<Camera> camera : register(b0, space0);
[[vk::binding(0, 1)]] Texture2D<float4> base_texture : register(t0, space1);
[[vk::binding(1, 1)]] SamplerState base_sampler : register(s1, space1);

struct EntityLightingSettings {
    uint4 values;
    float4 legacy_fog_color_depth;
    float4 legacy_fog_params;
};
[[vk::binding(2, 1)]] ConstantBuffer<EntityLightingSettings> entity_lighting : register(b2, space1);
#include "djk_shared/interface__InstanceIn_e855cf8278d6.slang"
#include "djk_shared/electro.slang"

struct VertexOut {
    float4 clip_position : SV_Position;
    [[vk::location(0)]] float2 uv : TEXCOORD0;
    [[vk::location(1)]] float4 color : TEXCOORD1;
    [[vk::location(2)]] float3 world_position : TEXCOORD2;
    [[vk::location(3)]] float lightning_layer : TEXCOORD3;
    [[vk::location(4)]] float lightning_time : TEXCOORD4;
};

float bolt_hash(float n) {
    return frac(sin(n * 127.1 + 78.233) * 43758.5453);
}

float3 bolt_point(float3 a, float3 b, float t, float seed, float chaos, float sample_time) {
    let ray = b - a;
    let bolt_len = max(length(ray), 0.001);
    let direction = ray / bolt_len;
    let reference = ((abs(direction.y) > 0.9) ? (float3(0.0, 0.0, 1.0)) : (float3(0.0, 1.0, 0.0)));
    let side = normalize(cross(direction, reference));
    let other = normalize(cross(direction, side));

    let node = round(t * 24.0);
    let step = sample_time * 34.0;
    let phase = floor(step);
    let blend = smoothstep(0.10, 0.88, frac(step));
    let key = node * 27.113 + seed * 91.39;
    let j0 = float2(bolt_hash(key + phase * 11.31), bolt_hash(key + phase * 15.17));
    let j1 = float2(bolt_hash(key + (phase + 1.0) * 11.31), bolt_hash(key + (phase + 1.0) * 15.17));
    let jitter = lerp(j0, j1, blend) * 2.0 - float2(1.0);

    let envelope = pow(max(sin(t * 3.14159265), 0.0), 0.75);
    let amplitude = min(15.0, bolt_len * 0.08 + 1.5) * (1.0 + min(chaos, 10.0) * 0.03);
    return lerp(a, b, t) + (side * jitter.x + other * jitter.y) * amplitude * envelope;
}

VertexOut lightning_vertex(InstanceIn input, uint vertex_index) {
    float2 corner[6] = {
        float2(1.0, 1.0), float2(-1.0, 1.0),
        float2(1.0, -1.0), float2(1.0, -1.0),
        float2(-1.0, 1.0), float2(-1.0, -1.0)};
    let quad = vertex_index / 6u;
    let local = corner[vertex_index % 6u];
    let along = (float(quad) + ((local.y > 0.0) ? (0.0) : (1.0))) / 24.0;
    let branch = input.up.y > 3.5 && input.up.y < 4.5;
    let t = ((branch) ? (lerp(0.38, 0.78, along)) : (along));
    let a = input.origin.xyz;
    let b = input.left.xyz;
    var center = bolt_point(a, b, t, input.left.w, input.up.z, input.up.w);
    if (branch) {
        let ray = normalize(b - a);
        let side = normalize(cross(ray, ((abs(ray.y) > 0.9) ? (float3(0.0, 0.0, 1.0)) : (float3(0.0, 1.0, 0.0)))));
        let angle = sin(along * 3.14159265);
        center += side * angle * (1.5 + 0.025 * distance(a, b));
    }
    let direction = normalize(b - a);
    let view = normalize(camera.camera_pos_time.xyz - center);
    var across = cross(direction, view);
    if (dot(across, across) < 0.0001) {
        across = cross(direction, ((abs(direction.y) > 0.9) ? (float3(0.0, 0.0, 1.0)) : (float3(0.0, 1.0, 0.0))));
    }
    across = normalize(across);
    let taper = 0.45 + 0.55 * pow(max(sin(along * 3.14159265), 0.0), 0.3);
    let world = center + across * local.x * input.up.x * taper;
    let pulse = 0.82 + 0.18 * sin(input.up.w * 46.0 + input.left.w * 19.0);
    let filament = input.up.y > 2.5 && input.up.y < 3.5;
    VertexOut output;
    output.lightning_layer = input.up.y;
    output.lightning_time = input.up.w;
    if (input.up.y > 4.5) {

        let flare_view = normalize(camera.camera_pos_time.xyz - b);
        let basis = ((abs(flare_view.z) > 0.9) ? (float3(0.0, 1.0, 0.0)) : (float3(0.0, 0.0, 1.0)));
        let flare_right = normalize(cross(flare_view, basis));
        let flare_up = cross(flare_right, flare_view);
        let flash = input.up.x * 2.8 * pulse;
        let flare_world = b + flash * (flare_right * local.x + flare_up * local.y);
        output.clip_position = ((quad > 0u) ? (float4(-3.0, -3.0, 0.0, 1.0)) : (mul(camera.view_proj, float4(flare_world, 1.0))));
        output.uv = float2(0.5) + local * 0.5;
        output.color = float4(lerp(input.color.rgb, float3(1.0), 0.62), input.color.a * pulse);
        output.world_position = flare_world;
        return output;
    }
    output.clip_position = mul(camera.view_proj, float4(world, 1.0));
    output.uv = float2(((local.x > 0.0) ? (0.0) : (1.0)), t);
    output.color = float4(lerp(input.color.rgb, float3(1.0), ((filament) ? (0.82) : (0.0))),
        input.color.a * pulse);
    output.world_position = world;
    return output;
}

[shader("vertex")]
VertexOut vs_main(InstanceIn input, uint vertex_index : SV_VulkanVertexID) {
    if (input.origin.w > 0.5) {
        return lightning_vertex(input, vertex_index);
    }

    float2 corners[6] = {
        float2( 1.0,  1.0),
        float2(-1.0,  1.0),
        float2( 1.0, -1.0),
        float2( 1.0, -1.0),
        float2(-1.0,  1.0),
        float2(-1.0, -1.0),
    };
    float2 uvs[6] = {
        float2(0.0, 0.0),
        float2(1.0, 0.0),
        float2(0.0, 1.0),
        float2(0.0, 1.0),
        float2(1.0, 0.0),
        float2(1.0, 1.0),
    };
    let corner = corners[vertex_index];
    let world = input.origin.xyz + input.left.xyz * corner.x + input.up.xyz * corner.y;
    VertexOut output;
    output.clip_position = mul(camera.view_proj, float4(world, 1.0));
    output.uv = uvs[vertex_index];
    output.color = input.color;
    output.world_position = world;

    output.lightning_layer = max(-input.origin.w, 0.0);
    // For analytic strands this is the projected half length in radii.
    output.lightning_time = input.left.w;
    if (input.origin.w <= -7.0) {
        // Each link covers its own part of one continuous Shadertoy canvas.
        output.uv = float2(input.up.w + uvs[vertex_index].y * input.color.a, uvs[vertex_index].x);
    }
    return output;
}

float3 apply_self_legacy_fog(float3 rgb, float3 world_position, bool fog_to_black) {
    if (!ENABLE_LEGACY_FOG) {
        return rgb;
    }
    let mode = entity_lighting.legacy_fog_params.x;
    if (mode < 0.5) {
        return rgb;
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
    let fog_color = ((fog_to_black) ? (float3(0.0)) : (entity_lighting.legacy_fog_color_depth.rgb));
    return lerp(rgb, fog_color, clamp(amount, 0.0, 1.0));
}

float4 fogged(float4 color, float3 world_position, bool fog_to_black) {
    return float4(apply_self_legacy_fog(color.rgb, world_position, fog_to_black || FORCE_FOG_BLACK), color.a);
}

float4 energy_color(VertexOut input, float4 tex, bool fog_black) {
    if (input.lightning_layer < 0.5) {
        return fogged(tex * input.color, input.world_position, fog_black);
    }

    [branch] if (input.lightning_layer > 6.5) {
        let rgb = electroColor(input.uv, 9.0 / 16.0, input.lightning_time);
        // Shadertoy ends at the viewport. In world space let the outer
        // haze taper into the two attachments without losing the core.
        let endDistance = min(input.uv.x, 1.0 - input.uv.x);
        let fadeWidth = 0.003 + 0.52 * abs(input.uv.y - 0.5);
        let mask = smoothstep(0.0, fadeWidth, endDistance);
        return fogged(float4(rgb * input.color.rgb * mask, 1.0), input.world_position, fog_black);
    }
    if (input.lightning_layer > 5.5) {
        // Distance to a finite segment. Round caps join successive kinks.
        // Stock blueLine uses ONE/ONE so radiance must include the gain.
        let p = 2.0 * input.uv - 1.0;
        let extent = input.lightning_time;
        let cap = max(abs(p.y) * (extent + 1.0) - extent, 0.0);
        let d = length(float2(p.x, cap));
        let x = d * 15.0;
        let pixel = fwidth(p.x) * 7.5;
        let variance = 1.0 + pixel * pixel;
        let core = exp(-x*x / variance) * rsqrt(variance);
        let skin = 1.0 / (1.0 + 0.29*x*x);
        let haze = exp(-d * 4.0) * smoothstep(0.0, 1.0, extent);
        let tint = input.color.rgb;
        let peak = max(tint.r, max(tint.g, tint.b));
        let hot = lerp(tint, float3(peak), input.color.a);
        let radiance = hot * (1.85*core) + tint * (0.74*skin + 0.24*haze);
        let edge = 1.0 - smoothstep(0.65, 1.0, d);
        return fogged(float4(radiance * edge, saturate(core + skin + haze) * edge), input.world_position, fog_black);
    }

    let flare = input.lightning_layer > 4.5;
    let radial = ((flare) ? (length((input.uv - float2(0.5)) * 2.0)) : (abs(2.0 * input.uv.x - 1.0)));
    let field = exp(-radial * radial * ((flare) ? (5.0) : (6.8)));
    let micro = 0.91 + 0.09 * sin(input.uv.y * 71.0 + input.lightning_time * 43.0);
    let center_hot = (input.lightning_layer > 1.5 && input.lightning_layer < 2.5) || (input.lightning_layer > 2.5 && input.lightning_layer < 3.5);
    let rgb = input.color.rgb * field * micro * ((center_hot) ? (1.55) : (1.0));

    let material = 0.65 + 0.35 * max(tex.r, max(tex.g, tex.b));
    let alpha = input.color.a * field * micro * (0.65 + 0.35 * tex.a);
    return fogged(float4(rgb * material, alpha), input.world_position, fog_black);
}

[shader("fragment")]
float4 fs_wireframe() : SV_Target0 {
    return float4(0.0, 1.0, 0.0, 1.0);
}

[shader("fragment")]
float4 fs_main(VertexOut input) : SV_Target0 {
    return energy_color(input, base_texture.Sample(base_sampler, input.uv), false);
}

[shader("fragment")]
float4 fs_mask(VertexOut input) : SV_Target0 {
    let tex = base_texture.Sample(base_sampler, input.uv);
    if (tex.a < 0.5) {
        discard;
    }
    return energy_color(input, tex, false);
}

[shader("fragment")]
float4 fs_unlit(VertexOut input) : SV_Target0 {
    return energy_color(input, base_texture.Sample(base_sampler, input.uv), false);
}

[shader("fragment")]
float4 fs_unlit_zero_alpha(VertexOut input) : SV_Target0 {
    let color = energy_color(input, base_texture.Sample(base_sampler, input.uv), false);

    if (color.a <= 0.0) {
        discard;
    }
    return color;
}

[shader("fragment")]
float4 fs_unlit_fog_black(VertexOut input) : SV_Target0 {
    return energy_color(input, base_texture.Sample(base_sampler, input.uv), true);
}
