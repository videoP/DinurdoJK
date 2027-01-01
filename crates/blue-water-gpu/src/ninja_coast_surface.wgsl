// Host bridge for the private Fluid Ninja Coast material (Water_Dense_Sea /
// NinjaLive_Water_100m, MI_Water_DENSE_Coast_shiny_cyan_wavetile_v2). The
// private material owns WPO and surface attributes; the existing UE SLW port
// owns optics. Native mesh, camera and footprint admission are host inputs.
struct NinjaCoastHost {
    domain: vec4<f32>, // patch centre in native metres xz, full extent m, absolute plane m
    config: vec4<f32>, // x: unused, RVT clamp (UE cm), solver SimZ datum (UE cm), debug view
    mesh: vec4<f32>,   // x: flat output mesh Z (UE cm, pawn-attached system position)
};
@group(3) @binding(0) var<uniform> ninja_host: NinjaCoastHost;
@group(3) @binding(1) var ninja_vd: texture_2d<f32>;
@group(3) @binding(2) var ninja_pd: texture_2d<f32>;
@group(3) @binding(3) var ninja_painter: texture_2d<f32>;
@group(3) @binding(4) var ninja_terrain: texture_2d<f32>;
@group(3) @binding(5) var ninja_flow: texture_2d<f32>;
@group(3) @binding(6) var ninja_rough: texture_2d<f32>;
@group(3) @binding(7) var ninja_tile1: texture_2d<f32>;
@group(3) @binding(8) var ninja_tile2: texture_2d<f32>;
@group(3) @binding(9) var ninja_clamp: sampler;
@group(3) @binding(10) var ninja_repeat: sampler;
@group(3) @binding(11) var ninja_gf: texture_2d<f32>;
@group(3) @binding(12) var ninja_capture: texture_2d<f32>;
@group(3) @binding(13) var ninja_wet_noise: texture_2d<f32>; // T_Noise3_128px (MF_WetMapFunction TextureSample_1)
// r_ninjaCoastDebug: unlit views of the simulation inputs/outputs.
fn ninja_debug(uv: vec2<f32>, mode: u32) -> vec3<f32> {
    let vd = textureSampleLevel(ninja_vd, ninja_clamp, uv, 0.0);
    let pd = textureSampleLevel(ninja_pd, ninja_clamp, uv, 0.0);
    let cap = textureSampleLevel(ninja_capture, ninja_clamp, uv, 0.0);
    let bed = textureSampleLevel(ninja_terrain, ninja_clamp, uv, 0.0);
    switch mode {
        case 1u: { return vec3<f32>(saturate(vd.b), saturate(vd.a), 0.0); }
        case 2u: { return vec3<f32>(0.5 + 0.25 * vd.r, 0.5 + 0.25 * vd.g, 0.5); }
        case 3u: { return vec3<f32>(saturate(pd.r * 0.25), saturate(pd.g * 4.0), saturate(-pd.g * 4.0)); }
        case 4u: { return vec3<f32>(0.5 + 0.5 * cap.x, 0.5 + 0.5 * cap.y, saturate(cap.w)); }
        default: {
            if bed.w < 0.5 { return vec3<f32>(1.0, 0.0, 1.0); }
            return select(vec3<f32>(0.0, 0.1, saturate(-bed.x / 500.0)), vec3<f32>(0.1, saturate(bed.x / 200.0), 0.0), bed.x >= 0.0);
        }
    }
}
fn ninja_uv(xz: vec2<f32>) -> vec2<f32> {
    let uv = (xz - ninja_host.domain.xy) / ninja_host.domain.z;
    return vec2<f32>(uv.x, -uv.y) + 0.5;
}
fn ninja_domain_share(uv: vec2<f32>) -> f32 {
    // Host finite-domain handoff, not an authored FNL material parameter.
    return 1.0 - smoothstep(0.45, 0.5, max(abs(uv.x - 0.5), abs(uv.y - 0.5)));
}
// Sim weight of a point (native metres, plane-relative): the window edge
// handoff times a fade by the eye's height above the plane. UE's window rides
// on the pawn and is never seen from high up; a JKA spectator can be, and would
// see its square. Below 25 m the weight is UE's.
const NINJA_COAST_EYE_FADE_M: vec2<f32> = vec2<f32>(25.0, 45.0);
fn ninja_share(uv: vec2<f32>) -> f32 {
    return ninja_domain_share(uv) * (1.0 - smoothstep(NINJA_COAST_EYE_FADE_M.x, NINJA_COAST_EYE_FADE_M.y, abs(camera.position.y)));
}
// Sky admission for a point `height_m` native metres above the plane.
// `jka_water_sky_admission` compares the rain roof field (first hit from the
// sky, nearest texel) with the flat plane, so on a beach the sand itself reads
// as a roof once it rises 8 units above the plane: Coast swash and wet sand
// lost sun and ambient in blocky texel steps along that contour (the item-3
// "waterline stair steps"). Compare with the local surface instead; the 40
// unit (1 m) slack absorbs the nearest texel's slope step while umbrellas,
// decks and roofs (well above that) still shade.
fn ninja_coast_sky_admission(grid: vec2<f32>, height_m: f32) -> f32 {
    if jka_water_is_admitted_exterior(grid) { return 1.0; }
    let ground = jka_boundary.sky_plane.x + max(height_m, 0.0) * jka_boundary.scale.x;
    return select(1.0, 0.0, jka_water_covered(grid, ground + 40.0));
}
// Coast admission. The authored footprint (`jka_water_contains`) is the map's
// water brushes; inside the patch the Coast surface follows the captured bed
// and its swash runs past that outline. Inside the patch, a texel whose bed
// lies in the run-up band (bed <= 150 cm above the clamp, the capture's mask-G
// run-up limit) under open sky is admitted too; the swash then ends where the
// terrain-following surface sinks under the sand (depth test) or thins out.
// CPU pruning keeps mesh cells within `COAST_ADMISSION_MARGIN` of the footprint.
const NINJA_COAST_RUNUP_CM: f32 = 150.0;
// Bed height above the plane (UE cm) past which no water reaches: the host
// run-up limit (collision.w = 2) caps swash at 100-150 cm.
const NINJA_COAST_DRY_BED_CM: f32 = 250.0;
// Dry vertices sink this far below the plane (UE cm).
const NINJA_COAST_DRY_SINK_CM: f32 = 100.0;
fn ninja_coast_contains(grid: vec2<f32>) -> bool {
    // A whirlpool's funnel (its own pipeline) replaces the sea inside its radius.
    if jka_vortex_hole(grid) { return false; }
    if jka_water_contains(grid) { return true; }
    let uv = ninja_uv(grid);
    if any(uv <= vec2<f32>(0.0)) || any(uv >= vec2<f32>(1.0)) { return false; }
    let bed = textureSampleLevel(ninja_terrain, ninja_clamp, uv, 0.0);
    return bed.w > 0.5 && bed.x <= NINJA_COAST_RUNUP_CM
        && ninja_coast_sky_admission(grid, bed.x * 0.01) > 0.5;
}
fn ninja_frame() -> NinjaCoastFrame { return NinjaCoastFrame(ninja_host.config.y, ninja_host.config.z); }
// Native plane-relative metres (x, y up, z = -JKA y) to the UE reference frame.
fn ninja_cm(p: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(p.x * 100.0, -p.z * 100.0, p.y * 100.0 + ninja_host.config.y);
}
// Undisplaced grid point (native metres xz) to its surface offset. `spacing` is
// the mesh's; ninja_host.wgsl's vertex entry passes it.
fn ninja_displacement(grid: vec2<f32>, spacing: f32) -> vec3<f32> {
    let uv = ninja_uv(grid);
    // Everything below is scaled by the sim share: past the fade / window it adds
    // exactly 0, so skip its texture reads (most of the mesh from a distance).
    let share = ninja_share(uv);
    if share <= 0.0 { return vec3<f32>(0.0); }
    let f = ninja_frame();
    // UE evaluates WPO on the undisplaced output mesh at the system position,
    // which rides on the pawn (ninja_coast.rs `mesh_z_cm`).
    let mesh = vec3<f32>(grid.x * 100.0, -grid.y * 100.0, ninja_host.mesh.x);
    let wpo = ninja_coast_wpo_cm(ninja_vd, ninja_pd, ninja_painter, ninja_terrain, ninja_tile1, ninja_tile2,
        ninja_clamp, ninja_repeat, uv, mesh, ninja_cm(camera.position), camera.time, f);
    var rise = mesh.z + wpo.z - f.clamp_cm;
    // Host: EnableHeightAlignment drapes the dry sheet onto HeightField, the
    // captured bed. UE's bed is a smooth Landscape; ours includes buildings,
    // so cells straddling a roof edge sloped through the walls (costadelsol
    // inland houses). Known bed above the swash run-up limit holds no water:
    // sink those vertices below the plane, under every dry surface.
    let bed = textureSampleLevel(ninja_terrain, ninja_clamp, uv, 0.0);
    if bed.w > 0.5 && bed.x > NINJA_COAST_DRY_BED_CM {
        rise = min(rise, -NINJA_COAST_DRY_SINK_CM);
    }
    return vec3<f32>(wpo.x, rise, -wpo.y) * (0.01 * share);
}

