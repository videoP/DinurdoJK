// Baseline SPWI Radiance Cascades port from DX12RadianceCascades:
// RCCommon3D.hlsli, RCMerge3DCS.hlsl, DeferredLightingPassPS.hlsl. See the
// adjacent MIT license. Shared by the resolve (core.wgsl) and the fused
// generate/trace/merge kernel (trace.wgsl). Each including module declares
// `params`, `receivers` and, when it merges, `far_field`.
struct Params {
    screen: vec2<u32>,
    probes: vec2<u32>,
    upper_probes: vec2<u32>,
    ray_dim: u32,
    spacing: u32,
    ray_count: u32, // atlas element count, NOT directions per probe
    dispatch_width: u32,
    t_min: f32,
    t_max: f32,
    normal_bias: f32,
    depth_aware: u32,
    _pad2: vec2<u32>,
};
struct Receiver { position: vec4<f32>, normal: vec4<f32> }; // position.w > 0: valid

fn sign_nonzero(v: f32) -> f32 { return select(-1.0, 1.0, v >= 0.0); }
// Equal-area octahedral projection, upstream GetRCRayDir/OctToFloat3EqualArea.
fn probe_direction(index: vec2<u32>, dim: u32) -> vec3<f32> {
    let e = (vec2<f32>(index) + 0.5) * (2.0 / f32(dim)) - 1.0;
    let v = abs(e);
    let sd = 1.0 - v.x - v.y;
    let r = 1.0 - abs(sd);
    let phi = ((v.y - v.x) / max(r, 1e-7) + 1.0) * 0.7853981633974483;
    let rs = r * r;
    let scale = r * sqrt(max(2.0 - rs, 0.0));
    return vec3<f32>(sign_nonzero(e.x) * cos(phi) * scale,
                     sign_nonzero(e.y) * sin(phi) * scale,
                     sign_nonzero(sd) * (1.0 - rs));
}
fn atlas_index(probe: vec2<u32>, angular: vec2<u32>, dims: vec2<u32>, ray_dim: u32) -> u32 {
    let p = angular * dims + probe;
    return p.x + p.y * dims.x * ray_dim;
}
fn probe_pixel(probe: vec2<u32>) -> vec2<u32> {
    return min(probe * params.spacing + params.spacing / 2u, params.screen - 1u);
}
// DX12 Common.hlsli GetBilinear3dRatioIter (two coordinate-descent
// projections). Use the exact reconstructed receivers at the probe centres
// instead of the reference's depth texture. Guard degenerate lines and sky.
struct Blend { p0: vec2<u32>, p1: vec2<u32>, weights: vec4<f32> };
fn project_line(a: vec3<f32>, b: vec3<f32>, p: vec3<f32>, fallback: f32) -> f32 {
    let delta=b-a; let len2=dot(delta,delta);
    if (len2<=1e-12) { return fallback; }
    return clamp(dot(p-a,delta)/len2,0.0,1.0);
}
fn probe_receiver(p:vec2<u32>, spacing:u32) -> Receiver {
    let pixel=min(p*spacing+spacing/2u,params.screen-1u);
    return receivers[pixel.x+pixel.y*params.screen.x];
}
fn blend_probes(q0:vec2<f32>, dims:vec2<u32>, spacing:u32, target_receiver:Receiver) -> Blend {
    let q=clamp(q0,vec2<f32>(0),vec2<f32>(dims-1u));
    let p0=vec2<u32>(floor(q)); let p1=min(p0+1u,dims-1u);
    var f=fract(q);
    if (params.depth_aware==0u) {
        return Blend(p0,p1,vec4<f32>((1.0-f.x)*(1.0-f.y),f.x*(1.0-f.y),(1.0-f.x)*f.y,f.x*f.y));
    }
    let a=probe_receiver(p0,spacing); let b=probe_receiver(vec2<u32>(p1.x,p0.y),spacing);
    let c=probe_receiver(vec2<u32>(p0.x,p1.y),spacing); let d=probe_receiver(p1,spacing);
    let valid=vec4<bool>(a.position.w>0.0,b.position.w>0.0,c.position.w>0.0,d.position.w>0.0);
    if (all(valid)) {
        for (var k=0u;k<2u;k++) {
            f.x=project_line(mix(a.position.xyz,c.position.xyz,f.y),mix(b.position.xyz,d.position.xyz,f.y),target_receiver.position.xyz,f.x);
            f.y=project_line(mix(a.position.xyz,b.position.xyz,f.x),mix(c.position.xyz,d.position.xyz,f.x),target_receiver.position.xyz,f.y);
        }
    }
    var w=vec4<f32>((1.0-f.x)*(1.0-f.y),f.x*(1.0-f.y),(1.0-f.x)*f.y,f.x*f.y);
    w=select(vec4<f32>(0),w,valid);
    let sum=dot(w,vec4<f32>(1));
    if (sum>1e-8) { w/=sum; }
    return Blend(p0,p1,w);
}
fn far_sample(probe: vec2<u32>, angular: vec2<u32>) -> vec4<f32> {
    return far_field[atlas_index(probe, angular, params.upper_probes, params.ray_dim * 2u)];
}
// Upstream RCMerge3DCS: continue a near interval with the bilinearly
// interpolated upper-cascade intervals of its 4 child directions.
fn merge_far(probe: vec2<u32>, angular: vec2<u32>, near_interval: vec4<f32>) -> vec4<f32> {
    // rgb radiance; a interval transmittance
    if near_interval.a <= 0.0 { return near_interval; }
    // Center-aligned bilinear interpolation within each angular tile, as in
    // upstream GetCascadeN1SamplePosition. Clamp individual taps, so no tile bleed.
    let blend=blend_probes((vec2<f32>(probe)-0.5)*0.5,params.upper_probes,params.spacing*2u,probe_receiver(probe,params.spacing));
    let p0=blend.p0; let p1=blend.p1; let w=blend.weights;
    var far_interval = vec4<f32>(0.0);
    for (var y = 0u; y < 2u; y++) {
        for (var x = 0u; x < 2u; x++) {
            let a = angular * 2u + vec2<u32>(x,y);
            far_interval += far_sample(p0,a)*w.x + far_sample(vec2<u32>(p1.x,p0.y),a)*w.y
                 + far_sample(vec2<u32>(p0.x,p1.y),a)*w.z + far_sample(p1,a)*w.w;
        }
    }
    far_interval *= 0.25;
    // Compose disjoint ray intervals. Upstream adds near_interval.a to the product;
    // correct transmittance is the product alone (otherwise misses exceed 1).
    return vec4<f32>(near_interval.rgb + near_interval.a * far_interval.rgb, near_interval.a * far_interval.a);
}
