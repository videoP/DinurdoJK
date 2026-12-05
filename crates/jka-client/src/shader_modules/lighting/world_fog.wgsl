// Shared WGSL source fragments. Expanded at their original declaration positions by shader_source_codegen.rs.
// Sections may require declarations in the consumer; see shader_modules/README.md.

// @djk-section SurfaceFogSettings
struct SurfaceFogSettings {
    color_depth: vec4<f32>,
    flags: vec4<f32>, // global, color override, Legacy2 in-stage safe, Legacy1 post eligible
};
struct LocalFogVolume {
    mins: vec4<f32>,
    maxs: vec4<f32>,
    color_depth: vec4<f32>,
};
struct LegacyFogControl {
    values: vec4<f32>, // enabled, strength/scale, map has authored fog, r_drawfog mode
    local_fog_count: vec4<u32>,
    local_fogs: array<LocalFogVolume, 16>,
};
// @djk-endsection

// @djk-section legacy_srgb_channel_to_linear
fn legacy_srgb_channel_to_linear(value: f32) -> f32 {
    let c = clamp(value, 0.0, 1.0);
    return select(c / 12.92, pow((c + 0.055) / 1.055, 2.4), c > 0.04045);
}

fn legacy_authored_fog_color(color: vec3<f32>) -> vec3<f32> {
    // BSP fog parms are authored as the same display-space RGB values OpenJK
    // sent to its legacy framebuffer. DinurdoJK shades in linear space, so
    // convert the authored tint before blending; using it as linear makes the
    // fog visibly brighter/stronger than the original renderer.
    return vec3<f32>(
        legacy_srgb_channel_to_linear(color.r),
        legacy_srgb_channel_to_linear(color.g),
        legacy_srgb_channel_to_linear(color.b)
    );
}

fn openjk_fog_texel_alpha(texel_x: f32) -> f32 {
    // Exact global-row contents of OpenJK's 256x32 *fog texture:
    // R_FogFactor((x + 0.5)/256, 31.5/32) subtracts 1/512, multiplies S by
    // 8, indexes the 256-entry sqrt fog table, then stores 255*d in an 8-bit
    // alpha channel (C byte conversion truncates).
    let x = clamp(texel_x, 0.0, 255.0);
    let table_index = floor(clamp(x / 32.0, 0.0, 1.0) * 255.0);
    let table_value = sqrt(table_index / 255.0);
    return floor(table_value * 255.0) / 255.0;
}

fn openjk_global_fog_alpha(forward_normalized: f32) -> f32 {
    // OpenJK generates S = forward/(depth*8) + 1/512 and linearly samples a
    // 256-wide fog texture. Mapping normalized UV to texel space subtracts
    // 0.5, exactly cancelling that +1/512 half-texel bias.
    let texel = max(forward_normalized, 0.0) * 32.0;
    let x0 = floor(texel);
    let frac_x = fract(texel);
    let a0 = openjk_fog_texel_alpha(x0);
    let a1 = openjk_fog_texel_alpha(x0 + 1.0);
    return mix(a0, a1, frac_x);
}

// jaPRO SP-physics jump-height helper (jump_shade.rs). World Y is JKA Z, so heights
// compare directly. camera.jump_shade: x jump-line floor height, y highest reachable
// floor height, z gradient range below the line, w strength (0 while grounded).
// Compiled out unless the pipeline variant carries ENABLE_JUMP_SHADE.
fn apply_jump_shade(color: vec4<f32>, world_position: vec3<f32>) -> vec4<f32> {
    if (!ENABLE_JUMP_SHADE || camera.jump_shade.w <= 0.0
        || (material_flags() & MATERIAL_FLAG_OPAQUE_STAGE) == 0u) {
        return color;
    }
    // Only tint surfaces flat enough to land on. The facet slope comes from
    // world-position derivatives so bad smoothed vertex normals cannot mislabel
    // walls as floors; 0.71 is JKA's minimum walkable normal Z.
    let facet = cross(dpdx(world_position), dpdy(world_position));
    if (abs(facet.y) <= 0.71 * length(facet)) {
        return color;
    }
    let line = camera.jump_shade.x;
    var tint: vec3<f32>;
    var strength = camera.jump_shade.w;
    if (world_position.y < line) {
        // Landing below the jump line keeps speed: green at the line (ideal),
        // through yellow to red over the gradient range, then alternating
        // red/pink 16-unit bands so deeper drops still read.
        let depth = line - world_position.y;
        let range = camera.jump_shade.z;
        if (depth <= range) {
            let t = depth / range;
            tint = vec3<f32>(min(t * 2.0, 1.0), min((1.0 - t) * 2.0, 1.0), 0.0);
        } else if ((i32(floor((depth - range) / 16.0)) & 1) == 0) {
            tint = vec3<f32>(1.0, 0.0, 0.0);
        } else {
            tint = vec3<f32>(1.0, 0.45, 0.75);
        }
    } else {
        // At or above the line but still reachable: the speed-penalty zone. Dim
        // blue brightening to cyan at the apex, the highest floor you can reach.
        let above_start = line + 1.0;
        let apex = camera.jump_shade.y;
        if (world_position.y <= above_start || world_position.y > apex) {
            return color;
        }
        let u = clamp((world_position.y - above_start) / max(apex - above_start, 1.0), 0.0, 1.0);
        tint = mix(vec3<f32>(0.0, 0.0, 0.35), vec3<f32>(0.0, 0.7, 0.9), u);
        strength = strength * 0.85;
    }
    return vec4<f32>(mix(color.rgb, tint, strength), color.a);
}