@fragment
fn fragment(input: VertexOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let to_eye = camera.position - input.world;
    let v = normalize(to_eye);
    let p = ninja_cm(input.world);
    let eye = ninja_cm(camera.position);
    let uv = ninja_uv(input.world.xz);
    let pixel_depth = max(-(camera.view * vec4<f32>(curved(input.world), 1.0)).z * 100.0, 0.001);
    let sign_face = select(-1.0, 1.0, front);
    // Scene behind the water at this pixel (SceneDepthWithoutWater).
    let size = vec2<f32>(textureDimensions(scene_depth));
    let uv_min = 0.55 / size;
    let uv_max = 1.0 - 0.55 / size;
    let screen = clamp(input.clip.xy / size, uv_min, uv_max);
    let open_deep = pixel_depth + NINJA_OPEN_DEEP_CM;
    let direct_pixel = ninja_behind(screen, size, pixel_depth, open_deep);
    let attrs = ninja_coast_shade(ninja_vd, ninja_pd, ninja_terrain, ninja_flow, ninja_rough, ninja_tile1,
        ninja_tile2, ninja_clamp, ninja_repeat, uv, p, eye, pixel_depth, camera.time, sign_face,
        ninja_frame(), ninja_share(uv));
    // UE shades the output mesh with its flat VertexNormal (WPO does not rewrite normals).
    let up = vec3<f32>(0.0, 1.0, 0.0);
    let tangent = normalize(vec3<f32>(1.0, 0.0, 0.0) - up * up.x);
    let bitangent = cross(up, tangent);
    // MaterialTemplate.ush: WorldNormal *= TwoSidedSign after the tangent
    // transform (on top of the graph's own Multiply_168 flip). Without it the
    // back faces of folded swash fronts faced away from the eye (N.V <= 0,
    // Fresnel 1) and drew as hard white sky-reflection lines.
    let n = normalize(tangent * attrs.normal.x + bitangent * attrs.normal.y + up * attrs.normal.z) * sign_face;
    if !ninja_coast_contains(input.grid) { discard; }
    let debug = u32(ninja_host.config.w + 0.5);
    if debug >= 1u && debug <= 5u {
        return vec4<f32>(ninja_debug(uv, debug) * ninja_domain_share(uv), 1.0);
    }
    let rough = max(attrs.roughness, 0.001);
    let coverage = saturate(attrs.opacity);
    let f0 = vec3<f32>(0.08 * attrs.specular);
    let gf = textureSampleLevel(ninja_gf, ninja_clamp, vec2<f32>(max(dot(n,v),0.0), rough), 0.0).rg;
    let brdf = river_slw_env_brdf(f0, gf);
    let l = sky_env.light_direction;
    let admission = ninja_coast_sky_admission(input.grid, input.world.y);
    let sun = sky_env.light_color * sky_env.light_intensity * admission;
    // The host has no shadow map over the water.
    let shadow = 1.0;
    let ambient = env_irradiance(sky_atlas, sky_sampler, sky_env, n) * admission;
    let diffuse = attrs.base_color * coverage * NINJA_SCENE_LIGHT;
    let direct = river_slw_direct(n, v, l, diffuse, f0, rough);
    // SLW refraction (DistortionCommon IndexOfRefraction) from the material's
    // Refraction attribute, as the river SLW port: offset the scene lookup by
    // the view normal; keep the undistorted sample when every distorted
    // texel lies in front of the water.
    // Zero distortion (ior exactly 1: the material's refraction fade reaches 0
    // past 40 m) reads the same texels as `direct_pixel`; skip that gather.
    var behind_pixel = direct_pixel;
    var behind_screen = screen;
    if attrs.refraction != 1.0 {
        let view_normal = normalize((camera.view * vec4<f32>(n, 0.0)).xyz);
        let aspect = camera.viewport.x * camera.viewport.w;
        let distortion_params = vec4<f32>(1.0 / (aspect * camera.tan_half_fov_y), aspect, camera.viewport.x, camera.viewport.y);
        let distortion = river_slw_ior_uv_distortion(view_normal, attrs.refraction, distortion_params,
            direct_pixel.depth, pixel_depth);
        if any(distortion != vec2<f32>(0.0)) {
            let distorted_screen = clamp(screen + distortion, uv_min, uv_max);
            let distorted = ninja_behind(distorted_screen, size, pixel_depth, open_deep);
            if distorted.received {
                behind_pixel = distorted;
                behind_screen = distorted_screen;
            }
        }
    }
    let weights = behind_pixel.weights;
    // No receiver (sky / open-sea column): every weight is 0, so the colour
    // gathers would contribute exactly 0.
    var behind = vec3<f32>(0.0);
    if behind_pixel.received {
        behind = vec3<f32>(dot(textureGather(0, scene_color, scene_sampler, behind_screen), weights),
            dot(textureGather(1, scene_color, scene_sampler, behind_screen), weights),
            dot(textureGather(2, scene_color, scene_sampler, behind_screen), weights));
    }
    let behind_depth = behind_pixel.depth;
    let behind_z = eye.z + (p.z - eye.z) * behind_depth / pixel_depth;
    let c = ninja_coast_volume();
    let coeff = RiverSlwCoefficients(c.scattering, c.absorption, c.phase, c.color_scale);
    let vol = river_slw_volume(coeff, pixel_depth, behind_depth, behind, 1.0, p.z, behind_z,
        v, n, river_slw_ior(attrs.specular), l, sun * NINJA_SCENE_LIGHT, ambient * NINJA_SCENE_LIGHT, brdf, shadow, vec3<f32>(1.0), 1.0-coverage);
    // No scene behind the water: nothing of the map shows through it.
    if dot(weights, vec4<f32>(1.0)) > 0.0 {
        jka_own_light = 1.0 - dot(vol.water_to_scene, vec3<f32>(1.0 / 3.0)) * (1.0 - coverage);
    }
    let ray = reflect(-v,n);
    let sky = env_radiance(sky_atlas, sky_sampler, sky_env, ray, rough) * admission;
    var reflected = sky;
#ifdef JKA_NINJA_SSR
    let trace = screen_space_reflection(scene_color, scene_sampler, scene_depth,
        (camera.view * vec4<f32>(curved(input.world),1.0)).xyz,
        (camera.view * vec4<f32>(ray,0.0)).xyz, surface.reflections.x > 0.5,
        surface.reflections.y, REFLECTION_STEPS, (camera.view * vec4<f32>(n,0.0)).xyz, rough, TRACE_BELOW);
    reflected = mix(sky, trace.color, trace.confidence);
#endif
    let layer = diffuse * ambient / 3.141592653589793 + direct.diffuse * sun * shadow + attrs.emissive;
    let color = layer + direct.specular * sun * shadow + vol.luminance + reflected * brdf * step(-0.5, surface.reflections.x);
    // r_ninjaCoastDebug 6..8: lit components, same fog path as the surface.
    if debug == 6u { return vec4<f32>(jka_surface_legacy_fog(vol.luminance, input.world),1.0); }
    if debug == 7u { return vec4<f32>(jka_surface_legacy_fog(layer, input.world),1.0); }
    if debug == 8u {
        return vec4<f32>(saturate((behind_depth - pixel_depth) / 2000.0),
            select(0.0, 1.0, dot(weights, vec4<f32>(1.0)) > 0.0), saturate(coverage * 4.0), 1.0);
    }
    return vec4<f32>(jka_surface_legacy_fog(color, input.world), 1.0);
}
// Landscape receiver: FNL Water_Dense_Sea draws its wet sand with the landscape
// material MI_Sandy_SeaCoastMountain_Composite1_WetMapped_v2, whose
// MF_WetMapFunction reads the water sim's RT_VelocityDensity
// (NinjaVelocityDensityBuffer): BaseColor *= Color, Roughness = min(base, R),
// MI WetMapDarkening .7, WaterEdgeSoftness 1, switches SimpleMode /
// KillWetmapUnderWater / SubtractDensityFromWetmap off. JKA keeps baked
// lighting, so this pass modulates the lit opaque scene: out = add + dst * mul
// (blend One, SrcAlpha). `mul` is the Color output; `add` is the sky
// reflection the wet roughness adds over the dry surface (host: JKA receivers
// have no roughness, the dry sand is taken as fully rough). Caustics output and
// the separate NinjaLive_Area_Sand SURFACE sim are not part of this pass.
@vertex
fn ninja_wet_vertex(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let p = array<vec2<f32>, 3>(vec2<f32>(-1.0, -1.0), vec2<f32>(3.0, -1.0), vec2<f32>(-1.0, 3.0));
    return vec4<f32>(p[i], 0.0, 1.0);
}
fn ninja_wet_env(n: vec3<f32>, v: vec3<f32>, rough: f32) -> vec3<f32> {
    let gf = textureSampleLevel(ninja_gf, ninja_clamp, vec2<f32>(max(dot(n, v), 0.0), rough), 0.0).rg;
    let ray = reflect(-v, n);
    // MI Specular .5 -> F0 .04 (UE DefaultLit 0.08 * Specular).
    return env_radiance(sky_atlas, sky_sampler, sky_env, ray, rough) * (0.04 * gf.x + gf.y);
}
@fragment
fn ninja_wet_fragment(@builtin(position) pixel: vec4<f32>) -> @location(0) vec4<f32> {
    let px = vec2<i32>(pixel.xy);
    let depth = textureLoad(scene_depth, px, 0);
    let ndc = pixel.xy * camera.viewport.zw;
    let clip = camera.inverse_view_projection * vec4<f32>(ndc.x * 2.0 - 1.0, 1.0 - ndc.y * 2.0, depth, 1.0);
    var world = clip.xyz / clip.w;
    let across = world.xz - camera.position.xz;
    world.y += camera.curvature * dot(across, across);
    // Derivatives precede every discard.
    let dx = dpdx(world);
    let dy = dpdy(world);
    if depth <= 0.0 { discard; }
    let uv = ninja_uv(world.xz);
    let share = ninja_share(uv);
    if share <= 0.0 { discard; }
    var n = cross(dx, dy);
    let nl = length(n);
    if nl < 1.0e-7 { discard; }
    n = n / nl;
    let v = normalize(camera.position - world);
    n = select(-n, n, dot(n, v) >= 0.0);
    // UE applies the function to the Landscape only: admit receivers on the
    // captured bed surface (bed.x is UE cm above the clamp; world.y is native
    // metres above the plane = clamp).
    let bed = textureSampleLevel(ninja_terrain, ninja_clamp, uv, 0.0);
    let above_bed = world.y * 100.0 - bed.x;
    let receiver = select(0.0, 1.0 - smoothstep(15.0, 40.0, abs(above_bed)), bed.w > 0.5) * share;
    if receiver <= 0.0 { discard; }
    let vd = textureSampleLevel(ninja_vd, ninja_clamp, uv, 0.0);
    let density = vd.b;
    let wet = vd.a;
    // Color (FunctionOutput_2): Max_3(Clamp_0(1 - wet, WetMapDarkening, 1),
    // Saturate_0(Power_6(1 - dot(VertexNormalWS, +Z), .35))).
    let slope = saturate(pow(max(1.0 - n.y, 0.0), 0.35));
    let color = max(clamp(1.0 - wet, 0.7, 1.0), slope);
    // Roughness (FunctionOutput_1): Max_2(T_Noise3.R(WorldPos.xy * .01 cm) * .2,
    // Max_1(1 - Min_0((1 - density)^WaterEdgeSoftness, wet), .05)).
    let world_cm = ninja_cm(world);
    let noise = textureSampleLevel(ninja_wet_noise, ninja_repeat, world_cm.xy * 0.01, 0.0).r;
    let rough = max(noise * 0.2, max(1.0 - min(1.0 - density, wet), 0.05));
    let gloss = max(ninja_wet_env(n, v, rough) - ninja_wet_env(n, v, 1.0), vec3<f32>(0.0))
        * ninja_coast_sky_admission(world.xz, world.y) * (1.0 - slope);
    return vec4<f32>(gloss * receiver, mix(1.0, color, receiver));
}
@fragment
fn ninja_wire(input: VertexOut) -> @location(0) vec4<f32> {
    if !ninja_coast_contains(input.grid) { discard; }
    return vec4<f32>(0.0, 0.9, 1.0, 1.0);
}
// Whitewater sprites ("PARTICLES 100m simdriven - whitewater"): the particle
// state is simulated by the private coast_whitewater_sim.wgsl in UE cm of the
// Coast frame. Sprite renderer: Alignment VelocityAligned, FacingMode
// FaceCamera (NiagaraSpriteVertexFactory: up = -velocity direction, right =
// facing x up), SpriteSize x along right, y along up, UV 0..1. The group-3
// layout of this pass differs from the surface's (binding 16/17 only).
struct NinjaWhitewaterDraw { clamp_cm: vec4<f32> } // x clamp (UE cm), y r_ninjaCoastDebug
@group(3) @binding(16) var<storage, read> ninja_ww_particles: array<NinjaWhitewaterParticle>;
@group(3) @binding(17) var<uniform> ninja_ww_draw: NinjaWhitewaterDraw;
struct NinjaWhitewaterOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) world: vec3<f32>,
}
@vertex
fn ninja_ww_vertex(@builtin(vertex_index) vertex: u32, @builtin(instance_index) instance: u32) -> NinjaWhitewaterOut {
    let p = ninja_ww_particles[instance];
    var corners = array<vec2<f32>, 6>(vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 0.0), vec2<f32>(1.0, 1.0),
        vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 1.0), vec2<f32>(0.0, 1.0));
    let corner = corners[vertex];
    // UE cm (x, y, z up; z = clamp at the host plane) -> native metres (x, up, -y).
    let centre = vec3<f32>(p.position.x, p.position.z - ninja_ww_draw.clamp_cm.x, -p.position.y) * 0.01;
    let velocity = vec3<f32>(p.velocity.x, p.velocity.z, -p.velocity.y);
    let facing = normalize(camera.position - centre);
    let camera_up = (camera.inverse_view * vec4<f32>(0.0, 1.0, 0.0, 0.0)).xyz;
    let up = select(-velocity * inverseSqrt(max(dot(velocity, velocity), 1e-12)), camera_up, dot(velocity, velocity) < 1e-8);
    let right_raw = cross(facing, up);
    let right = select(normalize(right_raw), normalize(cross(facing, camera_up)), dot(right_raw, right_raw) < 1e-10);
    let size = p.sprite_size * 0.01;
    let world = centre + right * ((corner.x - 0.5) * size.x) + up * ((corner.y - 0.5) * size.y);
    return NinjaWhitewaterOut(world_to_clip(world), corner, p.color, world);
}
@fragment
fn ninja_ww_fragment(input: NinjaWhitewaterOut) -> @location(0) vec4<f32> {
    // Camera-facing sprites: TwoSidedSign is +1 (front) in UE.
    let distance_cm = distance(input.world, camera.position) * 100.0;
    // AtmosphericLightColor: the sun's illuminance on the ground (clamped to 0..1 by the material).
    let shade = ninja_ww_shade(input.color, input.uv, distance_cm, sky_env.light_color * sky_env.light_intensity, true);
    // r_ninjaCoastDebug 9: particle colour / 300; 10: light term / 4 (red = NaN); 11: emissive. Opaque.
    let debug = u32(ninja_ww_draw.clamp_cm.y + 0.5);
    if debug == 9u { return vec4<f32>(saturate(input.color.rgb / 300.0), 1.0); }
    if debug == 10u {
        let light = sky_env.light_color * sky_env.light_intensity;
        if any(light != light) { return vec4<f32>(1.0, 0.0, 0.0, 1.0); }
        return vec4<f32>(saturate(light / 4.0), 1.0);
    }
    if debug == 11u { return vec4<f32>(saturate(shade.emissive), 1.0); }
    if shade.opacity <= 0.0 { discard; }
    // Host approximation of the reference level's display of these HDR sprites,
    // inside this pass: PostProcess_Warm/Cold pre-exposure (Basic auto exposure,
    // min = max brightness 1 EV100 -> 1 / (1.2 * 2)) and UE's filmic tonemap,
    // applied to the sprite's own premultiplied contribution so its core rolls
    // off to white instead of clipping into a hard disc (JKA has no tonemap).
    let added = shade.emissive * (NINJA_WW_DISPLAY * shade.opacity);
    let shown = (added * (2.51 * added + 0.03)) / (added * (2.43 * added + 0.59) + 0.14);
    let coverage = saturate(max(shown.r, max(shown.g, shown.b)));
    if coverage <= 0.0 { discard; }
    let color = jka_surface_legacy_fog(shown / coverage, input.world);
    return vec4<f32>(color, coverage);
}
// Measured display calibration (tools/coast/capture_whitewater_hdr.py, analysis/
// whitewater_hdr.py): in UE's linear HDR the sprites add ~1.2x the dry-sand
// luminance at the 99th percentile pixel and ~5x at the 99.9th. The level's
// pre-exposure (Basic AE, min = max 1 EV100 -> .417) alone left the sprite
// cores ~10x brighter than that here; .07 places a median sprite's peak near
// 1.2x our sand (JKA display-referred, no exposure).
const NINJA_WW_DISPLAY: f32 = 0.07;
