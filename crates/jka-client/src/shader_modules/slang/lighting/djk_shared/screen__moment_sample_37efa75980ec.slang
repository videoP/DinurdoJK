

float2 moment_sample(uint id, float3 n, float3 direction) {
var hemi_local=normalize(mul(direction, transpose(tangent_basis(n))));
    hemi_local.z=sat(hemi_local.z);
    
    if (dot(hemi_local,hemi_local)==0.0) { hemi_local=float3(0,0,1); }
    let pixel=clamp((hemi_encode(hemi_local)*0.5+0.5)*4.0,float2(0.5),float2(3.5));
    return filter_moment(id,pixel);
}


float visibility_weight(uint id, float3 n, float3 delta, float dist) {
if (dist==0.0) { return 1.0; }
    return moment_weight(moment_sample(id,n,delta/dist),moment_distance(dist));
}
