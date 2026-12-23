// Fluid Ninja Live Snow level instance of the UE 5.6 volumetric fog port
// (ninja_fog_volume.wgsl stage, group 1). Two media share the volume:
//  * VolumetricFog.usf MaterialSetupCS: the level ExponentialHeightFog
//    (FogDensity .01 / falloff .12, second fog .043 / 1.0 / +1000 cm).
//  * The FVOL 200m passive snowdust: SurfaceAlignedVolumes emitter
//    VolumetricRender_0, one engine Cube at the owner, voxelized over the
//    emitter's 200 m box with MI_FVOL_PASSIVE_Blizzard (private material).
// The Stage 2 sim's HVOL (MI_HVOL_SIM_trail4_gray, ninja_snow_hvol.wgsl) is a
// separate ninja_hvol stage on the same group 1.
// The Sand level uses its own values: SNOW_* and NINJA_* level constants are
// prepended by the host (level_constants_wgsl).
// World units are JKA map units; world +Y is UE +Z, UE (X, Y) = (x, -z).

struct NinjaFogSample {
    extinction: f32,
    albedo: vec3<f32>,
    emission: vec3<f32>,
};

struct NinjaSnowDustSample {
    extinction: f32,
    albedo: vec3<f32>,
    emission: vec3<f32>,
};

struct NinjaSnowTrailSample {
    extinction: vec3<f32>,
    emission: vec3<f32>,
    albedo: vec3<f32>,
};

struct NinjaSnowVolume {
    component: vec4<f32>,   // emitter owner position, drift enabled
    height_grid: vec4<f32>, // RenderTargetDI origin XZ and span (map units)
    time_sky: vec4<f32>,    // material Time (s), SKY_DISTANT_LUM (host sky mean)
    fog_first: vec4<f32>,   // density per unit, falloff per unit, height, medium enabled
    fog_second: vec4<f32>,  // density per unit, falloff per unit, height, 0
    trail: vec4<f32>,       // HVOL box centre (sim window, followed body height), enabled
    cloud_tint: vec4<f32>,  // r_snowCloudColor (linear RGB) or the r_sandCloudColor gain, 1
    light_sun: vec4<f32>,   // shared snow sun: linear colour, host intensity
    light_ambient: vec4<f32>, // shared snow sky hue (peak 1) for the host ambient, 1
    wind_pan: vec4<f32>,    // weather-wind noise offsets: FVOL density xy, FVOL noise zw
    wind_trail: vec4<f32>,  // weather-wind HVOL noise offset xy, Sand noise flow phase zw
};

@group(1) @binding(0) var<uniform> ninja_snow: NinjaSnowVolume;
@group(1) @binding(1) var ninja_snow_density: texture_2d<f32>;
@group(1) @binding(2) var ninja_snow_height: texture_2d<f32>;
@group(1) @binding(3) var ninja_snow_noise: texture_3d<f32>;
@group(1) @binding(4) var ninja_snow_wrap: sampler;
@group(1) @binding(5) var ninja_snow_vd: texture_2d<f32>;
@group(1) @binding(6) var ninja_snow_add_height: texture_2d<f32>;
@group(1) @binding(7) var ninja_snow_clamp: sampler;

const NINJA_CM_PER_MAP_UNIT: f32 = 2.54;
const NINJA_SNOW_EXTENTS_UNITS: f32 = 20000.0 / 2.54;

// Host light: the shared snow sun and sky (the same light as the snow ground
// and flakes) instead of the scene sun and white ambient.
fn ninja_host_sun() -> vec4<f32> { return ninja_snow.light_sun; }
fn ninja_host_ambient() -> vec3<f32> { return ninja_snow.light_ambient.rgb; }

// Host override (r_snowCloudColor): the snowdust and swirl colour terms keep
// their luminance and take the chosen colour instead of the authored hue.
// Sand (r_sandCloudColor) keeps the authored hues and scales them.
fn ninja_snow_cloud_tint(rgb: vec3<f32>) -> vec3<f32> {
    if (SNOW_CLOUD_KEEPS_HUE) { return rgb * ninja_snow.cloud_tint.rgb; }
    return dot(rgb, vec3<f32>(0.2126, 0.7152, 0.0722)) * ninja_snow.cloud_tint.rgb;
}

