// WP04 source candidate, offline assembled before translation.
// Actual runtime river material and spray library composition; constants extracted from source defaults
#include "../translated/wp04_compat.slang"

















struct wp_naval_sky_environment_SkyEnvironment {
    float2 texel_size;
    float max_mip;
    float generation;
    float3 light_direction;
    float light_intensity;
    float3 light_color;
    float night;
    float3 sun_direction;
    float moon_phase;
    float3 moon_direction;
    float moon_illumination;
};static const float wp_naval_sky_environment_PI = 3.141592653589793;


static const float wp_naval_sky_environment_CUBEUV_R0 = 1.0;
static const float wp_naval_sky_environment_CUBEUV_M0 = -2.0;
static const float wp_naval_sky_environment_CUBEUV_R1 = 0.8;
static const float wp_naval_sky_environment_CUBEUV_M1 = -1.0;
static const float wp_naval_sky_environment_CUBEUV_R4 = 0.4;
static const float wp_naval_sky_environment_CUBEUV_M4 = 2.0;
static const float wp_naval_sky_environment_CUBEUV_R5 = 0.305;
static const float wp_naval_sky_environment_CUBEUV_M5 = 3.0;
static const float wp_naval_sky_environment_CUBEUV_R6 = 0.21;
static const float wp_naval_sky_environment_CUBEUV_M6 = 4.0;
static const float wp_naval_sky_environment_CUBEUV_MIN_MIP_LEVEL = 4.0;
static const float wp_naval_sky_environment_CUBEUV_MIN_TILE_SIZE = 16.0;


float wp_naval_sky_environment_cube_uv_face(float3 direction) {
    let a = abs(direction);
    if (a.x > a.z) {
        if (a.x > a.y) {
            return select(direction.x > 0.0, 0.0, 3.0);
        }
        return select(direction.y > 0.0, 1.0, 4.0);
    }
    if (a.z > a.y) {
        return select(direction.z > 0.0, 2.0, 5.0);
    }
    return select(direction.y > 0.0, 1.0, 4.0);
}


float2 wp_naval_sky_environment_cube_uv_face_uv(float3 direction, float face) {
    var uv: float2 = (float2)0;
    if (face == 0.0) {
        uv = float2(direction.z, direction.y) / abs(direction.x);
    } else if (face == 1.0) {
        uv = float2(-direction.x, -direction.z) / abs(direction.y);
    } else if (face == 2.0) {
        uv = float2(-direction.x, direction.y) / abs(direction.z);
    } else if (face == 3.0) {
        uv = float2(-direction.z, direction.y) / abs(direction.x);
    } else if (face == 4.0) {
        uv = float2(-direction.x, direction.z) / abs(direction.y);
    } else {
        uv = float2(direction.x, direction.y) / abs(direction.z);
    }
    return 0.5 * (uv + 1.0);
}



float3 wp_naval_sky_environment_cube_uv_direction(float2 uv_in, float face) {
    let uv = uv_in * 2.0 - 1.0;
    if (face == 0.0) {
        return float3(1.0, uv.y, uv.x);
    } else if (face == 1.0) {
        return float3(-uv.x, 1.0, -uv.y);
    } else if (face == 2.0) {
        return float3(-uv.x, uv.y, 1.0);
    } else if (face == 3.0) {
        return float3(-1.0, uv.y, -uv.x);
    } else if (face == 4.0) {
        return float3(-uv.x, -1.0, uv.y);
    }
    return float3(uv.x, uv.y, -1.0);
}



float wp_naval_sky_environment_cube_uv_roughness_to_mip(float roughness) {
    if (roughness >= wp_naval_sky_environment_CUBEUV_R1) {
        return (wp_naval_sky_environment_CUBEUV_R0 - roughness) * (wp_naval_sky_environment_CUBEUV_M1 - wp_naval_sky_environment_CUBEUV_M0) / (wp_naval_sky_environment_CUBEUV_R0 - wp_naval_sky_environment_CUBEUV_R1) + wp_naval_sky_environment_CUBEUV_M0;
    } else if (roughness >= wp_naval_sky_environment_CUBEUV_R4) {
        return (wp_naval_sky_environment_CUBEUV_R1 - roughness) * (wp_naval_sky_environment_CUBEUV_M4 - wp_naval_sky_environment_CUBEUV_M1) / (wp_naval_sky_environment_CUBEUV_R1 - wp_naval_sky_environment_CUBEUV_R4) + wp_naval_sky_environment_CUBEUV_M1;
    } else if (roughness >= wp_naval_sky_environment_CUBEUV_R5) {
        return (wp_naval_sky_environment_CUBEUV_R4 - roughness) * (wp_naval_sky_environment_CUBEUV_M5 - wp_naval_sky_environment_CUBEUV_M4) / (wp_naval_sky_environment_CUBEUV_R4 - wp_naval_sky_environment_CUBEUV_R5) + wp_naval_sky_environment_CUBEUV_M4;
    } else if (roughness >= wp_naval_sky_environment_CUBEUV_R6) {
        return (wp_naval_sky_environment_CUBEUV_R5 - roughness) * (wp_naval_sky_environment_CUBEUV_M6 - wp_naval_sky_environment_CUBEUV_M5) / (wp_naval_sky_environment_CUBEUV_R5 - wp_naval_sky_environment_CUBEUV_R6) + wp_naval_sky_environment_CUBEUV_M5;
    }
    return -2.0 * log2(1.16 * roughness);
}


float2 wp_naval_sky_environment_cube_uv_texel(float3 direction, float mip_int_in, float max_mip) {
    var face = wp_naval_sky_environment_cube_uv_face(direction);
    let filter_int = max(wp_naval_sky_environment_CUBEUV_MIN_MIP_LEVEL - mip_int_in, 0.0);
    let mip_int = max(mip_int_in, wp_naval_sky_environment_CUBEUV_MIN_MIP_LEVEL);
    let face_size = exp2(mip_int);
    var uv = wp_naval_sky_environment_cube_uv_face_uv(direction, face) * (face_size - 2.0) + 1.0;
    if (face > 2.0) {
        uv.y += face_size;
        face -= 3.0;
    }
    uv.x += face * face_size;
    uv.x += filter_int * 3.0 * wp_naval_sky_environment_CUBEUV_MIN_TILE_SIZE;
    uv.y += 4.0 * (exp2(max_mip) - face_size);
    return uv;
}


float3 wp_naval_sky_environment_cube_uv_bilinear(Texture2D<float4> atlas, SamplerState atlas_sampler, float2 texel_size, float max_mip, float3 direction, float mip_int) {
    return wp_naval_sky_environment_cube_uv_bilinear_rgba(atlas, atlas_sampler, texel_size, max_mip, direction, mip_int).rgb;
}



float4 wp_naval_sky_environment_cube_uv_bilinear_rgba(Texture2D<float4> atlas, SamplerState atlas_sampler, float2 texel_size, float max_mip, float3 direction, float mip_int) {
    let uv = wp_naval_sky_environment_cube_uv_texel(direction, mip_int, max_mip) * texel_size;
    return wp_sample_level(atlas, atlas_sampler, uv, 0.0);
}




float3 wp_naval_sky_environment_env_radiance(Texture2D<float4> atlas, SamplerState atlas_sampler, wp_naval_sky_environment_SkyEnvironment env, float3 direction, float roughness) {
    return wp_naval_sky_environment_env_radiance_and_clear(atlas, atlas_sampler, env, direction, roughness).rgb;
}



float4 wp_naval_sky_environment_env_radiance_and_clear(Texture2D<float4> atlas, SamplerState atlas_sampler, wp_naval_sky_environment_SkyEnvironment env, float3 direction, float roughness) {
    let mip = clamp(wp_naval_sky_environment_cube_uv_roughness_to_mip(roughness), wp_naval_sky_environment_CUBEUV_M0, env.max_mip);
    let mip_f = frac(mip);
    let mip_int = floor(mip);
    let color0 = wp_naval_sky_environment_cube_uv_bilinear_rgba(atlas, atlas_sampler, env.texel_size, env.max_mip, direction, mip_int);
    if (mip_f == 0.0) {
        return color0;
    }
    let color1 = wp_naval_sky_environment_cube_uv_bilinear_rgba(atlas, atlas_sampler, env.texel_size, env.max_mip, direction, mip_int + 1.0);
    return lerp(color0, color1, mip_f);
}




float3 wp_naval_sky_environment_env_irradiance(Texture2D<float4> atlas, SamplerState atlas_sampler, wp_naval_sky_environment_SkyEnvironment env, float3 normal) {
    return wp_naval_sky_environment_env_radiance(atlas, atlas_sampler, env, normal, 1.0) * wp_naval_sky_environment_PI;
}




float3 wp_naval_sky_environment_env_reflection_direction(float3 normal, float3 view, float roughness) {
    let mirror = reflect(-view, normal);
    let r2 = roughness * roughness;
    return normalize(lerp(mirror, normal, r2 * r2));
}







float4 river_zero_load(Texture2D<float4> tex, int2 cell) {
    if (any(cell<int2(0)) || any(cell>=int2(wp_dims(tex, 0)))) { return float4(0.0); }
    return wp_load(tex, cell, 0);
}
float4 river_live_field(Texture2D<float4> tex, float2 uv) {
    let position=uv*float2(wp_dims(tex, 0))-float2(0.5);
    let cell=int2(floor(position)); let fraction=position-float2(cell);
    let a=river_zero_load(tex,cell); let b=river_zero_load(tex,cell+int2(1,0));
    let c=river_zero_load(tex,cell+int2(0,1)); let d=river_zero_load(tex,cell+int2(1,1));
    return lerp(lerp(a, b, fraction.x), lerp(c, d, fraction.x), fraction.y);
}
struct RiverMotion {
    float4 attenuation;
    float4 velocity;
};float3 river_grid_displacement(float4 fluid, float3 normal, float advected_height, float3 incoming, float3 local_z_to_world, RiverMotion motion, bool previous_frame) {
    let current=local_z_to_world*(advected_height+fluid.x);
    if (!previous_frame) { return incoming+current; }
    let magnitude=length(fluid.zw);
    let attenuation=lerp(1.0, smoothstep(motion.attenuation.y,motion.attenuation.z,magnitude), 1.0-clamp(motion.attenuation.x,0.0,1.0))*motion.attenuation.w;
    let velocity=(((float3(fluid.zw,0.0)*motion.velocity.z)*motion.velocity.x)*clamp(attenuation,0.0,1.0))*motion.velocity.y;
    let projected=velocity-dot(velocity,normal)*normal;
    return incoming+(current-projected);
}



static const float RIVER_PI =3.1415926535897932;
static const float RIVER_TWO_PI =2.0*RIVER_PI;
struct RiverAdvection {
    float4 brackets;
    float4 wave;
};struct RiverWavePlan {
    float2 velocities[4];
    float angle_blend;
    float magnitude_blend;
    float3 times;
    float3 weights;
    float3 cycles;
    float3 offsets;
};float river_pseudo_random(float cycle) {
    let pos=frac(float2(cycle,0.0)/128.0)*128.0+float2(-64.340622,-72.465622);
    return frac(dot(pos.xyx*pos.xyy,float3(20.390625,60.703125,2.4281209)));
}
RiverWavePlan river_wave_plan(float2 velocity, float3 normal, float time, RiverAdvection s) {
    let scaled=float3(velocity*s.wave.x,0.0);
    let projected=(scaled-dot(scaled,normal)*normal).xy;
    var d0: float2 = (float2)0;var d1: float2 = (float2)0;var angle_alpha=0.0;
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
    var p: RiverWavePlan = (RiverWavePlan)0;p.velocities=wp_array_070a0c395f(d0*m0,d0*m1,d1*m0,d1*m1);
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
    let a=wp_sample_level(tex, tex_sampler, river_wave_uv(p,position,scale,i,0u), mips.x);
    let b=wp_sample_level(tex, tex_sampler, river_wave_uv(p,position,scale,i,1u), mips.y);
    let c=wp_sample_level(tex, tex_sampler, river_wave_uv(p,position,scale,i,2u), mips.z);
    return a*p.weights.x+b*p.weights.y+c*p.weights.z;
}
float4 river_wave_sample(Texture2D<float4> tex, SamplerState tex_sampler, RiverWavePlan p, float2 position, float scale, float3 mips) {
    
    
    
    let a=river_wave_sample_bracket(tex,tex_sampler,p,position,scale,mips,0u);
    if (p.magnitude_blend == 0.0) {
        if (p.angle_blend == 0.0 || all(p.velocities[0] == p.velocities[2])) { return a; }
        let c=river_wave_sample_bracket(tex,tex_sampler,p,position,scale,mips,2u);
        return lerp(a, c, p.angle_blend);
    }
    let b=river_wave_sample_bracket(tex,tex_sampler,p,position,scale,mips,1u);
    let low=lerp(a, b, p.magnitude_blend);
    if (p.angle_blend == 0.0) { return low; }
    let c=river_wave_sample_bracket(tex,tex_sampler,p,position,scale,mips,2u);
    let d=river_wave_sample_bracket(tex,tex_sampler,p,position,scale,mips,3u);
    return lerp(low, lerp(c, d, p.magnitude_blend), p.angle_blend);
}
float4 river_wave_vertex(Texture2D<float4> tex, SamplerState tex_sampler, float2 position, float2 velocity, float3 normal, float time, RiverAdvection s) {
    let p=river_wave_plan(velocity,normal,time,s);
    return river_wave_sample(tex,tex_sampler,p,position,s.brackets.w,float3(s.wave.y));
}
float river_wave_mip(float2 dx, float2 dy, float2 dimensions) {
    let a=dx*dimensions;let b=dy*dimensions;
    return 0.5*log2(max(max(dot(a,a),dot(b,b)),1e-8));
}


float4 river_wave_fragment(Texture2D<float4> tex, SamplerState tex_sampler, float2 position, float2 velocity, float3 normal, float time, RiverAdvection s) {
    let p=river_wave_plan(velocity,normal,time,s);
    let uv0=(position-velocity*p.times.x)*s.brackets.w;
    let uv1=(position-velocity*p.times.y)*s.brackets.w;
    let uv2=(position-velocity*p.times.z)*s.brackets.w;
    let dims=float2(wp_dims(tex, 0));let levels=float(wp_levels(tex));
    let mips=clamp(float3(river_wave_mip(ddx(uv0),ddy(uv0),dims),river_wave_mip(ddx(uv1),ddy(uv1),dims),river_wave_mip(ddx(uv2),ddy(uv2),dims))+s.wave.y,float3(0.0),float3(levels));
    return river_wave_sample(tex,tex_sampler,p,position,s.brackets.w,mips);
}
struct RiverWaveHeight {
    float4 attenuation;
    float4 camera;
};float river_advected_height(float alpha, float magnitude, float distance, RiverWaveHeight s) {
    let a=lerp(1.0, smoothstep(s.attenuation.y,s.attenuation.z,magnitude), 1.0-clamp(s.attenuation.x,0.0,1.0));
    var power=0.0;if (a>2.980233e-8) {power=pow(a,s.attenuation.w);}
    return (alpha*(power*s.camera.x))*smoothstep(s.camera.y,s.camera.y+50.0,distance);
}








float4 river_wave_fragment_lod(Texture2D<float4> tex, SamplerState tex_sampler, float2 position, float2 velocity, float3 normal, float time, RiverAdvection s, float2 lod) {
    let p=river_wave_plan(velocity,normal,time,s);
    let uv0=(position-velocity*p.times.x)*s.brackets.w;
    let uv1=(position-velocity*p.times.y)*s.brackets.w;
    let uv2=(position-velocity*p.times.z)*s.brackets.w;
    let dims=float2(wp_dims(tex, 0));
    let max_mip=float(wp_levels(tex));
    let mips=clamp(float3(
        river_wave_mip(ddx(uv0),ddy(uv0),dims),
        river_wave_mip(ddx(uv1),ddy(uv1),dims),
        river_wave_mip(ddx(uv2),ddy(uv2),dims)) + s.wave.y,
        float3(0.0),float3(max_mip));
    
    
    
    if (lod.x < 0.5 || max(max(mips.x,mips.y),mips.z) < lod.y) {
        return river_wave_sample(tex,tex_sampler,p,position,s.brackets.w,mips);
    }
    let bracket=select(p.angle_blend>=0.5, 2u, 0u)+select(p.magnitude_blend>=0.5, 1u, 0u);
    let a=wp_sample_level(tex, tex_sampler, river_wave_uv(p,position,s.brackets.w,bracket,0u), mips.x);
    let b=wp_sample_level(tex, tex_sampler, river_wave_uv(p,position,s.brackets.w,bracket,1u), mips.y);
    let c=wp_sample_level(tex, tex_sampler, river_wave_uv(p,position,s.brackets.w,bracket,2u), mips.z);
    return a*p.weights.x+b*p.weights.y+c*p.weights.z;
}




float3 river_live_grid_wpo(Texture2D<float4> fluid_tex, Texture2D<float4> normal_tex, SamplerState normal_sampler, Texture2D<float4> detail_tex, SamplerState detail_sampler, float2 uv, float2 world_xy, float camera_distance, float time, float3 incoming, float3 local_z_to_world, RiverMotion motion, RiverAdvection advection, RiverWaveHeight height, bool previous_frame) {
    let fluid=river_live_field(fluid_tex,uv);
    let normal=wp_sample_level(normal_tex, normal_sampler, uv, 0.0).xyz;
    let detail=river_wave_vertex(detail_tex,detail_sampler,world_xy,fluid.zw,normal,time,advection);
    let wave_height=river_advected_height(detail.a,length(fluid.zw),camera_distance,height);
    return river_grid_displacement(fluid,normal,wave_height,incoming,local_z_to_world,motion,previous_frame);
}





