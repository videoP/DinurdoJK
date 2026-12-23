[[vk::binding(7, 0)]] RWStructuredBuffer<uint> commit_normals : register(u7, space0);

uint djk_length_commit_normals() { uint n, stride; commit_normals.GetDimensions(n,stride); return n; }

[[vk::binding(12, 0)]] StructuredBuffer<uint> window_pool_normals : register(t12, space0);

uint djk_length_window_pool_normals() { uint n, stride; window_pool_normals.GetDimensions(n,stride); return n; }

void commit_store_history(uint i, float bottom) {

}

void commit_store_rest_normal(uint i) {
    commit_normals[i] = 0u;
}

float4 window_pool_normal(uint i) {
    return float4(river_unpack_normal(window_pool_normals[i]), 0.0);
}
