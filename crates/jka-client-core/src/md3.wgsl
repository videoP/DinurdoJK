// @djk-include geometry/world_model_camera.wgsl#Camera

// Pipeline-specialized: false compiles the self-applied Legacy fog out entirely.
// Rebuilt only when FogSystem::legacy_self_fog toggles, never checked per frame.
override ENABLE_LEGACY_FOG: bool = false;
// OpenJK Dynamic Glow temporarily overrides the fog colour to black while
// replaying explicitly-authored `glow` stages. Pipeline-specialize that replay
// rather than changing material classification or blend behavior.
override FORCE_FOG_BLACK: bool = false;
// Opaque and alpha-tested materials still cover the surface when their
// texture's otherwise-unused alpha channel is less than one.
override CAPTURE_OPAQUE_ALPHA: bool = false;
// Only the spectator visible-player erase pipeline uses this. Move the depth
// test toward the eye by this many JKA world units without changing the
// rasterized silhouette (screen XY/W remain exactly as before).
override SPEC_ERASE_DEPTH_TOLERANCE: f32 = 0.0;

@group(0) @binding(0) var<uniform> camera: Camera;
@group(1) @binding(0) var base_texture: texture_2d<f32>;
@group(1) @binding(1) var base_sampler: sampler;

// @djk-include lighting/model.wgsl#EntityLightingSettings
@group(1) @binding(2) var<uniform> entity_lighting: EntityLightingSettings;

struct VertexIn {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) color: vec4<f32>,
    @location(4) depth_hack: f32,
    @location(5) water_wetness: f32,
    @location(6) foliage_wind: f32,
};

struct VertexOut {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec4<f32>,
    @location(3) world_position: vec3<f32>,
    @location(4) water_wetness: f32,
    @location(5) @interpolate(flat) legacy_blob: f32,
    @location(6) predator_local: vec3<f32>,
    @location(7) @interpolate(flat) predator_grid: vec2<f32>,
};

@vertex
fn vs_main(input: VertexIn) -> VertexOut {
    var output: VertexOut;
    // Cloak's CPU-skinned Ghoul2 uses the otherwise unused three per-vertex
    // channels to transmit positionLocal without changing shared vertex ABI.
    let is_predator = input.color.a <= -3.0;
    let world_position = select(
        foliage_model_position(input.position, input.foliage_wind, camera.foliage_wind),
        input.position, is_predator);
    output.clip_position = camera.view_proj * vec4<f32>(world_position, 1.0);
    if (SPEC_ERASE_DEPTH_TOLERANCE > 0.0) {
        let toward_eye = camera.camera_pos_time.xyz - input.position;
        let eye_distance = length(toward_eye);
        let shift = min(SPEC_ERASE_DEPTH_TOLERANCE, eye_distance * 0.5);
        let nearer_position = input.position + toward_eye * (shift / max(eye_distance, 0.0001));
        let nearer_clip = camera.view_proj * vec4<f32>(nearer_position, 1.0);
        // Keep the original pixel footprint; only bias the depth test.
        output.clip_position.z = nearer_clip.z * (output.clip_position.w / nearer_clip.w);
    }
    // OpenJK RF_DEPTHHACK uses glDepthRange(0, 0.3) for view weapons.
    // The main camera is reverse-Z (near=1, far=0), so the equivalent range
    // is [0.7, 1.0]: d' = 0.7 + 0.3*d. Apply it in homogeneous clip space.
    if (input.depth_hack > 0.5 && !is_predator) {
        output.clip_position.z = output.clip_position.z * 0.3 + output.clip_position.w * 0.7;
    }
    output.uv = input.uv;
    output.normal = normalize(input.normal);
    output.color = input.color;
    output.world_position = world_position;
    output.water_wetness = input.water_wetness;
    output.legacy_blob = select(0.0, 1.0, input.depth_hack < 0.0);
    output.predator_local = select(input.position,
        vec3<f32>(input.depth_hack, input.water_wetness, input.foliage_wind), is_predator);
    output.predator_grid = select(vec2<f32>(60.0, 65.0), input.color.rg, input.color.a <= -3.0);
    return output;
}