float3 river_blend_normals(float3 n1, float3 n2) {
    let a=1.0/(1.0+n1.z);let b=-n1.x*n1.y*a;
    var b1=float3(1.0-n1.x*n1.x*a,b,-n1.x);
    var b2=float3(b,1.0-n1.y*n1.y*a,-n1.y);
    if (n1.z < -0.9999999) {b1=float3(0.0,-1.0,0.0);b2=float3(-1.0,0.0,0.0);}
    return n2.x*b1+n2.y*b2+n2.z*n1;
}
float3 river_safe_normalize(float3 n) {
    let squared=dot(n,n);
    
    if (abs(squared-1e-6)>1e-5 && squared>=1e-6) {return normalize(n);}
    return float3(0.0,0.0,1.0);
}
float3 river_surface_normal(float3 base, float3 wpo_rgb, float3 detail_rgb, float magnitude, RiverMotion motion, RiverWaveHeight height, float3 foam_normal, float total_foam, float foam_opacity, float opacity_mask) {
    let atten=lerp(1.0, smoothstep(height.attenuation.y,height.attenuation.z,magnitude), 1.0-clamp(height.attenuation.x,0.0,1.0));
    var power=0.0;if (atten>2.980233e-8) {power=pow(atten,height.attenuation.w);}
    let with_wpo=lerp(base, river_blend_normals(base,wpo_rgb), clamp(power*height.camera.x,0.0,1.0));
    let detail_atten=lerp(1.0, smoothstep(motion.attenuation.y,motion.attenuation.z,magnitude), 1.0-clamp(motion.attenuation.x,0.0,1.0))*motion.attenuation.w;
    let with_detail=lerp(with_wpo, river_blend_normals(with_wpo,detail_rgb), clamp(detail_atten,0.0,1.0));
    let foam=river_blend_normals(with_wpo,foam_normal)*foam_opacity;
    var result=lerp(with_detail, foam, total_foam);
    if (opacity_mask<1e-8) {result=float3(0.0);}
    return river_safe_normalize(result);
}
struct RiverMasks {
    float water_opacity;
    float simulation_mask;
    float material_mask;
};RiverMasks river_surface_masks(float depth, float opacity, float2 uv, float2 dimensions, float incoming_mask, float pixel_depth, float custom_depth) {
    let water_opacity=select(depth>1e-8, 1.0, 0.0)*opacity;
    let dx=1.0/dimensions;
    let inside=all(uv>=dx)&&all(uv<=float2(1.0)-dx);
    let sim_mask=select(inside&&water_opacity>1e-8, 1.0, 0.0);
    let custom_visible=select(abs(pixel_depth-custom_depth)>1e-5&&pixel_depth<custom_depth, 1.0, 0.0);
    return RiverMasks(water_opacity,sim_mask,(incoming_mask*sim_mask)*custom_visible);
}



float3 river_live_grid_normal_lod(Texture2D<float4> fluid_tex, Texture2D<float4> normal_tex, SamplerState normal_sampler, Texture2D<float4> detail_tex, SamplerState detail_sampler, float2 uv, float2 world_xy, float time, RiverMotion motion, RiverAdvection wpo_advection, RiverAdvection detail_advection, RiverWaveHeight height, float3 foam_normal, float total_foam, float foam_opacity, float opacity_mask, float2 material_lod) {
    let fluid=river_live_field(fluid_tex,uv);
    let base=wp_sample_level(normal_tex, normal_sampler, uv, 0.0).xyz;
    let wpo=river_wave_fragment_lod(detail_tex,detail_sampler,world_xy,fluid.zw,base,time,wpo_advection,material_lod).xyz;
    let detail=river_wave_fragment_lod(detail_tex,detail_sampler,world_xy,fluid.zw,base,time,detail_advection,material_lod).xyz;
    return river_surface_normal(base,wpo,detail,length(fluid.zw),motion,height,foam_normal,total_foam,foam_opacity,opacity_mask);
}


float3 river_live_grid_normal(Texture2D<float4> fluid_tex, Texture2D<float4> normal_tex, SamplerState normal_sampler, Texture2D<float4> detail_tex, SamplerState detail_sampler, float2 uv, float2 world_xy, float time, RiverMotion motion, RiverAdvection wpo_advection, RiverAdvection detail_advection, RiverWaveHeight height, float3 foam_normal, float total_foam, float foam_opacity, float opacity_mask) {
    return river_live_grid_normal_lod(fluid_tex,normal_tex,normal_sampler,detail_tex,detail_sampler,uv,world_xy,time,motion,wpo_advection,detail_advection,height,foam_normal,total_foam,foam_opacity,opacity_mask,float2(0.0,4.0));
}











float4 river_edge_bspline(float t) {
    let s = 1.0 - t;
    let t2 = t * t;
    let t3 = t2 * t;
    return float4(s * s * s, 3.0 * t3 - 6.0 * t2 + 4.0, -3.0 * t3 + 3.0 * t2 + 3.0 * t + 1.0, t3) / 6.0;
}
float river_edge_wet(float4 s) { return select(s.y > 1e-8, 1.0, 0.0); }

float river_edge_blend(float2 f, float4 r0, float4 r1, float4 r2, float4 r3) {
    let wx = river_edge_bspline(f.x);
    return dot(river_edge_bspline(f.y), float4(dot(wx, r0), dot(wx, r1), dot(wx, r2), dot(wx, r3)));
}


float river_edge_load(Texture2D<float4> grid, int2 cell) {
    if (any(cell < int2(0)) || any(cell >= int2(wp_dims(grid, 0)))) { return 0.0; }
    return river_edge_wet(wp_load(grid, cell, 0));
}
float4 river_edge_row(Texture2D<float4> grid, int2 cell) {
    return float4(river_edge_load(grid, cell + int2(-1, 0)), river_edge_load(grid, cell),
        river_edge_load(grid, cell + int2(1, 0)), river_edge_load(grid, cell + int2(2, 0)));
}
float river_edge_coverage(Texture2D<float4> grid, float2 uv) {
    let position = uv * float2(wp_dims(grid, 0)) - float2(0.5);
    let cell = int2(floor(position));
    let inner = river_edge_load(grid, cell) + river_edge_load(grid, cell + int2(1, 0))
        + river_edge_load(grid, cell + int2(0, 1)) + river_edge_load(grid, cell + int2(1, 1));
    if (inner > 3.5) { return 1.0; }
    if (inner < 0.5) { return 0.0; }
    return river_edge_blend(position - float2(cell), river_edge_row(grid, cell + int2(0, -1)),
        river_edge_row(grid, cell), river_edge_row(grid, cell + int2(0, 1)), river_edge_row(grid, cell + int2(0, 2)));
}

float river_edge_depth(Texture2D<float4> grid, float2 uv, float depth) {
    return select(river_edge_coverage(grid, uv) >= 0.5, depth, 0.0);
}



struct RiverFoamSettings {
    float4 fits;
    float4 velocity;
    float4 presentation;
    float4 shading;
    float4 base_color;
    float4 scattering_color;
    float4 scattering_velocity;
};struct RiverFoam {
    float3 normal;
    float mask;
    float scattering_mask;
    float total;
    float opacity;
    float3 scattering;
};float river_foam_power(float base, float exponent) {
    if (base>2.980233e-8) {return pow(base,exponent);}return 0.0;
}
RiverFoam river_foam_present(float field, float4 detail, float magnitude, RiverFoamSettings s) {
    let low=lerp(1.0, smoothstep(s.velocity.y,s.velocity.z,magnitude), 1.0-clamp(s.velocity.x,0.0,1.0));
    let mask=(river_foam_power(clamp(field*s.fits.x,0.0,1.0),s.fits.y)/s.fits.x)*low;
    let scatter_mask=river_foam_power(clamp(field*s.fits.z,0.0,1.0),s.fits.w)/s.fits.z;
    let black=smoothstep(1.0-clamp(mask,0.0,1.0),1.0,clamp(detail.a,0.0,1.0));
    let combined=lerp(black, mask*detail.a, s.presentation.z);
    let primary=river_foam_power(combined,s.presentation.y)*s.presentation.x;
    let total=smoothstep(0.0,s.presentation.w,clamp(max(primary,0.0),0.0,1.0));
    let normal=normalize(lerp(detail.xyz, float3(0.0,0.0,1.0), s.velocity.w));
    let scatter_alpha=max(smoothstep(s.scattering_velocity.x,s.scattering_velocity.y,magnitude),scatter_mask);
    return RiverFoam(normal,mask,scatter_mask,total,total*s.shading.x,(s.scattering_color.xyz*s.scattering_color.w)*scatter_alpha);
}
float2[4] river_foam_cubic_weights(float2 d) {
    return wp_array_070a0c395f(-1.0/3.0*d+0.5*d*d-1.0/6.0*d*d*d,
        float2(1.0)-d*d+0.5*(d*d*d-d),d+0.5*(d*d-d*d*d),1.0/6.0*(d*d*d-d));
}
float4 river_foam_field(Texture2D<float4> tex, SamplerState clamped_sampler, float2 uv) {
    let dims=int2(wp_dims(tex, 0));let position=uv*float2(dims)-float2(0.5);
    let cell=int2(floor(position));
    if (any(cell<int2(1))||any(cell>=dims-int2(2))) {return wp_sample_level(tex, clamped_sampler, uv, 0.0);}
    let weights=river_foam_cubic_weights(position-float2(cell));
    var minv=float4(3.402823466e+38);var maxv=float4(-3.402823466e+38);var value=float4(0.0);
    for(var j=0u;j<4u;j++) {
        var row=float4(0.0);
        for(var i=0u;i<4u;i++) {
            let v=wp_load(tex, cell+int2(int(i)-1,int(j)-1), 0);
            row+=weights[i].x*v;minv=min(v,minv);maxv=max(v,maxv);
        }
        value+=weights[j].y*row;
    }
    return min(max(value,minv),maxv);
}
struct RiverFoamAttributes {
    float3 base_color;
    float roughness;
    float specular;
    float opacity;
};RiverFoamAttributes river_foam_attributes(RiverFoamAttributes incoming, RiverFoam foam, RiverFoamSettings s) {
    return RiverFoamAttributes(lerp(incoming.base_color, s.base_color.xyz, foam.opacity),lerp(incoming.roughness, s.shading.y, foam.opacity),lerp(incoming.specular, s.shading.z, foam.opacity),incoming.opacity+foam.opacity);
}
RiverFoam river_live_grid_foam(Texture2D<float4> fluid_tex, Texture2D<float4> normal_tex, SamplerState normal_sampler, Texture2D<float4> foam_field, SamplerState field_sampler, Texture2D<float4> foam_detail, SamplerState detail_sampler, float2 uv, float2 world_xy, float time, RiverAdvection advection, RiverFoamSettings s) {
    let fluid=river_live_field(fluid_tex,uv);let base=wp_sample_level(normal_tex, normal_sampler, uv, 0.0).xyz;
    let detail=river_wave_fragment(foam_detail,detail_sampler,world_xy,fluid.zw,base,time,advection);
    let field=river_foam_field(foam_field,field_sampler,uv).r;
    return river_foam_present(field,detail,length(fluid.zw),s);
}




float4 river_foam_field_lod(Texture2D<float4> tex, SamplerState clamped_sampler, float2 uv, float2 lod) {
    let dims=float2(wp_dims(tex, 0));
    let dx=ddx(uv)*dims;
    let dy=ddy(uv)*dims;
    let pixel_cells=max(length(dx),length(dy));
    
    if (lod.x >= 1.5 && log2(max(pixel_cells,1e-8)) >= max(lod.y-3.415,0.0)) {
        return wp_sample_level(tex, clamped_sampler, uv, 0.0);
    }
    return river_foam_field(tex,clamped_sampler,uv);
}


RiverFoam river_live_grid_foam_lod(Texture2D<float4> fluid_tex, Texture2D<float4> normal_tex, SamplerState normal_sampler, Texture2D<float4> foam_field, SamplerState field_sampler, Texture2D<float4> foam_detail, SamplerState detail_sampler, float2 uv, float2 world_xy, float time, RiverAdvection advection, RiverFoamSettings s, float2 material_lod) {
    let fluid=river_live_field(fluid_tex,uv);
    let base=wp_sample_level(normal_tex, normal_sampler, uv, 0.0).xyz;
    let detail=river_wave_fragment_lod(foam_detail,detail_sampler,world_xy,fluid.zw,base,time,advection,material_lod);
    let field=river_foam_field_lod(foam_field,field_sampler,uv,material_lod).r;
    return river_foam_present(field,detail,length(fluid.zw),s);
}




struct RiverSlwParameters {
    float4 scattering;
    float4 absorption;
    float4 albedo;
    float4 shading;
    float4 fresnel;
    float4 refraction;
    float4 critical;
    float4 depth_bias;
};struct RiverSlwCoefficients {
    float3 scattering;
    float3 absorption;
    float phase_g;
    float3 color_scale;
};RiverSlwCoefficients river_slw_coefficients(RiverSlwParameters p, float3 river_scattering, float2 water_info_velocity, float two_sided_sign) {
    let blend=saturate(length(water_info_velocity)/p.fresnel.z);
    let front=saturate(two_sided_sign);
    let base=0.0+p.scattering.rgb*p.scattering.a;
    let river=0.0+blend*(river_scattering-0.0);
    let scattering=1.0*((base+river)/1000.0*front);
    let absorption=1.0*((1.0/p.absorption.rgb)/p.absorption.a*front);
    return RiverSlwCoefficients(scattering,absorption,p.fresnel.y,float3(1.0));
}
float river_slw_fresnel(float n_dot_v, float exponent) {
    let base=max(abs(1.0-max(n_dot_v,0.0)),1.0e-4);
    return pow(max(base,0.0),exponent)*(1.0-0.0)+0.0;
}
struct RiverSlwSurface {
    float3 base_color;
    float metallic;
    float specular;
    float roughness;
    float opacity;
    float2 refraction;
};RiverSlwSurface river_slw_surface(RiverSlwParameters p, float n_dot_v, float two_sided_sign, float pixel_depth) {
    let f=river_slw_fresnel(n_dot_v,p.fresnel.x);
    let specular=lerp(p.shading.x, p.shading.y, f);
    let roughness=lerp(p.shading.z, p.shading.w, f);
    let front=saturate(two_sided_sign);
    let critical=p.critical.x-n_dot_v;
    let tir=lerp(saturate(critical/p.critical.y), 0.0, front);
    let refraction=lerp(p.refraction.x, p.refraction.y, saturate(pixel_depth/p.refraction.z));
    let bottom=lerp(1.0, refraction, p.refraction.w);
    let lip=lerp(bottom, p.critical.w, 1.0-saturate(critical/p.critical.z));
    return RiverSlwSurface(p.albedo.rgb/p.albedo.w,0.0,lerp(specular, 1.0, tir),roughness,lerp(0.0, 1.0, tir),
        float2(lerp(lip, refraction, front),p.depth_bias.x));
}
float river_slw_ior(float specular) {
    let f0=0.08*specular;
    return 2.0/(1.0-sqrt(min(f0,0.99)))-1.0;
}

float4 river_slw_refract(float3 v, float3 n, float eta) {
    let cos_i=dot(v,n);
    let cos_t2=1.0-eta*eta*(1.0-cos_i*cos_i);
    if (cos_t2<0.0) {return float4(reflect(-v,n),0.0);}
    let cos_t=-select(cos_i>=0.0, 1.0, -1.0)*sqrt(cos_t2);
    return float4((eta*cos_i+cos_t)*n-eta*v,1.0);
}
float river_slw_isotropic_phase() {return 1.0/(4.0*3.1415926535897932);}
float river_slw_schlick_phase(float g, float cos_theta) {
    let k=1.55*g-0.55*g*g*g;
    let factor=1.0+k*cos_theta;
    return (1.0-k*k)/(4.0*3.1415926535897932*factor*factor);
}
float3 river_slw_env_brdf(float3 specular_color, float2 gf) {
    return specular_color*gf.x+saturate(50.0*specular_color.g)*gf.y;
}
struct RiverSlwBilateral {
    float scene_depth;
    float4 weights;
    float4 refraction_mask;
};RiverSlwBilateral river_slw_bilateral(float2 uv_in, float2 size, float4 depth4, float4 mask4, float water_depth, float slope) {
    let uv=uv_in+(0.5/256.0)*(1.0/size);
    let fr=frac(uv*size-0.5);
    let bilinear=float4((1.0-fr.x)*fr.y,fr.x*fr.y,fr.x*(1.0-fr.y),(1.0-fr.x)*(1.0-fr.y));
    let is_water=mask4>=float4(128.0/255.0);
    let bilateral=select((depth4+slope)>=float4(water_depth), float4(1.0), float4(0.0));
    var weights=bilinear*(bilateral*select(is_water, float4(1.0), float4(0.0)));
    let sum=weights.x+weights.y+weights.z+weights.w;
    weights*=select(sum>1e-5, 1.0/sum, 0.0);
    let mask=select(is_water, (mask4-128.0/255.0)/(127.0/255.0), float4(0.0));
    return RiverSlwBilateral(dot(depth4,weights),weights,mask);
}
float2 river_slw_uv_distortion(float3 view_normal, float3 view_vertex_normal, float2 refraction, float2 view_to_buffer, float4 distortion, float behind_depth, float surface_depth) {
    let uv=(view_vertex_normal.xy-view_normal.xy)*(refraction.x-1.0)*view_to_buffer;
    return river_slw_scale_distortion(uv,refraction.y,distortion,behind_depth-surface_depth);
}



float2 river_slw_ior_uv_distortion(float3 view_normal, float ior, float4 distortion, float behind_depth, float surface_depth) {
    return river_slw_scale_distortion(view_normal.xy*(ior-1.0),0.0,distortion,behind_depth-surface_depth);
}

float2 river_slw_scale_distortion(float2 uv_in, float depth_bias, float4 distortion, float depth_gap) {
    var uv=uv_in;
    uv*=distortion.zw*float2(0.00023,-0.00023)*float2(distortion.x,distortion.y*distortion.x);
    let bias=-depth_bias;
    let range=clamp(abs(bias*0.5),0.0,50.0);
    let inv_width=1.0/max(1.0,range);
    uv*=saturate(depth_gap*inv_width+bias);
    uv*=4.0;
    return uv*saturate(depth_gap*1.0/30.0);
}
struct RiverSlwVolume {
    float3 luminance;
    float3 water_to_scene;
    float3 water_to_scene_to_light;
    float3 in_scattering;
};RiverSlwVolume river_slw_volume(RiverSlwCoefficients c, float water_surface_depth, float behind_depth, float3 behind_luminance, float one_over_pre_exposure, float surface_z, float behind_z, float3 camera_vector, float3 normal, float ior, float3 light_direction, float3 sun, float3 ambient, float3 env_brdf, float shadow, float3 light_function, float visibility) {
    var wp_out=RiverSlwVolume(float3(0.0),float3(1.0),float3(1.0),float3(0.0));
    if (!(visibility>0.0)) {return wp_out;}
    let depth=max(0.0,behind_depth-water_surface_depth);
    let scattering=max(float3(0.0),c.scattering);
    let absorption=max(float3(0.0),c.absorption);
    let phase_g=clamp(c.phase_g,-1.0,1.0);
    let scale_behind=lerp(float3(1.0), max(float3(0.0),c.color_scale), saturate(depth*0.02));
    let extinction=scattering+absorption;
    let extinction_safe=max(extinction,float3(1e-5));
    var phase=0.0;
    let ray=river_slw_refract(camera_vector,normal,1.0/ior);
    if (ray.w>0.0) {phase=river_slw_schlick_phase(phase_g,dot(-light_direction,ray.xyz));}
    let to_top=max(0.0,surface_z-behind_z);
    let mean_to_light=exp(-to_top*extinction);
    let behind=behind_luminance*(mean_to_light*one_over_pre_exposure);
    let sun_scatter=phase*sun;
    let amb_scatter=river_slw_isotropic_phase()*ambient;
    let transmittance=exp(-(extinction*depth));
    let incoming=amb_scatter+sun_scatter*light_function*shadow*1.0;
    let amount=saturate(scattering*(1.0-transmittance)/extinction_safe);
    let scattered=incoming*amount*(1.0-env_brdf);
    wp_out.luminance=visibility*(scattered+transmittance*(behind*scale_behind));
    wp_out.in_scattering=visibility*scattered;
    wp_out.water_to_scene=transmittance;
    wp_out.water_to_scene_to_light=transmittance*mean_to_light;
    return wp_out;
}




