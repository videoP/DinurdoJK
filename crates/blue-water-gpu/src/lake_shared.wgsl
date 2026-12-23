// Shared Source-lake helpers: the fallback normal map, the player-wake ripple
// atlas and the Fluid Ninja wake.
// The wake atlas and fallback normal map originate from Cheap Interactive
// Water, Mirko Kunze (2024), MIT.
@group(1) @binding(14) var lake_fallback_normal: texture_2d<f32>;
@group(1) @binding(15) var lake_wake_atlas: texture_2d_array<f32>;
// Fluid Ninja lake wake (jka-ninja lake_api.rs): a player-following window of the
// dense-water solver. window: centre (JKA x/y cm), 1 / extent (cm), enabled.
struct JkaNinjaLakeWake { window: vec4<f32>, params: vec4<f32> }
@group(1) @binding(23) var jka_ninja_lake_vd: texture_2d<f32>;
@group(1) @binding(24) var jka_ninja_lake_pd: texture_2d<f32>;
@group(1) @binding(25) var jka_ninja_lake_flow: texture_2d<f32>;
@group(1) @binding(26) var<uniform> jka_ninja_lake: JkaNinjaLakeWake;

// HOST APPROXIMATION (jka-client ocean/wake_foam.rs): persistent wake foam written
// only by wet actor points, drifting with the sim. R = amount (fresh ~1, fades
// over ~4 s). Coverage dissolves through procedural lace (jka_host_foam_coverage).
@group(1) @binding(28) var jka_wake_foam: texture_2d<f32>;
fn jka_lake_host_foam(world: vec2<f32>) -> f32 {
    if jka_ninja_lake.window.w < 0.5 { return 0.0; }
    let cm = vec2<f32>(world.x, -world.y) * 100.0;
    let uv = (cm - jka_ninja_lake.window.xy) * jka_ninja_lake.window.z + vec2<f32>(0.5);
    if any(uv <= vec2<f32>(0.0)) || any(uv >= vec2<f32>(1.0)) { return 0.0; }
    let amount = textureSampleLevel(jka_wake_foam, mask_sampler, uv, 0.0).r;
    if amount <= 0.01 { return 0.0; }
    return jka_host_foam_coverage(cm, amount, camera.time);
}
// Fresh foam (amount ~1) covers fully; as it fades only noise above 1 - amount
// stays, so it breaks into lace, then flecks. Three value-noise octaves (cm scale
// ~45/16/6 cm) drifting slowly, stretched to 0..1.
fn jka_host_foam_coverage(cm: vec2<f32>, amount: f32, t: f32) -> f32 {
    let n1 = value_noise(cm * 0.022 + vec2<f32>(t * 0.11, t * 0.07), 71u);
    let n2 = value_noise(cm * 0.061 - vec2<f32>(t * 0.19, 0.0), 72u);
    let n3 = value_noise(cm * 0.16 + vec2<f32>(0.0, t * 0.3), 73u);
    let n = saturate((n1 * 0.5 + n2 * 0.33 + n3 * 0.17 - 0.5) * 2.6 + 0.5);
    let threshold = 1.0 - saturate(amount * 1.15);
    // Soft edges, fine bubbles inside, thin foam slightly translucent.
    let cover = smoothstep(threshold - 0.1, threshold + 0.1, n) * smoothstep(0.02, 0.15, amount);
    let bubbles = value_noise(cm * 0.45 + vec2<f32>(t * 0.5, -t * 0.4), 74u);
    return cover * mix(0.72, 0.96, bubbles) * mix(0.8, 1.0, saturate(amount));
}

// (tangent-normal tilt along world X, along world Z, foam coverage, 0); zero outside the window.
@diagnostic(off, derivative_uniformity)
fn jka_lake_ninja_wake(world: vec2<f32>) -> vec4<f32> {
    if jka_ninja_lake.window.w < 0.5 { return vec4<f32>(0.0); }
    // Native metres (x, z) -> JKA cm (x, y = -z): 1 m = 40 units = 100 cm.
    let cm = vec2<f32>(world.x, -world.y) * 100.0;
    let uv = (cm - jka_ninja_lake.window.xy) * jka_ninja_lake.window.z + vec2<f32>(0.5);
    if any(uv <= vec2<f32>(0.0)) || any(uv >= vec2<f32>(1.0)) { return vec4<f32>(0.0); }
    let w = ninja_lake_wake(jka_ninja_lake_vd, jka_ninja_lake_pd, jka_ninja_lake_flow,
        mask_sampler, jka_lake_repeat, uv, cm, camera.time);
    // Fade the window edge so the field never shows its square.
    let edge = min(min(uv.x, 1.0 - uv.x), min(uv.y, 1.0 - uv.y));
    let fade = smoothstep(0.0, 0.1, edge);
    return vec4<f32>(w.x, -w.y, w.z, 0.0) * fade;
}
// Player wake slope (world XZ) from the bounded ripple atlas; zero outside it.
fn lake_wake(world: vec2<f32>) -> vec2<f32> {
    if lake.ripples.w < 0.0 { return vec2<f32>(0.0); }
    let ripple_uv = (world-lake.ripples.xy)*lake.ripples.z;
    if any(ripple_uv <= vec2<f32>(0.0)) || any(ripple_uv >= vec2<f32>(1.0)) { return vec2<f32>(0.0); }
    let edge = min(min(ripple_uv.x,1.0-ripple_uv.x),min(ripple_uv.y,1.0-ripple_uv.y));
    return textureSampleLevel(lake_wake_atlas,mask_sampler,ripple_uv,i32(lake.ripples.w),0.0).rg
        * smoothstep(0.0,0.08,edge);
}
