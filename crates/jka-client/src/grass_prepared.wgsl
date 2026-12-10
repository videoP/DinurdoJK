// Optimized visible-blade render path for GodotGrass.
// Root-level noise/wind is prepared once per blade by grass_prepare.wgsl.

struct CameraUniform {
    view_proj: mat4x4<f32>,
    camera_pos_time: vec4<f32>,
    clip_plane: vec4<f32>,
    render_flags: vec4<u32>,
    camera_forward: vec4<f32>,
};

// Pipeline-specialized: false compiles self-applied Legacy fog out entirely.
// Rebuilt only when global/manual or source-local Legacy fog activation changes.
override ENABLE_LEGACY_FOG: bool = false;
override ENABLE_GRASS_BURN: bool = false;

// @djk-include geometry/grass.wgsl#GrassGlobals

// @djk-include lighting/shadow_sampling.wgsl#ShadowSettings

@group(0) @binding(0) var<uniform> camera: CameraUniform;
@group(1) @binding(2) var noise_sampler: sampler;
@group(1) @binding(3) var<uniform> grass: GrassGlobals;
@group(1) @binding(4) var blade_detail: texture_2d<f32>;
@group(1) @binding(11) var<uniform> tuft_params: vec4<f32>;
@group(1) @binding(12) var grass_burn_field: texture_2d<u32>;
@group(2) @binding(0) var shadow_texture: texture_depth_2d_array;
@group(2) @binding(1) var shadow_sampler: sampler_comparison;
@group(2) @binding(2) var<uniform> shadow_settings: ShadowSettings;
@group(2) @binding(7) var sky_admission_texture: texture_depth_2d_array;

// @djk-include geometry/grass.wgsl#PreparedWords
@group(3) @binding(0) var<storage, read> prepared_instances: PreparedWords;

const PI: f32 = 3.14159265358979323846;
const PREPARED_WORDS: u32 = 11u;

// @djk-include geometry/grass.wgsl#VertexInput

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) world_position: vec3<f32>,
    @location(2) normal: vec3<f32>,
    @location(3) camera_distance_m: f32,
    @location(4) blade_random: f32,
    // RGB is the blade-root baked light; A is the per-root weather wetness
    // computed once in grass_prepare.wgsl. A vec3 already consumes one varying
    // location, so carrying alpha here adds no additional location.
    @location(5) baked_light: vec4<f32>,
    @location(6) ground_tint: vec4<f32>,
    @location(7) @interpolate(flat) fog_slot: u32,
    @location(10) @interpolate(flat) burn: vec2<f32>,
    // BLADE_MATERIAL_VARYINGS
};

// @djk-include geometry/grass.wgsl#rotate_y
// @djk-include geometry/grass.wgsl#tuft_transform
// @djk-include geometry/grass.wgsl#grass_burn

// @djk-include geometry/grass.wgsl#ease_in_quartic

// @djk-include lighting/shadow_sampling.wgsl#sample_shadow_map_bevy_hardware

// @djk-include lighting/shadow_sampling.wgsl#sample_cascade_shadow_legacy

// @djk-include lighting/shadow_sampling.wgsl#sample_cascade_shadow_bevy

struct LoadedPrepared {
    root_world: vec3<f32>,
    authored_height_scale: f32,
    fog_slot: u32,
    camera_distance_m: f32,
    crushed_factor: f32,
    height_offset: f32,
    width_scale: f32,
    sin_turn: f32,
    cos_turn: f32,
    bend_base_coeff: f32,
    turbulence_base: f32,
    turbulence_tip: f32,
    blade_random: f32,
    baked_light: vec4<f32>,
    ground_tint: vec4<f32>,
};

