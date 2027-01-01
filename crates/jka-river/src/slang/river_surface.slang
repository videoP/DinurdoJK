// Single Layer Water base pass for the live river: BasePassPixelShader.usf with
// FULL shading quality, camera above water, deferred (reflections belong to the
// separate SingleLayerWaterComposite pass). Copyright Epic Games, Inc. All Rights
// Reserved. Composed after the river material/wave/surface/foam/SLW modules
// and the generated settings; see river_surface.rs for what is not ported yet.

struct CameraUniform {
    float4x4 view_proj;
    float4 camera_pos_time;
    float4 clip_plane;
    uint4 render_flags;
    float4 camera_forward;
};

struct ShadowSettings {
    float4x4 view_proj[4];
    float4 split_depths;
    float4 light_direction_enabled;
    float4 params;
    float4 camera_forward;
    float4 cascade_texel_sizes;
    float4 bevy_params;
};

struct RiverBody {
    float4 origin;
    float4 grid;
};

// Per frame, in river axes (JKA/Unreal Z-up) and Unreal centimetres.
struct RiverView {
    float4 eye;
    float4 forward;
    float4 right;
    float4 up;
    float4 distortion;
    float4 sun_direction;
    float4 sun_illuminance;
    float4 time;
    float4 material_lod;
    uint4 ninja_debug;
    float4 tidewater_absorption;
    float4 tidewater_scattering;
};

[[vk::binding(0, 0)]] ConstantBuffer<CameraUniform> camera : register(b0, space0);

[[vk::binding(0, 1)]] ConstantBuffer<RiverBody> body : register(b0, space1);

[[vk::binding(1, 1)]] Texture2D<float4> sim_grid : register(t1, space1);

[[vk::binding(2, 1)]] Texture2D<float4> normals_rt : register(t2, space1);

[[vk::binding(3, 1)]] SamplerState normal_sampler : register(s3, space1);

[[vk::binding(4, 1)]] Texture2D<float4> ambient_texture : register(t4, space1);

[[vk::binding(5, 1)]] Texture2D<float4> directed_texture : register(t5, space1);

[[vk::binding(6, 1)]] SamplerState ambient_sampler : register(s6, space1);

// Fluid Ninja presentation (always on when built in). The material WGSL comes from
// jka_ninja::river_material_wgsl() (private implementation or inert stub).
// While off: inert 1x1 views and body.origin.w == 0, so nothing is sampled.
[[vk::binding(16, 1)]] Texture2D<float4> ninja_vd : register(t16, space1);

[[vk::binding(17, 1)]] Texture2D<float4> ninja_pd : register(t17, space1);

[[vk::binding(18, 1)]] Texture2D<float4> ninja_distance : register(t18, space1);

[[vk::binding(19, 1)]] Texture2D<float4> ninja_flow_map : register(t19, space1);

[[vk::binding(20, 1)]] Texture2D<float4> ninja_roughness_map : register(t20, space1);

[[vk::binding(21, 1)]] SamplerState ninja_clamp : register(s21, space1);

[[vk::binding(22, 1)]] SamplerState ninja_wrap : register(s22, space1);

struct RiverNinjaSurface {
    float enabled;
    float3 normal;
    float3 base_color;
    float roughness;
    float opacity;
    float specular;
    float refraction_ior;
};

RiverNinjaSurface djk_make_RiverNinjaSurface(float v_enabled, float3 v_normal, float3 v_base_color, float v_roughness, float v_opacity, float v_specular, float v_refraction_ior) { RiverNinjaSurface r = (RiverNinjaSurface)0; r.enabled = v_enabled; r.normal = v_normal; r.base_color = v_base_color; r.roughness = v_roughness; r.opacity = v_opacity; r.specular = v_specular; r.refraction_ior = v_refraction_ior; return r; }

// Set by the camera-window fragments before the shared base/composite passes;
// zero (inactive) everywhere else, e.g. the far water-mesh tiles.
static RiverNinjaSurface river_ninja = (RiverNinjaSurface)0;