// Classic entity light x texture. rd-vanilla multiplies texture bytes by
// RB_CalcDiffuseColor bytes; negative rgb marks such light
// (renderer/models/types.rs apply_classic_light).
fn model_light_texture(tex: vec3<f32>, color: vec3<f32>) -> vec3<f32> {
    if (any(color < vec3<f32>(0.0))) {
        return legacy_effect_decode(legacy_effect_encode(tex) * abs(color));
    }
    return tex * color;
}

fn model_lit_surface(input: VertexOut, tex: vec4<f32>, alpha: f32) -> vec4<f32> {
    if (any(input.color.rgb < vec3<f32>(0.0))) {
        return lit_color(input.normal, input.world_position, vec4<f32>(model_light_texture(tex.rgb, input.color.rgb), tex.a))
            * vec4<f32>(1.0, 1.0, 1.0, alpha);
    }
    return lit_color(input.normal, input.world_position, tex) * vec4<f32>(input.color.rgb, alpha);
}

fn lit_color(normal: vec3<f32>, world_position: vec3<f32>, tex_in: vec4<f32>) -> vec4<f32> {
    // BSP Lightgrid is CPU-packed into vertex colors. Irradiance Volume mode
    // instead samples the actual map's ambient-cube atlas in world space.
    let brightness = bitcast<f32>(entity_lighting.values.y);
    if (entity_lighting.values.x == 2u) {
        let probe = model_irradiance_sample(world_position, normal);
        let sky_gain = sky_world_model_gain_with_share(normal, world_position, probe.a);
        return vec4<f32>(tex_in.rgb * brightness * (sky_gain
            * probe.rgb
            + model_indirect_probe_light(world_position, normal)), tex_in.a);
    }
    let sky_gain = sky_world_model_gain(normal, world_position);
    return vec4<f32>(tex_in.rgb * brightness * sky_gain, tex_in.a);
}

// OpenJK r_drawfog 2 applies GL_EXP2 hardware fog to entities too: their fog
// num is the world's global fog, whose bounds cover the whole world. This is
// the same curve and colour decode as bsp.wgsl legacy_separate_fog, so a
// player and the floor at the same distance receive identical fog.
// Manual fog (no authored map fog) uses the same path in both Legacy modes;
// Legacy 1 authored global fog is instead applied in post from the prepass.
// @djk-include lighting/world_fog.wgsl#openjk_local_fog_alpha
// @djk-include lighting/model.wgsl#apply_self_legacy_fog

// @djk-include lighting/entity_fog.wgsl#fogged

@fragment
// @djk-include diagnostics/wireframe.wgsl#fs_wireframe

@fragment
// @djk-include geometry/model_passes.wgsl#fs_glass

// TaystJK rd-vanilla/tr_shade_calc.cpp RB_CalcDisintegrateColors.
// The two shader passes encode their elapsed 0..1500ms in vertex/draw alpha.
// Their reserved ranges never overlap the existing cloak/force-refraction tags.
// @djk-include materials/model_disintegration.wgsl#is_disintegration

@fragment
fn fs_main(input: VertexOut) -> @location(0) vec4<f32> {
    let tex = textureSample(base_texture, base_sampler, input.uv);
    let color = fogged(
        model_wet_color_with_water(studio_light_color(model_lit_surface(input, tex, input.color.a), tex * vec4<f32>(abs(input.color.rgb), input.color.a), input.normal, input.world_position), input.normal, input.world_position, input.water_wetness),
        input.world_position,
        false
    );
    return vec4(color.rgb,select(color.a,1.0,CAPTURE_OPAQUE_ALPHA));
}

fn masked_color(input: VertexOut, authored_stage: bool) -> vec4<f32> {
    let tex = textureSample(base_texture, base_sampler, input.uv);
    if (is_disintegration(input.color.a)) {
        if (tex.a < 0.5) { discard; }
        let lit = fogged(
            model_wet_color_with_water(studio_light_color(model_lit_surface(input, tex, 1.0), tex * vec4<f32>(abs(input.color.rgb), 1.0), input.normal, input.world_position), input.normal, input.world_position, 0.0),
            input.world_position, false);
        return disintegration_body_color(lit, input.color.a,
            input.world_position, input.predator_local);
    }
    let coverage = select(tex.a, tex.a * input.color.a, authored_stage);
    if coverage < 0.5 {
        discard;
    }
    let color = fogged(
        model_wet_color_with_water(studio_light_color(model_lit_surface(input, tex, input.color.a), tex * vec4<f32>(abs(input.color.rgb), input.color.a), input.normal, input.world_position), input.normal, input.world_position, input.water_wetness),
        input.world_position,
        false
    );
    return vec4(color.rgb,select(color.a,1.0,CAPTURE_OPAQUE_ALPHA));
}

