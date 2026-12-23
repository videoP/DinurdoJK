// WP04 translated source fragment: crates/jka-client-core/src/ocean/optics/procedural.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.


[[vk::binding(0, 0)]] [vk::image_format("rgba8")] RWTexture2DArray<float4> frames : register(u0, space0);

[shader("compute")]
[numthreads(8, 8, 1)]
void main(uint3 gid : SV_DispatchThreadID) {
    if (gid.x >= 256u || gid.y >= 256u || gid.z >= 8u) { return; }
    let tau = 6.283185307179586;
    let p = (float2(gid.xy) + float2(0.5)) * (tau / 256.0);
    var wp_output = float4(0.0);
    for (var channel = 0u; channel < 4u; channel += 1u) {
    let t = float(gid.z * 4u + channel) * (tau / 32.0);
    
    
    let warp = float2(
        sin(p.y * 3.0 + t) + 0.45 * sin(p.x * 5.0 - t * 2.0),
        cos(p.x * 4.0 - t) + 0.38 * sin(p.y * 7.0 + t * 3.0)
    ) * 0.16;
    let q = p + warp;
    let a = 0.67 * sin(q.x * 4.0 + q.y * 3.0 + t)
          + 0.56 * sin(q.x * 7.0 - q.y * 4.0 - t * 2.0)
          + 0.44 * cos(q.x * 2.0 + q.y * 8.0 + t * 3.0);
    let b = 0.72 * cos(q.x * 5.0 - q.y * 6.0 - t)
          + 0.48 * sin(q.x * 9.0 + q.y * 2.0 + t * 2.0);
    let web = exp2(-14.0 * a * a) * 0.86 + exp2(-24.0 * b * b) * 0.40;
    let brightness = clamp(web, 0.0, 1.0);
    wp_output[channel] = brightness;
    }
    wp_store(frames, int2(gid.xy), int(gid.z), wp_output);
}


