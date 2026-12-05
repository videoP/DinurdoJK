// WP06: runtime-composed source candidate: ninja_blood
// Independent entry compilation; source ABI only, see port.json.
#include "composed_helpers.slang"
struct BloodUniform {
    column_major float4x4 view_proj;
    float4 tangent;
    float4 bitangent;
    float4 eye;
    float4 ambient;
    float4 directed;
    float4 direction;
    float4 pigment;
    float4 liquid;
    float4 cloud_centre;
    float4 cloud_shape;
};
[[vk::binding(0, 0)]] ConstantBuffer<BloodUniform> blood : register(b0, space0);
[[vk::binding(1, 0)]] Texture2D<float4> blood_velocity_density : register(t1, space0);
[[vk::binding(2, 0)]] SamplerState blood_clamp : register(s2, space0);
struct BloodVertex {
    float4 position : SV_Position;
    [[vk::location(0)]] float2 uv : TEXCOORD0;
    [[vk::location(1)]] float3 world : TEXCOORD1;
};
BloodVertex djk_make_BloodVertex(float4 p_position, float2 p_uv, float3 p_world) { BloodVertex v; v.position = p_position; v.uv = p_uv; v.world = p_world; return v; }

[shader("vertex")]
BloodVertex blood_vertex([[vk::location(0)]] float3 world : TEXCOORD0, [[vk::location(1)]] float2 uv : TEXCOORD1) {
    return djk_make_BloodVertex(mul(blood.view_proj, float4(world,1.0)),uv,world);
}

[shader("vertex")]
BloodVertex blood_cloud_vertex(uint vertex : SV_VertexID) {
    uint indices[36] = {
        0u, 3u, 2u, 0u, 2u, 1u, 4u, 5u, 6u, 4u, 6u, 7u,
        0u, 4u, 7u, 0u, 7u, 3u, 1u, 2u, 6u, 1u, 6u, 5u,
        0u, 1u, 5u, 0u, 5u, 4u, 3u, 7u, 6u, 3u, 6u, 2u};
    float3 corners[8] = {
        float3(-1.0,-1.0,-1.0), float3( 1.0,-1.0,-1.0),
        float3( 1.0, 1.0,-1.0), float3(-1.0, 1.0,-1.0),
        float3(-1.0,-1.0, 1.0), float3( 1.0,-1.0, 1.0),
        float3( 1.0, 1.0, 1.0), float3(-1.0, 1.0, 1.0)};
    let world = blood.cloud_centre.xyz + corners[indices[vertex]] * blood.cloud_shape.xyx;
    return djk_make_BloodVertex(mul(blood.view_proj, float4(world, 1.0)), float2(0.0), world);
}

struct BloodCloudFragment {
    float4 color : SV_Target0;
    float depth : SV_Depth;
};
BloodCloudFragment djk_make_BloodCloudFragment(float4 p_color, float p_depth) { BloodCloudFragment v; v.color = p_color; v.depth = p_depth; return v; }

