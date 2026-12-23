const FROXEL_X: u32 = 80u;
const FROXEL_Y: u32 = 45u;
const FROXEL_Z: u32 = 48u;
const FROXEL_NEAR: f32 = 4.0;
const FROXEL_FAR: f32 = 16384.0;
const CLUSTER_X: u32 = 16u;
const CLUSTER_Y: u32 = 9u;
const CLUSTER_Z: u32 = 24u;
const CLUSTER_NEAR: f32 = 1.0;
const CLUSTER_FAR: f32 = 65536.0;
const LOCAL_SHADOW_NEAR: f32 = 4.0;
const JKA_TO_GODOT_METERS: f32 = 1.0 / 64.0;
// Height above the eye over which precipitation haze thins by 1/e on rays that
// reach the sky. About the top of the simulated rain volume. Same as post.wgsl.
const PRECIPITATION_HAZE_HEIGHT: f32 = 1200.0;

struct LocalFogVolume {
    mins: vec4<f32>,
    maxs: vec4<f32>,
    color_depth: vec4<f32>, // linear RGB and depthForOpaque
};

struct FroxelSettings {
    inv_view_proj: mat4x4<f32>,
    camera_pos_time: vec4<f32>,
    sun_direction_enabled: vec4<f32>,
    sun_color_intensity: vec4<f32>,
    fog_params: vec4<f32>,
    fog_color_anisotropy: vec4<f32>,
    rain_params: vec4<f32>, // x rain enabled, y intensity, z rain haze, w snow cloud density
    rain_occlusion: vec4<f32>,
    rain_wind: vec4<f32>, // base weather wind X/Z JKA/s, z precipitation air light (1 = daylight), w reserved
    shadow_view_proj: array<mat4x4<f32>, 4>,
    split_depths: vec4<f32>,
    shadow_params: vec4<f32>,
    grid: vec4<u32>,
    local_fog_count: vec4<u32>,
    local_fogs: array<LocalFogVolume, 16>,
    sky_min: vec4<f32>, // open-sky volume: corner, cell side (0 = fog everywhere)
    sky_inv_size: vec4<f32>,
};

// @djk-include lighting/light_interface.wgsl#PointLight

// @djk-include lighting/light_interface.wgsl#ClusterRecord

struct LightingSettings {
    values: vec4<u32>, // enabled, light count, viewport width, viewport height
    local_shadows: vec4<u32>, // enabled, shadowed count, cubemap size, reserved
    feature_flags: vec4<u32>, // area lights, voxel/probe GI, reserved, reserved
    map_ambient: vec4<f32>, // source-.map q3map2 ambient RGB; unused by compute/fog consumers
    map_minlight: vec4<f32>, // source-.map q3map2 minlight RGB; unused by compute/fog consumers
};

@group(0) @binding(0) var<uniform> settings: FroxelSettings;
@group(0) @binding(1) var<storage, read_write> integrated_fog: array<vec4<f32>>;
@group(0) @binding(2) var shadow_texture: texture_depth_2d_array;
@group(0) @binding(3) var<storage, read> dynamic_lights: array<PointLight>;
@group(0) @binding(4) var<storage, read> light_clusters: array<ClusterRecord>;
@group(0) @binding(5) var<uniform> lighting_settings: LightingSettings;
@group(0) @binding(6) var local_shadow_texture: texture_depth_cube_array;
@group(0) @binding(7) var local_shadow_sampler: sampler_comparison;
@group(0) @binding(8) var rain_occlusion_height: texture_2d<f32>;
@group(0) @binding(9) var wind_noise: texture_2d<f32>;
@group(0) @binding(10) var wind_noise_sampler: sampler;
@group(0) @binding(11) var sky_admission_texture: texture_depth_2d_array;
@group(0) @binding(12) var open_sky: texture_3d<f32>;
@group(0) @binding(13) var open_sky_sampler: sampler;

// @djk-include post/depth_reconstruction.wgsl#world_ray

fn slice_edge(slice_plus_one: u32) -> f32 {
    let z = f32(slice_plus_one) / f32(FROXEL_Z);
    return FROXEL_NEAR * pow(FROXEL_FAR / FROXEL_NEAR, z);
}

