// WP05 composed source translation; no native compiler/reflection results yet.
// Origin: sky_weather.sky.shaders.diagnostics.wgsl.atlas_fragment
// Original upstream licenses apply (vendor/blue-water-sea-and-sky/LICENSE and shader notices).
// Matrices: transposed Slang representation, row_major ABI; WGSL M*v = mul(v,M).


struct VertexOut {
    float4 position : SV_Position;
};
#include "djk_shared/interface__Diagnostics_7aab123b0292.slang"

[[vk::binding(0, 2)]] ConstantBuffer<Diagnostics> diagnostics;

[[vk::binding(0, 3)]] Texture2D<float4> environment_atlas;

[[vk::binding(1, 3)]] SamplerState environment_sampler;

[shader("fragment")]
float4 atlas_fragment(VertexOut djk_in) : SV_Target0 {
    let local = (djk_in.position.xy - diagnostics.origin) / diagnostics.tile;
    return float4(environment_atlas.SampleLevel(environment_sampler, local, 0.0).rgb, 1.0);
}
