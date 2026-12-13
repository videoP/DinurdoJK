

float3 material_gi_vertex_coord(uint index, uint instance) {
if ((!ENABLE_VOXEL_GI || voxel_gi.origin_enabled.w <= 4.5 || instance != 0u)) {return float3(0.0);}
    let dim=textureDimensions(voxel_gi_area);
    if ((index>=dim.x*dim.y*dim.z/2u)) {return float3(0.0);}
    let i=index*2u;
    let p=int3(int(i%dim.x),int((i/dim.x)%dim.y),int(i/(dim.x*dim.y)));
    let a=textureLoad(voxel_gi_area,p,0);
    let b=textureLoad(voxel_gi_area,p+int3(1,0,0),0);
    return float3(a.xy+b.xy,a.z);
}
