// The map's light volume under a relit sky, for what the weather throws about: model_irradiance_volume_light
// (models/djk_shared/model_lighting.slang) in parts. The includer has `light_volume`, `light_sampler` and RELIT_SKY,
// the eight vectors of lighting/model_sky_light.slang ([6].w 0 = not relit).
bool relit_sky_on() { return RELIT_SKY[6].w > 0.0; }

// One side of a probe; alpha is the part of it that is the map's own sun, which a relit one replaces.
float3 grid_face(float3 uvw, inout float map_sun) {
    let face = light_volume.SampleLevel(light_sampler, uvw, 0.0);
    map_sun = max(map_sun, face.a);
    return face.rgb * (relit_sky_on() ? 1.0 - face.a * RELIT_SKY[3].w : 1.0);
}

float3 grid_faces(float3 uvw, float3 n, inout float map_sun) {
    let negative = select(n < 0.0, float3(0.5), float3(0.0));
    let squared = n * n;
    return grid_face(uvw + float3(0.0, negative.x, 0.0), map_sun) * squared.x
        + grid_face(uvw + float3(0.0, negative.y, 1.0 / 3.0), map_sun) * squared.y
        + grid_face(uvw + float3(0.0, negative.z, 2.0 / 3.0), map_sun) * squared.z;
}

// How much of a probe's light follows the sky, by its sunniest side.
float relit_share(float3 uvw, float map_sun) {
    if (RELIT_SKY[7].w < 0.5) { return 1.0; }
    grid_faces(uvw, float3(1.0), map_sun);
    grid_faces(uvw, float3(-1.0), map_sun);
    return clamp(map_sun * 2.0, 0.0, 1.0);
}

float3 relit_side(float3 n) {
    let squared = n * n;
    return (n.x >= 0.0 ? RELIT_SKY[0].rgb : RELIT_SKY[1].rgb) * squared.x
        + (n.y >= 0.0 ? RELIT_SKY[2].rgb : RELIT_SKY[3].rgb) * squared.y
        + (n.z >= 0.0 ? RELIT_SKY[4].rgb : RELIT_SKY[5].rgb) * squared.z;
}

// Gain of the light without its sun: `side` is `relit_side` of where it comes from, `facing` how far the sun is there.
float3 relit_gain(float3 side, float facing, float share) {
    let extra = float3(RELIT_SKY[0].w, RELIT_SKY[1].w, RELIT_SKY[2].w);
    return lerp(float3(1.0), clamp(side + extra * facing, float3(0.0), float3(4.0)), clamp(RELIT_SKY[6].w, 0.0, 1.0) * share);
}

float3 relit_sun(float facing, float share) { return RELIT_SKY[6].rgb * (facing * share); }
