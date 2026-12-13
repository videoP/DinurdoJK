// Lakes & ponds: Source Water_DX90 open-water material (water_coast01).
// Port from the Source SDK 2013; used with Valve's permission.
// Three scrolling normal samples; expensive reflection/refraction at all distances.
// Binding 19 holds a single static linear normal, with binding 14 as fallback.
// Fog color/depth, normal speed and distortion use the shared lake uniforms.
// Source's refraction target holds only geometry below the water plane. The
// scene copy holds everything, so a displaced read that lands on above-water
// geometry keeps the undisplaced texel.

@group(1) @binding(19) var source_water_frames: texture_2d_array<f32>;

// Open coast texture tiling: 768 JKA units / 40 units per metre.
const SOURCE_WATER_COAST_TILE_M: f32 = 19.2;

fn source_water_amounts() -> vec2<f32> {
    return vec2<f32>(0.5, 0.25) * (lake.transmission.y / 0.026);
}

// Explicit gradients: the material and load branches below then carry no
// uniformity requirement (derivatives are taken once, unconditionally).
fn source_water_coast_sample(uv: vec2<f32>, gx: vec2<f32>, gy: vec2<f32>, loaded: bool) -> vec3<f32> {
    if loaded {
        return textureSampleGrad(source_water_frames, jka_lake_repeat, uv, 0, gx, gy).rgb;
    }
    return textureSampleGrad(lake_fallback_normal, jka_lake_repeat, uv, gx, gy).rgb;
}

// Returns Source's decoded tangent normal: xy along world X/Z, z up.
// `beneath`: the $bottommaterial's proxies (water_coast01_beneath scrolls its
// $bumptransform at .05 / 45 degrees).
fn source_water_normal(world: vec2<f32>, beneath: bool, ninja: vec2<f32>) -> vec3<f32> {
    let oriented = lake.wind.w > 0.5;
    let dir = lake.wind.xy;
    let local = select(world,
        vec2<f32>(dot(world, dir), dot(world, vec2<f32>(-dir.y, dir.x))), oriented);
    let lx = dpdx(local);
    let ly = dpdy(local);
    let t = camera.time * lake.deformation.w;
    var n: vec3<f32>;
    let loaded = textureDimensions(source_water_frames).x > 1u;
    // water_coast01: three scrolling layers, averaged as in Water_DX90.
    let tc = local / SOURCE_WATER_COAST_TILE_M;
    let gx = lx / SOURCE_WATER_COAST_TILE_M;
    let gy = ly / SOURCE_WATER_COAST_TILE_M;
    let f45 = vec2<f32>(tc.x + tc.y, tc.y - tc.x);
    let scroll = select(vec2<f32>(0.90630779, 0.42261826) * 0.02,
        vec2<f32>(0.70710678, 0.70710678) * 0.05, beneath);
    let n0 = source_water_coast_sample(tc + scroll * t, gx, gy, loaded);
    let n1 = source_water_coast_sample(f45 * 0.1 + vec2<f32>(0.01, 0.01) * t,
        vec2<f32>(gx.x + gx.y, gx.y - gx.x) * 0.1, vec2<f32>(gy.x + gy.y, gy.y - gy.x) * 0.1, loaded);
    let n2 = source_water_coast_sample(vec2<f32>(tc.y, tc.x) * 0.45 + vec2<f32>(-0.025, 0.025) * t,
        gx.yx * 0.45, gy.yx * 0.45, loaded);
    n = 0.33 * (n0 + n1 + n2) * 2.0 - 1.0;
    if oriented {
        n = vec3<f32>(dir.x * n.x - dir.y * n.y, dir.y * n.x + dir.x * n.y, n.z);
    }
    // Shared lake relief and player wakes tilt the same tangent normal.
    let relief = jka_lake_surface(world).yz;
    let wake = lake_wake(world) + ninja;
    return vec3<f32>(n.xy - relief + wake, n.z);
}

// Source's refraction alpha: the fraction of the ray below the water times
// its depth over $fogend, i.e. the underwater path length / fog end.
fn source_water_fog(below: f32, ray: vec3<f32>) -> f32 {
    let path = below * length(ray) / max(abs(ray.y), 1e-3);
    return saturate(path / max(lake.transmission.w, 0.001));
}

