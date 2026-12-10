// WP06: port of world_flares.wgsl + world_flares_enhanced.wgsl, including referenced named WGSL sections.
// Live on Vulkan. Keep in step with world_flares.wgsl + world_flares_enhanced.wgsl, the other-backend path.
struct FlareCamera {
    column_major float4x4 view_proj;
    float4 right;
    float4 up;
    float4 eye;
    float4 viewport_time;
    uint4 frame;
};
struct Flare {
    float4 origin_radius;
    float4 color;
    float4 normal;
    float4 fog;
};
struct FlareState {
    uint visible;
    uint last_frame;
    float fade_start;
    float pad;
};
struct FlareStage {
    float4 rgb;
    float4 alpha;
    float4 tc[4];
    float4 tc_extra[4];
    float4 fade_control;
    float4 rgb_wave;
    float4 alpha_wave;
    float4 wave_funcs;
};
[[vk::binding(0, 0)]] ConstantBuffer<FlareCamera> camera : register(b0, space0);
[[vk::binding(1, 0)]] StructuredBuffer<Flare> flares : register(t1, space0);
[[vk::binding(2, 0)]] StructuredBuffer<FlareState> states : register(t2, space0);
[[vk::binding(0, 1)]] Texture2D<float4> flare_texture : register(t0, space1);
[[vk::binding(1, 1)]] SamplerState flare_sampler : register(s1, space1);
[[vk::binding(2, 1)]] ConstantBuffer<FlareStage> stage : register(b2, space1);

uint levels_flare_texture() { uint w,h,m; flare_texture.GetDimensions(0,w,h,m); return m; }

struct VsOut {
    float4 clip : SV_Position;
    [[vk::location(0)]] float2 uv : TEXCOORD0;
    [[vk::location(1)]] float facing : TEXCOORD1;
    [[vk::location(2)]] float fade : TEXCOORD2;
    [[vk::location(3)]] float distance : TEXCOORD3;
    [[vk::location(4)]] float fog_depth : TEXCOORD4;
    [[vk::location(5)]] float fog_is_global : TEXCOORD5;
    [[vk::location(6)]] float forward_distance : TEXCOORD6;
    [[vk::location(7)]] float3 world_pos : TEXCOORD7;
    [[vk::location(8)]] float3 flare_color : TEXCOORD8;
};
[shader("vertex")]
VsOut vs(uint vertex : SV_VulkanVertexID, uint instance : SV_VulkanInstanceID) {
    float2 corners[6] = {
        float2(-1.0, -1.0), float2(1.0, -1.0), float2(-1.0, 1.0),
        float2(-1.0, 1.0), float2(1.0, -1.0), float2(1.0, 1.0)};
    let flare = flares[instance];
    let visibility = states[uint(flare.normal.w)];
    let toward_eye = camera.eye.xyz - flare.origin_radius.xyz;
    let distance = max(length(toward_eye), 0.0001);
    let normal = flare.normal.xyz;
    let safe_normal = ((dot(normal, normal) > 0.000001) ? (normal) : (float3(0.0, 1.0, 0.0)));
    let facing = ((dot(normal, normal) > 0.000001) ? (abs(dot(toward_eye / distance, normalize(safe_normal)))) : (1.0));

    let radius = max(5.0, flare.origin_radius.w * min(distance / 512.0, 1.0));
    let origin = flare.origin_radius.xyz + normal * 3.0;
    let corner = corners[vertex];
    let position = origin + radius * (corner.x * camera.right.xyz + corner.y * camera.up.xyz);
    VsOut djk_out;
    djk_out.clip = mul(camera.view_proj, float4(position, 1.0));
    djk_out.uv = corner * 0.5 + float2(0.5);
    let current = visibility.visible != 0u && visibility.last_frame == camera.frame.x;
    djk_out.fade = ((current) ? (clamp((camera.viewport_time.z - visibility.fade_start) / 0.5, 0.0, 1.0)) : (0.0));
    djk_out.facing = facing;
    djk_out.distance = distance;
    djk_out.fog_depth = flare.fog.w;
    djk_out.fog_is_global = flare.color.w;
    let forward = normalize(cross(camera.up.xyz, camera.right.xyz));
    djk_out.forward_distance = max(dot(origin - camera.eye.xyz, forward), 0.0);
    djk_out.world_pos = position;
    djk_out.flare_color = flare.color.rgb;
    return djk_out;
}
float2 texcoords(float2 input, float3 world_pos) {
    var uv = input;
    let time = min(camera.viewport_time.z, ((stage.wave_funcs.z > 0.0) ? (stage.wave_funcs.z) : (3.402823e38)));
    for (var i = 0u; i < 4u; i = i + 1u) {
        let tc = stage.tc[i];
        if (tc.x == 1.0) { uv += tc.yz * time; }
        if (tc.x == 2.0) { uv *= tc.yz; }
        if (tc.x == 3.0) {
            let angle = radians(tc.y * time);
            let cs = cos(angle);
            let sn = sin(angle);
            let centered = uv - float2(0.5);
            uv = float2(centered.x * cs - centered.y * sn,
                      centered.x * sn + centered.y * cs) + float2(0.5);
        }
        if (tc.x == 4.0) {
            let p = stage.tc_extra[i];
            uv = float2(uv.x * tc.y + uv.y * tc.z + p.z,
                      uv.x * p.x + uv.y * p.y + p.w);
        }
        if (tc.x == 6.0) {
            let p = stage.tc_extra[i];
            let value = wave_value(uint(tc.w + 0.5), float4(tc.y, tc.z, p.x, p.y), time);
            if (abs(value) > 1.0e-6) {
                uv = (uv - float2(0.5)) / value + float2(0.5);
            }
        }
        if (tc.x == 5.0) {
            let p = stage.tc_extra[i];

            let now = p.z + time * p.w;
            uv += float2(
                sin((now + (world_pos.x + world_pos.y) * 0.0009765625) * 6.2831853) * p.y,
                sin((now - world_pos.z * 0.0009765625) * 6.2831853) * p.y
            );
        }
    }
    return uv;
}

