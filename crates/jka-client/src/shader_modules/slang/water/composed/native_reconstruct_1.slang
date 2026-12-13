// WP04 source candidate, offline assembled before translation.
// 
#include "../translated/wp04_compat.slang"
#include "djk_shared/water__native_reconstruct_common_01.slang"

struct VertexIn {
    [[vk::location(0)]] float2 position : TEXCOORD0;
    [[vk::location(1)]] float2 level : TEXCOORD1;
    uint instance : SV_InstanceID;
};struct VertexOut {
    precise float4 clip : SV_Position;
    [[vk::location(0)]] float2 grid : TEXCOORD0;
    [[vk::location(1)]] float3 world : TEXCOORD1;
};float2 glsl_mod(float2 x, float y) {
    return x - y * floor(x / y);
}
#include "djk_shared/water__native_reconstruct_common_02.slang"
    if (jka_adaptive_full(int2(wp_input.clip.xy))) { discard; return float4(0.0); }
#include "djk_shared/water__native_reconstruct_common_03.slang"
uint jka_adaptive_tile(int2 pixel) {
    let across = (int(wp_dims(reduced_color).x) + 7) / 8;
    let tile = pixel / 16;
    return jka_adaptive_tiles[tile.y * across + tile.x];
}

bool jka_adaptive_full(int2 pixel) {
    return jka_adaptive_tile(pixel) != 0u;
}



float3 jka_adaptive_tint(float3 color, int2 pixel) {
    if (jka_boundary.scale.w >= 0.0) { return color; }
    let reason = jka_adaptive_tile(pixel);
    let tint = select(reason == 1u, float3(1.0, 0.9, 0.1), select(reason == 2u, float3(0.1, 0.3, 1.0), float3(1.0, 0.1, 0.1)));
    let level = dot(color, float3(0.2126, 0.7152, 0.0722));
    return lerp(color, tint * max(level, 0.05) * 2.0, 0.6);
}
#include "djk_shared/helpers__wp_array_070a0c395f_5334b3a64a99.slang"
#include "djk_shared/helpers__wp_array_b7a4d0e81d_0219d79181cb.slang"
#include "djk_shared/helpers__wp_array_3ae58f7b00_f7df8de479f8.slang"
#include "djk_shared/helpers__wp_array_6e5ea2a2e1_97ce708b6825.slang"
#include "djk_shared/helpers__wp_array_9ae7192ab7_0ad0b7d54109.slang"
