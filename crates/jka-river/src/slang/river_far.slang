// Water mesh quadtree tiles for a sparse river, outside the camera window.
// Vertex side: UE 5.8.1 Water plugin WaterMeshVertexFactory.ush (CPU-quadtree
// instance path: UnpackWaterVertexFactoryInstanceInput, MorphTranslatedWorld-
// Position applied up to twice). Copyright Epic Games, Inc. All Rights Reserved.
// The water mesh is flat at the tile's base height; the river material's WPO
// gives it shape. Here that WPO is the same live-grid graph the camera window
// runs (river_live_grid_wpo / river_live_grid_normal), fed from the sparse
// pool's PrepareSurface / ComputeNormals outputs instead of the window's
// textures: the same bilinear zero-load field and bilinear normals, addressed
// through the tile table. Foam is absent outside the window (FoamRT only
// exists there); the classic indirect field is sampled per tile on the CPU.

struct RiverFar {
    float4 origin;
    int4 lattice;
    float4 lod;
    float4 window;
    uint4 format;
};

struct RiverFarInstance {
    float4 translation;
    uint4 packed;
    float4 scale;
    float4 ambient;
    float4 directed;
};

[[vk::binding(10, 1)]] ConstantBuffer<RiverFar> river_far : register(b10, space1);

[[vk::binding(11, 1)]] StructuredBuffer<int> far_slots : register(t11, space1);

uint djk_length_far_slots() { uint n, stride; far_slots.GetDimensions(n,stride); return n; }

[[vk::binding(12, 1)]] StructuredBuffer<float4> far_surface : register(t12, space1);

uint djk_length_far_surface() { uint n, stride; far_surface.GetDimensions(n,stride); return n; }

// Pool normals as words: four FP32 words per cell, or one octahedral word.
[[vk::binding(13, 1)]] StructuredBuffer<uint> far_normals : register(t13, space1);

uint djk_length_far_normals() { uint n, stride; far_normals.GetDimensions(n,stride); return n; }

[[vk::binding(14, 1)]] StructuredBuffer<RiverFarInstance> far_instances : register(t14, space1);

uint djk_length_far_instances() { uint n, stride; far_instances.GetDimensions(n,stride); return n; }

// Pool index of a lattice cell, or -1 outside the lattice / not resident.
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

// river_live_field on the pool: cell-centred bilinear, zero outside.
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

// river_edge_depth on the pool (edge.wgsl).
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
    return djk_select(0.0, depth, coverage >= 0.5);
}

// NormalsRT's bilinear sample on the pool.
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

// Not Unreal. A dry vertex of a coarse tile still shapes the wet part of its
// triangles, but past the smoothing radius its height is the collider's bed:
// void walls stand at the capture top, so far LODs pulled the water's edge up
// into spikes. Take the mean wet height of the nearest ring of neighbour
// vertex positions (1x, 2x, 4x the quad: LOD morphing merges up to 4x);
// with none wet, the vertex keeps its own height (no water pixel nearby).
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
};

RiverFarMorph djk_make_RiverFarMorph(float3 v_position, float v_lod_factor) { RiverFarMorph r = (RiverFarMorph)0; r.position = v_position; r.lod_factor = v_lod_factor; return r; }

// MorphTranslatedWorldPosition (camera origin XY in river cm).
RiverFarMorph river_far_morph(float3 original, float2 morph_origin, float lod_level, float lod_scale, float2 quad_size, float height_lod_factor) {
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
    return djk_make_RiverFarMorph(position, lod_factor);
}

struct RiverFarOut {
    float4 clip : SV_Position;
    [[vk::location(0)]] float3 world : TEXCOORD0;
    [[vk::location(1)]] nointerpolation float4 ambient : TEXCOORD1;
    [[vk::location(2)]] nointerpolation float4 directed : TEXCOORD2;
    [[vk::location(3)]] nointerpolation float eye_under : TEXCOORD3;
    [[vk::location(4)]] nointerpolation float2 lod : TEXCOORD4;
};

[shader("vertex")]
RiverFarOut vs_far([[vk::location(0)]] float2 position : TEXCOORD0, uint instance_index : SV_VulkanInstanceID) {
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
    RiverFarOut djk_out = (RiverFarOut)0;
    djk_out.clip = mul(float4(map.x, map.z, -map.y, 1.0), camera.view_proj);
    djk_out.world = world;
    djk_out.lod = float2(lod_level, float(density));
    djk_out.ambient = instance.ambient;
    djk_out.directed = instance.directed;

    let at_eye = river_far_field(river_view.eye.xy);
    let surface = river_far.origin.z + at_eye.x;
    djk_out.eye_under = djk_select(0.0, 1.0, at_eye.y > 1e-8 && river_view.eye.z < surface && river_view.eye.z > surface - at_eye.y);
    return djk_out;
}