// The colour mix toward the fog colour for a water path of `t` fog distances:
// the same curve the Source underwater post pass applies (source_underwater.wgsl),
// so sand just under the surface matches sand seen from above through the same water.
// DinurdoJK (not HL2, whose one scalar 1 - exp2(-4.32 t) fades every channel alike):
// per-channel absorption from the fog colour. Its brightest channel keeps HL2's
// curve (the fog distance); a darker channel is absorbed up to 5x faster, as water
// drops red first, so shallow sand turns turquoise under a teal water. A grey fog
// colour gives HL2's curve exactly.
fn source_water_fog_mix(t: f32) -> vec3<f32> {
    let c = lake.deep_color.rgb;
    let peak = max(max(c.r, c.g), max(c.b, 1e-4));
    let rate = vec3<f32>(1.0) + 4.0 * (vec3<f32>(1.0) - saturate(c / peak));
    return vec3<f32>(1.0) - exp2(-4.321928 * max(t, 0.0) * rate);
}

// Sky-extended water with nothing behind it but the skybox (outside the
// authored pool, or inside it over an undrawn caulk floor strip by the sky
// wall) would read as open, fully fogged water and leave a hard dark seam
// against the shallow bed. Continue the border's bed instead: colour and
// depth estimated once at map load (`jka_boundary.shelf`, see ocean/
// sky_extend.rs `estimate_shelf`). 1 where this fragment takes it.
fn source_water_open_shelf(open: bool) -> f32 {
    return select(0.0, 1.0, open && jka_boundary.shelf.w > 0.0);
}

fn source_water_reflection(world: vec3<f32>, up: vec3<f32>, offset: vec2<f32>,
        fallback: vec3<f32>) -> vec3<f32> {
    // Planar: Source adds the normal offset directly to the projected UV.
    if lake.reflection.y > 1.5 && lake.reflection.x >= 0.0 {
        let projected = camera.view_projection * vec4<f32>(world.x, 0.0, world.z, 1.0);
        if projected.w <= 0.0 { return fallback; }
        let uv = clamp(projected.xy / projected.w * vec2<f32>(0.5, -0.5) + vec2<f32>(0.5) + offset,
            vec2<f32>(0.001), vec2<f32>(0.999));
        let reflected = textureSampleLevel(jka_lake_planar, jka_lake_planar_sampler, uv,
            i32(lake.reflection.x), 0.0);
        return reflected.rgb + fallback * (1.0 - clamp(reflected.a + 1.0, 0.0, 1.0));
    }
    return jka_lake_reflection(world, up, fallback);
}

// r_lakeUnderwaterMode 6 (lake.underwater.x == 2): the $bottommaterial,
// Water_DX90 with ABOVEWATER=0, REFRACT=1, REFLECT=0 (neither beneath vmt sets
// $reflecttexture). water_coast01_beneath uses $refractamount 1. The lake's fog is applied by the underwater post pass.
fn source_water_beneath(input: VertexOut, n: vec3<f32>) -> vec4<f32> {
    let size = vec2<i32>(textureDimensions(scene_depth));
    let pixel = clamp(vec2<i32>(input.clip.xy), vec2<i32>(0), size - 1);
    // waterFogDepthValue = 1 underwater, so the scale is not reduced.
    let amount = lake.transmission.y / 0.026;
    let uv = input.clip.xy / vec2<f32>(size);
    let shifted = clamp(vec2<i32>(clamp(uv + n.xy * amount, vec2<f32>(0.0), vec2<f32>(1.0))
        * vec2<f32>(size)), vec2<i32>(0), size - 1);
    // _rt_WaterRefraction underwater holds only the above-water view
    // (DF_CLIP_BELOW | DF_RENDER_ABOVEWATER). The scene copy also holds
    // submerged geometry, so a displaced read landing on it keeps the
    // undisplaced texel.
    var refract_pixel = pixel;
    let depth = textureLoad(scene_depth, shifted, 0);
    if depth <= 0.0 {
        refract_pixel = shifted;
    } else {
        let ndc = (vec2<f32>(shifted) + 0.5) / vec2<f32>(size)
            * vec2<f32>(2.0, -2.0) + vec2<f32>(-1.0, 1.0);
        let hit_h = camera.inverse_view_projection * vec4<f32>(ndc, depth, 1.0);
        if hit_h.y / hit_h.w > input.world.y { refract_pixel = shifted; }
    }
    // The water fog is applied once, to this surface and the scene alike, by
    // the Source underwater post pass (a separate surface lerp left a hard
    // waterline against the sand).
    return vec4<f32>(textureLoad(scene_color, refract_pixel, 0).rgb, 1.0);
}

