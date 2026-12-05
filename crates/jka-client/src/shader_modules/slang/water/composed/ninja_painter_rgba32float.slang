// WP04 source candidate, offline assembled before translation.
// Private provider source/precision composition
#include "../translated/wp04_compat.slang"













float2 ninja_unit(uint2 index, uint2 dimensions) {
    return (float2(index) + float2(0.5)) / float2(dimensions);
}

int2 ninja_unit_to_index(float2 unit, uint2 dimensions) {
    return int2(round(unit * float2(dimensions) - float2(0.5)));
}


float sat(float x) { return clamp(x, 0.0, 1.0); }
float ninja_edge(float2 uv, float width, float exponent, bool one_bit) {
    let k = 1.0 / max(width, 0.001);
    let p = abs(2.0 * k * uv - float2(k));
    let q = sat(k - 0.01 - max(p.x, p.y));
    if (one_bit) { return select(q < 1.0, 0.0, 1.0); }
    return pow(q, max(exponent, 0.01));
}
float4 ninja_translucent(float4 source, float4 dest, float exponent) {
    
    
    let k = select(exponent == 0.0, 1.0, pow(source.a, exponent));
    return float4(source.rgb * source.a + dest.rgb * (1.0 - k), max(source.a, dest.a));
}


float hlsl_clamp(float x, float lo, float hi) { return min(max(x, lo), hi); }




struct Params {
    float4 offsets;
    float4 aspect_extents;
    float4 times;
    float4 velocity;
    float4 brush;
    float4 thresholds;
    float4 switches;
    float4 modes;
    float4 vel_noise;
    float4 den_noise;
    float4 bitmap;
    float4 bitmap_options;
    float4 resolved;
    float4 resolved2;
    float4 accumulator_initial;
};struct Brush {
    float4 position;
    float4 previous;
    float4 velocity;
};[[vk::binding(0, 0)]] ConstantBuffer<Params> p : register(b0, space0);
[[vk::binding(1, 0)]] Texture2D<float4> previous_painter : register(t1, space0);
[[vk::binding(2, 0)]] SamplerState grid_sampler : register(s2, space0);
[[vk::binding(3, 0)]] [vk::image_format("rgba32f")] RWTexture2D<float4> out_paint : register(u3, space0);
[[vk::binding(4, 0)]] [vk::image_format("rgba32f")] RWTexture2D<float4> out_bitmap : register(u4, space0);
[[vk::binding(5, 0)]] Texture2D<float4> field_capture : register(t5, space0); 
[[vk::binding(6, 0)]] Texture2D<float4> mesh_field : register(t6, space0);
[[vk::binding(7, 0)]] Texture2D<float4> noise_texture : register(t7, space0);
[[vk::binding(8, 0)]] Texture2D<float4> density_texture : register(t8, space0);
[[vk::binding(9, 0)]] SamplerState noise_sampler : register(s9, space0);
[[vk::binding(13, 0)]] SamplerState density_sampler : register(s13, space0);
struct HashStroke {
    Brush brush;
    float radius_unit;
    uint admitted;
    uint2 padding;
};struct HashParams {
    uint4 dimensions;
    uint4 counts;
    float4 factors;
};[[vk::binding(10, 0)]] StructuredBuffer<HashStroke> brushes : register(t10, space0);
[[vk::binding(11, 0)]] ConstantBuffer<HashParams> hash_params : register(b11, space0);
[[vk::binding(12, 0)]] StructuredBuffer<uint> neighbors : register(t12, space0);


bool crosses_texel(float2 start, float2 delta, float2 half_texel) {
    let moving = delta != float2(0.0);
    if (any(!moving & (abs(start) > half_texel))) { return false; }
    let safe_delta = select(moving, delta, float2(1.0));
    let a = (-half_texel - start) / safe_delta;
    let b = (half_texel - start) / safe_delta;
    let lo = select(moving, min(a, b), float2(0.0));
    let hi = select(moving, max(a, b), float2(1.0));
    return max(0.0, max(lo.x, lo.y)) <= min(1.0, min(hi.x, hi.y));
}


