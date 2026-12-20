// DJK_ROW_MAJOR
#include "djk_shared/tw_ocean_params.slang"
#include "djk_shared/tw_breaker.slang"
[[vk::binding(1,0)]] SamplerState smpLinearRepeat;
[[vk::binding(0,1)]] ConstantBuffer<BreakParams> control;
[[vk::binding(1,1)]] Texture2DArray<float4> waves;
[[vk::binding(2,1)]] ConstantBuffer<OceanParams> ocean;
[[vk::binding(3,1)]] StructuredBuffer<BreakPoint> coast;
[[vk::binding(4,1)]] StructuredBuffer<BreakHistory> previous;
[[vk::binding(5,1)]] RWStructuredBuffer<BreakHistory> history;
[[vk::binding(6,1)]] RWStructuredBuffer<BreakSlice> slices;

// Ripples in the 32 cm landing depth do not sustain a plunging lip.
static const float MIN_BREAK_HEIGHT=.02;
float breakWeight(float H) { return smoothstep(MIN_BREAK_HEIGHT,.12,H); }

// Suppress capillaries, which otherwise trigger a succession of tiny false crests.
float swell(float2 p) {
    return waves.SampleLevel(smpLinearRepeat,float3(p/ocean.sizes[0].x,0),0).y
         + waves.SampleLevel(smpLinearRepeat,float3(p/ocean.sizes[1].x,1),1.5).y
         + waves.SampleLevel(smpLinearRepeat,float3(p/ocean.sizes[2].x,2),3.5).y;
}
// Match impacts along the connected contour, including when an adjacent
// probe has already moved the front into its second history slot. Work in
// seconds relative to now to preserve precision on long-running maps.
struct Fronts {
    float4 sums[4]; // epoch offset, H, exposure, length (all kernel weighted)
    float3 moments[4]; // alongshore distance, distance squared, distance * epoch
};
// A swell crossing at an angle is a sloping line in (arclength,time).
// Fit its arrival rather than requiring neighbours to break simultaneously.
// Regularize short spans and limit the slope by the incident wave speed.
float arrivalAt(float4 sum,float3 moments,float x) {
    float t=sum.x/sum.w;
    float centre=moments.x/sum.w;
    float variance=max(0.,moments.y/sum.w-centre*centre);
    float slope=(moments.z/sum.w-centre*t)/(variance+.65);
    return t+clamp(slope,-1./2.5,1./2.5)*(x-centre);
}
void accumulateFront(inout Fronts fronts,float2 eventData,float x,float exposure,float weight) {
    if(eventData.y<=MIN_BREAK_HEIGHT) return;
    float epoch=eventData.x-control.drive.z;
    if(epoch < -3.) return;
    int slot=-1;
    float nearest=.62;
    [unroll] for(int k=0;k<4;k++) {
        float4 s=fronts.sums[k];
        if(s.w==0.) {
            if(slot<0) slot=k;
            break;
        }
        float delta=abs(epoch-arrivalAt(s,fronts.moments[k],x));
        if(delta<nearest) { slot=k; nearest=delta; }
    }
    if(slot>=0) {
        fronts.sums[slot]+=weight*float4(epoch,eventData.y,exposure,1.);
        fronts.moments[slot]+=weight*float3(x,x*x,x*epoch);
    }
}

