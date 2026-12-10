// DX12 RCRaytraceRT.hlsl closest-hit/miss port for a shared WGPU TLAS.
// Alpha candidate functions are composed from the actual rt_core.wgsl.
// The optional explicit directional one-bounce evaluation is a DinurdoJK
// extension, not a feature of the DX12 reference.
struct TraceParams {
    counts: vec4<u32>, // z last cascade, w source flags (x, y unused)
    camera_pos_time: vec4<f32>,
    sun_direction: vec4<f32>, // xyz toward sun, w maximum visibility ray distance
    sun_irradiance: vec4<f32>, // linear irradiance normal to the source
    moon_direction: vec4<f32>,
    moon_irradiance: vec4<f32>,
    settings: vec4<f32>, // x surface bias, y sky gain, z sky visibility distance
    emitter_counts: vec4<u32>, // x finite emitter count, y bounce area samples, z sky samples
    history_vp: mat4x4<f32>, // previous frame's world-to-clip (FEEDBACK only)
    history_camera: vec4<f32>, // previous frame's camera position, w > 0 when valid
};
struct RtAlphaVertex { position_u: vec4<f32>, normal_v: vec4<f32>, lightmap_alpha: vec4<f32> };
struct RtAlphaGeometry { values: vec4<u32> };
struct RtAlphaMaterial {
    header: vec4<u32>, vector_s: vec4<f32>, vector_t: vec4<f32>,
    mods: array<vec4<f32>,8>, color: vec4<f32>, params: vec4<f32>, texture: vec4<u32>,
};
struct RtAlphaTexture { values: vec4<u32> };
@group(0) @binding(0) var<uniform> camera: TraceParams;
// Merged interval atlas of this cascade (core_lib.wgsl layout).
@group(0) @binding(2) var<storage,read_write> samples: array<vec4<f32>>;
// This cascade's probe layout, the receivers, and the merged upper cascade.
@group(0) @binding(17) var<uniform> params: Params;
@group(0) @binding(18) var<storage,read> receivers: array<Receiver>;
@group(0) @binding(19) var<storage,read> far_field: array<vec4<f32>>;
@group(0) @binding(3) var rt_shadow_scene: acceleration_structure;
@group(0) @binding(4) var<storage,read> vertices: array<u32>;
@group(0) @binding(5) var<storage,read> scene: array<u32>;
@group(0) @binding(6) var<storage,read> rt_alpha_vertices: array<RtAlphaVertex>;
@group(0) @binding(7) var<storage,read> rt_alpha_indices: array<u32>;
@group(0) @binding(8) var<storage,read> rt_alpha_geometries: array<RtAlphaGeometry>;
@group(0) @binding(9) var<storage,read> rt_alpha_materials: array<RtAlphaMaterial>;
@group(0) @binding(10) var<storage,read> rt_alpha_textures: array<RtAlphaTexture>;
@group(0) @binding(11) var<storage,read> rt_alpha_texels: array<u32>;
@group(0) @binding(12) var sky: texture_2d<f32>;
@group(0) @binding(14) var<storage,read> rigid: array<u32>;
// Previous frame's packed RC receiver images (forward.wgsl): resolved
// irradiance and camera-relative receiver position, one texel per pixel.
@group(0) @binding(15) var history_light: texture_3d<f32>;
@group(0) @binding(16) var history_receiver: texture_3d<f32>;
// Source flags. Direct emission and direct sky must be excluded when a
// conventional direct-lighting path already includes them.
const EMISSION: u32 = 1u;
const SKY: u32 = 2u;
const SUN_BOUNCE: u32 = 4u;
const MOON_BOUNCE: u32 = 8u;
const SKY_BOUNCE: u32 = 64u;
const FEEDBACK: u32 = 128u;
// World-space cache multi-bounce (Split RC sample_secondary); the including
// module defines secondary_irradiance (a zero stub for SPWI).
const CACHE_SECONDARY: u32 = 256u;
const MAP_LAMPS: u32 = 512u;
const SECONDARY: u32 = MAP_LAMPS| SUN_BOUNCE|MOON_BOUNCE|LOCAL_BOUNCE|SKY_BOUNCE|FEEDBACK|CACHE_SECONDARY;
const STATIC_OPAQUE_ID: u32 = 0x00ffffffu;
const RIGID_ID_BASE: u32 = 0x00800000u;
const NONE: u32 = 0xffffffffu;
const PI: f32 = 3.141592653589793;
// Static BSP triangle and lightmap UV of the hit shade() is evaluating, for a
// secondary_irradiance() that reads a lightmap-space cache (rnm_bake.wgsl).
// Set only while CACHE_SECONDARY is on; NONE for other hits.
var<private> hit_triangle: u32 = 0xffffffffu;
var<private> hit_lightmap_uv: vec2<f32>;
// Lightmap UV bounds of the hit triangle, to keep the lookup on its own chart.
var<private> hit_lightmap_lo: vec2<f32>;
var<private> hit_lightmap_hi: vec2<f32>;

