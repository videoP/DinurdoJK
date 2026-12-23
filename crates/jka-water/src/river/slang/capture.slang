// WaterAdvanced cached stages 5/6: depth projection, contour dilation,
// bridge selection and two-cell border. See capture.rs / provenance.json.
// Original algorithms Copyright Epic Games, Inc. All Rights Reserved.

struct Settings {
    uint4 dimensions;
    float4 size;
    float4 cameras[5];
};

struct Contours {
    float4 first;
    float4 second;
};

Contours djk_make_Contours(float4 v_first, float4 v_second) { Contours r = (Contours)0; r.first = v_first; r.second = v_second; return r; }

[[vk::binding(0, 0)]] ConstantBuffer<Settings> params : register(b0, space0);

[[vk::binding(1, 0)]] Texture2DArray<float4> depths : register(t1, space0);

// Five tightly packed scalars per cell keep Tsangpo's ~4.9M cells below the
// desktop 128-MiB storage binding limit; vec4+scalar struct arrays pad to 32B.
[[vk::binding(2, 0)]] RWStructuredBuffer<float> contours : register(u2, space0);

uint djk_length_contours() { uint n, stride; contours.GetDimensions(n,stride); return n; }

[[vk::binding(3, 0)]] StructuredBuffer<float4> water_info : register(t3, space0);

uint djk_length_water_info() { uint n, stride; water_info.GetDimensions(n,stride); return n; }

[[vk::binding(4, 0)]] RWStructuredBuffer<float4> geometry : register(u4, space0);

uint djk_length_geometry() { uint n, stride; geometry.GetDimensions(n,stride); return n; }

[[vk::binding(5, 0)]] RWStructuredBuffer<float> previous_bottom : register(u5, space0);

uint djk_length_previous_bottom() { uint n, stride; previous_bottom.GetDimensions(n,stride); return n; }

float depth_at(int2 cell, int layer) {
    return textureLoad(depths, clamp(cell, int2(0), int2(int(params.dimensions.w) - 1)), layer, 0).x;
}

float bilinear(float2 uv, int layer) {
    let texel = uv * float(params.dimensions.w) - 0.5;
    let lower = int2(floor(texel));
    let f = frac(texel);
    let a = lerp(depth_at(lower, layer), depth_at(lower + int2(1,0), layer), f.x);
    let b = lerp(depth_at(lower + int2(0,1), layer), depth_at(lower + int2(1,1), layer), f.x);
    return lerp(a, b, f.y);
}

[shader("compute")]
[numthreads(8, 8, 1)]
void project_contours(uint3 id : SV_DispatchThreadID) {
    if (any(id.xy >= params.dimensions.xy)) { return; }
    let uv = 0.5 + ((float2(id.xy) + 0.5) / float2(params.dimensions.xy) - 0.5) * params.size.xy / params.size.z;
    float values[5] = {};
    for (var layer = 0; layer < 5; layer++) {
        values[layer] = params.size.w;
        if (all(uv >= float2(0.0)) && all(uv < float2(1.0))) {
            values[layer] = max(params.cameras[layer].x + params.cameras[layer].y * bilinear(uv, layer), params.size.w);
        }
    }
    let i = id.y * params.dimensions.x + id.x;
    for (var layer = 0u; layer < 5u; layer++) {
        contours[i * 5u + layer] = values[layer];
    }
}

Contours load_contours(uint i) {
    return djk_make_Contours(float4(contours[i*5u], contours[i*5u+1u], contours[i*5u+2u], contours[i*5u+3u]), float4(contours[i*5u+4u],0.0,0.0,0.0));
}

[shader("compute")]
[numthreads(8, 8, 1)]
void prepare_geometry(uint3 id : SV_DispatchThreadID) {
    if (any(id.xy >= params.dimensions.xy)) { return; }
    let i = id.y * params.dimensions.x + id.x;
    let cell = load_contours(i);
    let upper = int2(params.dimensions.xy) - 1;
    let radius = int(params.dimensions.z);
    var top = -100000.0;
    var under = -100000.0;
    for (var x = -radius; x <= radius; x++) {
        for (var y = -radius; y <= radius; y++) {
            let p = uint2(clamp(int2(id.xy) + int2(x,y), int2(0), upper));
            let djk_sample = load_contours(p.y * params.dimensions.x + p.x);
            top = max(top, djk_sample.first.w);
            under = max(under, djk_sample.second.x);
        }
    }
    top = max(top, cell.first.y);
    under = min(under, cell.first.z);
    if (water_info[i].x - under <= 0.0 && under > cell.first.x && top > under && top > cell.first.x) {
        top = cell.first.x;
    }
    let border = any(int2(id.xy) < int2(2)) || any(int2(id.xy) > upper - 2);
    geometry[i] = float4(max(top, cell.first.x), djk_select(0.0, 1.0, border), 0.0, 0.0);


    previous_bottom[i] = 0.0;
}
