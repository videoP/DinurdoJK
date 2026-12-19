// Ported from ShoreBreak (c) 2026 Christopher Canavan, MIT.
// See release-licenses/ShoreBreak-MIT.txt. Source lengths and times are metres and seconds.
struct ShoreSample {
    float2 xz;
    float2 n;
    Brk a,b;
};
ShoreSample sampleBeach(float4 cell, float2 world, out float4 wa, out float4 wb) {
    BreakSlice a=slices[int(cell.y)], b=slices[int(cell.z)];
    alignFronts(a,b);
    float4 axis=lerp(a.axis,b.axis,cell.w);
    ShoreSample q;
    q.n=normalize(axis.zw+1.e-8);
    wa=coastWave(a.wave,b.wave,cell.w);
    wb=coastWave(a.tail,b.tail,cell.w);
    // The closest segment is cached per bed cell. Extend its tangent to
    // the actual evaluation point so the curl keeps moving between cells.
    float x=wa.z+dot(world-axis.xy,shoreTangent(q.n));
    wa.z=wb.z=x;
    q.a=brkAt(wa);
    q.b=brkAt(wb);
    q.xz=float2(q.a.x, SB_LANDING+dot(world-axis.xy,q.n));
    return q;
}
ShoreSample sampleBeach(float4 cell,float2 world) {
    float4 wa,wb;
    return sampleBeach(cell,world,wa,wb);
}
