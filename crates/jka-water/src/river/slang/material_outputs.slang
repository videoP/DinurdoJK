// Native default NormalGrid R16f quantization, stage-17 normal blur, RGBA16f
// render outputs and Niagara linear post-simulate mips. No sRGB conversion.
// Copyright Epic Games, Inc. All Rights Reserved. presentation-reference.json.

struct Settings {
    uint2 dimensions;
    float2 inverse_size;
};

[[vk::binding(0, 0)]] ConstantBuffer<Settings> settings : register(b0, space0);

[[vk::binding(1, 0)]] StructuredBuffer<float4> raw_surface : register(t1, space0);

uint djk_length_raw_surface() { uint n, stride; raw_surface.GetDimensions(n,stride); return n; }

[[vk::binding(2, 0)]] StructuredBuffer<float4> raw_normals : register(t2, space0);

uint djk_length_raw_normals() { uint n, stride; raw_normals.GetDimensions(n,stride); return n; }

[[vk::binding(3, 0)]] [[vk::image_format("rgba16f")]] RWTexture2D<float4> surface_out : register(u3, space0);

[[vk::binding(4, 0)]] [[vk::image_format("rgba16f")]] RWTexture2D<float4> normals_grid_out : register(u4, space0);

[shader("compute")]
[numthreads(8, 8, 1)]
void write_fields(uint3 id : SV_DispatchThreadID) {
    if (any(id.xy>=settings.dimensions)) { return; }
    let index=id.x+id.y*settings.dimensions.x;




    var render_surface = raw_surface[index];
    render_surface.x = clamp(render_surface.x, -65500.0, 65500.0);
    textureStore(surface_out,id.xy,render_surface);
    textureStore(normals_grid_out,id.xy,raw_normals[index]);
}

[[vk::binding(5, 0)]] Texture2D<float4> normals_grid : register(t5, space0);

[[vk::binding(6, 0)]] [[vk::image_format("rgba16f")]] RWTexture2D<float4> normals_out : register(u6, space0);

[shader("compute")]
[numthreads(8, 8, 1)]
void blur_normals(uint3 id : SV_DispatchThreadID) {
    if (any(id.xy>=settings.dimensions)) { return; }
    var total=0.0; var sum=float3(0.0);
    for (var xx=-1;xx<=1;xx++) { for (var yy=-1;yy<=1;yy++) {
            let at=clamp(int2(id.xy)+int2(xx,yy),int2(0),int2(settings.dimensions)-int2(1));
            let weight=length(float2(1.0)-abs(float2(float(xx),float(yy)))/2.0);
            total+=weight; sum+=textureLoad(normals_grid,at,0).xyz*weight;
    }}
    if (total>1e-5) { sum/=total; }
    let magnitude=length(sum);
    if (magnitude>1e-5) { sum/=magnitude; }
    textureStore(normals_out,id.xy,float4(sum,0.0));
}

[[vk::binding(7, 0)]] Texture2D<float4> mip_in : register(t7, space0);

[[vk::binding(8, 0)]] SamplerState mip_sampler : register(s8, space0);

[[vk::binding(9, 0)]] [[vk::image_format("rgba16f")]] RWTexture2D<float4> mip_out : register(u9, space0);

[shader("compute")]
[numthreads(8, 8, 1)]
void generate_mip(uint3 id : SV_DispatchThreadID) {
    if (any(id.xy>=settings.dimensions)) { return; }
    let uv=(float2(id.xy)+float2(0.5))*settings.inverse_size;
    textureStore(mip_out,id.xy,textureSampleLevel(mip_in,mip_sampler,uv,0.0));
}
