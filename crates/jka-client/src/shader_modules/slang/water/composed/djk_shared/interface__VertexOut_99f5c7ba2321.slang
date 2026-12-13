
struct VertexOut {
    float4 clip : SV_Position;
    [[vk::location(0)]] float2 uv : TEXCOORD0;
};[shader("vertex")]
VertexOut vertex(uint index : SV_VertexID) {
    let corner = float2(float((index << 1u) & 2u), float(index & 2u));
    var wp_out: VertexOut = (VertexOut)0;
    wp_out.clip = float4(corner * 2.0 - 1.0, 1.0, 1.0);
    wp_out.uv = float2(corner.x, 1.0 - corner.y);
    return wp_out;
}
