// WP04 source candidate, offline assembled before translation.
// Direct declaration candidate; host composition must be matched
#include "../translated/wp04_compat.slang"












struct RiverFar {
    float4 origin;
    int4 lattice;
    float4 lod;
    float4 window;
    uint4 format;
};struct RiverFarInstance {
    float4 translation;
    uint4 packed;
    float4 scale;
    float4 ambient;
    float4 directed;
};[[vk::binding(10, 1)]] ConstantBuffer<RiverFar> river_far : register(b10, space1);
[[vk::binding(11, 1)]] StructuredBuffer<int> far_slots : register(t11, space1);
[[vk::binding(12, 1)]] StructuredBuffer<float4> far_surface : register(t12, space1);

[[vk::binding(13, 1)]] StructuredBuffer<uint> far_normals : register(t13, space1);
[[vk::binding(14, 1)]] StructuredBuffer<RiverFarInstance> far_instances : register(t14, space1);


int river_far_index(int2 cell) {
    if (any(cell < int2(0)) || any(cell >= river_far.lattice.xy)) { return -1; }
    let tile = uint2(cell) >> uint2(uint(river_far.lattice.w));
    let slot = far_slots[tile.y * uint(river_far.lattice.z) + tile.x];
    if (slot < 0) { return -1; }
    let size = uint(river_far.lod.w);
    let lane = uint2(cell) & uint2(size - 1u);
    return slot * int(size * size) + int(lane.y * size + lane.x);
}
float4 river_far_load(int2 cell) {
    let i = river_far_index(cell);
    if (i < 0) { return float4(0.0); }
    return far_surface[uint(i)];
}
float3 river_far_normal_load(int2 cell) {
    let i = river_far_index(cell);
    if (i < 0) { return float3(0.0, 0.0, 1.0); }
    if (river_far.format.x != 0u) { return river_unpack_normal(far_normals[uint(i)]); }
    let w = uint(i) * 4u;
    return asfloat(uint3(far_normals[w], far_normals[w + 1u], far_normals[w + 2u]));
}

float4 river_far_field(float2 world_xy) {
    let position = (world_xy - river_far.origin.xy) / river_far.origin.w - float2(0.5);
    let cell = int2(floor(position));
    let f = position - float2(cell);
    let a = river_far_load(cell);
    let b = river_far_load(cell + int2(1, 0));
    let c = river_far_load(cell + int2(0, 1));
    let d = river_far_load(cell + int2(1, 1));
    return lerp(lerp(a, b, f.x), lerp(c, d, f.x), f.y);
}

float4 river_far_edge_row(int2 cell) {
    return float4(river_edge_wet(river_far_load(cell + int2(-1, 0))), river_edge_wet(river_far_load(cell)),
        river_edge_wet(river_far_load(cell + int2(1, 0))), river_edge_wet(river_far_load(cell + int2(2, 0))));
}
float river_far_edge_depth(float2 world_xy, float depth) {
    let position = (world_xy - river_far.origin.xy) / river_far.origin.w - float2(0.5);
    let cell = int2(floor(position));
    let inner = river_edge_wet(river_far_load(cell)) + river_edge_wet(river_far_load(cell + int2(1, 0)))
        + river_edge_wet(river_far_load(cell + int2(0, 1))) + river_edge_wet(river_far_load(cell + int2(1, 1)));
    if (inner > 3.5) { return depth; }
    if (inner < 0.5) { return 0.0; }
    let coverage = river_edge_blend(position - float2(cell), river_far_edge_row(cell + int2(0, -1)),
        river_far_edge_row(cell), river_far_edge_row(cell + int2(0, 1)), river_far_edge_row(cell + int2(0, 2)));
    return select(coverage >= 0.5, depth, 0.0);
}

float3 river_far_base_normal(float2 world_xy) {
    let position = (world_xy - river_far.origin.xy) / river_far.origin.w - float2(0.5);
    let cell = int2(floor(position));
    let f = position - float2(cell);
    let a = river_far_normal_load(cell);
    let b = river_far_normal_load(cell + int2(1, 0));
    let c = river_far_normal_load(cell + int2(0, 1));
    let d = river_far_normal_load(cell + int2(1, 1));
    return lerp(lerp(a, b, f.x), lerp(c, d, f.x), f.y);
}







float river_far_dry_vertex_height(float2 world_xy, float2 quad_size, float own) {
    for (var ring = 0; ring < 3; ring++) {
        let step = quad_size * float(1 << uint(ring));
        var sum = 0.0;
        var count = 0.0;
        for (var y = -1; y <= 1; y++) { for (var x = -1; x <= 1; x++) {
            if (x == 0 && y == 0) { continue; }
            let at = world_xy + float2(float(x), float(y)) * step;
            let cell = int2(floor((at - river_far.origin.xy) / river_far.origin.w));
            let s = river_far_load(cell);
            if (s.y > 1e-8) {
                sum += s.x;
                count += 1.0;
            }
        }}
        if (count > 0.0) { return sum / count; }
    }
    return own;
}