[shader("fragment")]
BloodCloudFragment blood_cloud_fragment(BloodVertex input) {
    let eye = blood.eye.xyz;
    let ray = normalize(input.world - eye);
    let radii = blood.cloud_shape.xyx;
    let local_eye = (eye - blood.cloud_centre.xyz) / radii;
    let local_ray = ray / radii;
    let a = dot(local_ray, local_ray);
    let b = dot(local_eye, local_ray);
    let c = dot(local_eye, local_eye) - 1.0;
    let discriminant = b * b - a * c;
    if ((discriminant <= 0.0)) { discard; }
    let root = sqrt(discriminant);
    var start = max((-b - root) / a, 0.05);
    var end = (-b + root) / a;
    let waterline = blood.cloud_centre.w;
    if ((ray.y > 0.0001)) {
        end = min(end, (waterline - eye.y) / ray.y);
    } else if ((ray.y < -0.0001)) {
        start = max(start, (waterline - eye.y) / ray.y);
    } else if ((eye.y >= waterline)) {
        discard;
    }
    if ((end <= start)) { discard; }

    let age = blood.liquid.x;
    let expansion = 1.0 + blood.liquid.y * sqrt(age);
    let step = (end - start) / 12.0;
    var optical_depth = 0.0;
    var first = end;
    for (var i = 0u; i < 12u; i += 1u) {
        let t = start + (float(i) + 0.5) * step;
        let world = eye + t * ray;
        let offset = world - blood.cloud_centre.xyz;
        let unit = offset / radii;
        let edge = max(1.0 - dot(unit, unit), 0.0);
        let section = float2(dot(offset, blood.tangent.xyz), dot(offset, blood.bitangent.xyz));

        let curl = float2(sin(3.5 * unit.y + age * 2.0), sin(5.0 * unit.y - age * 3.0))
            * unit.y * lerp(0.018, 0.042, age);
        let uv = float2(0.5) + section * blood.cloud_shape.zw / expansion + curl;
        let density = max(blood_velocity_density.SampleLevel(blood_clamp, uv, 0.0).b, 0.0);
        let fade_at_surface = smoothstep(0.0, 2.0, waterline - world.y);
        let amount = density * edge * edge * fade_at_surface * step;
        if ((amount > 0.001)) { first = min(first, t); }
        optical_depth += amount;
    }
    let opacity = min(1.0 - exp(-optical_depth * 1.8 / expansion), 0.88) * blood.pigment.w;
    if ((opacity < 0.007)) { discard; }
    let light = clamp(blood.ambient.rgb + 0.65 * blood.directed.rgb, float3(0.4), float3(1.2));
    let clip = mul(blood.view_proj, float4(eye + first * ray, 1.0));
    return djk_make_BloodCloudFragment(float4(blood.pigment.rgb * light, opacity), clamp(clip.z / clip.w, 0.0, 1.0));
}

[shader("fragment")]
float4 blood_fragment(BloodVertex input, bool front : SV_IsFrontFace) : SV_Target0 {
    if ((blood.liquid.y > 0.0)) {

        let age = blood.liquid.x;
        let expansion = 1.0 + blood.liquid.y * sqrt(age);
        let offset = input.uv - float2(0.5);
        let uv = float2(0.5) + offset / expansion;
        let blur = float2(lerp(0.001, 0.012, age), 0.0);
        let density = (
            blood_velocity_density.SampleLevel(blood_clamp, uv, 0.0).b * 2.0
            + blood_velocity_density.SampleLevel(blood_clamp, uv + blur, 0.0).b
            + blood_velocity_density.SampleLevel(blood_clamp, uv - blur, 0.0).b
            + blood_velocity_density.SampleLevel(blood_clamp, uv + blur.yx, 0.0).b
            + blood_velocity_density.SampleLevel(blood_clamp, uv - blur.yx, 0.0).b
        ) / 6.0;
        let edge = 1.0 - smoothstep(0.38, 0.5, max(abs(offset.x), abs(offset.y)));
        let opacity = min(max(density, 0.0) * 3.0 / expansion, 0.78) * blood.pigment.w * edge;
        if ((opacity < 0.005)) { discard; }
        let illumination = clamp(blood.ambient.rgb + 0.65 * blood.directed.rgb, float3(0.2), float3(1.2));
        return float4(blood.pigment.rgb * illumination, opacity);
    }
    let vertex_normal = normalize(cross(blood.bitangent.xyz, blood.tangent.xyz));
    let normal_ue = float3(vertex_normal.x, -vertex_normal.z, vertex_normal.y);
    let face_sign = djk_select(-1.0, 1.0, front);
    let surface = ninja_blood_surface(input.uv, normal_ue, face_sign);
    let opacity = clamp(surface.opacity, 0.0, 1.0) * blood.pigment.w;
    if ((opacity < 0.01)) { discard; }
    let tangent = blood.tangent.xyz;
    let bitangent = blood.bitangent.xyz;
    let tangent_ue = float3(tangent.x, -tangent.z, tangent.y);
    let bitangent_ue = float3(bitangent.x, -bitangent.z, bitangent.y);
    let world_normal_ue = fnl_blood_material_world_normal(
        surface.normal_ue, normal_ue, tangent_ue, bitangent_ue, face_sign);
    let n = normalize(float3(world_normal_ue.x, world_normal_ue.z, -world_normal_ue.y));

    let pigment = blood.pigment.rgb;
    let wetness = clamp(blood.tangent.w, 0.0, 1.0);
    var color = pigment * blood.ambient.rgb;
    if ((dot(blood.direction.xyz, blood.direction.xyz) > 0.0)) {
        let l = normalize(blood.direction.xyz);
        let ndotl = max(dot(n, l), 0.0);
        color += pigment * blood.directed.rgb * ndotl;
        let view = normalize(blood.eye.xyz - input.world);
        if ((dot(view + l, view + l) > 1e-8 && ndotl > 0.0)) {
            let h = normalize(view + l);
            let spec = min(1.0, pow(max(0.0, dot(n, h)), 850.0) * pow(20.0, wetness) * 0.5);
            color += float3(spec) * blood.directed.rgb;
        }
    }
    return float4(color, opacity);
}