// FNL graph normal is tangent space on the water mesh: reorient it onto the
// river's own surface normal (x along world +X, as the simulation UVs are).
float3 river_ninja_world_normal(float3 base, float3 t) {
    let n = normalize(base);
    let tangent = normalize(float3(1.0, 0.0, 0.0) - n * n.x);
    let bitangent = cross(n, tangent);
    return normalize((t.x * tangent + t.y * bitangent) * authored.ninja_albedo.w + t.z * n);
}

[[vk::binding(0, 2)]] DepthTexture2DArray shadow_texture : register(t0, space2);

[[vk::binding(1, 2)]] SamplerComparisonState shadow_sampler : register(s1, space2);

[[vk::binding(2, 2)]] ConstantBuffer<ShadowSettings> shadow_settings : register(b2, space2);

[[vk::binding(7, 2)]] DepthTexture2DArray sky_admission_texture : register(t7, space2);

[[vk::binding(0, 3)]] ConstantBuffer<RiverView> river_view : register(b0, space3);

[[vk::binding(1, 3)]] Texture2D<float4> scene_color : register(t1, space3);

[[vk::binding(2, 3)]] DepthTexture2D scene_depth : register(t2, space3);

[[vk::binding(3, 3)]] SamplerState scene_sampler : register(s3, space3);

[[vk::binding(4, 3)]] Texture2D<float4> preintegrated_gf : register(t4, space3);

[[vk::binding(5, 3)]] SamplerState gf_sampler : register(s5, space3);

[[vk::binding(6, 3)]] Texture2D<float4> ocean_detail : register(t6, space3);

[[vk::binding(7, 3)]] SamplerState ocean_sampler : register(s7, space3);

[[vk::binding(0, 4)]] Texture2D<float4> env_map : register(t0, space4);

[[vk::binding(1, 4)]] SamplerState env_sampler : register(s1, space4);

[[vk::binding(2, 4)]] ConstantBuffer<SkyEnvironment> env : register(b2, space4);

struct RiverAuthored {
    RiverSlwParameters water;
    RiverFoamSettings foam;
    float4 detail;
    float4 underwater;
    float4 underwater_depth;
    float4 ninja_scattering;
    float4 ninja_absorption;
    float4 ninja_albedo;
    float4 ninja_foam_color;
    float4 ninja_water_highlights;
    float4 ninja_foam_highlights;
    // Per cm, of the map shader a promoted river replaces (source_water.rs); w 1 when it is used.
    float4 source_scattering;
    float4 source_absorption;
};

[[vk::binding(9, 1)]] ConstantBuffer<RiverAuthored> authored : register(b9, space1);

[[vk::binding(11, 3)]] Texture2D<float4> reflection_hzb : register(t11, space3);

RiverFoamAttributes river_ninja_attributes(float n_dot_v, float fresnel_exponent) {
    let fresnel = river_slw_fresnel(n_dot_v, fresnel_exponent);
    let water = authored.ninja_water_highlights;
    let foam = authored.ninja_foam_highlights;
    let coverage = saturate(river_ninja.opacity * authored.ninja_foam_color.w * foam.z);
    let roughness = saturate(river_ninja.roughness + lerp(water.x, water.y, fresnel) + foam.x * coverage);
    let specular = saturate(river_ninja.specular * lerp(water.z, water.w, fresnel) * lerp(1.0, foam.y, coverage));
    return djk_make_RiverFoamAttributes(river_ninja.base_color, roughness, specular, coverage);
}

static const float RIVER_CM_PER_UNIT = 2.5;

// The world's cascaded sun shadow, as grass.wgsl receives it (opaque casters
// and sky admission; no thin-glass transmission). Shadow maps have one mip, so
// the explicit-level compare matches bsp.wgsl's implicit one.
float sample_shadow_map_bevy_hardware(float2 light_local, float depth, int cascade) {
    return textureSampleCompareLevel(
    shadow_texture,
    shadow_sampler,
    light_local,
    cascade,
    depth
    );
}

