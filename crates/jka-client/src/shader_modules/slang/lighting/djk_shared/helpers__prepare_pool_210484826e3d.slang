

[shader("compute")]
[numthreads(1, 1, 1)]
void prepare_pool() {
pool[0].previous_live=counters[0].live_count+pool[0].births;
    counters[0].live_count = 0u;
    pool[0].dead_count = 0u;
    pool[0].spawn_requests = 0u;
    pool[0].births = 0u;
}


[shader("compute")]
[numthreads(64, 1, 1)]
void update_pool(uint3 gid : SV_DispatchThreadID) {
let id=gid.x;
    if (id>=frame.counts.x) { return; }
    let radius=unpack_radius(surfels[id].radius);
    if (radius>0.0) {
        let position=surfels[id].position;
        var s=load_state(id);
        if ((s.properties&(1u<<17u))!=0u) { s.properties &= ~(255u<<8u); }
        var rng=rng_init(uint2(id,0u),frame.counts.y);
        if (rng_float(rng)<recycle_probability(position,pool[0].previous_live,s)) {
            surfels[id].radius=0u;
        } else {
            let level=stable_level(position,radius,id,life(s)==0u);
            surfels[id].radius=pack_radius(cell_size(level));
            store_state(id,s);
            uint index = (uint)0; InterlockedAdd(counters[0].live_count,1u, index);
            alive[index]=id;
            return;
        }
    }
    uint index = (uint)0; InterlockedAdd(pool[0].dead_count,1u, index);
    dead[index]=id;
}


PackedSH pack_sh(SH sh) {
return djk_make_PackedSH(djk_pack2x16float(sh.c0.xy), djk_pack2x16float(float2(sh.c0.z, sh.c1.x)),
        djk_pack2x16float(sh.c1.yz), djk_pack2x16float(sh.c2.xy),
        djk_pack2x16float(float2(sh.c2.z, sh.c3.x)), djk_pack2x16float(sh.c3.yz));
}
