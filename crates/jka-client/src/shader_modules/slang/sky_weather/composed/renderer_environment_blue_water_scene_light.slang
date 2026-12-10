// WP05 composed source translation; no native compiler/reflection results yet.
// Origin: sky_weather.renderer.environment.blue_water_scene.wgsl.light
// Original upstream licenses apply (vendor/blue-water-sea-and-sky/LICENSE and shader notices).
// Matrices: transposed Slang representation, row_major ABI; WGSL M*v = mul(v,M).
typedef uint4 DjkArray_uint4_4[4];
uint2 djk_dimensions(Texture2D<float4> tex, uint lod = 0) { uint w,h, levels; tex.GetDimensions(lod,w,h,levels); return uint2(w,h); }
float4 djk_load(Texture2D<float4> tex, int2 coord, int lod) { return tex.Load(int3(coord,lod)); }
uint2 djk_dimensions(Texture2D<float> tex, uint lod = 0) { uint w,h, levels; tex.GetDimensions(lod,w,h,levels); return uint2(w,h); }
float djk_load(Texture2D<float> tex, int2 coord, int lod) { return tex.Load(int3(coord,lod)); }
uint2 djk_dimensions(Texture2DArray<float> tex, uint lod = 0) { uint w,h,layers, levels; tex.GetDimensions(lod,w,h,layers,levels); return uint2(w,h); }
float djk_load(Texture2DArray<float> tex, int2 coord, int layer, int lod) { return tex.Load(int4(coord,layer,lod)); }

[[vk::binding(2, 0)]] Texture2D<float4> scene_color;

[[vk::binding(1, 0)]] Texture2D<float> scene_depth;

struct Frame {
    row_major float4x4 inverse_vp;
    float4 eye;
    float4 viewport;
    float4 options;
    float4 moon_light;
    float4 moon_mode;
    float4 gain;
};

[[vk::binding(0, 0)]] ConstantBuffer<Frame> frame;

float4 world_at(int2 pixel) {
 let q=clamp(pixel,int2(0),int2(djk_dimensions(scene_depth))-1);
 let d=djk_load(scene_depth,q,0);
 let uv=(float2(q)+0.5)*frame.viewport.zw;
 let clip=mul(float4(uv.x*2.-1.,1.-uv.y*2.,d,1.), frame.inverse_vp);
 return float4(clip.xyz/clip.w,select(d>0., 1., 0.));
}

// Device depth of an on-screen pixel; -1 off screen (never a surface).
float depth_at(int2 pixel) {
 let q=clamp(pixel,int2(0),int2(djk_dimensions(scene_depth))-1);
 return select(all(q==pixel), djk_load(scene_depth,q,0), -1.);
}

// See blue_water_scene.wgsl step_along: pick the side whose depths stay planar with this pixel.
float3 step_along(int2 pixel, int2 axis, float3 centre, float d0) {
 let f1=depth_at(pixel+axis);let f2=depth_at(pixel+axis*2);
 let b1=depth_at(pixel-axis);let b2=depth_at(pixel-axis*2);
 let ef=select(f1>0., select(f2>0., abs(2.*f1-f2-d0), abs(f1-d0)), 1e9);
 let eb=select(b1>0., select(b2>0., abs(2.*b1-b2-d0), abs(b1-d0)), 1e9);
 if (ef<=eb) {return world_at(pixel+axis).xyz-centre;}
 return centre-world_at(pixel-axis).xyz;
}

struct SkyEnvironment {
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
};

[[vk::binding(2, 2)]] ConstantBuffer<SkyEnvironment> env;

struct CloudShadow {
    float3 sun_direction;
    float strength;
    float2 wind_offset;
    float2 camera;
    float size;
    float enabled;
    float2 padding;
    float4 clearing;
};

static const float EXTENT = 40000.0;

