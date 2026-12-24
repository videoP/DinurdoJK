// snowflow_sim. Ported from WGSL; edit this file.
// DJK_ROW_MAJOR
#include "full_compat.slang"

struct Params {
    float4 window0;
    float4 window1;
    float4 state0;
};

struct VsOut {
    float4 position : SV_Position;
    [[vk::location(0)]] float2 uv : TEXCOORD0;
};

[[vk::binding(0, 0)]] Texture2D<float4> prev_tex : register(t0, space0);

[[vk::binding(1, 0)]] SamplerState prev_sampler : register(s1, space0);

[[vk::binding(2, 0)]] Texture2D<float4> brush_tex : register(t2, space0);

[[vk::binding(3, 0)]] ConstantBuffer<Params> params : register(b3, space0);

float hash21(float2 p);

float2 grad2(float2 i);

float3 noised(float2 p);

float noise2(float2 p);

float2 texel_world(float2 uv, float2 centre, float size);


float hash21(float2 p) {
var p3 = frac(float3(p.xyx) * 0.1031);
    p3 += dot(p3, p3.yzx + 33.33);
    return frac((p3.x + p3.y) * p3.z);
}


float2 grad2(float2 i) {
let a = hash21(i) * 6.28318530718;
    return float2(cos(a), sin(a));
}


float3 noised(float2 p) {
let i = floor(p);
    let f = p - i;
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let du = 30.0 * f * f * (f * (f - 2.0) + 1.0);
    let ga = grad2(i + float2(0.0, 0.0));
    let gb = grad2(i + float2(1.0, 0.0));
    let gc = grad2(i + float2(0.0, 1.0));
    let gd = grad2(i + float2(1.0, 1.0));
    let va = dot(ga, f - float2(0.0, 0.0));
    let vb = dot(gb, f - float2(1.0, 0.0));
    let vc = dot(gc, f - float2(0.0, 1.0));
    let vd = dot(gd, f - float2(1.0, 1.0));
    let k0 = va;
    let k1 = vb - va;
    let k2 = vc - va;
    let k3 = va - vb - vc + vd;
    let value = k0 + k1 * u.x + k2 * u.y + k3 * u.x * u.y;
    let deriv = ga + u.x * (gb - ga) + u.y * (gc - ga)
        + u.x * u.y * (ga - gb - gc + gd)
        + du * (float2(u.y, u.x) * k3 + float2(k1, k2));
    return float3(value, deriv);
}


float noise2(float2 p) {
return noised(p).x;
}


[shader("vertex")]
VsOut vs_main(uint index : SV_VulkanVertexID) {
float2 p[3] = {float2(-1.0,-3.0), float2(-1.0,1.0), float2(3.0,1.0)};
    VsOut djk_out = (VsOut)0;
    djk_out.position = float4(p[index], 0.0, 1.0);
    djk_out.uv = float2(p[index].x * 0.5 + 0.5, 0.5 - p[index].y * 0.5);
    return djk_out;
}


float2 texel_world(float2 uv, float2 centre, float size) {
let base = uv * size;
    return base + size * round((centre - base) / size);
}


[shader("fragment")]
float4 fs_main(VsOut input) : SV_Target0 {
let uv = input.uv;
    let center = params.window0.xy;
    let prev_center = params.window0.zw;
    let size = params.window1.x;
    let res = params.window1.y;
    let dt = params.window1.z;
    let brush_count = int(params.window1.w);
    let refill_rate = params.state0.x;
    let max_depth = params.state0.y;
    let max_berm = params.state0.z;
    let wind_angle = params.state0.w;
    let world = texel_world(uv, center, size);

    var dep = 0.0;
    var berm = 0.0;
    var comp = 0.0;
    var ice = 0.0;
    let was_inside = all(abs(world - prev_center) <= float2(size * 0.5));
    if ((was_inside)) {
        let c = textureSampleLevel(prev_tex, prev_sampler, uv, 0.0);
        dep = c.r; berm = c.g; comp = c.b; ice = c.a;
        if ((dt > 0.0)) {
            let t = 1.0 / res;
            let xl = textureSampleLevel(prev_tex, prev_sampler, uv - float2(t,0.0), 0.0);
            let xr = textureSampleLevel(prev_tex, prev_sampler, uv + float2(t,0.0), 0.0);
            let zd = textureSampleLevel(prev_tex, prev_sampler, uv - float2(0.0,t), 0.0);
            let zu = textureSampleLevel(prev_tex, prev_sampler, uv + float2(0.0,t), 0.0);
            let k = clamp(refill_rate * dt, 0.0, 1.0);
            let k_dep = min(0.22, 0.004 * k);
            let k_berm = min(0.22, 0.012 * k);
            dep += ((xl.r+xr.r+zd.r+zu.r)-4.0*dep) * k_dep;
            berm += ((xl.g+xr.g+zd.g+zu.g)-4.0*berm) * k_berm;
            let wdir = float2(sin(wind_angle), cos(wind_angle));
            let uw = textureSampleLevel(prev_tex, prev_sampler, uv - wdir * (t * 1.6), 0.0);
            let k_adv = min(0.2, 0.002 * k);
            dep = lerp(dep, uw.r, k_adv * 0.6);
            berm = lerp(berm, uw.g, k_adv);
            let slump = min(berm, dep) * min(0.6, 0.002 * refill_rate * dt);
            dep -= slump; berm -= slump;
            dep *= exp(-dt * refill_rate / 400.0);
            berm *= exp(-dt * refill_rate / 250.0);
            comp *= exp(-dt * refill_rate / 300.0);
            ice *= exp(-dt * refill_rate / 900.0);
        }
    }

    for (var i = 0; i < brush_count; i++) {
        let a = textureLoad(brush_tex, int2(i,0), 0);
        let b = textureLoad(brush_tex, int2(i,1), 0);
        let c = textureLoad(brush_tex, int2(i,2), 0);
        let radius = a.z;
        if ((radius <= 0.0)) { continue; }
        var p = world - a.xy;
        p -= size * round(p / size);
        let reach = radius * max(a.w, 1.0) * 1.6;
        if ((abs(p.x) > reach || abs(p.y) > reach)) { continue; }
        let q = float2((p.x*b.x+p.y*b.y)/(radius*a.w), (-p.x*b.y+p.y*b.x)/radius);
        let d = length(q);
        if ((d > 1.55)) { continue; }
        let ang = atan2(q.y, q.x);
        let wob = 1.0 + c.z * 0.22 * noise2(float2(cos(ang),sin(ang))*2.7 + c.w);
        let dn = d / wob;
        let core = 1.0 - smoothstep(0.42, 1.0, dn);
        let ring_d = (dn - 1.04) * 3.4;
        let ring = exp(-ring_d * ring_d);
        let grain = 0.72 + 0.56 * (noise2(q*7.5 + c.w*3.1)*0.5 + 0.5);
        dep += b.z * core;
        berm += b.w * ring * grain;
        comp += c.x * core;
        ice = max(ice, c.y * core);
    }
    return float4(clamp(dep,0.0,max_depth), clamp(berm,0.0,max_berm), clamp(comp,0.0,1.0), clamp(ice,0.0,1.0));
}
