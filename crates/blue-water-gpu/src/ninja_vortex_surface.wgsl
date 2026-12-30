// Host bridge for the private Fluid Ninja whirlpool (Water_Sparse_DoubleSim_Vortex): the
// funnel mesh SM_plane_200x200_Twisted, shaded by the private MI_Water_Vortex_Simulated_Normal
// port (`ninja_vortex_surface`). Composed after a Ninja ocean host (Ocean2 or Coast) whose
// hooks (ninja_vortex_ocean2.wgsl / ninja_vortex_coast.wgsl) supply the Sim1 role and the
// host's lighting calibration; the material owns the surface attributes, the UE SLW port the
// optics, as on the host sea.
//
// Host composition (not UE terms): the sea is cut inside 0.85 R (`jka_vortex_hole`); the
// funnel's flat rim hands its geometry over to the host sea displacement between 0.7 R and
// 0.85 R, and its colour blends out over the sea between 0.85 R and R. In UE the sea tiles
// around the funnel carry the same material; here the host sea keeps its own.
struct NinjaVortexDraw {
    // Per instance: centre native x, z (m), radius R (m), rotation sign (+1 authored, -1 mirrored).
    items: array<vec4<f32>, 2>,
    // x: host displacement footprint (m), yzw unused.
    params: vec4<f32>,
};
@group(5) @binding(0) var<uniform> ninja_vortex: NinjaVortexDraw;
@group(5) @binding(1) var ninja_vortex_tile1: texture_2d<f32>; // RT_FluidTemp13_clamped_hi (VortexField)
@group(5) @binding(2) var ninja_vortex_flow: texture_2d<f32>;  // FlowMapTexture T_foam2c_normal
@group(5) @binding(3) var ninja_vortex_tile2: texture_2d<f32>; // TileMap2 T_Crumple_WithVelocity
@group(5) @binding(4) var ninja_vortex_rough: texture_2d<f32>; // RoughnessMap T_NoiseTemplate1
@group(5) @binding(5) var ninja_vortex_wrap: sampler;          // world group: wrap, mipped

const NINJA_VORTEX_GEOMETRY_BLEND: vec2<f32> = vec2<f32>(0.7, 0.85);
const NINJA_VORTEX_COLOR_BLEND: vec2<f32> = vec2<f32>(0.85, 1.0);

// Sim1 (pawn-attached area sim) samples at a native position; zero where the host has none.
struct NinjaVortexSim { vd: vec4<f32>, pd: vec4<f32> }

struct NinjaVortexIn {
    // Funnel position over the radius, UE axes (the square spans [-1, 1]).
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    // xyz tangent, w bitangent sign (UE axes: B = w * cross(N, T)).
    @location(2) tangent: vec4<f32>,
    @builtin(instance_index) instance: u32,
}
struct NinjaVortexOut {
    @builtin(position) clip: vec4<f32>,
    // Undisplaced native xz.
    @location(0) grid: vec2<f32>,
    // Displaced native position (plane-relative metres, y up).
    @location(1) world: vec3<f32>,
    // Native mesh normal and tangent (w: bitangent sign).
    @location(2) normal: vec3<f32>,
    @location(3) tangent: vec4<f32>,
    // Unmirrored funnel-local position over the radius (UE XY).
    @location(4) local: vec2<f32>,
    @location(5) @interpolate(flat) item: u32,
}

// UE axes (x, y, z up) to native (x, y up, z = -JKA y).
fn ninja_vortex_native(v: vec3<f32>) -> vec3<f32> { return vec3<f32>(v.x, v.z, -v.y); }