struct RiverSlwDirect {
    float3 diffuse;
    float3 specular;
};RiverSlwDirect river_slw_direct(float3 n, float3 v, float3 l, float3 diffuse_color, float3 specular_color, float roughness) {
    var wp_out=RiverSlwDirect(float3(0.0),float3(0.0));
    let n_dot_l=saturate(dot(n,l));
    if (!(n_dot_l>0.0)) {return wp_out;}
    let h=normalize(v+l);
    let n_dot_h=dot(n,h);let v_dot_h=dot(v,h);
    let n_dot_v=saturate(abs(dot(n,v))+1e-5);
    wp_out.diffuse=diffuse_color*(1.0/3.1415926535897932)*(1.0*n_dot_l);
    let a2=roughness*roughness*roughness*roughness;
    let d0=(n_dot_h*a2-n_dot_h)*n_dot_h+1.0;
    let d=a2/(3.1415926535897932*d0*d0);
    let a=sqrt(a2);
    let vis=0.5/(n_dot_l*(n_dot_v*(1.0-a)+a)+n_dot_v*(n_dot_l*(1.0-a)+a));
    let fc=pow(1.0-v_dot_h,5.0);
    let f=saturate(50.0*specular_color.g)*fc+(1.0-fc)*specular_color;
    wp_out.specular=(1.0*n_dot_l)*((d*vis)*f);
    return wp_out;
}


float3 river_slw_octahedral_decode(float2 e) {
    var n=float3(e,1.0-abs(e.x)-abs(e.y));
    let t=max(-n.z,0.0);
    n.x+=select(n.x>=0.0, -t, t);
    n.y+=select(n.y>=0.0, -t, t);
    return normalize(n);
}

float3 river_slw_classic_indirect(float4 ambient, float4 directed, float3 normal) {
    let dir=river_slw_octahedral_decode(float2(ambient.w,directed.w));
    return ambient.rgb+max(dot(normal,dir),0.0)*directed.rgb;
}

float3 river_slw_sky_indirect(float3 irradiance) {return irradiance/3.1415926535897932;}
float3 river_slw_render_vector(float3 v) {return float3(v.x,v.z,-v.y);}

RiverMotion river_motion(float delta) {return RiverMotion(float4(0.1,0.0,200.0,authored.detail.x),float4(1.0,1.0,delta,0.0));}
RiverAdvection river_wpo_advection() {return RiverAdvection(float4(20.0,70.0,2.0,0.0005),float4(1.0,2.0,0.0,0.0));}
RiverAdvection river_detail_advection() {return RiverAdvection(float4(20.0,70.0,2.0,0.0005),float4(1.0,0.0,0.0,0.0));}
RiverAdvection river_foam_advection() {return RiverAdvection(float4(20.0,70.0,2.0,0.001),float4(1.0,0.0,0.0,0.0));}
RiverWaveHeight river_wave_height() {return RiverWaveHeight(float4(0.1,0.0,400.0,3.0),float4(authored.detail.y,200.0,0.0,0.0));}
RiverFoamSettings river_foam_settings() {return authored.foam;}
RiverSlwParameters river_slw_parameters() {return authored.water;}





struct CameraUniform {
    float4x4 view_proj;
    float4 camera_pos_time;
    float4 clip_plane;
    uint4 render_flags;
    float4 camera_forward;
};
struct ShadowSettings {
    float4x4 view_proj[4];
    float4 split_depths;
    float4 light_direction_enabled;
    float4 params;
    float4 camera_forward;
    float4 cascade_texel_sizes;
    float4 bevy_params;
};
struct RiverBody {
    float4 origin;
    float4 grid;
};

struct RiverView {
    float4 eye;
    float4 forward;
    float4 right;
    float4 up;
    float4 distortion;
    float4 sun_direction;
    float4 sun_illuminance;
    float4 time;
    float4 material_lod;
    uint4 ninja_debug;
};

[[vk::binding(0, 0)]] ConstantBuffer<CameraUniform> camera : register(b0, space0);
[[vk::binding(0, 1)]] ConstantBuffer<RiverBody> body : register(b0, space1);
[[vk::binding(1, 1)]] Texture2D<float4> sim_grid : register(t1, space1);
[[vk::binding(2, 1)]] Texture2D<float4> normals_rt : register(t2, space1);
[[vk::binding(3, 1)]] SamplerState normal_sampler : register(s3, space1);
[[vk::binding(4, 1)]] Texture2D<float4> ambient_texture : register(t4, space1);
[[vk::binding(5, 1)]] Texture2D<float4> directed_texture : register(t5, space1);
[[vk::binding(6, 1)]] SamplerState ambient_sampler : register(s6, space1);
[[vk::binding(7, 1)]] Texture2D<float4> foam_rt : register(t7, space1);
[[vk::binding(8, 1)]] SamplerState foam_rt_sampler : register(s8, space1);



[[vk::binding(16, 1)]] Texture2D<float4> ninja_vd : register(t16, space1);
[[vk::binding(17, 1)]] Texture2D<float4> ninja_pd : register(t17, space1);
[[vk::binding(18, 1)]] Texture2D<float4> ninja_distance : register(t18, space1);
[[vk::binding(19, 1)]] Texture2D<float4> ninja_flow_map : register(t19, space1);
[[vk::binding(20, 1)]] Texture2D<float4> ninja_roughness_map : register(t20, space1);
[[vk::binding(21, 1)]] SamplerState ninja_clamp : register(s21, space1);
[[vk::binding(22, 1)]] SamplerState ninja_wrap : register(s22, space1);
[[vk::binding(23, 1)]] Texture3D<float4> ninja_caustics : register(t23, space1);
struct RiverNinjaSurface {
    float enabled;
    float3 normal;
    float3 base_color;
    float roughness;
    float opacity;
    float specular;
    float refraction_ior;
};static RiverNinjaSurface river_ninja = (RiverNinjaSurface)0;


float3 river_ninja_world_normal(float3 base, float3 t) {
    let n = normalize(base);
    let tangent = normalize(float3(1.0, 0.0, 0.0) - n * n.x);
    let bitangent = cross(n, tangent);
    return normalize((t.x * tangent + t.y * bitangent) * authored.ninja_albedo.w + t.z * n);
}
[[vk::binding(0, 2)]] Texture2DArray<float> shadow_texture : register(t0, space2);
[[vk::binding(1, 2)]] SamplerComparisonState shadow_sampler : register(s1, space2);
[[vk::binding(2, 2)]] ConstantBuffer<ShadowSettings> shadow_settings : register(b2, space2);
[[vk::binding(7, 2)]] Texture2DArray<float> sky_admission_texture : register(t7, space2);
[[vk::binding(0, 3)]] ConstantBuffer<RiverView> river_view : register(b0, space3);
[[vk::binding(1, 3)]] Texture2D<float4> scene_color : register(t1, space3);
[[vk::binding(2, 3)]] Texture2D<float> scene_depth : register(t2, space3);
[[vk::binding(3, 3)]] SamplerState scene_sampler : register(s3, space3);
[[vk::binding(4, 3)]] Texture2D<float4> preintegrated_gf : register(t4, space3);
[[vk::binding(5, 3)]] SamplerState gf_sampler : register(s5, space3);
[[vk::binding(6, 3)]] Texture2D<float4> ocean_detail : register(t6, space3);
[[vk::binding(7, 3)]] SamplerState ocean_sampler : register(s7, space3);
[[vk::binding(0, 4)]] Texture2D<float4> env_map : register(t0, space4);
[[vk::binding(1, 4)]] SamplerState env_sampler : register(s1, space4);
[[vk::binding(2, 4)]] ConstantBuffer<wp_naval_sky_environment_SkyEnvironment> env : register(b2, space4);

struct RiverAuthored {
    RiverSlwParameters water;
    RiverFoamSettings foam;
    float4 detail;
    float4 underwater;
    float4 underwater_depth;
    float4 ninja_optics;
    float4 ninja_distance_color;
    float4 ninja_caustics_color;
    float4 ninja_scattering;
    float4 ninja_absorption;
    float4 ninja_albedo;
    float4 ninja_foam_color;
    float4 ninja_water_highlights;
    float4 ninja_foam_highlights;
};[[vk::binding(9, 1)]] ConstantBuffer<RiverAuthored> authored : register(b9, space1);
[[vk::binding(11, 3)]] Texture2D<float4> reflection_hzb : register(t11, space3);

RiverFoamAttributes river_ninja_attributes(float n_dot_v, float fresnel_exponent) {
    let fresnel = river_slw_fresnel(n_dot_v, fresnel_exponent);
    let water = authored.ninja_water_highlights;
    let foam = authored.ninja_foam_highlights;
    let coverage = saturate(river_ninja.opacity * authored.ninja_foam_color.w * foam.z);
    let roughness = saturate(river_ninja.roughness + lerp(water.x, water.y, fresnel) + foam.x * coverage);
    let specular = saturate(river_ninja.specular * lerp(water.z, water.w, fresnel) * lerp(1.0, foam.y, coverage));
    return RiverFoamAttributes(river_ninja.base_color, roughness, specular, coverage);
}

static const float RIVER_CM_PER_UNIT = 2.5;




float sample_shadow_map_bevy_hardware(float2 light_local, float depth, int cascade) {
    return wp_compare_level(shadow_texture, shadow_sampler, light_local, cascade, depth);
}



float sample_shadow_map_bevy_castano(float2 light_local, float depth, int cascade) {
    let shadow_map_size = float2(wp_dims(shadow_texture));
    let inv_shadow_map_size = 1.0 / shadow_map_size;
    let uv = light_local * shadow_map_size;
    var base_uv = floor(uv + 0.5);
    let ss = uv.x + 0.5 - base_uv.x;
    let tt = uv.y + 0.5 - base_uv.y;
    base_uv = (base_uv - 0.5) * inv_shadow_map_size;

    let uw0 = 4.0 - 3.0 * ss;
    let uw1 = 7.0;
    let uw2 = 1.0 + 3.0 * ss;
    let u0 = (3.0 - 2.0 * ss) / uw0 - 2.0;
    let u1 = (3.0 + ss) / uw1;
    let u2 = ss / uw2 + 2.0;

    let vw0 = 4.0 - 3.0 * tt;
    let vw1 = 7.0;
    let vw2 = 1.0 + 3.0 * tt;
    let v0 = (3.0 - 2.0 * tt) / vw0 - 2.0;
    let v1 = (3.0 + tt) / vw1;
    let v2 = tt / vw2 + 2.0;

    var sum = 0.0;
    sum += uw0 * vw0 * sample_shadow_map_bevy_hardware(base_uv + float2(u0, v0) * inv_shadow_map_size, depth, cascade);
    sum += uw1 * vw0 * sample_shadow_map_bevy_hardware(base_uv + float2(u1, v0) * inv_shadow_map_size, depth, cascade);
    sum += uw2 * vw0 * sample_shadow_map_bevy_hardware(base_uv + float2(u2, v0) * inv_shadow_map_size, depth, cascade);
    sum += uw0 * vw1 * sample_shadow_map_bevy_hardware(base_uv + float2(u0, v1) * inv_shadow_map_size, depth, cascade);
    sum += uw1 * vw1 * sample_shadow_map_bevy_hardware(base_uv + float2(u1, v1) * inv_shadow_map_size, depth, cascade);
    sum += uw2 * vw1 * sample_shadow_map_bevy_hardware(base_uv + float2(u2, v1) * inv_shadow_map_size, depth, cascade);
    sum += uw0 * vw2 * sample_shadow_map_bevy_hardware(base_uv + float2(u0, v2) * inv_shadow_map_size, depth, cascade);
    sum += uw1 * vw2 * sample_shadow_map_bevy_hardware(base_uv + float2(u1, v2) * inv_shadow_map_size, depth, cascade);
    sum += uw2 * vw2 * sample_shadow_map_bevy_hardware(base_uv + float2(u2, v2) * inv_shadow_map_size, depth, cascade);
    return sum * (1.0 / 144.0);
}

float sample_cascade_shadow_legacy(float3 world_position, float3 normal, int cascade) {
    let clip = mul(float4(world_position, 1.0), shadow_settings.view_proj[uint(cascade)]);
    if (clip.w <= 0.0) { return 1.0; }
    let ndc = clip.xyz / clip.w;
    let uv = float2(ndc.x * 0.5 + 0.5, -ndc.y * 0.5 + 0.5);
    if (uv.x <= 0.0 || uv.x >= 1.0 || uv.y <= 0.0 || uv.y >= 1.0 || ndc.z <= 0.0 || ndc.z >= 1.0) {
        return 1.0;
    }
    let light_direction = normalize(shadow_settings.light_direction_enabled.xyz);
    let receiver_normal = normalize(normal);
    let slope = 1.0 - max(dot(receiver_normal, -light_direction), 0.0);
    let bias = shadow_settings.params.y * (1.0 + slope * 4.0);
    let texel = 1.0 / max(shadow_settings.params.x, 1.0);
    var visibility = 0.0;
    for (var y: int = -1; y <= 1; y += 1) {
        for (var x: int = -1; x <= 1; x += 1) {
            let offset = float2(float(x), float(y)) * texel;
            visibility += wp_compare_level(shadow_texture, shadow_sampler, uv + offset, cascade, ndc.z - bias);
        }
    }
    return visibility / 9.0;
}

float sample_cascade_shadow_bevy(float3 world_position, float3 normal, int cascade) {
    let light_direction = normalize(shadow_settings.light_direction_enabled.xyz);
    let texel_size = shadow_settings.cascade_texel_sizes[uint(cascade)];
    let normal_offset = shadow_settings.bevy_params.y * texel_size * normal;
    let depth_offset = shadow_settings.bevy_params.x * -light_direction;
    let clip = mul(float4(world_position + normal_offset + depth_offset, 1.0), shadow_settings.view_proj[uint(cascade)]);
    if (clip.w <= 0.0) { return 1.0; }
    let ndc = clip.xyz / clip.w;
    if (any(ndc.xy < float2(-1.0)) || ndc.z < 0.0 || any(ndc > float3(1.0))) { return 1.0; }
    let uv = ndc.xy * float2(0.5, -0.5) + float2(0.5, 0.5);
    if (shadow_settings.params.w > 1.5) {
        return sample_shadow_map_bevy_castano(uv, ndc.z, cascade+5);
    }
    return min(sample_shadow_map_bevy_castano(uv, ndc.z, cascade), sample_shadow_map_bevy_castano(uv, ndc.z, cascade+5));
}

float shader_sun_sky_admission(float3 world_position, int cascade) {
    if (shadow_settings.params.w > 1.5) { return 1.0; }
    let mode = shadow_settings.camera_forward.w;
    if (mode < 0.5) {
        return 1.0;
    }
    let clip = mul(float4(world_position, 1.0), shadow_settings.view_proj[uint(cascade)]);
    if (clip.w <= 0.0) {
        return 0.0;
    }
    let ndc = clip.xyz / clip.w;
    
    if (any(abs(ndc.xy) > float2(1.0))) {
        return 1.0;
    }
    let uv = ndc.xy * float2(0.5, -0.5) + float2(0.5, 0.5);
    let dims = int2(wp_dims(sky_admission_texture));
    let pixel = clamp(int2(uv * float2(dims)), int2(0), dims - int2(1));
    let sky_depth = wp_load(sky_admission_texture, pixel, cascade, 0);
    let bevy_mode = shadow_settings.params.w > 0.5;
    let clear_depth = select(bevy_mode, 0.0, 1.0);
    if (abs(sky_depth - clear_depth) < 0.000001) {
        return 0.0;
    }
    let receiver_depth = 0.5 + atan(ndc.z) / 3.14159265358979323846;
    let epsilon = 0.0005;
    return select(bevy_mode, select(sky_depth >= receiver_depth - epsilon, 1.0, 0.0), select(sky_depth <= receiver_depth + epsilon, 1.0, 0.0));
}

float cascaded_shadow_visibility(float3 world_position, float3 normal) {
    if (camera.render_flags.x != 0u || shadow_settings.light_direction_enabled.w < 0.5) {
        return 1.0;
    }
    let camera_depth = max(dot(world_position - camera.camera_pos_time.xyz, normalize(shadow_settings.camera_forward.xyz)), 0.0);
    let bevy_mode = shadow_settings.params.w > 0.5;
    let cascade_count = int(shadow_settings.bevy_params.w + 0.5);
    var cascade = 0;
    if (camera_depth > shadow_settings.split_depths.x) { cascade = 1; }
    if (camera_depth > shadow_settings.split_depths.y) { cascade = 2; }
    if (camera_depth > shadow_settings.split_depths.z) { cascade = 3; }
    if (cascade >= cascade_count || camera_depth > shadow_settings.split_depths[uint(cascade)]) { return 1.0; }

    if (bevy_mode) {
        var visibility = sample_cascade_shadow_bevy(world_position, normal, cascade);
        let next_cascade = cascade + 1;
        if (next_cascade < cascade_count) {
            let this_far_bound = shadow_settings.split_depths[uint(cascade)];
            let next_near_bound = (1.0 - shadow_settings.bevy_params.z) * this_far_bound;
            if (camera_depth >= next_near_bound) {
                let next_visibility = sample_cascade_shadow_bevy(world_position, normal, next_cascade);
                visibility = lerp(visibility, next_visibility, (camera_depth - next_near_bound) / (this_far_bound - next_near_bound));
            }
        }
        return visibility * shader_sun_sky_admission(world_position, cascade);
    }

    var visibility = sample_cascade_shadow_legacy(world_position, normal, cascade);
    if (cascade < 2 && cascade + 1 < cascade_count) {
        let split = shadow_settings.split_depths[uint(cascade)];
        let blend_width = max(split * 0.08, 64.0);
        let blend = smoothstep(split - blend_width, split, camera_depth);
        if (blend > 0.0) {
            let next_visibility = sample_cascade_shadow_legacy(world_position, normal, cascade + 1);
            visibility = lerp(visibility, next_visibility, blend);
        }
    }
    return visibility * shader_sun_sky_admission(world_position, cascade);
}

struct RiverOut {
    float4 clip : SV_Position;
    [[vk::location(0)]] float2 uv : TEXCOORD0;
    [[vk::location(1)]] float3 world : TEXCOORD1;
    [[vk::location(2)]] nointerpolation float4 eye_water : TEXCOORD2;
};