float wave_noise(float t) {
    let i = floor(t);
    let u = frac(t);
    let sm = u * u * (3.0 - 2.0 * u);
    let a = frac(sin(i * 127.1) * 43758.5453) * 2.0 - 1.0;
    let b = frac(sin((i + 1.0) * 127.1) * 43758.5453) * 2.0 - 1.0;
    return lerp(a, b, sm);
}
float wave_value(uint func, float4 p, float time) {
    let x = frac(p.z + time * p.w);
    var value = 0.0;
    if (func == 0u) { value = sin(x * 6.28318530718); }
    else if (func == 1u) {
        value = ((x < 0.25) ? (4.0 * x) : (((x >= 0.75) ? (4.0 * x - 4.0) : (2.0 - 4.0 * x))));
    } else if (func == 2u) { value = ((x < 0.5) ? (1.0) : (-1.0)); }
    else if (func == 3u) { value = x; }
    else if (func == 4u) { value = 1.0 - x; }
    else { value = wave_noise((time + p.z) * p.w); }
    return p.x + value * p.y;
}

float openjk_fog_texel_alpha(float texel_x) {
    let x = clamp(texel_x, 0.0, 255.0);
    let table_index = floor(clamp(x / 32.0, 0.0, 1.0) * 255.0);
    return floor(sqrt(table_index / 255.0) * 255.0) / 255.0;
}
float openjk_global_fog_alpha(float forward_normalized) {
    let texel = max(forward_normalized, 0.0) * 32.0;
    let x0 = floor(texel);
    return lerp(openjk_fog_texel_alpha(x0),
               openjk_fog_texel_alpha(x0 + 1.0), frac(texel));
}
[shader("fragment")]
float4 fs(VsOut v) : SV_Target0 {
    let texel = flare_texture.Sample(flare_sampler, texcoords(v.uv, v.world_pos));

    var rgb = texel.rgb * v.flare_color;
    if (stage.rgb.w == 1.0) { rgb *= v.facing; }
    if (stage.rgb.w == 2.0) { rgb *= 1.0 - v.facing; }
    if (stage.rgb.w == 3.0) { rgb *= stage.rgb.rgb; }
    if (stage.rgb.w == 4.0) { rgb *= clamp(wave_value(uint(stage.wave_funcs.x), stage.rgb_wave, min(camera.viewport_time.z, ((stage.wave_funcs.z > 0.0) ? (stage.wave_funcs.z) : (3.402823e38)))), 0.0, 1.0); }
    if (stage.rgb.w == 5.0) { rgb = float3(0.0); } 
    var alpha = texel.a * stage.alpha.x;
    if (stage.alpha.z == 1.0) { alpha *= v.facing; }
    if (stage.alpha.z == 2.0) { alpha *= 1.0 - v.facing; }
    if (stage.alpha.z == 3.0) { alpha *= clamp(v.distance / max(stage.fade_control.z, 0.001), 0.0, 1.0); }
    if (stage.alpha.z == 4.0) { alpha *= clamp(wave_value(uint(stage.wave_funcs.y), stage.alpha_wave, min(camera.viewport_time.z, ((stage.wave_funcs.z > 0.0) ? (stage.wave_funcs.z) : (3.402823e38)))), 0.0, 1.0); }
    if (stage.alpha.w > 0.5) {
        let r = length(v.uv * 2.0 - float2(1.0));
        alpha *= 1.0 - smoothstep(0.12, 1.0, r);
    }
    if ((stage.alpha.y > 0.0 && alpha < stage.alpha.y)
        || (stage.alpha.y < 0.0 && alpha >= -stage.alpha.y)) { discard; }

    if (camera.viewport_time.w > 0.5 && v.fog_depth > 0.0) {
        var transmission = max(1.0 - v.distance / max(v.fog_depth, 0.001), 0.0);
        if (v.fog_is_global > 0.5) {
            let forward = v.forward_distance / max(v.fog_depth, 0.001);
            if (camera.viewport_time.w >= 1.5) {
                transmission = exp(-5.5412635 * forward * forward);
            } else {
                transmission = 1.0 - openjk_global_fog_alpha(forward);
            }
        }
        rgb *= clamp(transmission, 0.0, 1.0);
    }
    rgb *= ((stage.fade_control.x > 0.5) ? (v.fade) : (1.0));
    alpha *= ((stage.fade_control.y > 0.5) ? (v.fade) : (1.0));
    return float4(rgb, alpha);
}