fn phase_henyey_greenstein(cos_theta: f32, g: f32) -> f32 {
    let g2 = g * g;
    let denominator = pow(max(1.0 + g2 - 2.0 * g * cos_theta, 1e-4), 1.5);
    return (1.0 - g2) / denominator;
}

fn shadow_visibility(world: vec3<f32>, camera_depth: f32) -> f32 {
    if (settings.shadow_params.z < 0.5) {
        return 1.0;
    }
    var cascade = 0u;
    if (camera_depth > settings.split_depths.x) { cascade = 1u; }
    if (camera_depth > settings.split_depths.y) { cascade = 2u; }
    if (camera_depth > settings.split_depths.z) {
        if (settings.shadow_params.w < 0.5) { return 1.0; }
        cascade = 3u;
    }
    if (camera_depth > settings.split_depths[cascade]) { return 1.0; }
    let clip = settings.shadow_view_proj[cascade] * vec4<f32>(world, 1.0);
    if (clip.w <= 0.0) {
        return 1.0;
    }
    let ndc = clip.xyz / clip.w;
    let uv = vec2<f32>(ndc.x * 0.5 + 0.5, -ndc.y * 0.5 + 0.5);
    if (
        uv.x <= 0.0 || uv.x >= 1.0 || uv.y <= 0.0 || uv.y >= 1.0
        || ndc.z <= 0.0 || ndc.z >= 1.0
    ) {
        return 1.0;
    }
    let map_size = max(i32(settings.shadow_params.x), 1);
    let pixel = vec2<i32>(
        clamp(i32(uv.x * f32(map_size)), 0, map_size - 1),
        clamp(i32(uv.y * f32(map_size)), 0, map_size - 1)
    );
    var stored_depth = textureLoad(shadow_texture, pixel, i32(cascade), 0);
    if settings.shadow_params.w > 0.5 && textureNumLayers(shadow_texture) >= 9u { stored_depth = max(stored_depth,textureLoad(shadow_texture,pixel,i32(cascade)+5i,0)); }
    if (settings.grid.w > 0u) {
        let sky_depth = textureLoad(sky_admission_texture, pixel, i32(cascade), 0);
        let reverse_z = settings.shadow_params.w > 0.5;
        let clear_depth = select(1.0, 0.0, reverse_z);
        if (abs(sky_depth - clear_depth) < 0.000001) {
            return 0.0;
        }
        let receiver_depth = 0.5 + atan(ndc.z) / 3.14159265358979323846;
        let epsilon = 0.0005;
        let admitted = select(
            sky_depth <= receiver_depth + epsilon,
            sky_depth >= receiver_depth - epsilon,
            reverse_z
        );
        if (!admitted) {
            return 0.0;
        }
    }
    if (settings.shadow_params.w > 0.5) {
        return select(0.18, 1.0, ndc.z >= stored_depth);
    }
    return select(0.18, 1.0, ndc.z - settings.shadow_params.y <= stored_depth);
}

fn cluster_for_froxel(gid: vec3<u32>, camera_depth: f32) -> ClusterRecord {
    let tile_x = min(gid.x * CLUSTER_X / FROXEL_X, CLUSTER_X - 1u);
    let tile_y = min(gid.y * CLUSTER_Y / FROXEL_Y, CLUSTER_Y - 1u);
    let depth = max(camera_depth, CLUSTER_NEAR);
    let z_fraction = clamp(
        log(depth / CLUSTER_NEAR) / log(CLUSTER_FAR / CLUSTER_NEAR),
        0.0,
        0.999999
    );
    let slice = min(u32(z_fraction * f32(CLUSTER_Z)), CLUSTER_Z - 1u);
    let index = slice * CLUSTER_X * CLUSTER_Y + tile_y * CLUSTER_X + tile_x;
    return light_clusters[index];
}