// Faithful Bevy 0.19.1 Castano '13 directional-shadow filter from
// bevy_pbr/src/render/shadow_sampling.wgsl.
float sample_shadow_map_bevy_castano(float2 light_local, float depth, int cascade) {
    let shadow_map_size = float2(textureDimensions(shadow_texture));
    let inv_shadow_map_size = 1.0 / shadow_map_size;
    let uv = light_local * shadow_map_size;
    var base_uv = floor(uv + 0.5);
    let ss = uv.x + 0.5 - base_uv.x;
    let tt = uv.y + 0.5 - base_uv.y;
    base_uv = (base_uv - 0.5) * inv_shadow_map_size;

    let uw0 = 4.0 - 3.0 * ss;
    let uw1 = 7.0;
    let uw2 = 1.0 + 3.0 * ss;
    let u0 = (3.0 - 2.0 * ss) / uw0 - 2.0;
    let u1 = (3.0 + ss) / uw1;
    let u2 = ss / uw2 + 2.0;

    let vw0 = 4.0 - 3.0 * tt;
    let vw1 = 7.0;
    let vw2 = 1.0 + 3.0 * tt;
    let v0 = (3.0 - 2.0 * tt) / vw0 - 2.0;
    let v1 = (3.0 + tt) / vw1;
    let v2 = tt / vw2 + 2.0;

    var sum = 0.0;
    sum += uw0 * vw0 * sample_shadow_map_bevy_hardware(base_uv + float2(u0, v0) * inv_shadow_map_size, depth, cascade);
    sum += uw1 * vw0 * sample_shadow_map_bevy_hardware(base_uv + float2(u1, v0) * inv_shadow_map_size, depth, cascade);
    sum += uw2 * vw0 * sample_shadow_map_bevy_hardware(base_uv + float2(u2, v0) * inv_shadow_map_size, depth, cascade);
    sum += uw0 * vw1 * sample_shadow_map_bevy_hardware(base_uv + float2(u0, v1) * inv_shadow_map_size, depth, cascade);
    sum += uw1 * vw1 * sample_shadow_map_bevy_hardware(base_uv + float2(u1, v1) * inv_shadow_map_size, depth, cascade);
    sum += uw2 * vw1 * sample_shadow_map_bevy_hardware(base_uv + float2(u2, v1) * inv_shadow_map_size, depth, cascade);
    sum += uw0 * vw2 * sample_shadow_map_bevy_hardware(base_uv + float2(u0, v2) * inv_shadow_map_size, depth, cascade);
    sum += uw1 * vw2 * sample_shadow_map_bevy_hardware(base_uv + float2(u1, v2) * inv_shadow_map_size, depth, cascade);
    sum += uw2 * vw2 * sample_shadow_map_bevy_hardware(base_uv + float2(u2, v2) * inv_shadow_map_size, depth, cascade);
    return sum * (1.0 / 144.0);
}

float sample_cascade_shadow_legacy(float3 world_position, float3 normal, int cascade) {
    let clip = mul(float4(world_position, 1.0), shadow_settings.view_proj[uint(cascade)]);
    if ((clip.w <= 0.0)) { return 1.0; }
    let ndc = clip.xyz / clip.w;
    let uv = float2(ndc.x * 0.5 + 0.5, -ndc.y * 0.5 + 0.5);
    if ((uv.x <= 0.0 || uv.x >= 1.0 || uv.y <= 0.0 || uv.y >= 1.0 || ndc.z <= 0.0 || ndc.z >= 1.0)) {
        return 1.0;
    }
    let light_direction = normalize(shadow_settings.light_direction_enabled.xyz);
    let receiver_normal = normalize(normal);
    let slope = 1.0 - max(dot(receiver_normal, -light_direction), 0.0);
    let bias = shadow_settings.params.y * (1.0 + slope * 4.0);
    let texel = 1.0 / max(shadow_settings.params.x, 1.0);
    var visibility = 0.0;
    for (int y = -1; y <= 1; y += 1) {
        for (int x = -1; x <= 1; x += 1) {
            let offset = float2(float(x), float(y)) * texel;
            visibility += textureSampleCompareLevel(shadow_texture, shadow_sampler, uv + offset, cascade, ndc.z - bias);
        }
    }
    return visibility / 9.0;
}

