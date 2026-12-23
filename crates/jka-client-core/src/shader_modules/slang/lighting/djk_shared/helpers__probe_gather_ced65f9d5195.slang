

[shader("compute")]
[numthreads(64, 1, 1)]
void probe_gather(uint3 gid : SV_DispatchThreadID) {
if (gid.x>=probe_update.count) { return; }
    let index=(probe_update.start+gid.x)%probe_update.total;
    let djk_point=probe_points[index];
    if (djk_point.w<0.5) { return; }
    let dims=probe_update.dims.xyz;
    let x=index%dims.x;
    let y=(index/dims.x)%dims.y;
    let z=index/(dims.x*dims.y);
    var directions=PROBE_FACES;
    float4 faces[6] = {};
    var any_cover=false;
    for (var f=0u; f<6u; f++) {
        let g=sample_cache_impl(djk_point.xyz,directions[f],true,false).irradiance_weight;
        if (g.w>0.0) {
            
            
            faces[f]=float4(min(max(g.xyz*(PI/0.95),float3(0.0)),float3(65504.0)),1.0);
            any_cover=true;
        } else {
            faces[f]=float4(0.0);
        }
    }
    if (!any_cover) { return; }
    for (var f=0u; f<6u; f++) {
        textureStore(probe_out,int3(int(x),int(y),int(z+f*dims.z)),faces[f]);
    }
}