fn local_shadow_visibility(light: PointLight, world: vec3<f32>) -> f32 {
    if (lighting_settings.local_shadows.x == 0u || light.shadow.x < 0.5) {
        return 1.0;
    }
    let from_light = world - light.position_radius.xyz;
    let radial_distance = length(from_light);
    let far_plane = max(light.position_radius.w, LOCAL_SHADOW_NEAR + 1.0);
    if (radial_distance <= LOCAL_SHADOW_NEAR || radial_distance >= far_plane) {
        return 1.0;
    }
    let abs_delta = abs(from_light);
    let major_distance = max(max(abs_delta.x, abs_delta.y), abs_delta.z);
    if (major_distance <= LOCAL_SHADOW_NEAR) {
        return 1.0;
    }
    let depth_ref = far_plane / (far_plane - LOCAL_SHADOW_NEAR)
        - (far_plane * LOCAL_SHADOW_NEAR)
            / ((far_plane - LOCAL_SHADOW_NEAR) * major_distance);
    let shadow_index = u32(light.shadow.x - 1.0);
    // A single comparison tap is intentional here. The integrated froxel volume
    // naturally softens the result, and avoiding 4-9 taps per local light keeps
    // volumetric lamps inexpensive enough for the FPS-first renderer.
    return textureSampleCompareLevel(
        local_shadow_texture,
        local_shadow_sampler,
        normalize(from_light),
        shadow_index,
        depth_ref - 0.0018
    );
}

fn local_light_attenuation(light: PointLight, distance_to_light: f32) -> f32 {
    let radius = max(light.position_radius.w, 1.0);
    if (light.shadow.y < 0.0) {
        // UE DynamicLightingCommon.ush, RadialAttenuation.
        let ratio = distance_to_light / radius;
        return pow(max(1.0 - ratio * ratio, 0.0), -light.shadow.y);
    }
    let edge = max(1.0 - distance_to_light / radius, 0.0);
    if (light.shadow.y > 1.5) {
        let safe_distance = max(distance_to_light, 16.0);
        let reference_distance = max(radius * 0.25, 24.0);
        return min((reference_distance * reference_distance) / (safe_distance * safe_distance), 1.0)
            * edge;
    }
    if (light.shadow.y > 0.5) {
        return edge;
    }
    return edge * edge;
}

// @djk-include lighting/light_interface.wgsl#emitter_visibility

fn precipitation_exposure(world: vec3<f32>) -> f32 {
    if (settings.rain_params.x <= 0.5 && settings.rain_params.w <= 0.001) {
        return 0.0;
    }
    return weather_air_exposure(world);
}

// Ninja snow shares the roof texture even when legacy precipitation is disabled.
fn weather_air_exposure(world: vec3<f32>) -> f32 {
    if (settings.rain_occlusion.z <= 0.0 || settings.rain_occlusion.w <= 0.0) {
        return 1.0;
    }
    let dimensions_u = textureDimensions(rain_occlusion_height, 0);
    if (dimensions_u.x == 0u || dimensions_u.y == 0u) {
        return 1.0;
    }
    let dimensions = vec2<f32>(f32(dimensions_u.x), f32(dimensions_u.y));
    let uv = (world.xz - settings.rain_occlusion.xy) * settings.rain_occlusion.zw;
    if (any(uv <= vec2<f32>(0.0)) || any(uv >= vec2<f32>(1.0))) {
        return 1.0;
    }
    let pixel_f = uv * dimensions;
    let pixel = vec2<i32>(
        clamp(i32(pixel_f.x), 0, i32(dimensions_u.x) - 1),
        clamp(i32(pixel_f.y), 0, i32(dimensions_u.y) - 1)
    );
    let cover_y = textureLoad(rain_occlusion_height, pixel, 0).x;
    if (cover_y <= -1.0e19) {
        return 1.0;
    }
    // Match the rain/wetness shelter boundary, but classify the froxel's AIR
    // rather than the surface eventually hit by the view ray.
    let shelter = smoothstep(6.0, 30.0, cover_y - world.y);
    return 1.0 - shelter;
}

fn weather_wind_offset_jka(time: f32) -> vec2<f32> {
    return settings.rain_wind.xy * time;
}

fn rain_gust_strength(world: vec3<f32>) -> f32 {
    // The canonical GodotGrass noise field follows the stable base Weather
    // transport path; gust/veer affect rain motion without making noise jump.
    let root_m = world.xz * JKA_TO_GODOT_METERS;
    let advected_root = root_m
        - weather_wind_offset_jka(settings.camera_pos_time.w) * JKA_TO_GODOT_METERS;
    let strength_noise = textureSampleLevel(
        wind_noise,
        wind_noise_sampler,
        advected_root * 0.025,
        0.0
    ).x;
    var strength = mix(0.25, 1.0, strength_noise);
    return strength * strength;
}