float sample_cascade_shadow_bevy(float3 world_position, float3 normal, int cascade) {
    let light_direction = normalize(shadow_settings.light_direction_enabled.xyz);
    let texel_size = shadow_settings.cascade_texel_sizes[uint(cascade)];
    let normal_offset = shadow_settings.bevy_params.y * texel_size * normal;
    let depth_offset = shadow_settings.bevy_params.x * -light_direction;
    let clip = mul(float4(world_position + normal_offset + depth_offset, 1.0), shadow_settings.view_proj[uint(cascade)]);
    if ((clip.w <= 0.0)) { return 1.0; }
    let ndc = clip.xyz / clip.w;
    if ((any(ndc.xy < float2(-1.0)) || ndc.z < 0.0 || any(ndc > float3(1.0)))) { return 1.0; }
    let uv = ndc.xy * float2(0.5, -0.5) + float2(0.5, 0.5);
    if (shadow_settings.params.w > 1.5) {
        return sample_shadow_map_bevy_castano(uv, ndc.z, cascade+5);
    }
    return min(sample_shadow_map_bevy_castano(uv, ndc.z, cascade), sample_shadow_map_bevy_castano(uv, ndc.z, cascade+5));
}

float shader_sun_sky_admission(float3 world_position, int cascade) {
    if (shadow_settings.params.w > 1.5) { return 1.0; }
    let mode = shadow_settings.camera_forward.w;
    if ((mode < 0.5)) {
        return 1.0;
    }
    let clip = mul(float4(world_position, 1.0), shadow_settings.view_proj[uint(cascade)]);
    if ((clip.w <= 0.0)) {
        return 0.0;
    }
    let ndc = clip.xyz / clip.w;

    if ((any(abs(ndc.xy) > float2(1.0)))) {
        return 1.0;
    }
    let uv = ndc.xy * float2(0.5, -0.5) + float2(0.5, 0.5);
    let dims = int2(textureDimensions(sky_admission_texture));
    let pixel = clamp(int2(uv * float2(dims)), int2(0), dims - int2(1));
    let sky_depth = textureLoad(sky_admission_texture, pixel, cascade, 0);
    let bevy_mode = shadow_settings.params.w > 0.5;
    let clear_depth = djk_select(1.0, 0.0, bevy_mode);
    if ((abs(sky_depth - clear_depth) < 0.000001)) {
        return 0.0;
    }
    let receiver_depth = 0.5 + atan(ndc.z) / 3.14159265358979323846;
    let epsilon = 0.0005;
    return djk_select(
    djk_select(0.0, 1.0, sky_depth <= receiver_depth + epsilon),
    djk_select(0.0, 1.0, sky_depth >= receiver_depth - epsilon),
    bevy_mode
    );
}

float cascaded_shadow_visibility(float3 world_position, float3 normal) {
    if ((camera.render_flags.x != 0u || shadow_settings.light_direction_enabled.w < 0.5)) {
        return 1.0;
    }
    let camera_depth = max(dot(world_position - camera.camera_pos_time.xyz, normalize(shadow_settings.camera_forward.xyz)), 0.0);
    let bevy_mode = shadow_settings.params.w > 0.5;
    let cascade_count = int(shadow_settings.bevy_params.w + 0.5);
    var cascade = 0;
    if ((camera_depth > shadow_settings.split_depths.x)) { cascade = 1; }
    if ((camera_depth > shadow_settings.split_depths.y)) { cascade = 2; }
    if ((camera_depth > shadow_settings.split_depths.z)) { cascade = 3; }
    if ((cascade >= cascade_count || camera_depth > shadow_settings.split_depths[uint(cascade)])) { return 1.0; }

    if ((bevy_mode)) {
        var visibility = sample_cascade_shadow_bevy(world_position, normal, cascade);
        let next_cascade = cascade + 1;
        if ((next_cascade < cascade_count)) {
            let this_far_bound = shadow_settings.split_depths[uint(cascade)];
            let next_near_bound = (1.0 - shadow_settings.bevy_params.z) * this_far_bound;
            if ((camera_depth >= next_near_bound)) {
                let next_visibility = sample_cascade_shadow_bevy(world_position, normal, next_cascade);
                visibility = lerp(visibility, next_visibility, (camera_depth - next_near_bound) / (this_far_bound - next_near_bound));
            }
        }
        return visibility * shader_sun_sky_admission(world_position, cascade);
    }

    var visibility = sample_cascade_shadow_legacy(world_position, normal, cascade);
    if ((cascade < 2 && cascade + 1 < cascade_count)) {
        let split = shadow_settings.split_depths[uint(cascade)];
        let blend_width = max(split * 0.08, 64.0);
        let blend = smoothstep(split - blend_width, split, camera_depth);
        if ((blend > 0.0)) {
            let next_visibility = sample_cascade_shadow_legacy(world_position, normal, cascade + 1);
            visibility = lerp(visibility, next_visibility, blend);
        }
    }
    return visibility * shader_sun_sky_admission(world_position, cascade);
}

