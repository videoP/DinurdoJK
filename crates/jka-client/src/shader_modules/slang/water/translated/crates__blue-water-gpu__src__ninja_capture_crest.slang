// WP04 translated source fragment: crates/blue-water-gpu/src/ninja_capture_crest.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.






groupshared float3 crest_stencil[100];
void capture_fill_crest_stencil(uint lane, uint3 tile, uint2 dims, float h) {
    
    
    for (var n=lane; n<100u; n+=64u) {
        let local=int2(int(n%10u)-1,int(n/10u)-1);
        let sample_pixel=int2(tile.xy*8u)+local;
        let uv=(float2(sample_pixel)+0.5)/float2(dims)-0.5;
        let xz=capture.domain.xy+float2(uv.x,-uv.y)*capture.domain.z;
        crest_stencil[n]=displacement(xz,h);
    }
}
float capture_crest_density(uint3 id, float h) {
    let cell=(id.y%8u+1u)*10u+(id.x%8u+1u);
    let center=crest_stencil[cell];
    let a=(crest_stencil[cell+1u].xz-crest_stencil[cell-1u].xz)/(2.0*h);
    
    let b=(crest_stencil[cell-10u].xz-crest_stencil[cell+10u].xz)/(2.0*h);
    let jac=(1.0+a.x)*(1.0+b.y)-a.y*b.x;
    return jka_crest_spilling_cue(jac,center.y,waves.sea.x);
}


