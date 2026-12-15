// DinurdoJK render adapter. Positions are map units; model length/skin detail is metres.
struct Frame { vp: mat4x4f, eye: vec4f, sun: vec4f, light: vec4f };
@group(0) @binding(0) var<uniform> frame: Frame;
struct Input { @location(0) p: vec3f, @location(1) n: vec3f, @location(2) data: vec4f,
 @location(3) pos: vec4f, @location(4) q: vec4f, @location(5) swim: vec4f, @location(6) fade: vec4f };
struct Vary { @builtin(position) clip: vec4f, @location(0) world: vec3f, @location(1) normal: vec3f,
 @location(2) local: vec3f, @location(3) data: vec4f, @location(4) @interpolate(flat) info: vec4f, @location(5) @interpolate(flat) fade: vec2f };
@vertex fn vs(v: Input) -> Vary {
 let u=v.data.x;
 let env=(u*u*0.85+0.08)*(smoothstep(0.0,0.25,u)*0.7+0.3);
 let pat=floor(v.swim.w);
 let off=fishSwimOffset(v.swim.x,v.data,v.p,env,v.swim.y,v.swim.z*u*u,pat==19.0);
 var o: Vary;
 o.world=v.pos.xyz+fishRotateQ(v.q,(v.p+off)*v.pos.w*40.0);
 o.clip=frame.vp*vec4f(o.world,1.0);
 o.normal=fishRotateQ(v.q,v.n);
 o.local=v.p; o.data=v.data; o.info=vec4f(pat,fract(v.swim.w),v.pos.w,0.0); o.fade=v.fade.xy;
 return o;
}
fn perturbNormalByHeight(p: vec3f,n: vec3f,dx: f32,dy: f32,scale: f32)->vec3f {
 let sx=dpdx(p); let sy=dpdy(p); let r1=cross(sy,n); let r2=cross(n,sx);
 let det=dot(sx,r1);
 return normalize(max(abs(det),1e-8)*n-sign(det)*(dx*r1+dy*r2)*scale);
}
struct Surface { albedo: vec3f, roughness: f32, metalness: f32, specularIntensity: f32, normal: vec3f, translucency: vec3f };
// Stable screen-space complementary coverage, as in Tidewater's fade batch.
fn fishFadeReject(i: Vary) -> bool {
 let p=vec2u(i.clip.xy);
 let x0=p.x&1u; let x1=(p.x>>1u)&1u;
 let y0=p.y&1u; let y1=(p.y>>1u)&1u;
 let v=((x0^y0)<<3u)|(y0<<2u)|((x1^y1)<<1u)|y1;
 let n=(f32(v)+0.5)/16.0;
 if (i.fade.y > 0.5) { return n < i.fade.x; }
 return n >= i.fade.x;
}
@fragment fn fs_wire(i: Vary) -> @location(0) vec4f {
 if fishFadeReject(i) { discard; }
 return vec4f(0.3,1.0,0.45,1.0);
}
@fragment fn fs(i: Vary, @builtin(front_facing) front: bool) -> @location(0) vec4f {
 let N=normalize(select(-i.normal,i.normal,front));
 let V=normalize(frame.eye.xyz-i.world);
 var s: Surface;
 // INSERT_UPSTREAM_SURFACE
 let lightDir=normalize(frame.sun.xyz);
 let ndl=max(dot(s.normal,lightDir),0.0);
 let halfDir=normalize(lightDir+V);
 let highlight=pow(max(dot(s.normal,halfDir),0.0),mix(100.0,5.0,s.roughness));
 let rgb=s.albedo*(frame.light.rgb*(0.38+0.62*ndl)) + frame.light.rgb*(mix(vec3f(0.04*s.specularIntensity),s.albedo,s.metalness)*highlight+s.translucency*max(dot(-s.normal,lightDir),0.0));
 if fishFadeReject(i) { discard; }
 return vec4f(max(rgb,vec3f(0.0)),1.0);
}
