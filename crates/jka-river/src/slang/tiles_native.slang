[[vk::binding(3, 0)]] RWStructuredBuffer<float> commit_history : register(u3, space0);

uint djk_length_commit_history() { uint n, stride; commit_history.GetDimensions(n,stride); return n; }

[[vk::binding(7, 0)]] RWStructuredBuffer<float4> commit_normals : register(u7, space0);

uint djk_length_commit_normals() { uint n, stride; commit_normals.GetDimensions(n,stride); return n; }

[[vk::binding(12, 0)]] StructuredBuffer<float4> window_pool_normals : register(t12, space0);

uint djk_length_window_pool_normals() { uint n, stride; window_pool_normals.GetDimensions(n,stride); return n; }

void commit_store_history(uint i, float bottom) {
    commit_history[i] = bottom;
}

void commit_store_rest_normal(uint i) {
    commit_normals[i] = float4(0.0, 0.0, 1.0, 0.0);
}

float4 window_pool_normal(uint i) {
    return window_pool_normals[i];
}