// Share of a stretch of the ray that is open to the sky: snow and sand fog stay
// outdoors. Each step reads a mip as coarse as the air it stands for, so roof
// edges and doorways fade instead of drawing an outline.
fn open_air(ray: vec3<f32>, near: f32, far: f32) -> f32 {
    let cell = settings.sky_min.w;
    if (cell <= 0.0) {
        return 1.0;
    }
    let steps = u32(clamp(ceil((far - near) / cell), 1.0, 4.0));
    let part = (far - near) / f32(steps);
    // A froxel is about 0.03 of its distance across.
    let lod = log2(max(max(part, 0.03 * far) / cell, 1.0));
    var open = 0.0;
    for (var i = 0u; i < steps; i = i + 1u) {
        let world = settings.camera_pos_time.xyz + ray * (near + part * (f32(i) + 0.5));
        let uvw = (world - settings.sky_min.xyz) * settings.sky_inv_size.xyz;
        if (any(uvw.xz <= vec2<f32>(0.0)) || any(uvw.xz >= vec2<f32>(1.0))) {
            open += 1.0;
        } else {
            open += textureSampleLevel(open_sky, open_sky_sampler, uvw.xzy, lod).x;
        }
    }
    return open / f32(steps);
}

fn fog_wind_density(world: vec3<f32>) -> f32 {
    // Keep the mapper-authored/manual fog envelope fixed in world space. Wind
    // only advects a broad internal density field through it. This preserves
    // fog brush/global-fog placement while making volumetric fog share the same
    // atmospheric motion as precipitation and grass.
    let wind_speed = length(settings.rain_wind.xy);
    if (wind_speed <= 0.001) {
        return 1.0;
    }

    let root_m = world.xz * JKA_TO_GODOT_METERS;
    let advected_root = root_m
        - weather_wind_offset_jka(settings.camera_pos_time.w) * JKA_TO_GODOT_METERS;
    let broad_noise = textureSampleLevel(
        wind_noise,
        wind_noise_sampler,
        advected_root * 0.0125,
        0.0
    ).x;

    // Fade in gently from calm air and cap at +/-10% so authored JKA fog keeps
    // its intended average opacity/color instead of turning into rolling smoke.
    let wind_response = smoothstep(24.0, 180.0, wind_speed);
    let moving_density = mix(0.90, 1.10, broad_noise);
    return mix(1.0, moving_density, wind_response);
}

// Ray/axis-aligned BSP fog-brush overlap, in world-space JKA units.
// OpenJK R_LoadFogs obtains these limits from the six axial brush planes.
fn fog_ray_box(origin: vec3<f32>, ray: vec3<f32>, mins: vec3<f32>, maxs: vec3<f32>) -> vec2<f32> {
    var enter = 0.0;
    var leave = 1.0e30;
    for (var axis = 0u; axis < 3u; axis = axis + 1u) {
        let d = ray[axis];
        if (abs(d) < 1.0e-6) {
            if (origin[axis] < mins[axis] || origin[axis] > maxs[axis]) {
                return vec2<f32>(1.0, 0.0);
            }
        } else {
            let t0 = (mins[axis] - origin[axis]) / d;
            let t1 = (maxs[axis] - origin[axis]) / d;
            enter = max(enter, min(t0, t1));
            leave = min(leave, max(t0, t1));
        }
    }
    return vec2<f32>(enter, leave);
}

