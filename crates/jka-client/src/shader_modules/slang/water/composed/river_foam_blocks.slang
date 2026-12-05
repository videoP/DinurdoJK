// WP04 source candidate, offline assembled before translation.
// 
#include "../translated/wp04_compat.slang"



uint3 river_foam_rand3d_pcg16(int3 p) {
    var v=asuint(p)*1664525u+1013904223u;
    v.x+=v.y*v.z;v.y+=v.z*v.x;v.z+=v.x*v.y;
    v.x+=v.y*v.z;v.y+=v.z*v.x;v.z+=v.x*v.y;
    return v>>uint3(16u);
}
float3 river_foam_gradient(uint r) {
    
    return float3(uint3(r)&uint3(0x8000u,0x4000u,0x2000u))*float3(1.0/16384.0,1.0/8192.0,1.0/4096.0)-1.0;
}

float4[3] river_foam_jacobian_simplex(float3 v) {
    let tet=floor(v+v.x/3.0+v.y/3.0+v.z/3.0);
    let base=tet-tet.x/6.0-tet.y/6.0-tet.z/6.0;
    let f=v-base;
    let g=step(f.yzx,f.xyz);let h=1.0-g.zxy;
    let a1=min(g,h)-1.0/6.0;let a2=max(g,h)-1.0/3.0;
    var corners=wp_array_cfdd4dbe90(base,base+a1,base+a2,base+0.5);
    var fv: float3[4] = (float3[4])0;var gvec: float3[4][3] = (float3[4][3])0;var grad: float4[3] = (float4[3])0;
    for(var c=0u;c<4u;c++) {
        fv[c]=v-corners[c];
        let r=river_foam_rand3d_pcg16(int3(floor(6.0*corners[c]+0.5)));
        for(var a=0u;a<3u;a++) {gvec[a][c]=river_foam_gradient(r[a]);grad[a][c]=dot(gvec[a][c],fv[c]);}
    }
    let scale=1024.0/375.0;
    let s=saturate(2.0*float4(dot(fv[0],fv[0]),dot(fv[1],fv[1]),dot(fv[2],fv[2]),dot(fv[3],fv[3])));
    let sv=1.0*scale+s*(-3.0*scale+s*(3.0*scale-s*scale));
    let ds=-12.0*scale+s*(24.0*scale-s*12.0*scale);
    var j: float4[3] = (float4[3])0;
    for(var a=0u;a<3u;a++) {
        
        var blended=float3(0.0);var derivative=float3(0.0);
        for(var c=0u;c<4u;c++) {blended+=sv[c]*gvec[a][c];derivative+=(ds[c]*fv[c])*grad[a][c];}
        j[a]=float4(blended+derivative,dot(sv,grad[a]));
    }
    return j;
}
float3 river_foam_curl(float3 xyz, float3 offset_from_seed) {
    let j=river_foam_jacobian_simplex(xyz+offset_from_seed);
    return float3(j[1][2]-j[2][1],j[2][0]-j[0][2],j[0][1]-j[1][0]);
}

float river_foam_criterion(float value, float low, float high, float multiplier) {
    return smoothstep(low,high,value)*multiplier;
}





struct RiverFoamField {
    float4x4 unit_to_world;
    float4 seed;
    float4 noise;
    float4 grid;
    float4 sim;
    float4 frame;
    float4 emission;
};[[vk::binding(0, 0)]] ConstantBuffer<RiverFoamField> foam : register(b0, space0);
[[vk::binding(1, 0)]] Texture2DArray<float4> water : register(t1, space0); 
[[vk::binding(2, 0)]] Texture2D<float4> normal_grid : register(t2, space0); 
[[vk::binding(3, 0)]] Texture2D<float4> foam_previous : register(t3, space0);
[[vk::binding(4, 0)]] [vk::image_format("rgba16f")] RWTexture2D<float4> foam_output : register(u4, space0);
[[vk::binding(5, 0)]] SamplerState grid_sampler : register(s5, space0); 

