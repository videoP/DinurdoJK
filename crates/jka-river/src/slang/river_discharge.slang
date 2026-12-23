// Host volumetric source adapter. The Unreal hydraulic stages are unchanged.
// Normalize Q*dt over the actual open source cells, independently of resolution.

struct Source {
    uint4 rect;
    float4 metrics;
};

[[vk::binding(0, 0)]] ConstantBuffer<Source> source : register(b0, space0);

[[vk::binding(1, 0)]] StructuredBuffer<float4> geometry : register(t1, space0);

uint djk_length_geometry() { uint n, stride; geometry.GetDimensions(n,stride); return n; }

[[vk::binding(2, 0)]] RWStructuredBuffer<uint> count : register(u2, space0);

uint djk_length_count() { uint n, stride; count.GetDimensions(n,stride); return n; }

[[vk::binding(3, 0)]] Texture2DArray<float4> water : register(t3, space0);

[[vk::binding(4, 0)]] [[vk::image_format("r32f")]] RWTexture2DArray<float> output_water : register(u4, space0);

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
    if (eligible(p,uint(source.metrics.w))) {InterlockedAdd(count[0],1u);}
}

[shader("compute")]
[numthreads(8, 8, 1)]
void inject(uint3 id : SV_DispatchThreadID) {
    let dims=textureDimensions(water);
    if (any(id.xy>=dims)) {return;}
    let p=int2(id.xy);
    var h=textureLoad(water,p,0,0).r;
    var depth=textureLoad(water,p,1,0).r;
    let cells=count[0];
    if (cells>0u&&eligible(id.xy,dims.x)) {
        depth+=source.metrics.z/(float(cells)*source.metrics.x);
        h=geometry[id.y*dims.x+id.x].x+depth;
    }
    textureStore(output_water,p,0,float4(h));
    textureStore(output_water,p,1,float4(depth));
    textureStore(output_water,p,2,float4(textureLoad(water,p,2,0).r));
    textureStore(output_water,p,3,float4(textureLoad(water,p,3,0).r));
}
