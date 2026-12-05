// Shared WGSL source fragments. Expanded at their original declaration positions by shader_source_codegen.rs.
// Sections may require declarations in the consumer; see shader_modules/README.md.

// @djk-section GrassGlobals
struct GrassGlobals {
    sun_direction_strength: vec4<f32>,
    sun_color: vec4<f32>,
    base_color: vec4<f32>,
    tip_color: vec4<f32>,
    sss_color: vec4<f32>,
    params: vec4<f32>,
    weather_wind: vec4<f32>,
    relight: vec4<f32>,
    // Self-applied Legacy fog: linear RGB, depthForOpaque.
    legacy_fog_color_depth: vec4<f32>,
    // x: 0 off, 1 authored global EXP2, 2 manual; y: self-fog scale;
    // z: local brush-fog authored scale.
    legacy_fog_params: vec4<f32>,
    // Slot 0 is none. Slots 1..255 mirror local BSP fogs used by grass roots.
    local_fog_color_depth: array<vec4<f32>, 256>,
};
// @djk-endsection

// @djk-section rotate_y
fn rotate_y(v: vec3<f32>, angle: f32) -> vec3<f32> {
    let s = sin(angle);
    let c = cos(angle);
    return vec3<f32>(c * v.x + s * v.z, v.y, -s * v.x + c * v.z);
}
// @djk-endsection

// @djk-section ease_in_quartic
fn ease_in_quartic(x: f32) -> f32 {
    let a = x * x;
    return a * a;
}
// @djk-endsection

// @djk-section grass_legacy_srgb_channel_to_linear
fn grass_legacy_srgb_channel_to_linear(value: f32) -> f32 {
    let c = clamp(value, 0.0, 1.0);
    return select(c / 12.92, pow((c + 0.055) / 1.055, 2.4), c > 0.04045);
}

fn grass_legacy_authored_fog_color(color: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(
        grass_legacy_srgb_channel_to_linear(color.r),
        grass_legacy_srgb_channel_to_linear(color.g),
        grass_legacy_srgb_channel_to_linear(color.b)
    );
}

// Legacy fog: procedural grass is not a BSP material stage, so it fogs itself
// with the same curves as bsp.wgsl legacy_fog_color_amount (see
// FogSystem::legacy_self_fog). Authored global fog (both Legacy modes) is instead
// applied by the in-scene fullscreen pass using the ground depth behind it.
fn apply_grass_legacy_fog(rgb: vec3<f32>, world_position: vec3<f32>, fog_slot: u32) -> vec3<f32> {
    if (!ENABLE_LEGACY_FOG) {
        return rgb;
    }
    if (fog_slot != 0u) {
        let local_fog = grass.local_fog_color_depth[min(fog_slot, 255u)];
        if (local_fog.a > 0.0) {
            let radial = distance(world_position, camera.camera_pos_time.xyz)
                / max(local_fog.a, 0.001);
            let amount = clamp(radial * grass.legacy_fog_params.z, 0.0, 1.0);
            return mix(rgb, grass_legacy_authored_fog_color(local_fog.rgb), amount);
        }
    }
    let mode = grass.legacy_fog_params.x;
    if (mode < 0.5) {
        return rgb;
    }
    let authored_depth = max(grass.legacy_fog_color_depth.a, 0.001);
    let scale = grass.legacy_fog_params.y;
    var amount = 0.0;
    if (mode < 1.5) {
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
    return mix(rgb, grass.legacy_fog_color_depth.rgb, clamp(amount, 0.0, 1.0));
}
// @djk-endsection

// @djk-section PreparedWords
struct PreparedWords { words: array<u32>, };
// @djk-endsection

// @djk-section VertexInput
struct VertexInput {
    @location(0) position: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @builtin(instance_index) instance_index: u32,
};
// @djk-endsection
