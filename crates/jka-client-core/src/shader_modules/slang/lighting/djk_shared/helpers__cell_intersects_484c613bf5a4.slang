

bool cell_intersects(Geometry g, int3 c, uint level) {
let sz = cell_size(level);
    let lo = float3(c)*sz;
    let hi = float3(c+int3(1))*sz;
    return distance(clamp(g.position_radius.xyz, lo, hi), g.position_radius.xyz) < g.position_radius.w;
}