fn load_prepared(index: u32) -> LoadedPrepared {
    let base = index * PREPARED_WORDS;
    let camera_crush = unpack2x16float(prepared_instances.words[base + 4u]);
    let hw = unpack2x16float(prepared_instances.words[base + 5u]);
    let turn = unpack2x16float(prepared_instances.words[base + 6u]);
    let bend0 = unpack2x16float(prepared_instances.words[base + 7u]);
    let bend1 = unpack2x16float(prepared_instances.words[base + 8u]);
    var result: LoadedPrepared;
    result.root_world = bitcast<vec3<f32>>(vec3<u32>(
        prepared_instances.words[base + 0u],
        prepared_instances.words[base + 1u],
        prepared_instances.words[base + 2u],
    ));
    let height_fog_word = prepared_instances.words[base + 3u];
    result.authored_height_scale = bitcast<f32>(height_fog_word & 0xffffff00u);
    result.fog_slot = height_fog_word & 0xffu;
    result.camera_distance_m = camera_crush.x;
    result.crushed_factor = camera_crush.y;
    result.height_offset = hw.x;
    result.width_scale = hw.y;
    result.sin_turn = turn.x;
    result.cos_turn = turn.y;
    result.bend_base_coeff = bend0.x;
    result.turbulence_base = bend0.y;
    result.turbulence_tip = bend1.x;
    result.blade_random = bend1.y;
    result.baked_light = unpack4x8unorm(prepared_instances.words[base + 9u]);
    result.ground_tint = unpack4x8unorm(prepared_instances.words[base + 10u]);
    return result;
}

@vertex
fn vs_main(input: VertexInput) -> VertexOutput {
    let instance = load_prepared(input.instance_index);
    let world_scale = grass.params.x;
    let height_factor = 1.0 - input.uv.y;

    if (grass.interaction_info.x > 0.5) {
        let tuft_vertex = tuft_offset(input.position, instance.authored_height_scale * grass.params.w * world_scale,
            tuft_params.y, instance.blade_random, instance.turbulence_tip, instance.camera_distance_m,
            vec2<f32>(instance.sin_turn, instance.cos_turn), vec2<f32>(instance.bend_base_coeff, instance.turbulence_base));

        let world_position = instance.root_world + tuft_vertex / world_scale;
        var out: VertexOutput;
        out.position = camera.view_proj * vec4<f32>(world_position, 1.0);
        out.uv = input.uv;
        out.world_position = world_position;
        out.normal = vec3<f32>(0.0, 1.0, 0.0);
        out.camera_distance_m = instance.camera_distance_m;
        out.blade_random = instance.blade_random;
        out.baked_light = instance.baked_light;
        out.ground_tint = instance.ground_tint;
        out.fog_slot = instance.fog_slot;
        out.burn = grass_burn_state(instance.root_world);
        return out;
    }
    var vertex_m = input.position * instance.authored_height_scale;
    vertex_m.x *= instance.width_scale;
    vertex_m.y *= instance.height_offset * 1.20;
    let vertex_model = vertex_m;

    // Root-level wind/clump inputs were evaluated once in the compute pass. The
    // original per-vertex turbulence sample shifts smoothly by h^2, so interpolate
    // the two endpoint samples by the same h^2 term here.
    let h2 = height_factor * height_factor;
    let turbulence = mix(instance.turbulence_base, instance.turbulence_tip, h2);
    let uncrushed_bend = instance.bend_base_coeff * height_factor + turbulence;
    // Source GodotGrass player interaction, tuned for a more obvious footstep:
    // retain the same proximity blend but increase the crush bend by 40%
    // (0.45*PI -> 0.63*PI). Wind is already suppressed in the compute pass.
    let bend_angle = mix(0.63 * PI, uncrushed_bend, instance.crushed_factor);
    let sin_bend = sin(bend_angle);
    let cos_bend = cos(bend_angle);

    let bent_vertex = vec3<f32>(
        vertex_m.x,
        cos_bend * vertex_m.y - sin_bend * vertex_m.z,
        sin_bend * vertex_m.y + cos_bend * vertex_m.z,
    );
    vertex_m = vec3<f32>(
        instance.cos_turn * bent_vertex.x + instance.sin_turn * bent_vertex.z,
        bent_vertex.y,
        -instance.sin_turn * bent_vertex.x + instance.cos_turn * bent_vertex.z,
    );
    let bent_normal = vec3<f32>(0.0, -sin_bend, cos_bend);
    var blade_normal = vec3<f32>(
        instance.sin_turn * bent_normal.z,
        bent_normal.y,
        instance.cos_turn * bent_normal.z,
    );

    let root_m3 = instance.root_world * world_scale;
    let camera_m = camera.camera_pos_time.xyz * world_scale;
    let camera_offset_m = root_m3 - camera_m;
    let normal_world = normalize(blade_normal);
    let dot_nv = dot(normal_world, normalize(camera_offset_m));
    let sign_vertex = instance.cos_turn * vertex_model.x + instance.sin_turn * vertex_model.z;
    let thicken_direction = sign(round(sign_vertex * 1.0e6));
    let thicken_factor = ease_in_quartic(1.0 - abs(dot_nv)) * abs(vertex_model.x);

    let forward = normalize(camera.camera_forward.xyz);
    var camera_right = cross(forward, vec3<f32>(0.0, 1.0, 0.0));
    if (dot(camera_right, camera_right) < 0.000001) {
        camera_right = vec3<f32>(1.0, 0.0, 0.0);
    } else {
        camera_right = normalize(camera_right);
    }
    vertex_m += camera_right * thicken_factor * thicken_direction;

    // BLADE_MATERIAL_OFFSET

    let world_position = instance.root_world + vertex_m / world_scale;
    var out: VertexOutput;
    out.position = camera.view_proj * vec4<f32>(world_position, 1.0);
    out.uv = input.uv;
    out.world_position = world_position;
    out.normal = blade_normal;
    out.camera_distance_m = instance.camera_distance_m;
    out.blade_random = instance.blade_random;
    out.baked_light = instance.baked_light;
    out.ground_tint = instance.ground_tint;
    out.fog_slot = instance.fog_slot;
    out.burn = grass_burn_state(instance.root_world);
    // BLADE_MATERIAL_TANGENT
    return out;
}

