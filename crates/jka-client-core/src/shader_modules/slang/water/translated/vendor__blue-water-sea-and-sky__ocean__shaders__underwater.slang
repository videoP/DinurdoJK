// WP04 translated source fragment: vendor/blue-water-sea-and-sky/ocean/shaders/underwater.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.




struct Underwater {
    float4 pigment;
    float4 absorption;
    float4 transmission;
    float4 sun_direction;
    float4 sun_color;
    WaterField water;
};[[vk::binding(0, 1)]] ConstantBuffer<Underwater> water : register(b0, space1);

[[vk::binding(1, 1)]] Texture2D<float> scene_depth : register(t1, space1);
[[vk::binding(2, 1)]] Texture2D<float4> depth_probe : register(t2, space1);
[[vk::binding(3, 1)]] SamplerState probe_sampler : register(s3, space1);


static const float MENISCUS_WIDTH = 1.6;
static const float MENISCUS_TINT = 0.85;

struct VertexOut {
    float4 clip : SV_Position;
    [[vk::location(0)]] float2 uv : TEXCOORD0;
};[shader("vertex")]
VertexOut vertex(uint index : SV_VertexID) {
    let corner = float2(float((index << 1u) & 2u), float(index & 2u));
    var wp_out: VertexOut = (VertexOut)0;
    wp_out.clip = float4(corner * 2.0 - 1.0, 1.0, 1.0);
    wp_out.uv = float2(corner.x, 1.0 - corner.y);
    return wp_out;
}

float view_z(float depth) {
    let near = camera.near;
    let far = camera.far;
    return -near * far / (depth * (far - near) + near);
}



struct Water {
    float3 dim;
    float3 light;
};Water water_at(float4 position, float2 uv) {
    let ray = screen_ray(uv, camera.inverse_projection, camera.inverse_view, camera.near);
    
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
        let distance = max(farthest / ray.view.z - ray.to_near, 0.0) * clarity;
        
        
        let wp_point = ray.start.xz + ray.world.xz * min(distance * 0.5, 100.0);
        let optics = sample_water(water.water, wp_point, water.absorption.rgb);
        let absorption = select(water.water.absorption.w > 0.5, water_beam(optics), water.absorption.rgb);
        let pigment = select(water.water.absorption.w > 0.5, water_pigment(optics, water.absorption.rgb, water.pigment.rgb), water.pigment.rgb);
        dim = exp(-absorption * distance);
        light = water_path_light(ray.world, depth * clarity, distance, pigment, absorption, water.sun_direction.xyz, water.sun_color.rgb);
    }
    
    let film = waterline * MENISCUS_TINT;
    return Water(dim * (1.0 - film), light * (1.0 - film) + water.transmission.rgb * film);
}


[shader("fragment")]
[[vk::location(0)]] float4 underwater_dim(VertexOut wp_in) : SV_Target0 {
    return float4(water_at(wp_in.clip, wp_in.uv).dim, 1.0);
}


[shader("fragment")]
[[vk::location(0)]] float4 underwater_light(VertexOut wp_in) : SV_Target0 {
    return float4(water_at(wp_in.clip, wp_in.uv).light, 0.0);
}

func wp_array_60b773f4d0(a0: int2, a1: int2, a2: int2, a3: int2) -> int2[4] { var a: int2[4] = {a0, a1, a2, a3}; return a; }
