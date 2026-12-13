
[[vk::binding(30, 0)]] RWStructuredBuffer<CoverageGroupStats> coverage_stats : register(u30, space0);

uint djk_length_coverage_stats() { uint n, stride; coverage_stats.GetDimensions(n,stride); return n; }
