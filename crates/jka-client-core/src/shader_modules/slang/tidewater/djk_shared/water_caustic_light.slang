// Caustic light of the map's water (renderer/lighting/water_caustics.rs): mirrored up onto the surfaces above
// it, and focused down onto the bed. One copy for the world and the models, which bind the resources.
// The maps and their lookup are Tidewater's (_causticsAt, tw_caustics_73c78328.slang); the transport of the
// reflected light is our own approximation.
struct WaterCaustics {
    float4 sun;      // xyz toward the light (renderer space), w 1 while lit
    float4 radiance; // rgb light x Fresnel reflectance x strength, w strength on the bed (r_waterCaustics)
    float4 field;    // xy field origin (x, z), z texel size, w units per metre
    float4 shape;    // xy texel counts, z reach of the reflected light (units, 0 = none), w height of the topmost water
    float4 local;    // water without a sun: x reflectance x strength, y 1 when open water has it too, z strength on the bed
};
// The field holds the open-sky water height (x), the nearest water's height (y), the bottom of the water
// under x (z) and the height the nearest water's local light stops at (w). A second block of rows holds that
// light: rgb, and its packed lean (w: 0 none, negative on open water).

// Tidewater's _causticsStretch: each gradient at least the blur level's texel.
float2 waterCausticStretch(float2 g, float min_length) {
    return g * max(min_length / max(length(g), 1e-9), 1.0);
}

// Focused light at `depth` metres under the entry point (metres), as Tidewater has it. `blur` is the finest map
// level, gdx / gdy the pixel's footprint at the entry point.
float waterCausticPattern(Texture2D<float4> fine, Texture2D<float4> broad, SamplerState samp,
    float2 entry, float depth, float blur, float2 gdx, float2 gdy) {
    let fine_min = exp2(blur) / 512.0;
    let t = fine.SampleGrad(samp, entry / 7.1,
        waterCausticStretch(gdx / 7.1, fine_min), waterCausticStretch(gdy / 7.1, fine_min));
    let g = lerp(t.x, t.y, saturate((depth - 1.2) / 2.8));
    let broad_min = exp2(1.5) / 256.0;
    let b = broad.SampleGrad(samp, entry / 33.3,
        waterCausticStretch(gdx / 33.3, broad_min), waterCausticStretch(gdy / 33.3, broad_min));
    let br = lerp(b.x, b.y, saturate(depth / 9.0));
    return g * lerp(1.0, br, 0.6);
}
// Tidewater's soft limit leaves flat water at 1 / 1.125; our own transports undo it.
static const float WATER_CAUSTIC_FLAT = 1.125;

// The local light the water at `source` mirrors, bilinear so that shores and lamps fade; `axis` is the
// horizontal way from the receiver to the water.
float3 waterLocalLight(WaterCaustics water, Texture2D<float4> field, float2 source, float level, float height, float2 axis) {
    let size = int2(water.shape.xy);
    let cell = (source - water.field.xy) / water.field.z;
    if (any(cell < float2(0.0)) || any(cell >= water.shape.xy)) { return float3(0.0); }
    let corner = floor(cell - 0.5);
    let part = cell - 0.5 - corner;
    var sum = float3(0.0);
    for (int i = 0; i < 4; i += 1) {
        let step = int2(i & 1, i >> 1);
        let at = clamp(int2(corner) + step, int2(0), size - 1);
        // The same water, and no roof between it and the receiver. Per texel, or the light stops at texel edges.
        let here = field.Load(int3(at, 0));
        let under_roof = saturate((here.w - height) / water.field.z);
        if (abs(here.y - level) > 4.0 || under_roof <= 0.0) { continue; }
        let light = field.Load(int3(at.x, at.y + size.y, 0));
        if (light.w == 0.0 || (light.w < 0.0 && water.local.y < 0.5)) { continue; }
        let packed = abs(light.w) - 1.0;
        let high = floor(packed / 2048.0);
        let lean = float2(high, packed - high * 2048.0) / 2047.0 * 2.0 - 1.0;
        let weight = (step.x == 1 ? part.x : 1.0 - part.x) * (step.y == 1 ? part.y : 1.0 - part.y);
        sum += light.rgb * (weight * under_roof * max(1.0 + dot(lean, axis), 0.0));
    }
    return sum;
}

// Share of open water at `level` around `cell` (x of the field is empty under a roof), bilinear like the local light.
float waterOpenShare(WaterCaustics water, Texture2D<float4> field, float2 cell, float level) {
    let corner = floor(cell - 0.5);
    let part = cell - 0.5 - corner;
    var share = 0.0;
    for (int i = 0; i < 4; i += 1) {
        let step = int2(i & 1, i >> 1);
        let at = clamp(int2(corner) + step, int2(0), int2(water.shape.xy) - 1);
        if (abs(field.Load(int3(at, 0)).x - level) > 4.0) { continue; }
        share += (step.x == 1 ? part.x : 1.0 - part.x) * (step.y == 1 ? part.y : 1.0 - part.y);
    }
    return share;
}

