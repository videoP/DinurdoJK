// WP04 translated source fragment: crates/jka-water/src/river/surface.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.




float3 river_blend_normals(float3 n1, float3 n2) {
    let a=1.0/(1.0+n1.z);let b=-n1.x*n1.y*a;
    var b1=float3(1.0-n1.x*n1.x*a,b,-n1.x);
    var b2=float3(b,1.0-n1.y*n1.y*a,-n1.y);
    if (n1.z < -0.9999999) {b1=float3(0.0,-1.0,0.0);b2=float3(-1.0,0.0,0.0);}
    return n2.x*b1+n2.y*b2+n2.z*n1;
}
float3 river_safe_normalize(float3 n) {
    let squared=dot(n,n);
    
    if (abs(squared-1e-6)>1e-5 && squared>=1e-6) {return normalize(n);}
    return float3(0.0,0.0,1.0);
}
float3 river_surface_normal(float3 base, float3 wpo_rgb, float3 detail_rgb, float magnitude, RiverMotion motion, RiverWaveHeight height, float3 foam_normal, float total_foam, float foam_opacity, float opacity_mask) {
    let atten=lerp(1.0, smoothstep(height.attenuation.y,height.attenuation.z,magnitude), 1.0-clamp(height.attenuation.x,0.0,1.0));
    var power=0.0;if (atten>2.980233e-8) {power=pow(atten,height.attenuation.w);}
    let with_wpo=lerp(base, river_blend_normals(base,wpo_rgb), clamp(power*height.camera.x,0.0,1.0));
    let detail_atten=lerp(1.0, smoothstep(motion.attenuation.y,motion.attenuation.z,magnitude), 1.0-clamp(motion.attenuation.x,0.0,1.0))*motion.attenuation.w;
    let with_detail=lerp(with_wpo, river_blend_normals(with_wpo,detail_rgb), clamp(detail_atten,0.0,1.0));
    let foam=river_blend_normals(with_wpo,foam_normal)*foam_opacity;
    var result=lerp(with_detail, foam, total_foam);
    if (opacity_mask<1e-8) {result=float3(0.0);}
    return river_safe_normalize(result);
}
struct RiverMasks {
    float water_opacity;
    float simulation_mask;
    float material_mask;
};RiverMasks river_surface_masks(float depth, float opacity, float2 uv, float2 dimensions, float incoming_mask, float pixel_depth, float custom_depth) {
    let water_opacity=select(depth>1e-8, 1.0, 0.0)*opacity;
    let dx=1.0/dimensions;
    let inside=all(uv>=dx)&&all(uv<=float2(1.0)-dx);
    let sim_mask=select(inside&&water_opacity>1e-8, 1.0, 0.0);
    let custom_visible=select(abs(pixel_depth-custom_depth)>1e-5&&pixel_depth<custom_depth, 1.0, 0.0);
    return RiverMasks(water_opacity,sim_mask,(incoming_mask*sim_mask)*custom_visible);
}



float3 river_live_grid_normal_lod(Texture2D<float4> fluid_tex, Texture2D<float4> normal_tex, SamplerState normal_sampler, Texture2D<float4> detail_tex, SamplerState detail_sampler, float2 uv, float2 world_xy, float time, RiverMotion motion, RiverAdvection wpo_advection, RiverAdvection detail_advection, RiverWaveHeight height, float3 foam_normal, float total_foam, float foam_opacity, float opacity_mask, float2 material_lod) {
    let fluid=river_live_field(fluid_tex,uv);
    let base=wp_sample_level(normal_tex, normal_sampler, uv, 0.0).xyz;
    let wpo=river_wave_fragment_lod(detail_tex,detail_sampler,world_xy,fluid.zw,base,time,wpo_advection,material_lod).xyz;
    let detail=river_wave_fragment_lod(detail_tex,detail_sampler,world_xy,fluid.zw,base,time,detail_advection,material_lod).xyz;
    return river_surface_normal(base,wpo,detail,length(fluid.zw),motion,height,foam_normal,total_foam,foam_opacity,opacity_mask);
}


float3 river_live_grid_normal(Texture2D<float4> fluid_tex, Texture2D<float4> normal_tex, SamplerState normal_sampler, Texture2D<float4> detail_tex, SamplerState detail_sampler, float2 uv, float2 world_xy, float time, RiverMotion motion, RiverAdvection wpo_advection, RiverAdvection detail_advection, RiverWaveHeight height, float3 foam_normal, float total_foam, float foam_opacity, float opacity_mask) {
    return river_live_grid_normal_lod(fluid_tex,normal_tex,normal_sampler,detail_tex,detail_sampler,uv,world_xy,time,motion,wpo_advection,detail_advection,height,foam_normal,total_foam,foam_opacity,opacity_mask,float2(0.0,4.0));
}


