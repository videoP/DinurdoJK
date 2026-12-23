
struct IrradianceVolumeSettings {
    float4x4 light_from_world;
    float4 falloff_intensity;
    float4 volume_enabled_pad;
};


struct VoxelProbeGiSettings {
    float4 origin_enabled;
    float4 inv_cell;
    float4 bounds_strength;
};
