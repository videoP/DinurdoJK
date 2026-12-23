float3 river_slw_octahedral_decode(float2 e) {
    var n=float3(e,1.0-abs(e.x)-abs(e.y));
    let t=max(-n.z,0.0);
    n.x+=djk_select(t,-t,n.x>=0.0);
    n.y+=djk_select(t,-t,n.y>=0.0);
    return normalize(n);
}

// DiffuseIndirectLighting from the classic texels at a river-space normal.
float3 river_slw_classic_indirect(float4 ambient, float4 directed, float3 normal) {
    let dir=river_slw_octahedral_decode(float2(ambient.w,directed.w));
    return ambient.rgb+max(dot(normal,dir),0.0)*directed.rgb;
}

// DiffuseIndirectLighting from Blue Water env_irradiance (irradiance / pi).
float3 river_slw_sky_indirect(float3 irradiance) {
    return irradiance/3.1415926535897932;
}

float3 river_slw_render_vector(float3 v) {
    return float3(v.x,v.z,-v.y);
}
