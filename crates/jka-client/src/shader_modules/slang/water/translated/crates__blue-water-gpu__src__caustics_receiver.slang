// WP04 translated source fragment: crates/blue-water-gpu/src/caustics_receiver.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.



struct ReceiverParams {
    float4 sun;
    float4 light;
    float4 plane;
    float4 absorption;
    float4 minimum[8];
    float4 maximum[8];
};[[vk::binding(0, 1)]] ConstantBuffer<ReceiverParams> receiver : register(b0, space1);
[[vk::binding(3, 1)]] Texture2D<float4> scene_color : register(t3, space1);
[[vk::binding(4, 1)]] Texture2D<float> scene_depth : register(t4, space1);
[[vk::binding(17, 1)]] Texture2DArray<float4> caustic_field : register(t17, space1);
[[vk::binding(18, 1)]] SamplerState caustic_sampler : register(s18, space1);

[shader("vertex")]
float4 receiver_vertex(uint i : SV_VertexID) : SV_Position {
    let p=wp_array_e1a1b28256(float2(-1.0,-1.0),float2(3.0,-1.0),float2(-1.0,3.0));
    return float4(p[i],0.0,1.0);
}
bool in_water(float3 world) {
    if (!jka_water_contains(world.xz)) { return false; }
    let native=world*receiver.plane.z+float3(0.0,receiver.plane.x,0.0);
    for(var i=0u;i<uint(receiver.plane.y);i+=1u) {
        if (all(native>=receiver.minimum[i].xyz-float3(0.75)) &&
           all(native<=receiver.maximum[i].xyz+float3(0.75))) {
            return abs(receiver.maximum[i].y-receiver.plane.x)<=0.75;
        }
    }
    
    let bounds=jka_boundary.bounds;
    return jka_boundary.counts.y>0u && native.y<receiver.plane.x &&
        (any(native.xz<bounds.xy)||any(native.xz>bounds.zw));
}
float caustic_gain(float3 world, float depth) {
    
    let level=clamp(log(max(depth,2.0)/2.0)/log(2.5),0.0,3.0);
    let lo=int(floor(level));let hi=min(lo+1,3);
    let a=wp_sample_level(caustic_field, caustic_sampler, world.xz/(32.0*exp2(float(lo))), lo, 0.0).r;
    let b=wp_sample_level(caustic_field, caustic_sampler, world.xz/(32.0*exp2(float(hi))), hi, 0.0).r;
    return lerp(a, b, frac(level));
}
[shader("fragment")]
[[vk::location(0)]] float4 receiver_fragment(float4 pixel : SV_Position) : SV_Target0 {
    let p=int2(pixel.xy);
    let depth=wp_load(scene_depth, p, 0);
    let uv=pixel.xy*camera.viewport.zw;
    let clip=mul(float4(uv.x*2.0-1.0,1.0-uv.y*2.0,depth,1.0), camera.inverse_view_projection);
    var world=clip.xyz/clip.w;
    let across=world.xz-camera.position.xz;
    world.y+=camera.curvature*dot(across,across);
    
    let dx=ddx(world);let dy=ddy(world);
    if (depth<=0.0 || receiver.sun.w<=0.0 || !in_water(world)) { discard; }
    let below=max(height_at(world.xz)-world.y,0.0);
    if (below<=0.02) {discard;}
    let n=cross(dx,dy);let nlength=length(n);
    if (nlength<1e-7) {discard;}
    let normal=n/nlength;
    let sun=normalize(receiver.sun.xyz);
    let daylight=smoothstep(0.02,0.15,sun.y)*clamp(receiver.light.w/5.0,0.0,1.0);
    let pixel_span=max(length(dx),length(dy));
    let expected=max(distance(world,camera.position)*4.0/min(camera.viewport.x,camera.viewport.y),0.01);
    let edge=1.0-smoothstep(expected*4.0,expected*12.0,pixel_span);
    let down=exp(-diffuse_attenuation(receiver.absorption.rgb)*below/max(sun.y,0.2));
    
    let direct=down*(daylight*abs(dot(normal,sun))*receiver.sun.w*receiver.plane.w*edge);
    let multiplier=max(float3(0.05),1.0+(caustic_gain(world,below)-1.0)*direct);
    let color=wp_load(scene_color, p, 0);
    return float4(color.rgb*multiplier,color.a);
}

func wp_array_e1a1b28256(a0: float2, a1: float2, a2: float2) -> float2[3] { var a: float2[3] = {a0, a1, a2}; return a; }
