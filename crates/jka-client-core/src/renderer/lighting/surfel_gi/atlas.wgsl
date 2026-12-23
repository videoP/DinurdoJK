// DinurdoJK surface-space reconstruction. The surfel gather itself is the
// existing Wicked coverage implementation (core.wgsl). UV rasterization and
// nearest-chart gutter positions are produced once by the existing BSP bake.
struct AtlasLuxel {
    position_page: vec4<f32>, // xyz renderer space, w bitcast page
    normal_xy: vec4<f32>,     // xyz unit normal, w bitcast x | y<<16
}
struct AtlasUpdate { start: u32, count: u32, total: u32, hold: u32 }
@group(0) @binding(19) var<storage,read> atlas_luxels: array<AtlasLuxel>;
@group(0) @binding(20) var<uniform> atlas_update: AtlasUpdate;
@group(0) @binding(21) var atlas_out: texture_storage_2d_array<rgba16float,write>;

@compute @workgroup_size(64)
fn atlas_reconstruct(@builtin(global_invocation_id) gid: vec3<u32>) {
    if gid.x>=atlas_update.count { return; }
    let index=atlas_update.start+gid.x;
    if index>=atlas_update.total { return; }
    let luxel=atlas_luxels[index];
    // Luxel inside solid: no gather, filled by surfel_atlas_filter.slang.
    if dot(luxel.normal_xy.xyz,luxel.normal_xy.xyz)<0.25 { return; }
    let page=bitcast<u32>(luxel.position_page.w);
    let xy=bitcast<u32>(luxel.normal_xy.w);
    // Use exactly the visible-gather weights (not the looser feedback
    // weights). Atlas queries must not keep offscreen surfels artificially
    // alive. The screen spawn/coverage pass owns the camera-visible bit.
    let g=sample_cache_impl(luxel.position_page.xyz,luxel.normal_xy.xyz,false,false).irradiance_weight;
    // No surfel covers this luxel now (its surfels were recycled off screen).
    // Zero here is missing data, not darkness: keep the last valid value.
    if g.w<=0.0 && atlas_update.hold!=0u { return; }
    // Existing BSP material receiver applies Lambert's /PI. Match the
    // screen resolve's unit conversion, and clamp to finite FP16 range.
    var rgb=vec3<f32>(0.0);
    if g.w>0.0 { rgb=min(max(g.xyz*PI,vec3<f32>(0.0)),vec3<f32>(65504.0)); }
    textureStore(atlas_out,vec2<i32>(i32(xy&65535u),i32(xy>>16u)),i32(page),vec4<f32>(rgb,select(0.0,1.0,g.w>0.0)));
}

@compute @workgroup_size(8,8,1)
fn atlas_clear(@builtin(global_invocation_id) gid: vec3<u32>) {
    if any(gid.xy>=textureDimensions(atlas_out)) { return; }
    textureStore(atlas_out,vec2<i32>(gid.xy),i32(gid.z),vec4<f32>(0.0));
}
