// WP05 composed source translation; no native compiler/reflection results yet.
// Origin: sky_weather.renderer.environment.blue_water_sky_cached.wgsl.sky_color.sdr
// Original upstream licenses apply (vendor/blue-water-sea-and-sky/LICENSE and shader notices).
// Matrices: transposed Slang representation, row_major ABI; WGSL M*v = mul(v,M).


struct CachedSkyCamera {
    row_major float4x4 view_projection;
    row_major float4x4 inverse_view_projection;
    float4 viewport;
};

[[vk::binding(0, 0)]] ConstantBuffer<CachedSkyCamera> host;

static const uint AERIAL_COLUMNS = 32u;

static const uint AERIAL_ROWS = 32u;

[[vk::binding(12, 1)]] StructuredBuffer<uint2> aerial_texels;
#include "djk_shared/helpers__half_value_dbded5eb9200.slang"

static const float AERIAL_SLICES = 32.0;
#include "djk_shared/atmosphere__aerial_over_sky_d0d6f67e2631.slang"

[[vk::binding(2, 0)]] Texture2D<float4> sky_down;

[[vk::binding(3, 0)]] SamplerState sky_sampler;

[[vk::binding(1, 0)]] Texture2DArray<float4> sky_faces;
#include "djk_shared/screen__sample_sky_faces_33f16a3cdd11.slang"

[shader("fragment")]
float4 sky_color(float4 pixel : SV_Position) : SV_Target0 {
    let ndc = float2(2.0 * pixel.x / host.viewport.x - 1.0,
                        1.0 - 2.0 * pixel.y / host.viewport.y);
    let a = mul(float4(ndc, 0.75, 1.0), host.inverse_view_projection);
    let b = mul(float4(ndc, 0.25, 1.0), host.inverse_view_projection);
    let direction = normalize(b.xyz / b.w - a.xyz / a.w);
    var radiance = aerial_over_sky(sample_sky_faces(direction), pixel.xy / host.viewport.xy);
    radiance = max(radiance, float3(0.0));
    radiance = radiance / (float3(1.0) + radiance);
    return float4(radiance, 1.0);
}
