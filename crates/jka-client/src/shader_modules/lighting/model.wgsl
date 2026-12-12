// Shared WGSL source fragments. Expanded at their original declaration positions by shader_source_codegen.rs.
// Sections may require declarations in the consumer; see shader_modules/README.md.

// @djk-section specular_alpha
fn specular_alpha(draw: SkinDraw, world: vec3<f32>, world_normal: vec3<f32>) -> f32 {
    if (draw.spec_light.w == 0.0) {
        return 1.0;
    }
    let normal = normalize(world_normal);
    let light_dir = normalize(draw.spec_light.xyz - world);
    let reflected = normal * (2.0 * dot(normal, light_dir)) - light_dir;
    let viewer = normalize(draw.spec_viewer.xyz - world);
    let l = dot(reflected, viewer);
    if (l < 0.0) {
        return 0.0;
    }
    let l2 = l * l;
    return min(l2 * l2, 1.0);
}
// @djk-endsection

// @djk-section EntityLightingSettings
struct EntityLightingSettings {
    values: vec4<u32>,
    // Self-applied Legacy fog: linear RGB, depthForOpaque.
    legacy_fog_color_depth: vec4<f32>,
    // x: 0 off, 1 authored global EXP2, 2 manual fog; y: strength scale.
    legacy_fog_params: vec4<f32>,
    // Cloud ground shadow: xyz = unit direction toward the sun (render space),
    // w = 1 while projected cloud shadows are active, else 0.
    cloud_shadow_sun: vec4<f32>,
    // Wet weather on entities (model_weather.wgsl). xyz = the sun's travel
    // direction in render space, w = relative sun intensity (250 = 1), matching
    // WeatherSurfaceUniform so a model and the ground agree on the light.
    weather_sun_direction: vec4<f32>,
    // rgb = linear sun colour, w = model wetness 0..1, already faded by rain
    // intensity and by the camera's own exposure to the rain.
    weather_sun_radiance: vec4<f32>,
    studio_lights: array<vec4<f32>, 128>,
    studio_ambient: vec4<f32>,
    studio_sun: vec4<f32>,
    studio_sun_direction: vec4<f32>,
    // Sky world light (sky_world_model_gain); w of [6] = 0 when off.
    sky_world: array<vec4<f32>, 8>,
    // Local brush fog volumes, three vec4 each (see Rust types.rs).
    local_fogs: array<vec4<f32>, 48>,
};
// @djk-endsection

// @djk-section apply_self_legacy_fog
// RB_FogPass blends over the 8-bit framebuffer in display space.
fn entity_fog_encode(value: vec3<f32>) -> vec3<f32> {
    let v = max(value, vec3<f32>(0.0));
    return select(1.055 * pow(v, vec3<f32>(1.0 / 2.4)) - vec3<f32>(0.055), 12.92 * v, v <= vec3<f32>(0.0031308));
}

fn entity_fog_decode(value: vec3<f32>) -> vec3<f32> {
    let v = max(value, vec3<f32>(0.0));
    return select(pow((v + vec3<f32>(0.055)) / 1.055, vec3<f32>(2.4)), v / 12.92, v <= vec3<f32>(0.04045));
}

