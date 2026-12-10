// DJK_NATIVE_DXIL_RECIPE hiz_build
// WP03 source port; original WGSL remains authoritative until validation.
#include "abi.slang"
// Hi-Z pyramid, mip 0: reduces the camera depth buffer into a texture whose
// sides are the previous power of two of the viewport.
//
// Camera depth is reversed-Z (near -> 1, far -> 0), so the conservative
// occluder depth over a region is the MINIMUM (the farthest surface), and an
// undrawn pixel (cleared to 0) correctly poisons the region to "not occluded".
//
// Every pyramid texel owns the exact range of source pixels its UV interval
// overlaps (1..3 pixels per axis, because the ratio is in [1, 2)). Together
// with exact 2x2 reductions above this mip, texel i of every level covers
// exactly UV [i/n, (i+1)/n), which is what the culling shader indexes with.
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
    let x0 = (gid.x * src_size.x) / dst_size.x;
    let y0 = (gid.y * src_size.y) / dst_size.y;
    let x1 = min(((gid.x + 1u) * src_size.x + dst_size.x - 1u) / dst_size.x, src_size.x);
    let y1 = min(((gid.y + 1u) * src_size.y + dst_size.y - 1u) / dst_size.y, src_size.y);

    var farthest = 1.0;
    for (uint y = y0; y < y1; y += 1u) {
        for (uint x = x0; x < x1; x += 1u) {
            farthest = min(farthest, source_depth.Load(int3(int2(int(x), int(y)), 0)));
        }
    }
    target_depth[gid.xy] = farthest;
}