float river_lip_lift(float4 a, float4 b, float4 c, float4 d, float bilinear_height, float dx) {
    if (river_view.time.w < 0.5) { return 0.0; }
    var high = -3.0e38;
    var low = 3.0e38;
    for (var i = 0; i < 4; i++) {
        var s = a;
        if (i == 1) { s = b; } else if (i == 2) { s = c; } else if (i == 3) { s = d; }
        if (s.y > 1e-8) {
            high = max(high, s.x);
            low = min(low, s.x);
        }
    }
    if (high > low + dx) { return max(high - bilinear_height, 0.0); }
    return 0.0;
}
float river_window_lip_lift(float2 uv) {
    let dimensions = float2(wp_dims(sim_grid, 0));
    let position = uv * dimensions - float2(0.5);
    let cell = int2(floor(position));
    let f = position - float2(cell);
    let a = river_zero_load(sim_grid, cell);
    let b = river_zero_load(sim_grid, cell + int2(1, 0));
    let c = river_zero_load(sim_grid, cell + int2(0, 1));
    let d = river_zero_load(sim_grid, cell + int2(1, 1));
    let bilinear = lerp(lerp(a, b, f.x), lerp(c, d, f.x), f.y).x;
    return river_lip_lift(a, b, c, d, bilinear, body.grid.x / max(body.grid.z, 1.0));
}



[shader("vertex")]
RiverOut vs([[vk::location(0)]] float3 position : TEXCOORD0, [[vk::location(3)]] float2 uv : TEXCOORD3) {
    return river_window_vertex(position, uv);
}





[[vk::binding(15, 1)]] StructuredBuffer<uint> river_blocks : register(t15, space1);
static const uint RIVER_BLOCK = 16u;



static const uint RIVER_BLOCK_VERTICES = (RIVER_BLOCK + 1u) * (RIVER_BLOCK + 1u);
[shader("vertex")]
RiverOut vs_block(uint vertex_id : SV_VertexID, uint instance : SV_InstanceID) {
    let cells = uint2(body.grid.zw + float2(0.5));
    let blocks = (cells + uint2(RIVER_BLOCK - 1u)) / RIVER_BLOCK;
    let bucket = vertex_id / RIVER_BLOCK_VERTICES;
    let vertex = vertex_id % RIVER_BLOCK_VERTICES;
    let packed = river_blocks[bucket * blocks.x * blocks.y + instance];
    let block = uint2(packed & 0xFFFFu, packed >> 16u);
    let local = uint2(vertex % (RIVER_BLOCK + 1u), vertex / (RIVER_BLOCK + 1u));
    let corner = min(block * RIVER_BLOCK + local, cells);
    let uv = float2(corner) / float2(cells);
    let position = float3((uv - float2(0.5)) * body.grid.xy, 0.0);
    return river_window_vertex(position, uv);
}

RiverOut river_window_vertex(float3 position, float2 uv) {
    let up = float3(0.0, 0.0, 1.0);
    let camera_distance = distance(body.origin.xyz + position, river_view.eye.xyz);
    let world = body.origin.xyz + river_live_grid_wpo(sim_grid, normals_rt, normal_sampler, ocean_detail, ocean_sampler, uv,
        body.origin.xy + position.xy, camera_distance, river_view.time.x, position, up, river_motion(river_view.time.z),
        river_wpo_advection(), river_wave_height(), false) + up * river_window_lip_lift(uv);
    let map = world / RIVER_CM_PER_UNIT;
    var wp_out: RiverOut = (RiverOut)0;
    wp_out.clip = mul(float4(map.x, map.z, -map.y, 1.0), camera.view_proj);
    wp_out.uv = uv;
    wp_out.world = world;
    wp_out.eye_water = river_eye_cached;
    return wp_out;
}


float river_scene_depth(float device_z) {
    let near = river_view.forward.w;
    let far = river_view.eye.w;
    return near * far / (device_z * (far - near) + near) * RIVER_CM_PER_UNIT;
}



RiverSlwBilateral river_gather_behind(float2 uv, float2 size, float water_depth, float slope) {
    let z = wp_gather(scene_depth, scene_sampler, uv + (0.5 / 256.0) / size);
    let depth = float4(river_scene_depth(z.x), river_scene_depth(z.y), river_scene_depth(z.z), river_scene_depth(z.w));
    return river_slw_bilateral(uv, size, depth, float4(1.0), water_depth, slope);
}


float3 river_to_view(float3 v) {
    return float3(dot(v, river_view.right.xyz), dot(v, river_view.up.xyz), dot(v, river_view.forward.xyz));
}

[shader("fragment")]
[[vk::location(0)]] float4 fs(RiverOut wp_input, bool front : SV_IsFrontFace) : SV_Target0 {
    return river_window_shade(wp_input, front, false);
}
[shader("fragment")]
[[vk::location(0)]] float4 fs_fused(RiverOut wp_input, bool front : SV_IsFrontFace) : SV_Target0 {
    return river_window_shade(wp_input, front, true);
}

float3 river_window_graph_normal(RiverOut wp_input, RiverFoam foam, float simulation_mask) {
    return river_live_grid_normal_lod(sim_grid, normals_rt, normal_sampler, ocean_detail, ocean_sampler, wp_input.uv, wp_input.world.xy, river_view.time.x,
        river_motion(river_view.time.z), river_wpo_advection(), river_detail_advection(), river_wave_height(),
        foam.normal, foam.total, river_foam_settings().shading.x, simulation_mask, river_view.material_lod.xy);
}

float4 river_window_shade(RiverOut wp_input, bool front, bool fused) {
    let eye = river_view.eye.xyz;
    let pixel_depth = dot(wp_input.world - eye, river_view.forward.xyz); 
    
    let slope = max(abs(ddx_fine(pixel_depth)), abs(ddy_fine(pixel_depth)));

    
    
    let fluid = river_live_field(sim_grid, wp_input.uv);
    let masks = river_surface_masks(river_edge_depth(sim_grid, wp_input.uv, fluid.y), 1.0, wp_input.uv, float2(wp_dims(sim_grid, 0)), 1.0, pixel_depth, 3.0e38);

    
    
    
    let ninja_on = body.origin.w > 0.5;
    let foam = RiverFoam(float3(0.0, 0.0, 1.0), 0.0, 0.0, 0.0, 0.0, float3(0.0));
    
    var graph_normal = river_window_graph_normal(wp_input, foam, masks.simulation_mask);
    river_ninja = RiverNinjaSurface(0.0, float3(0.0, 0.0, 1.0), float3(0.0), 0.0, 0.0, 0.0, 1.0);
    var ninja_color_scale = float3(0.0);
    if (ninja_on) {
        river_ninja = ninja_river_shade(wp_input.uv, wp_input.world, eye, pixel_depth, river_view.right.w, select(front, 1.0, -1.0));
        graph_normal = river_ninja_world_normal(graph_normal, river_ninja.normal);
        if (body.origin.w > 1.5 && masks.material_mask >= 0.3333 && wp_input.eye_water.z <= 0.5) {
            
            let scene_z = wp_load(scene_depth, int2(wp_input.clip.xy), 0);
            ninja_color_scale = ninja_river_color_scale(wp_input.uv, wp_input.world, eye, body.grid.xy,
                pixel_depth, river_scene_depth(scene_z), river_view.right.w);
        }
    }
    if (masks.material_mask < 0.3333) {
        discard;
    }

    
    
    if (wp_input.eye_water.z > 0.5) {
        return river_hybrid_underside(wp_input, graph_normal, foam);
    }
    if (ninja_on && river_view.ninja_debug.x == 5u) {
        let wetmap = wp_sample_level(ninja_vd, ninja_clamp, wp_input.uv, 0.0).a;
        return float4(float3(wetmap), 1.0);
    }

    
    var ambient = float4(0.0);
    var directed = float4(0.0);
    if (river_view.sun_illuminance.w <= 0.5) {
        ambient = wp_sample_level(ambient_texture, ambient_sampler, wp_input.uv, 0.0);
        directed = wp_sample_level(directed_texture, ambient_sampler, wp_input.uv, 0.0);
    }
    let base = river_base_pass(wp_input.clip, wp_input.world, front, graph_normal, foam, pixel_depth, slope, ambient, directed, ninja_color_scale);
    if (fused) {
        let reflection = river_composite_pass(wp_input.clip, wp_input.world, front, graph_normal, foam, pixel_depth, slope);
        return float4(base.rgb + reflection.rgb, base.a);
    }
    return base;
}




float4 river_base_pass(float4 clip, float3 world, bool front, float3 graph_normal, RiverFoam foam, float pixel_depth, float slope, float4 ambient, float4 directed, float3 ninja_color_scale) {
    let eye = river_view.eye.xyz;
    
    let two_sided_sign = select(front, 1.0, -1.0);
    let n = graph_normal * two_sided_sign;
    let v = normalize(eye - world);
    let n_dot_v = dot(n, v);
    let p = river_slw_parameters();
    let surface = river_slw_surface(p, n_dot_v, two_sided_sign, pixel_depth);
    
    var attributes = river_foam_attributes(
        RiverFoamAttributes(surface.base_color, surface.roughness, surface.specular, surface.opacity), foam, river_foam_settings());
    var coefficients: RiverSlwCoefficients = (RiverSlwCoefficients)0;
    if (river_ninja.enabled > 0.5) {
        
        
        attributes = river_ninja_attributes(n_dot_v, p.fresnel.x);
        coefficients = ninja_river_volume_coefficients(ninja_color_scale);
        coefficients.scattering *= authored.ninja_scattering.xyz;
        coefficients.absorption *= authored.ninja_absorption.xyz;
        coefficients.phase_g = clamp(coefficients.phase_g + authored.ninja_scattering.w, -0.99, 0.99);
    } else {
        
        
        coefficients = river_slw_coefficients(p, foam.scattering, float2(0.0), two_sided_sign);
    }

    let roughness = attributes.roughness;
    let specular = attributes.specular;
    let coverage = saturate(attributes.opacity); 
    let water_visibility = 1.0 - coverage;
    let specular_color = float3(0.08 * specular); 
    let diffuse_color = attributes.base_color * (1.0 - surface.metallic) * coverage;
    let gf = wp_sample_level(preintegrated_gf, gf_sampler, float2(max(0.0, n_dot_v), roughness), 0.0).rg;
    let env_brdf = river_slw_env_brdf(specular_color, gf);

    
    var indirect: float3 = (float3)0;
    if (river_view.sun_illuminance.w > 0.5) {
        indirect = river_slw_sky_indirect(wp_naval_sky_environment_env_irradiance(env_map, env_sampler, env, river_slw_render_vector(n)));
    } else {
        indirect = river_slw_classic_indirect(ambient, directed, n);
    }

    
    let l = river_view.sun_direction.xyz;
    let sun = river_view.sun_illuminance.rgb;
    let map_position = world / RIVER_CM_PER_UNIT;
    let shadow = cascaded_shadow_visibility(
        float3(map_position.x, map_position.z, -map_position.y), river_slw_render_vector(n));
    let direct = river_slw_direct(n, v, l, diffuse_color, specular_color, roughness);
    var color = diffuse_color * indirect + (direct.diffuse + direct.specular) * sun * shadow;

    
    let size = float2(wp_dims(scene_depth));
    let uv_min = 0.55 / size;
    let uv_max = (size - 0.55) / size;
    let viewport_uv = clamp(clip.xy / size, uv_min, uv_max);
    let ior = river_slw_ior(specular);
    let pixel = river_gather_behind(viewport_uv, size, pixel_depth, slope);
    let view_normal = normalize(river_to_view(n));
    var distortion: float2 = (float2)0;
    if (river_ninja.enabled > 0.5) {
        if (river_view.ninja_debug.x != 3u) {
            distortion = river_slw_ior_uv_distortion(view_normal, river_ninja.refraction_ior,
                river_view.distortion, pixel.scene_depth, pixel_depth);
        }
    } else {
        distortion = river_slw_uv_distortion(view_normal, river_to_view(float3(0.0, 0.0, 1.0)),
            surface.refraction, float2(1.0), river_view.distortion, pixel.scene_depth, pixel_depth);
    }
    let distorted_uv = clamp(viewport_uv + distortion, uv_min, uv_max);
    let distorted = river_gather_behind(distorted_uv, size, pixel_depth, slope);
    var behind_depth = distorted.scene_depth;
    var weights = distorted.weights * distorted.refraction_mask;
    var behind_uv = distorted_uv;
    if (all(distorted.weights == float4(0.0))) {
        behind_depth = pixel.scene_depth;
        weights = pixel.weights * pixel.refraction_mask;
        behind_uv = viewport_uv;
    }
    let behind_luminance = float3(
        dot(wp_gather(0, scene_color, scene_sampler, behind_uv), weights),
        dot(wp_gather(1, scene_color, scene_sampler, behind_uv), weights),
        dot(wp_gather(2, scene_color, scene_sampler, behind_uv), weights));
    
    let behind_z = eye.z + (world.z - eye.z) * (behind_depth / max(pixel_depth, 1e-4));
    let volume = river_slw_volume(coefficients, pixel_depth, behind_depth, behind_luminance, 1.0, world.z, behind_z,
        v, n, ior, l, sun, indirect * RIVER_PI, env_brdf, shadow, float3(1.0), water_visibility);
    color += volume.luminance;
    if (river_ninja.enabled > 0.5 && river_view.ninja_debug.x == 4u) {
        color -= volume.in_scattering;
    }
    return float4(color, 1.0);
}






struct NinjaRiverSimChannels {
    float2 velocity;
    float density;
    float wetmap;
    float pressure;
    float divergence;
};NinjaRiverSimChannels ninja_river_sim_channels(float4 vd, float4 pd, float inverse_density_on_alpha) {
    
    
    return NinjaRiverSimChannels(vd.rg, select(inverse_density_on_alpha > 0.0, vd.a, vd.b),
        (1.0 - inverse_density_on_alpha) * vd.a, pd.r, pd.g);
}

struct NinjaRiverFlowParams {
    float strength;
    float speed;
    float uv_tile;
    float2 uv_tile_xy;
    float2 panning;
    float velocity_clamp;
    float velocity_masked_by_density;
    float density_clamp;
    float density_pow;
    float density_mult;
    float density_mask_pow;
    float normal_const;
    float normal_velocity_boost;
};struct NinjaRiverFlowResolved {
    float min_density_mask_const_b;
    bool input_range_is_0_to_1;
    float subtract_3_const_b;
    float sample0_bias;
    float sample0_scale;
    float sample1_bias;
    float sample1_scale;
    float uv_offset_randomize;
    float3 color_add;
    bool density_invert;
};struct NinjaRiverFlow {
    float3 raw;
    float3 masked;
    float combined_density;
};struct NinjaRiverFlowPhases {
    float2 uv0;
    float2 uv1;
    float blend;
};float2 ninja_river_flow_base_uv(float2 world_xy_cm, float pan_time, NinjaRiverFlowParams p, NinjaRiverFlowResolved r) {
    let tiling = p.uv_tile * p.uv_tile_xy;
    return (world_xy_cm * 0.0001 + p.panning * pan_time) * tiling
        + float2(r.uv_offset_randomize);
}


NinjaRiverFlowPhases ninja_river_flow_phases(float2 base_uv, float phase_time, float2 velocity, float density, NinjaRiverFlowParams p, NinjaRiverFlowResolved r) {
    let mask = min(max(1.0 - p.velocity_masked_by_density, density), r.min_density_mask_const_b);
    let v = clamp(velocity, float2(-p.velocity_clamp), float2(p.velocity_clamp));
    let displacement = p.strength * (mask * -v);
    let t = phase_time * p.speed;
    let phase0 = frac(t);
    let phase1 = frac(t + 0.5);
    let uv = select(r.input_range_is_0_to_1, base_uv * 2.0 - float2(r.subtract_3_const_b), base_uv);
    let uv0 = ((uv + displacement * (phase0 - 0.5)) + float2(r.sample0_bias)) * r.sample0_scale;
    let uv1 = ((uv + displacement * (phase1 - 0.5)) + float2(r.sample1_bias)) * r.sample1_scale;
    return NinjaRiverFlowPhases(uv0, uv1, abs((phase0 - 0.5) * 2.0));
}



float3 ninja_river_flow_raw(Texture2D<float4> tex, SamplerState samp, NinjaRiverFlowPhases phases) {
    let a = wp_sample(tex, samp, phases.uv0).rgb;
    let b = wp_sample(tex, samp, phases.uv1).rgb;
    return lerp(a, b, phases.blend);
}




NinjaRiverFlow ninja_river_large_white_flow(float3 raw, float density, float masked_tile_density, NinjaRiverFlowParams p, NinjaRiverFlowResolved r) {
    let d = min(density + masked_tile_density, p.density_clamp);
    return ninja_river_flow_density(raw, d, d, p, r, 1.0);
}




NinjaRiverFlow ninja_river_flow_density(float3 raw, float d, float combined_density, NinjaRiverFlowParams p, NinjaRiverFlowResolved r, float water_depth_factor) {
    let base = select(r.density_invert, float3(1.0) - raw, raw);
    let f = max(r.color_add, pow(base, float3(p.density_pow)) * p.density_mult)
        * water_depth_factor * pow(d, p.density_mask_pow);
    return NinjaRiverFlow(raw, f, combined_density);
}




float3 ninja_river_height_normal_samples(float center, float x, float y, float intensity) {
    return cross(float3(1.0, 0.0, (x - center) * intensity),
        float3(0.0, 1.0, (y - center) * intensity));
}

float3 ninja_river_height_normal(Texture2D<float4> tex, SamplerState samp, float2 uv, float offset, float intensity, float4 channel) {
    let c = dot(wp_sample(tex, samp, uv), channel);
    let x = dot(wp_sample(tex, samp, uv + float2(offset, 0.0)), channel);
    let y = dot(wp_sample(tex, samp, uv + float2(0.0, offset)), channel);
    return ninja_river_height_normal_samples(c, x, y, intensity);
}



float3 ninja_river_height_normal_level(Texture2D<float4> tex, SamplerState samp, float2 uv, float offset, float intensity, float4 channel) {
    let c = dot(wp_sample_level(tex, samp, uv, 0.0), channel);
    let x = dot(wp_sample_level(tex, samp, uv + float2(offset, 0.0), 0.0), channel);
    let y = dot(wp_sample_level(tex, samp, uv + float2(0.0, offset), 0.0), channel);
    return ninja_river_height_normal_samples(c, x, y, intensity);
}




float ninja_river_sine_height(float sample_r, float frequency, float weight, float limit, float sine_period, float4 channel) {
    let angle = max(min(sample_r * frequency, limit), -limit);
    let h = sample_r * weight + sin(angle * (6.283185307179586 / sine_period));
    return dot(float4(h), channel);
}

float3 ninja_river_sine_height_normal(Texture2D<float4> tex, SamplerState samp, float2 uv, float offset, float intensity, float4 channel, float frequency, float weight, float limit, float sine_period) {
    let c = ninja_river_sine_height(wp_sample(tex, samp, uv).r, frequency, weight, limit, sine_period, channel);
    let x = ninja_river_sine_height(wp_sample(tex, samp, uv + float2(offset, 0.0)).r, frequency, weight, limit, sine_period, channel);
    let y = ninja_river_sine_height(wp_sample(tex, samp, uv + float2(0.0, offset)).r, frequency, weight, limit, sine_period, channel);
    return ninja_river_height_normal_samples(c, x, y, intensity);
}



float2 ninja_river_tile1_uv(float2 mesh_uv, float2 tile_xy, float tiling, float2 offset, float2 pan, float time) {
    return mesh_uv * (tiling * tile_xy * tile_xy) + offset + pan * time;
}
float2 ninja_river_tile2_uv(float2 mesh_uv, float2 tile_xy, float tiling, float2 pan, float time) {
    return mesh_uv * (tiling * tile_xy) + pan * time;
}