struct RiverOut {
    float4 clip : SV_Position;
    [[vk::location(0)]] float2 uv : TEXCOORD0;
    [[vk::location(1)]] float3 world : TEXCOORD1;
    [[vk::location(2)]] nointerpolation float4 eye_water : TEXCOORD2;
};

// Bed clamp, vertex half (not Unreal; river_view.time.w). Mesh vertices sit
// between cells and average them, so at a pourover the vertex between the
// upper and lower water dips under the lip. Where the wet cells around a
// vertex differ by more than one cell width (steeper than 45 degrees), lift it
// to the highest of them: the sheet then falls in front of the lip.
// Samples are cell-centred zero-load loads, as river_live_field's.
float river_lip_lift(float4 a, float4 b, float4 c, float4 d, float bilinear_height, float dx) {
    if (river_view.time.w < 0.5) { return 0.0; }
    var high = -3.0e38;
    var low = 3.0e38;
    for (var i = 0; i < 4; i++) {
        var s = a;
        if (i == 1) { s = b; } else if (i == 2) { s = c; } else if (i == 3) { s = d; }
        if (s.y > 1e-8) {
            high = max(high, s.x);
            low = min(low, s.x);
        }
    }
    if (high > low + dx) { return max(high - bilinear_height, 0.0); }
    return 0.0;
}

float river_window_lip_lift(float2 uv) {
    let dimensions = float2(textureDimensions(sim_grid, 0));
    let position = uv * dimensions - float2(0.5);
    let cell = int2(floor(position));
    let f = position - float2(cell);
    let a = river_zero_load(sim_grid, cell);
    let b = river_zero_load(sim_grid, cell + int2(1, 0));
    let c = river_zero_load(sim_grid, cell + int2(0, 1));
    let d = river_zero_load(sim_grid, cell + int2(1, 1));
    let bilinear = lerp(lerp(a, b, f.x), lerp(c, d, f.x), f.y).x;
    return river_lip_lift(a, b, c, d, bilinear, body.grid.x / max(body.grid.z, 1.0));
}

// Live-grid WPO: SimGridRT height plus the advected FFT wave height on the
// reset grid mesh (unrotated actor: local Z is world Z).
[shader("vertex")]
RiverOut vs([[vk::location(0)]] float3 position : TEXCOORD0, [[vk::location(3)]] float2 uv : TEXCOORD3) {
    return river_window_vertex(position, uv);
}

// The window grid as instanced blocks of river_blocks (only blocks that can
// show water). Each vertex is rebuilt exactly as grid_mesh.wgsl
// create_vertices writes it; corners past the grid edge clamp onto it, so
// those quads collapse to zero area.
[[vk::binding(15, 1)]] StructuredBuffer<uint> river_blocks : register(t15, space1);

uint djk_length_river_blocks() { uint n, stride; river_blocks.GetDimensions(n,stride); return n; }

static const uint RIVER_BLOCK = 16u;

// r_riverAdaptiveMesh's templates offset their indices by
// template * RIVER_BLOCK_VERTICES (river_blocks.rs); the block list holds
// one bucket of every block per template. A's template is bucket 0.
static const uint RIVER_BLOCK_VERTICES = (RIVER_BLOCK + 1u) * (RIVER_BLOCK + 1u);