@fragment
fn jka_source_water_fragment(input: VertexOut) -> @location(0) vec4<f32> {
    if !jka_water_contains(input.world.xz) { discard; }
    let below = camera.position.y < input.world.y;
    let source_beneath = lake.underwater.x > 1.5 && below;
    // Fluid Ninja lake wake (player-following window): normal tilt + foam.
    var ninja = jka_lake_ninja_wake(input.world.xz);
    ninja.z = max(ninja.z, jka_lake_host_foam(input.world.xz));
    // Caustics LOD: surface position derivatives, taken before any branch.
    let caustic_gx = dpdx(input.world.xz);
    let caustic_gy = dpdy(input.world.xz);
    let n = source_water_normal(input.world.xz, source_beneath, ninja.xy);
    if source_beneath {
        return source_water_beneath(input, n);
    }
    let up = normalize(vec3<f32>(n.x, n.z, n.y));
    let view = normalize(camera.position - input.world);
    // Godot fog / Fluid Ninja underwater modes: the shared lake submerged view.
    if lake.underwater.x > 0.5 && below {
        return lake_underwater(input, up, view);
    }
    let size = vec2<i32>(textureDimensions(scene_depth));
    let pixel = clamp(vec2<i32>(input.clip.xy), vec2<i32>(0), size - 1);
    let behind = behind_at(pixel, input.world, input.depth.x);
    // Only sky behind: the border's shelf, seen along this pixel's own ray
    // (the path grows toward the horizon).
    let shelf = source_water_open_shelf(behind.open);
    let shelf_path = jka_boundary.shelf.w / max(abs(normalize(input.world - camera.position).y), 1e-3)
        / max(lake.transmission.w, 0.001);
    let fog_unwarped = mix(select(
        saturate(max(behind.in_front, 0.0) / max(lake.transmission.w, 0.001)), 1.0, behind.open),
        saturate(shelf_path), shelf);
    // reflectRefractScale *= waterFogDepthValue: no distortion at the shore.
    let amounts = source_water_amounts() * fog_unwarped;
    let scale = amounts.x;
    let uv = input.clip.xy / vec2<f32>(size);
    // Refract texcoords are screen-down; reflect texcoords are screen-up.
    let refract_uv = clamp(uv + n.xy * scale, vec2<f32>(0.0), vec2<f32>(1.0));
    let shifted = clamp(vec2<i32>(refract_uv * vec2<f32>(size)), vec2<i32>(0), size - 1);
    var refract_pixel = pixel;
    var fog = fog_unwarped;
    var fog_color_mix = select(
        source_water_fog_mix(max(behind.in_front, 0.0) / max(lake.transmission.w, 0.001)),
        vec3<f32>(1.0), behind.open);
    let depth = textureLoad(scene_depth, shifted, 0);
    if depth <= 0.0 {
        refract_pixel = shifted;
        fog = 1.0;
        fog_color_mix = vec3<f32>(1.0);
    } else {
        let ndc = (vec2<f32>(shifted) + 0.5) / vec2<f32>(size)
            * vec2<f32>(2.0, -2.0) + vec2<f32>(-1.0, 1.0);
        let hit_h = camera.inverse_view_projection * vec4<f32>(ndc, depth, 1.0);
        let hit = hit_h.xyz / hit_h.w;
        let across = hit.xz - camera.position.xz;
        let below = input.world.y - (hit.y + camera.curvature * dot(across, across));
        if below > 0.0 {
            refract_pixel = shifted;
            fog = source_water_fog(below, hit - camera.position);
            fog_color_mix = source_water_fog_mix(
                below * length(hit - camera.position) / max(abs(hit.y - camera.position.y), 1e-3)
                    / max(lake.transmission.w, 0.001));
        }
    }
    if shelf > 0.0 {
        fog = saturate(shelf_path);
        fog_color_mix = source_water_fog_mix(shelf_path);
    }
    // The synthetic shelf and deep-water scattering tint are material colors,
    // not already-lit scene pixels. Light them from the same environment as foam.
    var water_body_light = vec3<f32>(1.0);
    if lake.underwater.w > 0.5 {
        let sky_diffuse = env_irradiance(sky_atlas, sky_sampler, sky_env, vec3<f32>(0.0, 1.0, 0.0));
        let incident = sky_diffuse + sky_env.light_color * sky_env.light_intensity * max(sky_env.light_direction.y, 0.0);
        water_body_light = mix(vec3<f32>(1.0), min(incident / PI, vec3<f32>(1.0)), jka_water_sky_admission(input.world.xz));
    }
    var refraction = mix(textureLoad(scene_color, refract_pixel, 0).rgb, jka_boundary.shelf.rgb * water_body_light, shelf);
    // r_lakeCaustics: Fluid Ninja caustics on the bed under the water, before
    // the depth fade so deeper water dims them.
    if lake.appearance.z > 0.5 && !behind.open {
        let bed_depth = textureLoad(scene_depth, refract_pixel, 0);
        if bed_depth > 0.0 {
            let bed_ndc = (vec2<f32>(refract_pixel) + 0.5) / vec2<f32>(size)
                * vec2<f32>(2.0, -2.0) + vec2<f32>(-1.0, 1.0);
            let bed_h = camera.inverse_view_projection * vec4<f32>(bed_ndc, bed_depth, 1.0);
            let bed = bed_h.xyz / bed_h.w;
            if bed.y < input.world.y {
                refraction *= jka_lake_ninja_caustics(bed, input.world, caustic_gx, caustic_gy);
            }
        }
    }
    refraction = mix(refraction, lake.deep_color.rgb * water_body_light, fog_color_mix);

    let sky_dir = reflect(-view, up);
    let sky = env_radiance(sky_atlas, sky_sampler, sky_env,
        normalize(vec3<f32>(sky_dir.x, max(sky_dir.y, 0.0), sky_dir.z)),
        clamp(lake.appearance.x, 0.08, 1.0)) * jka_water_sky_admission(input.world.xz);
    let reflection = source_water_reflection(input.world, up,
        vec2<f32>(n.x, -n.y) * amounts.y, sky);

    // Fresnel against the unnormalized averaged normal, no F0, faded out
    // where the water is shallow (waterFogDepthValue < 0.1).
    let n_dot_v = saturate(dot(view, vec3<f32>(n.x, n.z, n.y)));
    let grazing = pow(1.0 - n_dot_v, 5.0);
    let fresnel = grazing * saturate((fog - 0.05) * 20.0);
    var water = mix(refraction, reflection, fresnel);
    // Wake foam: the Lake MI BaseColor (Color 1 white; its .1875 is inside ninja.z)
    // is a lit diffuse surface in UE (direct sun + sky), not sky-only. Light and
    // shadow as the vendor lake fragment (lake.wgsl `sun_direction` .. `daylight`)
    // and its shore foam (`foam_light`, lake.wgsl), Lambert albedo 1 on the wake normal.
    if ninja.z > 0.0 {
        let sun_direction = sky_env.light_direction;
        let sun_intensity = sky_env.light_intensity;
        let sun_radiance = sky_env.light_color * sun_intensity;
        let shadow = water_sun_shadow(input.world, min(u32(lake.wind.w), SHADOW_QUALITY))
            * cloud_shadow(cloud_map, cloud_sampler, cloud_params, input.world);
        let lit = mix(1.0, shadow, clamp(sun_intensity / 2.0, 0.0, 1.0));
        let admission = jka_water_sky_admission(input.world.xz);
        let daylight = env_irradiance(sky_atlas, sky_sampler, sky_env, vec3<f32>(0.0, 1.0, 0.0)) * admission;
        let foam_light = (daylight + sun_radiance * max(dot(up, sun_direction), 0.0) * lit) * (1.0 / PI);
        water = mix(water, foam_light, saturate(ninja.z));
    }
    if lake.offset.z > 0.5 { water = aerial_apply(water, input.world); }
    return vec4<f32>(water, 1.0);
}