// The local fog is *only* integrated where the view ray passes through its
// brush. Evaluate the original Q3/JKA local fog lookup's sqrt-depth alpha
// cumulatively, so froxel slices compose into the same fog at every Z LOD.
// xyz = premultiplied local extinction/color, w = optical depth.
fn local_fog_segment(ray: vec3<f32>, near: f32, far: f32) -> vec4<f32> {
    if (settings.local_fog_count.x == 0u) { return vec4<f32>(0.0); }
    var result = vec4<f32>(0.0);
    let origin = settings.camera_pos_time.xyz;
    for (var index = 0u; index < min(settings.local_fog_count.x, 16u); index = index + 1u) {
        let fog = settings.local_fogs[index];
        let bounds = fog_ray_box(origin, ray, fog.mins.xyz, fog.maxs.xyz);
        if (bounds.y <= bounds.x || bounds.x >= far) { continue; }
        let start = max(bounds.x, 0.0);
        let left = clamp(near - start, 0.0, max(bounds.y - start, 0.0));
        let right = clamp(far - start, 0.0, max(bounds.y - start, 0.0));
        if (right <= left) { continue; }
        let depth = max(fog.color_depth.w, 1.0);
        let scale = max(settings.fog_params.y, 0.0);
        let a0 = clamp(sqrt(clamp(left / depth, 0.0, 1.0)) * scale, 0.0, 0.996);
        let a1 = clamp(sqrt(clamp(right / depth, 0.0, 1.0)) * scale, 0.0, 0.996);
        let tau = max(log(max(1.0 - a0, 0.004)) - log(max(1.0 - a1, 0.004)), 0.0);
        result += vec4<f32>(fog.color_depth.rgb * tau, tau);
    }
    return result;
}

fn rain_segment_extinction(
    world: vec3<f32>,
    midpoint_depth: f32,
    segment_length: f32,
    remaining_optical_depth: f32,
) -> f32 {
    if (settings.rain_params.x <= 0.5 || remaining_optical_depth <= 0.0) {
        return 0.0;
    }
    let intensity = clamp(settings.rain_params.y, 0.0, 1.0);
    let haze_strength = clamp(settings.rain_params.z, 0.0, 1.0);
    if (haze_strength <= 0.001) {
        return 0.0;
    }
    let heavy = smoothstep(0.72, 1.0, intensity);
    let haze_start = mix(768.0, 620.0, heavy);
    // Preserve the old distant-rain onset, but soften it across froxel slices so
    // the volume never reads as a hard shell around the camera.
    let distance_ramp = smoothstep(haze_start - 160.0, haze_start + 220.0, midpoint_depth);
    if (distance_ramp <= 0.001) {
        return 0.0;
    }
    let exposure = precipitation_exposure(world);
    if (exposure <= 0.001) {
        return 0.0;
    }
    let base_density = mix(0.000110, 0.000335, intensity)
        * mix(1.0, 1.34, heavy)
        * haze_strength;
    let gust = rain_gust_strength(world);
    // Deliberately subtle. The field moves at global wind speed and changes the
    // local optical density by roughly +/-18%, giving visible gusts without
    // turning the rain atmosphere into rolling smoke.
    let gust_density = mix(0.82, 1.18, gust);
    let raw = base_density * distance_ramp * exposure * gust_density * segment_length;
    return min(raw, remaining_optical_depth);
}

fn rain_max_optical_depth() -> f32 {
    if (settings.rain_params.x <= 0.5) {
        return 0.0;
    }
    let intensity = clamp(settings.rain_params.y, 0.0, 1.0);
    let haze_strength = clamp(settings.rain_params.z, 0.0, 1.0);
    let heavy = smoothstep(0.72, 1.0, intensity);
    // Preserve the previous haze's distance-independent maximum rather than
    // allowing a long outdoor sightline to become fully opaque.
    let maximum = clamp(
        mix(0.31, 0.74, intensity) * mix(1.0, 1.10, heavy) * haze_strength,
        0.0,
        0.94
    );
    return -log(max(1.0 - maximum, 1.0e-4));
}

fn snow_segment_extinction(
    world: vec3<f32>,
    midpoint_depth: f32,
    segment_length: f32,
    remaining_optical_depth: f32,
) -> f32 {
    let clouds = clamp(settings.rain_params.w, 0.0, 5.0);
    if (clouds <= 0.001 || remaining_optical_depth <= 0.0) {
        return 0.0;
    }
    // Snow's atmosphere is suspended bright ice/dust rather than a dark rain
    // curtain: it starts a little closer, rises softly, and scales sub-linearly
    // when maps stack several stock 1,000-flake clouds.
    let density_scale = sqrt(clouds);
    let distance_ramp = smoothstep(410.0, 760.0, midpoint_depth);
    if (distance_ramp <= 0.001) {
        return 0.0;
    }
    let exposure = precipitation_exposure(world);
    if (exposure <= 0.001) {
        return 0.0;
    }
    // The visible flake simulation already carries turbulent structure. Keep the
    // atmosphere smooth so snow-only haze adds no per-froxel noise-texture read.
    let base_density = 0.000145 * density_scale;
    let raw = base_density * distance_ramp * exposure * segment_length;
    return min(raw, remaining_optical_depth);
}

