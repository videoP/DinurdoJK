

float2 hemi_encode(float3 v) {
let p = v.xy/(abs(v.x)+abs(v.y)+v.z);
    return float2(p.x+p.y,p.x-p.y);
}


float3 sh_irradiance(SH sh, float3 n) {
return sh.c0.xyz*(PI*BASIS_L0) + (2.0*PI/3.0*BASIS_L1)*(sh.c1.xyz*n.y+sh.c2.xyz*n.z+sh.c3.xyz*n.x);
}
