// Host Legacy fog for the native surface. Distances use metres, as do the
// camera and Surface.fog_color.w. Mode 1 is authored global EXP2; 2 manual.
// Authored Legacy 1 is composited once in host post using completed scene depth.
// Every native surface material ends here, so Ponlai's grade is applied here too.
fn jka_surface_legacy_fog(color: vec3<f32>, world: vec3<f32>) -> vec3<f32> {
    return jka_water_grade(jka_surface_fog(color, world), jka_own_light);
}

// tw_water_grade.slang `djkWaterGrade`: the same grade, for the WGSL surfaces.
struct JkaWaterGrade { mode: vec4<f32>, g: array<vec4<f32>, 14> }
@group(3) @binding(3) var<uniform> water_grade: JkaWaterGrade;
@group(3) @binding(4) var water_grade_lut: texture_3d<f32>;
// The share of the surface's color that is the water's own light: the rest is the ungraded map
// seen through it. A material that shows the map sets it before the fog.
var<private> jka_own_light: f32 = 1.0;
fn jka_water_grade(color: vec3<f32>, own: f32) -> vec3<f32> {
    if water_grade.mode.x < 0.5 || own <= 0.0 { return color; }
    let luma = vec3<f32>(0.2126, 0.7152, 0.0722);
    var rgb = max(color * water_grade.mode.y, vec3<f32>(0.0));
    let b = water_grade.g[0].xyz * rgb.x + water_grade.g[1].xyz * rgb.y + water_grade.g[2].xyz * rgb.z;
    let cool = smoothstep(water_grade.g[3].z, water_grade.g[3].w,
        (b.z - b.x) / max(max(max(b.x, b.y), b.z) - min(min(b.x, b.y), b.z), 0.000001));
    rgb += (vec3<f32>(dot(rgb, luma)) - rgb) * (water_grade.g[3].x * mix(1.0, cool, water_grade.g[3].y));
    let shade = water_grade.g[12];
    rgb *= exp2(min(log2(max(dot(rgb, luma), 0.000001)) - log2(shade.x), 0.0) * shade.y);
    let x = max(water_grade.g[4].xyz * rgb.x + water_grade.g[5].xyz * rgb.y + water_grade.g[6].xyz * rgb.z, vec3<f32>(0.0));
    let n = water_grade.g[10];
    let d = water_grade.g[11];
    let c = clamp((((x * n.x + n.y) * x + n.z) * x) / (((x * d.x + d.y) * x + d.z) * x + 1.0), vec3<f32>(0.0), vec3<f32>(1.0));
    let y = clamp(water_grade.g[7].xyz * c.x + water_grade.g[8].xyz * c.y + water_grade.g[9].xyz * c.z, vec3<f32>(0.0), vec3<f32>(1.0));
    let t = textureSampleLevel(water_grade_lut, sky_sampler, sqrt(y) * 0.96875 + 0.015625, 0.0).rgb;
    rgb = t * t;
    let l = dot(rgb, luma);
    let grey = water_grade.g[13];
    rgb = clamp(mix(rgb, vec3<f32>(l), grey.x * smoothstep(grey.y, grey.z, l) * shade.z), vec3<f32>(0.0), vec3<f32>(1.0));
    rgb = select(rgb * 4.5, pow(max(rgb, vec3<f32>(0.018)), vec3<f32>(0.45)) * 1.099 - 0.099, rgb >= vec3<f32>(0.018));
    if water_grade.mode.x > 1.5 {
        rgb = select(rgb / 12.92, pow((max(rgb, vec3<f32>(0.04045)) + 0.055) / 1.055, vec3<f32>(2.4)), rgb > vec3<f32>(0.04045));
    }
    return mix(color, rgb, clamp(own, 0.0, 1.0));
}

fn jka_surface_fog(color: vec3<f32>, world: vec3<f32>) -> vec3<f32> {
    let mode = surface.fog.x;
    if mode < 0.5 { return color; }
    let delta = world - camera.position;
    let depth = max(surface.fog_color.w, 1e-4);
    var amount = 0.0;
    if mode < 1.5 {
        let forward = normalize((camera.inverse_view * vec4<f32>(0.0, 0.0, -1.0, 0.0)).xyz);
        let scaled = max(dot(delta, forward), 0.0) / depth * surface.fog.y;
        amount = 1.0 - exp(-5.5412635 * scaled * scaled);
    } else {
        amount = 1.0 - exp(-length(delta) / depth * surface.fog.y * 0.26);
    }
    return mix(color, surface.fog_color.rgb, clamp(amount, 0.0, 1.0));
}
