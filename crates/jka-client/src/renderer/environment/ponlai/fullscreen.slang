// Exact host fullscreen vertex counterpart to mod.rs::VERTEX.
struct Out { float4 position : SV_Position; [[vk::location(0)]] float2 uv : TEXCOORD0; };
[shader("vertex")] Out vertex(uint i:SV_VertexID) {
    float2 uv=i==0?float2(0.,-1.):(i==1?float2(0.,1.):float2(2.,1.));
    Out o;o.position=float4(uv.x*2.-1.,1.-uv.y*2.,0.,1.);o.uv=uv;return o;
}
