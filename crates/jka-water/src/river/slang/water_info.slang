// Source: WaterInfoMerge.usf / WaterInfoFinalize.usf / WaterDataFunctions.ush.
// Original algorithms Copyright Epic Games, Inc. All Rights Reserved.
// rgba16float is instantiated to the selected native RGBA16f / RGBA32f.

struct Parameters {
    uint4 dimensions;
    uint4 simulation;
    float4 heights;
    float4 controls;
    float4 grid;
    float4 zone;
};

struct Pixel {
    float4 depths;
    float4 velocity;
};

[[vk::binding(0, 0)]] ConstantBuffer<Parameters> p : register(b0, space0);

[[vk::binding(1, 0)]] StructuredBuffer<Pixel> input_pixels : register(t1, space0);

uint djk_length_input_pixels() { uint n, stride; input_pixels.GetDimensions(n,stride); return n; }

[[vk::binding(2, 0)]] Texture2D<float4> encoded_input : register(t2, space0);

[[vk::binding(3, 0)]] [[vk::image_format("rgba16f")]] RWTexture2D<float4> encoded_output : register(u3, space0);

[[vk::binding(4, 0)]] SamplerState zone_sampler : register(s4, space0);

[[vk::binding(5, 0)]] RWStructuredBuffer<float4> decoded : register(u5, space0);

uint djk_length_decoded() { uint n, stride; decoded.GetDimensions(n,stride); return n; }

float normalized(float height, float minimum, float maximum) {
    if (minimum==maximum) { return 1.0; }
    return clamp((height-minimum)/(maximum-minimum),0.0,1.0);
}

[shader("compute")]
[numthreads(8, 8, 1)]
void merge(uint3 id : SV_DispatchThreadID) {
    if (any(id.xy>=p.dimensions.xy)) { return; }
    let input=input_pixels[id.y*p.dimensions.x+id.x];
    let ground=max(p.heights.w-input.depths.x,p.heights.z);
    let water=p.heights.w-input.depths.y;
    var dilation=p.heights.w-input.depths.z;
    let has_dilation=dilation<=p.heights.y && dilation>=p.heights.x;
    var valid_water=water>=p.heights.x;
    if (has_dilation && water+128.0<ground) { valid_water=false; }
    let g=normalized(ground,p.heights.z,p.heights.y);
    var result=float4(0.0,0.0,0.0,g);
    if (valid_water) { result=float4(input.velocity.xy,normalized(water,p.heights.x,p.heights.y),g); }
    else if (has_dilation) {
        if (dilation>ground) { dilation=ground-p.controls.x; }
        result=float4(0.0,0.0,normalized(dilation,p.heights.x,p.heights.y),g);
    }
    textureStore(encoded_output,int2(id.xy),result);
}

float4 load_encoded(int2 at) {
    if (any(at<int2(0)) || any(at>=int2(p.dimensions.xy))) { return float4(0.0); }
    return textureLoad(encoded_input,at,0);
}

[shader("compute")]
[numthreads(8, 8, 1)]
void finalize(uint3 id : SV_DispatchThreadID) {
    if (any(id.xy>=p.dimensions.xy)) { return; }
    var accum=float2(0.0); float neighbours =0.0;
    let radius=int(p.dimensions.z);
    for(var x=-radius;x<=radius;x++) { for(var y=-radius;y<=radius;y++) {
            let v=load_encoded(int2(id.xy)+int2(x,y));
            let water=v.z*(p.heights.y-p.heights.x)+p.heights.x;
            let ground=v.w*(p.heights.y-p.heights.z)+p.heights.z;
            if (water>ground) { accum+=v.xy; neighbours+=1.0; }
    }}
    if (neighbours>0.0) { accum/=neighbours; }
    let v=load_encoded(int2(id.xy));
    textureStore(encoded_output,int2(id.xy),float4(accum,v.zw));
}

[shader("compute")]
[numthreads(8, 8, 1)]
void decode(uint3 id : SV_DispatchThreadID) {
    if (any(id.xy>=p.simulation.xy)) { return; }
    let unit=(float2(id.xy)+0.5)/float2(p.simulation.xy);
    let world=unit*p.grid.zw+p.grid.xy;
    let uv=(world-p.zone.xy)/p.zone.zw;


    let v=textureSampleLevel(encoded_input,zone_sampler,uv,0.0);
    let ground=v.w*(p.heights.y-p.heights.z)+p.heights.z;
    var water=v.z*(p.heights.y-p.heights.x)+p.heights.x;
    if (v.z<=0.0) { water=ground-256.0; }
    let velocity=(v.xy-0.5)*2.0*p.controls.y;
    decoded[id.y*p.simulation.x+id.x]=float4(water-p.controls.z,water-ground,velocity);
}