struct RiverFarMorph {
    float3 position;
    float lod_factor;
};RiverFarMorph river_far_morph(float3 original, float2 morph_origin, float lod_level, float lod_scale, float2 quad_size, float height_lod_factor) {
    var position = original;
    let distance_to_vert = distance(position.xy, river_view.eye.xy);
    var lod_factor = saturate(distance_to_vert / (lod_scale * pow(2.0, lod_level)) - 1.0);
    lod_factor = saturate(height_lod_factor + lod_factor);
    let grid4 = 4.0 * quad_size;
    let local = position.xy - morph_origin;
    let offset = frac(local / grid4) - float2(0.5);
    let min_radius = 0.26;
    if (abs(offset.x) < min_radius) { position.x += offset.x * lod_factor * grid4.x; }
    if (abs(offset.y) < min_radius) { position.y += offset.y * lod_factor * grid4.y; }
    return RiverFarMorph(position, lod_factor);
}

struct RiverFarOut {
    float4 clip : SV_Position;
    [[vk::location(0)]] float3 world : TEXCOORD0;
    [[vk::location(1)]] nointerpolation float4 ambient : TEXCOORD1;
    [[vk::location(2)]] nointerpolation float4 directed : TEXCOORD2;
    [[vk::location(3)]] nointerpolation float eye_under : TEXCOORD3;
    [[vk::location(4)]] nointerpolation float2 lod : TEXCOORD4;
};[shader("vertex")]
RiverFarOut vs_far([[vk::location(0)]] float2 position : TEXCOORD0, uint instance_index : SV_InstanceID) {
    let instance = far_instances[instance_index];
    let packed = instance.packed.x;
    let lod_level = float(packed & 0xFFu);
    let should_morph = ((packed >> 8u) & 1u) != 0u && river_far.lod.y > 0.5;
    let can_morph_twice = ((packed >> 9u) & 1u) != 0u;
    let density = (packed >> 10u) & 0x1Fu;
    
    let quads = max(1u, uint(river_far.lod.z) >> density);
    let scale = instance.scale.xy;
    let quad_size = scale / float(quads);
    var p = float3(position * scale, 0.0) + instance.translation.xyz;
    if (should_morph) {
        let corner = instance.translation.xy - scale * 0.5;
        var m = river_far_morph(p, corner, lod_level, river_far.lod.x, quad_size, instance.scale.z);
        if (m.lod_factor >= 1.0 && can_morph_twice) {
            m = river_far_morph(m.position, corner, lod_level + 1.0, river_far.lod.x, quad_size * 2.0, 0.0);
        }
        p = m.position;
    }
    
    
    let world_xy = p.xy;
    let up = float3(0.0, 0.0, 1.0);
    let rest = float3(world_xy, river_far.origin.z);
    let camera_distance = distance(rest, river_view.eye.xyz);
    var fluid = river_far_field(world_xy);
    if (fluid.y <= 1e-8) {
        fluid.x = river_far_dry_vertex_height(world_xy, quad_size, fluid.x);
    }
    let normal = river_far_base_normal(world_xy);
    let detail = river_wave_vertex(ocean_detail, ocean_sampler, world_xy, fluid.zw, normal, river_view.time.x, river_wpo_advection());
    let wave_height = river_advected_height(detail.a, length(fluid.zw), camera_distance, river_wave_height());
    var world = river_grid_displacement(fluid, normal, wave_height, rest, up, river_motion(river_view.time.z), false);
    
    {
        let position = (world_xy - river_far.origin.xy) / river_far.origin.w - float2(0.5);
        let cell = int2(floor(position));
        let a = river_far_load(cell);
        let b = river_far_load(cell + int2(1, 0));
        let c = river_far_load(cell + int2(0, 1));
        let d = river_far_load(cell + int2(1, 1));
        world += up * river_lip_lift(a, b, c, d, fluid.x, river_far.origin.w);
    }
    let map = world / RIVER_CM_PER_UNIT;
    var wp_out: RiverFarOut = (RiverFarOut)0;
    wp_out.clip = mul(float4(map.x, map.z, -map.y, 1.0), camera.view_proj);
    wp_out.world = world;
    wp_out.lod = float2(lod_level, float(density));
    wp_out.ambient = instance.ambient;
    wp_out.directed = instance.directed;
    
    let at_eye = river_far_field(river_view.eye.xy);
    let surface = river_far.origin.z + at_eye.x;
    wp_out.eye_under = select(at_eye.y > 1e-8 && river_view.eye.z < surface && river_view.eye.z > surface - at_eye.y, 1.0, 0.0);
    return wp_out;
}



