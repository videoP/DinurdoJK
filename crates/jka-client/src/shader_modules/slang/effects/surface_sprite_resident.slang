// WP06: port of surface_sprite_resident.wgsl, including referenced named WGSL sections.
// Live on Vulkan. Keep in step with surface_sprite_resident.wgsl, the other-backend path.
struct Camera {
    column_major float4x4 view_proj;
    float4 camera_pos_time;
    float4 clip_plane;
    uint4 render_flags;
    float4 camera_forward;
};

struct Frame {
    float4 camera_seconds;
    float4 right;
    float4 forward;
    float4 wind;
};

struct Instance {
    float4 position_spread;
    float4 size_fade_light;
    float2 skew;
    uint right_index;
    uint emitter;
};

struct Emitter {
    float4 fade;
    float4 wind;
    uint4 flags;
};

[[vk::binding(0, 0)]] ConstantBuffer<Camera> camera : register(b0, space0);
[[vk::binding(0, 1)]] Texture2D<float4> sprite_texture : register(t0, space1);
[[vk::binding(1, 1)]] SamplerState sprite_sampler : register(s1, space1);
[[vk::binding(0, 2)]] ConstantBuffer<Frame> frame : register(b0, space2);
[[vk::binding(1, 2)]] StructuredBuffer<Instance> instances : register(t1, space2);
[[vk::binding(2, 2)]] StructuredBuffer<Emitter> emitters : register(t2, space2);

struct VertexOutput {
    float4 position : SV_Position;
    [[vk::location(0)]] float2 uv : TEXCOORD0;
    [[vk::location(1)]] float4 color : TEXCOORD1;
    [[vk::location(2)]] float alpha_cutoff : TEXCOORD2;
};

[shader("vertex")]
VertexOutput vs_main(uint vertex_index : SV_VulkanVertexID, uint instance_index : SV_VulkanInstanceID) {
    VertexOutput output;
    let sprite = instances[instance_index];
    let emitter = emitters[sprite.emitter];
    let p = sprite.position_spread.xyz;
    let to_camera = frame.camera_seconds.xyz - p;

    let alpha_pos = 1.0 - (dot(to_camera, to_camera) + sprite.position_spread.w - emitter.fade.x) * emitter.fade.y;
    var alpha = clamp(1.0 - (sprite.size_fade_light.z - alpha_pos) / max(emitter.fade.z, 1.0e-6), 0.0, 1.0);
    if (alpha <= 0.0) {

        output.position = float4(2.0, 2.0, 2.0, 1.0);
        output.uv = float2(0.0);
        output.color = float4(0.0);
        output.alpha_cutoff = 0.0;
        return output;
    }
    var light = sprite.size_fade_light.w;
    if (emitter.flags.w != 0u) {
        light = (128.0 + light * 0.5) * alpha;
        alpha = 1.0;
    }
    var width = sprite.size_fade_light.x;
    let height = sprite.size_fade_light.y;
    if (emitter.fade.w != 0.0 && alpha_pos < 1.0) {
        width = width * (1.0 + emitter.fade.w * (1.0 - alpha_pos));
    }
    let seconds = frame.camera_seconds.w;
    let angle = (p.x + p.y) * 0.02 + seconds * 1.5;
    let idle = height * emitter.wind.y * 0.075;
    var tip = p + float3(sprite.skew, 0.0) + float3(cos(angle), sin(angle), 0.0) * idle;
    tip.z = tip.z + ((emitter.flags.x != 0u) ? (-height) : (height));
    let wind_strength = frame.wind.z;
    if (emitter.wind.x > 0.0 && wind_strength > 0.001) {
        tip = tip + float3(frame.wind.xy, 0.0) * (height * emitter.wind.x * wind_strength * 0.3);
        tip.z = tip.z + sin(angle * 2.5) * height * emitter.wind.x * wind_strength * 0.03;
    }
    let view_right = frame.right.xyz;
    let forward = frame.forward.xyz;
    let flattened = emitter.flags.y != 0u;
    let oriented = emitter.flags.z != 0u;
    float3 right;
    if (flattened) {

        right = float3(sin(radians(p.x)) * width, cos(radians(p.x)) * height, 0.0);
    } else if (oriented) {
        right = view_right * (width * 0.5);
    } else {
        float3 right_vectors[4] = {
            view_right * 0.985 + forward * 0.174,
            view_right * 0.866 - forward * 0.5,
            view_right * 0.866 + forward * 0.5,
            view_right * 0.985 - forward * 0.174,
        };
        right = right_vectors[sprite.right_index & 3u] * (width * 0.5);
    }
    let top_left_skew = ((oriented) ? (float3(0.0)) : (forward * (width * 0.2)));
    float3 points[4] = {p + right, tip + right, tip - right + top_left_skew, p - right};
    float2 uvs[4] = {float2(1.0, 1.0), float2(1.0, 0.0), float2(0.0, 0.0), float2(0.0, 1.0)};
    uint corners[6] = {0u, 1u, 2u, 0u, 2u, 3u};
    let corner = corners[vertex_index];
    let jka = points[corner];

    output.position = mul(camera.view_proj, float4(jka.x, jka.z, -jka.y, 1.0));
    output.uv = uvs[corner];
    let intensity = clamp(light / 255.0, 0.0, 1.0);
    output.color = float4(intensity, intensity, intensity, alpha);
    output.alpha_cutoff = emitter.wind.z;
    return output;
}

[shader("fragment")]
float4 fs_main(VertexOutput input) : SV_Target0 {
    let texel = sprite_texture.Sample(sprite_sampler, input.uv);

    if (input.alpha_cutoff > 0.0 && texel.a * input.color.a < input.alpha_cutoff) {
        discard;
    }
    if (input.alpha_cutoff < 0.0 && texel.a * input.color.a >= -input.alpha_cutoff) {
        discard;
    }
    return texel * input.color;
}

[shader("fragment")]
float4 fs_wireframe() : SV_Target0 {
    return float4(0.0, 1.0, 0.0, 1.0);
}