float3 shadow_uv(CloudShadow params, float3 position) {
    let sun = params.sun_direction;
    let ground = position.xz - sun.xz * (position.y / max(sun.y, 0.02));
    let edge = max(abs(ground.x - params.camera.x), abs(ground.y - params.camera.y)) / (EXTENT / 2.0);
    return float3((ground - params.wind_offset) / EXTENT, edge);
}

float clear_berth(CloudShadow params, float3 position, float shadow) {
    if (params.clearing.w <= 0.0) {
        return shadow;
    }
    let clear = 1.0 - smoothstep(params.clearing.z, params.clearing.w, distance(position.xz, params.clearing.xy));
    return lerp(shadow, 1.0, clear);
}

static const float EDGE = 0.15;

static const float FLOOR = 0.0;

float shade(CloudShadow params, float value, float edge) {
    let t = clamp((edge - 1.0) / (1.0 - EDGE - 1.0), 0.0, 1.0);
    let fade = t * t * (3.0 - 2.0 * t);
    return lerp(1.0, lerp(FLOOR, 1.0, value), params.strength * fade * params.enabled);
}

float cloud_shadow(Texture2D<float4> map, SamplerState map_sampler, CloudShadow params, float3 position) {
    let at = shadow_uv(params, position);
    let size = params.size;
    let coord = at.xy * size - 0.5;
    let base = floor(coord);
    let f = coord - base;
    let f2 = f * f;
    let f3 = f2 * f;
    let one = 1.0 - f;
    let w0 = one * one * one / 6.0;
    let w1 = (f3 * 3.0 - f2 * 6.0 + 4.0) / 6.0;
    let w2 = (f3 * -3.0 + f2 * 3.0 + f * 3.0 + 1.0) / 6.0;
    let w3 = f3 / 6.0;
    let g0 = w0 + w1;
    let g1 = w2 + w3;
    let p0 = (base - 0.5 + w1 / g0) / size;
    let p1 = (base + 1.5 + w3 / g1) / size;
    let a = map.SampleLevel(map_sampler, float2(p1.x, p1.y), 0.0).r;
    let b = map.SampleLevel(map_sampler, float2(p0.x, p1.y), 0.0).r;
    let c = map.SampleLevel(map_sampler, float2(p1.x, p0.y), 0.0).r;
    let d = map.SampleLevel(map_sampler, float2(p0.x, p0.y), 0.0).r;
    return clear_berth(params, position, shade(params, lerp(lerp(a, b, g0.x), lerp(c, d, g0.x), g0.y), at.z));
}

[[vk::binding(0, 1)]] Texture2D<float4> shadow_map;

[[vk::binding(1, 1)]] SamplerState shadow_sampler;

[[vk::binding(2, 1)]] ConstantBuffer<CloudShadow> shadow;

[[vk::binding(3, 0)]] Texture2D<float4> world_mask;

[[vk::binding(5, 0)]] Texture2D<float4> world_sky_normals;

[[vk::binding(4, 0)]] Texture2D<float4> world_mask_depth;

float3 sky_normal_decode(float2 e) {
 var n=float3(e,1.-abs(e.x)-abs(e.y));
 let t=max(-n.z,0.);
 n.x+=select(n.x>=0., -t, t);n.y+=select(n.y>=0., -t, t);
 return normalize(n);
}

static const float CUBEUV_R1 = 0.8;

static const float CUBEUV_R0 = 1.0;

static const float CUBEUV_M1 = -1.0;

static const float CUBEUV_M0 = -2.0;

static const float CUBEUV_R4 = 0.4;

static const float CUBEUV_M4 = 2.0;

static const float CUBEUV_R5 = 0.305;

static const float CUBEUV_M5 = 3.0;

static const float CUBEUV_R6 = 0.21;

static const float CUBEUV_M6 = 4.0;

