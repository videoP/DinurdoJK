// DinurdoJK world-space receiver grid for the surfel cache (r_rcMethod 4).
// Surfaces without BSP lightmap UVs (vertex-lit misc_models, map props) have
// no atlas texel, so they read irradiance from this grid instead. Each probe
// gathers the cache exactly as a bounce-ray hit does (sample_cache_impl with
// feedback weights: radial/normal coverage plus depth-moment visibility), once
// per ambient-cube axis direction. Not an upstream Wicked feature.
//
// Output: one 3D texture, the six faces stacked along Z (+X,-X,+Y,-Y,+Z,-Z),
// rgb = irradiance in the atlas units (the BSP receiver applies /PI), a = 1
// where surfels covered that face. A probe whose six faces found no surfel at
// all keeps its previous value: the cache only lives near the camera.
struct ProbeUpdate { start: u32, count: u32, total: u32, _pad: u32, dims: vec4<u32> }
@group(0) @binding(22) var<storage,read> probe_points: array<vec4<f32>>;
@group(0) @binding(23) var<uniform> probe_update: ProbeUpdate;
@group(0) @binding(24) var probe_out: texture_storage_3d<rgba16float,write>;

const PROBE_FACES = array<vec3<f32>, 6>(
    vec3<f32>(1.0, 0.0, 0.0), vec3<f32>(-1.0, 0.0, 0.0),
    vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(0.0, -1.0, 0.0),
    vec3<f32>(0.0, 0.0, 1.0), vec3<f32>(0.0, 0.0, -1.0),
);

@compute @workgroup_size(64)
fn probe_gather(@builtin(global_invocation_id) gid: vec3<u32>) {
    if gid.x>=probe_update.count { return; }
    let index=(probe_update.start+gid.x)%probe_update.total;
    let point=probe_points[index];
    if point.w<0.5 { return; }
    let dims=probe_update.dims.xyz;
    let x=index%dims.x;
    let y=(index/dims.x)%dims.y;
    let z=index/(dims.x*dims.y);
    var directions=PROBE_FACES;
    var faces: array<vec4<f32>, 6>;
    var any_cover=false;
    for (var f=0u; f<6u; f++) {
        let g=sample_cache_impl(point.xyz,directions[f],true,false).irradiance_weight;
        if g.w>0.0 {
            // Feedback weights carry Wicked's 0.95 retention; undo it so the
            // grid matches the atlas resolve's units.
            faces[f]=vec4<f32>(min(max(g.xyz*(PI/0.95),vec3<f32>(0.0)),vec3<f32>(65504.0)),1.0);
            any_cover=true;
        } else {
            faces[f]=vec4<f32>(0.0);
        }
    }
    if !any_cover { return; }
    for (var f=0u; f<6u; f++) {
        textureStore(probe_out,vec3<i32>(i32(x),i32(y),i32(z+f*dims.z)),faces[f]);
    }
}
