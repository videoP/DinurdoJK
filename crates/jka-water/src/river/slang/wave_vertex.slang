// Selected live-grid WPO graph, with native wave advection connected.
// Requires material.wgsl and wave_advection.wgsl. No optical water substitute.
// Copyright Epic Games, Inc. All Rights Reserved.

float3 river_live_grid_wpo(Texture2D<float4> fluid_tex, Texture2D<float4> normal_tex, SamplerState normal_sampler, Texture2D<float4> detail_tex, SamplerState detail_sampler, float2 uv, float2 world_xy, float camera_distance, float time, float3 incoming, float3 local_z_to_world, RiverMotion motion, RiverAdvection advection, RiverWaveHeight height, bool previous_frame) {
    let fluid=river_live_field(fluid_tex,uv);
    let normal=textureSampleLevel(normal_tex,normal_sampler,uv,0.0).xyz;
    let detail=river_wave_vertex(detail_tex,detail_sampler,world_xy,fluid.zw,normal,time,advection);
    let wave_height=river_advected_height(detail.a,length(fluid.zw),camera_distance,height);
    return river_grid_displacement(fluid,normal,wave_height,incoming,local_z_to_world,motion,previous_frame);
}
