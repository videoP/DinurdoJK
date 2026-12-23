// MF_TextureAdvection Custom 5 and WaterAdvanced.ush selected three-phase path.
// Copyright Epic Games, Inc. All Rights Reserved. wave-advection-reference.json.

static const float RIVER_PI = 3.1415926535897932;

static const float RIVER_TWO_PI = 2.0*RIVER_PI;

struct RiverAdvection {
    float4 brackets;
    float4 wave;
};

RiverAdvection djk_make_RiverAdvection(float4 v_brackets, float4 v_wave) { RiverAdvection r = (RiverAdvection)0; r.brackets = v_brackets; r.wave = v_wave; return r; }

// brackets: angle degrees, magnitude delta, pulse length, texture scale
// wave: speed, vertex mip bias, unused, unused
struct RiverWavePlan {
    float2 velocities[4];
    float angle_blend;
    float magnitude_blend;
    float3 times;
    float3 weights;
    float3 cycles;
    float3 offsets;
};

float river_pseudo_random(float cycle) {
    let pos=frac(float2(cycle,0.0)/128.0)*128.0+float2(-64.340622,-72.465622);
    return frac(dot(pos.xyx*pos.xyy,float3(20.390625,60.703125,2.4281209)));
}

RiverWavePlan river_wave_plan(float2 velocity, float3 normal, float time, RiverAdvection s) {
    let scaled=float3(velocity*s.wave.x,0.0);
    let projected=(scaled-dot(scaled,normal)*normal).xy;
    float2 d0 = (float2)0;float2 d1 = (float2)0;var angle_alpha=0.0;
    if (s.brackets.x>1e-5) {
        let delta=s.brackets.x*RIVER_PI/180.0;
        var angle=atan2(projected.y,projected.x);
        if (angle<0.0) {angle+=2.0*RIVER_PI;}
        let fractional=angle%delta;let angle0=angle-fractional;
        d0=float2(cos(angle0),sin(angle0));let c=cos(delta);let sn=sin(delta);
        d1=float2(d0.x*c-d0.y*sn,d0.x*sn+d0.y*c);
        angle_alpha=fractional/delta;
    } else {d0=normalize(projected);d1=d0;}
    let magnitude=length(projected);var m0=magnitude;var m1=magnitude;var magnitude_alpha=0.0;
    if (s.brackets.y>1e-5) {
        let fractional=magnitude%s.brackets.y;m0=magnitude-fractional;m1=m0+s.brackets.y;magnitude_alpha=fractional/s.brackets.y;
    }
    RiverWavePlan p = (RiverWavePlan)0;p.velocities[0]=d0*m0;p.velocities[1]=d0*m1;p.velocities[2]=d1*m0;p.velocities[3]=d1*m1;
    p.angle_blend=angle_alpha;p.magnitude_blend=magnitude_alpha;
    let phase=time+s.brackets.z*float3(0.0,1.0,2.0)/3.0;
    p.times=phase%float3(s.brackets.z);p.cycles=floor(phase/s.brackets.z);
    let timescale=RIVER_TWO_PI/s.brackets.z;
    p.weights=(float3(0.5)-0.5*cos(timescale*time+float3(0.0,1.0,2.0)*RIVER_TWO_PI/3.0))/1.5;
    p.offsets=float3(river_pseudo_random(p.cycles.x),river_pseudo_random(p.cycles.y),river_pseudo_random(p.cycles.z))*1024.0;
    return p;
}

float2 river_wave_uv(RiverWavePlan p, float2 position, float scale, uint bracket, uint phase) {
    return ((position-p.velocities[bracket]*p.times[phase])+p.offsets[phase])*scale;
}

float4 river_wave_sample_bracket(Texture2D<float4> tex, SamplerState tex_sampler, RiverWavePlan p, float2 position, float scale, float3 mips, uint i) {
    let a=textureSampleLevel(tex,tex_sampler,river_wave_uv(p,position,scale,i,0u),mips.x);
    let b=textureSampleLevel(tex,tex_sampler,river_wave_uv(p,position,scale,i,1u),mips.y);
    let c=textureSampleLevel(tex,tex_sampler,river_wave_uv(p,position,scale,i,2u),mips.z);
    return a*p.weights.x+b*p.weights.y+c*p.weights.z;
}

