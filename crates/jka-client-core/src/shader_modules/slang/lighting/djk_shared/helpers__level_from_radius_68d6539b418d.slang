

uint level_from_radius(float r) {
return min(7u, firstbithigh(max(1u, uint(r / cell_size(0u) + 0.5))));
}


float hash01(uint id) {
var x = id;
    x = (x ^ (x >> 16u)) * 0x7feb352du;
    x = (x ^ (x >> 15u)) * 0x846ca68bu;
    x = x ^ (x >> 16u);
    return float(x & 0xffffffu) / 16777216.0;
}


uint stable_level(float3 p, float radius, uint id, bool snap) {
let desired_level = continuous_level(p);
    if (snap) { return uint(clamp(floor(desired_level), 0.0, 7.0)); }
    let current = level_from_radius(radius);
    let dither = hash01(id) - 0.5;
    if (desired_level >= float(current) + 1.25 + dither) { return min(current+1u, 7u); }
    if (desired_level < float(current) - 0.25 + dither) { return current - min(current,1u); }
    return current;
}


float recycle_probability(float3 p, uint surfel_count, State s) {
let recency=smoothstep(32.0,200.0,float(recycle(s)));
    let distance_bias=lerp(1.0,3.0,sat(distance(p,frame.camera_scale.xyz)/(200.0*frame.camera_scale.w)));
    let pressure=float(surfel_count)/80000.0;
    let overflow=sat(pressure-1.0);
    let trickle=sat((pressure-0.75)/max(1e-3,1.0-0.75));
    var probability=max(recency*distance_bias*0.02*trickle,overflow*distance_bias*0.25);
    if ((s.properties&(1u<<19u))!=0u) { probability=max(probability,0.1); }
    return probability;
}
