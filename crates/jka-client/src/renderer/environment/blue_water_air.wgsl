struct HostAir { inverse_view_projection: mat4x4<f32>, eye: vec4<f32>, viewport: vec4<f32>, roof_uv: vec4<f32>, sun: vec4<f32> }
@group(0) @binding(0) var<uniform> host: HostAir;
@group(0) @binding(1) var scene_color: texture_2d<f32>;
@group(0) @binding(2) var scene_depth: texture_depth_2d;
@group(0) @binding(3) var air_volume: texture_3d<f32>;
@group(0) @binding(4) var air_sampler: sampler;
@group(0) @binding(5) var roof_field: texture_2d<f32>;
@group(0) @binding(6) var shelter_out: texture_storage_3d<rgba16float, write>;
@group(0) @binding(7) var shelter_volume: texture_3d<f32>;
// Open-air fraction from the eye to a distance along each view ray, one cell
// per screen tile and log-spaced slice (size: blue_water_air.rs SHELTER_SIZE).
const AIR_SHELTER_NEAR: f32 = 32.0;
const AIR_SHELTER_FAR: f32 = 65536.0;
const AIR_SUN_PROBES: u32 = 4u;
// Probe rises above the point: 96, 240, 600, 1500 units.
const AIR_SUN_FIRST_RISE: f32 = 96.0;
const AIR_SUN_RISE_GROWTH: f32 = 2.5;
// Cover field: two lowest drawn undersides (client weather/field.rs); none
// (1e20) outside the field.
fn air_cover(q: vec3<f32>) -> vec2<f32> {
 let roof_uv=(q.xz-host.roof_uv.xy)*host.roof_uv.zw;
 if !(all(roof_uv>=vec2<f32>(0.0)) && all(roof_uv<vec2<f32>(1.0))) { return vec2<f32>(1e20); }
 return textureLoad(roof_field,vec2<i32>(roof_uv*vec2<f32>(textureDimensions(roof_field))),0).xy;
}
// Vertical test (sun below the horizon): the nearest underside above the
// point shelters it within the water's reach (surface_boundary.wgsl
// JKA_WATER_COVER_REACH); a stacked arena far above does not.
fn air_sheltered(q: vec3<f32>) -> bool {
 let cover=air_cover(q);
 let height=q.y+8.0;
 let above=select(cover.y,cover.x,cover.x>height);
 return above>height && above<height+2048.0;
}
// Daylight: the air scatters sunlight only where the sun reaches it, so march
// the sun ray through the same field and stop at the first drawn underside it
// passes. Shafts then follow the sun and stay in world space; a straight-up
// test lit vertical columns under every ceiling hole.
fn air_sun_blocked(q: vec3<f32>) -> bool {
 let s=host.sun.xyz;
 var low=q.y+8.0;
 var rise=AIR_SUN_FIRST_RISE;
 for (var k=0u;k<AIR_SUN_PROBES;k++) {
  let r=q+s*(rise/s.y);
  let cover=air_cover(r);
  if (cover.x>low && cover.x<=r.y) || (cover.y>low && cover.y<=r.y) { return true; }
  low=r.y;
  rise*=AIR_SUN_RISE_GROWTH;
 }
 return false;
}
fn air_open(q: vec3<f32>) -> bool {
 if host.sun.w>0.5 && host.sun.y>0.05 { return !air_sun_blocked(q); }
 return !air_sheltered(q);
}
// The sun march runs here, once per cell, never per screen pixel.
@compute @workgroup_size(8,8,1) fn shelter(@builtin(global_invocation_id) id: vec3<u32>) {
 let size=textureDimensions(shelter_out);
 if id.x>=size.x || id.y>=size.y { return; }
 let uv=(vec2<f32>(id.xy)+0.5)/vec2<f32>(size.xy);
 let point=host.inverse_view_projection*vec4<f32>(uv.x*2.0-1.0,1.0-uv.y*2.0,0.5,1.0);
 let ray=normalize(point.xyz/point.w-host.eye.xyz);
 let eye=host.eye.xyz*40.0+vec3<f32>(0.0,host.eye.w,0.0);
 let growth=pow(AIR_SHELTER_FAR/AIR_SHELTER_NEAR,1.0/f32(size.z-1u));
 var near=0.0;
 var far=AIR_SHELTER_NEAR;
 var open_length=0.0;
 for (var k=0u;k<size.z;k++) {
  if air_open(eye+ray*(0.5*(near+far))) { open_length+=far-near; }
  textureStore(shelter_out,vec3<u32>(id.xy,k),vec4<f32>(open_length/far));
  near=far;
  far*=growth;
 }
}
@vertex fn vertex(@builtin(vertex_index) i:u32)->@builtin(position) vec4<f32> {
 let p=array<vec2<f32>,3>(vec2<f32>(-1.0,-1.0),vec2<f32>(3.0,-1.0),vec2<f32>(-1.0,3.0));
 return vec4<f32>(p[i],0.0,1.0);
}
@fragment fn fragment(@builtin(position) pixel:vec4<f32>)->@location(0) vec4<f32> {
 let p=vec2<i32>(pixel.xy);
 let color=textureLoad(scene_color,p,0);
 let depth=textureLoad(scene_depth,p,0);
 if depth<=0.0 {return color;}
 let uv=pixel.xy*host.viewport.zw;
 let point=host.inverse_view_projection*vec4<f32>(uv.x*2.0-1.0,1.0-uv.y*2.0,depth,1.0);
 let world=point.xyz/point.w;
 // Shelter: the atmosphere tables assume open, sunlit air; applying them inside
 // BSP roofs creates a solar aureole on walls. Scale the air by the open
 // fraction of the finite view segment, read from the shelter volume.
 var open_air=1.0;
 if host.roof_uv.z>0.0 {
  let slices=f32(textureDimensions(shelter_volume).z);
  let range=max(distance(world,host.eye.xyz)*40.0,AIR_SHELTER_NEAR);
  let slice=log(range/AIR_SHELTER_NEAR)/log(AIR_SHELTER_FAR/AIR_SHELTER_NEAR)*(slices-1.0);
  open_air=textureSampleLevel(shelter_volume,air_sampler,vec3<f32>(uv,(slice+0.5)/slices),0.0).r;
 }
 if open_air<=0.0 {return color;}
 let air=aerial_sample(air_volume,air_sampler,uv,distance(world,host.eye.xyz));
 return vec4<f32>(color.rgb*mix(vec3<f32>(1.0),air.transmittance,open_air)+air.inscatter*open_air,color.a);
}
