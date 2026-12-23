
[shader("vertex")]
float4 receiver_vertex(uint i : SV_VertexID) : SV_Position {
    let p=wp_array_e1a1b28256(float2(-1.0,-1.0),float2(3.0,-1.0),float2(-1.0,3.0));
    return float4(p[i],0.0,1.0);
}
bool in_water(float3 world) {
    if (!jka_water_contains(world.xz)) { return false; }
    let native=world*receiver.plane.z+float3(0.0,receiver.plane.x,0.0);
    for(var i=0u;i<uint(receiver.plane.y);i+=1u) {
        if (all(native>=receiver.minimum[i].xyz-float3(0.75)) &&
           all(native<=receiver.maximum[i].xyz+float3(0.75))) {
            return abs(receiver.maximum[i].y-receiver.plane.x)<=0.75;
        }
    }
    
    let bounds=jka_boundary.bounds;
    return jka_boundary.counts.y>0u && native.y<receiver.plane.x &&
        (any(native.xz<bounds.xy)||any(native.xz>bounds.zw));
}
float caustic_gain(float3 world, float depth) {
    
    let level=clamp(log(max(depth,2.0)/2.0)/log(2.5),0.0,3.0);
    let lo=int(floor(level));let hi=min(lo+1,3);
    let a=wp_sample_level(caustic_field, caustic_sampler, world.xz/(32.0*exp2(float(lo))), lo, 0.0).r;
    let b=wp_sample_level(caustic_field, caustic_sampler, world.xz/(32.0*exp2(float(hi))), hi, 0.0).r;
    return lerp(a, b, frac(level));
}
