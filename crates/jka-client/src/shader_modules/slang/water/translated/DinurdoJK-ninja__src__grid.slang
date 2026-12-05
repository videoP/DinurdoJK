// WP04 translated source fragment: DinurdoJK-ninja/src/grid.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.













float2 ninja_unit(uint2 index, uint2 dimensions) {
    return (float2(index) + float2(0.5)) / float2(dimensions);
}

int2 ninja_unit_to_index(float2 unit, uint2 dimensions) {
    return int2(round(unit * float2(dimensions) - float2(0.5)));
}


