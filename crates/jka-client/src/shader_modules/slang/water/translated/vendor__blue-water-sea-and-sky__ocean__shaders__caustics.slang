// WP04 translated source fragment: vendor/blue-water-sea-and-sky/ocean/shaders/caustics.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.





struct Caustics {
    float4 centre;
    float4 level;
};[[vk::binding(0, 3)]] ConstantBuffer<Caustics> caustics : register(b0, space3);
[[vk::binding(1, 3)]] [vk::image_format("rgba16f")] RWTexture2D<float4> caustics_out : register(u1, space3);


static const float BEND = 0.25;


float2 slope(float2 xz, float step) {
    var sum = float2(0.0);
    for (var i = int(caustics.level.w); i < int(waves.info.y); i++) {
        let level = log2(step * waves.texels[i]);
        
        if (level < waves.info.x) {
            sum += wp_sample_level(field_derivatives, field_sampler, field_uv(xz, i), i, max(level, 0.0)).xy;
        }
    }
    return sum;
}

[shader("compute")]
[numthreads(8, 8, 1)]
void caustics_main(uint3 id : SV_DispatchThreadID) {
    let texels = uint(caustics.centre.w);
    if (id.x >= texels || id.y >= texels) {
        return;
    }
    let span = caustics.centre.z;
    let held = (float2(id.xy) + 0.5) * (span / float(texels));
    let xz = caustics.centre.xy + (frac((held - caustics.centre.xy) / span + 0.5) - 0.5) * span;
    let step = caustics.level.y;
    let s = BEND * caustics.level.x;
    
    var entered = xz - s * slope(xz, step);
    entered = xz - s * slope(entered, step);
    let east = slope(entered + float2(step, 0.0), step);
    let west = slope(entered - float2(step, 0.0), step);
    let south = slope(entered + float2(0.0, step), step);
    let north = slope(entered - float2(0.0, step), step);
    let hxx = (east.x - west.x) / (2.0 * step);
    let hzz = (south.y - north.y) / (2.0 * step);
    let hxz = ((south.x - north.x) + (east.y - west.y)) / (4.0 * step);
    let spread = abs(1.0 + s * (hxx + hzz) + s * s * (hxx * hzz - hxz * hxz));
    let gain = 1.0 / max(spread, 1.0 / caustics.level.z);
    wp_store(caustics_out, int2(id.xy), float4(gain, 0.0, 0.0, 1.0));
}


