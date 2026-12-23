// DinurdoJK input replacement, not a Fluid Ninja simulation kernel.
// Native geometry addressing: shallow_dense.wgsl / river_tiles.wgsl gather.
// Native state height/depth/vx/vy layers: foam_field_stage.wgsl.

struct MaskControls {
    uint4 dims;
    int4 window_lattice;
    uint4 table;
    uint4 unused;
};

[[vk::binding(0, 0)]] ConstantBuffer<MaskControls> controls : register(b0, space0);

[[vk::binding(1, 0)]] Texture2DArray<float4> water : register(t1, space0);

[[vk::binding(2, 0)]] StructuredBuffer<float4> geometry : register(t2, space0);

uint djk_length_geometry() { uint n, stride; geometry.GetDimensions(n,stride); return n; }

[[vk::binding(3, 0)]] StructuredBuffer<int> slots : register(t3, space0);

uint djk_length_slots() { uint n, stride; slots.GetDimensions(n,stride); return n; }

[[vk::binding(4, 0)]] [[vk::image_format("r32f")]] RWTexture2D<float> output_mask : register(u4, space0);

float blocked(int2 cell, uint index) {
    if (index >= djk_length_geometry()) { return 1.0; }
    let depth = textureLoad(water, cell, 1, 0).x;
    let solid = geometry[index].y >= 1.0 - 1e-5;
    return djk_select(1.0, 0.0, !solid && depth > 1e-5);
}

[shader("compute")]
[numthreads(8, 8, 1)]
void dense_mask(uint3 id : SV_DispatchThreadID) {
    if (any(id.xy >= controls.dims.xy)) { return; }
    let index = id.y * controls.dims.x + id.x;
    textureStore(output_mask, id.xy, float4(blocked(int2(id.xy), index)));
}

[shader("compute")]
[numthreads(8, 8, 1)]
void sparse_mask(uint3 id : SV_DispatchThreadID) {
    if (any(id.xy >= controls.dims.xy)) { return; }
    let at = controls.window_lattice.xy + int2(id.xy);
    var value = 1.0;
    if (all(at >= int2(0)) && all(at < controls.window_lattice.zw)) {
        let tile = uint2(at) >> uint2(controls.table.w);
        let table_index = tile.y * controls.table.x + tile.x;
        if (table_index < djk_length_slots()) {
            let slot = slots[table_index];
            if (slot >= 0) {
                let lane = uint2(at) & uint2(controls.table.z - 1u);
                let index = uint(slot) * controls.table.z * controls.table.z + lane.y * controls.table.z + lane.x;
                value = blocked(int2(id.xy), index);
            }
        }
    }
    textureStore(output_mask, id.xy, float4(value));
}
