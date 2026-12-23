uint2 djk_dimensions(RWTexture2D<float4> tex) { uint w,h; tex.GetDimensions(w,h); return uint2(w,h); }
// WP05 source port; offline compiler/reflection and runtime parity pending.
// Reference: crates/jka-client-core/src/rain_haze_mask.wgsl + post_settings.wgsl and expanded depth reconstruction
uint2 djk_dimensions(Texture2D<float4> tex, uint lod = 0) { uint w,h,levels; tex.GetDimensions(lod,w,h,levels); return uint2(w,h); }
// The post-process uniform block. One definition shared by every shader that
// binds the post buffer (post.wgsl and rain_haze_mask.wgsl); it must match the
// field order of `PostUniform` in renderer.rs, which a unit test checks.
struct PostSettings {
    float4 color; // gamma, tone mapping (0..1 SDR ACES / 3 HDR output / 4 native AgX), bloom, ssao
    float4 aa; // fxaa, viewport width, viewport height, taa
    float4 taa_params; // x HDR scene, y reflection debug, z reflection quality, w reserved
    float4 scene; // contact shadows, volumetric fog, ssr, history valid
    float4 film; // halation, chromatic aberration, vignette, LUT strength
    float4 grain; // strength, size, time, manual exposure
    float4 exposure_controls; // x auto exposure strength; y native night readability; zw reserved
    float4 camera_fx; // motion shutter scale, DOF strength, focus distance, DOF quality
    float4 legacy_fog; // authored display-space RGB, depthForOpaque; taa_params.w = scale/enabled
    float4 clouds; // enabled, type, quality, coverage
    float4 cloud_layer; // base height, thickness, wind speed, wind direction radians
    float4 cloud_sun_direction; // xyz light travel direction, w intensity
    float4 cloud_sun_color; // rgb color, w density scale
    float4 cloud_shadow; // enabled, projected shadow strength, temporal depth-gate fix, terrain interaction
    float4 cloud_shaping; // wind shear, base height variation, empty-space skip gate, aerial perspective
    float4 cloud_sky_ambient; // rgb average of the map skybox, w blend amount
    float4 cloud_temporal_tuning; // history blend, motion reject, depth reject, shape evolution gate
    float4 cloud_variation; // thickness variation, cloud size, weather gust, direction variation radians
    float4 cloud_temporal; // enabled, history valid, active 2x2 pattern, grid size
    float4 cloud_wind_dir; // xyz unit wind direction now (frame constant, see cloud_wind.rs)
    float4 cloud_wind_offset; // xyz accumulated cloud advection now
    float4 cloud_wind_delta; // xyz advection since the previous frame, for history reprojection
    float4 cloud_detail_slip; // xyz drift of the erosion volume against the weather field
    float4 cloud_detail_billow; // xyz unit-scale erosion wander; scaled by tile in the shader
    float4 rain; // enabled, intensity, distant haze strength, puddle accumulation
    float4 rain_occlusion; // min render X/Z, inverse heightfield extent X/Z
    float4 weather_look; // scattered puddle amount, wet grade amount, high-quality water, rain reaching camera (shared with RainyGlass lens exposure)
    float4 legacy_weather; // unused (0), spacedust haze, acid-rain haze, 2D-precipitation-haze flag
    float4 snow_haze; // x 2D snow haze density/cloud count (zero in froxel mode)
    float4 underwater; // water surface Y above a submerged camera (-1e30 when not submerged), absorption distance, promoted ocean plane Y (no-receiver volumetric fog), its square half-extent (0 = off)
    float4 cloud_foreground; // lit saber blade count, promoted ocean fog centre X/Z, 1 / sky-portal scale (0 = no portal depth bound, negative = unscaled portal that just hides clouds)
    float4 cloud_blades[16]; // per blade: ax, ay, bx, by (pixels); glow radius px, nearest distance
    float4 camera_pos_time;
    float4 prev_camera_pos_time;
    column_major float4x4 view_proj;
    column_major float4x4 inv_view_proj;
    column_major float4x4 cloud_inv_view_proj;
    column_major float4x4 cloud_prev_view_proj;
    column_major float4x4 prev_view_proj;
    column_major float4x4 motion_prev_view_proj;

};

