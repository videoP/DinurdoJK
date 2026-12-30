// Host bridge: the private Ocean2 material owns all surface attributes. The
// existing UE SLW port owns water optics. Native mesh/camera/admission are host
// inputs, not part of the FNL material graph.
struct NinjaOceanHost {
    domain: vec4<f32>, // centre in native metres xz, full extent m, absolute plane m
    defaults: vec4<f32>, // three class defaults, unused
};
@group(3) @binding(0) var<uniform> ninja_host: NinjaOceanHost;
@group(3) @binding(1) var ninja_vd: texture_2d<f32>;
@group(3) @binding(2) var ninja_pd: texture_2d<f32>;
@group(3) @binding(3) var ninja_flow: texture_2d<f32>;
@group(3) @binding(4) var ninja_rough: texture_2d<f32>;
@group(3) @binding(5) var ninja_tile1: texture_2d<f32>;
@group(3) @binding(6) var ninja_tile2: texture_2d<f32>;
@group(3) @binding(7) var ninja_clamp: sampler;
@group(3) @binding(8) var ninja_repeat: sampler;
@group(3) @binding(9) var ninja_gf: texture_2d<f32>;
fn ninja_uv(xz: vec2<f32>) -> vec2<f32> {
    let uv = (xz - ninja_host.domain.xy) / ninja_host.domain.z;
    return vec2<f32>(uv.x, -uv.y) + 0.5;
}
fn ninja_domain_share(uv: vec2<f32>) -> f32 {
    // Host finite-domain handoff, not an authored FNL material parameter.
    return 1.0 - smoothstep(0.45, 0.5, max(abs(uv.x - 0.5), abs(uv.y - 0.5)));
}
fn ninja_cm(p: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(p.x, -p.z, p.y + ninja_host.domain.w) * 100.0;
}
fn ninja_displacement(grid: vec2<f32>, spacing: f32) -> vec3<f32> {
    let p = vec3<f32>(grid.x, 0.0, grid.y);
    let uv = ninja_uv(p.xz);
    let wpo = ninja_ocean_wpo_cm(ninja_pd, ninja_tile1, ninja_tile2, ninja_clamp, ninja_repeat,
        uv, ninja_cm(p), ninja_cm(camera.position), vec3<f32>(0.0, 0.0, 1.0), camera.time,
        ninja_domain_share(uv));
    return vec3<f32>(wpo.x, wpo.z, -wpo.y) * 0.01;
}
@fragment
fn fragment(input: VertexOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let to_eye = camera.position - input.world;
    let v = normalize(to_eye);
    let p = ninja_cm(input.world);
    let eye = ninja_cm(camera.position);
    let uv = ninja_uv(input.world.xz);
    let pixel_depth = max(-(camera.view * vec4<f32>(curved(input.world), 1.0)).z * 100.0, 0.001);
    let basis = mat3x3<f32>(vec3<f32>(1.0,0.0,0.0),vec3<f32>(0.0,1.0,0.0),vec3<f32>(0.0,0.0,1.0));
    let sign_face = select(-1.0, 1.0, front);
    let attrs = ninja_ocean_shade(ninja_vd, ninja_pd, ninja_flow, ninja_rough, ninja_tile1, ninja_tile2,
        ninja_clamp, ninja_repeat, uv, p, pixel_depth, camera.time, sign_face, basis,
        NinjaOceanClassDefaults(ninja_host.defaults.x, ninja_host.defaults.y, ninja_host.defaults.z), ninja_domain_share(uv));
    // Reorient the authored flat-plane tangent normal to the actual displaced
    // triangle.
    let normal_cross = cross(dpdx(input.world), dpdy(input.world));
    var up = normalize(normal_cross * select(-1.0, 1.0, normal_cross.y >= 0.0) + vec3<f32>(0.0, 1e-7, 0.0));
    if abs(up.y) < 1e-5 { up = vec3<f32>(0.0, 1.0, 0.0); }
    let tangent = normalize(vec3<f32>(1.0, 0.0, 0.0) - up * up.x);
    let bitangent = cross(up, tangent);
    let n = normalize(tangent * attrs.normal.x + bitangent * attrs.normal.y + up * attrs.normal.z);
    if !jka_water_contains(input.grid) || jka_vortex_hole(input.grid) { discard; }
    let rough = max(attrs.roughness, 0.001); // avoid singular GGX at source underside roughness=0
    let coverage = saturate(attrs.opacity);
    let f0 = vec3<f32>(0.08 * attrs.specular);
    let gf = textureSampleLevel(ninja_gf, ninja_clamp, vec2<f32>(max(dot(n,v),0.0), rough), 0.0).rg;
    let brdf = river_slw_env_brdf(f0, gf);
    let l = sky_env.light_direction;
    let admission = jka_water_sky_admission(input.grid);
    let sun = sky_env.light_color * sky_env.light_intensity * admission;
    // The host has no shadow map over the water.
    let shadow = 1.0;
    let ambient = env_irradiance(sky_atlas, sky_sampler, sky_env, n) * admission;
    let diffuse = attrs.base_color * coverage * NINJA_SCENE_LIGHT;
    let direct = river_slw_direct(n, v, l, diffuse, f0, rough);
    let size = vec2<f32>(textureDimensions(scene_depth));
    let screen = clamp(input.clip.xy / size, 0.55 / size, 1.0 - 0.55 / size);
    let seen = ninja_behind(screen, size, pixel_depth, pixel_depth + NINJA_OPEN_DEEP_CM);
    let weights = seen.weights;
    let behind = vec3<f32>(dot(textureGather(0, scene_color, scene_sampler, screen), weights),
        dot(textureGather(1, scene_color, scene_sampler, screen), weights), dot(textureGather(2, scene_color, scene_sampler, screen), weights));
    let behind_depth = seen.depth;
    let behind_z = eye.z + (p.z - eye.z) * behind_depth / pixel_depth;
    let c = ninja_ocean_volume();
    let coeff = RiverSlwCoefficients(c.scattering, c.absorption, c.phase, c.color_scale);
    let vol = river_slw_volume(coeff, pixel_depth, behind_depth, behind, 1.0, p.z, behind_z,
        v, n, river_slw_ior(attrs.specular), l, sun * NINJA_SCENE_LIGHT, ambient * NINJA_SCENE_LIGHT, brdf, shadow, vec3<f32>(1.0), 1.0-coverage);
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
    let color = diffuse * ambient / 3.141592653589793 + (direct.diffuse + direct.specular) * sun * shadow
        + vol.luminance + reflected * brdf * step(-0.5, surface.reflections.x) + attrs.emissive;
    return vec4<f32>(jka_surface_legacy_fog(color, input.world),1.0);
}
@fragment
fn ninja_wire(input: VertexOut) -> @location(0) vec4<f32> {
    if !jka_water_contains(input.grid) || jka_vortex_hole(input.grid) { discard; }
    return vec4<f32>(0.0, 0.9, 1.0, 1.0);
}
