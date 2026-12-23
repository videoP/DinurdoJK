
[shader("fragment")]
[[vk::location(0)]] float4 fs_capture_receiver_only(float4 p : SV_Position) : SV_Target0 { return capture_pixel(p).receiver; }
