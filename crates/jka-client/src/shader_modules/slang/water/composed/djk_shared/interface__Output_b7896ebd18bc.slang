struct Output {
    [[vk::location(0)]] float4 color : SV_Target0;
    float depth : SV_Depth;
};[shader("vertex")]
float4 vertex(uint i : SV_VertexID) : SV_Position {let p=wp_array_e1a1b28256(float2(-1.0,-1.0),float2(3.0,-1.0),float2(-1.0,3.0));return float4(p[i],0.0,1.0);}
