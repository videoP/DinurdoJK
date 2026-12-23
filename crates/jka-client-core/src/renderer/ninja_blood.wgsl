// Draw Blood1 on projected floor triangles using the pool's shared UV basis.
struct BloodUniform {
    view_proj: mat4x4<f32>,
    tangent: vec4<f32>,
    bitangent: vec4<f32>,
    eye: vec4<f32>,
    ambient: vec4<f32>,
    directed: vec4<f32>,
    direction: vec4<f32>,
    pigment: vec4<f32>,
    liquid: vec4<f32>,
    cloud_centre: vec4<f32>, // world XYZ, local waterline Y
    cloud_shape: vec4<f32>,  // horizontal radius, vertical radius, inverse field width and height
    sun_directed: vec4<f32>, // relit runtime sun share of the light grid sample
    sun_direction: vec4<f32>,
}
@group(0) @binding(0) var<uniform> blood: BloodUniform;
@group(0) @binding(1) var blood_velocity_density: texture_2d<f32>;
@group(0) @binding(2) var blood_clamp: sampler;
struct BloodVertex {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) world: vec3<f32>,
}
@vertex
fn blood_vertex(@location(0) world: vec3<f32>, @location(1) uv: vec2<f32>) -> BloodVertex {
    return BloodVertex(blood.view_proj*vec4<f32>(world,1.0),uv,world);
}

// Rasterize the back of the box as a ray target. This also covers views from
// inside the cloud. The fragment writes the depth of the first visible density.
@vertex
fn blood_cloud_vertex(@builtin(vertex_index) vertex: u32) -> BloodVertex {
    let indices = array<u32, 36>(
        0u, 3u, 2u, 0u, 2u, 1u, 4u, 5u, 6u, 4u, 6u, 7u,
        0u, 4u, 7u, 0u, 7u, 3u, 1u, 2u, 6u, 1u, 6u, 5u,
        0u, 1u, 5u, 0u, 5u, 4u, 3u, 7u, 6u, 3u, 6u, 2u);
    let corners = array<vec3<f32>, 8>(
        vec3<f32>(-1.0,-1.0,-1.0), vec3<f32>( 1.0,-1.0,-1.0),
        vec3<f32>( 1.0, 1.0,-1.0), vec3<f32>(-1.0, 1.0,-1.0),
        vec3<f32>(-1.0,-1.0, 1.0), vec3<f32>( 1.0,-1.0, 1.0),
        vec3<f32>( 1.0, 1.0, 1.0), vec3<f32>(-1.0, 1.0, 1.0));
    let world = blood.cloud_centre.xyz + corners[indices[vertex]] * blood.cloud_shape.xyx;
    return BloodVertex(blood.view_proj * vec4<f32>(world, 1.0), vec2<f32>(0.0), world);
}

struct BloodCloudFragment {
    @location(0) color: vec4<f32>,
    @builtin(frag_depth) depth: f32,
}

@fragment
fn blood_cloud_fragment(input: BloodVertex) -> BloodCloudFragment {
    let eye = blood.eye.xyz;
    let ray = normalize(input.world - eye);
    let radii = blood.cloud_shape.xyx;
    let local_eye = (eye - blood.cloud_centre.xyz) / radii;
    let local_ray = ray / radii;
    let a = dot(local_ray, local_ray);
    let b = dot(local_eye, local_ray);
    let c = dot(local_eye, local_eye) - 1.0;
    let discriminant = b * b - a * c;
    if discriminant <= 0.0 { discard; }
    let root = sqrt(discriminant);
    var start = max((-b - root) / a, 0.05);
    var end = (-b + root) / a;
    let waterline = blood.cloud_centre.w;
    if ray.y > 0.0001 {
        end = min(end, (waterline - eye.y) / ray.y);
    } else if ray.y < -0.0001 {
        start = max(start, (waterline - eye.y) / ray.y);
    } else if eye.y >= waterline {
        discard;
    }
    if end <= start { discard; }

    let age = blood.liquid.x;
    let expansion = 1.0 + blood.liquid.y * sqrt(age);
    let step = (end - start) / 12.0;
    var optical_depth = 0.0;
    var first = end;
    for (var i = 0u; i < 12u; i += 1u) {
        let t = start + (f32(i) + 0.5) * step;
        let world = eye + t * ray;
        let offset = world - blood.cloud_centre.xyz;
        let unit = offset / radii;
        let edge = max(1.0 - dot(unit, unit), 0.0);
        let section = vec2<f32>(dot(offset, blood.tangent.xyz), dot(offset, blood.bitangent.xyz));
        // Offset successive cross sections so the Ninja density curls through
        // the thickness of the plume instead of forming a straight extrusion.
        let curl = vec2<f32>(sin(3.5 * unit.y + age * 2.0), sin(5.0 * unit.y - age * 3.0))
            * unit.y * mix(0.018, 0.042, age);
        let uv = vec2<f32>(0.5) + section * blood.cloud_shape.zw / expansion + curl;
        let density = max(textureSampleLevel(blood_velocity_density, blood_clamp, uv, 0.0).b, 0.0);
        let fade_at_surface = smoothstep(0.0, 2.0, waterline - world.y);
        let amount = density * edge * edge * fade_at_surface * step;
        if amount > 0.001 { first = min(first, t); }
        optical_depth += amount;
    }
    let opacity = min(1.0 - exp(-optical_depth * 1.8 / expansion), 0.88) * blood.pigment.w;
    if opacity < 0.007 { discard; }
    let light = clamp(blood.ambient.rgb + 0.65 * (blood.directed.rgb + blood.sun_directed.rgb), vec3<f32>(0.05), vec3<f32>(1.2));
    let clip = blood.view_proj * vec4<f32>(eye + first * ray, 1.0);
    return BloodCloudFragment(vec4<f32>(blood.pigment.rgb * light, opacity), clamp(clip.z / clip.w, 0.0, 1.0));
}

