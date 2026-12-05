// WP04 source candidate, offline assembled before translation.
// Direct declaration candidate; host composition must be matched
#include "../translated/wp04_compat.slang"


static const uint OCEAN_N =512u;static const uint OCEAN_HALF =256u;
static const float OCEAN_PI =3.14159265358979323846;
groupshared float2 fft_shared[512];
struct OceanControls {
    float4 physical;
    float4 wind;
    float4 frame;
};[[vk::binding(0, 0)]] ConstantBuffer<OceanControls> ocean : register(b0, space0);
[[vk::binding(1, 0)]] Texture2D<float4> noise_tex : register(t1, space0);
[[vk::binding(2, 0)]] SamplerState noise_sampler : register(s2, space0);
[[vk::binding(3, 0)]] Texture2D<float4> fft_input : register(t3, space0);
[[vk::binding(4, 0)]] [vk::image_format("rgba16f")] RWTexture2D<float4> fft_output : register(u4, space0);
[[vk::binding(5, 0)]] [vk::image_format("rgba16f")] RWTexture2D<float4> detail_output : register(u5, space0);
int ocean_fold(int v) {if (v>256) {return 512-v;}return v;}
float2[4] ocean_noise_uv(uint scanline, uint thread) {
    let a=float2(float(ocean_fold(int(scanline))),float(ocean_fold(int(thread))))/256.0;
    let b=float2(float(ocean_fold(int(scanline)+256))/256.0,a.y);
    return wp_array_070a0c395f(a,b,a+0.25,b+0.25);
}
float2[2] ocean_spectrum(uint scanline, uint thread, float time, OceanControls p, float4 noise[4]) {
    let two_pi=2.0*OCEAN_PI;let factor=two_pi/p.physical.w;let speed=sqrt(factor*p.physical.x);let scaled_time=p.physical.z*time;
    var angle=p.wind.y%360.0;if (angle<0.0) {angle+=360.0;}
    let radians= -(OCEAN_PI/180.0)*angle;let wind=float2(cos(radians),sin(radians));
    var principal=1.0;if (abs(p.wind.x)>0.001) {principal=p.wind.x*p.wind.x*two_pi/p.physical.x;}
    let alignment=clamp(int(p.wind.z),1,20);
    let forward=frac(20.0*float2(length(noise[0]),length(noise[1])));
    let backward=frac(20.0*float2(length(noise[2]),length(noise[3])));
    var sign=1.0;if (p.wind.y>=180.0) {sign*= -1.0;}if (p.wind.x<0.0) {sign*= -1.0;}
    var mask=1.0;var k2=int(scanline);
    if (k2==256) {mask=0.0;}else if (k2>256) {k2= -(512-k2);sign*= -1.0;}
    var v: float2[2] = (float2[2])0;
    for(var r=0u;r<2u;r++) {
        var k1=int(thread+r*OCEAN_HALF);
        if (k1==256) {mask=0.0;}
        if (k1>256) {k1= -(512-k1);if (k2==0) {sign*= -1.0;}}
        let k=float2(float(k1)*factor,float(k2)*factor);let magnitude=length(k);var amplitude=0.0;
        if (!(k1==0 && k2==0)) {
            let kl=magnitude*principal;let direction=k/magnitude;let wind_cos=dot(direction,wind);
            let power=pow(wind_cos*wind_cos,float(alignment));let ksqr=float(k1*k1+k2*k2);let k4=ksqr*ksqr;
            amplitude=sqrt(abs(p.physical.y)*power/(exp(1.0/(kl*kl))*k4));
        }
        let dispersion=sign*speed*sqrt(magnitude)*scaled_time+two_pi*forward[r];
        let dispersion2=sign*speed*sqrt(magnitude)*scaled_time+two_pi*backward[r];
        let a=float2(cos(dispersion),sin(dispersion));var b=float2(cos(dispersion2),sin(dispersion2));b.y*= -1.0;
        let other=amplitude*p.wind.w;v[r]=mask*(other*b+amplitude*a);
    }
    return v;
}
float2 ocean_twiddle(float2 v, float theta) {
    let c=cos(theta);let s=sin(theta);return float2(v.x*c-v.y*s,v.x*s+v.y*c);
}
float2[2] ocean_fft(uint thread, float2 initial[2]) {
    var v=initial;
    for(var ns=1u;ns<OCEAN_HALF;ns*=2u) {
        let d=(thread/ns)*ns*2u+(thread%ns);
        let theta=2.0*OCEAN_PI*float(thread%ns)/float(ns*2u);
        v[1]=ocean_twiddle(v[1],theta);let a=v[0];v[0]=a+v[1];v[1]=a-v[1];
        GroupMemoryBarrierWithGroupSync();fft_shared[d]=v[0];fft_shared[d+ns]=v[1];GroupMemoryBarrierWithGroupSync();
        v[0]=fft_shared[thread];v[1]=fft_shared[thread+OCEAN_HALF];
    }
    let theta=2.0*OCEAN_PI*float(thread%OCEAN_HALF)/float(OCEAN_N);
    v[1]=ocean_twiddle(v[1],theta);let a=v[0];v[0]=a+v[1];v[1]=a-v[1];return v;
}
[shader("compute")]
[numthreads(256, 1, 1)]
void ocean_x(uint3 group : SV_GroupID, uint t : SV_GroupIndex) {
    let uv=ocean_noise_uv(group.x,t);var noise: float4[4] = (float4[4])0;
    for(var i=0u;i<4u;i++){noise[i]=wp_sample_level(noise_tex, noise_sampler, uv[i], 0.0);}
    let v=ocean_fft(t,ocean_spectrum(group.x,t,ocean.frame.x,ocean,noise));
    wp_store(fft_output, uint2(t,group.x), float4(v[0],0.0,0.0));
    wp_store(fft_output, uint2(t+OCEAN_HALF,group.x), float4(v[1],0.0,0.0));
}
[shader("compute")]
[numthreads(256, 1, 1)]
void ocean_y(uint3 group : SV_GroupID, uint t : SV_GroupIndex) {
    let initial=wp_array_dda910f978(wp_load(fft_input, uint2(group.x,t), 0).xy,wp_load(fft_input, uint2(group.x,t+OCEAN_HALF), 0).xy);
    let v=ocean_fft(t,initial);
    wp_store(fft_output, uint2(group.x,t), float4(v[0],0.0,0.0));
    wp_store(fft_output, uint2(group.x,t+OCEAN_HALF), float4(v[1],0.0,0.0));
}
[shader("compute")]
[numthreads(8, 8, 1)]
void ocean_reset(uint3 id : SV_DispatchThreadID) {
    if (any(id.xy>=uint2(OCEAN_N))) {return;}
    wp_store(fft_output, id.xy, float4(0.0));
}
[shader("compute")]
[numthreads(8, 8, 1)]
void ocean_normals(uint3 id : SV_DispatchThreadID) {
    if (any(id.xy>=uint2(OCEAN_N))) {return;}
    let height=wp_load(fft_input, id.xy, 0).x;
    let right=wp_load(fft_input, uint2((id.x+1u)%OCEAN_N,id.y), 0).x;
    let up=wp_load(fft_input, uint2(id.x,(id.y+1u)%OCEAN_N), 0).x;
    let dx=150.0/float(OCEAN_N);let world=float3(0.0,0.0,height);
    let a=float3(dx,0.0,right)-world;let b=float3(0.0,dx,up)-world;
    let cross_product=cross(a,b);let magnitude=length(cross_product);var normal=float3(0.0,0.0,1.0);
    if (!(magnitude<1e-10)) {normal=cross_product/magnitude;}
    wp_store(detail_output, id.xy, float4(normal,height));
}

func wp_array_070a0c395f(a0: float2, a1: float2, a2: float2, a3: float2) -> float2[4] { var a: float2[4] = {a0, a1, a2, a3}; return a; }
func wp_array_dda910f978(a0: float2, a1: float2) -> float2[2] { var a: float2[2] = {a0, a1}; return a; }
