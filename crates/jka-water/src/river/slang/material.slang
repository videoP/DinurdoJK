// Native live-grid material-function boundaries. Full water shading and the
// upstream MF_TextureAdvection wave height are separate ports. No fallback.
// Copyright Epic Games, Inc. All Rights Reserved. presentation-reference.json.

float4 river_zero_load(Texture2D<float4> tex, int2 cell) {
    if (any(cell<int2(0)) || any(cell>=int2(textureDimensions(tex,0)))) { return float4(0.0); }
    return textureLoad(tex,cell,0);
}

float4 river_live_field(Texture2D<float4> tex, float2 uv) {
    let position=uv*float2(textureDimensions(tex,0))-float2(0.5);
    let cell=int2(floor(position)); let fraction=position-float2(cell);
    let a=river_zero_load(tex,cell); let b=river_zero_load(tex,cell+int2(1,0));
    let c=river_zero_load(tex,cell+int2(0,1)); let d=river_zero_load(tex,cell+int2(1,1));
    return lerp(lerp(a,b,fraction.x),lerp(c,d,fraction.x),fraction.y);
}

struct RiverMotion {
    float4 attenuation;
    float4 velocity;
};

RiverMotion djk_make_RiverMotion(float4 v_attenuation, float4 v_velocity) { RiverMotion r = (RiverMotion)0; r.attenuation = v_attenuation; r.velocity = v_velocity; return r; }

// Evaluate separately with the current/previous phase's upstream inputs. Time
// in the native advection graph changes to PrevFrameGameTime in previous WPO.
float3 river_grid_displacement(float4 fluid, float3 normal, float advected_height, float3 incoming, float3 local_z_to_world, RiverMotion motion, bool previous_frame) {
    let current=local_z_to_world*(advected_height+fluid.x);
    if (!previous_frame) { return incoming+current; }
    let magnitude=length(fluid.zw);
    let attenuation=lerp(1.0,smoothstep(motion.attenuation.y,motion.attenuation.z,magnitude),1.0-clamp(motion.attenuation.x,0.0,1.0))*motion.attenuation.w;
    let velocity=(((float3(fluid.zw,0.0)*motion.velocity.z)*motion.velocity.x)*clamp(attenuation,0.0,1.0))*motion.velocity.y;
    let projected=velocity-dot(velocity,normal)*normal;
    return incoming+(current-projected);
}
