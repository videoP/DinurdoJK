

float radial_weight(float dist2, float radius) {
return sq(sat(1.0-dist2/sq(radius)));
}


float geometry_weight(float3 delta, float3 n, float radius, float dist2, float dot_n) {
return radial_weight(dist2,radius)*pow(sat(dot_n),2.0)*sat(1.0-abs(dot(delta,n))/(radius*0.7));
}


float3x3 tangent_basis(float3 n) {
let helper = djk_select(float3(1,0,0),float3(0,0,1),abs(n.x)>0.99);
    let tangent = normalize(cross(n,helper));
    return float3x3(tangent,normalize(cross(n,tangent)),n);
}