[shader("compute")]
[numthreads(8, 8, 1)]
void init_foam(uint3 id : SV_DispatchThreadID) {
    if (any(id.xy>=wp_dims(foam_output))) {return;}
    wp_store(foam_output, id.xy, float4(0.0));
}

float2 river_foam_velocity(float2 unit) {
    return float2(wp_sample_level(water, grid_sampler, unit, 2, 0.0).x,wp_sample_level(water, grid_sampler, unit, 3, 0.0).x);
}





float river_foam_emit(float2 unit) {
    let udx=float2(1.0/foam.sim.x,1.0/foam.sim.y);
    let valid=2.0*udx.x;
    if (!(unit.x>valid&&unit.x<1.0-valid&&unit.y>valid&&unit.y<1.0-valid)) {return 0.0;}
    let depth=wp_sample_level(water, grid_sampler, unit, 1, 0.0).x;
    if (!(depth>1e-5)) {return 0.0;}
    let vx_1=river_foam_velocity(unit+float2(0.0,1.0)*udx).x;
    let vx_m1=river_foam_velocity(unit+float2(0.0,-1.0)*udx).x;
    let vy_1=river_foam_velocity(unit+float2(1.0,0.0)*udx).y;
    let vy_m1=river_foam_velocity(unit+float2(-1.0,0.0)*udx).y;
    let curl=abs(((vx_1-vx_m1)-(vy_1-vy_m1))/(2.0*foam.sim.z));
    let velocity=float2(0.5*(vx_1+vx_m1),0.5*(vy_1+vy_m1));
    let n=wp_sample_level(normal_grid, grid_sampler, unit, 0.0).xyz;
    let right=wp_sample_level(normal_grid, grid_sampler, unit+float2(1.0,0.0)*udx, 0.0).xyz;
    let up=wp_sample_level(normal_grid, grid_sampler, unit+float2(0.0,1.0)*udx, 0.0).xyz;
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
    if (any(id.xy>=wp_dims(foam_output))) {return;}
    river_foam_cell(id.xy);
}


void river_foam_cell(uint2 cell) {
    let id=uint3(cell,0u);
    let unit=(float2(id.xy)+0.5)*foam.grid.yz;
    
    let world=(mul(float4(unit,0.0,1.0), foam.unit_to_world)).xyz;
    let xyz=world*foam.noise.x+foam.noise.y*foam.frame.y;
    let noise=(river_foam_curl(xyz,foam.seed.xyz)*foam.seed.w).xy;
    let velocity=river_foam_velocity(unit)+noise;
    let scale=foam.noise.z*foam.frame.x/foam.grid.x;
    let sample_unit=(float2(id.xy)-scale*velocity+0.5)*foam.grid.yz;
    let advected=wp_sample_level(foam_previous, grid_sampler, sample_unit, 0.0).x;
    let total=advected+river_foam_emit(unit);
    
    let value=clamp(total/(foam.frame.x*foam.noise.w+1.0)-0.0*foam.frame.x,0.0,1e9);
    wp_store(foam_output, id.xy, float4(value,0.0,0.0,0.0));
}


[[vk::binding(6, 0)]] ConstantBuffer<uint4> foam_blocks : register(b6, space0); 
[[vk::binding(7, 0)]] StructuredBuffer<uint> foam_block_flags : register(t7, space0);
[shader("compute")]
[numthreads(8, 8, 1)]
void foam_stage_blocks(uint3 id : SV_DispatchThreadID) {
    if (any(id.xy >= wp_dims(foam_output))) { return; }
    let block = int2(id.xy / 16u);
    let grid = int2(foam_blocks.xy);
    var live = false;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let b = block + int2(x, y);
            if (all(b >= int2(0)) && all(b < grid) && foam_block_flags[b.y * grid.x + b.x] != 0u) {
                live = true;
            }
        }
    }
    if (!live) {
        wp_store(foam_output, id.xy, float4(0.0));
        return;
    }
    river_foam_cell(id.xy);
}

func wp_array_cfdd4dbe90(a0: float3, a1: float3, a2: float3, a3: float3) -> float3[4] { var a: float3[4] = {a0, a1, a2, a3}; return a; }
