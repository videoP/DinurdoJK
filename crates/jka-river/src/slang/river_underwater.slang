// Host presentation adapter for submerged optics over the native solved river.

float river_vertex_height(float2 uv, float3 eye) {
    if (authored.underwater_depth.z > 0.5) {
        return body.origin.z + river_live_field(sim_grid, uv).x + river_window_lip_lift(uv);
    }
    let local = float3((uv - 0.5) * body.grid.xy, 0.0);
    let world = body.origin.xyz + local;
    return body.origin.z + river_live_grid_wpo(sim_grid, normals_rt, normal_sampler,
    ocean_detail, ocean_sampler, uv, world.xy, distance(world, eye),
    river_view.time.x, local, float3(0.0, 0.0, 1.0), river_motion(river_view.time.z),
    river_wpo_advection(), river_wave_height(), false).z;
}

// Match the actual grid's a-b-c / c-d-a diagonal, including vertex WPO.
// Called in the vertex stage, so the submerged fullscreen pass only evaluates
// this three times, with no CPU/GPU readback or per-pixel wave reconstruction.
float4 river_eye_water_at(float3 eye) {
    let uv = (eye.xy - body.origin.xy) / body.grid.xy + 0.5;
    if (any(uv <= float2(0.0)) || any(uv >= float2(1.0))) {
        return float4(0.0);
    }
    let f = river_live_field(sim_grid, uv);
    let bed = body.origin.z + f.x - f.y;
    bool wet = (bool)0;
    if (authored.underwater_depth.z > 0.5) {
        wet = f.y > 1e-8 && river_edge_coverage(sim_grid, uv) >= 0.5;
    } else {
        let masks = river_surface_masks(river_edge_depth(sim_grid, uv, f.y), 1.0, uv, float2(textureDimensions(sim_grid)), 1.0, 0.0, 3.0e38);
        wet = masks.material_mask >= 0.3333;
    }
    if (!wet || eye.z < bed) {
        return float4(0.0);
    }
    let cell = floor(uv * body.grid.zw);
    let fraction = uv * body.grid.zw - cell;
    let lo = cell / body.grid.zw;
    let hi = (cell + 1.0) / body.grid.zw;
    let c = river_vertex_height(lo, eye);
    let a = river_vertex_height(hi, eye);
    float top = (float)0;
    if (fraction.x >= fraction.y) {
        let b = river_vertex_height(float2(hi.x, lo.y), eye);
        top = c * (1.0 - fraction.x) + b * (fraction.x - fraction.y) + a * fraction.y;
    } else {
        let d = river_vertex_height(float2(lo.x, hi.y), eye);
        top = c * (1.0 - fraction.y) + d * (fraction.y - fraction.x) + a * fraction.x;
    }
    // w: the lens crosses the surface, so the waterline is in view (river_view.up.w 2).
    let per = river_view.forward.w * RIVER_CM_PER_UNIT;
    let reach = per * (abs(river_view.forward.z) + abs(river_view.right.z) / river_view.distortion.x
        + abs(river_view.up.z) / (river_view.distortion.x * river_view.distortion.y)) * 1.1 + 1.0;
    let crossing = river_view.up.w > 1.5 && authored.underwater_depth.z <= 0.5 && abs(eye.z - top) < reach;
    return float4(top, bed, djk_select(0.0, 1.0, eye.z < top), djk_select(0.0, 1.0, crossing));
}

// A single invocation per live body. The renderer clears the shared draw
// record before dispatching all bodies; any wet camera enables the copy.
[[vk::binding(1, 0)]] RWStructuredBuffer<uint> river_submerged_args : register(u1, space0);

uint djk_length_river_submerged_args() { uint n, stride; river_submerged_args.GetDimensions(n,stride); return n; }

[[vk::binding(2, 0)]] RWStructuredBuffer<float4> river_eye_result : register(u2, space0);

uint djk_length_river_eye_result() { uint n, stride; river_eye_result.GetDimensions(n,stride); return n; }

