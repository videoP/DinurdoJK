// Split RC cache storage (split.rs owns the buffers). SPLIT_GROUP is replaced
// with 0 in the cache-kernel module and 1 in the ray-tracing module.
@group(SPLIT_GROUP) @binding(0) var<uniform> split: SplitParams;
@group(SPLIT_GROUP) @binding(1) var<storage, read_write> split_entries: array<SplitEntry>;
@group(SPLIT_GROUP) @binding(2) var<storage, read_write> split_freelist: array<u32>;
@group(SPLIT_GROUP) @binding(3) var<storage, read_write> split_data_key: array<u64>;
@group(SPLIT_GROUP) @binding(4) var<storage, read_write> split_state: array<atomic<u32>>;
// weighted_fluence (4 floats per direction) and weights.
@group(SPLIT_GROUP) @binding(5) var<storage, read_write> split_fluence: array<atomic<f32>>;
@group(SPLIT_GROUP) @binding(6) var<storage, read_write> split_weights: array<atomic<f32>>;
// Merged radiance averaged over 4 child directions (w = 1 valid).
@group(SPLIT_GROUP) @binding(7) var<storage, read_write> split_radiance: array<vec4<f32>>;
// Cascade 0 radiance at full direction resolution (w = 1 valid).
@group(SPLIT_GROUP) @binding(8) var<storage, read_write> split_base_radiance: array<vec4<f32>>;
@group(SPLIT_GROUP) @binding(9) var<storage, read_write> split_quality: array<atomic<f32>>;
@group(SPLIT_GROUP) @binding(10) var<storage, read_write> split_lifetime: array<atomic<u32>>;
@group(SPLIT_GROUP) @binding(11) var<storage, read_write> split_ray_count: array<atomic<u32>>;
@group(SPLIT_GROUP) @binding(12) var<storage, read_write> split_ray_offset: array<u32>;
@group(SPLIT_GROUP) @binding(13) var<storage, read_write> split_base_ray_index: array<atomic<u32>>;
// Per-pixel primary hit of the previous frame: xyz position bits, w packed
// normal with bit 30 set when valid (TraceData::traced_hits).
@group(SPLIT_GROUP) @binding(14) var<storage, read_write> split_hits: array<vec4<u32>>;
// Per-direction weight left after the previous merge (post-decay). The merge
// turns weights - weight_base into this frame's deposit count per probe.
@group(SPLIT_GROUP) @binding(17) var<storage, read_write> split_weight_base: array<f32>;
