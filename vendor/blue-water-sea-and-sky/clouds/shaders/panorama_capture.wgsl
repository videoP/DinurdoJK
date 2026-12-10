// World-direction capture, one original Blue Water march per texel.
#import naval_clouds::common::{clouds, camera_planet}
#import naval_clouds::field::{march_jitter, weather_mip_level}
#import naval_clouds::march::{frame_light, march_clouds, ray_ranges, clouds_near_far, apply_aerial_perspective}
struct Job { range: vec4<u32> }
@group(3) @binding(0) var<uniform> job: Job;
@group(3) @binding(1) var output_cube: texture_storage_2d_array<rgba16float, write>;
fn cube_direction(face: u32, uv: vec2<f32>) -> vec3<f32> {
    let x = uv.x;
    let y = uv.y;
    switch face {
        case 0u: { return normalize(vec3<f32>(1.0, y, -x)); }
        case 1u: { return normalize(vec3<f32>(-1.0, y, x)); }
        case 2u: { return normalize(vec3<f32>(x, 1.0, -y)); }
        case 3u: { return normalize(vec3<f32>(x, -1.0, y)); }
        case 4u: { return normalize(vec3<f32>(x, y, 1.0)); }
        default: { return normalize(vec3<f32>(-x, y, -1.0)); }
    }
}
@compute @workgroup_size(64)
fn panorama_capture(@builtin(global_invocation_id) id: vec3<u32>) {
    if id.x >= job.range.y { return; }
    let n = job.range.z;
    let index = job.range.x + id.x;
    let face = index / (n*n);
    let p = index % (n*n);
    let pixel = vec2<u32>(p % n, p / n);
    let uv = (vec2<f32>(pixel) + 0.5) / f32(n);
    let direction = cube_direction(face, vec2<f32>(2.0*uv.x-1.0, 1.0-2.0*uv.y));
    let eye = camera_planet();
    let span = clouds_near_far(ray_ranges(eye, direction));
    var color = vec4<f32>(0.0);
    if all(span >= vec2<f32>(0.0)) && span.y > span.x {
        let origin = eye + direction * span.x;
        let slant = abs(dot(normalize(origin), direction));
        var mip = weather_mip_level(span.x, slant, 2.0/f32(n)) * clouds.planes.w;
        mip = mix(0.0, mip, clamp(0.2 * clouds.camera.w / max(clouds.heights.y, 1.0), 0.0, 1.0));
        let marched = march_clouds(origin, direction, span, dot(clouds.sun.xyz, direction),
            march_jitter(pixel, job.range.w), pow(2.0,mip), frame_light(eye), vec2<f32>(pixel));
        color = marched.color;
        if marched.front_depth >= 0.0 && span.x + marched.front_depth > 1.0 {
            color = apply_aerial_perspective(eye, eye + direction * (span.x + marched.front_depth), 0.0, color);
        }
    }
    textureStore(output_cube, vec2<i32>(pixel), i32(face), color);
}