[[vk::binding(0, 0)]] ConstantBuffer<PostSettings> settings;
[[vk::binding(1, 0)]] Texture2D<float4> linear_depth_texture;
[[vk::binding(2, 0)]] Texture2D<float4> rain_occlusion_height;
[[vk::binding(3, 0)]] [vk::image_format("rgba8")] RWTexture2D<float4> rain_haze_mask_out;
[[vk::binding(4, 0)]] Texture2D<float4> wind_noise;
[[vk::binding(5, 0)]] SamplerState wind_noise_sampler;

static const float JKA_TO_GODOT_METERS = 1.0 / 64.0;

// Gust density is intentionally much coarser than the already-low-resolution
// haze mask: one source-wind lookup feeds a whole 8x8 compute tile.
groupshared float shared_gust;

bool valid_depth(float depth) {
    return depth > 0.0 && depth < 999999.0;
}


float3 world_ray(float2 uv) {
    // Reversed-Z: unproject on the far plane (see post.wgsl world_ray).
    let ndc = float4(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0);
    var world_far = mul(settings.inv_view_proj, ndc);
    world_far = world_far / max(abs(world_far.w), 1e-6);
    return normalize(world_far.xyz - settings.camera_pos_time.xyz);
}


float3 world_position(float2 uv, float depth) {
    return settings.camera_pos_time.xyz + world_ray(uv) * depth;
}

// Sky pixels have no surface. Nearly all precipitation haze lies within this
// distance, so probe that much air for shelter and gusts.
float haze_ray_depth(float depth) {
    return select(valid_depth(depth), depth, 4096.0);
}


float godot_grass_wind_strength(float3 world) {
    // Same gust-strength field used by grass/rain. The field itself travels at
    // full volumetric-cloud wind speed; only the physical response of grass/rain
    // is reduced. This remains one lookup per 8x8 low-resolution haze tile.
    let prevailing_angle = settings.cloud_layer.w;
    let prevailing_dir = float2(cos(prevailing_angle), sin(prevailing_angle));
    let cloud_speed_m = max(settings.cloud_layer.z, 0.0) * JKA_TO_GODOT_METERS;
    let root_m = world.xz * JKA_TO_GODOT_METERS;
    let advected_root = root_m
        - prevailing_dir * cloud_speed_m * settings.camera_pos_time.w;
    let strength_noise = wind_noise.SampleLevel(wind_noise_sampler, advected_root * 0.025, 0.0).x;
    var strength = lerp(0.25, 1.0, strength_noise);
    return strength * strength;
}

float precipitation_point_exposure(float3 world) {
    // The rain blocker is deliberately a top-down field: vertical walls should
    // not stop vertically falling rain. For haze, sample AIR with this field
    // rather than trying to classify the visible surface itself.
    if (settings.rain_occlusion.z <= 0.0 || settings.rain_occlusion.w <= 0.0) {
        return 1.0;
    }
    let dimensions_u = djk_dimensions(rain_occlusion_height, 0);
    if (dimensions_u.x == 0u || dimensions_u.y == 0u) {
        return 1.0;
    }
    let dimensions = float2(float(dimensions_u.x), float(dimensions_u.y));
    let uv = (world.xz - settings.rain_occlusion.xy) * settings.rain_occlusion.zw;
    if (any(uv <= float2(0.0)) || any(uv >= float2(1.0))) {
        return 1.0;
    }
    let pixel_f = uv * dimensions;
    let pixel = int2(
        clamp(int(pixel_f.x), 0, int(dimensions_u.x) - 1),
        clamp(int(pixel_f.y), 0, int(dimensions_u.y) - 1)
    );
    let cover_y = rain_occlusion_height.Load(int3(pixel, 0)).x;
    if (cover_y <= -1.0e19) {
        return 1.0;
    }
    let shelter = smoothstep(6.0, 30.0, cover_y - world.y);
    return 1.0 - shelter;
}

