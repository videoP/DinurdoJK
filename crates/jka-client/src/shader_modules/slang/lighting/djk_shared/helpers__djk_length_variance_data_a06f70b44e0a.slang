
[[vk::binding(8, 0)]] RWStructuredBuffer<uint4> variance_data : register(u8, space0);

uint djk_length_variance_data() { uint n, stride; variance_data.GetDimensions(n,stride); return n; }

[[vk::binding(10, 0)]] RWStructuredBuffer<PackedSH> previous_sh : register(u10, space0);

uint djk_length_previous_sh() { uint n, stride; previous_sh.GetDimensions(n,stride); return n; }

[[vk::binding(14, 0)]] RWStructuredBuffer<uint> trace_args : register(u14, space0);

uint djk_length_trace_args() { uint n, stride; trace_args.GetDimensions(n,stride); return n; }
