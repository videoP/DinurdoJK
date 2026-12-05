// WP04 translated source fragment: crates/blue-water-gpu/src/ninja_coast_surface.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.




struct NinjaCoastHost {
    float4 domain;
    float4 config;
    float4 mesh;
    float4 look;
    float4 lod;
    float4 lod2;
    float4 shore;
    float4 detail;
};
[[vk::binding(0, 4)]] ConstantBuffer<NinjaCoastHost> ninja_host : register(b0, space4);
[[vk::binding(1, 4)]] Texture2D<float4> ninja_vd : register(t1, space4);
[[vk::binding(2, 4)]] Texture2D<float4> ninja_pd : register(t2, space4);
[[vk::binding(3, 4)]] Texture2D<float4> ninja_painter : register(t3, space4);
[[vk::binding(4, 4)]] Texture2D<float4> ninja_terrain : register(t4, space4);
[[vk::binding(5, 4)]] Texture2D<float4> ninja_flow : register(t5, space4);
[[vk::binding(6, 4)]] Texture2D<float4> ninja_rough : register(t6, space4);
[[vk::binding(7, 4)]] Texture2D<float4> ninja_tile1 : register(t7, space4);
[[vk::binding(8, 4)]] Texture2D<float4> ninja_tile2 : register(t8, space4);
[[vk::binding(9, 4)]] SamplerState ninja_clamp : register(s9, space4);
[[vk::binding(10, 4)]] SamplerState ninja_repeat : register(s10, space4);
[[vk::binding(11, 4)]] Texture2D<float4> ninja_gf : register(t11, space4);
[[vk::binding(12, 4)]] Texture2D<float4> ninja_capture : register(t12, space4);
[[vk::binding(13, 4)]] Texture2D<float4> ninja_wet_noise : register(t13, space4); 
[[vk::binding(14, 4)]] Texture3D<float4> ninja_caustics : register(t14, space4); 


[[vk::binding(15, 4)]] Texture2D<float4> ninja_host_foam : register(t15, space4);

float3 ninja_debug(float2 uv, uint mode) {
    let vd = wp_sample_level(ninja_vd, ninja_clamp, uv, 0.0);
    let pd = wp_sample_level(ninja_pd, ninja_clamp, uv, 0.0);
    let cap = wp_sample_level(ninja_capture, ninja_clamp, uv, 0.0);
    let bed = wp_sample_level(ninja_terrain, ninja_clamp, uv, 0.0);
    switch (mode) {
        case 1u: { return float3(saturate(vd.b), saturate(vd.a), 0.0); }
        case 2u: { return float3(0.5 + 0.25 * vd.r, 0.5 + 0.25 * vd.g, 0.5); }
        case 3u: { return float3(saturate(pd.r * 0.25), saturate(pd.g * 4.0), saturate(-pd.g * 4.0)); }
        case 4u: { return float3(0.5 + 0.5 * cap.x, 0.5 + 0.5 * cap.y, saturate(cap.w)); }
        default: {
            if (bed.w < 0.5) { return float3(1.0, 0.0, 1.0); }
            return select(bed.x >= 0.0, float3(0.1, saturate(bed.x / 200.0), 0.0), float3(0.0, 0.1, saturate(-bed.x / 500.0)));
        }
    }
}
float2 ninja_uv(float2 xz) {
    let uv = (xz - ninja_host.domain.xy) / ninja_host.domain.z;
    return float2(uv.x, -uv.y) + 0.5;
}
float ninja_domain_share(float2 uv) {
    
    return 1.0 - smoothstep(0.45, 0.5, max(abs(uv.x - 0.5), abs(uv.y - 0.5)));
}






static const float2 NINJA_COAST_EYE_FADE_M = float2(25.0, 45.0);
float ninja_coast_wake_share(float2 uv, float3 world) {
    let eye = 1.0 - smoothstep(NINJA_COAST_EYE_FADE_M.x, NINJA_COAST_EYE_FADE_M.y, distance(world, camera.position));
    return ninja_domain_share(uv) * eye;
}
float ninja_share(float2 uv, float3 world) {
    let share = ninja_coast_wake_share(uv, world);
    if (share <= 0.0) { return 0.0; }
    return share * ninja_shore_weight(uv);
}





float ninja_shore_weight_at(float2 uv, float2 xz) {
    let depth_cm = ninja_host.shore.x;
    if (depth_cm <= 0.0) { return 1.0; }
    if (all(uv > float2(0.0)) && all(uv < float2(1.0))) {
        let bed = wp_sample_level(ninja_terrain, ninja_clamp, uv, 0.0);
        if (bed.w > 0.5) { return 1.0 - smoothstep(depth_cm, depth_cm * ninja_host.detail.x, -bed.x); }
    }
    if (waves.shore.x < 0.5) { return 0.0; }
    let depth = shore_at(xz).depth * 100.0;
    return 1.0 - smoothstep(depth_cm, depth_cm * ninja_host.detail.x, depth);
}
float ninja_shore_weight(float2 uv) {
    let depth_cm = ninja_host.shore.x;
    if (depth_cm <= 0.0) { return 1.0; }
    let bed = wp_sample_level(ninja_terrain, ninja_clamp, uv, 0.0);
    if (bed.w < 0.5) { return 0.0; }
    return 1.0 - smoothstep(depth_cm, depth_cm * ninja_host.detail.x, -bed.x);
}