[[vk::binding(5, 6)]] ConstantBuffer<float4> river_eye_cached : register(b5, space6);

[shader("compute")]
[numthreads(1, 1, 1)]
void classify_river_eye() {
    let result = river_eye_water_at(river_view.eye.xyz);
    river_eye_result[0] = result;
    if (result.z > 0.5 || result.w > 0.5) {
        river_submerged_args[0] = 3u;
        river_submerged_args[1] = 1u;
    }
}

float4 river_hybrid_underside(RiverOut input, float3 graph_normal, RiverFoam foam) {
    let n = -graph_normal;
    let v = normalize(river_view.eye.xyz - input.world);
    let no_v = max(dot(n, v), 0.00002);

    let f0 = 0.08 * river_slw_parameters().shading.x;
    var fresnel = f0 + (1.0 - f0) * pow(1.0 - no_v, 5.0);
    if (1.333 * 1.333 * (1.0 - no_v * no_v) > 1.0) { fresnel = 1.0; }
    let size = float2(textureDimensions(scene_color));
    let uv = input.clip.xy / size;
    let offset = river_to_view(n).xy * (river_slw_parameters().refraction.x - 1.0) * 0.025;
    var refracted = clamp(uv + offset, 0.5 / size, 1.0 - 0.5 / size);
    let receiver = river_scene_depth(textureLoad(scene_depth, int2(refracted * size), 0));
    if (receiver <= dot(input.world - river_view.eye.xyz, river_view.forward.xyz)) { refracted = uv; }
    let transmission = textureSampleLevel(scene_color, normal_sampler, refracted, 0.0).rgb;


    let roughness = lerp(river_slw_parameters().shading.z, river_foam_settings().shading.y, saturate(foam.opacity));

    var reflected = float4(0.0);
    if (river_view.material_lod.w > 0.5) {
        reflected = river_ssr(input.world, reflect(-v, n), dot(input.world - river_view.eye.xyz, river_view.forward.xyz), roughness, input.clip.xy);
    }
    var fill = authored.underwater.rgb;
    if (river_view.up.w > 0.5) {
        // Tidewater: past the traced scene the mirrored ray sees open water.
        let eye_depth = max(input.eye_water.x - river_view.eye.z, 0.0) * 0.01;
        fill = river_tidewater_inscatter(river_tidewater_ambient(), reflect(-v, n), eye_depth, RIVER_TIDEWATER_FAR);
    }
    let environment = reflected.rgb + fill * (1.0 - reflected.a);
    let foam_amount = saturate(foam.opacity);
    let color = lerp(transmission, environment, fresnel);
    return float4(lerp(color, river_foam_settings().base_color.rgb * authored.underwater.rgb, foam_amount), 1.0);
}

// Listener probe: an isolated 1x1 pass, after the solver, not a CPU
// approximation of the river source bounds. MAX-blended RGB channels OR
// overlapping water bodies; red stores eye depth, alpha stores thick-fluid contact.
struct RiverAudioListener {
    float4 eye;
    float4 foot;
};

[[vk::binding(4, 6)]] ConstantBuffer<RiverAudioListener> river_audio_listener : register(b4, space6);

[shader("vertex")]
float4 vs_river_audio(uint index : SV_VulkanVertexID) : SV_Position {
    let xy = float2(float((index << 1u) & 2u), float(index & 2u));
    return float4(xy * 2.0 - 1.0, 0.0, 1.0);
}

