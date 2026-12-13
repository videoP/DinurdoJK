#import naval_clouds::shadow::{CloudShadow, cloud_shadow}
#import naval_sky::environment::{SkyEnvironment, env_irradiance}
struct Frame { inverse_vp:mat4x4<f32>,eye:vec4<f32>,viewport:vec4<f32>,options:vec4<f32>,moon_light:vec4<f32>,moon_mode:vec4<f32>,gain:vec4<f32> }
@group(0) @binding(0) var<uniform> frame:Frame;
@group(0) @binding(1) var scene_depth:texture_depth_2d;
@group(0) @binding(2) var scene_color:texture_2d<f32>;
// Depth-prepass policy mask: R 0.25 / 0.75 = lightmapped world, 0.125 = model.
@group(0) @binding(3) var world_mask:texture_2d<f32>;
// Prepass radial depth (JKA units): grass, water and other main-pass-only
// surfaces in front of the marked world must still receive the live light.
@group(0) @binding(4) var world_mask_depth:texture_2d<f32>;
@group(0) @binding(5) var world_sky_normals:texture_2d<f32>;
@group(1) @binding(0) var shadow_map:texture_2d<f32>;
@group(1) @binding(1) var shadow_sampler:sampler;
@group(1) @binding(2) var<uniform> shadow:CloudShadow;
@group(2) @binding(0) var env_map:texture_2d<f32>;
@group(2) @binding(1) var env_sampler:sampler;
@group(2) @binding(2) var<uniform> env:SkyEnvironment;
// Same uniform ABI and depth array as the JKA cascaded-shadow receiver.
struct CsmFrame {
 view_proj:array<mat4x4<f32>,4>,
 split_depths:vec4<f32>,
 light_direction_enabled:vec4<f32>,
 params:vec4<f32>,
 camera_forward:vec4<f32>,
 cascade_texel_sizes:vec4<f32>,
 bevy_params:vec4<f32>,
 dynamic_coverage:array<vec4<u32>,4>,
};
@group(3) @binding(0) var csm_depth:texture_depth_2d_array;
@group(3) @binding(1) var csm_sampler:sampler_comparison;
@group(3) @binding(2) var<uniform> csm:CsmFrame;

// Four bilinear depth comparisons soften cascade texel steps without another
// shadow pass or texture. Keep this fullscreen path cheaper than the world's
// nine-comparison Castano filter.
fn filtered_csm_depth(uv:vec2<f32>, layer:i32, depth:f32)->f32 {
 let step=vec2<f32>(0.5)/vec2<f32>(textureDimensions(csm_depth));
 let a=textureSampleCompareLevel(csm_depth,csm_sampler,uv+vec2(-step.x,-step.y),layer,depth);
 let b=textureSampleCompareLevel(csm_depth,csm_sampler,uv+vec2( step.x,-step.y),layer,depth);
 let c=textureSampleCompareLevel(csm_depth,csm_sampler,uv+vec2(-step.x, step.y),layer,depth);
 let d=textureSampleCompareLevel(csm_depth,csm_sampler,uv+vec2( step.x, step.y),layer,depth);
 return (a+b+c+d)*0.25;
}

