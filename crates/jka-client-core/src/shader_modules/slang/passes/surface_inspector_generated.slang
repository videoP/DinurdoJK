// surface_inspector. Ported from WGSL; edit this file.
// DJK_ROW_MAJOR
#include "full_compat.slang"

struct CameraUniform {
    float4x4 view_proj;
    float4 camera_pos_time;
};

struct VsIn {
    [[vk::location(0)]] float3 position : TEXCOORD0;
};

struct VsOut {
    float4 position : SV_Position;
};

[[vk::binding(0, 0)]] ConstantBuffer<CameraUniform> camera : register(b0, space0);


[shader("vertex")]
VsOut vs_main(VsIn input) {
VsOut djk_out = (VsOut)0;
    djk_out.position = mul(float4(input.position, 1.0), camera.view_proj);
    return djk_out;
}


[shader("fragment")]
float4 fs_main() : SV_Target0 {
return float4(1.0, 0.72, 0.10, 0.28);
}