fn snow_max_optical_depth() -> f32 {
    let clouds = clamp(settings.rain_params.w, 0.0, 5.0);
    if (clouds <= 0.001) {
        return 0.0;
    }
    // Keep even stacked snow translucent. Bright scattering supplies the milky
    // whiteout feel without throwing away the whole distant scene.
    let maximum = clamp(0.40 + 0.105 * (clouds - 1.0), 0.0, 0.78);
    return -log(max(1.0 - maximum, 1.0e-4));
}

fn local_light_scattering(
    gid: vec3<u32>,
    world: vec3<f32>,
    camera_depth: f32,
    view_ray: vec3<f32>,
    fog_color: vec3<f32>,
    g: f32,
) -> vec3<f32> {
    if (lighting_settings.values.x == 0u || lighting_settings.values.y == 0u
        || (lighting_settings.feature_flags.x == 0u && (lighting_settings.feature_flags.z & 0xffu) == 0u)) {
        return vec3<f32>(0.0);
    }
    let cluster = cluster_for_froxel(gid, camera_depth);
    var result = vec3<f32>(0.0);
    let count = min(cluster.count, 64u);
    for (var i = 0u; i < count; i = i + 1u) {
        let light_index = cluster.indices[i];
        if (light_index >= lighting_settings.values.y || light_index >= arrayLength(&dynamic_lights)) {
            continue;
        }
        let light = dynamic_lights[light_index];
        if light.shape.w < -0.5 {continue;}
        if (light.shadow.y > 0.5) {
            // Source-map q3map lights represent baked surface irradiance. Their
            // compiler-space photon units must not leak into modern volumetric fog.
            continue;
        }
        let to_light = light.position_radius.xyz - world;
        let distance_to_light = length(to_light);
        let radius = max(light.position_radius.w, 1.0);
        if (distance_to_light <= 0.001 || distance_to_light >= radius) {
            continue;
        }
        let direction_to_light = to_light / distance_to_light;
        let attenuation = local_light_attenuation(light, distance_to_light);
        let emission_visibility = emitter_visibility(light, direction_to_light);
        let phase = phase_henyey_greenstein(dot(view_ray, direction_to_light), g);
        let visibility = local_shadow_visibility(light, world);
        // JKA light entities often use values in the hundreds. Normalize that
        // authored intensity into a stable volumetric range rather than applying
        // the surface-lighting scale directly.
        let intensity = clamp(light.color_intensity.a / 300.0, 0.0, 4.0);
        result += fog_color
            * light.color_intensity.rgb
            * intensity
            * attenuation
            * emission_visibility
            * phase
            * visibility
            * 0.16;
    }
    return result;
}