[shader("vertex")]
RiverOut vs_block(uint vertex_id : SV_VulkanVertexID, uint instance : SV_VulkanInstanceID) {
    let cells = uint2(body.grid.zw + float2(0.5));
    let blocks = (cells + uint2(RIVER_BLOCK - 1u)) / RIVER_BLOCK;
    let bucket = vertex_id / RIVER_BLOCK_VERTICES;
    let vertex = vertex_id % RIVER_BLOCK_VERTICES;
    let packed = river_blocks[bucket * blocks.x * blocks.y + instance];
    let block = uint2(packed & 0xFFFFu, packed >> 16u);
    let local = uint2(vertex % (RIVER_BLOCK + 1u), vertex / (RIVER_BLOCK + 1u));
    let corner = min(block * RIVER_BLOCK + local, cells);
    let uv = float2(corner) / float2(cells);
    let position = float3((uv - float2(0.5)) * body.grid.xy, 0.0);
    return river_window_vertex(position, uv);
}

RiverOut river_window_vertex(float3 position, float2 uv) {
    let up = float3(0.0, 0.0, 1.0);
    let camera_distance = distance(body.origin.xyz + position, river_view.eye.xyz);
    let world = body.origin.xyz + river_live_grid_wpo(sim_grid, normals_rt, normal_sampler, ocean_detail, ocean_sampler, uv,
    body.origin.xy + position.xy, camera_distance, river_view.time.x, position, up, river_motion(river_view.time.z),
    river_wpo_advection(), river_wave_height(), false) + up * river_window_lip_lift(uv);
    let map = world / RIVER_CM_PER_UNIT;
    RiverOut djk_out = (RiverOut)0;
    djk_out.clip = mul(float4(map.x, map.z, -map.y, 1.0), camera.view_proj);
    djk_out.uv = uv;
    djk_out.world = world;
    djk_out.eye_water = river_eye_cached;
    return djk_out;
}

// ConvertFromDeviceZ for the finite reversed-Z projection, in cm.
float river_scene_depth(float device_z) {
    let near = river_view.forward.w;
    let far = river_view.eye.w;
    return near * far / (device_z * (far - near) + near) * RIVER_CM_PER_UNIT;
}

// SampleSceneDepthWithoutWaterBilateral. The refraction-mask pass is not
// ported: every texel reads as water with a full refraction mask.
RiverSlwBilateral river_gather_behind(float2 uv, float2 size, float water_depth, float slope) {
    let z = textureGather(scene_depth, scene_sampler, uv + (0.5 / 256.0) / size);
    let depth = float4(river_scene_depth(z.x), river_scene_depth(z.y), river_scene_depth(z.z), river_scene_depth(z.w));
    return river_slw_bilateral(uv, size, depth, float4(1.0), water_depth, slope);
}

// TransformWorldVectorToView: x screen right, y screen up, z forward.
float3 river_to_view(float3 v) {
    return float3(dot(v, river_view.right.xyz), dot(v, river_view.up.xyz), dot(v, river_view.forward.xyz));
}

// The map shader's colour and clarity, with the player's River edits on top.
RiverSlwCoefficients river_source_hint(RiverSlwCoefficients c) {
    var hinted = c;
    hinted.scattering = authored.source_scattering.rgb * authored.ninja_scattering.rgb;
    hinted.absorption = authored.source_absorption.rgb * authored.ninja_absorption.rgb;
    return hinted;
}

[shader("fragment")]
float4 fs(RiverOut input, bool front : SV_IsFrontFace) : SV_Target0 {
    return river_window_shade(input, front, false);
}

[shader("fragment")]
float4 fs_fused(RiverOut input, bool front : SV_IsFrontFace) : SV_Target0 {
    return river_window_shade(input, front, true);
}