@fragment
fn blood_fragment(input: BloodVertex, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    if blood.liquid.y > 0.0 {
        // Let the solver carry the pigment, then increase the visual spread
        // and reduce its optical density as the cloud dilutes.
        let age = blood.liquid.x;
        let expansion = 1.0 + blood.liquid.y * sqrt(age);
        let offset = input.uv - vec2<f32>(0.5);
        let uv = vec2<f32>(0.5) + offset / expansion;
        let blur = vec2<f32>(mix(0.001, 0.012, age), 0.0);
        let density = (
            textureSampleLevel(blood_velocity_density, blood_clamp, uv, 0.0).b * 2.0
            + textureSampleLevel(blood_velocity_density, blood_clamp, uv + blur, 0.0).b
            + textureSampleLevel(blood_velocity_density, blood_clamp, uv - blur, 0.0).b
            + textureSampleLevel(blood_velocity_density, blood_clamp, uv + blur.yx, 0.0).b
            + textureSampleLevel(blood_velocity_density, blood_clamp, uv - blur.yx, 0.0).b
        ) / 6.0;
        let edge = 1.0 - smoothstep(0.38, 0.5, max(abs(offset.x), abs(offset.y)));
        let opacity = min(max(density, 0.0) * 3.0 / expansion, 0.78) * blood.pigment.w * edge;
        if opacity < 0.005 { discard; }
        let illumination = clamp(blood.ambient.rgb + 0.65 * (blood.directed.rgb + blood.sun_directed.rgb), vec3<f32>(0.05), vec3<f32>(1.2));
        return vec4<f32>(blood.pigment.rgb * illumination, opacity);
    }
    let vertex_normal = normalize(cross(blood.bitangent.xyz, blood.tangent.xyz));
    let normal_ue = vec3<f32>(vertex_normal.x, -vertex_normal.z, vertex_normal.y);
    let face_sign = select(-1.0, 1.0, front);
    let surface = ninja_blood_surface(input.uv, normal_ue, face_sign);
    let opacity = clamp(surface.opacity, 0.0, 1.0) * blood.pigment.w;
    if opacity < 0.01 { discard; }
    let tangent = blood.tangent.xyz;
    let bitangent = blood.bitangent.xyz;
    let tangent_ue = vec3<f32>(tangent.x, -tangent.z, tangent.y);
    let bitangent_ue = vec3<f32>(bitangent.x, -bitangent.z, bitangent.y);
    let world_normal_ue = fnl_blood_material_world_normal(
        surface.normal_ue, normal_ue, tangent_ue, bitangent_ue, face_sign);
    let n = normalize(vec3<f32>(world_normal_ue.x, world_normal_ue.z, -world_normal_ue.y));

    // Copyright 2022 Wolfire Games LLC, Apache-2.0.
    // Data/GLSL/decals.glsl and splatdecal.frag: pigment and wet specular.
    let pigment = blood.pigment.rgb;
    let wetness = clamp(blood.tangent.w, 0.0, 1.0);
    var color = pigment * blood.ambient.rgb;
    if dot(blood.direction.xyz, blood.direction.xyz) > 0.0 {
        let l = normalize(blood.direction.xyz);
        let ndotl = max(dot(n, l), 0.0);
        color += pigment * blood.directed.rgb * ndotl;
        let view = normalize(blood.eye.xyz - input.world);
        if dot(view + l, view + l) > 1e-8 && ndotl > 0.0 {
            let h = normalize(view + l);
            let spec = min(1.0, pow(max(0.0, dot(n, h)), 850.0) * pow(20.0, wetness) * 0.5);
            color += vec3<f32>(spec) * blood.directed.rgb;
        }
    }
    if dot(blood.sun_direction.xyz, blood.sun_direction.xyz) > 0.0 {
        let sl = normalize(blood.sun_direction.xyz);
        let sun_ndotl = max(dot(n, sl), 0.0);
        color += pigment * blood.sun_directed.rgb * sun_ndotl;
        let view = normalize(blood.eye.xyz - input.world);
        if dot(view + sl, view + sl) > 1e-8 && sun_ndotl > 0.0 {
            let h = normalize(view + sl);
            let spec = min(1.0, pow(max(0.0, dot(n, h)), 850.0) * pow(20.0, wetness) * 0.5);
            color += vec3<f32>(spec) * blood.sun_directed.rgb;
        }
    }
    return vec4<f32>(color, opacity);
}
