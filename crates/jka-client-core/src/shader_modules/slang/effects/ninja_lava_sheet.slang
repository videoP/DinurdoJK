// The lava or slime of a level pool on the water surfaces' mesh (ninja_lava/sheet.rs). ninja_lava.rs `fluid_source`
// adds it, with tidewater/djk_shared/cdlod.slang, to ninja_lava_surface.slang.
struct LavaSheet {
    float4 lod[8];     // cdlod.slang morph table
    float4 hue_plane;  // acid source hue; w: the pool's height
    float4 light;      // light texture: corner xz, 1 / size
    float4 cells;      // footprint cells: corner xz, 1 / cell
    uint4 cell_count;
};
[[vk::binding(0, 2)]] ConstantBuffer<LavaSheet> sheet : register(b0, space2);
[[vk::binding(1, 2)]] Texture2DArray<float4> sheet_light : register(t1, space2); // ambient, directed, towards it
[[vk::binding(2, 2)]] StructuredBuffer<uint> sheet_cells : register(t2, space2);
[[vk::binding(3, 2)]] StructuredBuffer<float4> sheet_sides : register(t3, space2);


float3 lava_sheet_light(float2 uv, float layer) {
    return sheet_light.SampleLevel(lava_sim_sampler, float3(uv, layer), 0.0).rgb;
}

[shader("vertex")]
LavaVertexOut lava_sheet_vertex([[vk::location(0)]] float3 grid : TEXCOORD0, [[vk::location(1)]] float4 node : TEXCOORD1) {
    let plane = sheet.hue_plane.w;
    let xz = cdlodMorph(node, grid.xz, camera.camera_pos_time.xyz, plane).worldXZ;
    let uv = (xz - sheet.light.xy) * sheet.light.zw;
    return lava_place(float3(xz.x, plane, xz.y), float3(0.0, 1.0, 0.0), lava_sheet_light(uv, 0.0),
        lava_sheet_light(uv, 1.0), lava_sheet_light(uv, 2.0), sheet.hue_plane.rgb);
}

// Inside the authored triangles. The displacement is vertical, so the drawn point is over its own place.
bool lava_sheet_contains(LavaVertexOut in) {
    let xz = float2(in.world_cm.x, -in.world_cm.y) / LAVA_CM_PER_UNIT;
    let cell = clamp(int2(floor((xz - sheet.cells.xy) * sheet.cells.z)), int2(0, 0), int2(sheet.cell_count.xy) - int2(1, 1));
    let value = sheet_cells[uint(cell.y) * sheet.cell_count.x + uint(cell.x)];
    if (value == 0xffffffffu) { return true; }
    let first = (value & 0xffffffu) * 3u;
    let end = first + (value >> 24u) * 3u;
    let p = float3(xz, 1.0);
    for (uint i = first; i < end; i += 3u) {
        if (dot(sheet_sides[i].xyz, p) >= 0.0 && dot(sheet_sides[i + 1u].xyz, p) >= 0.0
            && dot(sheet_sides[i + 2u].xyz, p) >= 0.0) { return true; }
    }
    return false;
}

[shader("fragment")]
float4 lava_edge_fragment(LavaVertexOut in, bool front : SV_IsFrontFace) : SV_Target0 {
    if (!lava_sheet_contains(in)) { discard; }
    let s = lava_shade(in, front);
    return float4(lava_lit(in, s) + s.emissive, 1.0);
}
[shader("fragment")]
float4 lava_edge_glow_fragment(LavaVertexOut in, bool front : SV_IsFrontFace) : SV_Target0 {
    if (!lava_sheet_contains(in)) { discard; }
    return float4(lava_shade(in, front).emissive, 1.0);
}
[shader("fragment")]
float4 lava_edge_wire_fragment(LavaVertexOut in) : SV_Target0 {
    if (!lava_sheet_contains(in)) { discard; }
    return lava_wire_fragment();
}