// Both window passes sample the same material normal before clipping.
float3 river_window_graph_normal(RiverOut input, RiverFoam foam, float simulation_mask) {
    return river_live_grid_normal_lod(sim_grid, normals_rt, normal_sampler, ocean_detail, ocean_sampler, input.uv, input.world.xy, river_view.time.x,
    river_motion(river_view.time.z), river_wpo_advection(), river_detail_advection(), river_wave_height(),
    foam.normal, foam.total, river_foam_settings().shading.x, simulation_mask, river_view.material_lod.xy);
}

float4 river_window_shade(RiverOut input, bool front, bool fused) {
    let eye = river_view.eye.xyz;
    let pixel_depth = dot(input.world - eye, river_view.forward.xyz);

    let slope = max(abs(ddx_fine(pixel_depth)), abs(ddy_fine(pixel_depth)));



    let fluid = river_live_field(sim_grid, input.uv);
    let masks = river_surface_masks(river_edge_depth(sim_grid, input.uv, fluid.y), 1.0, input.uv, float2(textureDimensions(sim_grid, 0)), 1.0, pixel_depth, 3.0e38);




    let ninja_on = body.origin.w > 0.5;
    let foam = djk_make_RiverFoam(float3(0.0, 0.0, 1.0), 0.0, 0.0, 0.0, 0.0, float3(0.0));

    var graph_normal = river_window_graph_normal(input, foam, masks.simulation_mask);
    river_ninja = djk_make_RiverNinjaSurface(0.0, float3(0.0, 0.0, 1.0), float3(0.0), 0.0, 0.0, 0.0, 1.0);
    if (ninja_on) {
        river_ninja = ninja_river_shade(input.uv, input.world, eye, pixel_depth, river_view.right.w, djk_select(-1.0, 1.0, front));
        graph_normal = river_ninja_world_normal(graph_normal, river_ninja.normal);
    }
    if (masks.material_mask < 0.3333) {
        discard;
    }



    if (input.eye_water.z > 0.5) {
        return river_hybrid_underside(input, graph_normal, foam);
    }
    if (ninja_on && river_view.ninja_debug.x == 5u) {
        let wetmap = textureSampleLevel(ninja_vd, ninja_clamp, input.uv, 0.0).a;
        return float4(float3(wetmap), 1.0);
    }


    var ambient = float4(0.0);
    var directed = float4(0.0);
    if (river_view.sun_illuminance.w <= 0.5) {
        ambient = textureSampleLevel(ambient_texture, ambient_sampler, input.uv, 0.0);
        directed = textureSampleLevel(directed_texture, ambient_sampler, input.uv, 0.0);
    }
    let base = river_base_pass(input.clip, input.world, front, graph_normal, foam, pixel_depth, slope, ambient, directed);
    if (fused) {
        let reflection = river_composite_pass(input.clip, input.world, front, graph_normal, foam, pixel_depth, slope);
        return float4(base.rgb + reflection.rgb, base.a);
    }
    return base;
}