[shader("fragment")]
float4 fs_river_audio() : SV_Target0 {
    let kind = authored.underwater_depth.z;
    if (kind > 0.5) {
        let foot = river_eye_water_at(river_audio_listener.foot.xyz);
        if (foot.z < 0.5) { return float4(0.0); }
        let depth = clamp(round((foot.x - river_audio_listener.foot.z) / RIVER_CM_PER_UNIT), 0.0, 126.0);
        return float4(0.0, 0.0, 0.0, (djk_select(1.0, 128.0, kind > 1.5) + depth) / 255.0);
    }
    let eye = river_eye_water_at(river_audio_listener.eye.xyz);


    let foot = river_eye_water_at(river_audio_listener.foot.xyz);


    let render_eye = river_eye_water_at(river_view.eye.xyz);


    let depth = clamp(round((eye.x - river_audio_listener.eye.z) / (RIVER_CM_PER_UNIT * 4.0)), 0.0, 254.0);
    let eye_code = djk_select(0.0, (1.0 + depth) / 255.0, eye.z > 0.5);
    return float4(eye_code, foot.z, render_eye.z, 0.0);
}

struct RiverSubmergedOut {
    float4 clip : SV_Position;
    [[vk::location(0)]] nointerpolation float4 eye_water : TEXCOORD0;
};

[shader("vertex")]
RiverSubmergedOut vs_submerged(uint index : SV_VulkanVertexID) {
    RiverSubmergedOut djk_out = (RiverSubmergedOut)0;
    let xy = float2(float((index << 1u) & 2u), float(index & 2u));
    djk_out.clip = float4(xy * 2.0 - 1.0, 0.0, 1.0);
    djk_out.eye_water = river_eye_cached;
    if (djk_out.eye_water.z < 0.5 && djk_out.eye_water.w < 0.5) { djk_out.clip = float4(2.0, 2.0, 0.0, 1.0); }
    return djk_out;
}

float3 river_underwater_ray(float2 uv) {
    let ndc = uv * float2(2.0, -2.0) + float2(-1.0, 1.0);
    return river_view.forward.xyz + river_view.right.xyz * ndc.x / river_view.distortion.x
    + river_view.up.xyz * ndc.y / (river_view.distortion.x * river_view.distortion.y);
}

// The normal the underwater shimmer scrolls (last array layer), as the lakes load it.
[[vk::binding(8, 5)]] Texture2DArray<float4> shimmer_normals : register(t8, space5);

static const float RIVER_TIDEWATER_FAR = 600.0; // metres, Tidewater's own path limit
static const float RIVER_TIDEWATER_IOR = 1.333;

// Length (cm) of the water in front of `uv`. The color/depth copy has the underside and opaque bed already
// rasterized: its nearest depth ends the path at that exact surface or receiver, and the patch footprint clips
// sideways escape into clear sky at the grid edge.
float river_submerged_path(float2 uv, float2 size) {
    let ray = river_underwater_ray(uv);
    let pixel = clamp(int2(uv * size), int2(0), int2(size) - 1);
    var end = river_scene_depth(textureLoad(scene_depth, pixel, 0));
    for (var axis = 0u; axis < 2u; axis += 1u) {
        if (abs(ray[axis]) > 1e-8) {
            let side = body.origin[axis] + sign(ray[axis]) * body.grid[axis] * 0.5;
            end = min(end, max((side - river_view.eye[axis]) / ray[axis], 0.0));
        }
    }
    return end * length(ray);
}

float3 river_tidewater_lit(float m, float3 sig_t, float eye_depth, float dir_up, float dist) {
    let a = sig_t * eye_depth / m;
    let k = sig_t * (1.0 - dir_up / m);
    let e0 = exp(-a);
    let e1 = exp(-max(a + k * dist, float3(0.0)));
    let level = abs(k) < float3(1e-4);
    return djk_select((e0 - e1) / djk_select(k, float3(1.0), level), e0 * dist, level);
}

// Sky light on the water over the eye.
float3 river_tidewater_ambient() {
    float3 sky = float3(0.0);
    if (river_view.sun_illuminance.w > 0.5) {
        sky = river_slw_sky_indirect(env_irradiance(env_map, env_sampler, env, river_slw_render_vector(float3(0.0, 0.0, 1.0))));
    } else {
        let at = saturate((river_view.eye.xy - body.origin.xy) / body.grid.xy + 0.5);
        sky = river_slw_classic_indirect(textureSampleLevel(ambient_texture, ambient_sampler, at, 0.0),
            textureSampleLevel(directed_texture, ambient_sampler, at, 0.0), float3(0.0, 0.0, 1.0));
    }
    return sky * RIVER_PI * 0.9;
}

