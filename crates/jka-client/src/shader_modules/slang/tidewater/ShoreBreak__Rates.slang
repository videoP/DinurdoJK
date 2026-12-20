// DJK_ROW_MAJOR
// Ported from ShoreBreak (c) 2026 Christopher Canavan, MIT.
// See release-licenses/ShoreBreak-MIT.txt. Source lengths and times are metres and seconds.
#include "djk_shared/tw_sb_particles.slang"
[[vk::binding(0,1)]] ConstantBuffer<BreakParams> control;
[[vk::binding(1,1)]] RWStructuredBuffer<uint> counters;
[[vk::binding(2,1)]] StructuredBuffer<uint2> segments;
[[vk::binding(3,1)]] StructuredBuffer<BreakSlice> slices;
// Live Explore emitterRates (including the Explore overrides), integrated over each BSP edge. Emit directly into class
// rings to avoid reading FFT events back to a CPU CDF.
float rate(int k,float4 wave,Brk b,float tau) {
    float x=b.x, hs=b.H/.45, E=hs*hs*b.str, P=plungeFactor(b.style);
    if(k==K_ROLL) return 1020.*E*(gpulse(tau+.02,.045)+.4*gpulse(tau-.04,.22));
    if(k==K_SPILL) {
        float s0=spillStart(b.D,hs), s1=spillEnd(hs);
        return 6400.*hs*sqrt(hs)*b.str*smoothstep(.4,.85,b.spill)*smoothstep(.42,.6,hs)
            *smoothstep(s0,s0+.15,tau)*(1.-smoothstep(s1,s1+.3,tau));
    }
    if(k==K_DOME || k==K_DROP || k==K_LIG) {
        float tl=frame.time-domeLaunch(wave,x,b.ti);
        float dome=E*(.3+.7*domeField(x,b.seed))*(.25+.75*P);
        return dome*(k==K_DOME?5650.:k==K_DROP?3850.:620.)*(gpulse(tl+.03,.065)+(k==K_DOME?.12*gpulse(tl-.08,.2):0.));
    }
    if(k==K_VEIL) return 800.*E*gpulse(tau+VEIL_LEAD,.06);
    if(k==K_SPRAY) return 1825.*E*(gpulse(tau+.01,.07)+(tau>.2?.6*boilEnvG(tau,.5,.12):0.));
    // Follow the curling sheet's scaled clock. Integrate the same number
    // of particles per crest even when its flight lasts longer.
    if(k==K_FSHEET || k==K_FDROP)
        return (k==K_FSHEET?1230.:2650.)*featherPatch(x,tau/b.rs,b.seed)*hs*b.str/b.rs;
    if(k==K_LIPDROP) {
        float phase=tau/b.rs;
        float detach=smoothstep(BRK_TE,BRK_TE+.09,phase)*(1.-smoothstep(-.07,0.,phase));
        return 1660.*hs*b.str*detach/b.rs;
    }
    if(k==K_BOIL) return 2550.*E*(1.+1.2*(1.-P))*smoothstep(.3,.55,hs)*boilEnvG(tau,.5+.6*(1.-P),.12*P);
    if(k==K_BORE) return 3400.*E*(2.-P)*smoothstep(.1,.3,tau)*(1.-smoothstep(1.5,2.3,tau));
    float jm=jetMask(x,b.seed)*hasJetG(b.seed)*P;
    return jm>.02?(k==K_JETB?900.:k==K_JETD?6000.:160.)*gpulse(tau-JET_DELAY+.03,.045)*jm*E:0.;
}
[shader("compute")]
[numthreads(15,1,1)]
void main(uint3 id:SV_DispatchThreadID) {
    // Six cursor/total words, then one (prefix, request) per segment,
    // event slot and emitter. Clear the request before any early return.
    uint offset=6+2*id.x;
    counters[offset+1]=0;
    uint edge=id.x/NKIND;
    int k=int(id.x%NKIND);
    uint2 pair=segments[edge/2];
    BreakSlice a=slices[pair.x], b=slices[pair.y];
    alignFronts(a,b);
    float4 u=edge%2==0?a.wave:a.tail, v=edge%2==0?b.wave:b.tail;
    if(abs(u.z-v.z)>.4) return;
    // BORE_BG is integrated once per bin, including between events. The
    // boreFront search in launch rejects births without a moving wet front.
    bool ambient=k==K_BORE && edge%2==0;
    bool tracked=max(u.w,v.w)>0. && sameFront(u,v);
    if(!ambient && !tracked) return;
    float4 w=.5*(u+v);
    Brk e=brkAt(w);
    float tau=frame.time-e.ti;
    tracked=tracked && tau>=-max(1.,.75*e.rs) && tau<=2.4;
    if(!ambient && !tracked) return;
    float dt=clamp(frame.dt,0.,.1);
    float seed=float(frame.frameIndex%9973u)*.6180339+.123;
    float2 normal=normalize(a.axis.zw+b.axis.zw);
    float2 delta=.5*(a.axis.xy+b.axis.xy)-frame.cameraPos.xz;
    float lod=emissionLod(delta,normal);
    float fade=1.-smoothstep(32.,40.,abs(dot(delta,shoreTangent(normal))));
    float demand=tracked ? rate(k,w,e,tau) : 0.;
    if(ambient) {
        // The residual bore can outlive the lip. Use both recorded waves
        // so the background emitter also dies away on a calm sea.
        float support=.5*(max(a.wave.w,a.tail.w)+max(b.wave.w,b.tail.w));
        demand+=1400.*support;
    }
    float n=lod*fade*demand*dt*length(a.axis.xy-b.axis.xy);
    uint count=uint(n+sb_hash12(float2(float(id.x),seed)));
    if(count==0) return;
    uint cls=k<K_SPRAY?0:k<K_LIG?1:2;
    uint prefix;
    InterlockedAdd(counters[cls+3],count,prefix);
    counters[offset]=prefix;
    counters[offset+1]=(count<<1) | (tracked?1u:0u);
}
