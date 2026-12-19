// Ported from ShoreBreak (c) 2026 Christopher Canavan, MIT.
// See release-licenses/ShoreBreak-MIT.txt. Source lengths and times are metres and seconds.
// SandMaterial.js. Use the authored BSP surface in place of the demo's photo.
[[vk::binding(17,0)]] Texture2D<float4> uSweWet;
// .y returns the high-water mark strength. Swash stores exp(-8t/55), so
// t is the time since the film last covered this point. The mark starts
// part faded (0.6) so the run-up line is soft, then fades out over 90 s.
// The conversion happens per sample so the blur below stays linear.
float2 sandMoisture(float2 p) {
    float2 wet=uSweWet.SampleLevel(smpLinearClamp,sweUV(p),0.).xy;
    float since=-(55./8.)*log(max(wet.y,1.e-9));
    wet.y=.6*(1.-smoothstep(0.,90.,since));
    return wet;
}
float3 sbSand(float3 P, float3 N, float3 V, float3 dryColor, float h) {
  float2 wet=sandMoisture(P.xz);
  // Keep the capillary fringe and the actual high-water mark separate.
  // Filter across the whole run-up, even above Explore's ordinary beach.
  float2 blur=(sandMoisture(P.xz+float2(.16,0))+sandMoisture(P.xz-float2(.16,0))+
               sandMoisture(P.xz+float2(0,.16))+sandMoisture(P.xz-float2(0,.16)))*.25;
  wet=lerp(wet,blur,float2(.45,.8)*smoothstep(-.02,.05,P.y));
  float sub=smoothstep(.0002,.0016,h);
  float since=-2.6*log(max(wet.x,2.e-6));
  float skin=max(sub,exp(-since/.35));
  float recent=wet.y;
  float bEff=P.y+.035*sb_gnoise(P.xz*.37)+.018*sb_gnoise(P.xz*1.1);
  float wetMem=max(recent,.82*(1.-smoothstep(.36,.72,bEff)));
  float dry=1.-smoothstep(.12,.85,wetMem);
  float patch=.7*sb_gnoise(P.xz*.7)+.3*sb_gnoise((P.xz+3.)*.23);
  dry=saturate(dry+.8*dry*(1.-dry)*patch);
  float damp=1.-dry;
  float amount=saturate(damp*.70+skin*.30);
  float3 alb=lerp(dryColor,dryColor*float3(.51,.48,.43),amount);
  float rough=lerp(.94,.23,skin);
  float3 L=frame.sunDir,H=normalize(L+V);
  float nl=max(dot(N,L),0.),nv=max(dot(N,V),.001);
  float a=rough*rough,f0=lerp(.035,.0204,skin);
  float F=f0+(1.-f0)*pow(1.-saturate(dot(V,H)),5.);
  float spec=min(sb_D_GGX(max(dot(N,H),0.),a)*V_SmithGGXCorrelated(nv,nl,a)*F*nl,.7);
  return alb+float3(2.1,1.995,1.911)*spec*skin*(1.-frame.night);
}
