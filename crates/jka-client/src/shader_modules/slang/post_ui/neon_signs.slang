// Live on Vulkan (renderer/ui_slang.rs). Keep in step with neon_menu/neon_signs.wgsl, the other-backend path.
struct View {float4 size;float4 time;};
struct ItemLight {float4 color;float4 state;float4 fault;};
[[vk::binding(0, 0)]] ConstantBuffer<View> view : register(b0, space0);
[[vk::binding(1, 0)]] StructuredBuffer<float4> prims : register(t1, space0);
[[vk::binding(2, 0)]] StructuredBuffer<ItemLight> items : register(t2, space0);
struct In {[[vk::location(0)]] float4 rect:TEXCOORD0;[[vk::location(1)]] uint4 range:TEXCOORD1;};
struct Out {float4 position:SV_Position;[[vk::location(0)]] float2 pixel:TEXCOORD0;[[vk::location(1)]] nointerpolation uint4 range:TEXCOORD1;};
[shader("vertex")] Out vs_main(uint vertex:SV_VulkanVertexID,In input) {
    const float2 corners[6]={float2(0,0),float2(1,0),float2(0,1),float2(0,1),float2(1,0),float2(1,1)};
    float2 p=lerp(input.rect.xy,input.rect.zw,corners[vertex]);Out o;o.position=float4(p/view.size.xy*float2(2,-2)+float2(-1,1),0,1);o.pixel=p;o.range=input.range;return o;
}
static const float TAU=6.28318530718;
float segment_distance(float2 p,float2 a,float2 b) {float2 ab=b-a;float t=clamp(dot(p-a,ab)/max(dot(ab,ab),1e-6),0.0,1.0);return length(p-(a+ab*t));}
float arc_distance(float2 p,float2 c,float r,float start,float sweep) {
    float2 q=p-c;float angle=atan2(q.y,q.x)-start;angle-=floor(angle/TAU)*TAU;
    if(angle<=sweep)return abs(length(q)-r);
    float2 e0=c+r*float2(cos(start),sin(start)),e1=c+r*float2(cos(start+sweep),sin(start+sweep));return min(distance(p,e0),distance(p,e1));
}

[shader("fragment")] float4 fs_main(Out input):SV_Target0 {
    float2 p = input.pixel;
    float d = 1e6;
    for (uint i = 0u; i < input.range.y; i += 1u) {
        float4 a = prims[(input.range.x + i) * 2u];
        float4 b = prims[(input.range.x + i) * 2u + 1u];
        if (a.x < 0.5) {
            d = min(d, segment_distance(p, a.yz, float2(a.w, b.x)));
        } else {
            d = min(d, arc_distance(p, a.yz, a.w, b.x, b.y));
        }
    }
    ItemLight item = items[input.range.z];
    float r = max(item.state.z, 0.75);
    // Lit to the left of the power-on front, with a soft edge. Written as a
    // clamp, not a reversed smoothstep: a far-away front must not collapse
    // the edge width to zero in float.
    float lit = item.state.x * clamp((item.state.y - p.x) / (r * 6.0) + 0.5, 0.0, 1.0);
    if (int(input.range.w) == int(item.fault.x)) {
        lit *= item.fault.y;
    }
    float3 gas = item.color.rgb;
    // Cross-section: the tube body, a narrow white-hot core and the bright
    // halo of gas glowing inside the glass, then the first metre of air glow.
    float body = 1.0 - smoothstep(r * 0.8, r * 1.2, d);
    float core = exp(-pow(d / (0.38 * r), 2.0));
    // A hard-driven tube lights more of the air around it.
    float near = exp(-d / (r * (1.0 + 0.45 * min(lit, 2.5))));
    float flash = 1.0 + item.state.w * 1.5;
    float3 light = gas * (body * 1.05 + near * 0.6) * lit * 1.5 * flash;
    light += lerp(gas, float3(1.0), 0.72) * core * lit * 1.2 * flash;
    // Unlit or dim tube: phosphor-coated glass catching ambient street light,
    // with a thin specular line along the upper side of the cylinder.
    float rim = exp(-pow((d - r * 0.45) / (0.18 * r), 2.0));
    float3 glass = lerp(gas, float3(1.0), item.color.w) * (body * 0.035 + rim * 0.04) * (1.0 - min(lit, 1.0));
    return float4(light + glass, 0.0);
}