struct EnhancedOut {
    float4 clip : SV_Position;
    [[vk::location(0)]] float2 source_ndc : TEXCOORD0;
    [[vk::location(1)]] float3 tint : TEXCOORD1;
};

struct LensComponents {
    float3 wash;
    float3 detail;
};

float2 unpack_enhanced_gain(uint bits) {
    return float2(
        float(bits & 0xffffu) / 65535.0,
        float((bits >> 16u) & 0xffffu) * (8.0 / 65535.0));
}

float2 unpack_enhanced_params(uint bits) {
    return float2(
        float(bits & 0xffffu) / 65535.0,
        float((bits >> 16u) & 0xffffu) / 65535.0);
}

[shader("vertex")]
EnhancedOut vs_enhanced(uint vertex : SV_VulkanVertexID, uint instance : SV_VulkanInstanceID) {
    float2 corners[6] = {
        float2(-1.0, -1.0), float2(1.0, -1.0), float2(-1.0, 1.0),
        float2(-1.0, 1.0), float2(1.0, -1.0), float2(1.0, 1.0)};
    let flare = flares[instance];
    let visibility = states[uint(flare.normal.w)];
    EnhancedOut djk_out;
    djk_out.clip = float4(2.0, 2.0, 1.0, 1.0);
    djk_out.source_ndc = float2(0.0);
    djk_out.tint = float3(0.0);

    if (visibility.visible == 0u || visibility.last_frame != camera.frame.x) {
        return djk_out;
    }
    let origin = flare.origin_radius.xyz + flare.normal.xyz * 3.0;
    let projected = mul(camera.view_proj, float4(origin, 1.0));
    if (projected.w <= 0.0) { return djk_out; }
    djk_out.source_ndc = projected.xy / projected.w;

    djk_out.clip = float4(corners[vertex], 1.0, 1.0);

    let source_uv = texcoords(float2(0.5), origin);
    let center_color = flare_texture.SampleLevel(flare_sampler, source_uv, 0.0);
    let coarse_lod = float(levels_flare_texture() - 1u);
    let average_color = flare_texture.SampleLevel(flare_sampler, source_uv, coarse_lod);
    let authored = max(center_color.rgb * center_color.a,
        average_color.rgb * clamp(average_color.a * 3.0, 0.12, 1.0));
    var tint = authored * flare.color.rgb;
    let toward_eye = camera.eye.xyz - flare.origin_radius.xyz;
    let distance = max(length(toward_eye), 0.0001);
    let normal = flare.normal.xyz;
    let safe_normal = ((dot(normal, normal) > 0.000001) ? (normal) : (float3(0.0, 1.0, 0.0)));
    let facing = ((dot(normal, normal) > 0.000001) ? (abs(dot(toward_eye / distance, normalize(safe_normal)))) : (1.0));
    if (stage.rgb.w == 1.0) { tint *= facing; }
    if (stage.rgb.w == 2.0) { tint *= 1.0 - facing; }
    if (stage.rgb.w == 3.0) { tint *= stage.rgb.rgb; }
    let time = min(camera.viewport_time.z, ((stage.wave_funcs.z > 0.0) ? (stage.wave_funcs.z) : (3.402823e38)));
    if (stage.rgb.w == 4.0) {
        tint *= clamp(wave_value(uint(stage.wave_funcs.x), stage.rgb_wave, time), 0.0, 1.0);
    }
    if (stage.rgb.w == 5.0) { tint = float3(0.0); }
    var opacity = stage.alpha.x;
    if (stage.alpha.z == 1.0) { opacity *= facing; }
    if (stage.alpha.z == 2.0) { opacity *= 1.0 - facing; }
    if (stage.alpha.z == 3.0) { opacity *= clamp(distance / max(stage.fade_control.z, 0.001), 0.0, 1.0); }
    if (stage.alpha.z == 4.0) {
        opacity *= clamp(wave_value(uint(stage.wave_funcs.y), stage.alpha_wave, time), 0.0, 1.0);
    }

    var fog_factor = 1.0;
    if (camera.viewport_time.w > 0.5 && flare.fog.w > 0.0) {
        var transmission = max(1.0 - distance / max(flare.fog.w, 0.001), 0.0);
        if (flare.color.w > 0.5) {
            let forward = normalize(cross(camera.up.xyz, camera.right.xyz));
            let depth = max(dot(origin - camera.eye.xyz, forward), 0.0) / max(flare.fog.w, 0.001);
            if (camera.viewport_time.w >= 1.5) {
                transmission = exp(-5.5412635 * depth * depth);
            } else {
                transmission = 1.0 - openjk_global_fog_alpha(depth);
            }
        }
        fog_factor = clamp(transmission, 0.0, 1.0);
    }
    let fade = clamp((camera.viewport_time.z - visibility.fade_start) / 0.5, 0.0, 1.0);

    let enhanced_gain = unpack_enhanced_gain(camera.frame.z).x;
    djk_out.tint = tint * clamp(opacity, 0.0, 1.0) * fade * fog_factor * enhanced_gain;
    return djk_out;
}