float ninja_coast_sky_admission(float2 grid, float height_m) {
    if (jka_water_is_admitted_exterior(grid)) { return 1.0; }
    let ground = jka_boundary.sky_plane.x + max(height_m, 0.0) * jka_boundary.scale.x;
    return select(jka_water_covered(grid, ground + 40.0), 0.0, 1.0);
}







static const float NINJA_COAST_RUNUP_CM = 150.0;

static const float NINJA_COAST_SCENE_LIGHT = 0.25;


static const float NINJA_COAST_OPEN_DEEP_CM = 1.0e6;


static const float NINJA_COAST_DRY_BED_CM = 250.0;

static const float NINJA_COAST_DRY_SINK_CM = 100.0;
struct NinjaCoastBehind {
    float depth;
    float4 weights;
    bool received;
};NinjaCoastBehind ninja_coast_behind(float2 screen, float2 size, float pixel_depth, float open_deep) {
    let raw = wp_gather(scene_depth, wake_sampler, screen);
    let linear = select(raw <= float4(0.0), float4(open_deep), 100.0 * camera.near * camera.far / (raw * (camera.far - camera.near) + camera.near));
    let gathered = river_slw_bilateral(screen, size, linear, float4(1.0), pixel_depth, 0.0);
    let weights = gathered.weights * gathered.refraction_mask;
    let received = dot(weights, float4(1.0)) > 0.0;
    return NinjaCoastBehind(select(received, gathered.scene_depth, open_deep), weights, received);
}
bool ninja_coast_contains(float2 grid) {
    if (jka_water_contains(grid)) { return true; }
    let uv = ninja_uv(grid);
    if (any(uv <= float2(0.0)) || any(uv >= float2(1.0))) { return false; }
    let bed = wp_sample_level(ninja_terrain, ninja_clamp, uv, 0.0);
    return bed.w > 0.5 && bed.x <= NINJA_COAST_RUNUP_CM
        && ninja_coast_sky_admission(grid, bed.x * 0.01) > 0.5;
}
NinjaCoastFrame ninja_frame() {
    return NinjaCoastFrame(ninja_host.config.y, ninja_host.config.z, ninja_coast_swell_rotation());
}




float2 ninja_coast_swell_rotation() {
    let travel = ninja_host.mesh.yz;
    let w = float2(travel.x, -travel.y);
    if (dot(w, w) < 1e-8) { return float2(1.0, 0.0); }
    let s = normalize(w);
    let r = float2(0.70710678, -0.70710678);
    return float2(dot(r, s), r.x * s.y - r.y * s.x);
}


float3 ninja_cm(float3 p) {
    return float3(p.x * 100.0, -p.z * 100.0, p.y * 100.0 + ninja_host.config.y);
}




float jka_foam_hash(int2 c, uint seed) {
    var h = (asuint(c.x) * 0x27d4eb2du) ^ (asuint(c.y) * 0x165667b1u) ^ (seed * 0x9e3779b9u);
    h = (h ^ (h >> 15u)) * 0x85ebca6bu;
    h = (h ^ (h >> 13u)) * 0xc2b2ae35u;
    return float(h ^ (h >> 16u)) * (1.0 / 4294967296.0);
}
float jka_foam_noise(float2 p, uint seed) {
    let i = int2(floor(p));
    let f = frac(p);
    let s = f * f * (3.0 - 2.0 * f);
    return lerp(lerp(jka_foam_hash(i, seed), jka_foam_hash(i + int2(1, 0), seed), s.x), lerp(jka_foam_hash(i + int2(0, 1), seed), jka_foam_hash(i + int2(1, 1), seed), s.x), s.y);
}


