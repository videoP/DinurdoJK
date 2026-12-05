// WP03 source port; original WGSL remains authoritative until validation.
float4 project(float4 columns[4], float4 p) {
    return columns[0]*p.x + columns[1]*p.y + columns[2]*p.z + columns[3]*p.w;
}
uint countOf<T>(StructuredBuffer<T> b) { uint n, stride; b.GetDimensions(n,stride); return n; }
uint countOf<T>(RWStructuredBuffer<T> b) { uint n, stride; b.GetDimensions(n,stride); return n; }
uint2 dimensions(Texture2D<float> t, uint mip) { uint w,h,levels; t.GetDimensions(mip,w,h,levels); return uint2(w,h); }
uint2 dimensions(RWTexture2D<float> t) { uint w,h; t.GetDimensions(w,h); return uint2(w,h); }

