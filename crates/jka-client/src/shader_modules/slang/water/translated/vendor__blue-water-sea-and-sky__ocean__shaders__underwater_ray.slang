// WP04 translated source fragment: vendor/blue-water-sea-and-sky/ocean/shaders/underwater_ray.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.



static const float REFRACTION = 1.333;

static const float FORWARD = 0.55;

static const float SUNLIT = 0.45;




float3 water_light(float3 view, float3 pigment, float3 sun_direction, float3 sun_color) {
    let bent = float3(sun_direction.x, 0.0, sun_direction.z) / REFRACTION;
    let sun_in_water = float3(bent.x, sqrt(max(1.0 - dot(bent, bent), 0.0)), bent.z);
    let g2 = FORWARD * FORWARD;
    let lobe = (1.0 - g2) / pow(1.0 + g2 - dot(view, sun_in_water) * 2.0 * FORWARD, 1.5);
    let tint = sun_color / max(max(sun_color.r, max(sun_color.g, sun_color.b)), 1e-3);
    let daylight = smoothstep(-0.05, 0.25, sun_direction.y) * SUNLIT;
    return pigment * (tint * lobe * daylight + 1.0);
}



static const float WATER_SCATTERING = 0.07;




float3 diffuse_attenuation(float3 beam) {
    return max(beam - float3(WATER_SCATTERING), beam * 0.2);
}







float3 water_path_light(float3 view, float depth, float distance, float3 pigment, float3 beam, float3 sun_direction, float3 sun_color) {
    let diffuse = diffuse_attenuation(beam);
    let rate = max(beam - diffuse * view.y, float3(1e-4));
    let optical = max(rate * distance, float3(1e-4));
    let path = (1.0 - exp(-optical)) / optical * beam * distance;
    return water_light(view, pigment, sun_direction, sun_color) * exp(-diffuse * max(depth, 0.0)) * path;
}


struct ScreenRay {
    float3 view;
    float3 world;
    float3 start;
    float to_near;
};ScreenRay screen_ray(float2 uv, float4x4 inverse_projection, float4x4 camera_world, float near) {
    
    let on_ray = mul(float4(uv.x * 2.0 - 1.0, uv.y * -2.0 + 1.0, 0.5, 1.0), inverse_projection);
    let view_ray = normalize(on_ray.xyz / on_ray.w);
    let world = normalize((mul(float4(view_ray, 0.0), camera_world)).xyz);
    let to_near = near / -view_ray.z;
    let start = (mul(float4(view_ray * to_near, 1.0), camera_world)).xyz;
    return ScreenRay(view_ray, world, start, to_near);
}



