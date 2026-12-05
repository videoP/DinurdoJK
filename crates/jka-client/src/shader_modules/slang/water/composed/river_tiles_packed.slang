// WP04 source candidate, offline assembled before translation.
// Storage-specific prelude from river_storage.rs
#include "../translated/wp04_compat.slang"

[[vk::binding(7, 0)]] RWStructuredBuffer<uint> commit_normals : register(u7, space0);
[[vk::binding(12, 0)]] StructuredBuffer<uint> window_pool_normals : register(t12, space0);
void commit_store_history(uint i, float bottom) {}
void commit_store_rest_normal(uint i) { commit_normals[i] = 0u; }
float4 window_pool_normal(uint i) { return float4(river_unpack_normal(window_pool_normals[i]), 0.0); }





uint river_pack_normal(float3 n) {
    var p = n.xy / (abs(n.x) + abs(n.y) + abs(n.z));
    if (n.z < 0.0) {
        p = (float2(1.0) - abs(p.yx)) * select(p >= float2(0.0), float2(1.0), float2(-1.0));
    }
    return wp_pack_snorm(p);
}
float3 river_unpack_normal(uint packed) {
    if (packed == 0u) { return float3(0.0, 0.0, 1.0); }
    let e = wp_unpack_snorm(packed);
    var n = float3(e, 1.0 - abs(e.x) - abs(e.y));
    let t = max(-n.z, 0.0);
    n.x += select(n.x >= 0.0, -t, t);
    n.y += select(n.y >= 0.0, -t, t);
    return normalize(n);
}







uint pool_index(uint slot, uint tile, uint2 lane) {
    return slot * tile * tile + lane.y * tile + lane.x;
}






struct Commit {
    int4 cells;
    uint4 slot;
    float4 contour_floor;
    float4 cameras[5];
};[[vk::binding(0, 0)]] ConstantBuffer<Commit> commit : register(b0, space0);
[[vk::binding(1, 0)]] Texture2DArray<float4> depths : register(t1, space0);
[[vk::binding(2, 0)]] RWStructuredBuffer<float4> commit_geometry : register(u2, space0);
[[vk::binding(4, 0)]] RWStructuredBuffer<float4> commit_state_a : register(u4, space0);
[[vk::binding(5, 0)]] RWStructuredBuffer<float4> commit_state_b : register(u5, space0);
[[vk::binding(6, 0)]] RWStructuredBuffer<float4> commit_surface : register(u6, space0);

[[vk::binding(23, 0)]] StructuredBuffer<float> commit_reference : register(t23, space0);

float capture_depth(int2 cell, int layer) {
    let last = int(commit.slot.z) - 1;
    return wp_load(depths, clamp(cell, int2(0), int2(last)), layer, 0).x;
}
float capture_bilinear(float2 uv, int layer) {
    let texel = uv * float(commit.slot.z) - 0.5;
    let lower = int2(floor(texel));
    let f = frac(texel);
    let a = lerp(capture_depth(lower, layer), capture_depth(lower + int2(1, 0), layer), f.x);
    let b = lerp(capture_depth(lower + int2(0, 1), layer), capture_depth(lower + int2(1, 1), layer), f.x);
    return lerp(a, b, f.y);
}

[shader("compute")]
[numthreads(8, 8, 1)]
void commit_tile(uint3 id : SV_DispatchThreadID) {
    let tile = commit.slot.y;
    if (any(id.xy >= uint2(tile))) { return; }
    let floor_value = commit.contour_floor.x;
    
    let uv = (float2(id.xy) + 0.5) / float(tile);
    var values: float[5] = (float[5])0;
    for (var layer = 0; layer < 5; layer++) {
        values[layer] = floor_value;
        if (all(uv >= float2(0.0)) && all(uv < float2(1.0))) {
            values[layer] = max(commit.cameras[layer].x + commit.cameras[layer].y * capture_bilinear(uv, layer), floor_value);
        }
    }
    
    
    var reference = 0.0;
    if (commit.contour_floor.z != 0.0) {
        reference = commit_reference[id.y * tile + id.x];
    }
    var top = max(-100000.0, values[3]);
    var under = max(-100000.0, values[4]);
    top = max(top, values[1]);
    under = min(under, values[2]);
    
    
    
    
    
    
    let clearance = select(commit.contour_floor.z != 0.0, 5.0, 0.0);
    if (reference - under <= 0.0 && under > values[0] + clearance && top > under && top > values[0]) {
        top = values[0];
    }
    let at = commit.cells.xy + int2(id.xy);
    let upper = commit.cells.zw - 1;
    var border = any(at < int2(2)) || any(at > upper - 2);
    var bottom = max(top, values[0]);
    
    
    
    
    if (bottom <= commit.contour_floor.y) {
        border = true;
        bottom = commit.cameras[0].x;
    }
    let i = pool_index(commit.slot.x, tile, id.xy);
    commit_geometry[i] = float4(bottom, select(border, 1.0, 0.0), 0.0, 0.0);
    if (commit.slot.w != 0u) {
        
        commit_store_history(i, 0.0);
        commit_state_a[i] = float4(0.0);
        commit_state_b[i] = float4(0.0);
    } else {
        
        commit_store_history(i, bottom);
        commit_state_a[i] = float4(bottom, 0.0, 0.0, 0.0);
        commit_state_b[i] = float4(bottom, 0.0, 0.0, 0.0);
    }
    commit_surface[i] = float4(0.0);
    commit_store_rest_normal(i);
}


