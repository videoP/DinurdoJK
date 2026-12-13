

[shader("compute")]
[numthreads(64, 1, 1)]
void atlas_reconstruct(uint3 gid : SV_DispatchThreadID) {
if (gid.x>=atlas_update.count) { return; }
    let index=atlas_update.start+gid.x;
    if (index>=atlas_update.total) { return; }
    let luxel=atlas_luxels[index];
    let page=asuint(luxel.position_page.w);
    let xy=asuint(luxel.normal_xy.w);
    
    
    
    let g=sample_cache_impl(luxel.position_page.xyz,luxel.normal_xy.xyz,false,false).irradiance_weight;
    
    
    var rgb=float3(0.0);
    if (g.w>0.0) { rgb=min(max(g.xyz*PI,float3(0.0)),float3(65504.0)); }
    textureStore(atlas_out,int2(int(xy&65535u),int(xy>>16u)),int(page),float4(rgb,djk_select(0.0,1.0,g.w>0.0)));
}


[shader("compute")]
[numthreads(8, 8, 1)]
void atlas_clear(uint3 gid : SV_DispatchThreadID) {
if (any(gid.xy>=textureDimensions(atlas_out))) { return; }
    textureStore(atlas_out,int2(gid.xy),int(gid.z),float4(0.0));
}
