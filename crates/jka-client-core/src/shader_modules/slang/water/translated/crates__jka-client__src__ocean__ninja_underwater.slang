// WP04 translated source fragment: crates/jka-client-core/src/ocean/ninja_underwater.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.





struct NinjaOceanView {
    float4 eye;
    float4 forward;
    float4 right;
    float4 up;
    float4 distortion;
    float4 sun_direction;
    float4 mask;
};
struct NinjaOceanAuthored {
    float4 ninja_optics;
    float4 ninja_distance_color;
    float4 ninja_caustics_color;
};

[[vk::binding(0, 0)]] ConstantBuffer<NinjaOceanView> river_view : register(b0, space0);
[[vk::binding(1, 0)]] ConstantBuffer<NinjaOceanAuthored> authored : register(b1, space0);
[[vk::binding(2, 0)]] Texture2D<float4> scene_color : register(t2, space0);
[[vk::binding(3, 0)]] Texture2D<float> scene_depth : register(t3, space0);


[[vk::binding(4, 0)]] Texture2D<float4> depth_probe : register(t4, space0);
[[vk::binding(5, 0)]] SamplerState normal_sampler : register(s5, space0);
[[vk::binding(6, 0)]] SamplerState ninja_wrap : register(s6, space0);
[[vk::binding(7, 0)]] Texture2D<float4> ninja_underwater_noise : register(t7, space0);
[[vk::binding(8, 0)]] Texture2D<float4> ninja_underwater_gradient : register(t8, space0);
[[vk::binding(9, 0)]] Texture3D<float4> ninja_underwater_volume : register(t9, space0);


[[vk::binding(10, 0)]] Texture2D<float4> water_path : register(t10, space0);

static const float RIVER_CM_PER_UNIT = 2.5;

static const float NINJA_DISTANCE_EXPONENT = 0.305;
static const float NINJA_DISTANCE_OFFSET = -0.8;

static const float NINJA_SURFACE_MARGIN_CM = 250.0;

float river_scene_depth(float device_z) {
    let near = river_view.forward.w;
    let far = river_view.eye.w;
    return near * far / (device_z * (far - near) + near) * RIVER_CM_PER_UNIT;
}

float3 river_underwater_ray(float2 uv) {
    let ndc = uv * float2(2.0, -2.0) + float2(-1.0, 1.0);
    return river_view.forward.xyz + river_view.right.xyz * ndc.x / river_view.distortion.x
        + river_view.up.xyz * ndc.y / (river_view.distortion.x * river_view.distortion.y);
}

struct NinjaOceanOut {
    float4 clip : SV_Position;
};

[shader("vertex")]
NinjaOceanOut vs_ninja_ocean_underwater(uint index : SV_VertexID) {
    let xy = float2(float((index << 1u) & 2u), float(index & 2u));
    var wp_out: NinjaOceanOut = (NinjaOceanOut)0;
    wp_out.clip = float4(xy * 2.0 - 1.0, 0.0, 1.0);
    return wp_out;
}



[shader("fragment")]
[[vk::location(0)]] float4 fs_ninja_ocean_underwater(NinjaOceanOut wp_input) : SV_Target0 {
    let size = float2(wp_dims(scene_depth));
    let uv = wp_input.clip.xy / size;
    let pixel = int2(wp_input.clip.xy);
    let scene = wp_load(scene_color, pixel, 0);
    let probe_texel = wp_sample_level(depth_probe, normal_sampler, uv, 0.0);
    let probe = probe_texel.r;
    let path = wp_load(water_path, min(pixel, int2(wp_dims(water_path)) - 1), 0).r;
    if (select(river_view.mask.x > 0.5, path, probe) <= 0.0) {
        return scene;
    }
    let distorted_uv = clamp(uv + ninja_underwater_distortion(uv, river_view.right.w),
        0.5 / size, 1.0 - 0.5 / size);
    let distorted_pixel = int2(distorted_uv * size);
    let distorted_scene = wp_sample_level(scene_color, normal_sampler, distorted_uv, 0.0).rgb;
    let distorted_depth = river_scene_depth(wp_load(scene_depth, distorted_pixel, 0));
    var color = ninja_underwater_color(distorted_scene, distorted_depth, uv, pixel);
    let ray = river_underwater_ray(distorted_uv);
    
    
    
    
    
    
    
    
    let eye_depth_cm = probe_texel.g * 100.0;
    let rise_cm = distorted_depth * ray.z;
    let surface = select(river_view.mask.x < 0.5 && eye_depth_cm > 0.0, smoothstep(eye_depth_cm - NINJA_SURFACE_MARGIN_CM, eye_depth_cm - 0.4 * NINJA_SURFACE_MARGIN_CM,
        rise_cm), 0.0);
    let radial = distorted_depth * length(ray);
    let fade = smoothstep(river_view.mask.y, river_view.mask.z, radial);
    if (surface > 0.0 || fade > 0.0) {
        let fog = ninja_underwater_color(float3(0.0), distorted_depth, uv, pixel);
        if (surface > 0.0) {
            let fogged = saturate(pow(max(distorted_depth, 1.0), NINJA_DISTANCE_EXPONENT) * authored.ninja_optics.x
                + NINJA_DISTANCE_OFFSET);
            color = lerp(color, distorted_scene * (1.0 - fogged) + fog, surface);
        }
        
        
        
        
        color = lerp(color, fog, fade);
    }
    return float4(color, scene.a);
}



