// SPWI resolve, DX12 DeferredLightingPassPS.hlsl (directional resolve); see
// core_lib.wgsl. Ray generation, tracing and merging run fused in trace.wgsl.
@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var<storage, read> receivers: array<Receiver>;
@group(0) @binding(3) var<storage, read> near_field: array<vec4<f32>>;
@group(0) @binding(6) var<storage, read_write> irradiance: array<vec4<f32>>;
// Declared for core_lib.wgsl's merge helpers; not used by the resolve.
@group(0) @binding(4) var<storage, read> far_field: array<vec4<f32>>;

@compute @workgroup_size(64, 1, 1)
fn resolve_diffuse(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x + id.y * params.dispatch_width;
    if i >= params.screen.x * params.screen.y { return; }
    let recv = receivers[i];
    if recv.position.w <= 0.0 { irradiance[i] = vec4<f32>(0.0); return; }
    let n = recv.normal.xyz * inverseSqrt(max(dot(recv.normal.xyz, recv.normal.xyz), 1e-12));
    let pixel = vec2<u32>(i % params.screen.x, i / params.screen.x);
    let probe = min(pixel / params.spacing, params.probes - 1u);
    var blend=Blend(probe,probe,vec4<f32>(1,0,0,0));
    if (params.depth_aware!=0u) {
        blend=blend_probes((vec2<f32>(pixel)+0.5)/f32(params.spacing)-0.5,params.probes,params.spacing,recv);
    }
    var sum = vec3<f32>(0.0);
    for (var y = 0u; y < params.ray_dim; y++) {
        for (var x = 0u; x < params.ray_dim; x++) {
            let a = vec2<u32>(x,y);
            var incoming=near_field[atlas_index(probe,a,params.probes,params.ray_dim)].rgb;
            if (params.depth_aware!=0u) {
                let p0=blend.p0; let p1=blend.p1; let w=blend.weights;
                incoming=near_field[atlas_index(p0,a,params.probes,params.ray_dim)].rgb*w.x
                    +near_field[atlas_index(vec2<u32>(p1.x,p0.y),a,params.probes,params.ray_dim)].rgb*w.y
                    +near_field[atlas_index(vec2<u32>(p0.x,p1.y),a,params.probes,params.ray_dim)].rgb*w.z
                    +near_field[atlas_index(p1,a,params.probes,params.ray_dim)].rgb*w.w;
            }
            sum += incoming * max(dot(n,probe_direction(a,params.ray_dim)),0.0);
        }
    }
    // Equal-area sphere samples integrate to 4*pi/N. Output is irradiance, not
    // shaded color; the consuming diffuse BRDF must multiply by albedo/pi.
    irradiance[i] = vec4<f32>(sum * (12.566370614359172 / f32(params.ray_dim * params.ray_dim)), 1.0);
}
