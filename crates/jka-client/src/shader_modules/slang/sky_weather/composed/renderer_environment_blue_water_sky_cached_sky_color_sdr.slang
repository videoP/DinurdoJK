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

float half_value(uint bits) {
    let exponent = (bits >> 10u) & 0x1fu;
    if (exponent == 0u) {
        return 0.0;
    }
    return asfloat(((bits & 0x8000u) << 16u) | ((exponent + 112u) << 23u) | ((bits & 0x3ffu) << 13u));
}

float4 aerial_texel(uint x, uint y, uint layer) {
    let packed = aerial_texels[x + AERIAL_COLUMNS * (y + AERIAL_ROWS * layer)];
    return float4(
        half_value(packed.x & 0xffffu),
        half_value(packed.x >> 16u),
        half_value(packed.y & 0xffffu),
        half_value(packed.y >> 16u));
}

float4 aerial_layer(float2 uv, uint layer) {
    let size = float2(float(AERIAL_COLUMNS), float(AERIAL_ROWS));
    let at = clamp(clamp(uv, float2(0.0), float2(1.0)) * size - 0.5, float2(0.0), size - 1.0);
    let low = uint2(floor(at));
    let high = min(low + 1u, uint2(AERIAL_COLUMNS - 1u, AERIAL_ROWS - 1u));
    let f = at - floor(at);
    let top = lerp(aerial_texel(low.x, low.y, layer), aerial_texel(high.x, low.y, layer), f.x);
    let bottom = lerp(aerial_texel(low.x, high.y, layer), aerial_texel(high.x, high.y, layer), f.x);
    return lerp(top, bottom, f.y);
}

static const float AERIAL_SLICES = 32.0;

float3 aerial_over_sky(float3 color, float2 uv) {
    let haze = aerial_layer(uv, 2u * uint(AERIAL_SLICES));
    return color * (1.0 - haze.a) + haze.rgb;
}

[[vk::binding(2, 0)]] Texture2D<float4> sky_down;

[[vk::binding(3, 0)]] SamplerState sky_sampler;

[[vk::binding(1, 0)]] Texture2DArray<float4> sky_faces;

float3 sample_sky_faces(float3 direction) {
    let abs_dir = abs(direction);
    float2 uv = {};
    int layer = {};
    if (abs_dir.x >= abs_dir.y && abs_dir.x >= abs_dir.z) {
        let inv_major = 1.0 / abs_dir.x;
        if (direction.x >= 0.0) {
            uv = float2(-direction.z, -direction.y) * inv_major;
            layer = 0;
        } else {
            uv = float2( direction.z, -direction.y) * inv_major;
            layer = 1;
        }
    } else if (abs_dir.y >= abs_dir.z) {
        let inv_major = 1.0 / abs_dir.y;
        if (direction.y < 0.0) {

            uv = float2(direction.x, -direction.z) * inv_major;
            return sky_down.SampleLevel(sky_sampler, uv * 0.5 + 0.5, 0.0).rgb;
        }
        uv = float2(direction.x, direction.z) * inv_major;
        layer = 2;
    } else {
        let inv_major = 1.0 / abs_dir.z;
        if (direction.z >= 0.0) {
            uv = float2( direction.x, -direction.y) * inv_major;
            layer = 3;
        } else {
            uv = float2(-direction.x, -direction.y) * inv_major;
            layer = 4;
        }
    }
    return sky_faces.SampleLevel(sky_sampler, float3(uv * 0.5 + 0.5, float(layer)), 0.0).rgb;
}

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