@vertex
fn ninja_vortex_vertex(v: NinjaVortexIn) -> NinjaVortexOut {
    let item = ninja_vortex.items[v.instance];
    let s = item.w;
    let radius = item.z;
    // The mirror image (rotation -1) reflects the mesh across its local X axis.
    let local_ue = vec3<f32>(v.position.x, v.position.y * s, v.position.z);
    let normal_ue = normalize(vec3<f32>(v.normal.x, v.normal.y * s, v.normal.z));
    let tangent_ue = vec3<f32>(v.tangent.x, v.tangent.y * s, v.tangent.z);
    let grid = item.xy + vec2<f32>(local_ue.x, -local_ue.y) * radius;
    let base = vec3<f32>(grid.x, local_ue.z * radius, grid.y);
    let reach = length(v.position.xy);
    let blend = smoothstep(NINJA_VORTEX_GEOMETRY_BLEND.x, NINJA_VORTEX_GEOMETRY_BLEND.y, reach);
    var world = base;
    if blend < 1.0 {
        // WorldPositionOffset (UE cm) from Sim1's pressure and the tile density at the vertex.
        let world_cm = ninja_cm(base);
        let tile1 = textureSampleLevel(ninja_vortex_tile1, ninja_clamp, ninja_vortex_tile1_uv(v.position.xy), 0.0);
        let tile2 = textureSampleLevel(ninja_vortex_tile2, ninja_vortex_wrap, ninja_vortex_tile2_uv(world_cm.xy, camera.time), 0.0);
        let sim = ninja_vortex_host_sim(base);
        let wpo = ninja_vortex_wpo_cm(sim.pd.r, ninja_vortex_tile_density(tile1.b, tile2.b), normal_ue);
        world = base + ninja_vortex_native(wpo) * 0.01;
    }
    if blend > 0.0 {
        let sea = vec3<f32>(grid.x, 0.0, grid.y) + ninja_displacement(grid, ninja_vortex.params.x);
        world = mix(world, sea, blend);
    }
    var out: NinjaVortexOut;
    out.clip = world_to_clip(world);
    out.grid = grid;
    out.world = world;
    out.normal = ninja_vortex_native(normal_ue);
    out.tangent = vec4<f32>(ninja_vortex_native(tangent_ue), v.tangent.w * s);
    out.local = v.position.xy;
    out.item = v.instance;
    return out;
}

struct NinjaVortexBehind { depth: f32, weights: vec4<f32>, received: bool }
// SceneDepthWithoutWater at `screen` (UE cm); a cleared (sky) texel is open water.
fn ninja_vortex_behind(screen: vec2<f32>, size: vec2<f32>, pixel_depth: f32, open_deep: f32) -> NinjaVortexBehind {
    let raw = textureGather(scene_depth, wake_sampler, screen);
    let linear = select(100.0 * camera.near * camera.far / (raw * (camera.far - camera.near) + camera.near),
        vec4<f32>(open_deep), raw <= vec4<f32>(0.0));
    let gathered = river_slw_bilateral(screen, size, linear, vec4<f32>(1.0), pixel_depth, 0.0);
    let weights = gathered.weights * gathered.refraction_mask;
    let received = dot(weights, vec4<f32>(1.0)) > 0.0;
    return NinjaVortexBehind(select(open_deep, gathered.scene_depth, received), weights, received);
}

