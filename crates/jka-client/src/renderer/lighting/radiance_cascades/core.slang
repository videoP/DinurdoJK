// Slang translation of core.wgsl. Same buffer ABI and entry points.
// Ported from DX12RadianceCascades; see LICENSE-DX12RadianceCascades.txt.
struct Params {
    uint2 screen;
    uint2 probes;
    uint2 upper_probes;
    uint ray_dim;
    uint spacing;
    uint ray_count;
    uint dispatch_width;
    float t_min;
    float t_max;
    float normal_bias;
    uint depth_aware;
    uint2 _pad2;
};
struct Receiver { float4 position; float4 normal; };
struct IntervalRay { float4 origin_min; float4 direction_max; };
[[vk::binding(0,0)]] ConstantBuffer<Params> params;
[[vk::binding(1,0)]] StructuredBuffer<Receiver> receivers;
[[vk::binding(2,0)]] RWStructuredBuffer<IntervalRay> rays;
[[vk::binding(3,0)]] StructuredBuffer<float4> near_field;
[[vk::binding(4,0)]] StructuredBuffer<float4> far_field;
[[vk::binding(5,0)]] RWStructuredBuffer<float4> merged;
[[vk::binding(6,0)]] RWStructuredBuffer<float4> irradiance;
uint linear_id(uint3 id) { return id.x + id.y * params.dispatch_width; }
float sign_nonzero(float v) { return v >= 0.0 ? 1.0 : -1.0; }
float3 direction(uint2 index, uint dim) {
    float2 e = (float2(index) + 0.5) * (2.0 / float(dim)) - 1.0;
    float2 v = abs(e);
    float sd = 1.0 - v.x - v.y;
    float r = 1.0 - abs(sd);
    float phi = ((v.y - v.x) / max(r, 1e-7) + 1.0) * 0.7853981633974483;
    float rs = r * r;
    float scale = r * sqrt(max(2.0 - rs, 0.0));
    return float3(sign_nonzero(e.x) * cos(phi) * scale,
                  sign_nonzero(e.y) * sin(phi) * scale,
                  sign_nonzero(sd) * (1.0 - rs));
}
uint atlas_index(uint2 probe, uint2 angular, uint2 dims, uint ray_dim) {
    uint2 p = angular * dims + probe;
    return p.x + p.y * dims.x * ray_dim;
}
uint2 probe_pixel(uint2 probe) {
    return min(probe * params.spacing + params.spacing / 2, params.screen - 1);
}
// Same upstream two-iteration world-position interpolation as core.wgsl.
struct Blend { uint2 p0; uint2 p1; float4 weights; };
float project_line(float3 a,float3 b,float3 p,float fallback) {
    float3 delta=b-a; float len2=dot(delta,delta);
    return len2<=1e-12 ? fallback : saturate(dot(p-a,delta)/len2);
}
Receiver probe_receiver(uint2 p,uint spacing) {
    uint2 pixel=min(p*spacing+spacing/2,params.screen-1);
    return receivers[pixel.x+pixel.y*params.screen.x];
}
Blend blend_probes(float2 q0,uint2 dims,uint spacing,Receiver target) {
    float2 q=clamp(q0,float2(0),float2(dims-1));
    uint2 p0=uint2(floor(q)); uint2 p1=min(p0+1,dims-1); float2 f=frac(q);
    if (params.depth_aware==0) {
        Blend result; result.p0=p0; result.p1=p1;
        result.weights=float4((1-f.x)*(1-f.y),f.x*(1-f.y),(1-f.x)*f.y,f.x*f.y); return result;
    }
    Receiver a=probe_receiver(p0,spacing), b=probe_receiver(uint2(p1.x,p0.y),spacing);
    Receiver c=probe_receiver(uint2(p0.x,p1.y),spacing), d=probe_receiver(p1,spacing);
    bool4 valid=bool4(a.position.w>0,b.position.w>0,c.position.w>0,d.position.w>0);
    if (params.depth_aware!=0 && all(valid)) {
        for (uint k=0;k<2;k++) {
            f.x=project_line(lerp(a.position.xyz,c.position.xyz,f.y),lerp(b.position.xyz,d.position.xyz,f.y),target.position.xyz,f.x);
            f.y=project_line(lerp(a.position.xyz,b.position.xyz,f.x),lerp(c.position.xyz,d.position.xyz,f.x),target.position.xyz,f.y);
        }
    }
    float4 w=float4((1-f.x)*(1-f.y),f.x*(1-f.y),(1-f.x)*f.y,f.x*f.y);
    if (params.depth_aware!=0) {
        w*=float4(valid.x?1:0,valid.y?1:0,valid.z?1:0,valid.w?1:0);
        float total=dot(w,float4(1)); if (total>1e-8) w/=total;
    }
    Blend result; result.p0=p0; result.p1=p1; result.weights=w; return result;
}
[shader("compute")][numthreads(64,1,1)]
void generate(uint3 id : SV_DispatchThreadID) {
    uint i = linear_id(id);
    if (i >= params.ray_count) return;
    uint width = params.probes.x * params.ray_dim;
    uint2 atlas = uint2(i % width, i / width);
    uint2 probe = atlas % params.probes;
    uint2 angular = atlas / params.probes;
    uint2 pixel = probe_pixel(probe);
    Receiver recv = receivers[pixel.x + pixel.y * params.screen.x];
    float3 normal = recv.normal.xyz * rsqrt(max(dot(recv.normal.xyz, recv.normal.xyz), 1e-12));
    float3 origin = recv.position.xyz + normal * params.normal_bias;
    IntervalRay ray;
    ray.origin_min = float4(origin, params.t_min);
    ray.direction_max = float4(direction(angular, params.ray_dim), recv.position.w > 0.0 ? params.t_max : params.t_min);
    rays[i] = ray;
}
float4 far_sample(uint2 probe, uint2 angular) {
    return far_field[atlas_index(probe, angular, params.upper_probes, params.ray_dim * 2)];
}
[shader("compute")][numthreads(64,1,1)]
void merge_intervals(uint3 id : SV_DispatchThreadID) {
    uint i = linear_id(id);
    if (i >= params.ray_count) return;
    uint width = params.probes.x * params.ray_dim;
    uint2 atlas = uint2(i % width, i / width);
    uint2 probe = atlas % params.probes;
    uint2 angular = atlas / params.probes;
    float4 near_value = near_field[i];
    if (near_value.a <= 0.0) { merged[i] = near_value; return; }
    Blend blend=blend_probes((float2(probe)-0.5)*0.5,params.upper_probes,params.spacing*2,probe_receiver(probe,params.spacing));
    uint2 p0=blend.p0,p1=blend.p1; float4 w=blend.weights;
    float4 far_value = float4(0.0);
    for (uint y = 0; y < 2; y++) {
        for (uint x = 0; x < 2; x++) {
            uint2 a=angular*2+uint2(x,y);
            far_value += far_sample(p0,a)*w.x+far_sample(uint2(p1.x,p0.y),a)*w.y
                        +far_sample(uint2(p0.x,p1.y),a)*w.z+far_sample(p1,a)*w.w;
        }
    }
    far_value *= 0.25;
    merged[i] = float4(near_value.rgb + near_value.a * far_value.rgb, near_value.a * far_value.a);
}
[shader("compute")][numthreads(64,1,1)]
void resolve_diffuse(uint3 id : SV_DispatchThreadID) {
    uint i = linear_id(id);
    if (i >= params.screen.x * params.screen.y) return;
    Receiver recv = receivers[i];
    if (recv.position.w <= 0.0) { irradiance[i] = float4(0.0); return; }
    float3 n = recv.normal.xyz * rsqrt(max(dot(recv.normal.xyz, recv.normal.xyz), 1e-12));
    uint2 pixel = uint2(i % params.screen.x, i / params.screen.x);
    uint2 probe = min(pixel / params.spacing, params.probes - 1);
    Blend blend; blend.p0=probe; blend.p1=probe; blend.weights=float4(1,0,0,0);
    if (params.depth_aware!=0) blend=blend_probes((float2(pixel)+0.5)/float(params.spacing)-0.5,params.probes,params.spacing,recv);
    float3 sum = float3(0.0);
    for (uint y = 0; y < params.ray_dim; y++) {
        for (uint x = 0; x < params.ray_dim; x++) {
            uint2 a = uint2(x,y);
            float3 incoming=near_field[atlas_index(probe,a,params.probes,params.ray_dim)].rgb;
            if (params.depth_aware!=0) {
                uint2 p0=blend.p0,p1=blend.p1; float4 w=blend.weights;
                incoming=near_field[atlas_index(p0,a,params.probes,params.ray_dim)].rgb*w.x
                    +near_field[atlas_index(uint2(p1.x,p0.y),a,params.probes,params.ray_dim)].rgb*w.y
                    +near_field[atlas_index(uint2(p0.x,p1.y),a,params.probes,params.ray_dim)].rgb*w.z
                    +near_field[atlas_index(p1,a,params.probes,params.ray_dim)].rgb*w.w;
            }
            sum += incoming * max(dot(n,direction(a,params.ray_dim)),0.0);
        }
    }
    irradiance[i] = float4(sum * (12.566370614359172 / float(params.ray_dim * params.ray_dim)), 1.0);
}