// Tidewater's underwaterComposite medium (Underwater__tidewater_composite.slang): sun and sky light scattered
// toward the eye along `dist` metres of water, `eye_depth` metres below the surface. The light shafts, torch and
// drifting snow need the ocean's own resources and are not part of the river.
float3 river_tidewater_inscatter(float3 ambient, float3 dir, float eye_depth, float dist) {
    let sig_a = river_view.tidewater_absorption.rgb;
    let sig_s = river_view.tidewater_scattering.rgb;
    let sig_t = sig_a + sig_s;
    let toward_sun = -refract(-river_view.sun_direction.xyz, float3(0.0, 0.0, 1.0), 1.0 / RIVER_TIDEWATER_IOR);
    let mu = max(toward_sun.z, 0.15);
    let g = 0.85;
    let phase = (1.0 - g * g) / (4.0 * RIVER_PI) / pow(max(1.0 + g * g - dot(dir, toward_sun) * 2.0 * g, 1e-4), 1.5) * 0.75
        + 0.25 / (4.0 * RIVER_PI);
    let sun = river_view.sun_illuminance.rgb * 0.96;
    let back = sig_s * 0.035;
    let multiple = back * 1.3 / (sig_a + back);
    return sun * (sig_s * phase + multiple * sig_t * (1.0 / RIVER_PI)) * river_tidewater_lit(mu, sig_t, eye_depth, dir.z, dist)
        + ambient * (sig_s * (1.0 / (4.0 * RIVER_PI)) + multiple * sig_t * (1.0 / RIVER_PI))
            * river_tidewater_lit(0.8, sig_t, eye_depth, dir.z, dist);
}

// The scene at `uv` through the water; w = the shimmer's share there (none in the nearer half of its distance).
float4 river_tidewater_view(float3 ambient, float2 uv, float2 size, float eye_depth) {
    let scene = textureSampleLevel(scene_color, normal_sampler, uv, 0.0).rgb;
    let path = river_submerged_path(uv, size);
    let dist = min(path * 0.01, RIVER_TIDEWATER_FAR);
    let sig_t = river_view.tidewater_absorption.rgb + river_view.tidewater_scattering.rgb;
    let light = river_tidewater_inscatter(ambient, normalize(river_underwater_ray(uv)), eye_depth, dist);
    let full = river_view.tidewater_scattering.w;
    let ramp = djk_select(1.0, smoothstep(0.5 * full, max(full, 1e-3), path), full > 0.0);
    return float4(scene * exp(-sig_t * dist) + light, ramp);
}