// Neighbouring probes can keep different pairs of events after the temporal
// filter. Reconstruct each surviving front over a physical length *after*
// that selection. Read the completed frame, never feed this spatial average
// back into the probes. Times are still evaluated at the current frame.
static const float BLEND_RADIUS=2.;
struct VisibleFronts {
    float3 sum[4]; // weighted epoch relative to now, height, support
    float length;
};
void gatherVisible(inout VisibleFronts fronts,float4 eventData,float weight) {
    float w=weight*eventData.w;
    if(w<=0.) return;
    float epoch=eventData.x-control.drive.z;
    float nearest=.68;
    int slot=-1;
    [unroll] for(int k=0;k<4;k++) {
        float3 s=fronts.sum[k];
        if(s.z<=0.) {
            if(slot<0) slot=k;
            break;
        }
        float delta=abs(epoch-s.x/s.z);
        if(delta<nearest) { nearest=delta; slot=k; }
    }
    if(slot>=0) fronts.sum[slot]+=w*float3(epoch,eventData.y,1.);
}
void publishFronts(inout BreakSlice result,VisibleFronts fronts,BreakPoint p,float limit) {
    float best=0.,second=0.,third=0.;
    float edge=breakEdge(p.axis.xy,control.grid)*(1.-p.bank.y);
    [unroll] for(int k=0;k<4;k++) {
        float3 s=fronts.sum[k];
        if(s.z<=0.) continue;
        // Include missing observations in the denominator. The end of a
        // front then rolls off across the kernel, not one mesh column.
        float support=min(edge,s.z/max(fronts.length,1.e-5));
        if(support<.001) continue;
        float4 w=float4(control.drive.z+s.x/s.z,min(limit,s.y/s.z),p.bank.w,support);
        Brk b=brkAt(w);
        float tn=brkTn(b,control.drive.z);
        // Keep a crest in flight ahead of a spent roller or a distant swell.
        float live=smoothstep(-3.,-1.,tn)*(1.-smoothstep(.3,BRK_TEND,tn));
        float score=support*lerp(.15,1.,live);
        if(score>best) {
            third=second; result.tail=result.wave; second=best;
            result.wave=w; best=score;
        } else if(score>second) {
            third=second; result.tail=w; second=score;
        } else third=max(third,score);
    }
    // When three trains compete for two slots, let the runner-up taper
    // before its identity changes. Keep the dominant crest intact.
    if(third>0.) result.tail.w*=smoothstep(0.,.40,1.-third/second);
    if(result.tail.x>result.wave.x) {
        float4 tmp=result.wave; result.wave=result.tail; result.tail=tmp;
    }
}

static const float FRONT_RADIUS=6.5;
void gatherPoint(inout Fronts fronts,inout VisibleFronts visible,BreakPoint p, int index, float distance, float x, float limit) {
    int old=control.scroll.z>.5 ? int(p.bank.z) : index;
    if(old<0) return;
    if(distance<BLEND_RADIUS) {
        float weight=.5*(p.links.z+p.links.w)*(.5+.5*cos(3.14159265*distance/BLEND_RADIUS));
        visible.length+=weight;
        gatherVisible(visible,previous[old].visibleWave,weight);
        gatherVisible(visible,previous[old].visibleTail,weight);
    }
    float4 events=previous[old].events;
    events.yw=min(events.yw,limit);
    // Arc-length quadrature keeps tiny marching-squares edges from getting
    // extra votes. The raised cosine integrates to FRONT_RADIUS.
    float weight=.5*(p.links.z+p.links.w)*(.5+.5*cos(3.14159265*distance/FRONT_RADIUS));
    float exposure=p.bank.x*(1.-p.bank.y);
    accumulateFront(fronts,events.xy,x,exposure,weight);
    accumulateFront(fronts,events.zw,x,exposure,weight);
}