float ninja_coast_host_foam(float3 world, bool front) {
    if (!front) { return 0.0; }
    let uv = ninja_uv(world.xz);
    if (any(uv <= float2(0.0)) || any(uv >= float2(1.0))) { return 0.0; }
    let amount = wp_sample_level(ninja_host_foam, ninja_clamp, uv, 0.0).r * ninja_domain_share(uv);
    if (amount <= 0.01) { return 0.0; }
    let cm = float2(world.x, -world.z) * 100.0;
    let t = camera.time;
    let n1 = jka_foam_noise(cm * 0.022 + float2(t * 0.11, t * 0.07), 71u);
    let n2 = jka_foam_noise(cm * 0.061 - float2(t * 0.19, 0.0), 72u);
    let n3 = jka_foam_noise(cm * 0.16 + float2(0.0, t * 0.3), 73u);
    let n = saturate((n1 * 0.5 + n2 * 0.33 + n3 * 0.17 - 0.5) * 2.6 + 0.5);
    let threshold = 1.0 - saturate(amount * 1.15);
    
    let cover = smoothstep(threshold - 0.1, threshold + 0.1, n) * smoothstep(0.02, 0.15, amount);
    let bubbles = jka_foam_noise(cm * 0.45 + float2(t * 0.5, -t * 0.4), 74u);
    return cover * lerp(0.72, 0.96, bubbles) * lerp(0.8, 1.0, saturate(amount));
}
float ninja_coast_wake_coverage(float3 world, bool front) {
    let options = uint(ninja_host.mesh.w + 0.5);
    if (!front || (options & 4u) == 0u) { return 0.0; }
    let uv = ninja_uv(world.xz);
    var share = ninja_coast_wake_share(uv, world);
    if (share <= 0.0) { return 0.0; }
    if ((options & 8u) == 0u) { share *= ninja_shore_weight(uv); }
    if (share <= 0.0) { return 0.0; }
    let sim = ninja_river_sim_channels(wp_sample_level(ninja_vd, ninja_clamp, uv, 0.0),
        wp_sample_level(ninja_pd, ninja_clamp, uv, 0.0), 0.0);
    
    
    if (max(sim.divergence, 0.0) * 2.0 + abs(sim.velocity.x * sim.velocity.y) * 0.25 <= 0.0) { return 0.0; }
    let p = ninja_lake_flow_params();
    let r = ninja_lake_flow_resolved();
    let phases = ninja_river_flow_phases(ninja_river_flow_base_uv(ninja_cm(world).xy, camera.time, p, r),
        camera.time, sim.velocity, 1.0, p, r);
    let raw = ninja_river_flow_raw(ninja_flow, ninja_repeat, phases);
    return ninja_dense_wake_coverage_from_raw(sim, raw) * share;
}
float3 ninja_displacement(float2 grid, float spacing) {
    var d = float3(0.0);
    let uv0 = ninja_uv(grid);
    let share0 = ninja_domain_share(uv0);
    
    if (ninja_host.config.x > 0.5 && (uint(ninja_host.lod.w + 0.5) & 2048u) == 0u) {
        let raw = displacement(grid, spacing);
        let scale = jka_crest_scale_from_bounds(jka_crest_bounds, 1.0, 0.0, 3.0);
        
        let bed = wp_sample_level(ninja_terrain, ninja_clamp, uv0, 0.0);
        let wet = lerp(1.0, select(bed.w > 0.5, smoothstep(0.0, 100.0, -bed.x), 1.0), share0);
        d = float3(raw.x * scale, raw.y, raw.z * scale) * wet;
    }
    let p = float3(grid.x + d.x, d.y, grid.y + d.z);
    let uv = ninja_uv(p.xz);
    
    
    let share = ninja_share(uv, p);
    if (share <= 0.0) { return d; }
    let f = ninja_frame();
    
    
    let mesh = float3(p.x * 100.0, -p.z * 100.0, ninja_host.mesh.x);
    let wpo = ninja_coast_wpo_cm(ninja_vd, ninja_pd, ninja_painter, ninja_terrain, ninja_tile1, ninja_tile2,
        ninja_clamp, ninja_repeat, uv, mesh, ninja_cm(camera.position), camera.time, f,
        (uint(ninja_host.mesh.w + 0.5) & 1u) == 0u);
    var rise = mesh.z + wpo.z - f.clamp_cm;
    
    
    
    
    
    let bed = wp_sample_level(ninja_terrain, ninja_clamp, uv, 0.0);
    if (bed.w > 0.5 && bed.x > NINJA_COAST_DRY_BED_CM) {
        rise = min(rise, -NINJA_COAST_DRY_SINK_CM);
    }
    return d + float3(wpo.x, rise, -wpo.y) * (0.01 * share);
}








float2 ninja_coast_wave_slope_grad(float2 xz, float2 at, float cap_in, bool strain_in, uint probe2, float2 gradient_x, float2 gradient_y, float fft_detail) {
    
    
    var cap = cap_in;
    if ((probe2 & 1u) != 0u) { cap = 1.0; }
    let with_strain = strain_in && (probe2 & 2u) == 0u;
    var ddx = gradient_x;
    var ddy = gradient_y;
    var aniso = ANISOTROPY;
    if (cap > 0.0) {
        aniso = cap;
        let lx = length(ddx);
        let ly = length(ddy);
        if (lx > ly * cap) { ddy = ddy * (lx / max(ly * cap, 1e-9)); }
        else if (ly > lx * cap) { ddx = ddx * (ly / max(lx * cap, 1e-9)); }
    }
    let across = length(ddx);
    let down = length(ddy);
    let footprint = max(min(across, down), max(across, down) / aniso);
    let wide = max(across, down);
    var gain = 1.0;
    if ((probe2 & 128u) == 0u) { gain = gust_gain(xz, wide); }
    let top = waves.info.x;
    var shore = Shore(float4(1.0), 1.0e4, 0.0);
    if ((probe2 & 256u) == 0u) { shore = shore_at(xz); }
    var hulls = HullSurface(float2(0.0), float3(0.0), float2(0.0), 0.0);
    if (hull_sea_active()) {
        hulls = hull_surface(xz, at, footprint, shore);
    }
    var slope = float2(0.0);
    var strain = float3(0.0);
    for (var i = 0; i < CASCADES; i++) {
        let level = log2(footprint * waves.texels[i]);
        let detail = (1.0 - smoothstep(top - 1.0, top, level))
            * clamp(fft_detail * float(CASCADES) - float(i), 0.0, 1.0);
        if (detail > 0.0 && ((probe2 >> (3u + uint(i))) & 1u) == 0u) {
            let tile = waves.tile[i];
            var copies = scatter(xz, i);
            if ((probe2 & 4u) != 0u) { copies.weights = float3(1.0, 0.0, 0.0); }
            let read_derivatives = copies_grad(field_derivatives, copies, i, ddx / tile, ddy / tile);
            let kept = shore.scales[i];
            let derivatives = mix_zero(read_derivatives, copies) * kept;
            var extras_x = 0.0;
            var strain_zw = float2(0.0);
            if (with_strain) {
                let read_extras = copies_grad(field_extras, copies, i, ddx / tile, ddy / tile);
                extras_x = mix_zero(read_extras, copies).x * kept;
                strain_zw = derivatives.zw;
            }
            let roughened = 1.0 + (gain - 1.0) * waves.gust_shares[i];
            let stilled = 1.0 - 0.0 * waves.slick_shares[i];
            slope += derivatives.xy * detail * stilled * sqrt(roughened);
            strain += float3(strain_zw, extras_x) * detail;
        }
        if (i == 0) {
            slope += hulls.slope * detail;
            strain += hulls.strain * detail;
        }
    }
    let xx = strain.x + 1.0;
    let zz = strain.y + 1.0;
    let cross_strain = strain.z;
    let jacobian = xx * zz - cross_strain * cross_strain;
    let world = float2(zz * slope.x - cross_strain * slope.y, xx * slope.y - cross_strain * slope.x) / max(jacobian, MIN_JACOBIAN);
    var ripple_slope = float2(0.0);
    if (CASCADES > 1 && (probe2 & 64u) == 0u) {
        let finest = CASCADES - 1;
        let ripple_level = max(log2(footprint * waves.tail.w), 0.0);
        let ripple_shown = (1.0 - smoothstep(top - 1.0, top, ripple_level))
            * clamp(fft_detail * float(CASCADES) - float(finest), 0.0, 1.0);
        if (ripple_shown > 0.0) {
            let ripple_uv = xz / waves.tail.z + 0.5 / waves.info.z;
            let read = wp_sample_grad(field_derivatives, field_sampler, ripple_uv, finest, ddx / waves.tail.z, ddy / waves.tail.z);
            ripple_slope = read.xy * ripple_shown * sqrt(gain) * shore.scales[finest];
        }
    }
    return world + ripple_slope + hulls.world;
}


