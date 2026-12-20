// Snow level Stage 2 HVOL instance for the shared ninja_hvol.wgsl stage:
// NinjaLive_Large_FluidSim's Heterogeneous Volume (HVolumeRender, tertiary
// material MI_HVOL_SIM_trail4_gray, private ninja_snow_trail_sample), on the
// 50 m velocity-density export. Renderer axes: X, Y up, Z.
// NiagaraEmitterExtents (5000, 5000, 1000) cm: ExtentsXYZ 50 m, HVolumeExtentsZ 10 m.
const HV_EXTENT_CM: vec3<f32> = vec3<f32>(5000.0, 1000.0, 5000.0);
const HV_HALF_EXTENT: vec3<f32> = HV_EXTENT_CM / (2.0 * NINJA_CM_PER_MAP_UNIT);
// HVolumeResolution 512 on the longest axis (Fog_Mist's 3200 x 1500 cm gave 512 x 240).
const HV_RESOLUTION: vec3<f32> = vec3<f32>(512.0, 102.0, 512.0);
// The material has zero support outside this band at VD.B = 1: |z| <= Extrude
// .005 / ratio + ExtrudeSoften .03 / ratio / 2 about the plane, which sits
// HeightMapOffset .12 + AddHeightMap (0..1) * .05 - .1 above the ground.
const HV_SUPPORT_LOW_CM: f32 = (0.12 - 0.1 - 0.1) * 1000.0;
const HV_SUPPORT_HIGH_CM: f32 = (0.12 + 0.05 - 0.1 + 0.1) * 1000.0;

fn hv_box_centre() -> vec3<f32> { return ninja_snow.trail.xyz; }
// @djk-include effects/volume.wgsl#hv_box_axes
fn hv_box_half_extent() -> vec3<f32> { return HV_HALF_EXTENT; }
fn hv_box_resolution() -> vec3<f32> { return HV_RESOLUTION; }
// @djk-include effects/volume.wgsl#hv_max_steps
// @djk-include effects/volume.wgsl#hv_max_distance

fn hv_support(world: vec3<f32>, pad: f32) -> bool {
    if (ninja_snow.trail.w < 0.5) {
        return false;
    }
    let ground = ninja_snow_ground(world);
    let above = world.y - ground.x;
    return ground.y > 0.5
        && above >= HV_SUPPORT_LOW_CM / NINJA_CM_PER_MAP_UNIT - pad
        && above <= HV_SUPPORT_HIGH_CM / NINJA_CM_PER_MAP_UNIT + pad;
}

fn hv_sample(world: vec3<f32>, eye: vec3<f32>, ray_dx: vec3<f32>, ray_dy: vec3<f32>) -> HvSample {
    let ground = ninja_snow_ground(world);
    let s = ninja_snow_trail_sample(
        ninja_snow_ue_cm(world),
        ninja_snow_ue_cm(ninja_snow.trail.xyz),
        ground.x * NINJA_CM_PER_MAP_UNIT,
        ninja_snow_ue_cm(ray_dx),
        ninja_snow_ue_cm(ray_dy),
        ninja_snow.time_sky.x,
        ninja_snow.time_sky.yzw,
        ninja_snow.wind_trail.xy,
    );
    // HeterogeneousVolumesLiveShadingUtils.ush SampleExtinction / SampleEmissive
    // clamps, SampleAlbedo saturate.
    return HvSample(
        clamp(s.extinction, vec3<f32>(0.0), vec3<f32>(65000.0)),
        ninja_snow_cloud_tint(clamp(s.emission, vec3<f32>(0.0), vec3<f32>(65000.0))),
        ninja_snow_cloud_tint(clamp(s.albedo, vec3<f32>(0.0), vec3<f32>(1.0))),
    );
}