BreakSlice shorelineFronts(int i,BreakPoint p,float limit,out BreakSlice surface) {
    BreakSlice result;
    result.axis=p.axis;
    result.wave=result.tail=float4(-100.,0.,p.bank.w,0.);
    surface=result;
    if(control.scroll.w>.5 || limit<=MIN_BREAK_HEIGHT) return result;
    VisibleFronts visible=(VisibleFronts)0;
    Fronts fronts=(Fronts)0;
    gatherPoint(fronts,visible,p,i,0.,0.,limit);
    // Walk outwards on both sides together, so a one-sided run of later
    // arrivals cannot pull the fit away from the other side of the beach.
    int2 from=int2(i,i), index=int2(p.links.xy);
    float2 dist=p.links.zw;
    [loop] for(int j=0;j<48;j++) {
        if(all(index<0)) break;
        [unroll] for(int side=0;side<2;side++) {
            int at=index[side];
            index[side]=-1;
            if(at<0 || at==i || dist[side]>=FRONT_RADIUS) continue;
            BreakPoint q=coast[at];
            float x=q.bank.w-p.bank.w;
            if(abs(x)>dist[side]+.01 || dot(q.axis.zw,p.axis.zw)<=0.) continue;
            gatherPoint(fronts,visible,q,at,dist[side],x,limit);
            int nextSide=int(q.links.x)==from[side] ? 1 : 0;
            from[side]=at;
            index[side]=int(q.links[nextSide]);
            dist[side]+=q.links[nextSide+2];
        }
    }
    publishFronts(surface,visible,p,limit);
    float edge=breakEdge(p.axis.xy,control.grid);
    float best=0., second=0.;
    [unroll] for(int k=0;k<4;k++) {
        float4 s=fronts.sums[k];
        if(s.w<=0.) continue;
        float3 mean=s.xyz/s.w;
        float arrival=arrivalAt(s,fronts.moments[k],0.);
        // Let an observed front bridge a missed probe. A lone observation
        // fades away, and the local bank still controls shelter and walls.
        float coverage=smoothstep(.06,.50,s.w/FRONT_RADIUS);
        float support=coverage*breakWeight(mean.y);
        float score=support*s.w;
        float4 w=float4(control.drive.z+arrival,mean.y,p.bank.w,
                         edge*min(mean.z,1.-p.bank.y)*support);
        if(score>best) {
            result.tail=result.wave; second=best;
            result.wave=w; best=score;
        } else if(score>second) {
            result.tail=w; second=score;
        }
    }
    if(result.tail.x>result.wave.x) {
        float4 tmp=result.wave; result.wave=result.tail; result.tail=tmp;
    }
    return result;
}

// Fit the clocks and heights in time as well as along the beach. The raw
// probes stay independent. A cluster changing rank must not restart a curl.
float matchCost(float4 a,float4 b) {
    return min(a.w,b.w)>0. ? abs(a.x-b.x) : 1.e5;
}
float4 easeFront(float4 old,float4 target,float dt,float limit) {
    if(old.w>0. && matchCost(old,target)>=.72) {
        // Release an outgoing front before reusing its clock.
        old.w*=exp(-dt/.16);
        if(old.w>.012) return float4(old.x,min(old.y,limit),target.z,old.w);
        old.w=0.;
    }
    if(old.w>0.) {
        float gain=1.-exp(-dt/.26);
        // A changing fit may slow a crest but must never run it backwards.
        target.x=old.x+clamp(gain*(target.x-old.x),-.4*dt,.4*dt);
        target.y=min(limit,lerp(old.y,target.y,gain));
    }
    target.w=lerp(old.w,target.w,1.-exp(-dt/.32));
    return target;
}
void filterFronts(inout BreakSlice q,inout BreakHistory state,float time,float limit) {
    float4 a=state.visibleWave, b=state.visibleTail;
    float dt=clamp(time-a.z,0.,.25);
    float direct=min(matchCost(a,q.wave),matchCost(b,q.tail));
    float crossed=min(matchCost(a,q.tail),matchCost(b,q.wave));
    if(crossed<direct || (min(direct,crossed)>=.72 && (a.w-b.w)*(q.wave.w-q.tail.w)>0.)) {
        float4 tmp=a; a=b; b=tmp;
    }
    if(limit>MIN_BREAK_HEIGHT) {
        q.wave=easeFront(a,q.wave,dt,limit);
        q.tail=easeFront(b,q.tail,dt,limit);
        if(q.tail.w>0. && (q.wave.w<=0. || q.tail.x>q.wave.x)) {
            float4 tmp=q.wave; q.wave=q.tail; q.tail=tmp;
        }
    }
    state.visibleWave=float4(q.wave.xy,time,q.wave.w);
    state.visibleTail=float4(q.tail.xy,time,q.tail.w);
}