float cube_uv_roughness_to_mip(float roughness) {
    if (roughness >= CUBEUV_R1) {
        return (CUBEUV_R0 - roughness) * (CUBEUV_M1 - CUBEUV_M0) / (CUBEUV_R0 - CUBEUV_R1) + CUBEUV_M0;
    } else if (roughness >= CUBEUV_R4) {
        return (CUBEUV_R1 - roughness) * (CUBEUV_M4 - CUBEUV_M1) / (CUBEUV_R1 - CUBEUV_R4) + CUBEUV_M1;
    } else if (roughness >= CUBEUV_R5) {
        return (CUBEUV_R4 - roughness) * (CUBEUV_M5 - CUBEUV_M4) / (CUBEUV_R4 - CUBEUV_R5) + CUBEUV_M4;
    } else if (roughness >= CUBEUV_R6) {
        return (CUBEUV_R5 - roughness) * (CUBEUV_M6 - CUBEUV_M5) / (CUBEUV_R5 - CUBEUV_R6) + CUBEUV_M5;
    }
    return -2.0 * log2(1.16 * roughness);
}

float cube_uv_face(float3 direction) {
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

static const float CUBEUV_MIN_MIP_LEVEL = 4.0;

float2 cube_uv_face_uv(float3 direction, float face) {
    float2 uv = {};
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

static const float CUBEUV_MIN_TILE_SIZE = 16.0;

float2 cube_uv_texel(float3 direction, float mip_int_in, float max_mip) {
    var face = cube_uv_face(direction);
    let filter_int = max(CUBEUV_MIN_MIP_LEVEL - mip_int_in, 0.0);
    let mip_int = max(mip_int_in, CUBEUV_MIN_MIP_LEVEL);
    let face_size = exp2(mip_int);
    var uv = cube_uv_face_uv(direction, face) * (face_size - 2.0) + 1.0;
    if (face > 2.0) {
        uv.y += face_size;
        face -= 3.0;
    }
    uv.x += face * face_size;
    uv.x += filter_int * 3.0 * CUBEUV_MIN_TILE_SIZE;
    uv.y += 4.0 * (exp2(max_mip) - face_size);
    return uv;
}

float4 cube_uv_bilinear_rgba(Texture2D<float4> atlas, SamplerState atlas_sampler, float2 texel_size, float max_mip, float3 direction, float mip_int) {
    let uv = cube_uv_texel(direction, mip_int, max_mip) * texel_size;
    return atlas.SampleLevel(atlas_sampler, uv, 0.0);
}

float4 env_radiance_and_clear(Texture2D<float4> atlas, SamplerState atlas_sampler, SkyEnvironment env, float3 direction, float roughness) {
    let mip = clamp(cube_uv_roughness_to_mip(roughness), CUBEUV_M0, env.max_mip);
    let mip_f = frac(mip);
    let mip_int = floor(mip);
    let color0 = cube_uv_bilinear_rgba(atlas, atlas_sampler, env.texel_size, env.max_mip, direction, mip_int);
    if (mip_f == 0.0) {
        return color0;
    }
    let color1 = cube_uv_bilinear_rgba(atlas, atlas_sampler, env.texel_size, env.max_mip, direction, mip_int + 1.0);
    return lerp(color0, color1, mip_f);
}

float3 env_radiance(Texture2D<float4> atlas, SamplerState atlas_sampler, SkyEnvironment env, float3 direction, float roughness) {
    return env_radiance_and_clear(atlas, atlas_sampler, env, direction, roughness).rgb;
}

static const float PI = 3.141592653589793;

float3 env_irradiance(Texture2D<float4> atlas, SamplerState atlas_sampler, SkyEnvironment env, float3 normal) {
    return env_radiance(atlas, atlas_sampler, env, normal, 1.0) * PI;
}

[[vk::binding(0, 2)]] Texture2D<float4> env_map;

[[vk::binding(1, 2)]] SamplerState env_sampler;

struct CsmFrame {
    row_major float4x4 view_proj[4];
    float4 split_depths;
    float4 light_direction_enabled;
    float4 params;
    float4 camera_forward;
    float4 cascade_texel_sizes;
    float4 bevy_params;
    uint4 dynamic_coverage[4];
};

[[vk::binding(2, 3)]] ConstantBuffer<CsmFrame> csm;

[[vk::binding(0, 3)]] Texture2DArray<float> csm_depth;

[[vk::binding(1, 3)]] SamplerComparisonState csm_sampler;

float filtered_csm_depth(float2 uv, int layer, float depth) {
 let step=float2(0.5)/float2(djk_dimensions(csm_depth));
 let a=csm_depth.SampleCmpLevelZero(csm_sampler, float3(uv+float2(-step.x,-step.y), float(layer)), depth);
 let b=csm_depth.SampleCmpLevelZero(csm_sampler, float3(uv+float2( step.x,-step.y), float(layer)), depth);
 let c=csm_depth.SampleCmpLevelZero(csm_sampler, float3(uv+float2(-step.x, step.y), float(layer)), depth);
 let d=csm_depth.SampleCmpLevelZero(csm_sampler, float3(uv+float2( step.x, step.y), float(layer)), depth);
 return (a+b+c+d)*0.25;
}

float moon_csm_cascade(float3 world, float3 normal, int index) {
 let n=normalize(normal);
 let light=normalize(csm.light_direction_enabled.xyz);
 let offset=n*(csm.bevy_params.y*csm.cascade_texel_sizes[uint(index)])
           -light*csm.bevy_params.x;
 let clip=mul(float4(world+offset,1.), csm.view_proj[uint(index)]);
 if (clip.w<=0.) {return 1.;}
 let ndc=clip.xyz/clip.w;
 if (any(abs(ndc.xy)>float2(1.)) || ndc.z<=0. || ndc.z>=1.) {return 1.;}
 let uv=ndc.xy*float2(0.5,-0.5)+float2(0.5);
 let static_visibility=filtered_csm_depth(uv,index,ndc.z);
 if (csm.params.w<=1.5) {return static_visibility;}

 let moving_visibility=filtered_csm_depth(uv,index+5,ndc.z);
 return min(static_visibility,moving_visibility);
}

float moon_csm_visibility(float3 world, float3 normal) {
 if (csm.light_direction_enabled.w<0.5) {return 1.;}
 let depth=max(dot(world-frame.eye.xyz,normalize(csm.camera_forward.xyz)),0.);
 var i=0;
 if (depth>csm.split_depths.x) {i=1;}
 if (depth>csm.split_depths.y) {i=2;}
 if (depth>csm.split_depths.z) {i=3;}
 if (depth>csm.split_depths[uint(i)]) {return 1.;}
 var visibility=moon_csm_cascade(world,normal,i);
 if (i<3) {
  let end=csm.split_depths[uint(i)];
  let start=(1.-csm.bevy_params.z)*end;
  if (depth>=start) {
   let next=moon_csm_cascade(world,normal,i+1);
   visibility=lerp(visibility,next,clamp((depth-start)/max(end-start,1e-5),0.,1.));
  }
 }
 return lerp(1.,visibility,clamp(csm.params.z,0.,1.));
}

float3 sky_gain_calibrated(float3 full, float3 neutral, float now_y, float4 params) {
 let mode=uint(params.x+0.5);
 if (mode==0u) {return full;}
 let day_t=clamp((now_y+0.10)/0.30,0.,1.);
 let day=day_t*day_t*(3.-2.*day_t);
 if (mode==1u) {return lerp(full,neutral,day);}
 if (params.z<0.5) {return neutral;}
 let ref_t=clamp((params.y+0.10)/0.30,0.,1.);
 let ref_day=ref_t*ref_t*(3.-2.*ref_t);
 let ratio=clamp(lerp(0.10,1.,day)/lerp(0.10,1.,ref_day),0.15,2.);
 let tint=full/max(dot(full,float3(0.2126,0.7152,0.0722)),1e-4);
 return neutral*ratio*lerp(tint,float3(1.),day);
}

[shader("fragment")]
float4 light(float4 p : SV_Position) : SV_Target0 {
 let pixel=int2(p.xy);let color=djk_load(scene_color,pixel,0);let depth=djk_load(scene_depth,pixel,0);
 let uv=p.xy*frame.viewport.zw;let clip=mul(float4(uv.x*2.-1.,1.-uv.y*2.,depth,1.), frame.inverse_vp);
 let world=clip.xyz/clip.w;
 let dx=step_along(pixel,int2(1,0),world,depth);
 let dy=step_along(pixel,int2(0,1),world,depth);
 let cross_n=cross(dx,dy);
 if (depth<=0. || dot(cross_n,cross_n)<1e-12) {return color;}
 var normal=normalize(cross_n);if (dot(normal,frame.eye.xyz-world)<0.) {normal=-normal;}

 let moon_active=frame.moon_mode.x>0.5;
 let light_direction=select(moon_active, frame.moon_light.xyz, env.light_direction);
 let light_color=select(moon_active, float3(0.70,0.82,1.), env.light_color);
 let light_intensity=select(moon_active, frame.moon_light.w, env.light_intensity);
 let shade=select(frame.options.y>0.5, cloud_shadow(shadow_map,shadow_sampler,shadow,world), 1.);

 let mask_pixel=clamp(pixel,int2(0),int2(djk_dimensions(world_mask))-1);
 let policy=djk_load(world_mask,mask_pixel,0);
 let mask=policy.r;

 var sky_normal=normal;
 if (frame.eye.w>0.5 && abs(mask-0.125)>0.06) {
  let encoded=djk_load(world_sky_normals,pixel,0).rg;
  let prepass_depth=djk_load(world_mask_depth,mask_pixel,0).r;
  let radial=distance(world,frame.eye.xyz)*frame.moon_mode.z;
  if (all(abs(encoded)<=float2(1.001)) && abs(prepass_depth-radial)<=max(0.5,radial*0.001)) {
   sky_normal=sky_normal_decode(encoded);
   if (dot(sky_normal,frame.eye.xyz-world)<0.) {sky_normal=-sky_normal;}
  }
 }

 let lit_model=frame.moon_mode.w>0.5 && abs(mask-0.125)<0.06;

 let facing_code=policy.g*255.;
 // Others use the same curve from the smooth BSP normal (flat depth normal when the
 // static prepass supplied none): a raw N.L facet made every terrain triangle its own shade.
 let incidence=smoothstep(0.,0.3,dot(sky_normal,light_direction));
 let facing=select(abs(mask-0.125)<0.06 && facing_code>25.5 && facing_code<126.5, clamp((facing_code-26.)/100.,0.,1.), incidence);
 var gain=float3(lerp(1.,shade,facing*0.7));
 if (frame.options.x>0. && !lit_model) {

  let ambient=env_irradiance(env_map,env_sampler,env,sky_normal)/3.14159265;
  let sky_incidence=max(dot(sky_normal,light_direction),0.);

  var moon_visibility=1.;
  if (frame.options.w>0.5 && sky_incidence>0.) {
   moon_visibility=moon_csm_visibility(world,sky_normal);
  }
  let direct=light_color*light_intensity*sky_incidence*shade*moon_visibility;

  let sky_gain=sky_gain_calibrated(clamp(ambient*0.5+direct*0.2,float3(0.03),float3(4.)),gain,
   select(moon_active, -1., light_direction.y),frame.gain);
  gain=lerp(gain,sky_gain,frame.options.x);
 }
 let footprint=max(length(dx),length(dy));let expected=max(distance(world,frame.eye.xyz)*4./min(frame.viewport.x,frame.viewport.y),0.01);
 gain=lerp(float3(1.),gain,1.-smoothstep(expected*4.,expected*12.,footprint));
 return float4(color.rgb*gain*(1.+frame.options.z),color.a);
}
