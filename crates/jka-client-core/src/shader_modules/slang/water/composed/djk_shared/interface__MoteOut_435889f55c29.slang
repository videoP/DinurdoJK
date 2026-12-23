
struct MoteOut {
    float4 clip : SV_Position;
    [[vk::location(0)]] float2 offset : TEXCOORD0;
    [[vk::location(1)]] float4 light : TEXCOORD1;
};float3 hash3(uint index) {
    var state = index * 747796405u + 2891336453u;
    var wp_out = float3(0.0);
    for (var i = 0; i < 3; i++) {
        state = state * 747796405u + 2891336453u;
        let word = ((state >> ((state >> 28u) + 4u)) ^ state) * 277803737u;
        wp_out[i] = float((word >> 22u) ^ word) / 4294967296.0;
    }
    return wp_out;
}
