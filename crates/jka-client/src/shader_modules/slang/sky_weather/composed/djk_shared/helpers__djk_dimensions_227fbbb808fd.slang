uint3 djk_dimensions(Texture3D<float4> tex, uint lod = 0) { uint w,h,d, levels; tex.GetDimensions(lod,w,h,d,levels); return uint3(w,h,d); }