[shader("compute")]
[numthreads(64,1,1)]
void main(uint3 gid:SV_DispatchThreadID) {
    uint i = gid.x;
    if (i >= uint(control.drive.x)) return;
    BreakPoint p = coast[i];
    // Offline replay. VIDEO_EVENTS.B, with x=0 placed on the selected beach.
    if (p.bank.z == -2.) {
        BreakSlice ref;
        ref.axis=p.axis;
        ref.wave=float4(2.840,.45,p.bank.w,breakEdge(p.axis.xy,control.grid));
        ref.tail=float4(-100.,0.,p.bank.w,0.);
        slices[i]=ref;
        history[i]=(BreakHistory)0;
        return;
    }
    float2 n = p.axis.zw;
    float2 probe = p.axis.xy-SB_PROBE_DISTANCE*n;
    float2 tangent = shoreTangent(n);
    float h = 0, gradient = 0;
    // Integrate across the incoming front before finding the crest. A short
    // cross-ripple must not reset the clock on a single vertex of the sheet.
    [unroll] for (int k=-5; k<=5; ++k) {
        float2 q = probe + tangent*(0.75*k);
        float weight = (6-abs(k))/36.0;
        h += weight*swell(q);
        gradient += weight*(swell(q-1.5*n)-swell(q+1.5*n));
    }
    // Store probe history at unit sea amplitude. After a slider change a
    // previous trough and the new peak must be expressed at the same scale.
    float amplitude=sqrt(max(ocean.sysA[0].x,0.));
    h/=max(amplitude,1.e-6);
    gradient/=max(amplitude,1.e-6);
    int old = control.scroll.z>0.5 ? int(p.bank.z) : int(i);
    BreakHistory state = (BreakHistory)0;
    state.probe=float4(h,gradient,h,-100);
    state.events=float4(-100,0,-100,0);
    if(old>=0 && control.scroll.w<0.5) state=previous[old];
    float time=control.drive.z;
    float4 v=state.probe;
    // sysA[0].x is the resolved FFT energy ratio, including map authoring.
    // Allow a double-height set at the reference sea. This is a ceiling,
    // since the measured FFT amplitude already includes the height slider.
    float limit=2.*BRK_HREF*amplitude*control.drive.y;
    state.events.yw=min(state.events.yw,limit);
    float low=min(v.z,h);
    // Never evict a still-breaking tail when a short wave passes the probe.
    if(v.y>0 && gradient<=0 && h>0 && time-v.w>0.8) {
        float peak=max(h,v.x);
        // Invert brkHeight's crest-to-trough conversion. The FFT texture
        // already carries ocean height, spectrum energy and cascade gains.
        float H=min((peak-low)*amplitude*(BRK_HREF/0.621)*control.drive.y,limit);
        low=h;
        Brk tail=brkAt(float4(state.events.zw,p.bank.w,1.));
        if(H>MIN_BREAK_HEIGHT && brkTn(tail,time)>BRK_TEND) {
            // Invert the table's metre-space apex trajectory at the probe.
            Brk b=brkAt(float4(0,H,p.bank.w,1));
            // Solve in the same clock as the surface, including the pause
            // before release. The probe already measured alongshore timing.
            float early=-6.-b.D/b.rs, late=BRK_TE;
            [loop] for(int j=0;j<12;j++) {
                float mid=(early+late)*.5;
                float t=brkTn(b,b.ti+mid*b.rs);
                if(brkApex(b,sectionStage(b,t),t).x < SB_LANDING-SB_PROBE_DISTANCE) early=mid; else late=mid;
            }
            state.events=float4(time-early*b.rs-b.ti,H,state.events.xy);
            v.w=time;
        }
    }
    state.probe=float4(h,gradient,low,v.w);
    BreakSlice surface;
    BreakSlice q=shorelineFronts(int(i),p,limit,surface);
    filterFronts(q,state,time,limit);
    history[i]=state;
    slices[i]=surface;
}