float4 river_wave_sample(Texture2D<float4> tex, SamplerState tex_sampler, RiverWavePlan p, float2 position, float scale, float3 mips) {
    let a=river_wave_sample_bracket(tex,tex_sampler,p,position,scale,mips,0u);
    if (p.magnitude_blend == 0.0) {
        if (p.angle_blend == 0.0 || all(p.velocities[0] == p.velocities[2])) { return a; }
        let c=river_wave_sample_bracket(tex,tex_sampler,p,position,scale,mips,2u);
        return lerp(a,c,p.angle_blend);
    }
    let b=river_wave_sample_bracket(tex,tex_sampler,p,position,scale,mips,1u);
    let low=lerp(a,b,p.magnitude_blend);
    if (p.angle_blend == 0.0) { return low; }
    let c=river_wave_sample_bracket(tex,tex_sampler,p,position,scale,mips,2u);
    let d=river_wave_sample_bracket(tex,tex_sampler,p,position,scale,mips,3u);
    return lerp(low,lerp(c,d,p.magnitude_blend),p.angle_blend);
}

float4 river_wave_vertex(Texture2D<float4> tex, SamplerState tex_sampler, float2 position, float2 velocity, float3 normal, float time, RiverAdvection s) {
    let p=river_wave_plan(velocity,normal,time,s);
    return river_wave_sample(tex,tex_sampler,p,position,s.brackets.w,float3(s.wave.y));
}

float river_wave_mip(float2 dx, float2 dy, float2 dimensions) {
    let a=dx*dimensions;let b=dy*dimensions;
    return 0.5*log2(max(max(dot(a,a),dot(b,b)),1e-8));
}

struct RiverWaveHeight {
    float4 attenuation;
    float4 camera;
};

RiverWaveHeight djk_make_RiverWaveHeight(float4 v_attenuation, float4 v_camera) { RiverWaveHeight r = (RiverWaveHeight)0; r.attenuation = v_attenuation; r.camera = v_camera; return r; }

// attenuation: low velocity scale, min/max speed, power
// camera: height multiplier, camera falloff, unused, unused
float river_advected_height(float alpha, float magnitude, float distance, RiverWaveHeight s) {
    let a=lerp(1.0,smoothstep(s.attenuation.y,s.attenuation.z,magnitude),1.0-clamp(s.attenuation.x,0.0,1.0));
    var power=0.0;if (a>2.980233e-8) {power=pow(a,s.attenuation.w);}
    return (alpha*(power*s.camera.x))*smoothstep(s.camera.y,s.camera.y+50.0,distance);
}

// Non-Unreal rendering-only A/B. After a wave texture covers multiple texels
// per screen pixel, it is too finely sampled to justify the four bracket
// combinations. Preserve the three native pulse phases (and their fade) but
// sample only the dominant angle/magnitude bracket: 3 fetches rather than 12.
// All fragment derivatives are taken before any conditional texture sampling.
// Mode 0 selects the original native 12-sample function body and mip range.
// lod: x mode, y mip cutoff (r_riverMaterialLODCutoff; mip includes the bias).
float4 river_wave_fragment_lod(Texture2D<float4> tex, SamplerState tex_sampler, float2 position, float2 velocity, float3 normal, float time, RiverAdvection s, float2 lod) {
    let p=river_wave_plan(velocity,normal,time,s);
    let uv0=(position-velocity*p.times.x)*s.brackets.w;
    let uv1=(position-velocity*p.times.y)*s.brackets.w;
    let uv2=(position-velocity*p.times.z)*s.brackets.w;
    let dims=float2(textureDimensions(tex,0));
    let max_mip=float(textureNumLevels(tex));
    let mips=clamp(float3(
    river_wave_mip(ddx(uv0),ddy(uv0),dims),
    river_wave_mip(ddx(uv1),ddy(uv1),dims),
    river_wave_mip(ddx(uv2),ddy(uv2),dims)) + s.wave.y,
    float3(0.0),float3(max_mip));



    if (lod.x < 0.5 || max(max(mips.x,mips.y),mips.z) < lod.y) {
        return river_wave_sample(tex,tex_sampler,p,position,s.brackets.w,mips);
    }
    let bracket=djk_select(0u,2u,p.angle_blend>=0.5)+djk_select(0u,1u,p.magnitude_blend>=0.5);
    let a=textureSampleLevel(tex,tex_sampler,river_wave_uv(p,position,s.brackets.w,bracket,0u),mips.x);
    let b=textureSampleLevel(tex,tex_sampler,river_wave_uv(p,position,s.brackets.w,bracket,1u),mips.y);
    let c=textureSampleLevel(tex,tex_sampler,river_wave_uv(p,position,s.brackets.w,bracket,2u),mips.z);
    return a*p.weights.x+b*p.weights.y+c*p.weights.z;
}