// Water without a sun mirrors light from all around: a wall takes it at 45 degrees from the water in front of
// it, a ceiling from below. Three fixed directions blended by the normal, so facets do not break the pattern.
float3 waterCausticLocal(WaterCaustics water, Texture2D<float4> field, Texture2D<float4> fine,
    Texture2D<float4> broad, SamplerState samp, float3 world_position, float3 n, float level, float above,
    float3 dpdx, float3 dpdy) {
    let metres = 1.0 / water.field.w;
    let ways = float3(n.x * n.x, n.y < 0.0 ? n.y * n.y : 0.0, n.z * n.z);
    var sum = float3(0.0);
    for (int i = 0; i < 3; i += 1) {
        let axis = i == 0 ? float2(n.x < 0.0 ? -1.0 : 1.0, 0.0) : i == 2 ? float2(0.0, n.z < 0.0 ? -1.0 : 1.0) : float2(0.0);
        let stretch = i == 1 ? 1.0 : 1.41421356;
        let facing = (dot(n.xz, axis) - n.y) / stretch;
        if (ways[i] < 0.02 || facing <= 0.0) { continue; }
        let source = world_position.xz + axis * above;
        let light = waterLocalLight(water, field, source, level, world_position.y, axis);
        if (all(light <= float3(0.0))) { continue; }
        let travel_m = above * stretch * metres;
        let depth = travel_m * 8.0;
        // Lamps are wider than the sun disc.
        var c = waterCausticPattern(fine, broad, samp, source * metres, depth,
            log2(max(0.015 * travel_m * (512.0 / 7.1), 1.0)),
            (dpdx.xz + axis * dpdx.y) * metres, (dpdy.xz + axis * dpdy.y) * metres) * WATER_CAUSTIC_FLAT;
        c = lerp(1.0, c, smoothstep(0.03, 0.5, depth));
        sum += light * (c * facing * ways[i]);
    }
    return sum * water.local.x;
}

// Light to add to the surface's own light (lightmap / vertex light units). dpdx, dpdy: of world_position.
float3 waterCausticReflected(WaterCaustics water, Texture2D<float4> field, Texture2D<float4> fine,
    Texture2D<float4> broad, SamplerState samp, float3 world_position, float3 normal, float3 dpdx, float3 dpdy) {
    let reach = water.shape.z;
    if (reach <= 0.0 || (water.sun.w < 0.5 && water.local.x <= 0.0)) { return float3(0.0); }
    let sun = water.sun.xyz;
    let size = water.shape.xy;
    let cell = (world_position.xz - water.field.xy) / water.field.z;
    if (any(cell < float2(0.0)) || any(cell >= size)) { return float3(0.0); }
    // The receiver must be above the nearest water, within reach of it.
    let level = field.Load(int3(int2(cell), 0)).y;
    let above = world_position.y - level;
    if (above <= 2.0 || above >= reach) { return float3(0.0); }
    let n = normal * rsqrt(max(dot(normal, normal), 1e-20));
    // It rises softly from the waterline, which would cut it off in a hard line, and fades over its whole reach.
    let rise = min(water.field.w * 0.75, reach * 0.25);
    let fade = smoothstep(2.0, 2.0 + rise, above) * (1.0 - smoothstep(0.0, reach, above));
    var local = float3(0.0);
    if (water.local.x > 0.0) {
        local = waterCausticLocal(water, field, fine, broad, samp, world_position, n, level, above, dpdx, dpdy) * fade;
    }
    if (water.sun.w < 0.5) { return local; }
    let travel = above / sun.y;
    // The light arrives from the water point back along the mirrored sun ray.
    let toward_water = float3(sun.x, -sun.y, sun.z);
    let facing = dot(n, toward_water);
    if (facing <= 0.0) { return local; }
    let slant = sun.xz / sun.y;
    let source = world_position.xz + slant * above;
    let source_cell = (source - water.field.xy) / water.field.z;
    if (any(source_cell < float2(0.0)) || any(source_cell >= size)) { return local; }
    let open = waterOpenShare(water, field, source_cell, level);
    if (open <= 0.0) { return local; }

    // Tidewater metres. A mirror turns a surface slope s by 2s where Tidewater's
    // refraction turns it by about s/4, so a reflected path of t metres focuses
    // like a refracted depth of 8t.
    let metres = 1.0 / water.field.w;
    let travel_m = travel * metres;
    let depth = travel_m * 8.0;
    // The least blur is the sun disc (0.53 degrees) spread over the path.
    var c = waterCausticPattern(fine, broad, samp, source * metres, depth,
        log2(max(0.0093 * travel_m * (512.0 / 7.1), 1.0)),
        (dpdx.xz + slant * dpdx.y) * metres, (dpdy.xz + slant * dpdy.y) * metres) * WATER_CAUSTIC_FLAT;
    // No caustics right at the surface (Tidewater's smoothstep over depth).
    c = lerp(1.0, c, smoothstep(0.03, 0.5, depth));
    return local + water.radiance.rgb * (c * facing * fade * open);
}