struct RiverFarPixel {
    float3 graph_normal;
    float material_mask;
    bool outside_window;
};RiverFarPixel river_far_pixel(float3 world, float pixel_depth, RiverFoam foam) {
    let world_xy = world.xy;
    let time = river_view.time.x;
    let fluid = river_far_field(world_xy);
    
    let masks = river_surface_masks(river_far_edge_depth(world_xy, fluid.y), 1.0, float2(0.5), float2(1.0e6), 1.0, pixel_depth, 3.0e38);
    let base = river_far_base_normal(world_xy);
    let wpo = river_wave_fragment_lod(ocean_detail, ocean_sampler, world_xy, fluid.zw, base, time, river_wpo_advection(), river_view.material_lod.xy).xyz;
    let detail = river_wave_fragment_lod(ocean_detail, ocean_sampler, world_xy, fluid.zw, base, time, river_detail_advection(), river_view.material_lod.xy).xyz;
    let graph_normal = river_surface_normal(base, wpo, detail, length(fluid.zw), river_motion(river_view.time.z), river_wave_height(),
        foam.normal, foam.total, river_foam_settings().shading.x, masks.simulation_mask);
    
    let inside = all(world_xy > river_far.window.xy) && all(world_xy < river_far.window.zw);
    return RiverFarPixel(graph_normal, masks.material_mask, !inside);
}

[shader("fragment")]
[[vk::location(0)]] float4 fs_far(RiverFarOut wp_input, bool front : SV_IsFrontFace) : SV_Target0 {
    return river_far_shade(wp_input, front, false);
}
[shader("fragment")]
[[vk::location(0)]] float4 fs_far_fused(RiverFarOut wp_input, bool front : SV_IsFrontFace) : SV_Target0 {
    return river_far_shade(wp_input, front, true);
}
float4 river_far_shade(RiverFarOut wp_input, bool front, bool fused) {
    let eye = river_view.eye.xyz;
    let pixel_depth = dot(wp_input.world - eye, river_view.forward.xyz);
    let slope = max(abs(ddx_fine(pixel_depth)), abs(ddy_fine(pixel_depth)));
    let foam = RiverFoam(float3(0.0, 0.0, 1.0), 0.0, 0.0, 0.0, 0.0, float3(0.0));
    let pixel = river_far_pixel(wp_input.world, pixel_depth, foam);
    if (!pixel.outside_window || pixel.material_mask < 0.3333 || wp_input.eye_under > 0.5) {
        discard;
    }
    let base = river_base_pass(wp_input.clip, wp_input.world, front, pixel.graph_normal, foam, pixel_depth, slope, wp_input.ambient, wp_input.directed, float3(0.0));
    if (fused) {
        let reflection = river_composite_pass(wp_input.clip, wp_input.world, front, pixel.graph_normal, foam, pixel_depth, slope);
        return float4(base.rgb + reflection.rgb, base.a);
    }
    return base;
}




[shader("fragment")]
[[vk::location(0)]] float4 fs_far_wire(RiverFarOut wp_input) : SV_Target0 {
    let fluid = river_far_field(wp_input.world.xy);
    let masks = river_surface_masks(river_far_edge_depth(wp_input.world.xy, fluid.y), 1.0, float2(0.5), float2(1.0e6), 1.0, 0.0, 3.0e38);
    let inside = all(wp_input.world.xy > river_far.window.xy) && all(wp_input.world.xy < river_far.window.zw);
    if (inside || masks.material_mask < 0.3333) {
        discard;
    }
    return river_far_lod_colour(wp_input);
}

[shader("fragment")]
[[vk::location(0)]] float4 fs_far_wire_full(RiverFarOut wp_input) : SV_Target0 {
    return river_far_lod_colour(wp_input);
}
float4 river_far_lod_colour(RiverFarOut wp_input) {
    let colours = wp_array_3a8654484e(
        float3(1.0, 0.2, 0.2), float3(1.0, 0.6, 0.1), float3(1.0, 1.0, 0.2), float3(0.3, 1.0, 0.3),
        float3(0.2, 0.9, 1.0), float3(0.3, 0.4, 1.0), float3(0.8, 0.3, 1.0), float3(1.0, 1.0, 1.0));
    return float4(colours[min(uint(wp_input.lod.x), 7u)], 1.0);
}

[shader("fragment")]
[[vk::location(0)]] float4 fs_composite_far(RiverFarOut wp_input, bool front : SV_IsFrontFace) : SV_Target0 {
    let eye = river_view.eye.xyz;
    let pixel_depth = dot(wp_input.world - eye, river_view.forward.xyz);
    let slope = max(abs(ddx_fine(pixel_depth)), abs(ddy_fine(pixel_depth)));
    let foam = RiverFoam(float3(0.0, 0.0, 1.0), 0.0, 0.0, 0.0, 0.0, float3(0.0));
    let pixel = river_far_pixel(wp_input.world, pixel_depth, foam);
    if (!pixel.outside_window || pixel.material_mask < 0.3333 || wp_input.eye_under > 0.5) {
        discard;
    }
    let reflection = river_composite_pass(wp_input.clip, wp_input.world, front, pixel.graph_normal, foam, pixel_depth, slope);
    if (reflection.a == 0.0) { discard; }
    return reflection;
}

func wp_array_3a8654484e(a0: float3, a1: float3, a2: float3, a3: float3, a4: float3, a5: float3, a6: float3, a7: float3) -> float3[8] { var a: float3[8] = {a0, a1, a2, a3, a4, a5, a6, a7}; return a; }
