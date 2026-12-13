
struct LocalFogVolume {
    float4 mins;
    float4 maxs;
    float4 color_depth;
};

struct LegacyFogControl {
    float4 values;
    uint4 local_fog_count;
    LocalFogVolume local_fogs[16];
};