// TLAS instance masks (ray_tracing.rs): 0x01 static BSP world (opaque and
// alpha-tested), 0x02 inline models and dynamic casters. The lightmap bake
// traces 0x01 only, so players and movers never imprint on static lightmaps.
var<private> trace_cull_mask: u32 = 0x03u;
// The offline bake explicitly continues diffuse paths. Other RC entry points
// leave this false and preserve their original shading/cache behavior.
var<private> bake_explicit_path: bool;
var<private> path_hit_valid: bool;
var<private> path_position: vec3<f32>;
var<private> path_normal: vec3<f32>;
var<private> path_geometric_normal: vec3<f32>;
var<private> path_albedo: vec3<f32>;
fn closest(origin: vec3<f32>, direction: vec3<f32>, t_min: f32, t_max: f32) -> RayIntersection {
    var query: ray_query;
    // Never terminate at the first candidate: need the closest committed hit.
    // Existing alpha rejection and legacy glass-off semantics, not FORCE_OPAQUE.
    rayQueryInitialize(&query, rt_shadow_scene, RayDesc(0x200u, trace_cull_mask, t_min, t_max, origin, direction));
    loop {
        if (!rayQueryProceed(&query)) { break; }
        let candidate = rayQueryGetCandidateIntersection(&query);
        if (candidate.kind == 1u && rt_alpha_candidate_blocks(candidate)) {
            rayQueryConfirmIntersection(&query);
        }
    }
    return rayQueryGetCommittedIntersection(&query);
}
fn v3(base: u32) -> vec3<f32> {
    return vec3<f32>(bitcast<f32>(vertices[base]),bitcast<f32>(vertices[base+1u]),bitcast<f32>(vertices[base+2u]));
}
fn v2(base: u32) -> vec2<f32> {
    return vec2<f32>(bitcast<f32>(vertices[base]),bitcast<f32>(vertices[base+1u]));
}
fn texture_pixel(desc: u32, xy: vec2<i32>) -> vec3<f32> {
    let size = vec2<i32>(i32(scene[desc+1u]),i32(scene[desc+2u]));
    let flags = scene[desc+3u];
    var p = clamp(xy,vec2<i32>(0),size-1);
    if ((flags&1u)==0u) {
        p = ((xy%size)+size)%size;
    }
    let packed = scene[scene[5u]+scene[desc]+(u32(p.x)+u32(p.y)*u32(size.x))];
    let c = vec3<f32>(f32(packed&255u), f32((packed>>8u)&255u),f32((packed>>16u)&255u))/255.0;
    // GPU sRGB texture filtering decodes each texel before interpolation.
    if ((flags&2u)!=0u) {
        return select(c/12.92,pow((c+0.055)/1.055,vec3<f32>(2.4)),c>vec3<f32>(0.04045));
    }
    return c;
}
fn sample_material(index: u32, uv: vec2<f32>) -> vec3<f32> {
    let d = scene[4u]+index*4u;
    let size = vec2<f32>(f32(scene[d+1u]),f32(scene[d+2u]));
    let p = select(fract(uv),clamp(uv,vec2<f32>(0),vec2<f32>(1)),(scene[d+3u]&1u)!=0u)*size-0.5;
    let q = vec2<i32>(floor(p)); let f = fract(p);
    return mix(mix(texture_pixel(d,q),texture_pixel(d,q+vec2<i32>(1,0)),f.x),
        mix(texture_pixel(d,q+vec2<i32>(0,1)),texture_pixel(d,q+vec2<i32>(1,1)),f.x),f.y);
}
fn sun_or_moon(position: vec3<f32>, n: vec3<f32>, source: vec4<f32>, irradiance: vec3<f32>) -> vec3<f32> {
    let d2 = dot(source.xyz,source.xyz);
    if (d2<1e-12 || source.w<=0.0) { return vec3<f32>(0.0); }
    let d = source.xyz*inverseSqrt(d2);
    let cosine = max(dot(n,d),0.0);
    if (cosine<=0.0 || all(irradiance<=vec3<f32>(0))) { return vec3<f32>(0); }
    let h = closest(position+n*camera.settings.x,d,0.0,source.w);
    if (h.kind!=0u) { return vec3<f32>(0); }
    return max(irradiance,vec3<f32>(0))*cosine;
}
// Multi-bounce as in Chandra's get_emission, which adds
// rc.sample_secondary(pos, normal) (the cosine-weighted radiance the cascades
// already gathered at the hit) to the hit's incident light, read from the
// previous frame. With screen-space probes that cache is the previous frame's
// resolved receiver irradiance: reproject the hit and accept the pixel only if
// its receiver is the same surface point. Off-screen or occluded hits get no
// secondary term. Excludes direct sun/moon, which RC rays do not gather.
fn history_irradiance(position: vec3<f32>) -> vec3<f32> {
    if (camera.history_camera.w<=0.0) { return vec3<f32>(0); }
    let clip = camera.history_vp*vec4<f32>(position,1.0);
    if (clip.w<=1e-6) { return vec3<f32>(0); }
    let ndc = clip.xy/clip.w;
    if (any(abs(ndc)>=vec2<f32>(1.0))) { return vec3<f32>(0); }
    let size = vec2<i32>(textureDimensions(history_light).xy);
    let pixel = clamp(vec2<i32>(vec2<f32>(ndc.x*0.5+0.5,0.5-0.5*ndc.y)*vec2<f32>(size)),vec2<i32>(0),size-1);
    let receiver = textureLoad(history_receiver,vec3<i32>(pixel,0),0);
    let relative = position-camera.history_camera.xyz;
    // Pixel footprint plus rgba16float position precision.
    if (receiver.w<=0.0 || distance(receiver.xyz,relative)>max(1.0,0.01*length(relative))) { return vec3<f32>(0); }
    let light = textureLoad(history_light,vec3<i32>(pixel,0),0);
    return select(vec3<f32>(0),max(light.rgb,vec3<f32>(0)),light.w>0.0);
}
// Separate incident irradiance from reflected radiance so the material
// adapters all use exactly the same source flags and Lambertian BRDF.
fn reflected(position: vec3<f32>, n: vec3<f32>, albedo: vec3<f32>) -> vec3<f32> {
    let flags = camera.counts.w;
    var incoming = vec3<f32>(0);
    if ((flags&SUN_BOUNCE)!=0u) { incoming += sun_or_moon(position,n,camera.sun_direction,camera.sun_irradiance.xyz); }
    if ((flags&MOON_BOUNCE)!=0u) { incoming += sun_or_moon(position,n,camera.moon_direction,camera.moon_irradiance.xyz); }
    if ((flags&LOCAL_BOUNCE)!=0u) { incoming += local_irradiance(position,n); }
    if ((flags&MAP_LAMPS)!=0u) { incoming += map_lamp_irradiance(position,n); }
    if (!bake_explicit_path && (flags&SKY_BOUNCE)!=0u) { incoming += sky_irradiance(position,n); }
    if (!bake_explicit_path && (flags&FEEDBACK)!=0u) { incoming += history_irradiance(position); }
    if (!bake_explicit_path && (flags&CACHE_SECONDARY)!=0u) { incoming += secondary_irradiance(position,n); }
    return clamp(albedo,vec3<f32>(0),vec3<f32>(1))*incoming/PI;
}
fn rigid_texel(desc: u32, xy: vec2<i32>) -> vec3<f32> {
    let size = vec2<i32>(i32(rigid[desc]),i32(rigid[desc+1u]));
    let flags = rigid[desc+2u];
    var p = clamp(xy,vec2<i32>(0),size-1);
    if ((flags&1u)==0u) { p = ((xy%size)+size)%size; }
    let packed = rigid[desc+4u+u32(p.x)+u32(p.y)*u32(size.x)];
    let c = vec3<f32>(f32(packed&255u),f32((packed>>8u)&255u),f32((packed>>16u)&255u))/255.0;
    if ((flags&2u)!=0u) { return select(c/12.92,pow((c+0.055)/1.055,vec3<f32>(2.4)),c>vec3<f32>(0.04045)); }
    return c;
}
fn rigid_sample(desc: u32, uv: vec2<f32>) -> vec3<f32> {
    let size=vec2<f32>(f32(rigid[desc]),f32(rigid[desc+1u]));
    let p=select(fract(uv),clamp(uv,vec2<f32>(0),vec2<f32>(1)),(rigid[desc+2u]&1u)!=0u)*size-0.5;
    let q=vec2<i32>(floor(p)); let f=fract(p);
    return mix(mix(rigid_texel(desc,q),rigid_texel(desc,q+vec2<i32>(1,0)),f.x),
        mix(rigid_texel(desc,q+vec2<i32>(0,1)),rigid_texel(desc,q+vec2<i32>(1,1)),f.x),f.y);
}
fn rigid_normal(i:u32) -> vec3<f32> { return vec3<f32>(bitcast<f32>(rigid[i]),bitcast<f32>(rigid[i+1u]),bitcast<f32>(rigid[i+2u])); }
fn rigid_uv(i:u32) -> vec2<f32> { return vec2<f32>(bitcast<f32>(rigid[i+3u]),bitcast<f32>(rigid[i+4u])); }
fn shade_rigid(hit:RayIntersection, ray_origin:vec3<f32>, ray_direction:vec3<f32>) -> vec3<f32> {
    let id=hit.instance_custom_data-RIGID_ID_BASE;
    if (id>=rigid[0u] || hit.geometry_index!=0u) { return vec3<f32>(0); }
    if ((camera.counts.w&SECONDARY)==0u) { return vec3<f32>(0); }
    let record=4u+id*4u;
    if (hit.primitive_index>=rigid[record+2u]) { return vec3<f32>(0); }
    let data=rigid[1u]; let v=data+rigid[record];
    let tri=data+rigid[record+1u]+hit.primitive_index*3u;
    let a=v+rigid[tri]*5u; let b=v+rigid[tri+1u]*5u; let c=v+rigid[tri+2u]*5u;
    let bary=vec3<f32>(1.0-hit.barycentrics.x-hit.barycentrics.y,hit.barycentrics);
    let object_n=rigid_normal(a)*bary.x+rigid_normal(b)*bary.y+rigid_normal(c)*bary.z;
    let world_n=hit.object_to_world*vec4<f32>(object_n,0);
    let n=world_n*inverseSqrt(max(dot(world_n,world_n),1e-12));
    if (dot(n,-ray_direction)<=0.0) { return vec3<f32>(0); }
    let uv=rigid_uv(a)*bary.x+rigid_uv(b)*bary.y+rigid_uv(c)*bary.z;
    let albedo=rigid_sample(data+rigid[record+3u],uv);
    return reflected(ray_origin+hit.t*ray_direction,n,albedo);
}
fn shade(hit: RayIntersection, ray_origin: vec3<f32>, ray_direction: vec3<f32>) -> vec3<f32> {
    hit_triangle = NONE;
    if (hit.instance_custom_data>=RIGID_ID_BASE && hit.instance_custom_data<STATIC_OPAQUE_ID) {
        return shade_rigid(hit,ray_origin,ray_direction);
    }
    // Untagged dynamic and alpha hits remain blockers until their material
    // adapters are implemented. Never accidentally index static data for them.
    if (hit.instance_custom_data!=STATIC_OPAQUE_ID || hit.geometry_index>=scene[0u]) { return vec3<f32>(0); }
    let g = scene[1u]+hit.geometry_index*2u;
    if (hit.primitive_index>=scene[g+1u]) { return vec3<f32>(0); }
    let t = scene[2u]+(scene[g]+hit.primitive_index)*4u;
    let material = scene[t+3u];
    if (material==NONE || material>=scene[6u]) { return vec3<f32>(0); }
    let a = scene[t]*15u; let b = scene[t+1u]*15u; let c = scene[t+2u]*15u;
    let bary = vec3<f32>(1.0-hit.barycentrics.x-hit.barycentrics.y,hit.barycentrics);
    let pa = v3(a); let pb = v3(b); let pc = v3(c);
    let position = pa*bary.x+pb*bary.y+pc*bary.z;
    let uv = v2(a+3u)*bary.x+v2(b+3u)*bary.y+v2(c+3u)*bary.z;
    if ((camera.counts.w&CACHE_SECONDARY)!=0u) {
        hit_triangle = scene[g]+hit.primitive_index;
        let la = v2(a+5u); let lb = v2(b+5u); let lc = v2(c+5u);
        hit_lightmap_uv = la*bary.x+lb*bary.y+lc*bary.z;
        hit_lightmap_lo = min(la,min(lb,lc));
        hit_lightmap_hi = max(la,max(lb,lc));
    }
    let gn = cross(pb-pa,pc-pa);
    let ng = gn*inverseSqrt(max(dot(gn,gn),1e-12));
    let normal = v3(a+7u)*bary.x+v3(b+7u)*bary.y+v3(c+7u)*bary.z;
    let n = normal*inverseSqrt(max(dot(normal,normal),1e-12));
    // Honor the authored vertex normal. Backside hits block but do not emit.
    if (dot(n,-ray_direction)<=0.0 || dot(ng,ng)<0.5) { return vec3<f32>(0); }
    let m = scene[3u]+material*8u;
    let flags = camera.counts.w;
    var outgoing = vec3<f32>(0);
    if ((flags&EMISSION)!=0u) {
        if (scene[m+1u]!=NONE) { outgoing = sample_material(scene[m+1u],uv); }
        // Constant q3map2 surfacelight radiance (material words 5..7): the
        // emission a hit returns, as upstream RCRaytraceRT returns emissiveTex.
        outgoing += vec3<f32>(bitcast<f32>(scene[m+5u]),bitcast<f32>(scene[m+6u]),bitcast<f32>(scene[m+7u]));
    }
    if ((flags&SECONDARY)!=0u) {
        var albedo = vec3<f32>(1);
        if (scene[m]!=NONE) { albedo = sample_material(scene[m],uv); }
        albedo *= vec3<f32>(bitcast<f32>(scene[m+2u]),bitcast<f32>(scene[m+3u]),bitcast<f32>(scene[m+4u]));
        if (bake_explicit_path) {
            path_hit_valid = true;
            path_position = position;
            path_normal = n;
            path_geometric_normal = select(-ng, ng, dot(ng,n) >= 0.0);
            path_albedo = clamp(albedo,vec3<f32>(0.0),vec3<f32>(1.0));
        }
        outgoing += reflected(position,n,albedo);
    }
    return outgoing;
}
fn sky_radiance(d: vec3<f32>) -> vec3<f32> {
    // Upstream Common.hlsli DirectionToEquirectangularUV. Manual bilinear
    // filtering permits both filterable and unfilterable linear HDR views.
    let uv = vec2<f32>(atan2(d.z,d.x)/(2.0*PI)+0.5,acos(clamp(d.y,-1.0,1.0))/PI);
    let size = vec2<i32>(textureDimensions(sky,0));
    let p = uv*vec2<f32>(size)-0.5;
    let q = vec2<i32>(floor(p)); let f = fract(p);
    let x0 = ((q.x%size.x)+size.x)%size.x; let x1 = (x0+1)%size.x;
    let y0 = clamp(q.y,0,size.y-1); let y1 = clamp(q.y+1,0,size.y-1);
    return mix(mix(textureLoad(sky,vec2<i32>(x0,y0),0).rgb,textureLoad(sky,vec2<i32>(x1,y0),0).rgb,f.x),
        mix(textureLoad(sky,vec2<i32>(x0,y1),0).rgb,textureLoad(sky,vec2<i32>(x1,y1),0).rgb,f.x),f.y)*camera.settings.y;
}
// Cosine-weighted hemisphere quadrature: PDF = cos(theta)/pi, so the
// irradiance estimate is pi times the mean visible sky radiance. Sky texture
// must exclude separately sampled sun/moon disks to avoid double counting.
fn sky_irradiance(position: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    let ref_axis=select(vec3<f32>(0,0,1),vec3<f32>(1,0,0),abs(n.z)>0.99);
    let tx=normalize(cross(ref_axis,n)); let ty=cross(n,tx);
    let origin=position+n*camera.settings.x;
    let count=camera.emitter_counts.z;
    var sum=vec3<f32>(0);
    for (var j=0u; j<count; j++) {
        let u=(f32(j)+0.5)/f32(count);
        let v=min(f32(reverseBits(j))*2.3283064365386963e-10,0.99999994);
        let phi=2.0*PI*v;
        let d=sqrt(u)*(cos(phi)*tx+sin(phi)*ty)+sqrt(1.0-u)*n;
        if (closest(origin,d,0.0,camera.settings.z).kind==0u) {
            sum+=sky_radiance(d);
        }
    }
    return sum*(PI/f32(count));
}
// One interval: a hit stores [outgoing radiance, 0], a miss [0,0,0,1]
// except for sky radiance on the outermost cascade.
fn trace_interval(origin: vec3<f32>, dir: vec3<f32>, t_min: f32, t_max: f32) -> vec4<f32> {
    let hit = closest(origin,dir,t_min,t_max);
    if ((camera.counts.w&LOCAL_DIRECT)!=0u) {
        var limit=t_max;
        if (hit.kind!=0u) { limit=hit.t; }
        let e=closest_emitter(origin,dir,t_min,limit);
        if (e.index!=NONE) {
            let source=emitters[e.index];
            let n=emitter_normal(source,origin+dir*e.distance);
            return vec4<f32>(select(vec3<f32>(0),source.radiance.rgb,dot(n,-dir)>0.0),0);
        }
    }
    if (hit.kind!=0u) { return vec4<f32>(shade(hit,origin,dir),0); }
    var radiance = vec3<f32>(0);
    if (camera.counts.z!=0u && (camera.counts.w&SKY)!=0u) { radiance=sky_radiance(dir); }
    return vec4<f32>(radiance,1);
}
// Upstream generate (RCRaytraceRT ray setup), trace and RCMerge3DCS fused per
// atlas element, so rays and unmerged samples never round-trip through memory.
// Cascades run far to near; the outermost has no upper cascade to merge.
@compute @workgroup_size(64,1,1)
fn trace_intervals(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x+id.y*params.dispatch_width;
    if (i>=params.ray_count) { return; }
    let width = params.probes.x*params.ray_dim;
    let atlas = vec2<u32>(i%width,i/width);
    let probe = atlas%params.probes;
    let angular = atlas/params.probes;
    let pixel = probe_pixel(probe);
    let recv = receivers[pixel.x+pixel.y*params.screen.x];
    // Invalid (sky/padding) probes store zero radiance and transmittance.
    if (recv.position.w<=0.0) { samples[i]=vec4<f32>(0); return; }
    let normal = recv.normal.xyz*inverseSqrt(max(dot(recv.normal.xyz,recv.normal.xyz),1e-12));
    let origin = recv.position.xyz+normal*params.normal_bias;
    let near = trace_interval(origin,probe_direction(angular,params.ray_dim),params.t_min,params.t_max);
    if (camera.counts.z!=0u) { samples[i]=near; return; }
    samples[i]=merge_far(probe,angular,near);
}
