// r_lavaPromotion LavaSteam instance for the shared ninja_hvol.wgsl stage: the private
// MI_FVOL_PASSIVE_BOX_LavaSteam port (lava_steam_wgsl) evaluated per promoted lava sheet.
// The marched box is the axis-aligned union of this frame's visible bodies' steam, cut at
// their highest ceiling (renderer axes).
const NINJA_LAVA_STEAM_MAX_BOXES: u32 = 16u;
// Host exposure mask (not UE): density fades out over this many map units below the first
// obstruction above each mask cell (exposure.rs CEILING_FADE).
const NINJA_LAVA_STEAM_CEILING_FADE: f32 = 16.0;
// Steam kept below the authored plane (exposure.rs STEAM_FLOOR): the WPO troughs, faded
// over its lower CEILING_FADE. Solid cells read as a ceiling below this floor (no steam).
const NINJA_LAVA_STEAM_FLOOR: f32 = 32.0;

struct NinjaLavaSteamBox {
    centre_cm: vec4<f32>, // UE world cm
    size_cm: vec4<f32>,
    // Host lighting: the map's light grid over the body (ambient + directed, 0..1).
    light: vec4<f32>,
    mask: vec4<f32>,      // exposure grid origin x, z, cell (map units), plane height
    mask_dims: vec4<f32>, // grid cells x, z, first cell in ninja_lava_steam_mask
};
struct NinjaLavaSteamUniform {
    centre_time: vec4<f32>, // union centre (map units, renderer axes), material Time
    half_count: vec4<f32>,  // union half extent (map units), box count
    resolution: vec4<f32>,  // voxel counts along renderer X/Y/Z
    boxes: array<NinjaLavaSteamBox, 16>,
};
@group(1) @binding(0) var<uniform> ninja_lava_steam_params: NinjaLavaSteamUniform;
@group(1) @binding(1) var ninja_lava_steam_vd: texture_2d<f32>;
@group(1) @binding(2) var ninja_lava_steam_noise: texture_3d<f32>;
@group(1) @binding(3) var ninja_lava_steam_wrap: sampler;
// Per cell: air above the plane in map units, negative where the BSP proves solid.
@group(1) @binding(4) var<storage, read> ninja_lava_steam_mask: array<f32>;

fn ninja_lava_steam_cell(b: NinjaLavaSteamBox, cell: vec2<i32>) -> f32 {
    let dims = vec2<i32>(b.mask_dims.xy);
    let c = clamp(cell, vec2<i32>(0), dims - vec2<i32>(1));
    let v = ninja_lava_steam_mask[u32(b.mask_dims.z) + u32(c.y * dims.x + c.x)];
    return select(v, -NINJA_LAVA_STEAM_FLOOR - NINJA_LAVA_STEAM_CEILING_FADE, v < 0.0);
}

// Bilinear ceiling (map units above the plane) at a renderer-space point.
fn ninja_lava_steam_ceiling(b: NinjaLavaSteamBox, world: vec3<f32>) -> f32 {
    let g = (world.xz - b.mask.xy) / b.mask.z - vec2<f32>(0.5);
    let base = floor(g);
    let f = g - base;
    let i = vec2<i32>(base);
    let c00 = ninja_lava_steam_cell(b, i);
    let c10 = ninja_lava_steam_cell(b, i + vec2<i32>(1, 0));
    let c01 = ninja_lava_steam_cell(b, i + vec2<i32>(0, 1));
    let c11 = ninja_lava_steam_cell(b, i + vec2<i32>(1, 1));
    return mix(mix(c00, c10, f.x), mix(c01, c11, f.x), f.y);
}

// 1 between the floor and the ceiling, 0 at and above the ceiling and below the floor.
fn ninja_lava_steam_cut(b: NinjaLavaSteamBox, world: vec3<f32>) -> f32 {
    let ceiling = ninja_lava_steam_ceiling(b, world);
    let h = world.y - b.mask.w;
    return (1.0 - smoothstep(ceiling - NINJA_LAVA_STEAM_CEILING_FADE, ceiling, h))
        * smoothstep(-NINJA_LAVA_STEAM_FLOOR, -NINJA_LAVA_STEAM_FLOOR + NINJA_LAVA_STEAM_CEILING_FADE, h);
}

fn hv_box_centre() -> vec3<f32> { return ninja_lava_steam_params.centre_time.xyz; }
// @djk-include effects/volume.wgsl#hv_box_axes
fn hv_box_half_extent() -> vec3<f32> { return ninja_lava_steam_params.half_count.xyz; }
fn hv_box_resolution() -> vec3<f32> { return ninja_lava_steam_params.resolution.xyz; }
// Same march budget and trace distance as the other HVOL instances.
// @djk-include effects/volume.wgsl#hv_max_steps
// @djk-include effects/volume.wgsl#hv_max_distance

fn ninja_lava_steam_ue_cm(render: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(render.x, -render.z, render.y) * HV_CM_PER_MAP_UNIT;
}

fn ninja_lava_steam_count() -> u32 {
    return min(u32(ninja_lava_steam_params.half_count.w), NINJA_LAVA_STEAM_MAX_BOXES);
}

fn hv_support(world: vec3<f32>, pad: f32) -> bool {
    let w = ninja_lava_steam_ue_cm(world);
    let pad_cm = pad * HV_CM_PER_MAP_UNIT;
    for (var i = 0u; i < ninja_lava_steam_count(); i = i + 1u) {
        let b = ninja_lava_steam_params.boxes[i];
        if (all(abs(w - b.centre_cm.xyz) <= 0.5 * b.size_cm.xyz + vec3<f32>(pad_cm))
            && world.y - b.mask.w <= ninja_lava_steam_ceiling(b, world) + pad
            && world.y - b.mask.w >= -NINJA_LAVA_STEAM_FLOOR - pad) {
            return true;
        }
    }
    return false;
}

// HvSample coefficients are per centimetre; the material's extinction is per metre.
fn hv_sample(world: vec3<f32>, eye: vec3<f32>, ray_dx: vec3<f32>, ray_dy: vec3<f32>) -> HvSample {
    let w = ninja_lava_steam_ue_cm(world);
    let e = ninja_lava_steam_ue_cm(eye);
    let time = ninja_lava_steam_params.centre_time.w;
    var extinction = 0.0;
    var emission = vec3<f32>(0.0);
    var albedo = vec3<f32>(0.0);
    for (var i = 0u; i < ninja_lava_steam_count(); i = i + 1u) {
        let b = ninja_lava_steam_params.boxes[i];
        let s = ninja_lava_steam(w, b.centre_cm.xyz, b.size_cm.xyz, e, time);
        let per_cm = s.extinction * 0.01 * ninja_lava_steam_cut(b, world);
        extinction += per_cm;
        // In-scattered map light: radiance albedo * light per unit optical depth.
        emission += s.albedo * b.light.rgb * per_cm;
        albedo += s.albedo * per_cm;
    }
    if (extinction > 0.0) {
        albedo /= extinction;
    }
    return HvSample(vec3<f32>(extinction), emission, albedo);
}

// Host light for the shared ninja_hvol stage: the scene sun.
fn ninja_host_sun() -> vec4<f32> { return settings.sun_color_intensity; }