struct VoidWalls {
    uint4 counts;
    float4 heights;
};[[vk::binding(21, 0)]] ConstantBuffer<VoidWalls> void_walls : register(b21, space0);
[[vk::binding(22, 0)]] RWStructuredBuffer<float4> void_geometry : register(u22, space0);

[shader("compute")]
[numthreads(64, 1, 1)]
void wall_void(uint3 id : SV_DispatchThreadID) {
    let i = id.x + id.y * 65535u * 64u;
    if (i >= void_walls.counts.x) { return; }
    if (void_geometry[i].x <= void_walls.heights.x) {
        void_geometry[i] = float4(void_walls.heights.y, 1.0, 0.0, 0.0);
    }
}




struct Window {
    int4 origin;
    uint4 table;
    int4 lattice;
    float4 height;
};[[vk::binding(8, 0)]] ConstantBuffer<Window> window : register(b8, space0);
[[vk::binding(9, 0)]] StructuredBuffer<int> window_slots : register(t9, space0);
[[vk::binding(10, 0)]] StructuredBuffer<float4> window_state : register(t10, space0);
[[vk::binding(11, 0)]] StructuredBuffer<float4> window_pool_surface : register(t11, space0);
[[vk::binding(13, 0)]] [vk::image_format("r32f")] RWTexture2DArray<float> window_out_state : register(u13, space0);
[[vk::binding(14, 0)]] RWStructuredBuffer<float4> window_out_surface : register(u14, space0);
[[vk::binding(15, 0)]] RWStructuredBuffer<float4> window_out_normals : register(u15, space0);

[shader("compute")]
[numthreads(8, 8, 1)]
void gather_window(uint3 id : SV_DispatchThreadID) {
    if (any(id.xy >= uint2(window.origin.zw))) { return; }
    let at = window.origin.xy + int2(id.xy);
    var water = float4(0.0);
    var surface = float4(0.0);
    var normal = float4(0.0, 0.0, 1.0, 0.0);
    if (all(at >= int2(0)) && all(at < window.lattice.xy)) {
        let tile = uint2(at) >> uint2(window.table.w);
        let slot = window_slots[tile.y * window.table.x + tile.x];
        if (slot >= 0) {
            let lane = uint2(at) & uint2(window.table.z - 1u);
            let i = pool_index(uint(slot), window.table.z, lane);
            water = window_state[i];
            surface = window_pool_surface[i];
            normal = window_pool_normal(i);
        }
    }
    water.x -= window.height.x;
    surface.x -= window.height.x;
    let cell = int2(id.xy);
    wp_store(window_out_state, cell, 0, float4(water.x));
    wp_store(window_out_state, cell, 1, float4(water.y));
    wp_store(window_out_state, cell, 2, float4(water.z));
    wp_store(window_out_state, cell, 3, float4(water.w));
    let o = id.y * uint(window.origin.z) + id.x;
    window_out_surface[o] = surface;
    window_out_normals[o] = normal;
}





struct Inlet {
    int4 rect;
    uint4 table;
    float4 metrics;
};[[vk::binding(16, 0)]] ConstantBuffer<Inlet> inlet : register(b16, space0);
[[vk::binding(17, 0)]] StructuredBuffer<int> inlet_slots : register(t17, space0);
[[vk::binding(18, 0)]] StructuredBuffer<float4> inlet_geometry : register(t18, space0);
[[vk::binding(19, 0)]] RWStructuredBuffer<Atomic<uint>> inlet_count : register(u19, space0);
[[vk::binding(20, 0)]] RWStructuredBuffer<float4> inlet_state : register(u20, space0);


int inlet_cell(uint2 id) {
    let at = inlet.rect.xy + int2(id);
    if (any(at >= inlet.rect.zw) || any(at < int2(0))) { return -1; }
    let tile = uint2(at) >> uint2(inlet.table.w);
    let slot = inlet_slots[tile.y * inlet.table.x + tile.x];
    if (slot < 0) { return -1; }
    let lane = uint2(at) & uint2(inlet.table.z - 1u);
    let i = pool_index(uint(slot), inlet.table.z, lane);
    let bed = inlet_geometry[i];
    if (bed.y < 1.0 - 1e-5 && bed.x < inlet.metrics.y) { return int(i); }
    return -1;
}

[shader("compute")]
[numthreads(8, 8, 1)]
void count_inlet(uint3 id : SV_DispatchThreadID) {
    if (inlet_cell(id.xy) >= 0) { (inlet_count[0]).add(1u); }
}

[shader("compute")]
[numthreads(8, 8, 1)]
void inject_inlet(uint3 id : SV_DispatchThreadID) {
    let i = inlet_cell(id.xy);
    let cells = (inlet_count[0]).load();
    if (i < 0 || cells == 0u) { return; }
    var water = inlet_state[uint(i)];
    water.y += inlet.metrics.z / (float(cells) * inlet.metrics.x);
    water.x = inlet_geometry[uint(i)].x + water.y;
    inlet_state[uint(i)] = water;
}