float2 ninja_coast_wave_slope(float2 xz, float2 at, float cap, bool strain, uint probe2) {
    return ninja_coast_wave_slope_grad(xz, at, cap, strain, probe2, ddx(xz), ddy(xz), ninja_host.detail.y);
}

static const float NINJA_COAST_FAR_ROUGHNESS = 0.12;
NinjaCoastMaterial ninja_coast_far_flat(float sign_face) {
    return NinjaCoastMaterial(float3(0.0), float3(0.0), float3(0.0, 0.0, sign_face),
        NINJA_COAST_FAR_ROUGHNESS, 0.0, 0.5, 1.0, float2(0.0), 0.0);
}
NinjaCoastMaterial ninja_coast_mix_material(NinjaCoastMaterial a, NinjaCoastMaterial b, float t) {
    return NinjaCoastMaterial(lerp(a.base_color, b.base_color, t), lerp(a.emissive, b.emissive, t),
        lerp(a.normal, b.normal, t), lerp(a.roughness, b.roughness, t), lerp(a.opacity, b.opacity, t),
        lerp(a.specular, b.specular, t), lerp(a.refraction, b.refraction, t), lerp(a.sim_velocity, b.sim_velocity, t),
        lerp(a.tile_density, b.tile_density, t));
}

float3 ninja_coast_normal(VertexOut wp_input, uint probe, uint probe2, float fft_share, uint fft_lite) {
    var up = float3(0.0, 1.0, 0.0);
    let statistics = fft_lite == 4u;
    if (ninja_host.config.x > 0.5 && (probe & 4u) == 0u && (fft_share > 0.0 || (fft_lite > 0u && !statistics))) {
        var ws_slope = float2(0.0);
        if (fft_share > 0.0) {
            if ((probe & 512u) != 0u) { ws_slope = wave_surface(wp_input.grid, 0.0, wp_input.world.xz).slope; }
            else {

#ifdef JKA_NINJA_WAVE_CLIPMAP

                ws_slope = ninja_cached_shore_slope(wp_input.grid, wp_input.world.xz, probe2, ddx(wp_input.grid), ddy(wp_input.grid));

#else

                ws_slope = ninja_coast_wave_slope(wp_input.grid, wp_input.world.xz, 0.0, true, probe2);

#endif

            }
            ws_slope *= fft_share;
        }
        if (fft_share < 1.0 && fft_lite > 0u && !statistics) {
            
            let lite = ninja_coast_wave_slope(wp_input.grid, wp_input.world.xz, select(fft_lite >= 3u, 2.0, 4.0), fft_lite == 1u, probe2);
            ws_slope += lite * (1.0 - fft_share);
        }
        let uv0 = ninja_uv(wp_input.grid);
        let domain = ninja_domain_share(uv0);
        var wet = 1.0;
        if (domain > 0.0) {
            let bed = wp_sample_level(ninja_terrain, ninja_clamp, uv0, 0.0);
            wet = lerp(1.0, select(bed.w > 0.5, smoothstep(0.0, 100.0, -bed.x), 1.0), domain);
        }
        up = normalize(float3(-ws_slope.x * wet, 1.0, -ws_slope.y * wet));
    }
    return up;
}




