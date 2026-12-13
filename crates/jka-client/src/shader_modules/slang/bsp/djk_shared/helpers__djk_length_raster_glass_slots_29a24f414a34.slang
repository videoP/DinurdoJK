
[[vk::binding(17, 2)]] StructuredBuffer<RasterGlassSlot> raster_glass_slots : register(t17, space2);

uint djk_length_raster_glass_slots() { uint n, stride; raster_glass_slots.GetDimensions(n,stride); return n; }
