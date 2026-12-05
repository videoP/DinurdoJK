// WP04 source candidate, offline assembled before translation.
// Direct declaration candidate; host composition must be matched
#include "../translated/wp04_compat.slang"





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
};

[[vk::binding(0, 0)]] ConstantBuffer<CameraUniform> camera : register(b0, space0);
[[vk::binding(0, 1)]] ConstantBuffer<RiverBody> body : register(b0, space1);
[[vk::binding(1, 1)]] Texture2D<float4> sim_grid : register(t1, space1);
[[vk::binding(2, 1)]] Texture2D<float4> normals_rt : register(t2, space1);
[[vk::binding(3, 1)]] SamplerState normal_sampler : register(s3, space1);
[[vk::binding(4, 1)]] Texture2D<float4> ambient_texture : register(t4, space1);
[[vk::binding(5, 1)]] Texture2D<float4> directed_texture : register(t5, space1);
[[vk::binding(6, 1)]] SamplerState ambient_sampler : register(s6, space1);
[[vk::binding(7, 1)]] Texture2D<float4> foam_rt : register(t7, space1);
[[vk::binding(8, 1)]] SamplerState foam_rt_sampler : register(s8, space1);



[[vk::binding(16, 1)]] Texture2D<float4> ninja_vd : register(t16, space1);
[[vk::binding(17, 1)]] Texture2D<float4> ninja_pd : register(t17, space1);
[[vk::binding(18, 1)]] Texture2D<float4> ninja_distance : register(t18, space1);
[[vk::binding(19, 1)]] Texture2D<float4> ninja_flow_map : register(t19, space1);
[[vk::binding(20, 1)]] Texture2D<float4> ninja_roughness_map : register(t20, space1);
[[vk::binding(21, 1)]] SamplerState ninja_clamp : register(s21, space1);
[[vk::binding(22, 1)]] SamplerState ninja_wrap : register(s22, space1);
[[vk::binding(23, 1)]] Texture3D<float4> ninja_caustics : register(t23, space1);
struct RiverNinjaSurface {
    float enabled;
    float3 normal;
    float3 base_color;
    float roughness;
    float opacity;
    float specular;
    float refraction_ior;
};static RiverNinjaSurface river_ninja = (RiverNinjaSurface)0;


float3 river_ninja_world_normal(float3 base, float3 t) {
    let n = normalize(base);
    let tangent = normalize(float3(1.0, 0.0, 0.0) - n * n.x);
    let bitangent = cross(n, tangent);
    return normalize((t.x * tangent + t.y * bitangent) * authored.ninja_albedo.w + t.z * n);
}
[[vk::binding(0, 2)]] Texture2DArray<float> shadow_texture : register(t0, space2);
[[vk::binding(1, 2)]] SamplerComparisonState shadow_sampler : register(s1, space2);
[[vk::binding(2, 2)]] ConstantBuffer<ShadowSettings> shadow_settings : register(b2, space2);
[[vk::binding(7, 2)]] Texture2DArray<float> sky_admission_texture : register(t7, space2);
[[vk::binding(0, 3)]] ConstantBuffer<RiverView> river_view : register(b0, space3);
[[vk::binding(1, 3)]] Texture2D<float4> scene_color : register(t1, space3);
[[vk::binding(2, 3)]] Texture2D<float> scene_depth : register(t2, space3);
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
    float4 ninja_optics;
    float4 ninja_distance_color;
    float4 ninja_caustics_color;
    float4 ninja_scattering;
    float4 ninja_absorption;
    float4 ninja_albedo;
    float4 ninja_foam_color;
    float4 ninja_water_highlights;
    float4 ninja_foam_highlights;
};[[vk::binding(9, 1)]] ConstantBuffer<RiverAuthored> authored : register(b9, space1);
[[vk::binding(11, 3)]] Texture2D<float4> reflection_hzb : register(t11, space3);