LensComponents mu6k_lensflare_components(float2 uv, float2 pos) {
    let main = uv - pos;
    let uvd = uv * length(uv);
    let ang = atan2(main.x, main.y);
    let dist = pow(length(main), 0.1);
    let ray_noise = wave_noise(sin(ang * 2.0 + pos.x) * 4.0 - cos(ang * 3.0 + pos.y)) * 0.5 + 0.5;
    var f0 = 1.0 / (length(uv - pos) * 16.0 + 1.0);
    f0 = f0 + f0 * (sin(ray_noise * 16.0) * 0.1 + dist * 0.1 + 0.8);

    let f2  = 1.0 / (1.0 + 32.0 * pow(length(uvd + 0.80 * pos), 2.0)) * 0.25;
    let f22 = 1.0 / (1.0 + 32.0 * pow(length(uvd + 0.85 * pos), 2.0)) * 0.23;
    let f23 = 1.0 / (1.0 + 32.0 * pow(length(uvd + 0.90 * pos), 2.0)) * 0.21;

    var uvx = lerp(uv, uvd, -0.5);
    let f4  = max(0.01 - pow(length(uvx + 0.40 * pos), 2.4), 0.0) * 6.0;
    let f42 = max(0.01 - pow(length(uvx + 0.45 * pos), 2.4), 0.0) * 5.0;
    let f43 = max(0.01 - pow(length(uvx + 0.50 * pos), 2.4), 0.0) * 3.0;

    uvx = lerp(uv, uvd, -0.4);
    let f5  = max(0.01 - pow(length(uvx + 0.20 * pos), 5.5), 0.0) * 2.0;
    let f52 = max(0.01 - pow(length(uvx + 0.40 * pos), 5.5), 0.0) * 2.0;
    let f53 = max(0.01 - pow(length(uvx + 0.60 * pos), 5.5), 0.0) * 2.0;

    uvx = lerp(uv, uvd, -0.5);
    let f6  = max(0.01 - pow(length(uvx - 0.300 * pos), 1.6), 0.0) * 6.0;
    let f62 = max(0.01 - pow(length(uvx - 0.325 * pos), 1.6), 0.0) * 3.0;
    let f63 = max(0.01 - pow(length(uvx - 0.350 * pos), 1.6), 0.0) * 5.0;

    var detail = float3(f2 + f4 + f5 + f6,
                           f22 + f42 + f52 + f62,
                           f23 + f43 + f53 + f63);
    detail = detail * 1.3 - float3(length(uvd) * 0.05);
    LensComponents result;
    result.wash = float3(f0);
    result.detail = detail;
    return result;
}

