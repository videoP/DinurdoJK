const CLUSTER_X: u32 = 16u;
const CLUSTER_Y: u32 = 9u;
const CLUSTER_Z: u32 = 24u;
const CLUSTER_COUNT: u32 = CLUSTER_X * CLUSTER_Y * CLUSTER_Z;
const MAX_CLUSTER_LIGHTS: u32 = 64u;
const CLUSTER_NEAR: f32 = 1.0;
const CLUSTER_FAR: f32 = 65536.0;

struct Camera {
    view_proj: mat4x4<f32>,
    camera_pos_time: vec4<f32>,
};

// @djk-include lighting/light_interface.wgsl#PointLight

// @djk-include lighting/light_interface.wgsl#ClusterRecord

struct LightingSettings {
    values: vec4<u32>, // enabled, light count, viewport width, viewport height
    local_shadows: vec4<u32>, // enabled, shadowed count, cubemap size, reserved
    feature_flags: vec4<u32>, // area lights, voxel/probe GI, point cluster mode: 0 off / 1 full / 2 transient-only, reserved
    map_ambient: vec4<f32>, // source-.map q3map2 ambient RGB; unused by compute/fog consumers
    map_minlight: vec4<f32>, // source-.map q3map2 minlight RGB; unused by compute/fog consumers
};

@group(0) @binding(0) var<uniform> camera: Camera;
@group(1) @binding(0) var<storage, read> lights: array<PointLight>;
@group(1) @binding(1) var<storage, read_write> clusters: array<ClusterRecord>;
@group(1) @binding(2) var<uniform> settings: LightingSettings;

fn z_boundary(slice: u32) -> f32 {
    let t = f32(slice) / f32(CLUSTER_Z);
    return CLUSTER_NEAR * pow(CLUSTER_FAR / CLUSTER_NEAR, t);
}

fn projected_uv(world: vec3<f32>) -> vec3<f32> {
    let clip = camera.view_proj * vec4<f32>(world, 1.0);
    if (clip.w <= 0.0001) {
        return vec3<f32>(-10.0, -10.0, -1.0);
    }
    let ndc = clip.xyz / clip.w;
    return vec3<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5, ndc.z);
}

fn tile_plane_distance(plane: vec4<f32>, pos: vec3<f32>) -> f32 {
    return (dot(plane.xyz, pos) + plane.w) / max(length(plane.xyz), 1.0e-12);
}

fn light_overlaps_tile(light: PointLight, tile_x: u32, tile_y: u32) -> bool {
    let center = light.position_radius.xyz;
    var radius = light.position_radius.w;
    if (light.emitter.w < -0.5 && light.shadow.w >= 0.5) {
        radius += length(light.emitter.xyz);
    }
    let to_light = center - camera.camera_pos_time.xyz;
    if (length(to_light) <= radius) {
        return true;
    }

    // Exact sphere test against the tile's four side planes, taken from
    // view_proj rows (Gribb-Hartmann). Projecting six points on the sphere
    // underestimated the screen footprint of large lights near or beside the
    // camera and dropped points behind it, so tiles just outside that box
    // lost the light: hard screen-tile blocks that moved with the view.
    let r0 = vec4<f32>(camera.view_proj[0].x, camera.view_proj[1].x, camera.view_proj[2].x, camera.view_proj[3].x);
    let r1 = vec4<f32>(camera.view_proj[0].y, camera.view_proj[1].y, camera.view_proj[2].y, camera.view_proj[3].y);
    let r3 = vec4<f32>(camera.view_proj[0].w, camera.view_proj[1].w, camera.view_proj[2].w, camera.view_proj[3].w);
    let x0 = f32(tile_x) / f32(CLUSTER_X) * 2.0 - 1.0;
    let x1 = f32(tile_x + 1u) / f32(CLUSTER_X) * 2.0 - 1.0;
    let y1 = 1.0 - f32(tile_y) / f32(CLUSTER_Y) * 2.0;
    let y0 = 1.0 - f32(tile_y + 1u) / f32(CLUSTER_Y) * 2.0;
    return tile_plane_distance(r0 - x0 * r3, center) >= -radius
        && tile_plane_distance(x1 * r3 - r0, center) >= -radius
        && tile_plane_distance(r1 - y0 * r3, center) >= -radius
        && tile_plane_distance(y1 * r3 - r1, center) >= -radius;
}