float fnl_blood_ue_power(float base, float exponent) {

    if ((base <= 2.980233e-8)) {
        return 0.0;
    }
    return pow(base, exponent);
}

float3 fnl_blood_safe_normalize(float3 v) {

    let length_squared = dot(v, v);
    if ((length_squared - 0.000001 <= 0.00001)) {
        return float3(0.0);
    }
    return normalize(v);
}

float3 fnl_blood_corrected_reflection(float3 vertex_normal_ue) {

    let z = normalize(normalize(vertex_normal_ue));
    let y_cross = cross(z, float3(1.0, 0.0, 0.0));
    let x = fnl_blood_safe_normalize(cross(y_cross, z));
    let y = fnl_blood_safe_normalize(y_cross);

    let custom_normal = float3(0.25, 0.0, 1.0);
    return float3(dot(x, custom_normal), dot(y, custom_normal), dot(z, custom_normal));
}

float3 fnl_blood_material_world_normal(float3 graph_normal, float3 vertex_normal, float3 tangent, float3 bitangent, float two_sided_sign) {
    
    let tangent_normal = normalize(graph_normal);
    let tangent_to_world = transpose(float3x3(tangent, bitangent, vertex_normal));
    return normalize(mul(tangent_to_world, tangent_normal)) * two_sided_sign;
}

bool fnl_blood_uses_material_lighting() {
    return true; 
}

struct NinjaBloodSurface {
    float3 normal_ue;
    float opacity;
};
NinjaBloodSurface djk_make_NinjaBloodSurface(float3 p_normal_ue, float p_opacity) { NinjaBloodSurface v; v.normal_ue = p_normal_ue; v.opacity = p_opacity; return v; }

NinjaBloodSurface ninja_blood_surface(float2 uv, float3 vertex_normal_ue, float two_sided_sign) {
    let d = blood_velocity_density.SampleLevel(blood_clamp, uv, 0.0).b;
    
    let combined = min(d, 1.0);
    let opacity = fnl_blood_ue_power(min(combined * 5.0, 1.0), 1.0);
    let dx = float2(0.001,0.0);
    let dy = float2(0.0,0.001);
    let x = blood_velocity_density.SampleLevel(blood_clamp, uv + dx, 0.0).b;
    let y = blood_velocity_density.SampleLevel(blood_clamp, uv + dy, 0.0).b;
    let slope = (float2(x, y) - d) * 10.0;
    let n = cross(float3(1.0, 0.0, slope.x), float3(0.0, 1.0, slope.y));
    let corrected = fnl_blood_corrected_reflection(vertex_normal_ue);
    let normal = (n + corrected*float3(1.0,1.0,0.0))*two_sided_sign;
    return djk_make_NinjaBloodSurface(normal, opacity);
}
