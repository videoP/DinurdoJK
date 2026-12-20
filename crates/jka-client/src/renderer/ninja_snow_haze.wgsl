// Standalone Snow atmosphere. Use the same two densities as MaterialSetupCS
// up to the volume boundary and the original UE distant fog beyond it.
struct SnowHazeLight {
    cover_uv: vec4<f32>,
    ambient: vec4<f32>,
    sun: vec4<f32>,
    direction: vec4<f32>,
};
@group(0) @binding(5) var snow_roof: texture_2d<f32>;
@group(0) @binding(6) var<uniform> haze: SnowHazeLight;

fn snow_air_exposure(world: vec3<f32>) -> f32 {
    let uv = (world.xz - haze.cover_uv.xy) * haze.cover_uv.zw;
    if (any(uv <= vec2<f32>(0.0)) || any(uv >= vec2<f32>(1.0))) {
        return 1.0;
    }
    let size = vec2<i32>(textureDimensions(snow_roof));
    let top = textureLoad(snow_roof, min(vec2<i32>(uv * vec2<f32>(size)), size - 1), 0).x;
    return 1.0 - smoothstep(6.0, 30.0, top - world.y);
}

@fragment
fn snow_haze_fs(input: NinjaApplyOut) -> @location(0) vec4<f32> {
    let uv = input.uv;
    let dims = vec2<i32>(textureDimensions(ninja_fog_scene_depth));
    let depth = ninja_fog_device_depth(clamp(vec2<i32>(uv * vec2<f32>(dims)), vec2<i32>(0), dims - 1));
    let ray = nv_world_ray(uv);
    let limit = nv.view.w / max(dot(ray, nv_forward()), 1.0e-4);
    var distance_to_scene = 1.0e7;
    if (depth > 0.0) {
        let point = nv.unjittered_inv_view_proj * vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, depth, 1.0);
        if (point.w > 0.0) {
            distance_to_scene = length(point.xyz / point.w - nv.view.xyz);
        }
    }
    let span = min(distance_to_scene, limit);
    // Same air probes as the weather mask. A sheltered eye can see exposed
    // air through a window, and a sheltered wall need not hide a courtyard.
    let origin = nv.view.xyz;
    let exposed = 0.25 * (snow_air_exposure(origin + ray * (span * 0.18))
        + snow_air_exposure(origin + ray * (span * 0.45))
        + snow_air_exposure(origin + ray * (span * 0.72))
        + snow_air_exposure(origin + ray * (span - min(12.0, span * 0.06))));
    if (exposed == 0.0 && distance_to_scene <= limit) {
        return vec4<f32>(0.0, 0.0, 0.0, 1.0);
    }
    let p = nv_apply.fog_parameters;
    let p2 = nv_apply.fog_parameters2;
    // nv_line_integral_shared includes ln(2). The near grid integrates
    // natural exponential extinction with MatchHeightFogFactor = 0.5.
    let dy = ray.y * span;
    let integral = nv_line_integral_shared(p.y, dy, p.x) + nv_line_integral_shared(p2.y, dy, p2.x);
    let transmission = select(1.0, exp(-integral * (0.5 / log(2.0)) * span * exposed), exposed > 0.0);
    let g = nv.misc.w;
    let phase = (1.0 - g * g) / pow(max(1.0 + g * g - 2.0 * g * dot(ray, -haze.direction.xyz), 0.0001), 1.5);
    let light = haze.ambient.rgb + haze.sun.rgb * phase;
    var result = vec4<f32>(light * (1.0 - transmission), transmission);
    if (distance_to_scene > limit) {
        let far = nv_exponential_height_fog(ray * distance_to_scene, limit);
        result = vec4<f32>(result.rgb + far.rgb * transmission, transmission * far.a);
    }
    return result;
}
