

float3x3 tangent_basis(float3 n) {
let helper = djk_select(float3(1,0,0),float3(0,0,1),abs(n.x)>0.99);
    let tangent = normalize(cross(n,helper));
    return float3x3(tangent,normalize(cross(n,tangent)),n);
}
