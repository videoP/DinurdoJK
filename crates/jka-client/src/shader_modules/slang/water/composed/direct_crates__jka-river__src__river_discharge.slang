// WP04 source candidate, offline assembled before translation.
// Direct declaration candidate; host composition must be matched
#include "../translated/wp04_compat.slang"


struct Source {
    uint4 rect;
    float4 metrics;
};[[vk::binding(0, 0)]] ConstantBuffer<Source> source : register(b0, space0);
[[vk::binding(1, 0)]] StructuredBuffer<float4> geometry : register(t1, space0);
[[vk::binding(2, 0)]] RWStructuredBuffer<Atomic<uint>> count : register(u2, space0);
[[vk::binding(3, 0)]] Texture2DArray<float4> water : register(t3, space0);
[[vk::binding(4, 0)]] [vk::image_format("r32f")] RWTexture2DArray<float> output_water : register(u4, space0);

bool eligible(uint2 p, uint width) {
    if (any(p<source.rect.xy)||any(p>=source.rect.zw)) {return false;}
    let bed=geometry[p.y*width+p.x];
    return bed.y<1.0-1e-5&&bed.x<source.metrics.y;
}
[shader("compute")]
[numthreads(8, 8, 1)]
void count_cells(uint3 id : SV_DispatchThreadID) {
    
    
    let p=id.xy+source.rect.xy;
    if (any(p>=source.rect.zw)) {return;}
    if (eligible(p,uint(source.metrics.w))) {(count[0]).add(1u);}
}
[shader("compute")]
[numthreads(8, 8, 1)]
void inject(uint3 id : SV_DispatchThreadID) {
    let dims=wp_dims(water);
    if (any(id.xy>=dims)) {return;}
    let p=int2(id.xy);
    var h=wp_load(water, p, 0, 0).r;
    var depth=wp_load(water, p, 1, 0).r;
    let cells=(count[0]).load();
    if (cells>0u&&eligible(id.xy,dims.x)) {
        depth+=source.metrics.z/(float(cells)*source.metrics.x);
        h=geometry[id.y*dims.x+id.x].x+depth;
    }
    wp_store(output_water, p, 0, float4(h));
    wp_store(output_water, p, 1, float4(depth));
    wp_store(output_water, p, 2, float4(wp_load(water, p, 2, 0).r));
    wp_store(output_water, p, 3, float4(wp_load(water, p, 3, 0).r));
}