RiverFoamAttributes river_ninja_attributes(float n_dot_v, float fresnel_exponent) {
    let fresnel = river_slw_fresnel(n_dot_v, fresnel_exponent);
    let water = authored.ninja_water_highlights;
    let foam = authored.ninja_foam_highlights;
    let coverage = saturate(river_ninja.opacity * authored.ninja_foam_color.w * foam.z);
    let roughness = saturate(river_ninja.roughness + lerp(water.x, water.y, fresnel) + foam.x * coverage);
    let specular = saturate(river_ninja.specular * lerp(water.z, water.w, fresnel) * lerp(1.0, foam.y, coverage));
    return RiverFoamAttributes(river_ninja.base_color, roughness, specular, coverage);
}

static const float RIVER_CM_PER_UNIT = 2.5;




float sample_shadow_map_bevy_hardware(float2 light_local, float depth, int cascade) {
    return wp_compare_level(shadow_texture, shadow_sampler, light_local, cascade, depth);
}



float sample_shadow_map_bevy_castano(float2 light_local, float depth, int cascade) {
    let shadow_map_size = float2(wp_dims(shadow_texture));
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
    if (clip.w <= 0.0) { return 1.0; }
    let ndc = clip.xyz / clip.w;
    let uv = float2(ndc.x * 0.5 + 0.5, -ndc.y * 0.5 + 0.5);
    if (uv.x <= 0.0 || uv.x >= 1.0 || uv.y <= 0.0 || uv.y >= 1.0 || ndc.z <= 0.0 || ndc.z >= 1.0) {
        return 1.0;
    }
    let light_direction = normalize(shadow_settings.light_direction_enabled.xyz);
    let receiver_normal = normalize(normal);
    let slope = 1.0 - max(dot(receiver_normal, -light_direction), 0.0);
    let bias = shadow_settings.params.y * (1.0 + slope * 4.0);
    let texel = 1.0 / max(shadow_settings.params.x, 1.0);
    var visibility = 0.0;
    for (var y: int = -1; y <= 1; y += 1) {
        for (var x: int = -1; x <= 1; x += 1) {
            let offset = float2(float(x), float(y)) * texel;
            visibility += wp_compare_level(shadow_texture, shadow_sampler, uv + offset, cascade, ndc.z - bias);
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
    if (clip.w <= 0.0) { return 1.0; }
    let ndc = clip.xyz / clip.w;
    if (any(ndc.xy < float2(-1.0)) || ndc.z < 0.0 || any(ndc > float3(1.0))) { return 1.0; }
    let uv = ndc.xy * float2(0.5, -0.5) + float2(0.5, 0.5);
    if (shadow_settings.params.w > 1.5) {
        return sample_shadow_map_bevy_castano(uv, ndc.z, cascade+5);
    }
    return min(sample_shadow_map_bevy_castano(uv, ndc.z, cascade), sample_shadow_map_bevy_castano(uv, ndc.z, cascade+5));
}

float shader_sun_sky_admission(float3 world_position, int cascade) {
    if (shadow_settings.params.w > 1.5) { return 1.0; }
    let mode = shadow_settings.camera_forward.w;
    if (mode < 0.5) {
        return 1.0;
    }
    let clip = mul(float4(world_position, 1.0), shadow_settings.view_proj[uint(cascade)]);
    if (clip.w <= 0.0) {
        return 0.0;
    }
    let ndc = clip.xyz / clip.w;
    
    if (any(abs(ndc.xy) > float2(1.0))) {
        return 1.0;
    }
    let uv = ndc.xy * float2(0.5, -0.5) + float2(0.5, 0.5);
    let dims = int2(wp_dims(sky_admission_texture));
    let pixel = clamp(int2(uv * float2(dims)), int2(0), dims - int2(1));
    let sky_depth = wp_load(sky_admission_texture, pixel, cascade, 0);
    let bevy_mode = shadow_settings.params.w > 0.5;
    let clear_depth = select(bevy_mode, 0.0, 1.0);
    if (abs(sky_depth - clear_depth) < 0.000001) {
        return 0.0;
    }
    let receiver_depth = 0.5 + atan(ndc.z) / 3.14159265358979323846;
    let epsilon = 0.0005;
    return select(bevy_mode, select(sky_depth >= receiver_depth - epsilon, 1.0, 0.0), select(sky_depth <= receiver_depth + epsilon, 1.0, 0.0));
}

float cascaded_shadow_visibility(float3 world_position, float3 normal) {
    if (camera.render_flags.x != 0u || shadow_settings.light_direction_enabled.w < 0.5) {
        return 1.0;
    }
    let camera_depth = max(dot(world_position - camera.camera_pos_time.xyz, normalize(shadow_settings.camera_forward.xyz)), 0.0);
    let bevy_mode = shadow_settings.params.w > 0.5;
    let cascade_count = int(shadow_settings.bevy_params.w + 0.5);
    var cascade = 0;
    if (camera_depth > shadow_settings.split_depths.x) { cascade = 1; }
    if (camera_depth > shadow_settings.split_depths.y) { cascade = 2; }
    if (camera_depth > shadow_settings.split_depths.z) { cascade = 3; }
    if (cascade >= cascade_count || camera_depth > shadow_settings.split_depths[uint(cascade)]) { return 1.0; }

    if (bevy_mode) {
        var visibility = sample_cascade_shadow_bevy(world_position, normal, cascade);
        let next_cascade = cascade + 1;
        if (next_cascade < cascade_count) {
            let this_far_bound = shadow_settings.split_depths[uint(cascade)];
            let next_near_bound = (1.0 - shadow_settings.bevy_params.z) * this_far_bound;
            if (camera_depth >= next_near_bound) {
                let next_visibility = sample_cascade_shadow_bevy(world_position, normal, next_cascade);
                visibility = lerp(visibility, next_visibility, (camera_depth - next_near_bound) / (this_far_bound - next_near_bound));
            }
        }
        return visibility * shader_sun_sky_admission(world_position, cascade);
    }

    var visibility = sample_cascade_shadow_legacy(world_position, normal, cascade);
    if (cascade < 2 && cascade + 1 < cascade_count) {
        let split = shadow_settings.split_depths[uint(cascade)];
        let blend_width = max(split * 0.08, 64.0);
        let blend = smoothstep(split - blend_width, split, camera_depth);
        if (blend > 0.0) {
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
    let dimensions = float2(wp_dims(sim_grid, 0));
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



[shader("vertex")]
RiverOut vs([[vk::location(0)]] float3 position : TEXCOORD0, [[vk::location(3)]] float2 uv : TEXCOORD3) {
    return river_window_vertex(position, uv);
}





[[vk::binding(15, 1)]] StructuredBuffer<uint> river_blocks : register(t15, space1);
static const uint RIVER_BLOCK = 16u;



static const uint RIVER_BLOCK_VERTICES = (RIVER_BLOCK + 1u) * (RIVER_BLOCK + 1u);
[shader("vertex")]
RiverOut vs_block(uint vertex_id : SV_VertexID, uint instance : SV_InstanceID) {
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
    var wp_out: RiverOut = (RiverOut)0;
    wp_out.clip = mul(float4(map.x, map.z, -map.y, 1.0), camera.view_proj);
    wp_out.uv = uv;
    wp_out.world = world;
    wp_out.eye_water = river_eye_cached;
    return wp_out;
}


float river_scene_depth(float device_z) {
    let near = river_view.forward.w;
    let far = river_view.eye.w;
    return near * far / (device_z * (far - near) + near) * RIVER_CM_PER_UNIT;
}



RiverSlwBilateral river_gather_behind(float2 uv, float2 size, float water_depth, float slope) {
    let z = wp_gather(scene_depth, scene_sampler, uv + (0.5 / 256.0) / size);
    let depth = float4(river_scene_depth(z.x), river_scene_depth(z.y), river_scene_depth(z.z), river_scene_depth(z.w));
    return river_slw_bilateral(uv, size, depth, float4(1.0), water_depth, slope);
}


float3 river_to_view(float3 v) {
    return float3(dot(v, river_view.right.xyz), dot(v, river_view.up.xyz), dot(v, river_view.forward.xyz));
}

[shader("fragment")]
[[vk::location(0)]] float4 fs(RiverOut wp_input, bool front : SV_IsFrontFace) : SV_Target0 {
    return river_window_shade(wp_input, front, false);
}
[shader("fragment")]
[[vk::location(0)]] float4 fs_fused(RiverOut wp_input, bool front : SV_IsFrontFace) : SV_Target0 {
    return river_window_shade(wp_input, front, true);
}

float3 river_window_graph_normal(RiverOut wp_input, RiverFoam foam, float simulation_mask) {
    return river_live_grid_normal_lod(sim_grid, normals_rt, normal_sampler, ocean_detail, ocean_sampler, wp_input.uv, wp_input.world.xy, river_view.time.x,
        river_motion(river_view.time.z), river_wpo_advection(), river_detail_advection(), river_wave_height(),
        foam.normal, foam.total, river_foam_settings().shading.x, simulation_mask, river_view.material_lod.xy);
}

float4 river_window_shade(RiverOut wp_input, bool front, bool fused) {
    let eye = river_view.eye.xyz;
    let pixel_depth = dot(wp_input.world - eye, river_view.forward.xyz); 
    
    let slope = max(abs(ddx_fine(pixel_depth)), abs(ddy_fine(pixel_depth)));

    
    
    let fluid = river_live_field(sim_grid, wp_input.uv);
    let masks = river_surface_masks(river_edge_depth(sim_grid, wp_input.uv, fluid.y), 1.0, wp_input.uv, float2(wp_dims(sim_grid, 0)), 1.0, pixel_depth, 3.0e38);

    
    
    
    let ninja_on = body.origin.w > 0.5;
    let foam = RiverFoam(float3(0.0, 0.0, 1.0), 0.0, 0.0, 0.0, 0.0, float3(0.0));
    
    var graph_normal = river_window_graph_normal(wp_input, foam, masks.simulation_mask);
    river_ninja = RiverNinjaSurface(0.0, float3(0.0, 0.0, 1.0), float3(0.0), 0.0, 0.0, 0.0, 1.0);
    var ninja_color_scale = float3(0.0);
    if (ninja_on) {
        river_ninja = ninja_river_shade(wp_input.uv, wp_input.world, eye, pixel_depth, river_view.right.w, select(front, 1.0, -1.0));
        graph_normal = river_ninja_world_normal(graph_normal, river_ninja.normal);
        if (body.origin.w > 1.5 && masks.material_mask >= 0.3333 && wp_input.eye_water.z <= 0.5) {
            
            let scene_z = wp_load(scene_depth, int2(wp_input.clip.xy), 0);
            ninja_color_scale = ninja_river_color_scale(wp_input.uv, wp_input.world, eye, body.grid.xy,
                pixel_depth, river_scene_depth(scene_z), river_view.right.w);
        }
    }
    if (masks.material_mask < 0.3333) {
        discard;
    }

    
    
    if (wp_input.eye_water.z > 0.5) {
        return river_hybrid_underside(wp_input, graph_normal, foam);
    }
    if (ninja_on && river_view.ninja_debug.x == 5u) {
        let wetmap = wp_sample_level(ninja_vd, ninja_clamp, wp_input.uv, 0.0).a;
        return float4(float3(wetmap), 1.0);
    }

    
    var ambient = float4(0.0);
    var directed = float4(0.0);
    if (river_view.sun_illuminance.w <= 0.5) {
        ambient = wp_sample_level(ambient_texture, ambient_sampler, wp_input.uv, 0.0);
        directed = wp_sample_level(directed_texture, ambient_sampler, wp_input.uv, 0.0);
    }
    let base = river_base_pass(wp_input.clip, wp_input.world, front, graph_normal, foam, pixel_depth, slope, ambient, directed, ninja_color_scale);
    if (fused) {
        let reflection = river_composite_pass(wp_input.clip, wp_input.world, front, graph_normal, foam, pixel_depth, slope);
        return float4(base.rgb + reflection.rgb, base.a);
    }
    return base;
}




float4 river_base_pass(float4 clip, float3 world, bool front, float3 graph_normal, RiverFoam foam, float pixel_depth, float slope, float4 ambient, float4 directed, float3 ninja_color_scale) {
    let eye = river_view.eye.xyz;
    
    let two_sided_sign = select(front, 1.0, -1.0);
    let n = graph_normal * two_sided_sign;
    let v = normalize(eye - world);
    let n_dot_v = dot(n, v);
    let p = river_slw_parameters();
    let surface = river_slw_surface(p, n_dot_v, two_sided_sign, pixel_depth);
    
    var attributes = river_foam_attributes(
        RiverFoamAttributes(surface.base_color, surface.roughness, surface.specular, surface.opacity), foam, river_foam_settings());
    var coefficients: RiverSlwCoefficients = (RiverSlwCoefficients)0;
    if (river_ninja.enabled > 0.5) {
        
        
        attributes = river_ninja_attributes(n_dot_v, p.fresnel.x);
        coefficients = ninja_river_volume_coefficients(ninja_color_scale);
        coefficients.scattering *= authored.ninja_scattering.xyz;
        coefficients.absorption *= authored.ninja_absorption.xyz;
        coefficients.phase_g = clamp(coefficients.phase_g + authored.ninja_scattering.w, -0.99, 0.99);
    } else {
        
        
        coefficients = river_slw_coefficients(p, foam.scattering, float2(0.0), two_sided_sign);
    }

    let roughness = attributes.roughness;
    let specular = attributes.specular;
    let coverage = saturate(attributes.opacity); 
    let water_visibility = 1.0 - coverage;
    let specular_color = float3(0.08 * specular); 
    let diffuse_color = attributes.base_color * (1.0 - surface.metallic) * coverage;
    let gf = wp_sample_level(preintegrated_gf, gf_sampler, float2(max(0.0, n_dot_v), roughness), 0.0).rg;
    let env_brdf = river_slw_env_brdf(specular_color, gf);

    
    var indirect: float3 = (float3)0;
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

    
    let size = float2(wp_dims(scene_depth));
    let uv_min = 0.55 / size;
    let uv_max = (size - 0.55) / size;
    let viewport_uv = clamp(clip.xy / size, uv_min, uv_max);
    let ior = river_slw_ior(specular);
    let pixel = river_gather_behind(viewport_uv, size, pixel_depth, slope);
    let view_normal = normalize(river_to_view(n));
    var distortion: float2 = (float2)0;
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
        dot(wp_gather(0, scene_color, scene_sampler, behind_uv), weights),
        dot(wp_gather(1, scene_color, scene_sampler, behind_uv), weights),
        dot(wp_gather(2, scene_color, scene_sampler, behind_uv), weights));
    
    let behind_z = eye.z + (world.z - eye.z) * (behind_depth / max(pixel_depth, 1e-4));
    let volume = river_slw_volume(coefficients, pixel_depth, behind_depth, behind_luminance, 1.0, world.z, behind_z,
        v, n, ior, l, sun, indirect * RIVER_PI, env_brdf, shadow, float3(1.0), water_visibility);
    color += volume.luminance;
    if (river_ninja.enabled > 0.5 && river_view.ninja_debug.x == 4u) {
        color -= volume.in_scattering;
    }
    return float4(color, 1.0);
}


