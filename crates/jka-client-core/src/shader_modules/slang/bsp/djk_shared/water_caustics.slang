// Reflected water light: sunlight mirrored by the water below onto the
// surfaces above it, as moving caustics (renderer/lighting/water_caustics.rs).
// The transport is our own approximation; the caustic maps and their lookup
// are Tidewater's (_causticsSample, tw_caustics_73c78328.slang). The field
// holds the open-sky water height (x) and the nearest water's height (y).
struct WaterCaustics {
    float4 sun;      // xyz toward the light (renderer space), w 1 while lit
    float4 radiance; // rgb light x Fresnel reflectance x strength
    float4 field;    // xy field origin (x, z), z texel size, w units per metre
    float4 shape;    // xy texel counts, z reach (units)
};
[[vk::binding(32, 3)]] Texture2D<float2> water_caustic_field : register(t32, space3);
[[vk::binding(33, 3)]] Texture2D<float4> water_caustic_fine : register(t33, space3);
[[vk::binding(34, 3)]] Texture2D<float4> water_caustic_broad : register(t34, space3);
[[vk::binding(35, 3)]] SamplerState water_caustic_sampler : register(s35, space3);
[[vk::binding(36, 3)]] ConstantBuffer<WaterCaustics> water_caustics : register(b36, space3);

// Tidewater's _causticsStretch: each gradient at least the blur level's texel.
float2 water_caustic_stretch(float2 g, float min_length) {
    return g * max(min_length / max(length(g), 1e-9), 1.0);
}

// Light to add to the surface's own light (lightmap / vertex light units).
float3 water_caustic_light(float3 world_position, float3 normal) {
    if (!ENABLE_WATER_CAUSTICS) { return float3(0.0); }
    // Screen derivatives first, while every lane is still here.
    let dpdx = ddx(world_position);
    let dpdy = ddy(world_position);
    if (water_caustics.sun.w < 0.5) { return float3(0.0); }
    let sun = water_caustics.sun.xyz;
    let size = water_caustics.shape.xy;
    let cell = (world_position.xz - water_caustics.field.xy) / water_caustics.field.z;
    if (any(cell < float2(0.0)) || any(cell >= size)) { return float3(0.0); }
    // The receiver must be above the nearest water, within reach of it.
    let level = water_caustic_field.Load(int3(int2(cell), 0)).y;
    let above = world_position.y - level;
    let travel = above / sun.y;
    let reach = water_caustics.shape.z;
    if (above <= 2.0 || above >= reach) { return float3(0.0); }
    // The light arrives from the water point back along the mirrored sun ray.
    let toward_water = float3(sun.x, -sun.y, sun.z);
    let facing = dot(normal * rsqrt(max(dot(normal, normal), 1e-20)), toward_water);
    if (facing <= 0.0) { return float3(0.0); }
    let slant = sun.xz / sun.y;
    let water = world_position.xz + slant * above;
    let water_cell = (water - water_caustics.field.xy) / water_caustics.field.z;
    if (any(water_cell < float2(0.0)) || any(water_cell >= size)) { return float3(0.0); }
    // Open water at that level there (x is empty under a roof).
    if (abs(water_caustic_field.Load(int3(int2(water_cell), 0)).x - level) > 4.0) { return float3(0.0); }

    // Tidewater metres. A mirror turns a surface slope s by 2s where Tidewater's
    // refraction turns it by about s/4, so a reflected path of t metres focuses
    // like a refracted depth of 8t.
    let metres = 1.0 / water_caustics.field.w;
    let entry = water * metres;
    let travel_m = travel * metres;
    let depth = travel_m * 8.0;
    let gdx = (dpdx.xz + slant * dpdx.y) * metres;
    let gdy = (dpdy.xz + slant * dpdy.y) * metres;
    // The least blur is the sun disc (0.53 degrees) spread over the path.
    let fine_level = log2(max(0.0093 * travel_m * (512.0 / 7.1), 1.0));
    let fine_min = exp2(fine_level) / 512.0;
    let t = water_caustic_fine.SampleGrad(water_caustic_sampler, entry / 7.1,
        water_caustic_stretch(gdx / 7.1, fine_min), water_caustic_stretch(gdy / 7.1, fine_min));
    let g = lerp(t.x, t.y, saturate((depth - 1.2) / 2.8));
    let broad_min = exp2(1.5) / 256.0;
    let b = water_caustic_broad.SampleGrad(water_caustic_sampler, entry / 33.3,
        water_caustic_stretch(gdx / 33.3, broad_min), water_caustic_stretch(gdy / 33.3, broad_min));
    let br = lerp(b.x, b.y, saturate(depth / 9.0));
    // 1.125: Tidewater's soft limit leaves flat water at 1 / 1.125.
    var c = g * lerp(1.0, br, 0.6) * 1.125;
    // No caustics right at the surface (Tidewater's smoothstep over depth).
    c = lerp(1.0, c, smoothstep(0.03, 0.5, depth));
    let fade = 1.0 - smoothstep(reach * 0.55, reach, above);
    return water_caustics.radiance.rgb * (c * facing * fade);
}
