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














static const float UE_NOISE_TILE_SIZE = 300.0;

float3 ue_noise_tile_wrap(float3 v) {
    return frac(v / UE_NOISE_TILE_SIZE) * UE_NOISE_TILE_SIZE;
}

uint3 ue_rand3d_pcg16(int3 p) {
    var v = asuint(p);
    v = v * 1664525u + uint3(1013904223u);
    v.x += v.y * v.z;
    v.y += v.z * v.x;
    v.z += v.x * v.y;
    v.x += v.y * v.z;
    v.y += v.z * v.x;
    v.z += v.x * v.y;
    return v >> uint3(16u);
}


float3 ue_gradient(uint r) {
    let masked = uint3(r) & uint3(0x8000u, 0x4000u, 0x2000u);
    return float3(masked) * float3(1.0 / 16384.0, 1.0 / 8192.0, 1.0 / 4096.0) - float3(1.0);
}

float2 ninja_engine_vector_noise(float3 v) {
    
    
    let tet = floor(v + v.x / 3.0 + v.y / 3.0 + v.z / 3.0);
    let base = tet - tet.x / 6.0 - tet.y / 6.0 - tet.z / 6.0;
    let f = v - base;
    let g = step(f.yzx, f.xyz);
    let h = float3(1.0) - g.zxy;
    let a1 = min(g, h) - float3(1.0 / 6.0);
    let a2 = max(g, h) - float3(1.0 / 3.0);
    var corners = wp_array_cfdd4dbe90(base, base + a1, base + a2, base + float3(0.5));

    var grad_x = float4(0.0);
    var grad_y = float4(0.0);
    var d = float4(0.0);
    for (var c = 0; c < 4; c += 1) {
        let fv = v - corners[c];
        let rand = ue_rand3d_pcg16(int3(floor(ue_noise_tile_wrap(6.0 * corners[c] + float3(0.5)))));
        grad_x[c] = dot(ue_gradient(rand.x), fv);
        grad_y[c] = dot(ue_gradient(rand.y), fv);
        d[c] = dot(fv, fv);
    }
    
    let scale = 1024.0 / 375.0;
    let s = saturate(2.0 * d);
    let sv = float4(1.0 * scale) + s * (float4(-3.0 * scale) + s * (float4(3.0 * scale) - s * scale));
    return float2(dot(sv, grad_x), dot(sv, grad_y));
}





struct Params {
    float4 step;
    float4 offset;
    float4 aspect_time;
    float4 input_velo;
    float4 direct;
    float4 velo;
    float4 amp;
    float4 dir;
    float4 density;
    float4 feedback;
    float4 wet;
    float4 collision;
    float4 capture;
    float4 height;
    float4 masks;
    float4 extra;
};[[vk::binding(0, 0)]] ConstantBuffer<Params> p : register(b0, space0);
[[vk::binding(1, 0)]] Texture2D<float4> advected : register(t1, space0);
[[vk::binding(2, 0)]] SamplerState grid_sampler : register(s2, space0);
[[vk::binding(3, 0)]] [vk::image_format("rgba16f")] RWTexture2D<float4> destination : register(u3, space0);
[[vk::binding(4, 0)]] Texture2D<float4> pressure_previous : register(t4, space0);
[[vk::binding(5, 0)]] Texture2D<float4> painter : register(t5, space0);
[[vk::binding(6, 0)]] Texture2D<float4> painter_texture : register(t6, space0);
[[vk::binding(7, 0)]] Texture2D<float4> previous_composite : register(t7, space0);
[[vk::binding(8, 0)]] Texture2D<float4> field_capture : register(t8, space0); 
[[vk::binding(9, 0)]] Texture2D<float4> capture_mask : register(t9, space0); 
[[vk::binding(10, 0)]] Texture2D<float4> input_velocity_texture : register(t10, space0);
[[vk::binding(11, 0)]] Texture2D<float4> amp_noise_texture : register(t11, space0);
[[vk::binding(12, 0)]] Texture2D<float4> density_noise_texture : register(t12, space0);
[[vk::binding(13, 0)]] Texture2D<float4> collision_texture : register(t13, space0);
[[vk::binding(14, 0)]] SamplerState velocity_sampler : register(s14, space0);
[[vk::binding(15, 0)]] SamplerState amplitude_sampler : register(s15, space0);
[[vk::binding(16, 0)]] SamplerState density_sampler : register(s16, space0);
[[vk::binding(17, 0)]] SamplerState collision_sampler : register(s17, space0);



