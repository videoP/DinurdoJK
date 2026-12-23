// WP04 translated source fragment: crates/jka-water/src/river/foam_field.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.



uint3 river_foam_rand3d_pcg16(int3 p) {
    var v=asuint(p)*1664525u+1013904223u;
    v.x+=v.y*v.z;v.y+=v.z*v.x;v.z+=v.x*v.y;
    v.x+=v.y*v.z;v.y+=v.z*v.x;v.z+=v.x*v.y;
    return v>>uint3(16u);
}
float3 river_foam_gradient(uint r) {
    
    return float3(uint3(r)&uint3(0x8000u,0x4000u,0x2000u))*float3(1.0/16384.0,1.0/8192.0,1.0/4096.0)-1.0;
}

float4[3] river_foam_jacobian_simplex(float3 v) {
    let tet=floor(v+v.x/3.0+v.y/3.0+v.z/3.0);
    let base=tet-tet.x/6.0-tet.y/6.0-tet.z/6.0;
    let f=v-base;
    let g=step(f.yzx,f.xyz);let h=1.0-g.zxy;
    let a1=min(g,h)-1.0/6.0;let a2=max(g,h)-1.0/3.0;
    var corners=wp_array_cfdd4dbe90(base,base+a1,base+a2,base+0.5);
    var fv: float3[4] = (float3[4])0;var gvec: float3[4][3] = (float3[4][3])0;var grad: float4[3] = (float4[3])0;
    for(var c=0u;c<4u;c++) {
        fv[c]=v-corners[c];
        let r=river_foam_rand3d_pcg16(int3(floor(6.0*corners[c]+0.5)));
        for(var a=0u;a<3u;a++) {gvec[a][c]=river_foam_gradient(r[a]);grad[a][c]=dot(gvec[a][c],fv[c]);}
    }
    let scale=1024.0/375.0;
    let s=saturate(2.0*float4(dot(fv[0],fv[0]),dot(fv[1],fv[1]),dot(fv[2],fv[2]),dot(fv[3],fv[3])));
    let sv=1.0*scale+s*(-3.0*scale+s*(3.0*scale-s*scale));
    let ds=-12.0*scale+s*(24.0*scale-s*12.0*scale);
    var j: float4[3] = (float4[3])0;
    for(var a=0u;a<3u;a++) {
        
        var blended=float3(0.0);var derivative=float3(0.0);
        for(var c=0u;c<4u;c++) {blended+=sv[c]*gvec[a][c];derivative+=(ds[c]*fv[c])*grad[a][c];}
        j[a]=float4(blended+derivative,dot(sv,grad[a]));
    }
    return j;
}
float3 river_foam_curl(float3 xyz, float3 offset_from_seed) {
    let j=river_foam_jacobian_simplex(xyz+offset_from_seed);
    return float3(j[1][2]-j[2][1],j[2][0]-j[0][2],j[0][1]-j[1][0]);
}

float river_foam_criterion(float value, float low, float high, float multiplier) {
    return smoothstep(low,high,value)*multiplier;
}

func wp_array_cfdd4dbe90(a0: float3, a1: float3, a2: float3, a3: float3) -> float3[4] { var a: float3[4] = {a0, a1, a2, a3}; return a; }