[shader("fragment")]
[[vk::location(0)]] float4 fragment(VertexOut wp_input, bool front : SV_IsFrontFace) : SV_Target0 {
    
    if ((uint(ninja_host.lod.w + 0.5) & 4096u) != 0u) { return float4(0.0, 0.0, 0.0, 1.0); }
    let to_eye = camera.position - wp_input.world;
    let v = normalize(to_eye);
    let p = ninja_cm(wp_input.world);
    let eye = ninja_cm(camera.position);
    let uv = ninja_uv(wp_input.world.xz);
    let pixel_depth = max(-(camera.view * float4(curved(wp_input.world), 1.0)).z * 100.0, 0.001);
    let sign_face = select(front, 1.0, -1.0);
    
    
    let size = float2(wp_dims(scene_depth));
    let uv_min = 0.55 / size;
    let uv_max = 1.0 - 0.55 / size;
    let screen = clamp(wp_input.clip.xy / size, uv_min, uv_max);
    let open_deep = pixel_depth + NINJA_COAST_OPEN_DEEP_CM;
    let probe = uint(ninja_host.lod.w + 0.5);
    let probe2 = uint(ninja_host.lod2.w + 0.5);
    let eye_m = length(to_eye);
    
    let options = uint(ninja_host.mesh.w + 0.5);
    
    
    
    let split = coast_deep_split(front);
    
    
    
    let tile_on = (options & 1u) == 0u;
    let open_foam_on = !split && ninja_host.shore.y > 0.0 && ninja_host.config.x > 0.5 && front;
    var shore_w = 1.0;
    if (tile_on || open_foam_on || split) { shore_w = ninja_shore_weight_at(uv, wp_input.grid); }
    if (split && shore_w <= 0.0) { discard; }
    
    
    
    
    
    
    
    
    
    var fft_share = 1.0;
    if (ninja_host.lod2.x > 0.0) { fft_share = 1.0 - smoothstep(ninja_host.lod2.x * 0.75, ninja_host.lod2.x, eye_m); }
    var fft_lite = uint(ninja_host.lod2.y + 0.5);
    if ((probe & 1024u) != 0u) { fft_share = 0.0; fft_lite = max(fft_lite, 1u); }
    let statistics = fft_lite == 4u;

#ifndef JKA_NINJA_LATE_FFT

    let up = ninja_coast_normal(wp_input, probe, probe2, fft_share, fft_lite);

#endif

    var tile_gain = 0.0;
    if (tile_on) { tile_gain = shore_w; }
    var open_crest = 0.0;
    if (open_foam_on) {
        let hs = max(waves.sea.x, 0.05);
        
        
        open_crest = smoothstep(0.0, 0.3 * hs, wp_input.world.y) * (1.0 - shore_w) * ninja_host.shore.y;
    }
    let tile_lite = select(tile_gain <= 0.0, 2048u, 0u) | select((options & 2u) != 0u, 256u, 0u);
    var direct_pixel = NinjaCoastBehind(open_deep, float4(0.0), false);
    if ((probe & 8u) == 0u) { direct_pixel = ninja_coast_behind(screen, size, pixel_depth, open_deep); }
    var far = 0.0;
    if (ninja_host.lod.x > 0.0) { far = smoothstep(ninja_host.lod.x, ninja_host.lod.x * 1.5, eye_m); }
    if ((probe & 2u) != 0u) { far = 1.0; }
    let far_detail = uint(ninja_host.lod.y + 0.5);
    var far_attrs = ninja_coast_far_flat(sign_face);
    if (far > 0.0 && far_detail > 0u && (probe & 2u) == 0u) {
        
        far_attrs = ninja_coast_shade(ninja_vd, ninja_pd, ninja_terrain, ninja_flow, ninja_rough, ninja_tile1,
            ninja_tile2, ninja_clamp, ninja_repeat, uv, p, eye, pixel_depth, camera.time, sign_face,
            ninja_frame(), 0.0, select(far_detail >= 2u, 128u, 384u) | tile_lite, tile_gain, open_crest);
    }
    let share = ninja_share(uv, wp_input.world);
    var attrs = far_attrs;
    if (far < 1.0) {
        let near_attrs = ninja_coast_shade(ninja_vd, ninja_pd, ninja_terrain, ninja_flow, ninja_rough, ninja_tile1,
            ninja_tile2, ninja_clamp, ninja_repeat, uv, p, eye, pixel_depth, camera.time, sign_face,
            ninja_frame(), share, (probe & 384u) | ((probe2 >> 8u) & 1536u) | tile_lite, tile_gain, open_crest);
        attrs = ninja_coast_mix_material(near_attrs, far_attrs, far);
    }
    
    
    let wake_foam = max(ninja_coast_wake_coverage(wp_input.world, front), ninja_coast_host_foam(wp_input.world, front));
    let combined = ninja_dense_wake_over(attrs.base_color, attrs.opacity, wake_foam, float3(1.0));
    attrs.base_color = combined.rgb;
    attrs.opacity = combined.a;
    attrs.roughness = lerp(attrs.roughness, max(attrs.roughness, 0.3), wake_foam);

#ifdef JKA_NINJA_LATE_FFT

    let up = ninja_coast_normal(wp_input, probe, probe2, fft_share, fft_lite);

#endif

    let tangent = normalize(float3(1.0, 0.0, 0.0) - up * up.x);
    let bitangent = cross(up, tangent);
    
    
    
    
    let n = normalize(tangent * attrs.normal.x + bitangent * attrs.normal.y + up * attrs.normal.z) * sign_face;
    let caustics_in = ninja_coast_caustics_inputs(ninja_pd, ninja_clamp, uv, p, eye, pixel_depth,
        direct_pixel.depth, ninja_host.domain.z * 100.0, attrs, share);
    let caustics_dx = ddx(caustics_in.flow_uv);
    let caustics_dy = ddy(caustics_in.flow_uv);
    if (!ninja_coast_contains(wp_input.grid)) { discard; }
    let debug = uint(ninja_host.config.w + 0.5);
    if (debug >= 1u && debug <= 5u) {
        return float4(ninja_debug(uv, debug) * ninja_domain_share(uv), 1.0);
    }
    var rough = max(attrs.roughness, 0.001);
    if (statistics && fft_share < 1.0 && ninja_host.config.x > 0.5 && (probe & 4u) == 0u) {
        
        
        let scales = shore_at(wp_input.grid).scales.xyz;
        let unresolved = dot(waves.slopes.xyz, scales * scales) * (1.0 - fft_share * fft_share);
        rough = min(1.0, sqrt(rough * rough + unresolved));
    }
    let coverage = saturate(attrs.opacity);
    let f0 = float3(0.08 * attrs.specular);
    
    
    var gf = float2(0.5, 0.02);
    if ((probe2 & 16384u) == 0u) { gf = wp_sample_level(ninja_gf, ninja_clamp, float2(max(dot(n,v),0.0), rough), 0.0).rg; }
    let brdf = river_slw_env_brdf(f0, gf);
    let l = sky_env.light_direction;
    var admission = 1.0;
    if ((probe2 & 32768u) == 0u) { admission = ninja_coast_sky_admission(wp_input.grid, wp_input.world.y); }
    let sun = sky_env.light_color * sky_env.light_intensity * admission;
    var shadow = 1.0;
    if ((probe & 16u) == 0u) {
        if ((probe2 & 2048u) == 0u) { shadow = water_sun_shadow(wp_input.world, uint(surface.shadows.x)); }
        if ((probe2 & 1024u) == 0u) { shadow *= cloud_shadow(cloud_map, cloud_sampler, cloud_params, wp_input.world); }
    }
    var ambient = float3(0.05) * admission;
    if ((probe & 32u) == 0u && (probe2 & 4096u) == 0u) { ambient = env_irradiance(sky_atlas, sky_sampler, sky_env, n) * admission; }
    
    
    
    
    
    
    
    
    let scene_light = NINJA_COAST_SCENE_LIGHT;
    let diffuse = attrs.base_color * coverage * scene_light;
    let direct = river_slw_direct(n, v, l, diffuse, f0, rough);
    
    
    
    
    
    
    var behind_pixel = direct_pixel;
    var behind_screen = screen;
    if ((probe & 8u) == 0u && attrs.refraction != 1.0) {
        let view_normal = normalize((camera.view * float4(n, 0.0)).xyz);
        let aspect = camera.viewport.x * camera.viewport.w;
        let distortion_params = float4(1.0 / (aspect * camera.tan_half_fov_y), aspect, camera.viewport.x, camera.viewport.y);
        let distortion = river_slw_ior_uv_distortion(view_normal, attrs.refraction, distortion_params,
            direct_pixel.depth, pixel_depth);
        if (any(distortion != float2(0.0))) {
            let distorted_screen = clamp(screen + distortion, uv_min, uv_max);
            let distorted = ninja_coast_behind(distorted_screen, size, pixel_depth, open_deep);
            if (distorted.received) {
                behind_pixel = distorted;
                behind_screen = distorted_screen;
            }
        }
    }
    let weights = behind_pixel.weights;
    
    
    var behind = float3(0.0);
    if (behind_pixel.received && (probe2 & 512u) == 0u) {
        behind = float3(dot(wp_gather(0, scene_color, wake_sampler, behind_screen), weights),
            dot(wp_gather(1, scene_color, wake_sampler, behind_screen), weights),
            dot(wp_gather(2, scene_color, wake_sampler, behind_screen), weights));
    }
    let behind_depth = behind_pixel.depth;
    let behind_z = eye.z + (p.z - eye.z) * behind_depth / pixel_depth;
    let c = ninja_coast_volume();
    
    let color_scale = ninja_coast_color_scale(ninja_caustics, ninja_repeat, caustics_in, attrs, share,
        camera.time, caustics_dx, caustics_dy);
    
    let clarity = max(ninja_host.look.w, 0.1);
    let coeff = RiverSlwCoefficients(c.scattering * ninja_host.look.rgb / clarity, c.absorption / clarity, c.phase, color_scale);
    var vol_luminance = float3(0.0);
    if ((probe & 64u) == 0u) {
        vol_luminance = river_slw_volume(coeff, pixel_depth, behind_depth, behind, 1.0, p.z, behind_z,
            v, n, river_slw_ior(attrs.specular), l, sun * scene_light, ambient * scene_light, brdf, shadow, float3(1.0), 1.0-coverage).luminance;
    }
    let ray = reflect(-v,n);
    var sky = float3(0.1) * admission;
    if ((probe & 32u) == 0u && (probe2 & 8192u) == 0u) { sky = env_radiance(sky_atlas, sky_sampler, sky_env, ray, rough) * admission; }
    var reflected = sky;

#ifdef JKA_NINJA_SSR

    
    var ssr_share = 1.0;
    if (ninja_host.lod.z > 0.0) { ssr_share = 1.0 - smoothstep(ninja_host.lod.z * 0.75, ninja_host.lod.z, eye_m); }
    if ((probe & 1u) != 0u) { ssr_share = 0.0; }
    if (ssr_share > 0.0) {
        let trace = screen_space_reflection(scene_color, wake_sampler, scene_depth,
            (camera.view * float4(curved(wp_input.world),1.0)).xyz,
            (camera.view * float4(ray,0.0)).xyz, surface.reflections.x > 0.5,
            surface.reflections.y, REFLECTION_STEPS, (camera.view * float4(n,0.0)).xyz, rough, TRACE_BELOW);
        reflected = lerp(sky, trace.color, trace.confidence * ssr_share);
    }

#endif

    let layer = diffuse * ambient / 3.141592653589793 + direct.diffuse * sun * shadow + attrs.emissive;
    let color = layer + direct.specular * sun * shadow + vol_luminance + reflected * brdf;
    
    if (debug == 6u) { return float4(jka_surface_legacy_fog(apply_fog(vol_luminance,wp_input.world),wp_input.world),1.0); }
    if (debug == 7u) { return float4(jka_surface_legacy_fog(apply_fog(layer,wp_input.world),wp_input.world),1.0); }
    if (debug == 8u) {
        return float4(saturate((behind_depth - pixel_depth) / 2000.0),
            select(dot(weights, float4(1.0)) > 0.0, 1.0, 0.0), saturate(coverage * 4.0), 1.0);
    }
    var final_color = color;
    if ((probe2 & 65536u) == 0u) { final_color = jka_surface_legacy_fog(apply_fog(color,wp_input.world),wp_input.world); }
    return float4(final_color, select(split, saturate(shore_w), 1.0));
}