@fragment
// @djk-include geometry/model_passes.wgsl#fs_mask

@fragment
// @djk-include geometry/model_passes.wgsl#fs_stage_mask_blend

@fragment
fn fs_unlit(input: VertexOut) -> @location(0) vec4<f32> {
    let tex = textureSample(base_texture, base_sampler, input.uv);
    if (is_disintegration(input.color.a)) {
        return disintegration_burn_color(
            fogged(vec4<f32>(tex.rgb * abs(input.color.rgb), tex.a),
                input.world_position, false),
            input.color.a, input.world_position, input.predator_local);
    }
    if input.legacy_blob > 0.5 {
        // Classic JKA darkened encoded display RGB. Alpha blending in our
        // linear scene otherwise makes its ~50%-alpha black blob much fainter.
        // A power-law compatibility transfer approximates that legacy contrast
        // without sampling the framebuffer or changing other alpha materials.
        let alpha = legacy_blob_alpha(tex.a * input.color.a);
        return fogged(vec4<f32>(tex.rgb * abs(input.color.rgb), alpha), input.world_position, false);
    }
    return legacy_effect_output(fogged(legacy_effect_source(tex, input.color), input.world_position, false));
}

fn legacy_blob_alpha(alpha: f32) -> f32 {
    return 1.0 - pow(1.0 - clamp(alpha, 0.0, 1.0), 2.2);
}

@fragment
// @djk-include geometry/model_passes.wgsl#fs_unlit_fog_black

// Scene depth prepass. Opaque/alpha-tested entities join the BSP prepass so
// linear depth is the real nearest-opaque scene depth for fog, SSAO, DOF, etc.
// OpenJK gives every entity the world's global fog (its bounds cover the whole
// world), so entities always set the global-fog policy bit.
struct PrepassVertexOut {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) world_position: vec3<f32>,
    @location(2) normal: vec3<f32>,
    // Thermal heat-source distance carried by RT compute-skinned Ghoul2
    // (ghoul2_skin_compute.wgsl), < 0 for an ordinary MD3 / cold model.
    @location(3) heat_alpha: f32,
    @location(4) @interpolate(flat) disintegration_tag: f32,
    @location(5) disintegration_hit: vec3<f32>,
};

struct PrepassOut {
    @location(0) linear_depth: f32,
    // Write-masked off by the pipeline: TAA keeps its existing entity behavior.
    @location(1) motion_vector: vec2<f32>,
    // No SSR/planar/probe; alpha packs bit 1 (global fog) as 2/3. G carries the
    // smooth cloud-shadow sun-facing code (post.wgsl entity_cloud_shadow_facing).
    @location(2) reflection_policy: vec4<f32>,
};

// Projected cloud shadows only darken surfaces turned toward the sun, and post
// has just the depth buffer to judge that from, which gives a per-triangle
// faceted normal on a model. Entities publish the same smoothstep(0, 0.3, N.L)
// from their interpolated vertex normal instead, as code 26..126 of 255 in the
// policy G channel (the BSP prepass writes exactly 0 or 1 there, so the range
// marks an entity pixel). 0 means "not provided"; post falls back to depth.
// @djk-include lighting/model.wgsl#cloud_shadow_facing_code

// Thermal class in policy B, same encoding as ghoul2_skin.wgsl prepass_output:
// 0.81 = cold model (MD3 props, weapons), 0.83..1.0 = warm body.
// @djk-include geometry/model_passes.wgsl#prepass_output

