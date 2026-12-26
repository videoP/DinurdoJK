// Cached Blue Water sky through JKA's BSP sky admission, including portals.
// Each face is independent (JKA-style mixed resolution). Direction comes
// from the camera ray matrix, including for portal views.
struct CachedSkyCamera {
    view_projection: mat4x4<f32>,
    clip_to_ray: mat4x4<f32>,
    viewport: vec4<f32>,
}
@group(0) @binding(0) var<uniform> host: CachedSkyCamera;
@group(0) @binding(1) var sky_faces: texture_2d_array<f32>;
@group(0) @binding(2) var sky_down: texture_2d<f32>;
@group(0) @binding(3) var sky_sampler: sampler;

// These projections are the inverse of blue_water_sky_cube.wgsl::cube_direction.
// Texture coordinates are top-left-origin; array layers skip cube face 3 (-Y).
fn sample_sky_faces(direction: vec3<f32>) -> vec3<f32> {
    let abs_dir = abs(direction);
    var uv: vec2<f32>;
    var layer: i32;
    if (abs_dir.x >= abs_dir.y && abs_dir.x >= abs_dir.z) {
        let inv_major = 1.0 / abs_dir.x;
        if (direction.x >= 0.0) {
            uv = vec2<f32>(-direction.z, -direction.y) * inv_major;
            layer = 0;  // +X
        } else {
            uv = vec2<f32>( direction.z, -direction.y) * inv_major;
            layer = 1;  // -X
        }
    } else if (abs_dir.y >= abs_dir.z) {
        let inv_major = 1.0 / abs_dir.y;
        if (direction.y < 0.0) {
            // -Y / skybox_dn is stored as its own 2x2 sampled texture.
            uv = vec2<f32>(direction.x, -direction.z) * inv_major;
            return textureSampleLevel(sky_down, sky_sampler, uv * 0.5 + 0.5, 0.0).rgb;
        }
        uv = vec2<f32>(direction.x, direction.z) * inv_major;
        layer = 2;      // +Y
    } else {
        let inv_major = 1.0 / abs_dir.z;
        if (direction.z >= 0.0) {
            uv = vec2<f32>( direction.x, -direction.y) * inv_major;
            layer = 3;  // +Z
        } else {
            uv = vec2<f32>(-direction.x, -direction.y) * inv_major;
            layer = 4;  // -Z
        }
    }
    return textureSampleLevel(sky_faces, sky_sampler, uv * 0.5 + 0.5, layer, 0.0).rgb;
}
struct SkyMaskOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) ray: vec3<f32>,
}
@vertex fn sky_mask(@location(0) position: vec3<f32>, @builtin(vertex_index) vertex: u32,
                    @builtin(instance_index) instance: u32) -> SkyMaskOut {
    var clip = host.view_projection * vec4<f32>(position, 1.0);
    clip.z = 0.0;
    // Instance zero masks to BSP polygons. One covers the far plane once.
    if instance == 1u {
        clip = vec4<f32>(select(-1.0, 3.0, vertex == 1u), select(-1.0, 3.0, vertex == 2u), 0.0, 1.0);
    }
    var result: SkyMaskOut;
    result.clip = clip;
    result.ray = (host.clip_to_ray * clip).xyz;
    return result;
}
struct PanoramaDisplay {
    current_delta_radius: vec4<f32>,
    previous_delta_radius: vec4<f32>,
    params: vec4<f32>, // valid, fade, SDR, unused
    reserved: vec4<f32>,
}
@group(1) @binding(0) var<uniform> panorama: PanoramaDisplay;
@group(1) @binding(1) var cloud_current: texture_cube<f32>;
@group(1) @binding(2) var cloud_previous: texture_cube<f32>;
@group(1) @binding(3) var cloud_sampler: sampler;

// Approximate translation parallax and wind scrolling without cloud geometry or screen depth.
// The cloud deck is a spherical shell `w` metres above the capture eye (Blue Water's planet is curved).
// `xyz` is the current eye relative to the capture eye in the clouds' drifting frame (camera motion minus
// wind advection). Intersect the view ray with the shell and look the hit point up in the capture.
fn shell_direction(direction: vec3<f32>, offset_height: vec4<f32>) -> vec3<f32> {
    let height = max(offset_height.w, 1.0);
    let e = offset_height.xyz;
    if direction.y <= 0.0 || height - e.y < 0.05 * height { return direction; }
    let planet = 6360000.0;
    let b = dot(e, direction) + planet * direction.y;
    let c = dot(e, e) + 2.0 * planet * (e.y - height) - height * height;
    let disc = b * b - c;
    if disc <= 0.0 { return direction; }
    return normalize(e + direction * max(-b + sqrt(disc), 0.0));
}
// Premultiplied cloud radiance/coverage, crossfading the previous capture.
fn sample_clouds(direction: vec3<f32>) -> vec4<f32> {
    var cloud = textureSampleLevel(cloud_current, cloud_sampler, shell_direction(direction, panorama.current_delta_radius), 0.0);
    if panorama.params.y < 0.999 {
        let old = textureSampleLevel(cloud_previous, cloud_sampler, shell_direction(direction, panorama.previous_delta_radius), 0.0);
        cloud = mix(old, cloud, smoothstep(0.0, 1.0, panorama.params.y));
    }
    return cloud;
}
// The live scene overlay maps straight cloud radiance before premultiplication.
fn cloud_sdr(cloud: vec4<f32>) -> vec4<f32> {
    let a = clamp(cloud.a, 0.0, 1.0);
    if a <= 0.0 { return vec4<f32>(0.0); }
    let rgb = max(cloud.rgb, vec3<f32>(0.0));
    return vec4<f32>(a * (rgb / (vec3<f32>(a) + rgb)), a);
}
// Authored JKA sky: premultiplied clouds over existing sky stages.
@fragment fn sky_clouds(@location(0) ray: vec3<f32>) -> @location(0) vec4<f32> {
    if panorama.params.x <= 0.5 { return vec4<f32>(0.0); }
    let cloud = sample_clouds(normalize(ray));
    if panorama.params.z > 0.5 { return cloud_sdr(cloud); }
    return cloud;
}
@fragment fn sky_color(@location(0) ray: vec3<f32>) -> @location(0) vec4<f32> {
    let direction = normalize(ray);
    var radiance = sample_sky_faces(direction);
    if panorama.params.z > 0.5 {
        radiance = max(radiance, vec3<f32>(0.0));
        radiance = radiance / (vec3<f32>(1.0) + radiance);
    }
    if panorama.params.x > 0.5 {
        var cloud = sample_clouds(direction);
        if panorama.params.z > 0.5 { cloud = cloud_sdr(cloud); }
        radiance = cloud.rgb + radiance * (1.0 - cloud.a);
    }
    return vec4<f32>(radiance, 1.0);
}