bool coast_deep_split(bool front) {

#ifdef JKA_NINJA_OPEN_SEA

    return ninja_host.lod2.z > 0.0 && front && ninja_host.config.w < 0.5;

#else

    return false;

#endif

}

#if(def JKA_NINJA_OPEN_SEA

bool ninja_deep_visible(VertexOut wp_input, bool front)) {
    if (!coast_deep_split(front)) { return false; }
    let probe = uint(ninja_host.lod.w + 0.5);
    if ((probe & 8192u) != 0u) { return true; }
    return ninja_shore_weight_at(ninja_uv(wp_input.world.xz), wp_input.grid) < 1.0
        && ninja_coast_contains(wp_input.grid);
}

#if(def JKA_NINJA_REDUCED

int2 ninja_coarse_scene_pixel(float2 pixel)) {
    let full = int2(camera.viewport.xy);
    let coarse = (full + 1) / 2;
    return min(int2(pixel * camera.viewport.xy / float2(coarse)), full - 1);
}

#endif







[shader("fragment")]
[[vk::location(0)]] float4 deep_fragment(VertexOut wp_input, bool front : SV_IsFrontFace) : SV_Target0 {
    
    
    let probe = uint(ninja_host.lod.w + 0.5);
    if (!ninja_deep_visible(wp_input, front)) { discard; }
    let wake_foam = max(ninja_coast_wake_coverage(wp_input.world, front), ninja_coast_host_foam(wp_input.world, front));

#if(def JKA_NINJA_ADAPTIVE

    
    if (wake_foam <= 0.0 && ninja_reconstructible(wp_input))) { return ninja_reconstruct(wp_input); }

