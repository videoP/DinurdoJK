// DJK_ROW_MAJOR
#include "full_compat.slang"
struct BloodUniform {
    float4x4 view_proj;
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
    float4 sun_directed;
    float4 sun_direction;
};
struct BloodVertex {
    float4 position : SV_Position;
    [[vk::location(0)]] float2 uv : TEXCOORD0;
    [[vk::location(1)]] float3 world : TEXCOORD1;
};
struct BloodCloudFragment {
    [[vk::location(0)]] float4 color : TEXCOORD0;
    float depth : SV_Depth;
};
BloodVertex djk_make_BloodVertex(float4 v_position, float2 v_uv, float3 v_world) { BloodVertex r = (BloodVertex)0; r.position = v_position; r.uv = v_uv; r.world = v_world; return r; }
BloodCloudFragment djk_make_BloodCloudFragment(float4 v_color, float v_depth) { BloodCloudFragment r = (BloodCloudFragment)0; r.color = v_color; r.depth = v_depth; return r; }
[[vk::binding(0, 0)]] ConstantBuffer<BloodUniform> blood : register(b0, space0);
[[vk::binding(1, 0)]] Texture2D<float4> blood_velocity_density : register(t1, space0);
[[vk::binding(2, 0)]] SamplerState blood_clamp : register(s2, space0);
[shader("vertex")]
BloodVertex blood_vertex([[vk::location(0)]] float3 world : TEXCOORD0, [[vk::location(1)]] float2 uv : TEXCOORD1) {
return djk_make_BloodVertex(mul(float4(world,1.0), blood.view_proj),uv,world);
}
[shader("vertex")]
BloodVertex blood_cloud_vertex(uint vertex : SV_VulkanVertexID) {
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
    return djk_make_BloodVertex(mul(float4(world, 1.0), blood.view_proj), float2(0.0), world);
}
#ifdef DJK_MARINE_INK
// FX_Smoke_D is an 8x8 sequence. Clamp inside the tile for bilinear filtering.
float ink_density(float2 uv, float frame) {
    let row = floor(frame / 8.0);
    let tile = float2(frame - row * 8.0, row);
    let inset = 0.5 / 256.0;
    let st = (tile + clamp(uv, float2(inset), float2(1.0 - inset))) / 8.0;
    return textureSampleLevel(blood_velocity_density, blood_clamp, st, 0.0).r;
}
#endif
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
    if (discriminant <= 0.0) { discard; }
    let root = sqrt(discriminant);
    var start = max((-b - root) / a, 0.05);
    var end = (-b + root) / a;
    let waterline = blood.cloud_centre.w;
    if (ray.y > 0.0001) {
        end = min(end, (waterline - eye.y) / ray.y);
    } else if (ray.y < -0.0001) {
        start = max(start, (waterline - eye.y) / ray.y);
    } else if (eye.y >= waterline) {
        discard;
    }
    if (end <= start) { discard; }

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
#ifdef DJK_MARINE_INK
        let frame = floor(blood.liquid.z);
        let density = lerp(ink_density(uv, frame), ink_density(uv, min(frame + 1.0, 63.0)),
                           blood.liquid.z - frame) * blood.liquid.w;
#else
        let density = max(textureSampleLevel(blood_velocity_density, blood_clamp, uv, 0.0).b, 0.0);