float3 ninja_river_tile_normal(float3 n1, float3 n2, float tile2_mult, float2 velocity, float masked_by_velocity, float density_multiplier, float height_mask) {
    let vmask = max(1.0 - saturate(abs(velocity.x * velocity.y)), 1.0 - masked_by_velocity);
    return (n1 + n2 * tile2_mult) * density_multiplier * vmask * height_mask;
}

struct NinjaRiverNormalTerms {
    float3 combined;
    float flatten_amount;
    float3 additional;
};NinjaRiverNormalTerms ninja_river_normal_terms(float3 base_sim_normal, float3 tile_normal, NinjaRiverFlow flow, float2 velocity, NinjaRiverFlowParams p, float speed_power_const_exponent) {
    let speed = length(velocity);
    let rg = pow(flow.raw.rg, float2(0.45)) * 2.0 - float2(1.0);
    let density_mask = saturate(pow(flow.combined_density, p.density_pow));
    let strength = pow(speed, speed_power_const_exponent) * (p.normal_velocity_boost * 0.5) + p.normal_const;
    let combined = base_sim_normal + tile_normal + float3(rg * density_mask * strength, 1.0);
    let s = saturate(speed);
    return NinjaRiverNormalTerms(combined, 0.5, combined * float3(s, s, 1.0));
}



float ninja_river_edge_mask(float2 uv, float exponent, float horizontal, float vertical, float sine_period) {
    let w = pow(sin(uv * (0.5 * 6.283185307179586 / sine_period)), float2(exponent));
    return min(max(w.x, 1.0 - horizontal), max(w.y, 1.0 - vertical));
}




float ninja_river_wetmap_foam(float wetmap, float raw_flow_b, float edge_mask, float nearest_surface_cm, float foam_color, float detail_pow, float detail_mult) {
    let distance_nonnegative = max(nearest_surface_cm, 0.0);
    var r = 1.0;
    if (distance_nonnegative > 0.0) {
        r = saturate(2.0 / distance_nonnegative);
    }
    let band = edge_mask * (((1.0 - r) * r) * 50.0)
        * (saturate(wetmap) * (1.0 - saturate(pow(wetmap, 0.05))));
    return band * foam_color + band * (pow(raw_flow_b, detail_pow) * detail_mult);
}

struct NinjaRiverColorParams {
    float sim_velocity_mult;
    float sim_velocity_pow;
    float sim_velocity_clamp;
    float flow_velocity_pow;
    float flow_velocity_mult;
    float flow_velocity_clamp;
    float low_velocity_pow;
    float low_velocity_mult;
    float color_mult;
    float color_pow;
    float color_velocity_mult;
    float color_velocity_pow;
    float color_velocity_clamp;
    float color_velocity_fade_distance_cm;
    float foam_color;
    float foam_detail_pow;
    float foam_detail_mult;
};float ninja_river_velocity_flow_color(NinjaRiverSimChannels sim, float flow_b, NinjaRiverColorParams p) {
    let v = abs(sim.velocity.x * sim.velocity.y);
    let drive = min(pow((max(sim.divergence, 0.0) * 2.0 + v * 0.25)
        * p.sim_velocity_mult, p.sim_velocity_pow), p.sim_velocity_clamp);
    return min(pow(drive * flow_b, p.flow_velocity_pow) * p.flow_velocity_mult,
        p.flow_velocity_clamp) + pow(flow_b, p.low_velocity_pow) * p.low_velocity_mult;
}



NinjaRiverFlowParams ninja_lake_flow_params() {
    return NinjaRiverFlowParams(
        0.4,   
        1.3,   
        40.0,  
        float2(1.0, 1.0),
        float2(0.0, -0.008), 
        5.0,   
        0.0,   
        1.0,   
        1.6,   
        80.0,  
        1.0,   
        -0.3,  
        -1.0   
    );
}


NinjaRiverFlowResolved ninja_lake_flow_resolved() {
    return NinjaRiverFlowResolved(1.0, false, 1.0, 1.0, 0.5, 1.0, 0.5, 0.0, float3(0.002), false);
}
NinjaRiverColorParams ninja_lake_color_params() {
    
    
    
    return NinjaRiverColorParams(1.4, 2.4, 5.0, 1.4, 100.0, 100.0, 1.0, 0.0,
        0.5, 1.0, 0.04, 2.0, 10.0, 2000.0, 0.5, 2.0, 8.0);
}



float2 ninja_lake_foam_terms(NinjaRiverSimChannels sim, float flow_b, float density) {
    let c = ninja_lake_color_params();
    let amplified = ninja_river_velocity_flow_color(sim, flow_b, c);
    let body = 0.1875 * amplified * (pow(max(density, 0.0), c.color_pow) * c.color_mult);
    let tint = min(pow(abs(sim.velocity.x * sim.velocity.y), c.color_velocity_pow) * c.color_velocity_mult,
        c.color_velocity_clamp);
    return float2(body, tint);
}








float ninja_dense_wake_coverage_from_raw(NinjaRiverSimChannels sim, float3 raw) {
    let p = ninja_lake_flow_params();
    let r = ninja_lake_flow_resolved();
    let divergence_mask = saturate((1.0 - pow(saturate(-sim.divergence), 0.1)) * 4.0);
    let flow = ninja_river_flow_density(raw, 1.0, 1.0, p, r, divergence_mask);
    return saturate(ninja_lake_foam_terms(sim, flow.masked.b, 1.0).x);
}



float4 ninja_dense_wake_over(float3 color, float opacity, float wake, float3 foam_color) {
    let base = saturate(opacity);
    let w = saturate(wake);
    if (w <= 0.0) { return float4(color, base); }
    let retained = base * (1.0 - w);
    let coverage = w + retained;
    return float4((foam_color * w + color * retained) / coverage, coverage);
}




float3 ninja_river_large_white_color(NinjaRiverSimChannels sim, NinjaRiverFlow flow, NinjaRiverColorParams p, float3 color1, float camera_distance_cm, bool amplify_flow, bool add_velocity, float wetmap_foam, float altitude_luma) {
    var f = flow.masked.b;
    if (amplify_flow) { f = ninja_river_velocity_flow_color(sim, f, p); }
    var result = color1 * (f + pow(flow.combined_density, p.color_pow) * p.color_mult);
    if (add_velocity) {
        let v = min(pow(abs(sim.velocity.x * sim.velocity.y), p.color_velocity_pow)
            * p.color_velocity_mult, p.color_velocity_clamp);
        let fade = 1.0 - saturate((camera_distance_cm - p.color_velocity_fade_distance_cm)
            / p.color_velocity_fade_distance_cm);
        result += float3(v * fade);
    }
    return (result + float3(wetmap_foam)) * altitude_luma;
}

struct NinjaRiverRoughnessParams {
    float flow_mult;
    float flow_clamp;
    float main_roughness;
    float map_tiling;
    float map_clamp;
    float map_pow;
    float map_kill_radius_cm;
};float2 ninja_river_roughness_uv(float2 world_xy_cm, NinjaRiverRoughnessParams p) {
    return world_xy_cm * 0.0001 * p.map_tiling;
}




float ninja_river_large_white_roughness(float sim_density, float masked_flow_b, float final_graph_normal_x, float roughness_tex_r, float pixel_depth_cm, float two_sided_sign, float fluid_sim_roughness_mult, NinjaRiverRoughnessParams p) {
    let detail = min(pow(max(final_graph_normal_x, roughness_tex_r), p.map_pow), p.map_clamp)
        * saturate(pixel_depth_cm * (0.01 / p.map_kill_radius_cm));
    let flow = min(masked_flow_b * p.flow_mult, p.flow_clamp);
    return min(max(sim_density * fluid_sim_roughness_mult, flow + p.main_roughness + detail), two_sided_sign);
}






float ninja_river_medium_white_distance_density(float combined_density, float signed_distance_cm, float radius_cm, float exponent, float multiplier, float high_clamp) {
    let distance_density = min(pow(saturate(radius_cm / signed_distance_cm), exponent) * multiplier, high_clamp);
    return max(combined_density, distance_density);
}



float3 ninja_river_distance_color(float nearest_surface_cm, float radius_cm, float exponent, float multiplier, float high_clamp, float3 hue) {
    let d = max(nearest_surface_cm, 0.0);
    var q = 1.0;
    if (d > 0.0) { q = saturate(radius_cm / d); }
    return hue * min(pow(q, exponent) * multiplier, high_clamp);
}



float ninja_river_clear_tile_strength(float strength, float tile_density, float tile_mask_strength) {
    return strength * (tile_mask_strength * tile_density);
}
float2 ninja_river_clear_tile_uv_scale(float2 tiling, float tile_density, float threshold, float masked_tile) {
    return tiling - float2(round(saturate(tile_density * threshold)) * masked_tile);
}



float ninja_river_clear_water_depth(float scene_depth_without_water_cm, float pixel_depth_cm, float graph_wpo_correction_cm, float soften_depth_range, float soften_exponent) {
    return pow(saturate((scene_depth_without_water_cm - pixel_depth_cm - graph_wpo_correction_cm)
        / soften_depth_range), soften_exponent);
}
float ninja_river_clear_roughness(float raw_roughness, float water_depth_factor) {
    return max(pow(1.0 - water_depth_factor, 10.0), raw_roughness);
}


NinjaRiverFlowParams ninja_river_large_white_1_flow() {
    return NinjaRiverFlowParams(
        2.0, 
        1.2, 
        25.0, 
        float2(1.0, 1.0), 
        float2(-0.005, 0.005), 
        5.0, 
        0.7, 
        1.0, 
        2.0, 
        2000.0, 
        3.0, 
        -10.0, 
        -2.0, 
    );
}
NinjaRiverColorParams ninja_river_large_white_1_color() {
    return NinjaRiverColorParams(
        1.0, 
        10.0, 
        1.0, 
        0.75, 
        2.0, 
        10.0, 
        0.5, 
        0.1, 
        2.0, 
        3.0, 
        0.08, 
        1.0, 
        2.0, 
        10000.0, 
        0.1, 
        0.65, 
        40.0, 
    );
}
NinjaRiverRoughnessParams ninja_river_large_white_1_roughness() {
    return NinjaRiverRoughnessParams(
        1.0, 
        0.2, 
        0.03, 
        0.5, 
        0.1, 
        1.5, 
        200.0, 
    );
}
NinjaRiverFlowParams ninja_river_large_white_2_flow() {
    return NinjaRiverFlowParams(
        2.0, 
        1.2, 
        25.0, 
        float2(1.0, 1.0), 
        float2(-0.005, 0.005), 
        5.0, 
        0.7, 
        1.0, 
        2.0, 
        2000.0, 
        3.0, 
        2.0, 
        4.0, 
    );
}
NinjaRiverColorParams ninja_river_large_white_2_color() {
    return NinjaRiverColorParams(
        1.0, 
        3.0, 
        1.0, 
        0.5, 
        4.0, 
        10.0, 
        0.5, 
        0.25, 
        1.0, 
        2.0, 
        0.05, 
        1.0, 
        0.5, 
        10000.0, 
        0.1, 
        0.5, 
        50.0, 
    );
}
NinjaRiverRoughnessParams ninja_river_large_white_2_roughness() {
    return NinjaRiverRoughnessParams(
        5.0, 
        0.2, 
        0.01, 
        0.5, 
        0.1, 
        1.5, 
        200.0, 
    );
}
NinjaRiverFlowParams ninja_river_large_white_3_flow() {
    return NinjaRiverFlowParams(
        2.0, 
        1.2, 
        25.0, 
        float2(1.0, 1.0), 
        float2(-0.005, 0.005), 
        3.0, 
        0.7, 
        1.0, 
        1.6, 
        2000.0, 
        4.0, 
        2.0, 
        2.0, 
    );
}
NinjaRiverColorParams ninja_river_large_white_3_color() {
    return NinjaRiverColorParams(
        1.0, 
        4.0, 
        1.0, 
        0.3, 
        1.0, 
        10.0, 
        0.5, 
        0.5, 
        -0.5, 
        2.0, 
        0.08, 
        1.0, 
        2.0, 
        10000.0, 
        0.1, 
        0.5, 
        50.0, 
    );
}
NinjaRiverRoughnessParams ninja_river_large_white_3_roughness() {
    return NinjaRiverRoughnessParams(
        10.0, 
        0.2, 
        0.02, 
        0.5, 
        0.1, 
        1.5, 
        200.0, 
    );
}
NinjaRiverFlowParams ninja_river_large_white_4_flow() {
    return NinjaRiverFlowParams(
        1.5, 
        1.5, 
        25.0, 
        float2(1.0, 1.0), 
        float2(-0.005, 0.005), 
        4.0, 
        0.7, 
        10.0, 
        1.6, 
        500.0, 
        2.5, 
        -5.0, 
        -1.0, 
    );
}
NinjaRiverColorParams ninja_river_large_white_4_color() {
    return NinjaRiverColorParams(
        1.0, 
        2.0, 
        1.0, 
        0.5, 
        1.0, 
        10.0, 
        1.0, 
        0.0, 
        -0.5, 
        1.0, 
        0.1, 
        1.0, 
        2.0, 
        10000.0, 
        0.1, 
        1.0, 
        8.0, 
    );
}
NinjaRiverRoughnessParams ninja_river_large_white_4_roughness() {
    return NinjaRiverRoughnessParams(
        2.0, 
        0.2, 
        0.02, 
        0.5, 
        0.1, 
        1.5, 
        200.0, 
    );
}


















float3 ninja_flatten_normal(float3 n, float flatness) {
    return lerp(n, float3(0.0, 0.0, 1.0), flatness);
}




float3 ninja_blend_angle_corrected(float3 base, float3 additional) {
    let b = float3(base.xy, base.z + 1.0);
    let a = float3(-additional.xy, additional.z);
    return normalize(b * dot(b, a) - b.z * a);
}




NinjaRiverFlowResolved ninja_large_white_3_resolved() {
    return NinjaRiverFlowResolved(1.0, false, 1.0, 1.0, 0.5, 1.0, 0.5, 0.0, float3(0.0), false);
}






RiverNinjaSurface ninja_river_shade(float2 uv, float3 world, float3 eye, float pixel_depth, float time, float two_sided_sign) {
    let vd = wp_sample(ninja_vd, ninja_clamp, uv);
    let pd = wp_sample(ninja_pd, ninja_clamp, uv);
    
    let sim = ninja_river_sim_channels(vd, pd, 0.0);
    let p = ninja_river_large_white_3_flow();
    let r = ninja_large_white_3_resolved();
    
    let phases = ninja_river_flow_phases(ninja_river_flow_base_uv(world.xy, time, p, r), time,
        sim.velocity, sim.density, p, r);
    let raw = ninja_river_flow_raw(ninja_flow_map, ninja_wrap, phases);
    
    let flow = ninja_river_large_white_flow(raw, sim.density, 0.0, p, r);
    
    
    let sim_normal = ninja_river_height_normal(ninja_pd, ninja_clamp, uv, 0.005, -8.0,
        float4(0.0, 1.0, 0.0, 0.0));
    
    
    let terms = ninja_river_normal_terms(sim_normal, float3(0.0), flow, sim.velocity, p, 2.0);
    
    
    let normal = ninja_blend_angle_corrected(ninja_flatten_normal(terms.combined, terms.flatten_amount),
        terms.additional);
    let c = ninja_river_large_white_3_color();
    
    
    let nearest = wp_sample(ninja_distance, ninja_clamp, uv).r;
    let wet_foam = ninja_river_wetmap_foam(sim.wetmap, raw.b, 1.0, nearest, c.foam_color,
        c.foam_detail_pow, c.foam_detail_mult);
    
    let camera_distance = distance(world, eye);
    let color = ninja_river_large_white_color(sim, flow, c, authored.ninja_albedo.rgb, camera_distance,
        true, true, select(river_view.ninja_debug.x == 1u, 0.0, wet_foam), 1.0);
    let rp = ninja_river_large_white_3_roughness();
    let rough_r = wp_sample(ninja_roughness_map, ninja_wrap, ninja_river_roughness_uv(world.xy, rp)).r;
    
    let roughness = ninja_river_large_white_roughness(sim.density, flow.masked.b, normal.x, rough_r,
        pixel_depth, two_sided_sign, 0.0, rp);
    
    
    let proximity = 10.0 / max(nearest, 10.0);
    let meniscus = saturate(pixel_depth / 100.0); 
    let distance_coverage = select(river_view.ninja_debug.x == 2u, 1.0, 1.0 - proximity * proximity);
    let opacity = sqrt(saturate(flow.combined_density * 0.5))
        * distance_coverage * meniscus;
    
    
    
    
    
    let wake = ninja_dense_wake_coverage_from_raw(sim, raw) * distance_coverage * meniscus;
    let combined = ninja_dense_wake_over(saturate(color * authored.ninja_foam_color.rgb), opacity, wake, saturate(authored.ninja_foam_color.rgb));
    let foam_roughness = lerp(saturate(roughness), max(saturate(roughness), 0.3), wake);
    return RiverNinjaSurface(1.0, normal, combined.rgb,
        foam_roughness, combined.a, 0.5,
        ninja_lw3_refraction_ior(flow.combined_density, normal, camera_distance));
}

static const float NINJA_LW3_REFRACTION_NULL = 1.005;




float ninja_lw3_refraction_ior(float density, float3 normal, float camera_distance) {
    let fade = 1.0 - saturate((camera_distance - 5000.0) / 10000.0);
    let normal_product = normal.x * normal.y;
    let normal_power = select(normal_product > 2.980233e-8, pow(max(normal_product, 0.0), 0.25), 0.0);
    
    
    
    let source = (density - 0.13 * normal_power) * fade;
    return NINJA_LW3_REFRACTION_NULL + source * (-0.2 * fade);
}


float3 ninja_caustics_volume(float2 uv, float phase) {
    return wp_sample_level(ninja_caustics, ninja_wrap, float3(uv, phase), 0.0).rgb;
}

static const float NINJA_LW3_BEHIND_WATER_SCALE = 1.2;





RiverSlwCoefficients ninja_river_volume_coefficients(float3 color_scale) {
    let scale = select(any(color_scale > float3(0.0)), color_scale, float3(NINJA_LW3_BEHIND_WATER_SCALE));
    return RiverSlwCoefficients(
        float3(0.0025),
        0.01 * float3(0.369231, 0.404353, 1.0),
        0.0,
        scale,
    );
}



