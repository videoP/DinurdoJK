// Bakes the map's six authored skybox faces into the linear equirectangular
// texture the RC tracer samples on outermost-cascade misses (upstream
// DX12RadianceCascades MissShader + DirectionToEquirectangularUV).
@group(0) @binding(0) var sky_rt: texture_2d<f32>;
@group(0) @binding(1) var sky_bk: texture_2d<f32>;
@group(0) @binding(2) var sky_lf: texture_2d<f32>;
@group(0) @binding(3) var sky_ft: texture_2d<f32>;
@group(0) @binding(4) var sky_up: texture_2d<f32>;
@group(0) @binding(5) var sky_dn: texture_2d<f32>;
@group(0) @binding(6) var sky_sampler: sampler;

const PI: f32 = 3.141592653589793;
// Must match sky_bake.rs SIZE.
const SKY_SIZE: vec2<u32> = vec2<u32>(512u, 256u);

@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4<f32>(p * 2.0 - 1.0, 0.0, 1.0);
}

// Same face projection as weather_surface_world.wgsl sample_map_sky_renderer.
fn face_uv(s: f32, t: f32) -> vec2<f32> {
    return clamp(vec2<f32>((s + 1.0) * 0.5, (1.0 - t) * 0.5), vec2<f32>(0.001), vec2<f32>(0.999));
}
fn sample_faces(direction: vec3<f32>, lod: f32) -> vec3<f32> {
    // Renderer [x,z,-y] back to JKA [x,y,z].
    let d = normalize(vec3<f32>(direction.x, -direction.z, direction.y));
    let a = abs(d);
    if (a.x >= a.y && a.x >= a.z) {
        if (d.x >= 0.0) { return textureSampleLevel(sky_rt, sky_sampler, face_uv(-d.y / a.x, d.z / a.x), lod).rgb; }
        return textureSampleLevel(sky_lf, sky_sampler, face_uv(d.y / a.x, d.z / a.x), lod).rgb;
    }
    if (a.y >= a.z) {
        if (d.y >= 0.0) { return textureSampleLevel(sky_bk, sky_sampler, face_uv(d.x / a.y, d.z / a.y), lod).rgb; }
        return textureSampleLevel(sky_ft, sky_sampler, face_uv(-d.x / a.y, d.z / a.y), lod).rgb;
    }
    if (d.z >= 0.0) { return textureSampleLevel(sky_up, sky_sampler, face_uv(-d.y / a.z, -d.x / a.z), lod).rgb; }
    return textureSampleLevel(sky_dn, sky_sampler, face_uv(-d.y / a.z, d.x / a.z), lod).rgb;
}

@fragment fn fs(@builtin(position) pixel: vec4<f32>) -> @location(0) vec4<f32> {
    let uv = pixel.xy / vec2<f32>(SKY_SIZE);
    // Inverse of trace.wgsl sky_radiance: u = atan2(z,x)/2pi + 0.5, v = acos(y)/pi.
    let phi = (uv.x - 0.5) * 2.0 * PI;
    let theta = uv.y * PI;
    let d = vec3<f32>(sin(theta) * cos(phi), cos(theta), sin(theta) * sin(phi));
    // A coarse mip approximates the texel's solid-angle footprint.
    return vec4<f32>(max(sample_faces(d, 2.0), vec3<f32>(0.0)), 1.0);
}
