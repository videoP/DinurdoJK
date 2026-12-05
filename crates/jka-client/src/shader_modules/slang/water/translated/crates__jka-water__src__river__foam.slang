// WP04 translated source fragment: crates/jka-water/src/river/foam.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.


struct RiverFoamSettings {
    float4 fits;
    float4 velocity;
    float4 presentation;
    float4 shading;
    float4 base_color;
    float4 scattering_color;
    float4 scattering_velocity;
};struct RiverFoam {
    float3 normal;
    float mask;
    float scattering_mask;
    float total;
    float opacity;
    float3 scattering;
};float river_foam_power(float base, float exponent) {
    if (base>2.980233e-8) {return pow(base,exponent);}return 0.0;
}
RiverFoam river_foam_present(float field, float4 detail, float magnitude, RiverFoamSettings s) {
    let low=lerp(1.0, smoothstep(s.velocity.y,s.velocity.z,magnitude), 1.0-clamp(s.velocity.x,0.0,1.0));
    let mask=(river_foam_power(clamp(field*s.fits.x,0.0,1.0),s.fits.y)/s.fits.x)*low;
    let scatter_mask=river_foam_power(clamp(field*s.fits.z,0.0,1.0),s.fits.w)/s.fits.z;
    let black=smoothstep(1.0-clamp(mask,0.0,1.0),1.0,clamp(detail.a,0.0,1.0));
    let combined=lerp(black, mask*detail.a, s.presentation.z);
    let primary=river_foam_power(combined,s.presentation.y)*s.presentation.x;
    let total=smoothstep(0.0,s.presentation.w,clamp(max(primary,0.0),0.0,1.0));
    let normal=normalize(lerp(detail.xyz, float3(0.0,0.0,1.0), s.velocity.w));
    let scatter_alpha=max(smoothstep(s.scattering_velocity.x,s.scattering_velocity.y,magnitude),scatter_mask);
    return RiverFoam(normal,mask,scatter_mask,total,total*s.shading.x,(s.scattering_color.xyz*s.scattering_color.w)*scatter_alpha);
}
float2[4] river_foam_cubic_weights(float2 d) {
    return wp_array_070a0c395f(-1.0/3.0*d+0.5*d*d-1.0/6.0*d*d*d,
        float2(1.0)-d*d+0.5*(d*d*d-d),d+0.5*(d*d-d*d*d),1.0/6.0*(d*d*d-d));
}
float4 river_foam_field(Texture2D<float4> tex, SamplerState clamped_sampler, float2 uv) {
    let dims=int2(wp_dims(tex, 0));let position=uv*float2(dims)-float2(0.5);
    let cell=int2(floor(position));
    if (any(cell<int2(1))||any(cell>=dims-int2(2))) {return wp_sample_level(tex, clamped_sampler, uv, 0.0);}
    let weights=river_foam_cubic_weights(position-float2(cell));
    var minv=float4(3.402823466e+38);var maxv=float4(-3.402823466e+38);var value=float4(0.0);
    for(var j=0u;j<4u;j++) {
        var row=float4(0.0);
        for(var i=0u;i<4u;i++) {
            let v=wp_load(tex, cell+int2(int(i)-1,int(j)-1), 0);
            row+=weights[i].x*v;minv=min(v,minv);maxv=max(v,maxv);
        }
        value+=weights[j].y*row;
    }
    return min(max(value,minv),maxv);
}
struct RiverFoamAttributes {
    float3 base_color;
    float roughness;
    float specular;
    float opacity;
};RiverFoamAttributes river_foam_attributes(RiverFoamAttributes incoming, RiverFoam foam, RiverFoamSettings s) {
    return RiverFoamAttributes(lerp(incoming.base_color, s.base_color.xyz, foam.opacity),lerp(incoming.roughness, s.shading.y, foam.opacity),lerp(incoming.specular, s.shading.z, foam.opacity),incoming.opacity+foam.opacity);
}
RiverFoam river_live_grid_foam(Texture2D<float4> fluid_tex, Texture2D<float4> normal_tex, SamplerState normal_sampler, Texture2D<float4> foam_field, SamplerState field_sampler, Texture2D<float4> foam_detail, SamplerState detail_sampler, float2 uv, float2 world_xy, float time, RiverAdvection advection, RiverFoamSettings s) {
    let fluid=river_live_field(fluid_tex,uv);let base=wp_sample_level(normal_tex, normal_sampler, uv, 0.0).xyz;
    let detail=river_wave_fragment(foam_detail,detail_sampler,world_xy,fluid.zw,base,time,advection);
    let field=river_foam_field(foam_field,field_sampler,uv).r;
    return river_foam_present(field,detail,length(fluid.zw),s);
}




float4 river_foam_field_lod(Texture2D<float4> tex, SamplerState clamped_sampler, float2 uv, float2 lod) {
    let dims=float2(wp_dims(tex, 0));
    let dx=ddx(uv)*dims;
    let dy=ddy(uv)*dims;
    let pixel_cells=max(length(dx),length(dy));
    
    if (lod.x >= 1.5 && log2(max(pixel_cells,1e-8)) >= max(lod.y-3.415,0.0)) {
        return wp_sample_level(tex, clamped_sampler, uv, 0.0);
    }
    return river_foam_field(tex,clamped_sampler,uv);
}


RiverFoam river_live_grid_foam_lod(Texture2D<float4> fluid_tex, Texture2D<float4> normal_tex, SamplerState normal_sampler, Texture2D<float4> foam_field, SamplerState field_sampler, Texture2D<float4> foam_detail, SamplerState detail_sampler, float2 uv, float2 world_xy, float time, RiverAdvection advection, RiverFoamSettings s, float2 material_lod) {
    let fluid=river_live_field(fluid_tex,uv);
    let base=wp_sample_level(normal_tex, normal_sampler, uv, 0.0).xyz;
    let detail=river_wave_fragment_lod(foam_detail,detail_sampler,world_xy,fluid.zw,base,time,advection,material_lod);
    let field=river_foam_field_lod(foam_field,field_sampler,uv,material_lod).r;
    return river_foam_present(field,detail,length(fluid.zw),s);
}

func wp_array_070a0c395f(a0: float2, a1: float2, a2: float2, a3: float2) -> float2[4] { var a: float2[4] = {a0, a1, a2, a3}; return a; }
