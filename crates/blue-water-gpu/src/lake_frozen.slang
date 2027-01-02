// Frozen lakes and ponds (r_waterFrozen): the slush and floes of tw_ice.slang over the flat pool.
// Appended to lake.slang with that file, and only while frozen (`LAKE_FROZEN`).
static float twIceLevel = 0.0; // this pool's surface (render y, metres)

// Floes shrink away where the bed comes up to them. As Tidewater's, on the scene depth along the view
// ray through the floe centre, but a pond has no surf to break them: only the last half metre.
float twFloeShore(float2 centre) {
    let P = float3(centre.x, twIceLevel, centre.y);
    let clip = world_to_clip(P);
    if (clip.w <= 1e-3) { return 1.0; }
    let uv = clip.xy / clip.w * float2(0.5, -0.5) + 0.5;
    if (any(uv <= float2(0.0)) || any(uv >= float2(1.0))) { return 1.0; }
    let size = int2(textureDimensions(scene_depth));
    let depth = textureLoad(scene_depth, clamp(int2(uv * float2(size)), int2(0), size - 1), 0);
    // Nothing behind, or something in front of the surface: the bed there is not known.
    if (depth <= 0.0 || view_depth(depth) <= clip.w) { return 1.0; }
    let hit_h = mul(float4(uv * float2(2.0, -2.0) + float2(-1.0, 1.0), depth, 1.0), camera.inverse_view_projection);
    let hit = hit_h.xyz / hit_h.w;
    if (length(hit.xz - P.xz) > 60.0) { return 1.0; }
    return smoothstep(0.15, 0.75, twIceLevel - hit.y);
}

float4 jka_lake_frozen(VertexOut input, float3 n, bool below) {
    let xz = input.world.xz;
    let footprint = max(length(fwidth(xz)), 1e-4);
    let in_room = lake.room.z > 0.0;
    float3 sun;
    float3 sky;
    jka_lake_light(input.world, sun, sky);
    twIceHost.time = lake.wind.z;
    twIceHost.drift = lake.ice.zw;
    twIceHost.sunColor = sun;
    twIceHost.frozen = lake.ice.x;
    twIceHost.floeScale = lake.ice.y;
    twIceHost.room = float4(sky, in_room ? 1.0 : 0.0);
    twIceLevel = input.world.y;
    let L = lake.light_direction_intensity.xyz;
    let V = normalize(camera.position - input.world);
    let slush = twSlush(xz, footprint);
    let floes = twFloes(slush.q, footprint, L);
    if (below) {
        // The cover is a diffuser passing the light above it (twIceThrough).
        return float4((sun * (max(L.y, 0.0) * TW_ICE_INV_PI) + sky) * twIceThrough(slush, floes), 1.0);
    }
    // The slush damps the short ripples: only a little of them tilts the cover.
    let wave = normalize(lerp(float3(0.0, 1.0, 0.0), float3(n.x, n.z, n.y), 0.35));
    let shadow = water_sun_shadow(input.world, min(uint(lake.wind.w), SHADOW_QUALITY))
        * cloud_shadow(cloud_map, cloud_sampler, cloud_params, input.world);
    var color = twIceShade(slush, floes, footprint, wave, V, L, shadow);
    if (lake.offset.z > 0.5) { color = aerial_apply(color, input.world); }
    let admission = jka_water_sky_admission(xz);
    if (twPonlaiHazeParams.flags.x > 0.5 && !in_room && admission > 0.0) {
        color = lerp(color, ponlaiSeaHaze(color, -V, length(camera.position - input.world), camera.position.y, 1.0, sky_sampler),
            smoothstep(0.0, 0.2, admission));
    }
    return float4(djkWaterGrade(color, float3(0.0), 1.0, sky_sampler), 1.0);
}