#endif
        let fade_at_surface = smoothstep(0.0, 2.0, waterline - world.y);
        let amount = density * edge * edge * fade_at_surface * step;
        if (amount > 0.001) { first = min(first, t); }
        optical_depth += amount;
    }
    let opacity = min(1.0 - exp(-optical_depth * 1.8 / expansion), 0.88) * blood.pigment.w;
    if (opacity < 0.007) { discard; }
    let light = clamp(blood.ambient.rgb + 0.65 * (blood.directed.rgb + blood.sun_directed.rgb), float3(0.05), float3(1.2));
    let clip = mul(float4(eye + first * ray, 1.0), blood.view_proj);
    return djk_make_BloodCloudFragment(float4(blood.pigment.rgb * light, opacity), clamp(clip.z / clip.w, 0.0, 1.0));
}
#ifndef DJK_MARINE_INK
[shader("fragment")]
float4 blood_fragment(BloodVertex input, bool front : SV_IsFrontFace) : SV_Target0 {
if (blood.liquid.y > 0.0) {
        
        
        let age = blood.liquid.x;
        let expansion = 1.0 + blood.liquid.y * sqrt(age);
        let offset = input.uv - float2(0.5);
        let uv = float2(0.5) + offset / expansion;
        let blur = float2(lerp(0.001, 0.012, age), 0.0);
        let density = (
            textureSampleLevel(blood_velocity_density, blood_clamp, uv, 0.0).b * 2.0
            + textureSampleLevel(blood_velocity_density, blood_clamp, uv + blur, 0.0).b
            + textureSampleLevel(blood_velocity_density, blood_clamp, uv - blur, 0.0).b
            + textureSampleLevel(blood_velocity_density, blood_clamp, uv + blur.yx, 0.0).b
            + textureSampleLevel(blood_velocity_density, blood_clamp, uv - blur.yx, 0.0).b
        ) / 6.0;
        let edge = 1.0 - smoothstep(0.38, 0.5, max(abs(offset.x), abs(offset.y)));
        let opacity = min(max(density, 0.0) * 3.0 / expansion, 0.78) * blood.pigment.w * edge;
        if (opacity < 0.005) { discard; }
        let illumination = clamp(blood.ambient.rgb + 0.65 * (blood.directed.rgb + blood.sun_directed.rgb), float3(0.05), float3(1.2));
        return float4(blood.pigment.rgb * illumination, opacity);
    }
    // Most of a field is bare floor. Its opacity below is min(5 d, 1): leave before the rest of the material.
    let d = textureSampleLevel(blood_velocity_density, blood_clamp, input.uv, 0.0).b;
    if (d * 5.0 * blood.pigment.w < 0.0099) { discard; }
    let vertex_normal = normalize(cross(blood.bitangent.xyz, blood.tangent.xyz));
    let normal_ue = float3(vertex_normal.x, -vertex_normal.z, vertex_normal.y);
    let face_sign = djk_select(-1.0, 1.0, front);
    let surface = ninja_blood_surface(input.uv, d, normal_ue, face_sign);
    let opacity = clamp(surface.opacity, 0.0, 1.0) * blood.pigment.w;
    if (opacity < 0.01) { discard; }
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
    if (dot(blood.direction.xyz, blood.direction.xyz) > 0.0) {
        let l = normalize(blood.direction.xyz);
        let ndotl = max(dot(n, l), 0.0);
        color += pigment * blood.directed.rgb * ndotl;
        let view = normalize(blood.eye.xyz - input.world);
        if (dot(view + l, view + l) > 1e-8 && ndotl > 0.0) {
            let h = normalize(view + l);
            let spec = min(1.0, pow(max(0.0, dot(n, h)), 850.0) * pow(20.0, wetness) * 0.5);
            color += float3(spec) * blood.directed.rgb;
        }
    }
    if (dot(blood.sun_direction.xyz, blood.sun_direction.xyz) > 0.0) {
        let sl = normalize(blood.sun_direction.xyz);
        let sun_ndotl = max(dot(n, sl), 0.0);
        color += pigment * blood.sun_directed.rgb * sun_ndotl;
        let view = normalize(blood.eye.xyz - input.world);
        if (dot(view + sl, view + sl) > 1e-8 && sun_ndotl > 0.0) {
            let h = normalize(view + sl);
            let spec = min(1.0, pow(max(0.0, dot(n, h)), 850.0) * pow(20.0, wetness) * 0.5);
            color += float3(spec) * blood.sun_directed.rgb;
        }
    }
    return float4(color, opacity);
}
#endif