// Factor on the direct light of a surface in the water: Tidewater's hookDirectModulation without its absorption,
// which the lakes and stock water draw themselves. 1 outside the water, in shade and with r_waterCaustics 0.
float waterCausticBed(WaterCaustics water, Texture2D<float4> field, Texture2D<float4> fine,
    Texture2D<float4> broad, SamplerState samp, float3 world_position, float3 normal, float3 dpdx, float3 dpdy) {
    let sunlit = water.radiance.w > 0.0 && water.sun.w >= 0.5;
    if (world_position.y >= water.shape.w || !(sunlit || water.local.z > 0.0)) { return 1.0; }
    let size = water.shape.xy;
    let cell = (world_position.xz - water.field.xy) / water.field.z;
    if (any(cell < float2(0.0)) || any(cell >= size)) { return 1.0; }
    let here = field.Load(int3(int2(cell), 0));
    let metres = 1.0 / water.field.w;
    let depth = (here.y - world_position.y) * metres;
    // Below the water's bottom lies another room. The bed itself may be a little under it.
    if (depth <= 0.03 || depth >= 60.0 || world_position.y < here.z - 4.0) { return 1.0; }
    if (water.local.z > 0.0) {
        // Without a sun the light comes from all around: straight down onto a floor, and onto a wall or a
        // column slanted from the water in front of it. Directions blended as in waterCausticLocal.
        let n = normal * rsqrt(max(dot(normal, normal), 1e-20));
        // A texel in front of a wall: the field is empty inside the solids that cross the surface.
        let own = field.Load(int3(int2(cell + n.xz) + int2(0, int(size.y)), 0)).w;
        if (own > 0.0 || (own < 0.0 && water.local.y >= 0.5)) {
            let ways = float3(n.x * n.x, n.y > 0.0 ? n.y * n.y : 0.0, n.z * n.z);
            let blur = clamp(depth * 0.4 + 0.5, 0.5, 4.0);
            var sum = 0.0;
            for (int i = 0; i < 3; i += 1) {
                if (ways[i] < 0.02) { continue; }
                // 0.7, 0.57: tangent and sine of 35 degrees, the middle of the light refracted from the side.
                let slant = i == 0 ? float2(n.x < 0.0 ? -0.7 : 0.7, 0.0) : i == 2 ? float2(0.0, n.z < 0.0 ? -0.7 : 0.7) : float2(0.0);
                let c = waterCausticPattern(fine, broad, samp,
                    (world_position.xz + slant * (here.y - world_position.y)) * metres, depth, blur,
                    (dpdx.xz - slant * dpdx.y) * metres, (dpdy.xz - slant * dpdy.y) * metres) * WATER_CAUSTIC_FLAT;
                sum += (c - 1.0) * ways[i] * (i == 1 ? 1.0 : 0.57);
            }
            let k = smoothstep(0.03, 0.5, depth) * exp(depth * -0.06) * water.local.z;
            return max(1.0 + sum * k, 0.0);
        }
    }
    if (!sunlit) { return 1.0; }
    // The light entered the water up-sun, along the refracted ray.
    let ray = refract(-water.sun.xyz, float3(0.0, 1.0, 0.0), 1.0 / 1.333);
    let facing = dot(normal * rsqrt(max(dot(normal, normal), 1e-20)), -ray);
    if (facing <= 0.0) { return 1.0; }
    let slant = ray.xz / max(-ray.y, 0.15);
    let source = world_position.xz - slant * (here.y - world_position.y);
    let source_cell = (source - water.field.xy) / water.field.z;
    if (any(source_cell < float2(0.0)) || any(source_cell >= size)) { return 1.0; }
    if (abs(field.Load(int3(int2(source_cell), 0)).x - here.y) > 4.0) { return 1.0; }
    let c = waterCausticPattern(fine, broad, samp, source * metres, depth, clamp(depth * 0.4 - 0.2, 0.0, 3.0),
        (dpdx.xz + slant * dpdx.y) * metres, (dpdy.xz + slant * dpdy.y) * metres);
    let k = smoothstep(0.03, 0.5, depth) * exp(depth * -0.06) * smoothstep(0.0, 0.3, facing) * water.radiance.w;
    return max(1.0 + (c - 1.0) * k, 0.0);
}