float precipitation_exposure_along_ray(float3 ray, float depth) {
    // Haze is a property of the air between the eye and the surface, not of the
    // brush hit by the depth buffer. Four longitudinal samples cost less than
    // the old endpoint + four-neighbour test and avoid vertical-wall ambiguity.
    // Keep the final sample slightly in front of the visible surface so a wall
    // never gets classified from the room on its far side.
    let surface_margin = min(12.0, depth * 0.06);
    let final_depth = max(depth - surface_margin, 0.0);
    let camera = settings.camera_pos_time.xyz;
    float sample_depths[4] = {
        depth * 0.18,
        depth * 0.45,
        depth * 0.72,
        final_depth};

    var exposure = 0.0;
    for (var i = 0u; i < 4u; i = i + 1u) {
        exposure = exposure + precipitation_point_exposure(camera + ray * sample_depths[i]);
    }
    return exposure * 0.25;
}

[shader("compute")]
[numthreads(8,  8,  1)]
void cs_main(uint3 gid : SV_DispatchThreadID, uint local_index : SV_GroupIndex, uint3 workgroup_id : SV_GroupID) {
    let mask_dims = djk_dimensions(rain_haze_mask_out);

    // One GodotGrass gust-strength lookup for the whole 8x8 haze tile. All
    // invocations reach the barrier before tail lanes return.
    if (local_index == 0u) {
        shared_gust = 0.5;
        // Gusts are shared by rain and snow. A snow-only frame must not
        // default to full exposure just because the rain toggle is off.
        let windy_haze = settings.rain.x > 0.5 || settings.snow_haze.x > 0.001;
        if (windy_haze && mask_dims.x > 0u && mask_dims.y > 0u) {
            let centre_gid = min(
                workgroup_id.xy * uint2(8u, 8u) + uint2(4u, 4u),
                mask_dims - uint2(1u, 1u)
            );
            let centre_uv = (float2(float(centre_gid.x), float(centre_gid.y)) + float2(0.5))
                / float2(float(mask_dims.x), float(mask_dims.y));
            let depth_dims = djk_dimensions(linear_depth_texture, 0);
            if (depth_dims.x > 0u && depth_dims.y > 0u) {
                let max_pixel = int2(int(depth_dims.x) - 1, int(depth_dims.y) - 1);
                let pixel = clamp(
                    int2(
                        int(clamp(centre_uv.x, 0.0, 0.999999) * float(depth_dims.x)),
                        int(clamp(centre_uv.y, 0.0, 0.999999) * float(depth_dims.y))
                    ),
                    int2(0), max_pixel
                );
                let depth = linear_depth_texture.Load(int3(pixel, 0)).x;
                shared_gust = godot_grass_wind_strength(world_position(centre_uv, haze_ray_depth(depth)));
            }
        }
    }
    GroupMemoryBarrierWithGroupSync();

    if (gid.x >= mask_dims.x || gid.y >= mask_dims.y) {
        return;
    }
    var exposure = 1.0;
    // Acid rain also consumes this mask. Unlike the gust field, outdoor
    // exposure is needed for every kind of shelter-sensitive precipitation.
    if (settings.rain.x > 0.5 || settings.snow_haze.x > 0.001
        || settings.legacy_weather.z > 0.001) {
        let uv = (float2(float(gid.x), float(gid.y)) + float2(0.5))
            / float2(float(mask_dims.x), float(mask_dims.y));
        let depth_dims = djk_dimensions(linear_depth_texture, 0);
        let max_pixel = int2(int(depth_dims.x) - 1, int(depth_dims.y) - 1);
        let pixel = clamp(
            int2(
                int(clamp(uv.x, 0.0, 0.999999) * float(depth_dims.x)),
                int(clamp(uv.y, 0.0, 0.999999) * float(depth_dims.y))
            ),
            int2(0), max_pixel
        );
        let depth = linear_depth_texture.Load(int3(pixel, 0)).x;
        exposure = precipitation_exposure_along_ray(world_ray(uv), haze_ray_depth(depth));
    }
    // R = shelter/exposure, G = coarse shared GodotGrass gust strength. Packing
    // both into the mask lets full-resolution post reuse its existing one sample.
    rain_haze_mask_out[int2(int(gid.x), int(gid.y))] = float4(exposure, shared_gust, 0.0, 1.0);
}