fn moon_csm_cascade(world:vec3<f32>, normal:vec3<f32>, index:i32)->f32 {
 let n=normalize(normal);
 let light=normalize(csm.light_direction_enabled.xyz);
 let offset=n*(csm.bevy_params.y*csm.cascade_texel_sizes[u32(index)])
           -light*csm.bevy_params.x;
 let clip=csm.view_proj[u32(index)]*vec4<f32>(world+offset,1.);
 if clip.w<=0. {return 1.;}
 let ndc=clip.xyz/clip.w;
 if any(abs(ndc.xy)>vec2<f32>(1.)) || ndc.z<=0. || ndc.z>=1. {return 1.;}
 let uv=ndc.xy*vec2<f32>(0.5,-0.5)+vec2<f32>(0.5);
 let static_visibility=filtered_csm_depth(uv,index,ndc.z);
 if csm.params.w<=1.5 {return static_visibility;}
 // Entity-caster CSM stores movers in slices 5..8. When static-world
 // casters are enabled, they remain in slices 0..3 as well.
 let moving_visibility=filtered_csm_depth(uv,index+5,ndc.z);
 return min(static_visibility,moving_visibility);
}
fn moon_csm_visibility(world:vec3<f32>,normal:vec3<f32>)->f32 {
 if csm.light_direction_enabled.w<0.5 {return 1.;}
 let depth=max(dot(world-frame.eye.xyz,normalize(csm.camera_forward.xyz)),0.);
 var i=0i;
 if depth>csm.split_depths.x {i=1i;}
 if depth>csm.split_depths.y {i=2i;}
 if depth>csm.split_depths.z {i=3i;}
 if depth>csm.split_depths[u32(i)] {return 1.;}
 var visibility=moon_csm_cascade(world,normal,i);
 if i<3 {
  let end=csm.split_depths[u32(i)];
  let start=(1.-csm.bevy_params.z)*end;
  if depth>=start {
   let next=moon_csm_cascade(world,normal,i+1);
   visibility=mix(visibility,next,clamp((depth-start)/max(end-start,1e-5),0.,1.));
  }
 }
 return mix(1.,visibility,clamp(csm.params.z,0.,1.));
}
fn sky_gain_calibrated(full:vec3<f32>,neutral:vec3<f32>,now_y:f32,params:vec4<f32>)->vec3<f32> {
 let mode=u32(params.x+0.5);
 if mode==0u {return full;}
 let day_t=clamp((now_y+0.10)/0.30,0.,1.);
 let day=day_t*day_t*(3.-2.*day_t);
 if mode==1u {return mix(full,neutral,day);}
 if params.z<0.5 {return neutral;}
 let ref_t=clamp((params.y+0.10)/0.30,0.,1.);
 let ref_day=ref_t*ref_t*(3.-2.*ref_t);
 let ratio=clamp(mix(0.10,1.,day)/mix(0.10,1.,ref_day),0.15,2.);
 let tint = full / select(max(dot(full,vec3<f32>(0.2126,0.7152,0.0722)),1e-4), 0.03, params.w > 0.5);
 return min(neutral * ratio * mix(tint, vec3<f32>(1.0), day), vec3<f32>(4.0));
}
@vertex fn vertex(@builtin(vertex_index) i:u32)->@builtin(position) vec4<f32> {
 let p=array<vec2<f32>,3>(vec2<f32>(-1.,-1.),vec2<f32>(3.,-1.),vec2<f32>(-1.,3.));return vec4<f32>(p[i],0.,1.);
}
// World position of a pixel of the single-sample copy; w is 0 where there is no surface.
fn world_at(pixel:vec2<i32>)->vec4<f32> {
 let q=clamp(pixel,vec2<i32>(0),vec2<i32>(textureDimensions(scene_depth))-1);
 let d=textureLoad(scene_depth,q,0);
 let uv=(vec2<f32>(q)+0.5)*frame.viewport.zw;
 let clip=frame.inverse_vp*vec4<f32>(uv.x*2.-1.,1.-uv.y*2.,d,1.);
 return vec4<f32>(clip.xyz/clip.w,select(0.,1.,d>0.));
}
// Device depth of an on-screen pixel; -1 off screen (never a surface).
fn depth_at(pixel:vec2<i32>)->f32 {
 let q=clamp(pixel,vec2<i32>(0),vec2<i32>(textureDimensions(scene_depth))-1);
 return select(-1.,textureLoad(scene_depth,q,0),all(q==pixel));
}
// The step to the neighbour on this pixel's own surface. dpdx/dpdy mix the foreground and background of a 2 x 2 quad at
// a silhouette. Reversed-Z device depth is linear in screen space across a plane, so the side whose next two depths
// extrapolate to this pixel's depth lies on the same surface. (Nearest-neighbour picking flipped sides pixel by pixel
// along creases, leaving a dotted line of wrong normals that the cloud-shadow facing term left unshadowed.)
// Both candidates point the way the pixel index grows, so the cross product keeps its handedness.
fn step_along(pixel:vec2<i32>,axis:vec2<i32>,centre:vec3<f32>,d0:f32)->vec3<f32> {
 let f1=depth_at(pixel+axis);let f2=depth_at(pixel+axis*2);
 let b1=depth_at(pixel-axis);let b2=depth_at(pixel-axis*2);
 let ef=select(1e9,select(abs(f1-d0),abs(2.*f1-f2-d0),f2>0.),f1>0.);
 let eb=select(1e9,select(abs(b1-d0),abs(2.*b1-b2-d0),b2>0.),b1>0.);
 if ef<=eb {return world_at(pixel+axis).xyz-centre;}
 return centre-world_at(pixel-axis).xyz;
}
fn sky_normal_decode(e:vec2<f32>)->vec3<f32> {
 var n=vec3(e,1.-abs(e.x)-abs(e.y));
 let t=max(-n.z,0.);
 n.x+=select(t,-t,n.x>=0.);n.y+=select(t,-t,n.y>=0.);
 return normalize(n);
}
// RGB is the sky/cloud gain; A is the lightning factor. Keeping them separate
// preserves the original arithmetic in the single-sample entry point.
fn lighting_gain(p:vec4<f32>)->vec4<f32> {
 let pixel=vec2<i32>(p.xy);let depth=textureLoad(scene_depth,pixel,0);
 let uv=p.xy*frame.viewport.zw;let clip=frame.inverse_vp*vec4<f32>(uv.x*2.-1.,1.-uv.y*2.,depth,1.);
 let world=clip.xyz/clip.w;
 let dx=step_along(pixel,vec2<i32>(1,0),world,depth);
 let dy=step_along(pixel,vec2<i32>(0,1),world,depth);
 let cross_n=cross(dx,dy);
 if depth<=0. || dot(cross_n,cross_n)<1e-12 {return vec4<f32>(1.);}
 var normal=normalize(cross_n);if dot(normal,frame.eye.xyz-world)<0. {normal=-normal;}
 // At night the direct key is the authored or phase-derived moon, not
 // Sky::light's selected solar source. The environment remains indirect fill.
 let moon_active=frame.moon_mode.x>0.5;
 let light_direction=select(env.light_direction,frame.moon_light.xyz,moon_active);
 let light_color=select(env.light_color,vec3<f32>(0.70,0.82,1.),moon_active);
 let light_intensity=select(env.light_intensity,frame.moon_light.w,moon_active);
 let shade=select(1.,cloud_shadow(shadow_map,shadow_sampler,shadow,world),frame.options.y>0.5);
 // Fullscreen lighting always uses its own original screen-space policy.
 // The BSP lightmap bake does not suppress or supply its intensity.
 let mask_pixel=clamp(pixel,vec2<i32>(0),vec2<i32>(textureDimensions(world_mask))-1);
 let policy=textureLoad(world_mask,mask_pixel,0);
 let mask=policy.r;
 // Only the matching static world prepass can supply smooth lighting/bias
 // normals. Models, movers and main-pass-only depth writers retain geometric
 // normals. A foreground model replaces policy/depth but not this MRT slot.
 var sky_normal=normal;
 if frame.eye.w>0.5 && abs(mask-0.125)>0.06 {
  let encoded=textureLoad(world_sky_normals,pixel,0).rg;
  let prepass_depth=textureLoad(world_mask_depth,mask_pixel,0).r;
  let radial=distance(world,frame.eye.xyz)*frame.moon_mode.z;
  if all(abs(encoded)<=vec2(1.001)) && abs(prepass_depth-radial)<=max(0.5,radial*0.001) {
   sky_normal=sky_normal_decode(encoded);
   if dot(sky_normal,frame.eye.xyz-world)<0. {sky_normal=-sky_normal;}
  }
 }
 // Models lit themselves (md3/ghoul2 sky_world_model_gain). No depth match:
 // the view weapon's depth hack moves its depth-buffer position, not its mask.
 let lit_model=frame.moon_mode.w>0.5 && abs(mask-0.125)<0.06;
 // A model's prepass G carries smoothstep(0, 0.3, N.L) from its smooth normal
 // as code 26..126 (md3.wgsl cloud_shadow_facing_code); prefer it to the facet.
 let facing_code=policy.g*255.;
 // Others use the same curve from the smooth BSP normal (flat depth normal when the
 // static prepass supplied none): a raw N.L facet made every terrain triangle its own shade.
 let incidence=smoothstep(0.,0.3,dot(sky_normal,light_direction));
 let facing=select(incidence,clamp((facing_code-26.)/100.,0.,1.),abs(mask-0.125)<0.06 && facing_code>25.5 && facing_code<126.5);
 var gain=vec3<f32>(mix(1.,shade,facing*0.7));
 if frame.options.x>0. && !lit_model {
  // The input holds baked illumination. This opt-in estimate retains its
  // material detail and dark interiors; it cannot recover separate albedo/GI.
  let ambient=env_irradiance(env_map,env_sampler,env,sky_normal)/3.14159265;
  let sky_incidence=max(dot(sky_normal,light_direction),0.);
  // Realtime sky lighting uses the existing cascades for its sun/moon key.
  // Baked mode never runs this sky gain; its shadow filtering is unchanged.
  var moon_visibility=1.;
  if frame.options.w>0.5 && sky_incidence>0. {
   moon_visibility=moon_csm_visibility(world,sky_normal);
  }
  let direct=light_color*light_intensity*sky_incidence*shade*moon_visibility;
  // r_skyWorldGainMode (see sky_gain_calibrated): A original, B daylight fades to
  // the cloud-only gain, C ratio to the map's authored time of day.
  let sky_gain=sky_gain_calibrated(clamp(ambient*0.5+direct*0.2,vec3<f32>(select(0.03, 0.0, frame.gain.w > 0.5)),vec3<f32>(4.)),gain,
   select(light_direction.y,-1.,moon_active),frame.gain);
  gain=mix(gain,sky_gain,frame.options.x);
 }
 let footprint=max(length(dx),length(dy));let expected=max(distance(world,frame.eye.xyz)*4./min(frame.viewport.x,frame.viewport.y),0.01);
 gain=mix(vec3<f32>(1.),gain,1.-smoothstep(expected*4.,expected*12.,footprint));
 return vec4<f32>(gain,1.+frame.options.z);
}
@fragment fn light(@builtin(position) p:vec4<f32>)->@location(0) vec4<f32> {
 let color=textureLoad(scene_color,vec2<i32>(p.xy),0);
 let gain=lighting_gain(p);
 return vec4<f32>(color.rgb*gain.rgb*gain.a,color.a);
}
// Apply one gain per pixel via fixed-function blending, not a copied color.
// The MSAA target retains every original color sample and its alpha.
@fragment fn light_gain(@builtin(position) p:vec4<f32>)->@location(0) vec4<f32> {
 let gain=lighting_gain(p);
 return vec4<f32>(gain.rgb*gain.a,1.);
}