#endif


#if(def JKA_NINJA_REDUCED

    if (wp_input.clip.z < wp_load(scene_depth, ninja_coarse_scene_pixel(wp_input.clip.xy), 0))) { discard; }

#endif

    if ((probe & 16384u) != 0u) { return float4(0.0, 0.0, 0.1, 1.0); }

#ifdef JKA_NINJA_ADAPTIVE

    return ninja_adaptive_debug(jka_fast_fragment(wp_input, front, wake_foam), float3(0.9, 0.05, 0.35));

#else

    return jka_fast_fragment(wp_input, front, wake_foam);

#endif

}





static const float3 NINJA_COAST_DEEP_TINT = float3(8.4, 12.5, 3.9);

#endif












[shader("vertex")]
float4 ninja_wet_vertex(uint i : SV_VertexID) : SV_Position {
    let p = wp_array_e1a1b28256(float2(-1.0, -1.0), float2(3.0, -1.0), float2(-1.0, 3.0));
    return float4(p[i], 0.0, 1.0);
}
float3 ninja_wet_env(float3 n, float3 v, float rough) {
    let gf = wp_sample_level(ninja_gf, ninja_clamp, float2(max(dot(n, v), 0.0), rough), 0.0).rg;
    let ray = reflect(-v, n);
    
    return env_radiance(sky_atlas, sky_sampler, sky_env, ray, rough) * (0.04 * gf.x + gf.y);
}
[shader("fragment")]
[[vk::location(0)]] float4 ninja_wet_fragment(float4 pixel : SV_Position) : SV_Target0 {
    let px = int2(pixel.xy);
    let depth = wp_load(scene_depth, px, 0);
    let ndc = pixel.xy * camera.viewport.zw;
    let clip = mul(float4(ndc.x * 2.0 - 1.0, 1.0 - ndc.y * 2.0, depth, 1.0), camera.inverse_view_projection);
    var world = clip.xyz / clip.w;
    let across = world.xz - camera.position.xz;
    world.y += camera.curvature * dot(across, across);
    
    let dx = ddx(world);
    let dy = ddy(world);
    if (depth <= 0.0) { discard; }
    let uv = ninja_uv(world.xz);
    let share = ninja_share(uv, world);
    if (share <= 0.0) { discard; }
    var n = cross(dx, dy);
    let nl = length(n);
    if (nl < 1.0e-7) { discard; }
    n = n / nl;
    let v = normalize(camera.position - world);
    n = select(dot(n, v) >= 0.0, n, -n);
    
    
    
    let bed = wp_sample_level(ninja_terrain, ninja_clamp, uv, 0.0);
    let above_bed = world.y * 100.0 - bed.x;
    let receiver = select(bed.w > 0.5, 1.0 - smoothstep(15.0, 40.0, abs(above_bed)), 0.0) * share;
    if (receiver <= 0.0) { discard; }
    let vd = wp_sample_level(ninja_vd, ninja_clamp, uv, 0.0);
    let density = vd.b;
    let wet = vd.a;
    
    
    let slope = saturate(pow(max(1.0 - n.y, 0.0), 0.35));
    let color = max(clamp(1.0 - wet, 0.7, 1.0), slope);
    
    
    let world_cm = ninja_cm(world);
    let noise = wp_sample_level(ninja_wet_noise, ninja_repeat, world_cm.xy * 0.01, 0.0).r;
    let rough = max(noise * 0.2, max(1.0 - min(1.0 - density, wet), 0.05));
    let gloss = max(ninja_wet_env(n, v, rough) - ninja_wet_env(n, v, 1.0), float3(0.0))
        * ninja_coast_sky_admission(world.xz, world.y) * (1.0 - slope);
    return float4(gloss * receiver, lerp(1.0, color, receiver));
}
[shader("fragment")]
[[vk::location(0)]] float4 ninja_wire(VertexOut wp_input) : SV_Target0 {
    if (!ninja_coast_contains(wp_input.grid)) { discard; }
    return float4(0.0, 0.9, 1.0, 1.0);
}






