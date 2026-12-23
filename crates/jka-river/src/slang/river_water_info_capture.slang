// WaterInfoRendering default method 2, DrawWaterInfo's actual vertex graph,
// SceneCapturePixelShader / CreateInvDeviceZToWorldZTransform (orthographic).
// Original algorithms Copyright Epic Games, Inc. All Rights Reserved.

struct Camera {
    float4 projection;
    float4 extent;
};

[[vk::binding(0, 0)]] ConstantBuffer<Camera> camera : register(b0, space0);

float textureLoad(DepthTexture2DArray tex, int2 p, int layer, int mip) { return tex.Load(int4(p, layer, mip)); }
uint2 textureDimensions(DepthTexture2DArray tex) { uint w, h, n; tex.GetDimensions(w, h, n); return uint2(w, h); }

[[vk::binding(1, 0)]] DepthTexture2DArray scene_depth : register(t1, space0);

[[vk::binding(2, 0)]] Texture2D<float4> water_color : register(t2, space0);

struct Pixel {
    float4 depths;
    float4 velocity;
};

Pixel djk_make_Pixel(float4 v_depths, float4 v_velocity) { Pixel r = (Pixel)0; r.depths = v_depths; r.velocity = v_velocity; return r; }

[[vk::binding(3, 0)]] RWStructuredBuffer<Pixel> pixels : register(u3, space0);

uint djk_length_pixels() { uint n, stride; pixels.GetDimensions(n,stride); return n; }

struct Vertex {
    float4 position : SV_Position;
    [[vk::location(0)]] float2 flow : TEXCOORD0;
};

[shader("vertex")]
Vertex capture_vertex([[vk::location(0)]] float3 position : TEXCOORD0, [[vk::location(1)]] float4 color : TEXCOORD1) {
    Vertex v = (Vertex)0;
    let depth=camera.projection.z-position.z;
    let xy=(position.xy-camera.projection.xy)/camera.extent.xy*float2(2.0,-2.0);
    v.position=float4(xy,1.0-depth/camera.projection.w,1.0);


    let magnitude=color.x*camera.extent.z;
    let direction=color.y*2.0*3.14159265358979323846;
    let flow_x=magnitude*cos(direction);
    let flow_y=magnitude*sin(direction);
    v.flow=float2(flow_x/(2.0*camera.extent.z)+0.5,flow_y/(2.0*camera.extent.z)+0.5);
    return v;
}

[shader("fragment")]
float4 capture_flow(Vertex v) : SV_Target0 {
    return float4(v.flow,0.0,0.0);
}

float linear_depth(int2 at, int layer) {
    let device_z=textureLoad(scene_depth,at,layer,0);


    return device_z*(-camera.projection.w)+(camera.projection.w+1.0)-1.0;
}

[shader("compute")]
[numthreads(8, 8, 1)]
void resolve(uint3 id : SV_DispatchThreadID) {
    let size=textureDimensions(scene_depth);
    if (any(id.xy>=size)) { return; }
    let at=int2(id.xy);
    let color=textureLoad(water_color,at,0);
    pixels[id.y*size.x+id.x]=djk_make_Pixel(
    float4(linear_depth(at,0),linear_depth(at,1),linear_depth(at,2),0.0),
    float4(color.xy,0.0,0.0));
}
