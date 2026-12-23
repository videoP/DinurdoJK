[[vk::binding(6, 0)]] StructuredBuffer<uint> normals : register(t6, space0);

uint djk_length_normals() { uint n, stride; normals.GetDimensions(n,stride); return n; }

bool history_rests(uint i, float bed) {
    return true;
}

bool normal_rests(uint i) {
    return normals[i] == 0u;
}
