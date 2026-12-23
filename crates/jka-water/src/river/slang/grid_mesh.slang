// Grid2D_SW_River cached GPU shader: reset-only stages 1 and 2.
// Native attribute values/types with an interleaved 32-byte vertex layout.
// Copyright Epic Games, Inc. All Rights Reserved. See grid-mesh-reference.json.

struct Settings {
    uint2 cells;
    uint2 vertices;
    float2 size;
    uint2 padding;
};

[[vk::binding(0, 0)]] ConstantBuffer<Settings> settings : register(b0, space0);

[[vk::binding(1, 0)]] RWStructuredBuffer<uint> vertices : register(u1, space0);

uint djk_length_vertices() { uint n, stride; vertices.GetDimensions(n,stride); return n; }

[[vk::binding(2, 0)]] RWStructuredBuffer<uint> indices : register(u2, space0);

uint djk_length_indices() { uint n, stride; indices.GetDimensions(n,stride); return n; }

[shader("compute")]
[numthreads(8, 8, 1)]
void create_vertices(uint3 id : SV_DispatchThreadID) {
    if (any(id.xy >= settings.vertices)) { return; }
    let uv = float2(id.xy) / float2(settings.cells);
    let position = (uv - float2(0.5)) * settings.size;
    let offset = (id.x + id.y * settings.vertices.x) * 8u;
    vertices[offset] = asuint(position.x);
    vertices[offset+1u] = asuint(position.y);
    vertices[offset+2u] = asuint(0.0);

    vertices[offset+3u] = 0x8000007fu;
    vertices[offset+4u] = 0x807f0000u;
    vertices[offset+5u] = asuint(uv.x);
    vertices[offset+6u] = asuint(uv.y);
    vertices[offset+7u] = 0xffffffffu;
}

[shader("compute")]
[numthreads(8, 8, 1)]
void create_triangles(uint3 id : SV_DispatchThreadID) {
    if (any(id.xy >= settings.cells)) { return; }
    let width = settings.vertices.x;
    let a = (id.x+1u) + (id.y+1u) * width;
    let b = (id.x+1u) + id.y * width;
    let c = id.x + id.y * width;
    let d = id.x + (id.y+1u) * width;
    let offset = (id.x + id.y * settings.cells.x) * 6u;
    indices[offset] = a;
    indices[offset+1u] = b;
    indices[offset+2u] = c;
    indices[offset+3u] = c;
    indices[offset+4u] = d;
    indices[offset+5u] = a;
}