struct NinjaWhitewaterDraw {
    float4 clamp_cm;
};[[vk::binding(16, 4)]] StructuredBuffer<NinjaWhitewaterParticle> ninja_ww_particles : register(t16, space4);
[[vk::binding(17, 4)]] ConstantBuffer<NinjaWhitewaterDraw> ninja_ww_draw : register(b17, space4);
struct NinjaWhitewaterOut {
    float4 clip : SV_Position;
    [[vk::location(0)]] float2 uv : TEXCOORD0;
    [[vk::location(1)]] float4 color : TEXCOORD1;
    [[vk::location(2)]] float3 world : TEXCOORD2;
};[shader("vertex")]
NinjaWhitewaterOut ninja_ww_vertex(uint vertex : SV_VertexID, uint instance : SV_InstanceID) {
    let p = ninja_ww_particles[instance];
    var corners = wp_array_0b58d1317d(float2(0.0, 0.0), float2(1.0, 0.0), float2(1.0, 1.0),
        float2(0.0, 0.0), float2(1.0, 1.0), float2(0.0, 1.0));
    let corner = corners[vertex];
    
    let centre = float3(p.position.x, p.position.z - ninja_ww_draw.clamp_cm.x, -p.position.y) * 0.01;
    let velocity = float3(p.velocity.x, p.velocity.z, -p.velocity.y);
    let facing = normalize(camera.position - centre);
    let camera_up = (camera.inverse_view * float4(0.0, 1.0, 0.0, 0.0)).xyz;
    let up = select(dot(velocity, velocity) < 1e-8, camera_up, -velocity * rsqrt(max(dot(velocity, velocity), 1e-12)));
    let right_raw = cross(facing, up);
    let right = select(dot(right_raw, right_raw) < 1e-10, normalize(cross(facing, camera_up)), normalize(right_raw));
    let size = p.sprite_size * 0.01;
    let world = centre + right * ((corner.x - 0.5) * size.x) + up * ((corner.y - 0.5) * size.y);
    return NinjaWhitewaterOut(world_to_clip(world), corner, p.color, world);
}
[shader("fragment")]
[[vk::location(0)]] float4 ninja_ww_fragment(NinjaWhitewaterOut wp_input) : SV_Target0 {
    
    let distance_cm = distance(wp_input.world, camera.position) * 100.0;
    
    let shade = ninja_ww_shade(wp_input.color, wp_input.uv, distance_cm, sky_env.light_color * sky_env.light_intensity, true);
    
    let debug = uint(ninja_ww_draw.clamp_cm.y + 0.5);
    if (debug == 9u) { return float4(saturate(wp_input.color.rgb / 300.0), 1.0); }
    if (debug == 10u) {
        let light = sky_env.light_color * sky_env.light_intensity;
        if (any(light != light)) { return float4(1.0, 0.0, 0.0, 1.0); }
        return float4(saturate(light / 4.0), 1.0);
    }
    if (debug == 11u) { return float4(saturate(shade.emissive), 1.0); }
    if (shade.opacity <= 0.0) { discard; }
    
    
    
    
    
    let added = shade.emissive * (NINJA_WW_DISPLAY * shade.opacity);
    let shown = (added * (2.51 * added + 0.03)) / (added * (2.43 * added + 0.59) + 0.14);
    let coverage = saturate(max(shown.r, max(shown.g, shown.b)));
    if (coverage <= 0.0) { discard; }
    let color = jka_surface_legacy_fog(apply_fog(shown / coverage, wp_input.world), wp_input.world);
    
    let alpha = coverage * saturate(ninja_ww_draw.clamp_cm.z);
    if (alpha <= 0.0) { discard; }
    return float4(color, alpha);
}






static const float NINJA_WW_DISPLAY = 0.07;

func wp_array_e1a1b28256(a0: float2, a1: float2, a2: float2) -> float2[3] { var a: float2[3] = {a0, a1, a2}; return a; }
func wp_array_0b58d1317d(a0: float2, a1: float2, a2: float2, a3: float2, a4: float2, a5: float2) -> float2[6] { var a: float2[6] = {a0, a1, a2, a3, a4, a5}; return a; }
