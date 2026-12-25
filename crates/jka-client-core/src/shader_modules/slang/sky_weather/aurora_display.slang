// Adds the aurora sky texture (aurora.slang) over the sky polygons, behind the clouds.
struct AuroraView {
    column_major float4x4 view_projection;
    column_major float4x4 inverse_view_projection;
    /// Width, height, brightness, crossfade from the older to the newer texture.
    float4 viewport_brightness_blend;
    /// 1 for a display-range target, saturation, elevation sine of full strength, unused.
    float4 options;
    /// Cosine and sine of the direction the layer is turned to.
    float4 turn;
};
struct PanoramaDisplay { float4 current_delta_radius; float4 previous_delta_radius; float4 params; float4 reserved; };
[[vk::binding(0,0)]] ConstantBuffer<AuroraView> view;
[[vk::binding(1,0)]] Texture2D<float4> older;
[[vk::binding(2,0)]] Texture2D<float4> newer;
[[vk::binding(3,0)]] SamplerState dome_sampler;
// The cached cloud panorama (blue_water_sky_panorama.slang).
[[vk::binding(0,1)]] ConstantBuffer<PanoramaDisplay> panorama;
[[vk::binding(1,1)]] TextureCube<float4> cloud_current;
[[vk::binding(2,1)]] TextureCube<float4> cloud_previous;
[[vk::binding(3,1)]] SamplerState cloud_sampler;

static const float DOME_SIZE = 1024.0;

[shader("vertex")]
float4 aurora_sky_vertex([[vk::location(0)]] float3 position : TEXCOORD0) : SV_Position {
    float4 clip = mul(view.view_projection, float4(position, 1.0));
    clip.z = 0.0;
    return clip;
}

float3 pixel_direction(float2 pixel) {
    float2 ndc = float2(2.0 * pixel.x / view.viewport_brightness_blend.x - 1.0,
                        1.0 - 2.0 * pixel.y / view.viewport_brightness_blend.y);
    float4 a = mul(view.inverse_view_projection, float4(ndc, 0.75, 1.0));
    float4 b = mul(view.inverse_view_projection, float4(ndc, 0.25, 1.0));
    return normalize(b.xyz / b.w - a.xyz / a.w);
}

float3 aurora_light(float3 d, float2 pixel) {
    if (d.y <= 0.0) return float3(0.0);
    float elevation = d.y;
    d.xz = float2(view.turn.x * d.x + view.turn.y * d.z, view.turn.x * d.z - view.turn.y * d.x);
    float2 h = d.xz / (abs(d.x) + abs(d.y) + abs(d.z));
    float2 uv = clamp(float2(h.x + h.y, h.x - h.y) * 0.5 + 0.5, 0.5 / DOME_SIZE, 1.0 - 0.5 / DOME_SIZE);
    float3 light = lerp(older.SampleLevel(dome_sampler, uv, 0.0).rgb, newer.SampleLevel(dome_sampler, uv, 0.0).rgb,
                        view.viewport_brightness_blend.w);
    // Skies paint their horizon; keep the layer off it.
    light *= view.viewport_brightness_blend.z * smoothstep(0.0, view.options.z, elevation);
    light = max(lerp(float3(dot(light, float3(0.2126, 0.7152, 0.0722))), light, view.options.y), 0.0);
    // Breaks up the steps an 8-bit target leaves in the faint parts.
    float grain = frac(52.9829189 * frac(dot(floor(pixel), float2(0.06711056, 0.00583715))));
    light *= 1.0 + (grain - 0.5) * 0.06;
    if (view.options.x > 0.5) light = light / (1.0 + light);
    return light;
}

[shader("fragment")]
float4 aurora_sky(float4 pixel : SV_Position) : SV_Target0 {
    return float4(aurora_light(pixel_direction(pixel.xy), pixel.xy), 0.0);
}

float3 shell_direction(float3 direction, float4 offset_height) {
    float height = max(offset_height.w, 1.0);
    float3 e = offset_height.xyz;
    if (direction.y <= 0.0 || height - e.y < 0.05 * height) return direction;
    float planet = 6360000.0;
    float b = dot(e, direction) + planet * direction.y;
    float c = dot(e, e) + 2.0 * planet * (e.y - height) - height * height;
    float disc = b * b - c;
    if (disc <= 0.0) return direction;
    return normalize(e + direction * max(-b + sqrt(disc), 0.0));
}

[shader("fragment")]
float4 aurora_sky_behind_clouds(float4 pixel : SV_Position) : SV_Target0 {
    float3 direction = pixel_direction(pixel.xy);
    float cover = 0.0;
    if (panorama.params.x > 0.5) {
        cover = cloud_current.SampleLevel(cloud_sampler, shell_direction(direction, panorama.current_delta_radius), 0.0).a;
        if (panorama.params.y < 0.999) {
            float old = cloud_previous.SampleLevel(cloud_sampler, shell_direction(direction, panorama.previous_delta_radius), 0.0).a;
            cover = lerp(old, cover, smoothstep(0.0, 1.0, panorama.params.y));
        }
    }
    return float4(aurora_light(direction, pixel.xy) * (1.0 - clamp(cover, 0.0, 1.0)), 0.0);
}
