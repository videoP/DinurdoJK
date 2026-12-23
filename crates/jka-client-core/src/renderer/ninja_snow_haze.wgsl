// Standalone Snow atmosphere. Use the same two densities as MaterialSetupCS
// up to the volume boundary and the original UE distant fog beyond it.
struct SnowHazeLight {
    sky_min: vec4<f32>,
    sky_inv_size: vec4<f32>,
    ambient: vec4<f32>,
    sun: vec4<f32>,
    direction: vec4<f32>,
};
@group(0) @binding(5) var snow_open_sky: texture_3d<f32>;
@group(0) @binding(6) var<uniform> haze: SnowHazeLight;
@group(0) @binding(7) var snow_open_sky_sampler: sampler;

const SNOW_HAZE_STEPS: i32 = 8;

// Share of the ray's first `span` units that is open to the sky. The steps grow
// with distance and each reads a mip as coarse as it is long, so together they
// cover all of the ray and no roof edge shows as an outline.
fn snow_open_air(origin: vec3<f32>, ray: vec3<f32>, span: f32) -> f32 {
    if (haze.sky_min.w <= 0.0) {
        return 1.0;
    }
    var open = 0.0;
    var near = 0.0;
    for (var i = 1; i <= SNOW_HAZE_STEPS; i++) {
        let share = f32(i) / f32(SNOW_HAZE_STEPS);
        let far = share * share;
        let world = origin + ray * (span * 0.5 * (near + far));
        let uvw = (world - haze.sky_min.xyz) * haze.sky_inv_size.xyz;
        var air = 1.0;
        if (all(uvw.xz > vec2<f32>(0.0)) && all(uvw.xz < vec2<f32>(1.0))) {
            let lod = log2(max(span * (far - near) / haze.sky_min.w, 1.0));
            air = textureSampleLevel(snow_open_sky, snow_open_sky_sampler, uvw.xzy, lod).x;
        }
        open += air * (far - near);
        near = far;
    }
    return open;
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
    // A sheltered eye can see exposed air through a window, and a sheltered
    // wall need not hide a courtyard.
    let exposed = snow_open_air(nv.view.xyz, ray, span);
    if (exposed < 0.002 && distance_to_scene <= limit) {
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
