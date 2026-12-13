// Shared parameters for the Ninja fog port of UE 5.6 volumetric fog
// (VolumetricFog.usf / VolumetricFogVoxelization.usf / HeightFogCommon.ush).
// World units are JKA map units; UE centimetre constants are converted by the host.

struct NinjaVolumeParams {
    column_major float4x4 unjittered_inv_view_proj; // UnjitteredClipToTranslatedWorld (world here)
    column_major float4x4 prev_view_proj;           // UnjitteredPrevTranslatedWorldToClip
    column_major float4x4 view_proj;
    float4 jitter[4];           // FrameJitterOffsets[0..HistoryMissSuperSampleCount)
    uint4 grid;                       // ViewGridSize xyz, HistoryMissSuperSampleCount
    float4 grid_z;                     // GridZParams B, O, S; HistoryWeight (0 without history)
    float4 view;                       // camera position, VolumetricFog.MaxDistance
    float4 misc;                       // viewport size, VolumetricFogNearFadeInDistanceInv, PhaseG
    uint4 frame;                       // frame index, HVOL downsample

};