float4 stroke_at(Brush b, float2 u, float2 noise_v, float noise_d, uint iteration, float2 half_texel) {
    let c = u*p.aspect_extents.xy;
    let current = b.position.xy*p.aspect_extents.xy;
    let previous = (b.previous.xy+0.01*p.offsets.zw)*p.aspect_extents.xy;
    let vv = clamp(b.velocity.xyz,float3(-p.velocity.x),float3(p.velocity.x));
    let speed = length(b.velocity.xyz);
    let puncture = p.thresholds.x*sat(0.1*p.times.y);
    let z = select(p.switches.x!=0.0, -vv.z*p.velocity.z, abs(vv.z*p.velocity.z));
    let zfactor=10.0*z+puncture;
    let extent=max(p.aspect_extents.z,p.aspect_extents.w);
    let zsize=select(p.switches.x!=0.0, min(vv.z,0.1), vv.z);
    let scale=1.0+pow(abs(zsize),2.0)*clamp(20.0*puncture,1.0,10.0)*sat(abs(10.0*puncture));
    let radius=(b.position.w/(0.002*extent))*scale*p.brush.x;
    let k=-2000.0/(radius*radius);
    let pc=c-current;
    
    
    let subtexel = radius * radius < 2000.0 * dot(half_texel, half_texel);
    let spot_delta = select(subtexel, max(abs(pc) - half_texel, float2(0.0)), pc);
    let spot=exp2(dot(spot_delta,spot_delta)*k);
    var q=spot;
    if (p.switch(es.y!=0.0 && p.times.y>0.25 && speed!=1.0 && speed<=p.thresholds.y)) {
        let seg=current-previous;
        let pl=c-previous;
        
        
        
        let seg_len=length(seg);
        var direction=float2(0.0);
        if (seg_len>0.0) { direction=seg/seg_len; }
        let projection=hlsl_clamp(dot(pl,direction),p.resolved.x,seg_len);
        let wp_line=exp2((dot(pl,pl)-projection*projection)*k);
        q=max(spot,wp_line);
        if (subtexel && crosses_texel(-pl, seg, half_texel)) { q = 1.0; }
    }
    q=sat(q);
    if (p.switch(es.z!=0.0)) {
        let elevation=wp_sample_level(field_capture, grid_sampler, u-p.offsets.zw, 0.0).z;
        let fade=1.0-sat((10.0/p.thresholds.w)*abs((b.position.z-0.5)-elevation/extent));
        q*=fade;
    }
    let hard=0.5*hlsl_clamp(p.brush.y+min(b.position.w*p.brush.z,0.5),p.resolved.z,0.95);
    
    let t=sat((q*noise_d-hard)/(1.0-2.0*hard));
    let w=t*t*(3.0-2.0*t);
    let keep=b.previous.z;
    let strength=select(p.thresholds.z>speed, pow(speed,1.5), 1.0)*p.brush.w*keep;
    let m=strength*(1.0+0.1*zfactor);
    let d=m*w;
    let f=max(p.times.z-0.5,p.resolved.y);
    let profile=pow(select(iteration>=1u, q, w)-0.1*f,1.0-min(2.0*f,0.9));
    let base=sign(vv.xy)*pow(abs(vv.xy),float2(p.velocity.w));
    let radial=(c-previous+noise_v)*100.0*zfactor*pow(1.0-q,2.0)*(strength+1.0-keep);
    let velocity=(base+radial)*profile*(min(pow(m,0.25),1.0)+1.0-keep);
    let feedback_alpha=pow(1.0-p.times.z,3.0);
    let alpha=sat(d+select(iteration>1u, 10.0*d*feedback_alpha, feedback_alpha));
    let xyz=clamp(float3(velocity,d),float3(-p.velocity.x,-p.velocity.x,-1.0),float3(p.velocity.x,p.velocity.x,1.0));
    return float4(xyz*float3(p.velocity.y,p.velocity.y,1.0),alpha);
}
[shader("compute")]
[numthreads(8, 8, 1)]
void painter(uint3 id : SV_DispatchThreadID) {
    let size=wp_dims(out_paint);
    if (any(id.xy>=size)) { return; }
    let u=ninja_unit(id.xy,size);
    let time=p.times.x;
    let noise_uv=select(p.modes.w!=0.0, u+p.offsets.xy, 0.5*u);
    let nv=wp_sample_level(noise_texture, noise_sampler, p.vel_noise.y*noise_uv+float2(time*p.vel_noise.z), 0.0).xy;
    let noise_v=(0.1*p.vel_noise.x)*(nv-float2(0.5));
    let nd=wp_sample_level(noise_texture, noise_sampler, p.den_noise.y*noise_uv+float2(0.1*trunc(time*p.den_noise.z)), 0.0).x;
    let noise_d=max(pow(nd,p.den_noise.w),1.0-p.den_noise.x);
    
    
    
    
    let dims=hash_params.dimensions.xy;
    let coord=uint2(round(u*float2(dims)-float2(0.5)));
    let base=(coord.y*dims.x+coord.x)*(1u+hash_params.dimensions.w);
    let count=neighbors[base];
    let river_coverage = p.resolved2.y != 0.0;
    let half_texel = select(river_coverage, 0.5 * p.aspect_extents.xy / float2(size), float2(0.0));
    var stroke=p.accumulator_initial;
    var motion_velocity=float2(0.0);
    for (var i=0u; i<count; i+=1u) {
        let b=brushes[neighbors[base+1u+i]].brush;
        let src=stroke_at(b,u,noise_v,noise_d,i,half_texel);
        if (b.previous.w>0.5) {
            
            
            
            motion_velocity+=src.xy;
            continue;
        }
        if (p.modes.x!=0.0 || b.previous.z==0.0 || p.switch(es.w!=0.0)) {
            stroke=float4(stroke.rgb+src.rgb,max(stroke.a,src.a));
        } else if (!river_coverage || any(src.rgb * src.a != float3(0.0))) {
            
            
            stroke=ninja_translucent(src,stroke,p.resolved.w);
        }
    }
    if (count==0u) { stroke=float4(0.0,0.0,0.0,pow(1.0-p.times.z,3.0)); }
    let old=wp_sample_level(previous_painter, grid_sampler, u-p.offsets.zw, 0.0);
    var blended=ninja_translucent(stroke,old,p.resolved2.x);
    if (p.modes.x!=0.0) { blended=stroke*pow(stroke.a,0.25)+old*(1.0-stroke.a); }
    let mesh=wp_sample_level(mesh_field, grid_sampler, u, 0.0);
    var xy=blended.xy + clamp(motion_velocity, float2(-p.velocity.x*p.velocity.y),
        float2(p.velocity.x*p.velocity.y));
    if (p.modes.z!=0.0) { xy=mesh.xy*mesh.z+xy*(1.0-mesh.z); }
    let density=select(p.modes.y!=0.0, max(mesh.z,blended.z), blended.z);
    let edge=ninja_edge(u,p.times.w,0.1,p.times.w<=0.05);
    wp_store(out_paint, int2(id.xy), float4(xy,density,mesh.a)*edge);
    
    let buv=(u+p.offsets.xy)*(1.0+p.bitmap.x)+p.bitmap.yz*time+float2(p.bitmap.w);
    var bitmap=float3(0.0);
    if (any(wp_dims(density_texture)!=uint2(1))) {
        let t=wp_sample_level(density_texture, density_sampler, buv, 0.0);
        bitmap=float3(select(p.bitmap_options.y!=0.0, float2(0.0), 2.0*t.xy-float2(1.0)),
            0.5*p.bitmap_options.x*select(p.bitmap_options.y!=0.0, t.r, t.b)*(1.0-sat(density)));
    }
    wp_store(out_bitmap, int2(id.xy), float4(bitmap,0.0));
}