fn local_fog_ray_box(origin: vec3<f32>, direction: vec3<f32>, mins: vec3<f32>, maxs: vec3<f32>) -> vec2<f32> {
    var entry = 0.0;
    var exit = 1.0e30;
    for (var axis = 0u; axis < 3u; axis = axis + 1u) {
        let d = direction[axis];
        if (abs(d) < 1.0e-6) {
            if (origin[axis] < mins[axis] || origin[axis] > maxs[axis]) {
                return vec2<f32>(1.0, 0.0);
            }
        } else {
            let t0 = (mins[axis] - origin[axis]) / d;
            let t1 = (maxs[axis] - origin[axis]) / d;
            entry = max(entry, min(t0, t1));
            exit = min(exit, max(t0, t1));
        }
    }
    return vec2<f32>(entry, exit);
}

fn local_brush_fog_distance(world_position: vec3<f32>) -> f32 {
    let delta = world_position - camera.camera_pos_time.xyz;
    let distance_to_surface = length(delta);
    if (legacy_fog.local_fog_count.x == 0u || distance_to_surface < 0.00001) {
        return distance_to_surface;
    }
    let dir = delta / distance_to_surface;
    let requested_color = legacy_authored_fog_color(surface_fog.color_depth.rgb);
    var matched = false;
    var fogged_length = 0.0;
    for (var index = 0u; index < min(legacy_fog.local_fog_count.x, 16u); index = index + 1u) {
        let fog = legacy_fog.local_fogs[index];
        if (abs(fog.color_depth.w - surface_fog.color_depth.w) > 0.01
            || any(abs(fog.color_depth.rgb - requested_color) > vec3<f32>(0.001))) {
            continue;
        }
        matched = true;
        let interval = local_fog_ray_box(camera.camera_pos_time.xyz, dir, fog.mins.xyz, fog.maxs.xyz);
        fogged_length = max(fogged_length,
            max(min(interval.y, distance_to_surface) - max(interval.x, 0.0), 0.0));
    }
    return select(distance_to_surface, fogged_length, matched);
}
// @djk-endsection

// @djk-section legacy_fog_dither_alpha
fn legacy_fog_dither_alpha(fog: vec4<f32>, pixel_position: vec2<f32>) -> vec4<f32> {
    if (fog.a <= 0.0 || fog.a >= 1.0) {
        return fog;
    }
    let bayer4 = array<f32, 16>(
         0.0,  8.0,  2.0, 10.0,
        12.0,  4.0, 14.0,  6.0,
         3.0, 11.0,  1.0,  9.0,
        15.0,  7.0, 13.0,  5.0
    );
    let x = u32(pixel_position.x) & 3u;
    let y = u32(pixel_position.y) & 3u;
    let ordered = (bayer4[y * 4u + x] + 0.5) / 16.0 - 0.5;
    let fog_luma = clamp(dot(fog.rgb, vec3<f32>(0.2126, 0.7152, 0.0722)), 0.0, 1.0);
    let assumed_scene_luma = 0.15;
    let result_luma = mix(assumed_scene_luma, fog_luma, fog.a);
    let dark_lsb = 1.0 / (255.0 * 12.92);
    let bright_lsb = 2.275 / 255.0;
    let linear_lsb = mix(dark_lsb, bright_lsb, sqrt(result_luma));
    let color_span = max(abs(fog_luma - assumed_scene_luma), 0.12);
    let alpha_jitter = ordered * linear_lsb / color_span;
    return vec4<f32>(fog.rgb, clamp(fog.a + alpha_jitter, 0.0, 1.0));
}
// @djk-endsection
