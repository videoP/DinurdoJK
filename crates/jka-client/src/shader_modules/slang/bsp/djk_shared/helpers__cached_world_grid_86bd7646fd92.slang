[[vk::binding(21, 2)]] StructuredBuffer<uint> cached_world_gi : register(t21, space2);
uint4 cached_world_grid() {
    return uint4(cached_world_gi[0],cached_world_gi[1],cached_world_gi[2],cached_world_gi[3]);
}
float2 cached_world_uv(float2 uv) {
    let grid=cached_world_grid(); let page=material.wave_funcs.w;
    if (grid.x==0u || page==0u || page>grid.w) return float2(-1.0);
    let record=page*4u;
    let size=uint2(cached_world_gi[record],cached_world_gi[record+1u]);
    let p=min(uint2(clamp(uv,float2(0.0),float2(1.0))*float2(size)),size-1u);
    let chart=cached_world_gi[cached_world_gi[record+2u]+p.y*size.x+p.x];
    if (chart==0u) return float2(-1.0);
    let t=asfloat(uint4(cached_world_gi[chart],cached_world_gi[chart+1u],cached_world_gi[chart+2u],cached_world_gi[chart+3u]));
    return uv*t.xy+t.zw;
}
