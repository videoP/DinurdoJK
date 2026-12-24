// volume_debug. Ported from WGSL; edit this file.
// DJK_ROW_MAJOR
#include "full_compat.slang"

struct CameraUniform {
    float4x4 view_proj;
    float4 camera_pos_time;
};

struct VsIn {
    [[vk::location(0)]] float3 position : TEXCOORD0;
    [[vk::location(1)]] float4 color : TEXCOORD1;
};

struct VsOut {
    float4 position : SV_Position;
    [[vk::location(0)]] float3 color : TEXCOORD0;
};

[[vk::binding(0, 0)]] ConstantBuffer<CameraUniform> camera : register(b0, space0);


[shader("vertex")]
VsOut vs_main(VsIn input) {
VsOut djk_out = (VsOut)0;
    var clip = mul(float4(input.position, 1.0), camera.view_proj);
    
    
    
    clip.z = clip.z * 1.002;
    djk_out.position = clip;
    djk_out.color = input.color.rgb;
    return djk_out;
}


[shader("fragment")]
float4 fs_fill(VsOut input) : SV_Target0 {
return float4(input.color, 0.20);
}


[shader("fragment")]
float4 fs_line(VsOut input) : SV_Target0 {
return float4(input.color, 0.90);
}


[shader("fragment")]
float4 fs_ray(VsOut input) : SV_Target0 {
return float4(input.color, 0.95);
}


[shader("fragment")]
float4 fs_ray_ghost(VsOut input) : SV_Target0 {
return float4(input.color, 0.30);
}
