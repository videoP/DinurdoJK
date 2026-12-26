#import naval_sky::aerial::{aerial_over_sky}
#ifdef SKY_LIVE
#import naval_sky::atmosphere::{dome_sky, transmittance_to_space}
#import naval_sky::celestial::{celestial_radiance}
#endif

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
// Instance zero masks to BSP polygons. One covers the far plane once.
@vertex fn sky_mask(@location(0) position: vec3<f32>, @builtin(vertex_index) vertex: u32,
                    @builtin(instance_index) instance: u32) -> SkyMaskOut {
    var clip = host.view_projection * vec4<f32>(position, 1.0);
    clip.z = 0.0;
    if instance == 1u {
        clip = vec4<f32>(select(-1.0, 3.0, vertex == 1u), select(-1.0, 3.0, vertex == 2u), 0.0, 1.0);
    }
    var result: SkyMaskOut;
    result.clip = clip;
    result.ray = (host.clip_to_ray * clip).xyz;
    return result;
}
@fragment fn sky_color(@builtin(position) pixel: vec4<f32>, @location(0) ray: vec3<f32>) -> @location(0) vec4<f32> {
    let direction = normalize(ray);
#ifdef SKY_LIVE
    // Live while the sky time changes (slider held, r_skyTimeScale): the bake's
    // exact per-direction radiance (blue_water_sky_cube.wgsl), from the live sky.
    let sky_radiance = dome_sky(direction, false, 0.0)
        + transmittance_to_space(direction, false) * celestial_radiance(direction);
#else
    let sky_radiance = sample_sky_faces(direction);
#endif
    var radiance = aerial_over_sky(sky_radiance, pixel.xy / host.viewport.xy);
#if SKY_SDR == true
    radiance = max(radiance, vec3<f32>(0.0));
    radiance = radiance / (vec3<f32>(1.0) + radiance);
#endif
    return vec4<f32>(radiance, 1.0);
}
