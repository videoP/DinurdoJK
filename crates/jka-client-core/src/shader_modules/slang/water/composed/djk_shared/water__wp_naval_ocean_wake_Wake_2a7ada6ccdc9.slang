
struct wp_naval_ocean_wake_Wake {
    float4 field_origins;
    float4 field;
    float4 trail;
    float4 trail_reach;
    float4 torpedo;
    float4 shading[4];
    float4 bow;
    float4 bow_knobs[4];
    float4 hull;
    float4 tiles[320];
    float4 bow_slots[48];
    float4 hull_data[2104];
};[[vk::binding(5, 1)]] ConstantBuffer<wp_naval_ocean_wake_Wake> wp_naval_ocean_wake_wake : register(b5, space1);
