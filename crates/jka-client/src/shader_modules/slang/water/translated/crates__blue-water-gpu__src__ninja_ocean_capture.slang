// WP04 translated source fragment: crates/blue-water-gpu/src/ninja_ocean_capture.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.




struct CaptureParams {
    float4 domain;
    float4 eye_time;
    float4 config;
};
[[vk::binding(0, 0)]] ConstantBuffer<CaptureParams> capture : register(b0, space0);
[[vk::binding(1, 0)]] [vk::image_format("rgba16f")] RWTexture2D<float4> output_crest : register(u1, space0);
[[vk::binding(2, 0)]] StructuredBuffer<float4> contact_points : register(t2, space0);
[[vk::binding(3, 0)]] RWStructuredBuffer<uint> contact_flags : register(u3, space0);
[[vk::binding(4, 0)]] Texture2D<float4> previous_pd : register(t4, space0);
[[vk::binding(5, 0)]] Texture2D<float4> tile1 : register(t5, space0);
[[vk::binding(6, 0)]] Texture2D<float4> tile2 : register(t6, space0);
[[vk::binding(7, 0)]] SamplerState clamp_sampler : register(s7, space0);
[[vk::binding(8, 0)]] SamplerState repeat_sampler : register(s8, space0);
float2 capture_uv(float2 xz) {
    let d=(xz-capture.domain.xy)/capture.domain.z;
    return float2(d.x,-d.y)+0.5;
}
float3 capture_cm(float3 p) {
    return float3(p.x,-p.z,p.y+capture.domain.w)*100.0;
}
float3 capture_macro(float2 grid, float spacing) {
    if (capture.config.x < 0.5) { return float3(0.0); }
    let d=displacement(grid,spacing);
    let scale=jka_crest_scale_from_bounds(jka_crest_bounds,1.0,0.0,3.0);
    return float3(d.x*scale,d.y,d.z*scale);
}
[shader("compute")]
[numthreads(8, 8, 1)]
void crest(uint3 id : SV_DispatchThreadID, uint lane : SV_GroupIndex, uint3 tile : SV_GroupID) {
    let dims=wp_dims(output_crest);
    let h=capture.domain.z/float(max(dims.x,dims.y));
    if (capture.config.x > 0.5) {
        capture_fill_crest_stencil(lane,tile,dims,h);
    }
    GroupMemoryBarrierWithGroupSync();
    if (any(id.xy>=dims)) {return;}
    var density=0.0;
    if (capture.config.x > 0.5) {
        density=capture_crest_density(id,h);
    }
    wp_store(output_crest, int2(id.xy), float4(0.0,0.0,density,0.0));
}

float2 capture_height(float2 world_xz) {
    let spacing=capture.config.z;
    
    
    var grid=world_xz;
    for(var i=0;i<12;i++) {grid=lerp(grid, world_xz-capture_macro(grid,spacing).xz, 0.6);}
    let d=capture_macro(grid,spacing);
    let w=float3(grid.x+d.x,d.y,grid.y+d.z);
    let uv=capture_uv(w.xz);
    let share=1.0-smoothstep(0.45,0.5,max(abs(uv.x-0.5),abs(uv.y-0.5)));
    let wpo=ninja_ocean_wpo_cm(previous_pd,tile1,tile2,clamp_sampler,repeat_sampler,
        uv,capture_cm(w),capture_cm(capture.eye_time.xyz),float3(0.0,0.0,1.0),capture.eye_time.w,share);
    return float2(d.y+wpo.z*0.01,length(w.xz-world_xz));
}
[shader("compute")]
[numthreads(64, 1, 1)]
void contacts(uint3 id : SV_DispatchThreadID) {
    if (id.x>=uint(capture.config.y)) {return;}
    let p=contact_points[id.x];
    let h=capture_height(p.xy);
    contact_flags[id.x]=select(p.z<=h.x && h.x<=p.w && h.y<=0.2, 1u, 0u);
}
[[vk::binding(0, 3)]] RWStructuredBuffer<float4> eye_result : register(u0, space3);
[shader("compute")]
[numthreads(1, 1, 1)]
void eye_height() {
    let h=capture_height(capture.eye_time.xz);
    eye_result[1]=float4(h,1.0,0.0);
}
struct NinjaProbeParams {
    float4x4 inverse_projection;
    float4x4 camera_world;
    float4 camera;
};

[[vk::binding(1, 3)]] ConstantBuffer<NinjaProbeParams> water_probe : register(b1, space3);
[[vk::binding(2, 3)]] [vk::image_format("rgba16f")] RWTexture2D<float4> probe_out : register(u2, space3);
[[vk::binding(3, 3)]] RWStructuredBuffer<float4> probe_eye : register(u3, space3);


[shader("compute")]
[numthreads(1, 1, 1)]
void underwater_eye_height() {
    let h = capture_height(water_probe.camera.xz);
    probe_eye[0] = float4(h, 0.0, 0.0);
}
[shader("compute")]
[numthreads(8, 8, 1)]
void underwater_probe(uint3 id : SV_DispatchThreadID) {
    let size=wp_dims(probe_out);
    if (any(id.xy>=size)) {return;}
    if (water_probe.camera.w<=0.0) {
        wp_store(probe_out, id.xy, float4(-1.0,-1.0,0.0,1.0));return;
    }
    let ray=screen_ray((float2(id.xy)+0.5)/float2(size),water_probe.inverse_projection,water_probe.camera_world,water_probe.camera.w);
    let eye=water_probe.camera.xyz;
    let h=capture_height(ray.start.xz);
    let e=probe_eye[0].xy;
    let depth=select(h.y<=0.2 && jka_water_column_contains(ray.start), h.x-ray.start.y, -1.0);
    let eye_depth=select(e.y<=0.2 && jka_water_column_contains(eye), e.x-eye.y, -1.0);
    wp_store(probe_out, id.xy, float4(depth,eye_depth,0.0,1.0));
}


