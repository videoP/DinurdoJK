

uint cell_index(int3 c, uint level) {
let u = asuint(c);
    let h = (u.x * 73856093u) ^ (u.y * 19349663u) ^ (u.z * 83492791u);
    return level * TABLE_SIZE + h % TABLE_SIZE;
}


float radial_weight(float dist2, float radius) {
return sq(sat(1.0-dist2/sq(radius)));
}


float geometry_weight(float3 delta, float3 n, float radius, float dist2, float dot_n) {
return radial_weight(dist2,radius)*pow(sat(dot_n),2.0)*sat(1.0-abs(dot(delta,n))/(radius*0.7));
}