float3 ninja_river_color_scale(float2 uv, float3 world, float3 eye, float2 extent, float pixel_depth, float scene_depth, float time) {
    let base_scale = float3(NINJA_LW3_BEHIND_WATER_SCALE); 
    let to_eye = eye - world;
    let eye_distance = length(to_eye);
    let fade = 1.0 - saturate((eye_distance - 3000.0) / 2000.0);
    let gap = scene_depth - pixel_depth;
    if (fade <= 0.0 || gap <= 0.0 || eye_distance <= 0.0) {
        return base_scale;
    }

    
    let offset = -(to_eye.xy / eye_distance) * gap;
    let bed_xy = world.xy + offset;
    let sim_refraction = river_ninja.refraction_ior - NINJA_LW3_REFRACTION_NULL;
    let divergence_uv = uv + offset / extent + float2(0.35 * sim_refraction);
    let caustics_divergence = wp_sample_level(ninja_pd, ninja_clamp, divergence_uv, 0.0).g;

    
    
    let base_uv = bed_xy * 0.0034 + float2(0.35 * caustics_divergence);
    let velocity = clamp(wp_sample_level(ninja_vd, ninja_clamp, uv, 0.0).rg,
        float2(-3.0), float2(3.0));
    let phase0 = frac(time * 1.5);
    let phase1 = frac(time * 1.5 + 0.5);
    let uv0 = (base_uv - velocity * (phase0 - 0.5) + float2(1.0)) * 0.5;
    let uv1 = (base_uv - velocity * (phase1 - 0.5) + float2(1.0)) * 0.5;
    let volume_time = time * 1.2;
    let volume = lerp(ninja_caustics_volume(uv0, volume_time), ninja_caustics_volume(uv1, volume_time), abs((phase0 - 0.5) * 2.0));
    let shallows = saturate(gap * (1.0 - pow(0.5, 0.01)));
    return base_scale + max(float3(0.0), (volume * 8.0 + float3(20.0 * caustics_divergence)) * shallows) * fade;
}




float2 ninja_underwater_distortion(float2 uv, float time) {
    return wp_sample_level(ninja_underwater_noise, ninja_wrap, uv + float2(time * 0.07), 0.0).rg * authored.ninja_optics.y;
}



float3 ninja_underwater_caustics_position(float3 world) {
    let light = normalize(river_view.sun_direction.xyz);
    let axis = cross(float3(0.0, 0.0, 1.0), light);
    let angle = acos(clamp(light.z, -1.0, 1.0)) * (57.29 * 6.28318530718 / 360.0);
    let projection = axis * dot(axis, world);
    let radial = world - projection;
    return projection + radial * cos(angle) + cross(axis, radial) * sin(angle);
}

static const float NINJA_UNDERWATER_VIEW_GAIN = 0.75;

float3 ninja_underwater_color(float3 scene, float depth_cm, float2 uv, int2 pixel) {
    let distance_mix = pow(depth_cm, 0.305) * authored.ninja_optics.x - 0.8;
    let distant_color = authored.ninja_distance_color.rgb;
    let close_color = scene * float3(1.2, 0.137206, 0.161081);
    let depth_color = min(float3(1.0), max(1.0 - distance_mix, 0.5) * float3(0.5, 1.1, 1.0));
    let meniscus = max(20.0 - depth_cm, 0.0) / 20.0 + max(1.0 - max(100.0 - depth_cm, 0.0) / 100.0, 0.6);
    let tinted = (lerp(scene, distant_color, saturate(distance_mix)) + close_color)
        * depth_color * meniscus;

    var caustics = float3(0.0);
    let remaining = max(1.0 - 0.00025 * depth_cm, 0.0);
    if (river_view.up.w > 1.5 && remaining > 0.0 && authored.ninja_optics.w > 0.0) {
        
        
        
        let device_z = wp_load(scene_depth, pixel, 0);
        if (device_z > 0.0) {
            let original_scene_depth = river_scene_depth(device_z);
            let world = river_view.eye.xyz + river_underwater_ray(uv) * original_scene_depth;
            let volume_uv = ninja_underwater_caustics_position(world) * 0.0024
                + float3(0.2, 0.0, 1.4) * river_view.right.w;
            let sample_rgb = wp_sample_level(ninja_underwater_volume, ninja_wrap, volume_uv, depth_cm * 0.002 - 1.0).rgb;
            
            
            
            let shallow = 1.0 - pow(0.25, 0.01);
            let distance_fade = remaining * remaining * remaining * remaining;
            caustics = pow(sample_rgb, float3(0.9)) * (authored.ninja_optics.w * shallow * distance_fade);
            caustics *= authored.ninja_caustics_color.rgb;
        }
    }
    
    
    
    
    
    
    return (tinted + caustics) * (NINJA_UNDERWATER_VIEW_GAIN * authored.ninja_optics.z);
}


float4 river_project_cm(float3 p) {
    let q=p/RIVER_CM_PER_UNIT;
    return mul(float4(q.x,q.z,-q.y,1.0), camera.view_proj);
}

float river_clip_ray(float2 start, float2 step) {
    let inv_factor=0.5*length(step);
    let s=1.0-max(abs(step+start*inv_factor)-inv_factor,float2(0.0))/max(abs(step),float2(1e-8));
    return min(s.x,s.y)/max(inv_factor,1e-8);
}

float4 river_ssr(float3 origin, float3 direction, float scene_depth_cm, float roughness, float2 pixel) {
    let fade=clamp(roughness*(-2.0/0.8)+2.0,0.0,1.0);
    if (fade<=0.0) {return float4(0.0);}
    let view_z=dot(direction,river_view.forward.xyz);
    var distance_cm=min(scene_depth_cm,1000000.0);
    if (view_z<0.0) {distance_cm=min(-0.95*scene_depth_cm/view_z,distance_cm);}
    let start_clip=river_project_cm(origin);
    let end_clip=river_project_cm(origin+direction*distance_cm);
    let start=start_clip.xyz/start_clip.w;
    let end=end_clip.xyz/end_clip.w;
    var ray=end-start;
    if (length(ray.xy)<1e-8) {return float4(0.0);}
    ray*=river_clip_ray(start.xy,ray.xy);
    let depth_clip=river_project_cm(origin+river_view.forward.xyz*distance_cm);
    
    
    
    var steps=16u;
    if (river_view.material_lod.z>0.5) {
        let pixels=length(ray.xy*float2(wp_dims(scene_depth))*0.5);
        steps=uint(clamp(ceil(pixels/2.0),4.0,16.0));
    }
    let tolerance=max(abs(ray.z),(start.z-depth_clip.z/depth_clip.w)*4.0)/float(steps);
    let step=float3(ray.xy*float2(0.5,-0.5),ray.z)/float(steps);
    let jitter=frac(52.9829189*frac(dot(pixel,float2(0.06711056,0.00583715))))-0.5;
    let uvz=float3(start.xy*float2(0.5,-0.5)+0.5,start.z)+step*jitter;
    let hzb_factor=float2(wp_dims(scene_depth))/(float2(wp_dims(reflection_hzb))*2.0);
    var last_diff=0.0;
    for(var i=0u;i<steps;i++) {
        let wp_sample_value=uvz+step*float(i+1u);
        let native_i=i*16u/steps;
        let level=1.0+float(native_i/2u)*(8.0/16.0)*roughness;
        let depth=wp_sample_level(reflection_hzb, scene_sampler, wp_sample_value.xy*hzb_factor, level).r;
        let diff=wp_sample_value.z-depth;
        if (abs(diff+tolerance)<tolerance&&depth!=0.0) {
            let t=clamp(last_diff/(last_diff-diff),0.0,1.0);
            let hit=uvz+step*(float(i)+t);
            let screen=hit.xy*2.0-1.0;
            let edge=clamp(abs(screen)*5.0-4.0,float2(0.0),float2(1.0));
            let weight=clamp(1.0-dot(edge,edge),0.0,1.0)*fade;
            let color=wp_sample_level(scene_color, gf_sampler, hit.xy, 0.0).rgb;
            return float4(color*weight,weight);
        }
        last_diff=diff;
    }
    return float4(0.0);
}









[[vk::binding(0, 5)]] Texture2D<float4> river_sky_rt : register(t0, space5);
[[vk::binding(1, 5)]] Texture2D<float4> river_sky_bk : register(t1, space5);
[[vk::binding(2, 5)]] Texture2D<float4> river_sky_lf : register(t2, space5);
[[vk::binding(3, 5)]] Texture2D<float4> river_sky_ft : register(t3, space5);
[[vk::binding(4, 5)]] Texture2D<float4> river_sky_up : register(t4, space5);
[[vk::binding(5, 5)]] Texture2D<float4> river_sky_dn : register(t5, space5);
[[vk::binding(6, 5)]] SamplerState river_sky_sampler : register(s6, space5);


float2 river_sky_uv(float x, float y) {return clamp(float2(0.5*x+0.5,0.5-0.5*y),float2(0.001),float2(0.999));}
float3 river_map_radiance(float3 d, float roughness) {
    let a=abs(d);
    let lod=roughness*float(wp_levels(river_sky_rt)-1u);
    if (a.x>=a.y&&a.x>=a.z) {
        if (d.x>=0.0) {return wp_sample_level(river_sky_rt, river_sky_sampler, river_sky_uv(-d.y/a.x,d.z/a.x), lod).rgb;}
        return wp_sample_level(river_sky_lf, river_sky_sampler, river_sky_uv(d.y/a.x,d.z/a.x), lod).rgb;
    }
    if (a.y>=a.x&&a.y>=a.z) {
        if (d.y>=0.0) {return wp_sample_level(river_sky_bk, river_sky_sampler, river_sky_uv(d.x/a.y,d.z/a.y), lod).rgb;}
        return wp_sample_level(river_sky_ft, river_sky_sampler, river_sky_uv(-d.x/a.y,d.z/a.y), lod).rgb;
    }
    if (d.z>=0.0) {return wp_sample_level(river_sky_up, river_sky_sampler, river_sky_uv(-d.y/a.z,-d.x/a.z), lod).rgb;}
    return wp_sample_level(river_sky_dn, river_sky_sampler, river_sky_uv(-d.y/a.z,d.x/a.z), lod).rgb;
}



[shader("fragment")]
[[vk::location(0)]] float4 fs_composite(RiverOut wp_input, bool front : SV_IsFrontFace) : SV_Target0 {
    if (wp_input.eye_water.z > 0.5) { discard; }
    let eye = river_view.eye.xyz;
    let pixel_depth = dot(wp_input.world - eye, river_view.forward.xyz); 
    
    let slope = max(abs(ddx_fine(pixel_depth)), abs(ddy_fine(pixel_depth)));

    
    
    let fluid = river_live_field(sim_grid, wp_input.uv);
    let masks = river_surface_masks(river_edge_depth(sim_grid, wp_input.uv, fluid.y), 1.0, wp_input.uv, float2(wp_dims(sim_grid, 0)), 1.0, pixel_depth, 3.0e38);

    
    
    let ninja_on = body.origin.w > 0.5;
    let foam = RiverFoam(float3(0.0, 0.0, 1.0), 0.0, 0.0, 0.0, 0.0, float3(0.0));
    
    var graph_normal = river_window_graph_normal(wp_input, foam, masks.simulation_mask);
    
    river_ninja = RiverNinjaSurface(0.0, float3(0.0, 0.0, 1.0), float3(0.0), 0.0, 0.0, 0.0, 1.0);
    if (ninja_on) {
        river_ninja = ninja_river_shade(wp_input.uv, wp_input.world, eye, pixel_depth, river_view.right.w, select(front, 1.0, -1.0));
        graph_normal = river_ninja_world_normal(graph_normal, river_ninja.normal);
    }
    if (masks.material_mask < 0.3333 || (ninja_on && river_view.ninja_debug.x == 5u)) {
        discard;
    }
    let reflection = river_composite_pass(wp_input.clip, wp_input.world, front, graph_normal, foam, pixel_depth, slope);
    if (reflection.a == 0.0) { discard; }
    return reflection;
}



float4 river_composite_pass(float4 clip, float3 world, bool front, float3 graph_normal, RiverFoam foam, float pixel_depth, float slope) {
    let eye = river_view.eye.xyz;
    
    let two_sided_sign = select(front, 1.0, -1.0);
    let n = graph_normal * two_sided_sign;
    let v = normalize(eye - world);
    let n_dot_v = dot(n, v);
    let p = river_slw_parameters();
    let surface = river_slw_surface(p, n_dot_v, two_sided_sign, pixel_depth);
    
    var attributes = river_foam_attributes(
        RiverFoamAttributes(surface.base_color, surface.roughness, surface.specular, surface.opacity), foam, river_foam_settings());
    if (river_ninja.enabled > 0.5) {
        attributes = river_ninja_attributes(n_dot_v, p.fresnel.x);
    }
    
    



    let size=float2(wp_dims(scene_depth));
    let uv=clamp(clip.xy/size,0.55/size,(size-0.55)/size);
    let behind=river_gather_behind(uv,size,pixel_depth,slope);
    let delta_depth=behind.scene_depth-pixel_depth;
    
    if (delta_depth<=0.0) {return float4(0.0);}
    let roughness=attributes.roughness;
    let mirror=reflect(-v,n);
    let a=roughness*roughness;
    let off_peak=lerp(n, mirror, (1.0-a)*(sqrt(1.0-a)+a));
    var environment=river_map_radiance(off_peak,roughness);
    if (river_view.sun_illuminance.w>0.5) {
        environment=wp_naval_sky_environment_env_radiance(env_map,env_sampler,env,river_slw_render_vector(off_peak),roughness);
    }
    let ssr=river_ssr(world,mirror,pixel_depth,roughness,clip.xy);
    let reflected=ssr.rgb+environment*(1.0-ssr.a);
    let gf=wp_sample_level(preintegrated_gf, gf_sampler, float2(max(0.0,n_dot_v),roughness), 0.0).rg;
    let brdf=river_slw_env_brdf(float3(0.08*attributes.specular),gf);
    return float4(reflected*brdf*clamp(delta_depth*0.02,0.0,1.0),1.0);
}





float3 jka_underwater_spectral_transmission(float path, float range) {
    let ratios = float3(38.0 / 7.5, 38.0 / 22.0, 1.0);
    return exp2(-4.321928 * ratios * max(path, 0.0) / max(range, 0.001));
}

float3 jka_underwater_spectral_medium(float3 scene, float3 tint, float path, float visibility, float eye_depth, float darkening) {
    let transmission = jka_underwater_spectral_transmission(path, visibility);
    let downwelling = jka_underwater_spectral_transmission(eye_depth, darkening);
    return scene * transmission + tint * downwelling * (1.0 - transmission);
}



float river_vertex_height(float2 uv, float3 eye) {
    let local = float3((uv - 0.5) * body.grid.xy, 0.0);
    let world = body.origin.xyz + local;
    return body.origin.z + river_live_grid_wpo(sim_grid, normals_rt, normal_sampler,
        ocean_detail, ocean_sampler, uv, world.xy, distance(world, eye),
        river_view.time.x, local, float3(0.0, 0.0, 1.0), river_motion(river_view.time.z),
        river_wpo_advection(), river_wave_height(), false).z;
}




float4 river_eye_water_at(float3 eye) {
    let uv = (eye.xy - body.origin.xy) / body.grid.xy + 0.5;
    if (any(uv <= float2(0.0)) || any(uv >= float2(1.0))) {
        return float4(0.0);
    }
    let f = river_live_field(sim_grid, uv);
    let masks = river_surface_masks(river_edge_depth(sim_grid, uv, f.y), 1.0, uv, float2(wp_dims(sim_grid)), 1.0, 0.0, 3.0e38);
    let bed = body.origin.z + f.x - f.y;
    if (masks.material_mask < 0.3333 || eye.z < bed) {
        return float4(0.0);
    }
    let cell = floor(uv * body.grid.zw);
    let fraction = uv * body.grid.zw - cell;
    let lo = cell / body.grid.zw;
    let hi = (cell + 1.0) / body.grid.zw;
    let c = river_vertex_height(lo, eye);
    let a = river_vertex_height(hi, eye);
    var top: float = (float)0;
    if (fraction.x >= fraction.y) {
        let b = river_vertex_height(float2(hi.x, lo.y), eye);
        top = c * (1.0 - fraction.x) + b * (fraction.x - fraction.y) + a * fraction.y;
    } else {
        let d = river_vertex_height(float2(lo.x, hi.y), eye);
        top = c * (1.0 - fraction.y) + d * (fraction.y - fraction.x) + a * fraction.x;
    }
    return float4(top, bed, select(eye.z < top, 1.0, 0.0), 0.0);
}



[[vk::binding(1, 0)]] RWStructuredBuffer<Atomic<uint>> river_submerged_args : register(u1, space0);
[[vk::binding(2, 0)]] RWStructuredBuffer<float4> river_eye_result : register(u2, space0);
[[vk::binding(5, 6)]] ConstantBuffer<float4> river_eye_cached : register(b5, space6);
[shader("compute")]
[numthreads(1, 1, 1)]
void classify_river_eye() {
    let result = river_eye_water_at(river_view.eye.xyz);
    river_eye_result[0] = result;
    if (result.z > 0.5) {
        (river_submerged_args[0]).store(3u);
        (river_submerged_args[1]).store(1u);
    }
}

float4 river_hybrid_underside(RiverOut wp_input, float3 graph_normal, RiverFoam foam) {
    let n = -graph_normal;
    let v = normalize(river_view.eye.xyz - wp_input.world);
    let no_v = max(dot(n, v), 0.00002);
    
    let f0 = 0.08 * river_slw_parameters().shading.x;
    var fresnel = f0 + (1.0 - f0) * pow(1.0 - no_v, 5.0);
    if (1.333 * 1.333 * (1.0 - no_v * no_v) > 1.0) { fresnel = 1.0; }
    let size = float2(wp_dims(scene_color));
    let uv = wp_input.clip.xy / size;
    let offset = river_to_view(n).xy * (river_slw_parameters().refraction.x - 1.0) * 0.025;
    var refracted = clamp(uv + offset, 0.5 / size, 1.0 - 0.5 / size);
    let receiver = river_scene_depth(wp_load(scene_depth, int2(refracted * size), 0));
    if (receiver <= dot(wp_input.world - river_view.eye.xyz, river_view.forward.xyz)) { refracted = uv; }
    let transmission = wp_sample_level(scene_color, normal_sampler, refracted, 0.0).rgb;
    
    
    let roughness = lerp(river_slw_parameters().shading.z, river_foam_settings().shading.y, saturate(foam.opacity));
    
    var reflected = float4(0.0);
    if (river_view.material_lod.w > 0.5) {
        reflected = river_ssr(wp_input.world, reflect(-v, n), dot(wp_input.world - river_view.eye.xyz, river_view.forward.xyz), roughness, wp_input.clip.xy);
    }
    let environment = reflected.rgb + authored.underwater.rgb * (1.0 - reflected.a);
    let foam_amount = saturate(foam.opacity);
    let color = lerp(transmission, environment, fresnel);
    return float4(lerp(color, river_foam_settings().base_color.rgb * authored.underwater.rgb, foam_amount), 1.0);
}