// @djk-include geometry/grass.wgsl#grass_legacy_srgb_channel_to_linear

@fragment
fn fs_main(input: VertexOutput) -> @location(0) vec4<f32> {
    let fog_factor = exp(-input.camera_distance_m * 0.017);

    let tuft = grass.interaction_info.x > 0.5;
    // Horizontally rounded blade normal from the source fragment(). Tesseract
    // tufts write a fixed up normal (grass.cfg gnormpackdef vec3(0.5, 0.5, 1.0)).
    var normal = normalize(rotate_y(input.normal, mix(-0.12, 0.12, input.uv.x) * PI));
    normal = select(mix(vec3<f32>(0.0, 1.0, 0.0), normal, fog_factor), vec3<f32>(0.0, 1.0, 0.0), tuft);

    let height_factor = 1.0 - input.uv.y;
    var albedo: vec3<f32>;
    var micro_variation = 1.0;
    if (tuft) {
        let sprite = textureSample(blade_detail, noise_sampler, tuft_sprite_uv(input.uv, textureDimensions(blade_detail)));
        if (select((sprite.a <= tuft_params.x), (sprite.a >= -tuft_params.x), (tuft_params.x < 0.0))) { discard; }
        albedo = sprite.rgb * (1.0 - pow(input.uv.y, 5.0));
    } else {
        albedo = mix(grass.base_color.rgb, grass.tip_color.rgb, ease_in_quartic(height_factor));
        albedo *= mix(0.1, 1.0, height_factor * height_factor);
        albedo = mix(
            mix(grass.base_color.rgb, grass.tip_color.rgb, 0.5) * 0.5,
            albedo,
            fog_factor,
        );

        // One 64x64 RGBA lookup now supplies deliberately visible blade material
        // structure: coarse mottling, lengthwise fibres, chlorophyll variation and a
        // faint dry component. It is tiny enough to remain cache-resident in practice.
        let detail_x = select(input.uv.x, 1.0 - input.uv.x, input.blade_random > 0.5);
        let detail = textureSampleLevel(
            blade_detail,
            noise_sampler,
            vec2<f32>(detail_x, input.uv.y),
            0.0,
        ).rgb;
        micro_variation = mix(0.72, 1.0, detail.g);
        let blade_value = mix(0.78, 1.20, input.blade_random);
        let detail_tint = vec3<f32>(
            mix(0.52, 1.43, detail.r),
            mix(0.58, 1.38, detail.g),
            mix(0.48, 1.28, detail.b),
        );
        albedo *= detail_tint * blade_value;

        // A small dry-tip contribution remains material texture, not the SSS effect;
        // keep it weak so yellow only becomes pronounced where sunlight transmits.
        let dry_tip = smoothstep(0.72, 1.0, height_factor)
            * smoothstep(0.66, 0.91, input.blade_random * 0.55 + detail.b * 0.45);
        albedo = mix(albedo, albedo * vec3<f32>(1.06, 1.01, 0.82), dry_tip * 0.07);

        // Rebase the complete blade material onto the ground's linear albedo.
        // Multiplication keeps fibres, mottling, root/tip contrast and per-blade
        // color/value variation; replacing albedo here would flatten that detail.
        // Match the same ground target at every distance. Normalize against the
        // material's average before detail, accounting for its existing distance
        // flattening so that fading root/tip contrast does not shift average color.
        if (input.ground_tint.a > 0.5) {
            // Integral over blade height of mix(base, tip, h^4) * (0.1 + 0.9*h^2).
            let near_reference = grass.base_color.rgb * 0.4
                + (grass.tip_color.rgb - grass.base_color.rgb) * (0.1 / 5.0 + 0.9 / 7.0);
            let far_reference = mix(grass.base_color.rgb, grass.tip_color.rgb, 0.5) * 0.5;
            let reference_albedo = mix(far_reference, near_reference, fog_factor);
            albedo *= input.ground_tint.rgb / max(reference_albedo, vec3<f32>(0.001));
        }
    }
    let wetness = clamp(input.baked_light.a, 0.0, 1.0);
    if (wetness > 0.001) {
        // Make the wet state read mainly as richer/darker grass, not as a broad
        // pale overlay. This is arithmetic-only: no extra texture lookup.
        let luma = dot(albedo, vec3<f32>(0.2126, 0.7152, 0.0722));
        let wet_color = max(mix(vec3<f32>(luma), albedo, 1.14), vec3<f32>(0.0)) * 0.74;
        albedo = mix(albedo, wet_color, wetness);
    }

    albedo = grass_char_albedo(albedo, input.burn);
    let edge_distance = min(input.uv.x, 1.0 - input.uv.x);
    let edge_mask = 1.0 - smoothstep(0.008, 0.085, edge_distance);

    // GodotGrass light(): custom diffuse that never reaches zero, plus back-light SSS.
    let toward_sun = normalize(grass.sun_direction_strength.xyz);
    let view = normalize(camera.camera_pos_time.xyz - input.world_position);
    // Tufts: plain deferred-style Lambert on the up normal, no back-light terms.
    let diffuse_factor = select(pow(4.0, dot(normal, toward_sun)) / 4.0, max(dot(normal, toward_sun), 0.0), tuft);
    let sss_factor = select(max(-dot(view, toward_sun), 0.0) * 0.5, 0.0, tuft);

    // Reuse the world's existing cascaded sun map. The first cascade also receives
    // a very cheap near-only one-triangle grass proxy; farther cascades stay world-only.
    var shadow_visibility = 1.0;
    if (grass.sun_direction_strength.w > 0.0) {
        shadow_visibility = cascaded_shadow_visibility(input.world_position, normal);
    }
    let shadow_amount = clamp(shadow_settings.params.z, 0.0, 1.0);
    let sun_attenuation = mix(1.0, shadow_visibility, shadow_amount);
    // Keep the source's broad back-light response as a mostly neutral brightness
    // lift. The *yellow* transmission is handled below only at blade edges.
    let direct = vec3<f32>(diffuse_factor + sss_factor * 0.10)
        * grass.sun_color.rgb
        * grass.sun_direction_strength.w
        * sun_attenuation;

    // Thin-blade transmission cheat. Unlike the old broad yellow wash, this is
    // confined to the blade edges, requires a grazing/backlit configuration, and
    // uses raw shadow visibility so the yellow-green transmission vanishes under
    // occluders. All inputs are already available, so this adds negligible cost.
    let grazing = pow(1.0 - abs(dot(normal, view)), 1.45);
    let sun_through_blade = pow(1.0 - abs(dot(normal, toward_sun)), 1.25);
    let backlit = pow(max(-dot(view, toward_sun), 0.0), 0.70);
    let edge_sss = edge_mask
        * grazing
        * sun_through_blade
        * mix(0.38, 1.0, backlit)
        * shadow_visibility;
    let edge_transmission = vec3<f32>(1.0, 0.88, 0.20)
        * grass.sun_color.rgb
        * grass.sun_direction_strength.w
        * edge_sss
        * 0.135;

    // input.baked_light is a bilinear sample of the actual JKA lightmap at the blade
    // root (or interpolated vertex lighting on vertex-lit surfaces). Treat it as the
    // environment/baked term while retaining the GodotGrass directional sun response.
    let baked = clamp(input.baked_light.rgb, vec3<f32>(0.0), vec3<f32>(1.5));
    let baked_luma = dot(baked, vec3<f32>(0.2126, 0.7152, 0.0722));
    let baked_tint = select(vec3<f32>(1.0), baked / max(baked_luma, 0.06), baked_luma > 0.01);
    let ambient_strength = mix(0.08, 0.52, clamp(baked_luma, 0.0, 1.0));
    var ambient = baked_tint * ambient_strength;
    if grass.relight.x > 0.5 {
        // A relit black root must remain black; do not resurrect the legacy floor.
        ambient = baked * 0.52;
    }
    if grass.relight.x > 2.5 {
        ambient = vec3<f32>(grass.relight.y);
    }

    var lit = albedo * (ambient + direct) + select(edge_transmission, vec3<f32>(0.0), tuft);
    if (wetness > 0.001) {
        // Tiny blades do not justify the world's reflection-probe cubemap fetch.
        // Recreate the visually important wet coat with the already available sun,
        // view, normal and blade-detail data: zero additional texture samples.
        let half_sum = toward_sun + view;
        let half_vector = half_sum * inverseSqrt(max(dot(half_sum, half_sum), 1.0e-6));
        let gloss = pow(wetness, 1.20);
        // Narrower but stronger glints make wet blades visible in motion without
        // whitening whole blade faces. The broad Fresnel term is intentionally tiny.
        let specular = pow(max(abs(dot(normal, half_vector)), 0.0), mix(70.0, 170.0, gloss));
        let fresnel = pow(1.0 - abs(dot(normal, view)), 5.0);
        let wet_sheen = grass.sun_color.rgb
            * grass.sun_direction_strength.w
            * sun_attenuation
            * gloss
            * (specular * 0.52 * micro_variation + fresnel * 0.010);
        lit += wet_sheen;
    }
    return vec4<f32>(apply_grass_legacy_fog(lit + grass_burn_emission(input.burn, height_factor, input.blade_random), input.world_position, input.fog_slot), 1.0);
}

@fragment
// @djk-include diagnostics/wireframe.wgsl#fs_wireframe
