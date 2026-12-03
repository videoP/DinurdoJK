// Share the FFT displacements needed by the central-difference Jacobian
// across each 8x8 output tile. The 1-cell halo preserves both +/- samples.
// Original: five displacement() evaluations per output texel.
// Tiled: 100 displacement() evaluations per 64 output texels, at the same
// spacing and with the same central-difference / spilling equations.
// Workgroup f32 values avoid intermediate f16 texture quantization.
var<workgroup> crest_stencil: array<vec3<f32>, 100>;
fn capture_fill_crest_stencil(lane:u32,tile:vec3<u32>,dims:vec2<u32>,h:f32) {
    // All 64 lanes participate, including at a partial boundary tile.
    // This is required before the workgroup barrier below.
    for (var n=lane; n<100u; n+=64u) {
        let local=vec2<i32>(i32(n%10u)-1,i32(n/10u)-1);
        let sample_pixel=vec2<i32>(tile.xy*8u)+local;
        let uv=(vec2<f32>(sample_pixel)+0.5)/vec2<f32>(dims)-0.5;
        let xz=capture.domain.xy+vec2<f32>(uv.x,-uv.y)*capture.domain.z;
        crest_stencil[n]=displacement(xz,h);
    }
}
fn capture_crest_density(id:vec3<u32>,h:f32)->f32 {
    let cell=(id.y%8u+1u)*10u+(id.x%8u+1u);
    let center=crest_stencil[cell];
    let a=(crest_stencil[cell+1u].xz-crest_stencil[cell-1u].xz)/(2.0*h);
    // Texture V increases toward negative world Z; reverse the Y texel delta.
    let b=(crest_stencil[cell-10u].xz-crest_stencil[cell+10u].xz)/(2.0*h);
    let jac=(1.0+a.x)*(1.0+b.y)-a.y*b.x;
    return jka_crest_spilling_cue(jac,center.y,waves.sea.x);
}