@compute @workgroup_size(64, 1, 1)
fn cs_main(@builtin(global_invocation_id) gid: vec3<u32>) {
    let cluster_index = gid.x;
    if (cluster_index >= CLUSTER_COUNT) {
        return;
    }

    clusters[cluster_index].count = 0u;
    if (settings.values.x == 0u) {
        return;
    }

    let slice_area = CLUSTER_X * CLUSTER_Y;
    let slice = cluster_index / slice_area;
    let within_slice = cluster_index - slice * slice_area;
    let tile_y = within_slice / CLUSTER_X;
    let tile_x = within_slice - tile_y * CLUSTER_X;
    let z_min = z_boundary(slice);
    let z_max = z_boundary(slice + 1u);
    let light_count = min(settings.values.y, arrayLength(&lights));

    // Source ordering: gameplay/authored FX -> static map lights -> inferred
    // promoted FX. A 32-light cluster must never lose an existing light just
    // because many tiny particles requested promotion.
    let transient_start = min(settings.local_shadows.w, light_count);
    let promoted_start = clamp(settings.feature_flags.z >> 16u, transient_start, light_count);
    let priority_count = promoted_start - transient_start;
    // A full cluster keeps the strongest lights near this cluster instead of
    // the first 32 in index order. First-come truncation dropped a different
    // subset in each screen tile, which showed up as camera-locked tint
    // blocks once dense area emitters filled the list.
    let z_mid = 0.5 * (z_min + z_max);
    let tile_uv = vec2<f32>((f32(tile_x) + 0.5) / f32(CLUSTER_X), (f32(tile_y) + 0.5) / f32(CLUSTER_Y));
    // |row 0| and |row 1| of view_proj are the projection's x/y focal scales.
    let focal = vec2<f32>(
        length(vec3<f32>(camera.view_proj[0].x, camera.view_proj[1].x, camera.view_proj[2].x)),
        length(vec3<f32>(camera.view_proj[0].y, camera.view_proj[1].y, camera.view_proj[2].y))
    );
    var weights: array<f32, 64>;
    var count = 0u;
    for (var iteration = 0u; iteration < light_count; iteration += 1u) {
        var light_index: u32;
        if (iteration < priority_count) {
            light_index = transient_start + iteration;
        } else if (iteration < promoted_start) {
            light_index = iteration - priority_count;
        } else {
            light_index = iteration;
        }
        let light = lights[light_index];
        if light.shape.w < -0.5 {continue;}
        let is_area = light.emitter.w > 0.5 && light.emitter.w < 2.5;
        if (is_area) {
            if (settings.feature_flags.x == 0u) {
                continue;
            }
        } else {
            let point_mode = settings.feature_flags.z & 0xffu;
            // The HVOL-only bit permits a transient list in Legacy/Vertex
            // without enabling clustered lighting for BSP surfaces.
            let hvol_runtime = (settings.feature_flags.z & 0x1000u) != 0u;
            if (point_mode == 0u && !hvol_runtime) {
                continue;
            }
            // Lite, and HVOL's Legacy/Vertex fallback, exclude static points.
            if ((point_mode == 2u || point_mode == 0u) && light.shadow.w < 0.5) {
                continue;
            }
        }
        // A segment may illuminate receivers beyond the midpoint sphere.
        // Enclose every sampled point's influence sphere in the cluster bounds.
        var radius = light.position_radius.w;
        if (light.emitter.w < -0.5 && light.shadow.w >= 0.5) {
            radius += length(light.emitter.xyz);
        }
        let distance_to_light = distance(camera.camera_pos_time.xyz, light.position_radius.xyz);
        if (distance_to_light + radius < z_min || distance_to_light - radius > z_max) {
            continue;
        }
        if (!light_overlaps_tile(light, tile_x, tile_y)) {
            continue;
        }
        var weight = 3.0e38;
        if (iteration >= priority_count) {
            // Approximate distance from the light to this cluster's centre:
            // screen offset at the slice depth plus the depth mismatch.
            let projected = projected_uv(light.position_radius.xyz);
            var lateral = 1.0e6;
            if (projected.z >= 0.0) {
                lateral = length((projected.xy - tile_uv) * 2.0 * z_mid / max(focal, vec2<f32>(1.0e-4)));
            }
            let depth_gap = distance_to_light - z_mid;
            let gap = max(sqrt(lateral * lateral + depth_gap * depth_gap) - radius * 0.25, 1.0);
            let luminance = dot(abs(light.color_intensity.rgb), vec3<f32>(0.2126, 0.7152, 0.0722));
            let fade = clamp(1.0 - gap / max(radius, 1.0), 0.0, 1.0);
            weight = luminance * max(abs(light.color_intensity.a), 1.0e-3) * fade * fade * radius / gap;
        }
        if (count < MAX_CLUSTER_LIGHTS) {
            clusters[cluster_index].indices[count] = light_index;
            weights[count] = weight;
            count += 1u;
        } else {
            var weakest = 0u;
            for (var slot = 1u; slot < MAX_CLUSTER_LIGHTS; slot += 1u) {
                if (weights[slot] < weights[weakest]) { weakest = slot; }
            }
            if (weight > weights[weakest]) {
                clusters[cluster_index].indices[weakest] = light_index;
                weights[weakest] = weight;
            }
        }
    }
    clusters[cluster_index].count = count;
}