struct RiverAudioListener {
    float4 eye;
    float4 foot;
};
[[vk::binding(4, 6)]] ConstantBuffer<RiverAudioListener> river_audio_listener : register(b4, space6);
[shader("vertex")]
float4 vs_river_audio(uint index : SV_VertexID) : SV_Position {
    let xy = float2(float((index << 1u) & 2u), float(index & 2u));
    return float4(xy * 2.0 - 1.0, 0.0, 1.0);
}
[shader("fragment")]
[[vk::location(0)]] float4 fs_river_audio() : SV_Target0 {
    let eye = river_eye_water_at(river_audio_listener.eye.xyz);
    
    
    let foot = river_eye_water_at(river_audio_listener.foot.xyz);
    
    
    let render_eye = river_eye_water_at(river_view.eye.xyz);
    return float4(eye.z, foot.z, render_eye.z, 1.0);
}

struct RiverSubmergedOut {
    float4 clip : SV_Position;
    [[vk::location(0)]] nointerpolation float4 eye_water : TEXCOORD0;
};
[shader("vertex")]
RiverSubmergedOut vs_submerged(uint index : SV_VertexID) {
    var wp_out: RiverSubmergedOut = (RiverSubmergedOut)0;
    let xy = float2(float((index << 1u) & 2u), float(index & 2u));
    wp_out.clip = float4(xy * 2.0 - 1.0, 0.0, 1.0);
    wp_out.eye_water = river_eye_cached;
    if (wp_out.eye_water.z < 0.5) { wp_out.clip = float4(2.0, 2.0, 0.0, 1.0); }
    return wp_out;
}

[[vk::binding(0, 4)]] Texture2D<float4> ninja_underwater_noise : register(t0, space4);
[[vk::binding(1, 4)]] Texture2D<float4> ninja_underwater_gradient : register(t1, space4);
[[vk::binding(2, 4)]] Texture3D<float4> ninja_underwater_volume : register(t2, space4);

float3 river_underwater_ray(float2 uv) {
    let ndc = uv * float2(2.0, -2.0) + float2(-1.0, 1.0);
    return river_view.forward.xyz + river_view.right.xyz * ndc.x / river_view.distortion.x
        + river_view.up.xyz * ndc.y / (river_view.distortion.x * river_view.distortion.y);
}




[shader("fragment")]
[[vk::location(0)]] float4 fs_submerged(RiverSubmergedOut wp_input) : SV_Target0 {
    if (wp_input.eye_water.z < 0.5) { discard; }
    let size = float2(wp_dims(scene_depth));
    let uv = wp_input.clip.xy / size;
    let pixel = int2(wp_input.clip.xy);
    let scene = wp_load(scene_color, pixel, 0);
    if (authored.underwater_depth.y > 1.5 && river_view.up.w > 0.5) {
        let distorted_uv = clamp(uv + ninja_underwater_distortion(uv, river_view.right.w),
            0.5 / size, 1.0 - 0.5 / size);
        let distorted_pixel = int2(distorted_uv * size);
        let distorted_scene = wp_sample_level(scene_color, normal_sampler, distorted_uv, 0.0).rgb;
        let distorted_depth = river_scene_depth(wp_load(scene_depth, distorted_pixel, 0));
        return float4(ninja_underwater_color(distorted_scene, distorted_depth, uv, pixel), scene.a);
    }
    let ray = river_underwater_ray(uv);
    var end = river_scene_depth(wp_load(scene_depth, pixel, 0));
    for (var axis = 0u; axis < 2u; axis += 1u) {
        if (abs(ray[axis]) > 1e-8) {
            let side = body.origin[axis] + sign(ray[axis]) * body.grid[axis] * 0.5;
            end = min(end, max((side - river_view.eye[axis]) / ray[axis], 0.0));
        }
    }
    
    
    let eye_depth = max(wp_input.eye_water.x - river_view.eye.z, 0.0);
    let path = end * length(ray);
    
    
    let medium = jka_underwater_spectral_medium(
        scene.rgb, authored.underwater.rgb, path,
        authored.underwater.w, eye_depth, authored.underwater_depth.x);
    
    if (authored.underwater_depth.y > 0.5) {
        let near_surface = 1.0 - smoothstep(0.0, 24.0, eye_depth);
        return float4(lerp(medium, medium * 0.88 + authored.underwater.rgb * 0.12, near_surface), scene.a);
    }
    return float4(medium, scene.a);
}



[shader("fragment")]
[[vk::location(0)]] float4 fs_river_wire(RiverOut wp_input) : SV_Target0 {
    return float4(0.0, 1.0, 0.7, 1.0);
}


[shader("fragment")]
[[vk::location(0)]] float4 fs_river_wire_masked(RiverOut wp_input) : SV_Target0 {
    let fluid = river_live_field(sim_grid, wp_input.uv);
    let masks = river_surface_masks(river_edge_depth(sim_grid, wp_input.uv, fluid.y), 1.0, wp_input.uv, float2(wp_dims(sim_grid, 0)), 1.0, 0.0, 3.0e38);
    if (masks.material_mask < 0.3333) {
        discard;
    }
    return float4(0.0, 1.0, 0.7, 1.0);
}





uint river_pack_normal(float3 n) {
    var p = n.xy / (abs(n.x) + abs(n.y) + abs(n.z));
    if (n.z < 0.0) {
        p = (float2(1.0) - abs(p.yx)) * select(p >= float2(0.0), float2(1.0), float2(-1.0));
    }
    return wp_pack_snorm(p);
}
float3 river_unpack_normal(uint packed) {
    if (packed == 0u) { return float3(0.0, 0.0, 1.0); }
    let e = wp_unpack_snorm(packed);
    var n = float3(e, 1.0 - abs(e.x) - abs(e.y));
    let t = max(-n.z, 0.0);
    n.x += select(n.x >= 0.0, -t, t);
    n.y += select(n.y >= 0.0, -t, t);
    return normalize(n);
}













struct RiverFar {
    float4 origin;
    int4 lattice;
    float4 lod;
    float4 window;
    uint4 format;
};struct RiverFarInstance {
    float4 translation;
    uint4 packed;
    float4 scale;
    float4 ambient;
    float4 directed;
};[[vk::binding(10, 1)]] ConstantBuffer<RiverFar> river_far : register(b10, space1);
[[vk::binding(11, 1)]] StructuredBuffer<int> far_slots : register(t11, space1);
[[vk::binding(12, 1)]] StructuredBuffer<float4> far_surface : register(t12, space1);

[[vk::binding(13, 1)]] StructuredBuffer<uint> far_normals : register(t13, space1);
[[vk::binding(14, 1)]] StructuredBuffer<RiverFarInstance> far_instances : register(t14, space1);


int river_far_index(int2 cell) {
    if (any(cell < int2(0)) || any(cell >= river_far.lattice.xy)) { return -1; }
    let tile = uint2(cell) >> uint2(uint(river_far.lattice.w));
    let slot = far_slots[tile.y * uint(river_far.lattice.z) + tile.x];
    if (slot < 0) { return -1; }
    let size = uint(river_far.lod.w);
    let lane = uint2(cell) & uint2(size - 1u);
    return slot * int(size * size) + int(lane.y * size + lane.x);
}
float4 river_far_load(int2 cell) {
    let i = river_far_index(cell);
    if (i < 0) { return float4(0.0); }
    return far_surface[uint(i)];
}
float3 river_far_normal_load(int2 cell) {
    let i = river_far_index(cell);
    if (i < 0) { return float3(0.0, 0.0, 1.0); }
    if (river_far.format.x != 0u) { return river_unpack_normal(far_normals[uint(i)]); }
    let w = uint(i) * 4u;
    return asfloat(uint3(far_normals[w], far_normals[w + 1u], far_normals[w + 2u]));
}

float4 river_far_field(float2 world_xy) {
    let position = (world_xy - river_far.origin.xy) / river_far.origin.w - float2(0.5);
    let cell = int2(floor(position));
    let f = position - float2(cell);
    let a = river_far_load(cell);
    let b = river_far_load(cell + int2(1, 0));
    let c = river_far_load(cell + int2(0, 1));
    let d = river_far_load(cell + int2(1, 1));
    return lerp(lerp(a, b, f.x), lerp(c, d, f.x), f.y);
}

float4 river_far_edge_row(int2 cell) {
    return float4(river_edge_wet(river_far_load(cell + int2(-1, 0))), river_edge_wet(river_far_load(cell)),
        river_edge_wet(river_far_load(cell + int2(1, 0))), river_edge_wet(river_far_load(cell + int2(2, 0))));
}
float river_far_edge_depth(float2 world_xy, float depth) {
    let position = (world_xy - river_far.origin.xy) / river_far.origin.w - float2(0.5);
    let cell = int2(floor(position));
    let inner = river_edge_wet(river_far_load(cell)) + river_edge_wet(river_far_load(cell + int2(1, 0)))
        + river_edge_wet(river_far_load(cell + int2(0, 1))) + river_edge_wet(river_far_load(cell + int2(1, 1)));
    if (inner > 3.5) { return depth; }
    if (inner < 0.5) { return 0.0; }
    let coverage = river_edge_blend(position - float2(cell), river_far_edge_row(cell + int2(0, -1)),
        river_far_edge_row(cell), river_far_edge_row(cell + int2(0, 1)), river_far_edge_row(cell + int2(0, 2)));
    return select(coverage >= 0.5, depth, 0.0);
}

float3 river_far_base_normal(float2 world_xy) {
    let position = (world_xy - river_far.origin.xy) / river_far.origin.w - float2(0.5);
    let cell = int2(floor(position));
    let f = position - float2(cell);
    let a = river_far_normal_load(cell);
    let b = river_far_normal_load(cell + int2(1, 0));
    let c = river_far_normal_load(cell + int2(0, 1));
    let d = river_far_normal_load(cell + int2(1, 1));
    return lerp(lerp(a, b, f.x), lerp(c, d, f.x), f.y);
}







float river_far_dry_vertex_height(float2 world_xy, float2 quad_size, float own) {
    for (var ring = 0; ring < 3; ring++) {
        let step = quad_size * float(1 << uint(ring));
        var sum = 0.0;
        var count = 0.0;
        for (var y = -1; y <= 1; y++) { for (var x = -1; x <= 1; x++) {
            if (x == 0 && y == 0) { continue; }
            let at = world_xy + float2(float(x), float(y)) * step;
            let cell = int2(floor((at - river_far.origin.xy) / river_far.origin.w));
            let s = river_far_load(cell);
            if (s.y > 1e-8) {
                sum += s.x;
                count += 1.0;
            }
        }}
        if (count > 0.0) { return sum / count; }
    }
    return own;
}

struct RiverFarMorph {
    float3 position;
    float lod_factor;
};RiverFarMorph river_far_morph(float3 original, float2 morph_origin, float lod_level, float lod_scale, float2 quad_size, float height_lod_factor) {
    var position = original;
    let distance_to_vert = distance(position.xy, river_view.eye.xy);
    var lod_factor = saturate(distance_to_vert / (lod_scale * pow(2.0, lod_level)) - 1.0);
    lod_factor = saturate(height_lod_factor + lod_factor);
    let grid4 = 4.0 * quad_size;
    let local = position.xy - morph_origin;
    let offset = frac(local / grid4) - float2(0.5);
    let min_radius = 0.26;
    if (abs(offset.x) < min_radius) { position.x += offset.x * lod_factor * grid4.x; }
    if (abs(offset.y) < min_radius) { position.y += offset.y * lod_factor * grid4.y; }
    return RiverFarMorph(position, lod_factor);
}

struct RiverFarOut {
    float4 clip : SV_Position;
    [[vk::location(0)]] float3 world : TEXCOORD0;
    [[vk::location(1)]] nointerpolation float4 ambient : TEXCOORD1;
    [[vk::location(2)]] nointerpolation float4 directed : TEXCOORD2;
    [[vk::location(3)]] nointerpolation float eye_under : TEXCOORD3;
    [[vk::location(4)]] nointerpolation float2 lod : TEXCOORD4;
};[shader("vertex")]
RiverFarOut vs_far([[vk::location(0)]] float2 position : TEXCOORD0, uint instance_index : SV_InstanceID) {
    let instance = far_instances[instance_index];
    let packed = instance.packed.x;
    let lod_level = float(packed & 0xFFu);
    let should_morph = ((packed >> 8u) & 1u) != 0u && river_far.lod.y > 0.5;
    let can_morph_twice = ((packed >> 9u) & 1u) != 0u;
    let density = (packed >> 10u) & 0x1Fu;
    
    let quads = max(1u, uint(river_far.lod.z) >> density);
    let scale = instance.scale.xy;
    let quad_size = scale / float(quads);
    var p = float3(position * scale, 0.0) + instance.translation.xyz;
    if (should_morph) {
        let corner = instance.translation.xy - scale * 0.5;
        var m = river_far_morph(p, corner, lod_level, river_far.lod.x, quad_size, instance.scale.z);
        if (m.lod_factor >= 1.0 && can_morph_twice) {
            m = river_far_morph(m.position, corner, lod_level + 1.0, river_far.lod.x, quad_size * 2.0, 0.0);
        }
        p = m.position;
    }
    
    
    let world_xy = p.xy;
    let up = float3(0.0, 0.0, 1.0);
    let rest = float3(world_xy, river_far.origin.z);
    let camera_distance = distance(rest, river_view.eye.xyz);
    var fluid = river_far_field(world_xy);
    if (fluid.y <= 1e-8) {
        fluid.x = river_far_dry_vertex_height(world_xy, quad_size, fluid.x);
    }
    let normal = river_far_base_normal(world_xy);
    let detail = river_wave_vertex(ocean_detail, ocean_sampler, world_xy, fluid.zw, normal, river_view.time.x, river_wpo_advection());
    let wave_height = river_advected_height(detail.a, length(fluid.zw), camera_distance, river_wave_height());
    var world = river_grid_displacement(fluid, normal, wave_height, rest, up, river_motion(river_view.time.z), false);
    
    {
        let position = (world_xy - river_far.origin.xy) / river_far.origin.w - float2(0.5);
        let cell = int2(floor(position));
        let a = river_far_load(cell);
        let b = river_far_load(cell + int2(1, 0));
        let c = river_far_load(cell + int2(0, 1));
        let d = river_far_load(cell + int2(1, 1));
        world += up * river_lip_lift(a, b, c, d, fluid.x, river_far.origin.w);
    }
    let map = world / RIVER_CM_PER_UNIT;
    var wp_out: RiverFarOut = (RiverFarOut)0;
    wp_out.clip = mul(float4(map.x, map.z, -map.y, 1.0), camera.view_proj);
    wp_out.world = world;
    wp_out.lod = float2(lod_level, float(density));
    wp_out.ambient = instance.ambient;
    wp_out.directed = instance.directed;
    
    let at_eye = river_far_field(river_view.eye.xy);
    let surface = river_far.origin.z + at_eye.x;
    wp_out.eye_under = select(at_eye.y > 1e-8 && river_view.eye.z < surface && river_view.eye.z > surface - at_eye.y, 1.0, 0.0);
    return wp_out;
}



struct RiverFarPixel {
    float3 graph_normal;
    float material_mask;
    bool outside_window;
};RiverFarPixel river_far_pixel(float3 world, float pixel_depth, RiverFoam foam) {
    let world_xy = world.xy;
    let time = river_view.time.x;
    let fluid = river_far_field(world_xy);
    
    let masks = river_surface_masks(river_far_edge_depth(world_xy, fluid.y), 1.0, float2(0.5), float2(1.0e6), 1.0, pixel_depth, 3.0e38);
    let base = river_far_base_normal(world_xy);
    let wpo = river_wave_fragment_lod(ocean_detail, ocean_sampler, world_xy, fluid.zw, base, time, river_wpo_advection(), river_view.material_lod.xy).xyz;
    let detail = river_wave_fragment_lod(ocean_detail, ocean_sampler, world_xy, fluid.zw, base, time, river_detail_advection(), river_view.material_lod.xy).xyz;
    let graph_normal = river_surface_normal(base, wpo, detail, length(fluid.zw), river_motion(river_view.time.z), river_wave_height(),
        foam.normal, foam.total, river_foam_settings().shading.x, masks.simulation_mask);
    
    let inside = all(world_xy > river_far.window.xy) && all(world_xy < river_far.window.zw);
    return RiverFarPixel(graph_normal, masks.material_mask, !inside);
}

[shader("fragment")]
[[vk::location(0)]] float4 fs_far(RiverFarOut wp_input, bool front : SV_IsFrontFace) : SV_Target0 {
    return river_far_shade(wp_input, front, false);
}
[shader("fragment")]
[[vk::location(0)]] float4 fs_far_fused(RiverFarOut wp_input, bool front : SV_IsFrontFace) : SV_Target0 {
    return river_far_shade(wp_input, front, true);
}
float4 river_far_shade(RiverFarOut wp_input, bool front, bool fused) {
    let eye = river_view.eye.xyz;
    let pixel_depth = dot(wp_input.world - eye, river_view.forward.xyz);
    let slope = max(abs(ddx_fine(pixel_depth)), abs(ddy_fine(pixel_depth)));
    let foam = RiverFoam(float3(0.0, 0.0, 1.0), 0.0, 0.0, 0.0, 0.0, float3(0.0));
    let pixel = river_far_pixel(wp_input.world, pixel_depth, foam);
    if (!pixel.outside_window || pixel.material_mask < 0.3333 || wp_input.eye_under > 0.5) {
        discard;
    }
    let base = river_base_pass(wp_input.clip, wp_input.world, front, pixel.graph_normal, foam, pixel_depth, slope, wp_input.ambient, wp_input.directed, float3(0.0));
    if (fused) {
        let reflection = river_composite_pass(wp_input.clip, wp_input.world, front, pixel.graph_normal, foam, pixel_depth, slope);
        return float4(base.rgb + reflection.rgb, base.a);
    }
    return base;
}




[shader("fragment")]
[[vk::location(0)]] float4 fs_far_wire(RiverFarOut wp_input) : SV_Target0 {
    let fluid = river_far_field(wp_input.world.xy);
    let masks = river_surface_masks(river_far_edge_depth(wp_input.world.xy, fluid.y), 1.0, float2(0.5), float2(1.0e6), 1.0, 0.0, 3.0e38);
    let inside = all(wp_input.world.xy > river_far.window.xy) && all(wp_input.world.xy < river_far.window.zw);
    if (inside || masks.material_mask < 0.3333) {
        discard;
    }
    return river_far_lod_colour(wp_input);
}

[shader("fragment")]
[[vk::location(0)]] float4 fs_far_wire_full(RiverFarOut wp_input) : SV_Target0 {
    return river_far_lod_colour(wp_input);
}
float4 river_far_lod_colour(RiverFarOut wp_input) {
    let colours = wp_array_3a8654484e(
        float3(1.0, 0.2, 0.2), float3(1.0, 0.6, 0.1), float3(1.0, 1.0, 0.2), float3(0.3, 1.0, 0.3),
        float3(0.2, 0.9, 1.0), float3(0.3, 0.4, 1.0), float3(0.8, 0.3, 1.0), float3(1.0, 1.0, 1.0));
    return float4(colours[min(uint(wp_input.lod.x), 7u)], 1.0);
}