float3 mu6k_cc(float3 color, float factor, float factor2) {
    let w = color.x + color.y + color.z;
    return lerp(color, float3(w) * factor, w * factor2);
}

[shader("fragment")]
float4 fs_enhanced(EnhancedOut v) : SV_Target0 {
    let resolution = max(camera.viewport_time.xy, float2(1.0));
    let aspect = resolution.x / resolution.y;
    let uv = float2((v.clip.x / resolution.x - 0.5) * aspect,
                         0.5 - v.clip.y / resolution.y);
    let pos = float2(v.source_ndc.x * 0.5 * aspect, v.source_ndc.y * 0.5);
    let params = unpack_enhanced_params(camera.frame.w);
    let wash_strength = params.x;
    let locality = params.y;
    let gains = unpack_enhanced_gain(camera.frame.z);
    let core_gain = gains.y;
    let distance_from_source = length(uv - pos);
    let detail_mask = pow(clamp(1.0 - smoothstep(0.0, 0.70, distance_from_source), 0.0, 1.0), 2.0);
    let wash_mask = pow(clamp(1.0 - smoothstep(0.0, 1.05, distance_from_source), 0.0, 1.0), 3.0);

    let core_radius = lerp(0.14, 0.065, locality);
    let core_mask = 1.0 - smoothstep(0.012, core_radius, distance_from_source);
    let components = mu6k_lensflare_components(uv, pos);

    let localized_detail = components.detail * lerp(1.0, detail_mask, locality);
    let source_core = components.wash * core_mask * core_gain;
    let outer_wash = components.wash * (1.0 - core_mask) * wash_strength
        * lerp(1.0, wash_mask, locality);
    let light = max(localized_detail + source_core + outer_wash, float3(0.0));
    let graded = mu6k_cc(light * v.tint, 0.5, 0.1);
    return float4(max(graded, float3(0.0)), 1.0);
}