// The Single Layer Water base pass after the material graph, shared by the
// camera window (fs) and the water-mesh quadtree tiles (fs_far). `ambient`
// and `directed` are the classic indirect field at this pixel.
float4 river_base_pass(float4 clip, float3 world, bool front, float3 graph_normal, RiverFoam foam, float pixel_depth, float slope, float4 ambient, float4 directed) {
    let eye = river_view.eye.xyz;

    let two_sided_sign = djk_select(-1.0, 1.0, front);
    let n = graph_normal * two_sided_sign;
    let v = normalize(eye - world);
    let n_dot_v = dot(n, v);
    let p = river_slw_parameters();
    let surface = river_slw_surface(p, n_dot_v, two_sided_sign, pixel_depth);

    var attributes = river_foam_attributes(
    djk_make_RiverFoamAttributes(surface.base_color, surface.roughness, surface.specular, surface.opacity), foam, river_foam_settings());
    RiverSlwCoefficients coefficients = (RiverSlwCoefficients)0;
    if (river_ninja.enabled > 0.5) {


        attributes = river_ninja_attributes(n_dot_v, p.fresnel.x);
        coefficients = ninja_river_volume_coefficients();
        coefficients.scattering *= authored.ninja_scattering.xyz;
        coefficients.absorption *= authored.ninja_absorption.xyz;
        coefficients.phase_g = clamp(coefficients.phase_g + authored.ninja_scattering.w, -0.99, 0.99);
    } else {


        coefficients = river_slw_coefficients(p, foam.scattering, float2(0.0), two_sided_sign);
    }
    if (authored.source_scattering.w > 0.5) { coefficients = river_source_hint(coefficients); }

    let roughness = attributes.roughness;
    let specular = attributes.specular;
    let coverage = saturate(attributes.opacity);
    let water_visibility = 1.0 - coverage;
    let specular_color = float3(0.08 * specular);
    let diffuse_color = attributes.base_color * (1.0 - surface.metallic) * coverage;
    let gf = textureSampleLevel(preintegrated_gf, gf_sampler, float2(max(0.0, n_dot_v), roughness), 0.0).rg;
    let env_brdf = river_slw_env_brdf(specular_color, gf);


    float3 indirect = (float3)0;
    if (river_view.sun_illuminance.w > 0.5) {
        indirect = river_slw_sky_indirect(env_irradiance(env_map, env_sampler, env, river_slw_render_vector(n)));
    } else {
        indirect = river_slw_classic_indirect(ambient, directed, n);
    }


    let l = river_view.sun_direction.xyz;
    let sun = river_view.sun_illuminance.rgb;
    let map_position = world / RIVER_CM_PER_UNIT;
    let shadow = cascaded_shadow_visibility(
    float3(map_position.x, map_position.z, -map_position.y), river_slw_render_vector(n));
    let direct = river_slw_direct(n, v, l, diffuse_color, specular_color, roughness);
    var color = diffuse_color * indirect + (direct.diffuse + direct.specular) * sun * shadow;


    let size = float2(textureDimensions(scene_depth));
    let uv_min = 0.55 / size;
    let uv_max = (size - 0.55) / size;
    let viewport_uv = clamp(clip.xy / size, uv_min, uv_max);
    let ior = river_slw_ior(specular);
    let pixel = river_gather_behind(viewport_uv, size, pixel_depth, slope);
    let view_normal = normalize(river_to_view(n));
    float2 distortion = (float2)0;
    if (river_ninja.enabled > 0.5) {
        if (river_view.ninja_debug.x != 3u) {
            distortion = river_slw_ior_uv_distortion(view_normal, river_ninja.refraction_ior,
            river_view.distortion, pixel.scene_depth, pixel_depth);
        }
    } else {
        distortion = river_slw_uv_distortion(view_normal, river_to_view(float3(0.0, 0.0, 1.0)),
        surface.refraction, float2(1.0), river_view.distortion, pixel.scene_depth, pixel_depth);
    }
    let distorted_uv = clamp(viewport_uv + distortion, uv_min, uv_max);
    let distorted = river_gather_behind(distorted_uv, size, pixel_depth, slope);
    var behind_depth = distorted.scene_depth;
    var weights = distorted.weights * distorted.refraction_mask;
    var behind_uv = distorted_uv;
    if (all(distorted.weights == float4(0.0))) {
        behind_depth = pixel.scene_depth;
        weights = pixel.weights * pixel.refraction_mask;
        behind_uv = viewport_uv;
    }
    let behind_luminance = float3(
    dot(textureGather(0, scene_color, scene_sampler, behind_uv), weights),
    dot(textureGather(1, scene_color, scene_sampler, behind_uv), weights),
    dot(textureGather(2, scene_color, scene_sampler, behind_uv), weights));

    let behind_z = eye.z + (world.z - eye.z) * (behind_depth / max(pixel_depth, 1e-4));
    let volume = river_slw_volume(coefficients, pixel_depth, behind_depth, behind_luminance, 1.0, world.z, behind_z,
    v, n, ior, l, sun, indirect * RIVER_PI, env_brdf, shadow, float3(1.0), water_visibility);
    color += volume.luminance;
    if (river_ninja.enabled > 0.5 && river_view.ninja_debug.x == 4u) {
        color -= volume.in_scattering;
    }
    return float4(color, 1.0);
}
