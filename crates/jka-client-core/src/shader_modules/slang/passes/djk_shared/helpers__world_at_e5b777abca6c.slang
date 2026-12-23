

float3 world_at(int2 pixel, float d) {
let q=clamp(pixel,int2(0),int2(p.screen.xy)-int2(1));
    let uv=(float2(q)+0.5)/p.screen.xy;
    let h=mul(float4(uv*float2(2.,-2.)+float2(-1.,1.),d,1.), p.inverse_view);
    return h.xyz/h.w;
}


float3 gradient(int2 pixel, int2 delta, float d, float3 c) {
let a=depth_at(pixel-delta); let b=depth_at(pixel+delta);
    if (a>0. && (b<=0. || abs(a-d)<abs(b-d))) {return c-world_at(pixel-delta,a);}
    if (b>0.) {return world_at(pixel+delta,b)-c;}
    return float3(0.);
}


[shader("fragment")]
float4 fs_main(float4 pos : SV_Position) : SV_Target0 {
let pixel=int2(pos.xy); let d=depth_at(pixel);
    if (d<=0.) {discard;}
    let world=world_at(pixel,d);
    let local=(mul(float4(world,1.), p.world_to_local)).xyz;
    let uvw=(local-p.minimum.xyz)/p.extent.xyz;
    if (any(uvw<float3(0.)) || any(uvw>float3(1.))) {discard;}
    let dx=gradient(pixel,int2(1,0),d,world);
    let dy=gradient(pixel,int2(0,1),d,world);
    
    let cross_n=cross(dy,dx);
    if (dot(cross_n,cross_n)<1e-14) {discard;}
    let n=normalize(cross_n);
    let local_n=normalize((mul(float4(n,0.), transpose(p.local_to_world))).xyz);
    
    
    let uv_bias=uvw+p.screen.z*local_n/p.dims_strength.xyz;
    let cone=textureSampleLevel(field,linear_sampler,uv_bias,0.);
    let w=cone.a;
    let raw=(mul(float4(cone.rgb*2.-1.,0.), p.local_to_world)).xyz;
    let dir=raw*rsqrt(max(dot(raw,raw),1e-10));
    let ao=1.-p.dims_strength.w*w*clamp(dot(n,dir)/(2.*max(w,1e-6))+0.5,0.,1.);
    return float4(float3(clamp(ao,0.,1.)),1.);
}