fn ninja_snow_ue_cm(world: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(world.x, -world.z, world.y) * NINJA_CM_PER_MAP_UNIT;
}

// The RenderTargetDI read bilinearly. Texels hold the ground height and a
// placement coverage (host adapter: 0 where the selected source has none).
fn ninja_snow_ground(world: vec3<f32>) -> vec2<f32> {
    let size = vec2<i32>(textureDimensions(ninja_snow_height));
    let uv = (world.xz - ninja_snow.height_grid.xy) / ninja_snow.height_grid.z;
    let texel = uv * vec2<f32>(size) - 0.5;
    let base = vec2<i32>(floor(texel));
    let f = texel - floor(texel);
    var weighted_height = 0.0;
    var coverage = 0.0;
    for (var corner = 0; corner < 4; corner = corner + 1) {
        let offset = vec2<i32>(corner & 1, corner >> 1);
        let tap = textureLoad(ninja_snow_height, clamp(base + offset, vec2<i32>(0), size - 1), 0);
        let w = select(1.0 - f.x, f.x, offset.x == 1) * select(1.0 - f.y, f.y, offset.y == 1);
        coverage += w * tap.y;
        weighted_height += w * tap.y * tap.x;
    }
    if (coverage < 0.5) {
        return vec2<f32>(0.0, 0.0);
    }
    return vec2<f32>(weighted_height / coverage, 1.0);
}

// MaterialSetupCS: GlobalDensity * MatchHeightFogFactor .5 * extinction
// scale 1, VolumetricFogAlbedo (white on Snow), emissive 0; per map unit.
fn ninja_volume_medium(world: vec3<f32>) -> vec4<f32> {
    if (ninja_snow.fog_first.w < 0.5) {
        return vec4<f32>(0.0);
    }
    let exposure = weather_air_exposure(world);
    if (exposure <= 0.0) {
        return vec4<f32>(0.0);
    }
    let first = ninja_snow.fog_first.x * exp2(-ninja_snow.fog_first.y * (world.y - ninja_snow.fog_first.z));
    let second = ninja_snow.fog_second.x * exp2(-ninja_snow.fog_second.y * (world.y - ninja_snow.fog_second.z));
    let extinction = max((first + second) * 0.5, 0.0) * exposure;
    return vec4<f32>(SNOW_FOG_ALBEDO * extinction, extinction);
}

fn ninja_fog_sample(
    world: vec3<f32>, eye: vec3<f32>, sun_direction: vec3<f32>, ddx: vec3<f32>, ddy: vec3<f32>,
) -> NinjaFogSample {
    let none = NinjaFogSample(0.0, vec3<f32>(0.0), vec3<f32>(0.0));
    if (ninja_snow.component.w < 0.5) {
        return none;
    }
    // Voxelization covers the emitter's box only.
    let local = world - ninja_snow.component.xyz;
    if (any(abs(local) > vec3<f32>(0.5 * NINJA_SNOW_EXTENTS_UNITS))) {
        return none;
    }
    let ground = ninja_snow_ground(world);
    if (ground.y < 0.5) {
        return none;
    }
    let s = ninja_snow_dust_sample(
        ninja_snow_ue_cm(world),
        ninja_snow_ue_cm(ninja_snow.component.xyz),
        ground.x * NINJA_CM_PER_MAP_UNIT,
        ninja_snow_ue_cm(ddx),
        ninja_snow_ue_cm(ddy),
        ninja_snow.time_sky.x,
        ninja_snow.time_sky.yzw,
        ninja_snow.wind_pan,
    );
    // VolumetricFogVoxelization.usf SampleExtinctionCoefficients / SampleAlbedo
    // / SampleEmissive clamps.
    return NinjaFogSample(
        clamp(s.extinction, 0.0, 65000.0),
        ninja_snow_cloud_tint(clamp(s.albedo, vec3<f32>(0.0), vec3<f32>(1.0))),
        ninja_snow_cloud_tint(clamp(s.emission, vec3<f32>(0.0), vec3<f32>(65000.0))),
    );
}
