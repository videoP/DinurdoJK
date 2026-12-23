[[vk::binding(4, 0)]] StructuredBuffer<float> history : register(t4, space0);

uint djk_length_history() { uint n, stride; history.GetDimensions(n,stride); return n; }

[[vk::binding(6, 0)]] StructuredBuffer<float4> normals : register(t6, space0);

uint djk_length_normals() { uint n, stride; normals.GetDimensions(n,stride); return n; }

bool history_rests(uint i, float bed) {
    return history[i] == bed;
}

bool normal_rests(uint i) {
    return all(normals[i] == float4(0.0, 0.0, 1.0, 0.0));
}
