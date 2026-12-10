// DJK_NATIVE_DXIL_RECIPE hiz_reduce
// WP03 source port; original WGSL remains authoritative until validation.
#include "abi.slang"
// Hi-Z pyramid, mips 1..: exact 2x2 reduction of the power-of-two pyramid.
//
// Reversed-Z: the conservative occluder depth is the MINIMUM (farthest). Every
// level is exactly half the one below (clamped at one texel on a short axis),
// so no row or column is ever dropped and UV maps exactly onto texels.
#ifdef DJK_NATIVE_DXIL
Texture2D<float> source_depth : DJK_REG_0_0;
RWTexture2D<float> target_depth : DJK_REG_0_1;
#else
[[vk::binding(0, 0)]] Texture2D<float> source_depth : register(t0, space0);
[[vk::binding(1, 0)]] [[vk::image_format("r32f")]] RWTexture2D<float> target_depth : register(u1, space0);
#endif

[shader("compute")] [numthreads(8, 8, 1)]
void cs_main(uint3 gid : SV_DispatchThreadID) {
    let dst_size = dimensions(target_depth);
    if (gid.x >= dst_size.x || gid.y >= dst_size.y) {
        return;
    }

    let src_size = dimensions(source_depth, 0);
    let base = uint2(gid.xy) * 2u;
    let max_coord = max(src_size, uint2(1u)) - uint2(1u);
    let p00 = min(base, max_coord);
    let p10 = min(base + uint2(1u, 0u), max_coord);
    let p01 = min(base + uint2(0u, 1u), max_coord);
    let p11 = min(base + uint2(1u, 1u), max_coord);

    let d00 = source_depth.Load(int3(int2(p00), 0));
    let d10 = source_depth.Load(int3(int2(p10), 0));
    let d01 = source_depth.Load(int3(int2(p01), 0));
    let d11 = source_depth.Load(int3(int2(p11), 0));
    let farthest = min(min(d00, d10), min(d01, d11));
    target_depth[gid.xy] = farthest;
}

