// Cached Grid2D_SW_River stages 4 (Init Foam) and 16 (Foam), FoamGrid dispatch.
// Copyright Epic Games, Inc. All Rights Reserved. See foam_field.rs.
// FoamGrid is the native half grid; its R attribute lives in RGBA16f here.
// The stage-16 output is also FoamRT (same cells, same half value).

struct RiverFoamField {
    float4x4 unit_to_world;
    float4 seed;
    float4 noise;
    float4 grid;
    float4 sim;
    float4 frame;
    float4 emission;
};

[[vk::binding(0, 0)]] ConstantBuffer<RiverFoamField> foam : register(b0, space0);

[[vk::binding(1, 0)]] Texture2DArray<float4> water : register(t1, space0);

[[vk::binding(2, 0)]] Texture2D<float4> normal_grid : register(t2, space0);

[[vk::binding(3, 0)]] Texture2D<float4> foam_previous : register(t3, space0);

[[vk::binding(4, 0)]] [[vk::image_format("rgba16f")]] RWTexture2D<float4> foam_output : register(u4, space0);

[[vk::binding(5, 0)]] SamplerState grid_sampler : register(s5, space0);

[shader("compute")]
[numthreads(8, 8, 1)]
void init_foam(uint3 id : SV_DispatchThreadID) {
    if (any(id.xy>=textureDimensions(foam_output))) {return;}
    textureStore(foam_output,id.xy,float4(0.0));
}

float2 river_foam_velocity(float2 unit) {
    return float2(textureSampleLevel(water,grid_sampler,unit,2,0.0).x,textureSampleLevel(water,grid_sampler,unit,3,0.0).x);
}

// Grid2D_Secondary_EmissionPoints001 with SampleFromGrid. The velocity
// 800..1000 and depth-difference criteria have constant zero multipliers;
// under D3D semantics both are exactly zero inside a max of non-negative
// criteria, so their samples are omitted. foam_field.rs keeps the full graph.
float river_foam_emit(float2 unit) {
    let udx=float2(1.0/foam.sim.x,1.0/foam.sim.y);
    let valid=2.0*udx.x;
    if (!(unit.x>valid&&unit.x<1.0-valid&&unit.y>valid&&unit.y<1.0-valid)) {return 0.0;}
    let depth=textureSampleLevel(water,grid_sampler,unit,1,0.0).x;
    if (!(depth>1e-5)) {return 0.0;}
    let vx_1=river_foam_velocity(unit+float2(0.0,1.0)*udx).x;
    let vx_m1=river_foam_velocity(unit+float2(0.0,-1.0)*udx).x;
    let vy_1=river_foam_velocity(unit+float2(1.0,0.0)*udx).y;
    let vy_m1=river_foam_velocity(unit+float2(-1.0,0.0)*udx).y;
    let curl=abs(((vx_1-vx_m1)-(vy_1-vy_m1))/(2.0*foam.sim.z));
    let velocity=float2(0.5*(vx_1+vx_m1),0.5*(vy_1+vy_m1));
    let n=textureSampleLevel(normal_grid,grid_sampler,unit,0.0).xyz;
    let right=textureSampleLevel(normal_grid,grid_sampler,unit+float2(1.0,0.0)*udx,0.0).xyz;
    let up=textureSampleLevel(normal_grid,grid_sampler,unit+float2(0.0,1.0)*udx,0.0).xyz;
    let curvature=abs(((1.0-dot(n,right))+(1.0-dot(n,up)))*0.5);
    let speed=length(velocity);
    let strongest=max(river_foam_criterion(curl,1.0,3.0,1.0),river_foam_criterion(curvature,0.002,0.05,5.0));


    var depth_gate=1.0;
    if (foam.emission.y>foam.emission.x) {
        depth_gate=river_foam_criterion(depth,foam.emission.x,foam.emission.y,1.0);
    }
    let amount=1.0*strongest*depth_gate*river_foam_criterion(speed,50.0,200.0,1.0);
    return clamp(amount,0.0,1.0);
}

[shader("compute")]
[numthreads(8, 8, 1)]
void foam_stage(uint3 id : SV_DispatchThreadID) {
    if (any(id.xy>=textureDimensions(foam_output))) {return;}
    river_foam_cell(id.xy);
}

// One FoamGrid cell of stage 16 (also called by jka-river's block-culled entry).
void river_foam_cell(uint2 cell) {
    let id=uint3(cell,0u);
    let unit=(float2(id.xy)+0.5)*foam.grid.yz;

    let world=(mul(float4(unit,0.0,1.0), foam.unit_to_world)).xyz;
    let xyz=world*foam.noise.x+foam.noise.y*foam.frame.y;
    let noise=(river_foam_curl(xyz,foam.seed.xyz)*foam.seed.w).xy;
    let velocity=river_foam_velocity(unit)+noise;
    let scale=foam.noise.z*foam.frame.x/foam.grid.x;
    let sample_unit=(float2(id.xy)-scale*velocity+0.5)*foam.grid.yz;
    let advected=textureSampleLevel(foam_previous,grid_sampler,sample_unit,0.0).x;
    let total=advected+river_foam_emit(unit);

    let value=clamp(total/(foam.frame.x*foam.noise.w+1.0)-0.0*foam.frame.x,0.0,1e9);
    textureStore(foam_output,id.xy,float4(value,0.0,0.0,0.0));
}