// The material graph's inputs on the pool, before any discard (the advected
// detail samples take fragment derivatives).
struct RiverFarPixel {
    float3 graph_normal;
    float material_mask;
    bool outside_window;
};

RiverFarPixel djk_make_RiverFarPixel(float3 v_graph_normal, float v_material_mask, bool v_outside_window) { RiverFarPixel r = (RiverFarPixel)0; r.graph_normal = v_graph_normal; r.material_mask = v_material_mask; r.outside_window = v_outside_window; return r; }

RiverFarPixel river_far_pixel(float3 world, float pixel_depth, RiverFoam foam) {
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
    return djk_make_RiverFarPixel(graph_normal, masks.material_mask, !inside);
}

[shader("fragment")]
float4 fs_far(RiverFarOut input, bool front : SV_IsFrontFace) : SV_Target0 {
    return river_far_shade(input, front, false);
}

[shader("fragment")]
float4 fs_far_fused(RiverFarOut input, bool front : SV_IsFrontFace) : SV_Target0 {
    return river_far_shade(input, front, true);
}

float4 river_far_shade(RiverFarOut input, bool front, bool fused) {
    let eye = river_view.eye.xyz;
    let pixel_depth = dot(input.world - eye, river_view.forward.xyz);
    let slope = max(abs(ddx_fine(pixel_depth)), abs(ddy_fine(pixel_depth)));
    let foam = djk_make_RiverFoam(float3(0.0, 0.0, 1.0), 0.0, 0.0, 0.0, 0.0, float3(0.0));
    let pixel = river_far_pixel(input.world, pixel_depth, foam);
    if (!pixel.outside_window || pixel.material_mask < 0.3333 || input.eye_under > 0.5) {
        discard;
    }
    let base = river_base_pass(input.clip, input.world, front, pixel.graph_normal, foam, pixel_depth, slope, input.ambient, input.directed);
    if (fused) {
        let reflection = river_composite_pass(input.clip, input.world, front, pixel.graph_normal, foam, pixel_depth, slope);
        return float4(base.rgb + reflection.rgb, base.a);
    }
    return base;
}

// r_showtris river bit: the water mesh tiles, coloured by LOD level (as
// r.Water.WaterMesh.ShowLODLevels colours by GColorList index).
// r_riverWire 0: only where fs_far draws (outside the window, wet).
[shader("fragment")]
float4 fs_far_wire(RiverFarOut input) : SV_Target0 {
    let fluid = river_far_field(input.world.xy);
    let masks = river_surface_masks(river_far_edge_depth(input.world.xy, fluid.y), 1.0, float2(0.5), float2(1.0e6), 1.0, 0.0, 3.0e38);
    let inside = all(input.world.xy > river_far.window.xy) && all(input.world.xy < river_far.window.zw);
    if (inside || masks.material_mask < 0.3333) {
        discard;
    }
    return river_far_lod_colour(input);
}

// r_riverWire 1: every tile, dry parts included.
[shader("fragment")]
float4 fs_far_wire_full(RiverFarOut input) : SV_Target0 {
    return river_far_lod_colour(input);
}

float4 river_far_lod_colour(RiverFarOut input) {
    float3 colours[8] = {
        float3(1.0, 0.2, 0.2), float3(1.0, 0.6, 0.1), float3(1.0, 1.0, 0.2), float3(0.3, 1.0, 0.3),
        float3(0.2, 0.9, 1.0), float3(0.3, 0.4, 1.0), float3(0.8, 0.3, 1.0), float3(1.0, 1.0, 1.0)};
    return float4(colours[min(uint(input.lod.x), 7u)], 1.0);
}

[shader("fragment")]
float4 fs_composite_far(RiverFarOut input, bool front : SV_IsFrontFace) : SV_Target0 {
    let eye = river_view.eye.xyz;
    let pixel_depth = dot(input.world - eye, river_view.forward.xyz);
    let slope = max(abs(ddx_fine(pixel_depth)), abs(ddy_fine(pixel_depth)));
    let foam = djk_make_RiverFoam(float3(0.0, 0.0, 1.0), 0.0, 0.0, 0.0, 0.0, float3(0.0));
    let pixel = river_far_pixel(input.world, pixel_depth, foam);
    if (!pixel.outside_window || pixel.material_mask < 0.3333 || input.eye_under > 0.5) {
        discard;
    }
    let reflection = river_composite_pass(input.clip, input.world, front, pixel.graph_normal, foam, pixel_depth, slope);
    if (reflection.a == 0.0) { discard; }
    return reflection;
}
