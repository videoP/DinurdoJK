// CombineVolumetricFog for the Ninja fog volume (UE 5.6 HeightFogPixelShader.usf,
// r.VolumetricFog.UpsampleJitterMultiplier 0): a trilinear lookup of the
// integrated volume, composited as scene * transmittance + in-scattering.
// Prefixed by ninja_fog_volume_common.wgsl. With nv_apply.grid.y set, the
// level's analytic ExponentialHeightFog (HeightFogCommon.ush
// GetExponentialHeightFog via CalculateHeightFog) is combined as UE does.

struct NinjaVolumeApply {
    grid: vec4<f32>,            // r.VolumetricFog.GridPixelSize, analytic height fog enabled
    fog_parameters: vec4<f32>,  // ExponentialFogParameters (map units)
    fog_parameters2: vec4<f32>, // ExponentialFogParameters2
    fog_parameters3: vec4<f32>, // ExponentialFogParameters3
    fog_color: vec4<f32>,       // inscattering colour, MinFogOpacity
};

@group(0) @binding(0) var<uniform> nv: NinjaVolumeParams;
@group(0) @binding(1) var nv_integrated: texture_3d<f32>;
@group(0) @binding(2) var nv_integrated_sampler: sampler;
@group(0) @binding(4) var<uniform> nv_apply: NinjaVolumeApply;

// HeightFogCommon.ush CalculateLineIntegralShared (FLT_EPSILON2 = .01).
fn nv_line_integral_shared(falloff: f32, ray_direction_z: f32, ray_origin_terms: f32) -> f32 {
    let f = max(-127.0, falloff * ray_direction_z);
    let line_integral = (1.0 - exp2(-f)) / f;
    let taylor = log(2.0) - (0.5 * log(2.0) * log(2.0)) * f;
    return ray_origin_terms * select(taylor, line_integral, abs(f) > 0.01);
}

// GetExponentialHeightFog with the Snow level's terms: no end distance,
// inscattering cubemap or clip plane; directional inscattering starts at
// 5e6 cm and is not ported. World up is +Y here (UE +Z).
fn nv_exponential_height_fog(camera_to_receiver_in: vec3<f32>, exclude_distance_in: f32) -> vec4<f32> {
    let p = nv_apply.fog_parameters;
    let p2 = nv_apply.fog_parameters2;
    let p3 = nv_apply.fog_parameters3;
    let camera_height = nv.view.y;
    let observer_height = min(camera_height, p.z);
    var camera_to_receiver = camera_to_receiver_in;
    camera_to_receiver.y += camera_height - observer_height;
    let length_sqr = dot(camera_to_receiver, camera_to_receiver);
    let length_inv = inverseSqrt(max(length_sqr, 0.00000001));
    let receiver_length = length_sqr * length_inv;
    var ray_origin_terms = p.x;
    var ray_origin_terms_second = p2.x;
    var ray_length = receiver_length;
    var ray_direction_z = camera_to_receiver.y;
    let exclude_distance = max(exclude_distance_in, p.w);
    if (exclude_distance > 0.0) {
        let exclude_time = exclude_distance * length_inv;
        let camera_to_exclusion_z = exclude_time * camera_to_receiver.y;
        let exclusion_z = observer_height + camera_to_exclusion_z;
        ray_length = (1.0 - exclude_time) * receiver_length;
        ray_direction_z = camera_to_receiver.y - camera_to_exclusion_z;
        let exponent = max(-127.0, p.y * (exclusion_z - p3.y));
        ray_origin_terms = p3.x * exp2(-exponent);
        let exponent_second = max(-127.0, p2.y * (exclusion_z - p2.w));
        ray_origin_terms_second = p2.z * exp2(-exponent_second);
    }
    let shared_integral = nv_line_integral_shared(p.y, ray_direction_z, ray_origin_terms)
        + nv_line_integral_shared(p2.y, ray_direction_z, ray_origin_terms_second);
    var fog_factor = max(clamp(exp2(-shared_integral * ray_length), 0.0, 1.0), nv_apply.fog_color.w);
    if (p3.w > 0.0 && receiver_length > p3.w) {
        fog_factor = 1.0;
    }
    return vec4<f32>(nv_apply.fog_color.rgb * (1.0 - fog_factor), fog_factor);
}

struct NinjaApplyOut {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn ninja_apply_vs(@builtin(vertex_index) index: u32) -> NinjaApplyOut {
    let uv = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
    var out: NinjaApplyOut;
    out.position = vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0);
    out.uv = uv;
    return out;
}

@fragment
fn ninja_apply_fs(input: NinjaApplyOut) -> @location(0) vec4<f32> {
    let uv = input.uv;
    let dims = textureDimensions(ninja_fog_scene_depth);
    let pixel = vec2<i32>(clamp(uv, vec2<f32>(0.0), vec2<f32>(0.999999)) * vec2<f32>(dims));
    let device_depth = ninja_fog_device_depth(pixel);
    // HeightFogPixelShader evaluates the integrated fog at the opaque
    // SceneDepth. Clear reverse-Z pixels sample the last fog slice.
    var scene_depth = 1.0e7;
    if (device_depth > 0.0) {
        let clip = vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, device_depth, 1.0);
        let world = nv.unjittered_inv_view_proj * clip;
        if (world.w > 0.0) {
            scene_depth = dot(world.xyz / world.w - nv.view.xyz, nv_forward());
        }
    }
    // SVPos * VolumetricFogSVPosToVolumeUV, clamped to VolumetricFogUVMax.
    let viewport = nv.misc.xy;
    let resource_size = vec2<f32>(nv.grid.xy) * nv_apply.grid.x;
    let uv_max = (vec2<f32>(nv.grid.xy) - 0.5) / vec2<f32>(nv.grid.xy);
    let volume_uv = vec3<f32>(
        min(uv * viewport / resource_size, uv_max),
        nv_normalized_zslice(scene_depth),
    );
    let lookup = textureSampleLevel(nv_integrated, nv_integrated_sampler, volume_uv, 0.0);
    if (nv_apply.grid.y > 0.5) {
        // CalculateHeightFog: the volume covers MaxDistance along view Z.
        let ray = nv_world_ray(uv);
        let forward = nv_forward();
        let camera_to_receiver = ray * (scene_depth / max(dot(ray, forward), 1.0e-4));
        let cos_angle = dot(normalize(camera_to_receiver), forward);
        let exclude_distance = select(0.0, nv.view.w / cos_angle, cos_angle > 1.1920929e-7);
        let height_fog = nv_exponential_height_fog(camera_to_receiver, exclude_distance);
        // CombineVolumetricFog.
        return vec4<f32>(lookup.rgb + height_fog.rgb * lookup.a, lookup.a * height_fog.a);
    }
    // Blend: dst * src.a + src.rgb.
    return vec4<f32>(lookup.rgb, lookup.a);
}