@compute @workgroup_size(8, 8, 1)
fn cs_main(@builtin(global_invocation_id) gid: vec3<u32>) {
    if (gid.x >= FROXEL_X || gid.y >= FROXEL_Y) {
        return;
    }

    let uv = vec2<f32>(
        (f32(gid.x) + 0.5) / f32(FROXEL_X),
        (f32(gid.y) + 0.5) / f32(FROXEL_Y)
    );
    let ray = world_ray(uv);
    let sun_direction = normalize(settings.sun_direction_enabled.xyz);
    let sun_color = settings.sun_color_intensity.rgb;
    let sun_intensity = clamp(settings.sun_color_intensity.w / 250.0, 0.0, 2.0);
    let g = clamp(settings.fog_color_anisotropy.w, -0.85, 0.85);
    let phase = phase_henyey_greenstein(dot(ray, -sun_direction), g);
    let fog_color = settings.fog_color_anisotropy.rgb;
    // For manual fog x is Beer-Lambert base density. For authored MAP fog
    // x is a multiplier of the exact JKA EXP2 curve.
    let density_or_authored_scale = max(settings.fog_params.x, 0.0);
    let height_falloff = max(settings.fog_params.y, 0.0);
    let height_offset = settings.fog_params.z;
    // Zero means the custom/manual Beer-Lambert volume. A positive value is
    // JKA depthForOpaque for MAP mode. OpenJK's fixed-function global fog is
    // EXP2 and is calibrated to 1/255 transmittance at that forward depth.
    let authored_depth = max(settings.fog_params.w, 0.0);
    let camera_forward = world_ray(vec2<f32>(0.5, 0.5));
    let ray_forward_scale = max(dot(ray, camera_forward), 0.0);
    // NINJA_FOG_RAY
    let air_light = settings.rain_wind.z;

    var transmittance = 1.0;
    var scattering = vec3<f32>(0.0);
    // The same ray seen by a pixel with no surface: rain, snow and manual fog
    // only. Authored BSP fog leaves the sky alone, as OpenJK does.
    var sky_transmittance = 1.0;
    var sky_scattering = vec3<f32>(0.0);
    var sky_rain_optical_depth = 0.0;
    var sky_snow_optical_depth = 0.0;
    var previous_depth = FROXEL_NEAR;
    var rain_optical_depth = 0.0;
    let rain_optical_depth_limit = rain_max_optical_depth();
    var snow_optical_depth = 0.0;
    let snow_optical_depth_limit = snow_max_optical_depth();

    for (var slice = 0u; slice < FROXEL_Z; slice = slice + 1u) {
        let current_depth = slice_edge(slice + 1u);
        let midpoint_depth = 0.5 * (previous_depth + current_depth);
        let segment_length = current_depth - previous_depth;
        let world = settings.camera_pos_time.xyz + ray * midpoint_depth;
        var fog_extinction = 0.0;
        var sky_fog_extinction = 0.0;
        if (density_or_authored_scale > 1.0e-7) {
            let wind_density = fog_wind_density(world) * open_air(ray, previous_depth, current_depth);
            if (authored_depth > 0.001) {
                // Integrate OpenJK's EXP2 law over this froxel segment, then
                // modulate only the local participating-medium density. The
                // authored depth/color and spatial envelope remain unchanged.
                let previous_forward = previous_depth * ray_forward_scale;
                let current_forward = current_depth * ray_forward_scale;
                let inv_depth2 = 1.0 / max(authored_depth * authored_depth, 1e-6);
                fog_extinction = 5.5412635
                    * density_or_authored_scale
                    * max(
                        current_forward * current_forward
                            - previous_forward * previous_forward,
                        0.0
                    )
                    * inv_depth2
                    * wind_density;
            } else {
                let height_profile = exp(-(world.y + height_offset) * height_falloff);
                let height_density = clamp(height_profile, 0.20, 2.5);
                let density = density_or_authored_scale * height_density * wind_density;
                fog_extinction = density * segment_length;
                // The floor keeps fog on tall geometry; a ray that leaves the map must
                // still thin out, or the whole sky dome would fog over.
                sky_fog_extinction = density_or_authored_scale * min(height_profile, 2.5)
                    * wind_density * segment_length;
            }
        }

        let local_fog = local_fog_segment(ray, previous_depth, current_depth);
        fog_extinction += local_fog.w;

        // The sky's share thins with height, so it never runs out of optical
        // depth before the surface's does. Its remainder gates the lookups.
        let sky_height = exp(-max(ray.y, 0.0) * midpoint_depth / PRECIPITATION_HAZE_HEIGHT);
        let rain_segment = rain_segment_extinction(
            world,
            midpoint_depth,
            segment_length,
            max(rain_optical_depth_limit - sky_rain_optical_depth, 0.0)
        );
        let rain_extinction = min(rain_segment, max(rain_optical_depth_limit - rain_optical_depth, 0.0));
        rain_optical_depth += rain_extinction;
        let sky_rain_extinction = rain_segment * sky_height;
        sky_rain_optical_depth += sky_rain_extinction;
        let snow_segment = snow_segment_extinction(
            world,
            midpoint_depth,
            segment_length,
            max(snow_optical_depth_limit - sky_snow_optical_depth, 0.0)
        );
        let snow_extinction = min(snow_segment, max(snow_optical_depth_limit - snow_optical_depth, 0.0));
        snow_optical_depth += snow_extinction;
        let sky_snow_extinction = snow_segment * sky_height;
        sky_snow_optical_depth += sky_snow_extinction;
        // NINJA_FOG_SEGMENT
        // NINJA_SNOW_DUST_SEGMENT
        let extinction = fog_extinction + rain_extinction + snow_extinction /* NINJA_FOG_EXTINCTION */ /* NINJA_SNOW_DUST_EXTINCTION */;
        let step_transmittance = exp(-extinction);

        var direct_visibility = 1.0;
        if (settings.sun_direction_enabled.w > 0.5) {
            direct_visibility = shadow_visibility(world, midpoint_depth);
        }
        let rain_color = mix(
            vec3<f32>(0.39, 0.47, 0.57),
            max(sun_color, vec3<f32>(0.04)),
            0.30
        );
        // High-albedo ice crystals make snow haze conspicuously brighter and
        // milkier than rain while retaining a hint of the map's sunlight.
        let snow_color = mix(
            vec3<f32>(0.78, 0.84, 0.91),
            max(sun_color, vec3<f32>(0.16)),
            0.42
        );
        // `medium_color` is what lamps light; `lit_color` is lit by the sky and
        // sun, so its rain and snow follow the brightness of the sky.
        var medium_color = fog_color;
        var lit_color = fog_color;
        if (extinction > 1.0e-7) {
            medium_color = (
                fog_color * max(fog_extinction - local_fog.w, 0.0)
                + local_fog.rgb
                + rain_color * rain_extinction
                + snow_color * snow_extinction
                // NINJA_FOG_COLOR
                // NINJA_SNOW_DUST_COLOR
            ) / extinction;
            lit_color = medium_color
                - (rain_color * rain_extinction + snow_color * snow_extinction)
                    * ((1.0 - air_light) / extinction);
        }
        // Manual volumetric fog keeps the stylized low ambient term. Authored
        // MAP fog, however, should converge toward the mapper's fog color just
        // like legacy JKA fog does. Treat the decoded MAP color as the baseline
        // in-scattering target, then layer directional/local illumination on top.
        let ambient_scale = select(0.28, 1.0, authored_depth > 0.001 || settings.rain_wind.w > 0.5);
        let ambient_scatter = lit_color * ambient_scale;
        let sun_scatter = lit_color * sun_color * phase * direct_visibility * (0.42 * sun_intensity);
        let local_light = local_light_scattering(gid, world, midpoint_depth, ray, vec3<f32>(1.0), g);
        let local_scatter = medium_color * local_light;
        let source = ambient_scatter + sun_scatter + local_scatter;
        let integrated_step = source * (1.0 - step_transmittance) /* NINJA_FOG_EMISSION */ /* NINJA_SNOW_DUST_EMISSION */;
        scattering += transmittance * integrated_step;
        transmittance *= step_transmittance;

        let sky_extinction = sky_fog_extinction + sky_rain_extinction + sky_snow_extinction;
        if (sky_extinction > 1.0e-7) {
            let sky_step = exp(-sky_extinction);
            let sky_fog = fog_color * sky_fog_extinction;
            let sky_precipitation = rain_color * sky_rain_extinction + snow_color * sky_snow_extinction;
            let sky_light = ambient_scale + sun_color * phase * direct_visibility * (0.42 * sun_intensity);
            let sky_source = (sky_fog + sky_precipitation * air_light) * sky_light
                + (sky_fog + sky_precipitation) * local_light;
            sky_scattering += sky_transmittance * (sky_source / sky_extinction) * (1.0 - sky_step);
            sky_transmittance *= sky_step;
        }

        let index = slice * FROXEL_X * FROXEL_Y + gid.y * FROXEL_X + gid.x;
        integrated_fog[index] = vec4<f32>(scattering, transmittance);
        previous_depth = current_depth;
    }
    // One extra layer past the slices: the whole ray, for pixels with no surface.
    integrated_fog[FROXEL_Z * FROXEL_X * FROXEL_Y + gid.y * FROXEL_X + gid.x] =
        vec4<f32>(sky_scattering, sky_transmittance);
}
