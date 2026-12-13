
[[vk::binding(1, 2)]] StructuredBuffer<ClusterRecord> light_clusters : register(t1, space2);

uint djk_length_light_clusters() { uint n, stride; light_clusters.GetDimensions(n,stride); return n; }
