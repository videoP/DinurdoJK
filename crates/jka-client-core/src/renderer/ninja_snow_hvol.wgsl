// Snow level Stage 2 HVOL instance for the shared ninja_hvol.wgsl stage:
// NinjaLive_Large_FluidSim's Heterogeneous Volume (HVolumeRender, tertiary
// material MI_HVOL_SIM_trail4_gray, private ninja_snow_trail_sample), on the
// 50 m velocity-density export. Renderer axes: X, Y up, Z.
// NiagaraEmitterExtents (5000, 5000, 1000) cm: ExtentsXYZ 50 m, HVolumeExtentsZ 10 m.
// Sand level (MI_HVOL_SIM_trail4): 20 m tall, 205 voxels.
const HV_EXTENT_CM: vec3<f32> = vec3<f32>(5000.0, SNOW_HVOL_EXTENT_Y_CM, 5000.0);
const HV_HALF_EXTENT: vec3<f32> = HV_EXTENT_CM / (2.0 * NINJA_CM_PER_MAP_UNIT);
// HVolumeResolution 512 on the longest axis (Fog_Mist's 3200 x 1500 cm gave 512 x 240).
const HV_RESOLUTION: vec3<f32> = vec3<f32>(512.0, SNOW_HVOL_RESOLUTION_Y, 512.0);
// The material has zero support outside this band at VD.B = 1: |z| <= Extrude
// .005 / ratio + ExtrudeSoften .03 / ratio / 2 about the plane, which sits
// HeightMapOffset .12 + AddHeightMap (0..1) * .05 - .1 above the ground.
// Sand's values give the same band: (.1 - .09 - .05) and (.1 + .025 - .09 + .05) * 2000.
const HV_SUPPORT_LOW_CM: f32 = (0.12 - 0.1 - 0.1) * 1000.0;
const HV_SUPPORT_HIGH_CM: f32 = (0.12 + 0.05 - 0.1 + 0.1) * 1000.0;

fn hv_box_centre() -> vec3<f32> { return ninja_snow.trail.xyz; }
// @djk-include effects/volume.wgsl#hv_box_axes
fn hv_box_half_extent() -> vec3<f32> { return HV_HALF_EXTENT; }
fn hv_box_resolution() -> vec3<f32> { return HV_RESOLUTION; }
// @djk-include effects/volume.wgsl#hv_max_steps
// @djk-include effects/volume.wgsl#hv_max_distance

fn snow_in_band(world_y: f32, ground: vec2<f32>, pad: f32) -> bool {
    let above = world_y - ground.x;
    return ground.y > 0.5
        && above >= HV_SUPPORT_LOW_CM / NINJA_CM_PER_MAP_UNIT - pad
        && above <= HV_SUPPORT_HIGH_CM / NINJA_CM_PER_MAP_UNIT + pad;
}

// Columns have identical XZ on this axis-aligned box. Keep the original cell
// centres, trilinear padding and zero writes outside the support band.
@compute @workgroup_size(8, 8, 1)
fn hv_build_lighting_cache(@builtin(global_invocation_id) gid: vec3<u32>) {
    let size = textureDimensions(hv_cache_write);
    if (any(gid.xy >= size.xz)) { return; }
    let uv = (vec2<f32>(gid.xy) + 0.5) / vec2<f32>(size.xz);
    let ground = ninja_snow_ground(hv_from_uvw(vec3<f32>(uv.x, 0.5, uv.y)));
    let pad = 2.0 * HV_HALF_EXTENT.y / f32(size.y);
    for (var y = 0u; y < size.y; y++) {
        let world = hv_from_uvw(vec3<f32>(uv.x, (f32(y) + 0.5) / f32(size.y), uv.y));
        var light = vec3<f32>(0.0);
        if (snow_in_band(world.y, ground, pad)) {
            light = hv_cache_light(world);
        }
        textureStore(hv_cache_write, vec3<u32>(gid.x, y, gid.y), vec4<f32>(light, 0.0));
    }
}

// Mip 3 stores the min/max of every covered height in an 8x8 block
// plus a three-texel border. A radius of two leaves a texel for filtering.
fn hv_empty_run(first: vec3<f32>, delta: vec3<f32>) -> bool {
    let size = textureDimensions(ninja_snow_height, 3);
    let centre = first.xz + 0.5 * delta.xz;
    let span = ninja_snow.height_grid.z;
    if (any(abs(delta.xz) * vec2<f32>(size) > vec2<f32>(0.5 * span))) { return false; }
    let uv = (centre - ninja_snow.height_grid.xy) / span;
    let block = vec2<i32>(clamp(uv, vec2<f32>(0.0), vec2<f32>(1.0)) * vec2<f32>(size));
    let bounds = textureLoad(ninja_snow_height, min(block, vec2<i32>(size) - 1), 3).xy;
    let last_y = first.y + delta.y;
    // Allow for rounding in the weighted height and in the jittered hit position.
    return bounds.x > bounds.y
        || max(first.y, last_y) < bounds.x + HV_SUPPORT_LOW_CM / NINJA_CM_PER_MAP_UNIT - 0.25
        || min(first.y, last_y) > bounds.y + HV_SUPPORT_HIGH_CM / NINJA_CM_PER_MAP_UNIT + 0.25;
}

fn hv_march_sample(world: vec3<f32>, eye: vec3<f32>, ray_dx: vec3<f32>, ray_dy: vec3<f32>) -> HvSample {
    let ground = ninja_snow_ground(world);
    if (!snow_in_band(world.y, ground, 0.0)) {
        return HvSample();
    }
    let s = ninja_snow_trail_sample(
        ninja_snow_ue_cm(world),
        ninja_snow_ue_cm(ninja_snow.trail.xyz),
        ground.x * NINJA_CM_PER_MAP_UNIT,
        ninja_snow_ue_cm(ray_dx),
        ninja_snow_ue_cm(ray_dy),
        ninja_snow.time_sky.x,
        ninja_snow.time_sky.yzw,
        ninja_snow.wind_trail,
    );
    // HeterogeneousVolumesLiveShadingUtils.ush SampleExtinction / SampleEmissive
    // clamps, SampleAlbedo saturate.
    return HvSample(
        clamp(s.extinction, vec3<f32>(0.0), vec3<f32>(65000.0)),
        ninja_snow_cloud_tint(clamp(s.emission, vec3<f32>(0.0), vec3<f32>(65000.0))),
        ninja_snow_cloud_tint(clamp(s.albedo, vec3<f32>(0.0), vec3<f32>(1.0))),
    );
}
