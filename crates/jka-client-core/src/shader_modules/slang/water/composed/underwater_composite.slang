// WP04 source candidate, offline assembled before translation.
// 
#include "../translated/wp04_compat.slang"
#include "djk_shared/water__wp_naval_ocean_water_properties_WaterArea_ea0214fa8d1b.slang"
#include "djk_shared/water__wp_naval_ocean_water_properties_water_beam_c656666efe95.slang"

static const float wp_naval_ocean_underwater_ray_FORWARD = 0.55;

static const float wp_naval_ocean_underwater_ray_SUNLIT = 0.45;
#include "djk_shared/lighting__wp_naval_ocean_underwater_ray_water_light_380f7e02f2fd.slang"
#include "djk_shared/interface__wp_naval_camera_Camera_ddf35229d8b9.slang"
#include "djk_shared/interface__wp_naval_camera_curved_257ac5ea1b96.slang"
#include "djk_shared/water__Underwater_9ba99b1bd70f.slang"

[[vk::binding(1, 1)]] Texture2D<float> scene_depth : register(t1, space1);
[[vk::binding(2, 1)]] Texture2D<float4> depth_probe : register(t2, space1);
[[vk::binding(3, 1)]] SamplerState probe_sampler : register(s3, space1);


static const float MENISCUS_WIDTH = 1.6;
static const float MENISCUS_TINT = 0.85;
#include "djk_shared/interface__VertexOut_99f5c7ba2321.slang"

float view_z(float depth) {
    let near = wp_naval_camera_camera.near;
    let far = wp_naval_camera_camera.far;
    return select(depth <= 0.0, -10000.0, -near * far / (depth * (far - near) + near));
}



struct Water {
    float3 dim;
    float3 light;
};Water water_at(float4 position, float2 uv) {
    let ray = wp_naval_ocean_underwater_ray_screen_ray(uv, wp_naval_camera_camera.inverse_projection, wp_naval_camera_camera.inverse_view, wp_naval_camera_camera.near);
    
    let depth = wp_sample_level(depth_probe, probe_sampler, uv, 0.0).r;
    
    let waterline = 1.0 - smoothstep(MENISCUS_WIDTH * 0.5, MENISCUS_WIDTH, abs(depth) / max(fwidth(depth), 1e-6));
    var dim = float3(1.0);
    var light = float3(0.0);
    if (depth > 0.0) {
        
        let pixel = int2(position.xy);
        let last = int2(wp_dims(scene_depth)) - 1;
        var farthest = view_z(wp_load(scene_depth, pixel, 0));
        let offsets = wp_array_60b773f4d0(int2(1, 0), int2(-1, 0), int2(0, 1), int2(0, -1));
        for (var i = 0; i < 4; i++) {
            farthest = min(farthest, view_z(wp_load(scene_depth, clamp(pixel + offsets[i], int2(0), last), 0)));
        }
        let clarity = water.absorption.w;
        let distance = min(max(farthest / ray.view.z - ray.to_near, 0.0), wp_load(jka_water_distance, pixel, 0).r) * clarity;
        
        
        let wp_point = ray.start.xz + ray.world.xz * min(distance * 0.5, 100.0);
        let optics = wp_naval_ocean_water_properties_sample_water(water.water, wp_point, water.absorption.rgb);
        let absorption = select(water.water.absorption.w > 0.5, wp_naval_ocean_water_properties_water_beam(optics), water.absorption.rgb);
        let pigment = select(water.water.absorption.w > 0.5, wp_naval_ocean_water_properties_water_pigment(optics, water.absorption.rgb, water.pigment.rgb), water.pigment.rgb);
        dim = exp(-absorption * distance);
        light = wp_naval_ocean_underwater_ray_water_path_light(ray.world, depth * clarity, distance, pigment, absorption, water.sun_direction.xyz, water.sun_color.rgb);
    }
    
    let path = wp_load(jka_water_distance, int2(position.xy), 0).r;
let film = select(path > 0.0, waterline * MENISCUS_TINT, 0.0);
    return Water(dim * (1.0 - film), light * (1.0 - film) + water.transmission.rgb * film);
}
#include "djk_shared/helpers__float4_61be3dc16a6c.slang"

[[vk::binding(4, 1)]] Texture2D<float4> jka_water_distance : register(t4, space1);

func wp_array_60b773f4d0(a0: int2, a1: int2, a2: int2, a3: int2) -> int2[4] { var a: int2[4] = {a0, a1, a2, a3}; return a; }