[shader("fragment")]
[[vk::location(0)]] float4 fs_composite_far(RiverFarOut wp_input, bool front : SV_IsFrontFace) : SV_Target0 {
    let eye = river_view.eye.xyz;
    let pixel_depth = dot(wp_input.world - eye, river_view.forward.xyz);
    let slope = max(abs(ddx_fine(pixel_depth)), abs(ddy_fine(pixel_depth)));
    let foam = RiverFoam(float3(0.0, 0.0, 1.0), 0.0, 0.0, 0.0, 0.0, float3(0.0));
    let pixel = river_far_pixel(wp_input.world, pixel_depth, foam);
    if (!pixel.outside_window || pixel.material_mask < 0.3333 || wp_input.eye_under > 0.5) {
        discard;
    }
    let reflection = river_composite_pass(wp_input.clip, wp_input.world, front, pixel.graph_normal, foam, pixel_depth, slope);
    if (reflection.a == 0.0) { discard; }
    return reflection;
}

static const float RIVER_SPRAY_ALPHA_LUT[108] = {0.0,0.024570561945438385,0.09175187349319458,0.19174835085868835,0.3147644102573395,0.4510045349597931,0.59067302942276,0.7239746451377869,0.8411132097244263,0.9322937726974487,0.9877204298973083,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,0.994965136051178,0.9750226140022278,0.9454430937767029,0.9073152542114258,0.8617271780967712,0.8097676634788513,0.7525249719619751,0.691087007522583,0.6265429258346558,0.5599803924560547,0.4924885630607605,0.4251554608345032,0.35906916856765747,0.2953186631202698,0.23499184846878052,0.1791776418685913,0.12896400690078735,0.08543926477432251,0.04969233274459839,0.02281099557876587,0.005884230136871338,5.960464477539063e-08};
static const uint RIVER_SPRAY_ALPHA_COUNT = 108u;
static const float RIVER_SPRAY_SIZE_LUT[98] = {0.0,0.04432586953043938,0.09070748835802078,0.13848356902599335,0.18699286878108978,0.23557406663894653,0.2835659086704254,0.33030709624290466,0.3751363754272461,0.4173924922943115,0.4564140737056732,0.4916512370109558,0.5247067809104919,0.5563344359397888,0.5865646600723267,0.6154276728630066,0.6429539918899536,0.6691738367080688,0.6941177248954773,0.7178159356117249,0.740298867225647,0.7615969181060791,0.7817404866218567,0.8007599115371704,0.8186854124069214,0.8355475664138794,0.8513767719268799,0.8662033081054688,0.8800574541091919,0.8929696679115295,0.9049705266952515,0.9160900115966797,0.9263587594032288,0.9358070492744446,0.9444653391838074,0.9523639678955078,0.9595332145690918,0.9660035371780396,0.9718053340911865,0.9769689440727234,0.9815247058868408,0.9855029582977295,0.9889342784881592,0.9918488264083862,0.9942770004272461,0.9962493181228638,0.9977959394454956,0.9989473819732666,0.9997339248657227,1.0001236200332642,0.9997587203979492,0.9985748529434204,0.996568500995636,0.9937363862991333,0.9900749921798706,0.9855810403823853,0.9802510738372803,0.9740816950798035,0.9670695066452026,0.9592111110687256,0.9505031108856201,0.9409421682357788,0.9305248260498047,0.9192476868629456,0.9071073532104492,0.8941004276275635,0.8802235722541809,0.8654733300209045,0.849846363067627,0.8333390951156616,0.8159483671188354,0.7976707220077515,0.7785026431083679,0.7584407925605774,0.7374818921089172,0.7156223654747009,0.6928589344024658,0.6691881418228149,0.6446065902709961,0.6191109418869019,0.5926977396011353,0.5653636455535889,0.5371052026748657,0.5079190731048584,0.47780174016952515,0.4467499256134033,0.4147602319717407,0.3818292021751404,0.34795355796813965,0.3131297826766968,0.27735447883605957,0.2406243085861206,0.20293575525283813,0.1642855405807495,0.12467032670974731,0.08408653736114502,0.04253119230270386,3.5762786865234375e-07};
static const uint RIVER_SPRAY_SIZE_COUNT = 98u;
static const float RIVER_SPRAY_LIFETIME = 0.5;
static const float RIVER_SPRAY_REFERENCE_FOV = 1.4281480067421144;
static const float2 RIVER_SPRAY_SIZE_RANGE = float2(30.0,75.0);
static const float2 RIVER_SPRAY_ROTATION_RANGE = float2(0.0,360.0);
static const float2 RIVER_SPRAY_ROTATION_RATE = float2(-180.0,180.0);
static const float2 RIVER_SPRAY_NEAR_FAR = float2(500.0,10000.0);
static const float3 RIVER_SPRAY_GRAVITY = float3(0.0,0.0,-980.0);
static const float3 RIVER_SPRAY_BUOYANCY = float3(0.0,0.0,100.0);
static const float2 RIVER_SPRAY_SPEED_GATE = float2(50.0,200.0);
static const float3 RIVER_SPRAY_BASE_COLOR = float3(0.608430027961731,0.6782609820365906,0.6444460153579712);
static const int RIVER_SPRAY_HIDDEN = -999;
static const int RIVER_SPRAY_REJECTION_SAMPLES = 1;
static const int RIVER_SPRAY_SEED_FLOAT = 83030449;
static const int RIVER_SPRAY_SEED_VECTOR2 = 83030450;
static const int RIVER_SPRAY_SEED_RECYCLER = 83030451;
static const float4 RIVER_SPRAY_CRITERIA[4] = {float4(1.0,3.0,0.0,0.0),float4(0.0,0.0,0.0,0.0),float4(0.001,0.05,5.0,0.0),float4(0.0,0.0,0.0,0.0)};
static const float4 RIVER_SPRAY_EMISSION = float4(1.0,1.0,0.1,0.0);
static const float3 RIVER_SPRAY_SPAWN_VELOCITY = float3(100.0,1.0,1.0);
static const float4 RIVER_SPRAY_MATERIAL = float4(0.25,0.5,1.0,0.7);
static const float4 RIVER_SPRAY_MASK = float4(0.3,0.5,1.25,-5.0);




struct RiverSprayParticle {
    float4 position_age;
    float4 velocity_lifetime;
    float4 size;
    float4 misc;
    int4 state;
};
static const int RIVER_SPRAY_DO_RECYCLE = 1;
static const int RIVER_SPRAY_DO_REJECTION = 2;



float3 river_spray_rand3(int s1, int s2, int s3, int s4) {
    let packed = s4 | asint(asuint(s3) << 16u);
    var v = asuint(int3(s1, s2, packed)) * 1664525u + 1013904223u;
    v.x += v.y * v.z; v.y += v.z * v.x; v.z += v.x * v.y;
    v.x += v.y * v.z; v.y += v.z * v.x; v.z += v.x * v.y;
    return float3((v >> uint3(8u)) & uint3(0x00ffffffu)) / 16777216.0;
}
float4 river_spray_rand4(int s1, int s2, int s3, int s4) {
    var v = asuint(int4(s4, s1, s2, s3)) * 1664525u + 1013904223u;
    v.x += v.y * v.w; v.y += v.z * v.x; v.z += v.x * v.y; v.w += v.y * v.z;
    v.x += v.y * v.w; v.y += v.z * v.x; v.z += v.x * v.y; v.w += v.y * v.z;
    return float4((v >> uint4(8u)) & uint4(0x00ffffffu)) / 16777216.0;
}



float river_spray_alpha(float normalized_age) {
    var lut = RIVER_SPRAY_ALPHA_LUT;
    let last = RIVER_SPRAY_ALPHA_COUNT - 1u;
    let t = saturate(normalized_age) * float(last);
    let a = min(uint(floor(t)), last);
    let b = min(a + 1u, last);
    return lerp(lut[a], lut[b], frac(t));
}
float river_spray_size_scale(float normalized_age) {
    var lut = RIVER_SPRAY_SIZE_LUT;
    let last = RIVER_SPRAY_SIZE_COUNT - 1u;
    let t = saturate(normalized_age) * float(last);
    let a = min(uint(floor(t)), last);
    let b = min(a + 1u, last);
    return lerp(lut[a], lut[b], frac(t));
}


bool river_spray_finite3(float3 v) {
    return all((asuint(v) & uint3(0x7f800000u)) != uint3(0x7f800000u));
}







[[vk::binding(0, 6)]] StructuredBuffer<RiverSprayParticle> river_spray_particles : register(t0, space6);
[[vk::binding(1, 6)]] Texture2D<float4> river_spray_noise : register(t1, space6);
[[vk::binding(2, 6)]] Texture2D<float4> river_spray_normals : register(t2, space6);
[[vk::binding(3, 6)]] SamplerState river_spray_sampler : register(s3, space6);

struct RiverSprayOut {
    float4 clip : SV_Position;
    [[vk::location(0)]] float2 uv : TEXCOORD0;
    [[vk::location(1)]] float3 world : TEXCOORD1;
    [[vk::location(2)]] nointerpolation float2 alpha_random : TEXCOORD2;
    [[vk::location(3)]] nointerpolation float3 tangent_right : TEXCOORD3;
    [[vk::location(4)]] nointerpolation float3 tangent_up : TEXCOORD4;
};

[shader("vertex")]
RiverSprayOut vs_spray(uint vertex : SV_VertexID, uint instance : SV_InstanceID) {
    var wp_out: RiverSprayOut = (RiverSprayOut)0;
    let p = river_spray_particles[instance];
    var corners = wp_array_0b58d1317d(float2(0.0, 0.0), float2(1.0, 0.0), float2(0.0, 1.0),
                                      float2(1.0, 0.0), float2(1.0, 1.0), float2(0.0, 1.0));
    let uv = corners[vertex % 6u];
    let alpha = river_spray_alpha(p.misc.y); 
    if (p.state.x != 0 || !river_spray_finite3(p.position_age.xyz) || alpha <= 0.0) {
        wp_out.clip = float4(2.0, 2.0, 2.0, 1.0); 
        return wp_out;
    }
    
    
    let camera_right = river_view.right.xyz;
    let camera_up = -river_view.up.xyz;
    let rotation = p.misc.x / 180.0 * 3.14159265358979;
    let s = sin(rotation);
    let c = cos(rotation);
    let right = camera_up * s + camera_right * c;
    let up = camera_up * c - camera_right * s;
    let size = abs(p.size.xy);
    let world = p.position_age.xyz + size.x * (uv.x - 0.5) * right + size.y * (uv.y - 0.5) * up;
    let map = world / RIVER_CM_PER_UNIT;
    wp_out.clip = mul(float4(map.x, map.z, -map.y, 1.0), camera.view_proj);
    wp_out.uv = uv;
    wp_out.world = world;
    wp_out.alpha_random = float2(alpha, p.misc.z);
    wp_out.tangent_right = right;
    wp_out.tangent_up = up;
    return wp_out;
}


float river_spray_sphere_mask(float2 a, float2 b, float radius, float hardness) {
    let normalized = length(a - b) / max(0.00001, radius);
    return saturate((1.0 - normalized) / max(1.0 - hardness, 0.00001));
}

[shader("fragment")]
[[vk::location(0)]] float4 fs_spray(RiverSprayOut wp_input) : SV_Target0 {
    let m = RIVER_SPRAY_MATERIAL; 
    let k = RIVER_SPRAY_MASK;     
    
    let noise_uv = wp_input.uv * m.z + float2(wp_input.alpha_random.y);
    let noise = wp_sample(river_spray_noise, river_spray_sampler, noise_uv).r;
    let normal_map = wp_sample(river_spray_normals, river_spray_sampler, noise_uv).xy;
    let mask_uv = wp_input.uv + float2((noise - m.w) * m.y);
    let opacity = river_spray_sphere_mask(mask_uv, float2(0.5), k.x, k.y) * m.x * wp_input.alpha_random.x;
    if (opacity <= 0.0) {
        discard;
    }
    
    
    
    let x = (wp_input.uv.x - 0.5) * 2.0;
    let y = (wp_input.uv.y - 0.5) * 2.0;
    let z2 = k.z * k.z - x * x - y * y;
    var base = float3(0.0, 0.0, 1.0);
    if (z2 >= 0.0) {
        base = float3(x, y, sqrt(z2));
    }
    let wp_sample_value = normal_map * 2.0 - 1.0;
    let detail = float3(wp_sample_value, sqrt(saturate(1.0 - dot(wp_sample_value, wp_sample_value))));
    let flattened = lerp(detail, float3(0.0, 0.0, 1.0), k.w);
    let t = float3(base.xy, base.z + 1.0);
    let u = float3(-flattened.xy, flattened.z);
    let tangent_normal = normalize(normalize(t * dot(t, u) - (base.z + 1.0) * u));
    
    let facing = -river_view.forward.xyz;
    let n = normalize(wp_input.tangent_right * tangent_normal.x + wp_input.tangent_up * tangent_normal.y + facing * tangent_normal.z);

    let diffuse_color = RIVER_SPRAY_BASE_COLOR; 
    var indirect: float3 = (float3)0;
    if (river_view.sun_illuminance.w > 0.5) {
        indirect = river_slw_sky_indirect(wp_naval_sky_environment_env_irradiance(env_map, env_sampler, env, river_slw_render_vector(n)));
    } else {
        
        let uv = (wp_input.world.xy - body.origin.xy) / body.grid.xy + 0.5;
        let ambient = wp_sample_level(ambient_texture, ambient_sampler, uv, 0.0);
        let directed = wp_sample_level(directed_texture, ambient_sampler, uv, 0.0);
        indirect = river_slw_classic_indirect(ambient, directed, n);
    }
    let l = river_view.sun_direction.xyz;
    let map_position = wp_input.world / RIVER_CM_PER_UNIT;
    let shadow = cascaded_shadow_visibility(float3(map_position.x, map_position.z, -map_position.y), river_slw_render_vector(n));
    let sun = river_view.sun_illuminance.rgb * shadow * max(0.25 + 0.5 * dot(n, l), 0.0);
    let color = diffuse_color * indirect + diffuse_color * (1.0 / 3.14159265358979) * sun;
    return float4(color, saturate(opacity));
}

func wp_array_070a0c395f(a0: float2, a1: float2, a2: float2, a3: float2) -> float2[4] { var a: float2[4] = {a0, a1, a2, a3}; return a; }
func wp_array_3a8654484e(a0: float3, a1: float3, a2: float3, a3: float3, a4: float3, a5: float3, a6: float3, a7: float3) -> float3[8] { var a: float3[8] = {a0, a1, a2, a3, a4, a5, a6, a7}; return a; }
func wp_array_50997ab861(a0: float, a1: float, a2: float, a3: float, a4: float, a5: float, a6: float, a7: float, a8: float, a9: float, a10: float, a11: float, a12: float, a13: float, a14: float, a15: float, a16: float, a17: float, a18: float, a19: float, a20: float, a21: float, a22: float, a23: float, a24: float, a25: float, a26: float, a27: float, a28: float, a29: float, a30: float, a31: float, a32: float, a33: float, a34: float, a35: float, a36: float, a37: float, a38: float, a39: float, a40: float, a41: float, a42: float, a43: float, a44: float, a45: float, a46: float, a47: float, a48: float, a49: float, a50: float, a51: float, a52: float, a53: float, a54: float, a55: float, a56: float, a57: float, a58: float, a59: float, a60: float, a61: float, a62: float, a63: float, a64: float, a65: float, a66: float, a67: float, a68: float, a69: float, a70: float, a71: float, a72: float, a73: float, a74: float, a75: float, a76: float, a77: float, a78: float, a79: float, a80: float, a81: float, a82: float, a83: float, a84: float, a85: float, a86: float, a87: float, a88: float, a89: float, a90: float, a91: float, a92: float, a93: float, a94: float, a95: float, a96: float, a97: float, a98: float, a99: float, a100: float, a101: float, a102: float, a103: float, a104: float, a105: float, a106: float, a107: float) -> float[108] { var a: float[108] = {a0, a1, a2, a3, a4, a5, a6, a7, a8, a9, a10, a11, a12, a13, a14, a15, a16, a17, a18, a19, a20, a21, a22, a23, a24, a25, a26, a27, a28, a29, a30, a31, a32, a33, a34, a35, a36, a37, a38, a39, a40, a41, a42, a43, a44, a45, a46, a47, a48, a49, a50, a51, a52, a53, a54, a55, a56, a57, a58, a59, a60, a61, a62, a63, a64, a65, a66, a67, a68, a69, a70, a71, a72, a73, a74, a75, a76, a77, a78, a79, a80, a81, a82, a83, a84, a85, a86, a87, a88, a89, a90, a91, a92, a93, a94, a95, a96, a97, a98, a99, a100, a101, a102, a103, a104, a105, a106, a107}; return a; }
func wp_array_d7e4a0e0cc(a0: float, a1: float, a2: float, a3: float, a4: float, a5: float, a6: float, a7: float, a8: float, a9: float, a10: float, a11: float, a12: float, a13: float, a14: float, a15: float, a16: float, a17: float, a18: float, a19: float, a20: float, a21: float, a22: float, a23: float, a24: float, a25: float, a26: float, a27: float, a28: float, a29: float, a30: float, a31: float, a32: float, a33: float, a34: float, a35: float, a36: float, a37: float, a38: float, a39: float, a40: float, a41: float, a42: float, a43: float, a44: float, a45: float, a46: float, a47: float, a48: float, a49: float, a50: float, a51: float, a52: float, a53: float, a54: float, a55: float, a56: float, a57: float, a58: float, a59: float, a60: float, a61: float, a62: float, a63: float, a64: float, a65: float, a66: float, a67: float, a68: float, a69: float, a70: float, a71: float, a72: float, a73: float, a74: float, a75: float, a76: float, a77: float, a78: float, a79: float, a80: float, a81: float, a82: float, a83: float, a84: float, a85: float, a86: float, a87: float, a88: float, a89: float, a90: float, a91: float, a92: float, a93: float, a94: float, a95: float, a96: float, a97: float) -> float[98] { var a: float[98] = {a0, a1, a2, a3, a4, a5, a6, a7, a8, a9, a10, a11, a12, a13, a14, a15, a16, a17, a18, a19, a20, a21, a22, a23, a24, a25, a26, a27, a28, a29, a30, a31, a32, a33, a34, a35, a36, a37, a38, a39, a40, a41, a42, a43, a44, a45, a46, a47, a48, a49, a50, a51, a52, a53, a54, a55, a56, a57, a58, a59, a60, a61, a62, a63, a64, a65, a66, a67, a68, a69, a70, a71, a72, a73, a74, a75, a76, a77, a78, a79, a80, a81, a82, a83, a84, a85, a86, a87, a88, a89, a90, a91, a92, a93, a94, a95, a96, a97}; return a; }
func wp_array_d3c7648f2f(a0: float4, a1: float4, a2: float4, a3: float4) -> float4[4] { var a: float4[4] = {a0, a1, a2, a3}; return a; }
func wp_array_0b58d1317d(a0: float2, a1: float2, a2: float2, a3: float2, a4: float2, a5: float2) -> float2[6] { var a: float2[6] = {a0, a1, a2, a3, a4, a5}; return a; }