@vertex
fn vs_prepass(input: VertexIn) -> PrepassVertexOut {
    var output: PrepassVertexOut;
    // Cloak's CPU-skinned Ghoul2 uses the otherwise unused three per-vertex
    // channels to transmit positionLocal without changing shared vertex ABI.
    let is_predator = input.color.a <= -3.0;
    let world_position = select(
        foliage_model_position(input.position, input.foliage_wind, camera.foliage_wind),
        input.position, is_predator);
    output.clip_position = camera.view_proj * vec4<f32>(world_position, 1.0);
    output.uv = input.uv;
    output.world_position = world_position;
    output.normal = input.normal;
    // RT compute skinning stores a warm body's heat in depth_hack's (0, 0.5]
    // range, which no view weapon (1) or legacy blob (< 0) uses; the cloak's
    // depth_hack holds positionLocal instead.
    let warm = !is_predator && input.depth_hack > 0.0 && input.depth_hack <= 0.5;
    output.heat_alpha = select(-1.0, 1.0 - (input.depth_hack - 0.01) / 0.48, warm);
    output.disintegration_tag = input.color.a;
    output.disintegration_hit = vec3<f32>(input.depth_hack, input.water_wetness, input.foliage_wind);
    return output;
}

@fragment
// @djk-include geometry/model_passes.wgsl#fs_prepass

@fragment
// @djk-include geometry/model_passes.wgsl#fs_prepass_mask

// DLSS motion prepass (models/motion.rs). MD3 vertices arrive already in
// world space with no previous pose, so this is camera-only motion: exact for
// static props, the Bevy convention (current - previous, UV units).
fn camera_motion(world_position: vec3<f32>) -> vec2<f32> {
    let current = camera.unjittered_view_proj * vec4<f32>(world_position, 1.0);
    let previous = camera.previous_unjittered_view_proj * vec4<f32>(world_position, 1.0);
    return (current.xy / current.w - previous.xy / previous.w) * vec2<f32>(0.5, -0.5);
}

@fragment
fn fs_prepass_motion(input: PrepassVertexOut) -> PrepassOut {
    var out = prepass_output(input.world_position, input.normal, input.heat_alpha);
    out.motion_vector = camera_motion(input.world_position);
    return out;
}

@fragment
fn fs_prepass_mask_motion(input: PrepassVertexOut) -> PrepassOut {
    if (is_disintegration(input.disintegration_tag)
        && !disintegration_keep(input.disintegration_tag,
            input.world_position, input.disintegration_hit)) { discard; }

    if textureSample(base_texture, base_sampler, input.uv).a < 0.5 {
        discard;
    }
    var out = prepass_output(input.world_position, input.normal, input.heat_alpha);
    out.motion_vector = camera_motion(input.world_position);
    return out;
}

@fragment
// @djk-include geometry/model_passes.wgsl#fs_rain_prepass

@fragment
// @djk-include geometry/model_passes.wgsl#fs_rain_prepass_mask

// Entity shadow map (Dynamic shadows = Entity map): depth-only light-space pass.
// Opaque casters use vs_prepass with no fragment stage; only alpha-tested
// surfaces need this discard. Same 0.5 cutoff as fs_prepass_mask.
@fragment
// @djk-include geometry/model_passes.wgsl#fs_shadow_mask

// Spectator/demo outline mask. These deliberately ignore material/lighting; the
// fullscreen compositor extracts only the antialiased silhouette edge.
@fragment
// @djk-include geometry/model_passes.wgsl#fs_spec_mask_red
@fragment
// @djk-include geometry/model_passes.wgsl#fs_spec_mask_blue
@fragment
// @djk-include geometry/model_passes.wgsl#fs_spec_mask_yellow
@fragment
// @djk-include geometry/model_passes.wgsl#fs_spec_mask_clear

// Render Studio's visible-entity identity channels. A separate color-write
// mask selects red for players, green for all dynamic entities.
@fragment
// @djk-include geometry/model_passes.wgsl#fs_studio_identity
@fragment
// @djk-include geometry/model_passes.wgsl#fs_studio_identity_alpha

// Reuse the existing depth-tested capsule receiver draw with interpolated
// model normals instead of trying to reconstruct them from triangle depth.
@fragment
// @djk-include geometry/model_passes.wgsl#fs_capsule_receiver
@fragment
// @djk-include geometry/model_passes.wgsl#fs_capsule_receiver_alpha

@fragment fn fs_glass_mask(input: VertexOut) -> @location(0) vec4<f32> { return glass_mask_value(input.world_position,input.normal,camera.camera_pos_time.xyz,camera.camera_forward.xyz); }