[shader("fragment")]
float4 fs_submerged(RiverSubmergedOut input) : SV_Target0 {
    let size = float2(textureDimensions(scene_depth));
    var uv = input.clip.xy / size;
    // Pixels below the waterline: where the near plane crosses the level surface over the eye.
    let below_cm = input.eye_water.x - river_view.eye.z
        - river_view.forward.w * RIVER_CM_PER_UNIT * river_underwater_ray(uv).z;
    let slope = float2(ddx(below_cm), ddy(below_cm));
    if (input.eye_water.z < 0.5 && input.eye_water.w < 0.5) { discard; }
    let crossing = input.eye_water.w > 0.5;
    let below = djk_select(1e4, below_cm / max(length(slope), 1e-9), crossing);
    let line_px = abs(below);
    if (line_px < TW_MENISCUS_BAND) {
        uv += slope / max(length(slope), 1e-9) * sign(below) * twMeniscusBend(line_px, TW_MENISCUS_BAND) / size;
    }
    let scene = textureLoad(scene_color, int2(input.clip.xy), 0);
    let eye_depth = max(input.eye_water.x - river_view.eye.z, 0.0);
    if (authored.underwater_depth.z > 0.5) {
        // Lava and slime: the shared spectral medium with a tint at the surface.
        let medium = jka_underwater_spectral_medium(scene.rgb, authored.underwater.rgb,
            river_submerged_path(uv, size), authored.underwater.w, eye_depth, authored.underwater_depth.x);
        let near_surface = 1.0 - smoothstep(0.0, 24.0, eye_depth);
        return float4(lerp(medium, medium * 0.88 + authored.underwater.rgb * 0.12, near_surface), scene.a);
    }
    let ambient = river_tidewater_ambient();
    var here = river_tidewater_view(ambient, uv, size, eye_depth * 0.01);
    if (below <= 0.0) { here = float4(textureSampleLevel(scene_color, normal_sampler, uv, 0.0).rgb, 0.0); }
    if (line_px < TW_MENISCUS_BAND) {
        here.rgb = twMeniscusLine(here.rgb, line_px, TW_MENISCUS_BAND, ambient / (RIVER_PI * 0.9), river_view.sun_illuminance.rgb);
    }
    // No shimmer over the waterline: its taps would cross it.
    let strength = river_view.tidewater_absorption.w * here.w * djk_select(1.0, saturate(line_px / 64.0 - 0.25), crossing);
    if (strength <= 0.0) { return float4(here.rgb, scene.a); }
    // The shimmer (ocean/water_medium.slang). The taps look through the water directly instead of reading a small
    // copy of the finished picture.
    uint width, height, layers;
    shimmer_normals.GetDimensions(width, height, layers);
    let bump = uv + float2(0.70710678) * (0.1 * river_view.time.x);
    let normal = shimmer_normals.SampleLevel(ninja_wrap, float3(bump, float(layers - 1u)), 0.0);
    let lo = 0.5 / size;
    let hi = 1.0 - lo;
    let coord = clamp(uv + (normal.xy * 2.0 - 1.0) * (normal.a * 0.04 * strength), lo, hi);
    static const float BLUR = 1.0 / 512.0;
    static const float HALF_BLUR = 0.5 / 512.0;
    // Nothing nearer than the shimmer starts is pulled over what is behind it.
    let sharp = river_tidewater_view(ambient, coord, size, eye_depth * 0.01);
    if (sharp.w <= 0.0) { return float4(here.rgb, scene.a); }
    var soft = river_tidewater_view(ambient, clamp(coord - float2(HALF_BLUR), lo, hi), size, eye_depth * 0.01).rgb * 0.4444444;
    soft += river_tidewater_view(ambient, clamp(coord + float2(BLUR, -HALF_BLUR), lo, hi), size, eye_depth * 0.01).rgb * 0.2222222;
    soft += river_tidewater_view(ambient, clamp(coord + float2(-HALF_BLUR, BLUR), lo, hi), size, eye_depth * 0.01).rgb * 0.2222222;
    soft += river_tidewater_view(ambient, clamp(coord + float2(BLUR), lo, hi), size, eye_depth * 0.01).rgb * 0.1111111;
    return float4(lerp(sharp.rgb, soft, min(strength, 1.0)), scene.a);
}

// r_riverWire 1: unmasked x-ray overlay of the whole displaced grid,
// including dry and never-loaded cells.
[shader("fragment")]
float4 fs_river_wire(RiverOut input) : SV_Target0 {
    return float4(0.0, 1.0, 0.7, 1.0);
}

// r_riverWire 0: only where the water itself draws (fs's material mask).
[shader("fragment")]
float4 fs_river_wire_masked(RiverOut input) : SV_Target0 {
    let fluid = river_live_field(sim_grid, input.uv);
    let masks = river_surface_masks(river_edge_depth(sim_grid, input.uv, fluid.y), 1.0, input.uv, float2(textureDimensions(sim_grid, 0)), 1.0, 0.0, 3.0e38);
    if (masks.material_mask < 0.3333) {
        discard;
    }
    return float4(0.0, 1.0, 0.7, 1.0);
}