float raw_pressure(float2 uv) {
    return wp_sample_level(pressure_previous, grid_sampler, uv, 0.0).x;
}
[shader("compute")]
[numthreads(8, 8, 1)]
void composite(uint3 id : SV_DispatchThreadID) {
    let size = wp_dims(destination);
    if (any(id.xy >= size)) { return; }
    let u = ninja_unit(id.xy, size);
    let shifted = u + p.offset.zw;
    let h = p.step.xy * p.step.zw;
    let dx = float2(h.x, 0.0);
    let dy = float2(0.0, h.y);
    
    let gradient = 0.5 * float2(raw_pressure(shifted+dx)-raw_pressure(shifted-dx), raw_pressure(shifted+dy)-raw_pressure(shifted-dy));
    let a = wp_sample_level(advected, grid_sampler, shifted, 0.0).xyz;
    
    
    var activity = 1.0;
    if (p.height.y != 0.0) { activity = wp_sample_level(capture_mask, grid_sampler, u, 0.0).a; }
    let v = a.xy - gradient;
    let paint = wp_sample_level(painter, grid_sampler, u, 0.0);
    let bitmap = wp_sample_level(painter_texture, grid_sampler, u, 0.0).xyz;
    let brush_vel = paint.xy * (20.0 * p.velo.x);
    let time = p.aspect_time.z;
    
    let tex_uv = (u + p.offset.xy) * (1.0 + p.input_velo.x) + float2(time*p.input_velo.y+p.input_velo.z);
    var input_vel = float2(0.0);
    if (any(wp_dims(input_velocity_texture) != uint2(1))) {
        input_vel = 2.0 * wp_sample_level(input_velocity_texture, velocity_sampler, tex_uv, 0.0).xy - float2(1.0);
    }
    let attenuated = input_vel * sat(max(0.2*dot(v,v),1.0-p.velo.z));
    let rotated = float2(p.direct.z*attenuated.x-p.direct.w*attenuated.y,p.direct.w*attenuated.x+p.direct.z*attenuated.y);
    var amp = 1.0;
    if (p.amp.w != 0.0) {
        let auv = (p.offset.xy + u + float2(p.extra.y))*p.amp.y + time*(float2(0.1*p.extra.y)+p.amp.z*float2(0.5,0.2));
        amp = sat(wp_sample_level(amp_noise_texture, amplitude_sampler, auv, 0.0).x+1.0-p.amp.x);
    }
    let field_state = (rotated*p.input_velo.w+p.direct.xy)*amp*activity;
    let field = (1.0-sat(dot(brush_vel,brush_vel)))*(field_state+p.input_velo.w*bitmap.xy);
    let landscape = wp_sample_level(field_capture, grid_sampler, u, 0.0);
    let landscape_vel = select(p.capture.x != 0.0, landscape.xy, float2(0.0));
    
    var noise = float2(0.0);
    if (p.dir.x != 0.0 || p.dir.w == 0.0) {
        let pos = float3((u+p.offset.xy)*128.0*p.aspect_time.xy*(0.5/p.dir.y),time*p.dir.z);
        let n = 0.005*ninja_engine_vector_noise(pos);
        noise = n*p.dir.x*max(sat(0.2*dot(v,v)),1.0-p.velo.w)*activity;
        if (p.dir.w == 0.0) { noise += n*20.0*(1.0-ninja_edge(u,0.1,1.0,false)); }
    }
    
    var vm = 1.0;
    var dm = 1.0;
    if (all(wp_dims(collision_texture)==uint2(1))) {
        vm = ninja_edge(u,0.01,1.0,true);
    } else {
        let c = wp_sample_level(collision_texture, collision_sampler, u*p.masks.xy+p.masks.zw, 0.0).x;
        vm = smoothstep(p.collision.x,p.collision.y,select(p.collision.z!=0.0, 1.0-c, c));
        dm = vm;
    }
    let floor_mask = 1.0-sqrt(p.wet.z*select(p.dir.w!=0.0, 1.0, 0.0));
    vm = max(vm,floor_mask);
    dm = max(dm,floor_mask);
    if (p.extra.z != 0.0) {
        let sdf = 1.0 - paint.a;
        vm = min(vm, sdf);
        dm = min(dm, sdf);
    }
    var inject = 1.0;
    if (p.collision.w != 0.0) {
        
        
        let mask = wp_sample_level(capture_mask, grid_sampler, u, 0.0);
        let capture = select(p.collision.w > 1.5, mask.y, mask.x);
        if (p.collision.w > 1.5) { inject = mask.z; }
        vm = min(vm, capture);
        dm = min(dm, capture);
    }
    vm = clamp(vm,p.wet.w,1.0);
    dm = clamp(dm,p.wet.w,1.0);
    
    let carried_velocity = v * (1.0 - max(p.extra.w, p.height.z*(1.0-activity)));
    let velocity = clamp(carried_velocity+0.5*(a.z+0.1*p.feedback.x*paint.z)*(brush_vel+field+landscape_vel)+noise,float2(-p.velo.y),float2(p.velo.y))*vm;
    let edge = ninja_edge(u,p.feedback.z,p.feedback.w*select(p.dir.w!=0.0, 1.0, 0.0),false);
    var density_noise = 1.0;
    if (p.density.w!=0.0) {
        let nuv=(p.offset.xy+u*p.aspect_time.xy)*(1.0+p.density.y)+float2(p.extra.x)+time*p.density.z*float2(0.5,1.0);
        density_noise=1.0+p.density.x*(wp_sample_level(density_noise_texture, density_sampler, nuv, 0.0).x-0.5);
    }
    let paint_density=paint.z*inject;
    let d0=sat(a.z-min(p.feedback.x,paint_density)+((1.0-p.feedback.x)*paint_density+0.2*bitmap.z)*density_noise);
    let terrain=wp_load(field_capture, ninja_unit_to_index(u,wp_dims(field_capture)), 0);
    let feedback=select(p.capture.y!=0.0, 1.0+terrain.w*(p.feedback.y-1.0), p.feedback.y);
    var d1=d0*(0.5+feedback*0.5*max(edge,0.7))*edge;
    if (p.capture.z!=0.0 && p.feedback.y>1.0 && p.aspect_time.w==0.0) {
        d1=max(d1,select(terrain.z+p.capture.w<=p.height.x+10.0, 1.0, 0.0));
    }
    let density=max(0.000001,d1)*dm;
    let old_wet=wp_load(previous_composite, ninja_unit_to_index(shifted,size), 0).a;
    let wet=ninja_edge(u,p.wet.x,1.0,false)*(0.982*old_wet+density*(1.0-p.wet.y));
    wp_store(destination, int2(id.xy), float4(velocity,density,wet));
}

func wp_array_cfdd4dbe90(a0: float3, a1: float3, a2: float3, a3: float3) -> float3[4] { var a: float3[4] = {a0, a1, a2, a3}; return a; }