fn apply_entity_local_fog(rgb: vec3<f32>, world_position: vec3<f32>) -> vec3<f32> {
    let count = min(u32(entity_lighting.legacy_fog_params.z), 16u);
    let camera_position = camera.camera_pos_time.xyz;
    for (var index = 0u; index < count; index = index + 1u) {
        let mins = entity_lighting.local_fogs[index * 3u];
        let maxs = entity_lighting.local_fogs[index * 3u + 1u];
        let color_depth = entity_lighting.local_fogs[index * 3u + 2u];
        if (any(world_position < mins.xyz) || any(world_position > maxs.xyz)) {
            continue;
        }
        var depth_here = 1.0;
        var eye_depth = 1.0;
        if (abs(mins.w) > 0.5) {
            let axis = u32(abs(mins.w) + 0.5) - 1u;
            let sign_axis = select(-1.0, 1.0, mins.w > 0.0);
            depth_here = maxs.w - sign_axis * world_position[axis];
            eye_depth = maxs.w - sign_axis * camera_position[axis];
        }
        // Same half-texel offsets and filtered table as the BSP pass.
        var row = select(0.5, 30.5, depth_here >= 0.0);
        if (eye_depth < 0.0) {
            row = 0.5;
            if (depth_here >= 1.0) {
                row = 0.5 + 30.0 * depth_here / (depth_here - eye_depth);
            }
        }
        let forward = dot(world_position - camera_position, normalize(camera.camera_forward.xyz));
        let amount = openjk_local_fog_alpha(forward / max(color_depth.w, 1.0) * entity_lighting.legacy_fog_params.y, row);
        return entity_fog_decode(mix(entity_fog_encode(rgb), entity_fog_encode(color_depth.rgb), amount));
    }
    return rgb;
}

fn apply_self_legacy_fog(rgb: vec3<f32>, world_position: vec3<f32>, fog_to_black: bool) -> vec3<f32> {
    if (!ENABLE_LEGACY_FOG) {
        return rgb;
    }
    let mode = max(entity_lighting.legacy_fog_params.x, entity_lighting.legacy_fog_params.w * 3.0);
    if (mode < 0.5) {
        return rgb;
    }
    if (mode > 2.5) {
        if (fog_to_black) {
            return rgb;
        }
        return apply_entity_local_fog(rgb, world_position);
    }
    let authored_depth = max(entity_lighting.legacy_fog_color_depth.a, 0.001);
    let scale = entity_lighting.legacy_fog_params.y;
    var amount = 0.0;
    if (mode < 1.5) {
        // GL_EXP2 density ln(255)^0.5 / depthForOpaque over eye-forward depth.
        let forward_distance = max(
            dot(world_position - camera.camera_pos_time.xyz, normalize(camera.camera_forward.xyz)),
            0.0
        );
        let scaled = forward_distance / authored_depth * scale;
        amount = 1.0 - exp(-5.5412635 * scaled * scaled);
    } else {
        let radial = distance(world_position, camera.camera_pos_time.xyz) / authored_depth;
        amount = 1.0 - exp(-radial * scale * 0.26);
    }
    // OpenJK mGLFogColorOverride: GL_ONE GL_ONE and GL_DST_COLOR GL_ZERO stages
    // fog toward black so the blend equation does not add/multiply fog colour.
    let fog_color = select(entity_lighting.legacy_fog_color_depth.rgb, vec3<f32>(0.0), fog_to_black);
    return mix(rgb, fog_color, clamp(amount, 0.0, 1.0));
}
// @djk-endsection

// @djk-section cloud_shadow_facing_code
fn cloud_shadow_facing_code(normal: vec3<f32>) -> f32 {
    let sun = entity_lighting.cloud_shadow_sun;
    if (sun.w < 0.5) {
        return 0.0;
    }
    let length_sq = dot(normal, normal);
    if (length_sq < 1.0e-6) {
        return 0.0;
    }
    let facing = smoothstep(0.0, 0.3, dot(normal * inverseSqrt(length_sq), sun.xyz));
    return (26.0 + 100.0 * facing) / 255.0;
}
// @djk-endsection

// @djk-section heat_source_alpha
fn heat_source_alpha(draw: SkinDraw, model_position: vec3<f32>) -> f32 {
    let index = u32(draw.origin.w);
    if (index == 0u) {
        return -1.0;
    }
    let sources = bones[draw.params.x + index];
    let nearest = min(distance(model_position, sources.row0.xyz), distance(model_position, sources.row1.xyz));
    return min(nearest * length(draw.axis0.xyz) / 36.0, 1.0);
}
// @djk-endsection
