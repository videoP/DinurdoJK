

uint rng_next(inout uint2 r) {
let a=r.x; let b=r.y^a;
    r=uint2(rng_rotl(a,26u)^b^(b<<9u),rng_rotl(b,13u));
    return a*0x9e3779bbu;
}


uint2 rng_init(uint2 id, uint f) {
var r=uint2(rng_hash((id.x<<16u)|id.y),rng_hash(f));
    let discarded=rng_next(r); return r;
}


float rng_float(inout uint2 r) {
return asfloat(0x3f800000u|(rng_next(r)>>9u))-1.0;
}
