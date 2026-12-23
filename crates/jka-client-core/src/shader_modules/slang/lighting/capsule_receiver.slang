// Appended to the selected MD3 or Ghoul2 Slang module. Uses its VertexOut,
// base_texture and base_sampler and exactly the V5 smooth-normal output.
// V5 capsule receiver: real smooth animated world normal, alpha mask parity.
[shader("fragment")]
float4 fs_capsule_receiver(VertexOut input) : SV_Target0 {
    float3 n = input.normal * rsqrt(max(dot(input.normal,input.normal),1e-12));
    return float4(n*0.5+float3(0.5),1.0);
}
[shader("fragment")]
float4 fs_capsule_receiver_alpha(VertexOut input) : SV_Target0 {
    if (base_texture.Sample(base_sampler,input.uv).a < 0.5) { discard; }
    float3 n = input.normal * rsqrt(max(dot(input.normal,input.normal),1e-12));
    return float4(n*0.5+float3(0.5),1.0);
}