// The flow map's derivatives are only wrong on quads straddling the funnel's outer edge.
@diagnostic(off, derivative_uniformity)
@fragment
fn ninja_vortex_fragment(input: NinjaVortexOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let item = ninja_vortex.items[input.item];
    let reach = distance(input.grid, item.xy) / item.z;
    if reach >= NINJA_VORTEX_COLOR_BLEND.y { discard; }
    let to_eye = camera.position - input.world;
    let v = normalize(to_eye);
    let p = ninja_cm(input.world);
    let eye = ninja_cm(camera.position);
    let pixel_depth = max(-(camera.view * vec4<f32>(curved(input.world), 1.0)).z * 100.0, 0.001);
    // The mesh's front faces wind counter-clockwise seen from above; the mirror image reverses them.
    let sign_face = select(-1.0, 1.0, front) * item.w;
    let sim = ninja_vortex_host_sim(input.world);
    let attrs = ninja_vortex_surface(ninja_vortex_flow, ninja_vortex_tile2, ninja_vortex_rough, ninja_vortex_wrap,
        ninja_vortex_tile1, ninja_clamp,
        NinjaVortexInputs(p.xy, input.local, item.w, camera.time, sim.vd, sim.pd,
            ninja_vortex_host_sim_normal(input.world), pixel_depth, length(to_eye) * 100.0, sign_face));
    // Tangent space of the twisted mesh; MaterialTemplate.ush then multiplies the world
    // normal by TwoSidedSign (on top of the graph's own Multiply_168 flip).
    let up = normalize(input.normal);
    let tangent = normalize(input.tangent.xyz - up * dot(up, input.tangent.xyz));
    let bitangent = cross(up, tangent) * input.tangent.w;
    let n = normalize(tangent * attrs.normal_ts.x + bitangent * attrs.normal_ts.y + up * attrs.normal_ts.z) * sign_face;

    let scene_light = ninja_vortex_scene_light();
    let rough = max(attrs.roughness, 0.001); // singular GGX at roughness 0 (back faces clamp to 0)
    let coverage = saturate(attrs.opacity);
    let f0 = vec3<f32>(0.08 * attrs.specular);
    let gf = textureSampleLevel(ninja_gf, ninja_clamp, vec2<f32>(max(dot(n, v), 0.0), rough), 0.0).rg;
    let brdf = river_slw_env_brdf(f0, gf);
    let l = sky_env.light_direction;
    let admission = ninja_vortex_admission(input.grid, input.world.y);
    let sun = sky_env.light_color * sky_env.light_intensity * admission;
    let shadow = water_sun_shadow(input.world, u32(surface.shadows.x)) * cloud_shadow(cloud_map, cloud_sampler, cloud_params, input.world);
    let ambient = env_irradiance(sky_atlas, sky_sampler, sky_env, n) * admission;
    // The GBuffer saturates BaseColor.
    let diffuse = saturate(attrs.base_color) * coverage * scene_light;
    let direct = river_slw_direct(n, v, l, diffuse, f0, rough);

    // SLW refraction (DistortionCommon IndexOfRefraction) from the Refraction attribute.
    let size = vec2<f32>(textureDimensions(scene_depth));
    let uv_min = 0.55 / size;
    let uv_max = 1.0 - 0.55 / size;
    let screen = clamp(input.clip.xy / size, uv_min, uv_max);
    let open_deep = pixel_depth + 1.0e6;
    var behind_pixel = ninja_vortex_behind(screen, size, pixel_depth, open_deep);
    var behind_screen = screen;
    if attrs.refraction != 1.0 {
        let view_normal = normalize((camera.view * vec4<f32>(n, 0.0)).xyz);
        let aspect = camera.viewport.x * camera.viewport.w;
        let distortion_params = vec4<f32>(1.0 / (aspect * camera.tan_half_fov_y), aspect, camera.viewport.x, camera.viewport.y);
        let distortion = river_slw_ior_uv_distortion(view_normal, attrs.refraction, distortion_params,
            behind_pixel.depth, pixel_depth);
        if any(distortion != vec2<f32>(0.0)) {
            let distorted_screen = clamp(screen + distortion, uv_min, uv_max);
            let distorted = ninja_vortex_behind(distorted_screen, size, pixel_depth, open_deep);
            if distorted.received {
                behind_pixel = distorted;
                behind_screen = distorted_screen;
            }
        }
    }
    var behind = vec3<f32>(0.0);
    if behind_pixel.received {
        let w = behind_pixel.weights;
        behind = vec3<f32>(dot(textureGather(0, scene_color, wake_sampler, behind_screen), w),
            dot(textureGather(1, scene_color, wake_sampler, behind_screen), w),
            dot(textureGather(2, scene_color, wake_sampler, behind_screen), w));
    }
    let behind_z = eye.z + (p.z - eye.z) * behind_pixel.depth / pixel_depth;
    let c = ninja_vortex_volume();
    let coeff = RiverSlwCoefficients(c.scattering, c.absorption, c.phase, c.color_scale);
    let vol = river_slw_volume(coeff, pixel_depth, behind_pixel.depth, behind, 1.0, p.z, behind_z,
        v, n, river_slw_ior(attrs.specular), l, sun * scene_light, ambient * scene_light, brdf, shadow,
        vec3<f32>(1.0), 1.0 - coverage);
    let ray = reflect(-v, n);
    let sky = env_radiance(sky_atlas, sky_sampler, sky_env, ray, rough) * admission;
    var reflected = sky;
#ifdef JKA_NINJA_SSR
    let trace = screen_space_reflection(scene_color, wake_sampler, scene_depth,
        (camera.view * vec4<f32>(curved(input.world), 1.0)).xyz,
        (camera.view * vec4<f32>(ray, 0.0)).xyz, surface.reflections.x > 0.5,
        surface.reflections.y, REFLECTION_STEPS, (camera.view * vec4<f32>(n, 0.0)).xyz, rough, TRACE_BELOW);
    reflected = mix(sky, trace.color, trace.confidence);
#endif
    let color = diffuse * ambient / 3.141592653589793 + (direct.diffuse + direct.specular) * sun * shadow
        + vol.luminance + reflected * brdf * step(-0.5, surface.reflections.x) + attrs.emissive;
    let alpha = 1.0 - smoothstep(NINJA_VORTEX_COLOR_BLEND.x, NINJA_VORTEX_COLOR_BLEND.y, reach);
    return vec4<f32>(jka_surface_legacy_fog(apply_fog(color, input.world), input.world), alpha);
}
