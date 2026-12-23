// Wicked surfel_raytraceCS.hlsl and surfel_coverageCS.hlsl (spawn section).
// The scene ABI and exact alpha candidate tests are composed from DinurdoJK's
// existing shared-TLAS tracer. Static BSP triangles only provide reflectance.
// No RC interval, probe, or secondary-radiance algorithms are used.
struct SurfelCamera {
    camera_pos_time: vec4<f32>,
    settings: vec4<f32>, // tmax, sky gain, metres-to-map-units, reserved
    counts: vec4<u32>, // global lights | map lamps << 16, source mask, screen width, screen height
}
struct SurfelLight {
    start_radius: vec4<f32>, // segment start, physical emitter radius
    end_range: vec4<f32>, // segment end, influence range
    color_kind: vec4<f32>, // linear power, 0 point, 1 spot, 2 directional, 3 map lamp
    direction_inner: vec4<f32>, // source-to-scene for spot; toward light for directional;
                                // map lamp: emitter normal, w 0 omni / 1 one-sided / 2 two-sided
    outer: vec4<f32>,
}
@group(0) @binding(0) var<uniform> camera: SurfelCamera;
// Sun, moon and effect lights, then map lamps, then the lamps' bounding tree
// (live.rs LampTree): start_radius = box minimum and lamp index (NONE for an
// inner node), end_range = box maximum and the node that follows the subtree.
@group(0) @binding(13) var<storage,read> source_lights: array<SurfelLight>;
const STATIC_OPAQUE_ID: u32 = 0x00ffffffu;
const NONE: u32 = 0xffffffffu;
var<private> trace_cull_mask: u32 = 0x03u;

struct HitSurface {
    position: vec3<f32>, normal: vec3<f32>, albedo: vec3<f32>, emission: vec3<f32>,
    valid: bool, backface: bool,
}
fn load_static_surface(hit: RayIntersection, ray_direction: vec3<f32>) -> HitSurface {
    var surface=HitSurface(vec3<f32>(0),vec3<f32>(0),vec3<f32>(0),vec3<f32>(0),false,false);
    if hit.kind==0u || hit.instance_custom_data!=STATIC_OPAQUE_ID || hit.geometry_index>=scene[0u] { return surface; }
    let g=scene[1u]+hit.geometry_index*2u;
    if hit.primitive_index>=scene[g+1u] { return surface; }
    let t=scene[2u]+(scene[g]+hit.primitive_index)*4u;
    let material=scene[t+3u];
    if material==NONE || material>=scene[6u] { return surface; }
    let a=scene[t]*15u; let b=scene[t+1u]*15u; let c=scene[t+2u]*15u;
    let bary=vec3<f32>(1.0-hit.barycentrics.x-hit.barycentrics.y,hit.barycentrics);
    let pa=v3(a); let pb=v3(b); let pc=v3(c);
    surface.position=pa*bary.x+pb*bary.y+pc*bary.z;
    let uv=v2(a+3u)*bary.x+v2(b+3u)*bary.y+v2(c+3u)*bary.z;
    let n=v3(a+7u)*bary.x+v3(b+7u)*bary.y+v3(c+7u)*bary.z;
    let gn=cross(pb-pa,pc-pa);
    if !(dot(n,n)>1e-12 && dot(gn,gn)>1e-12) { return surface; }
    // Static BLAS winding may be reversed by the BSP importer. The authored
    // normal is the front-side reference, rather than guessing from winding.
    surface.normal=normalize(n);
    surface.backface=dot(surface.normal,-ray_direction)<=0.0;
    if surface.backface { surface.normal=-surface.normal; }
    let m=scene[3u]+material*8u;
    var albedo=vec3<f32>(1);
    if scene[m]!=NONE { albedo=sample_material(scene[m],uv); }
    surface.albedo=clamp(albedo*vec3<f32>(bitcast<f32>(scene[m+2u]),bitcast<f32>(scene[m+3u]),bitcast<f32>(scene[m+4u])),vec3<f32>(0),vec3<f32>(1));
    if scene[m+1u]!=NONE { surface.emission=sample_material(scene[m+1u],uv); }
    surface.emission+=vec3<f32>(bitcast<f32>(scene[m+5u]),bitcast<f32>(scene[m+6u]),bitcast<f32>(scene[m+7u]));
    surface.valid=true;
    return surface;
}
fn max3(v:vec3<f32>)->f32 { return max(v.x,max(v.y,v.z)); }

// Wicked lightingHF.hlsli attenuation_pointlight / attenuation_spotlight.
// Distances for the inverse-square term are expressed in metres; the range
// ratio is unchanged. The CPU supplies source power in this explicit ABI.
fn point_attenuation(dist2:f32,range:f32)->f32 {
    let ratio=dist2/(range*range);
    let metres2=dist2/sq(camera.settings.z);
    return sat(1.0-ratio*ratio)/max(0.0001,metres2);
}
// Map lamp falloff: outer.x is 0 for the smooth one, else inverse square with
// the emitter's disc spread + 1.
fn lamp_falloff(light:SurfelLight, dist:f32, range:f32)->f32 {
    if light.outer.x>0.0 { return 1.0/max(256.0,dist*dist+sq(light.outer.x-1.0)); }
    return sq(max(1.0-dist/range,0.0));
}
// Unshadowed contribution used to choose a light. It may be zero only where
// light_radiance() is zero for every random draw.
fn light_weight(index:u32, p:vec3<f32>, n:vec3<f32>)->f32 {
    let light=source_lights[index];
    let kind=u32(light.color_kind.w);
    let power=max3(light.color_kind.xyz);
    if kind==2u { return power*sat(dot(light.direction_inner.xyz,n)+light.start_radius.w); }
    let range=max(light.end_range.w,1.0);
    if kind==3u {
        let delta=light.start_radius.xyz-p;
        let d2=dot(delta,delta);
        if !(d2>1e-12 && d2<range*range) { return 0.0; }
        let dist=sqrt(d2); let l=delta/dist;
        var facing=1.0;
        let mode=light.direction_inner.w;
        if mode>0.5 {
            let c=dot(normalize(light.direction_inner.xyz),-l);
            facing=select(max(c,0.0),abs(c),mode>1.5);
        }
        return power*lamp_falloff(light,dist,range)*facing*sat(dot(l,n));
    }
    // Segments and spheres are sampled at a random point: use the nearest.
    let axis=light.end_range.xyz-light.start_radius.xyz;
    let along=select(0.0,sat(dot(p-light.start_radius.xyz,axis)/max(dot(axis,axis),1e-6)),kind==0u);
    let dist=max(distance(p,light.start_radius.xyz+axis*along)-light.start_radius.w,0.0);
    if dist>=light.end_range.w { return 0.0; }
    return power*max(point_attenuation(dist*dist,light.end_range.w),1e-6);
}
struct LightPick { index:u32, weight:f32, total:f32 }
fn light_offer(pick:LightPick, index:u32, weight:f32, random:f32)->LightPick {
    if !(weight>0.0) { return pick; }
    let total=pick.total+weight;
    if random*total<weight { return LightPick(index,weight,total); }
    return LightPick(pick.index,pick.weight,total);
}
// One light per hit, chosen in proportion to its unshadowed contribution
// (weighted reservoir, as the baked path's map_lamp_irradiance). Wicked picks
// uniformly from the frame's light list; with hundreds of map lamps almost
// every pick is out of reach and the rare hit is multiplied by the count.
fn sampled_light(p:vec3<f32>, n:vec3<f32>, rng:ptr<function,vec2<u32>>)->vec3<f32> {
    let globals=camera.counts.x&0xffffu;
    let lamps=camera.counts.x>>16u;
    var sky=LightPick(NONE,0.0,0.0);
    var nearby=LightPick(NONE,0.0,0.0);
    for (var i=0u;i<globals;i++) {
        let weight=light_weight(i,p,n);
        let random=rng_float(rng);
        if u32(source_lights[i].color_kind.w)==2u { sky=light_offer(sky,i,weight,random); }
        else { nearby=light_offer(nearby,i,weight,random); }
    }
    if lamps!=0u {
        let base=globals+lamps;
        let end=arrayLength(&source_lights)-base;
        var node=0u;
        while node<end {
            let low=source_lights[base+node].start_radius;
            let high=source_lights[base+node].end_range;
            if any(p<low.xyz) || any(p>high.xyz) { node=bitcast<u32>(high.w); continue; }
            node+=1u;
            let lamp=bitcast<u32>(low.w);
            if lamp!=NONE { nearby=light_offer(nearby,globals+lamp,light_weight(globals+lamp,p,n),rng_float(rng)); }
        }
    }
    let total=sky.total+nearby.total;
    if !(total>0.0) { return vec3<f32>(0); }
    // Sun and moon are usually shadowed indoors: leave the lamps in reach at
    // least half of the picks.
    var sky_share=sky.total/total;
    if nearby.total>0.0 { sky_share=min(sky_share,0.5); }
    if rng_float(rng)<sky_share {
        return light_radiance(sky.index,p,n,rng)*(sky.total/(sky.weight*sky_share));
    }
    if !(nearby.total>0.0) { return vec3<f32>(0); }
    return light_radiance(nearby.index,p,n,rng)*(nearby.total/(nearby.weight*(1.0-sky_share)));
}
fn light_radiance(index:u32, p:vec3<f32>, n:vec3<f32>, rng:ptr<function,vec2<u32>>)->vec3<f32> {
    let light=source_lights[index];
    var l=vec3<f32>(0);
    var dist=0.0;
    var rgb=light.color_kind.xyz;
    let kind=u32(light.color_kind.w);
    if kind==2u {
        l=light.direction_inner.xyz;
        // Existing JKA celestial source is a zero-angular-radius directional
        // light. Consume the upstream hemisphere RNG draws even at radius 0.
        l+=cosine_direction(l,rng_pair(rng))*light.start_radius.w;
        dist=camera.settings.x;
    } else if kind==3u {
        // Map lamp enabled by the Added map lights source toggles, evaluated as
        // the lamp lightmap and the baked solver do (map_lamp_irradiance).
        let delta=light.start_radius.xyz-p;
        let d2=dot(delta,delta);
        let range=max(light.end_range.w,1.0);
        if !(d2>1e-12 && d2<range*range) { return vec3<f32>(0); }
        dist=sqrt(d2); l=delta/dist;
        rgb*=lamp_falloff(light,dist,range);
        let mode=light.direction_inner.w;
        if mode>0.5 {
            let facing=dot(normalize(light.direction_inner.xyz),-l);
            rgb*=select(max(facing,0.0),abs(facing),mode>1.5);
        }
    } else {
        var position=light.start_radius.xyz;
        if kind==0u {
            position=mix(position,light.end_range.xyz,rng_float(rng));
        }
        let delta=position-p;
        if dot(delta,delta)<=1e-12 { return vec3<f32>(0); }
        let original=normalize(delta);
        position+=cosine_direction(original,rng_pair(rng))*light.start_radius.w;
        l=position-p;
        let d2=dot(l,l);
        let range=light.end_range.w;
        if !(d2>1e-12 && d2<range*range) { return vec3<f32>(0); }
        dist=sqrt(d2); l/=dist;
        rgb*=point_attenuation(d2,range);
        if kind==1u {
            let spot=dot(original,-light.direction_inner.xyz);
            let outer=light.outer.x;
            if spot<=outer { return vec3<f32>(0); }
            rgb*=sq(sat((spot-outer)/max(1e-6,light.direction_inner.w-outer)));
        }
    }
    let cosine=sat(dot(l,n));
    // Wicked shadow ray starts at the hit and uses 0.001 in upstream units.
    // Shared alpha-tested TLAS is used instead of FORCE_OPAQUE.
    let tmin=0.001*camera.settings.z;
    if cosine<=0.0 || dist<=tmin { return vec3<f32>(0); }
    // Lamps sit on their emitting surface: stop 2 map units short so the
    // shadow ray does not hit the emitter's own geometry.
    let shadow_dist=select(dist,max(tmin,dist-2.0),kind==3u);
    if closest(p,normalize(l),tmin,shadow_dist).kind!=0u { return vec3<f32>(0); }
    return max(vec3<f32>(0),rgb*cosine/PI);
}

// Shared outgoing diffuse radiance at a supported static hit. Keep the world
// surfel tracer and model probe tracer on the exact same lighting transport.
fn surfel_surface_radiance(surface: HitSurface, rng: ptr<function,vec2<u32>>) -> vec3<f32> {
    var incoming=sampled_light(surface.position,surface.normal,rng);
    if (camera.counts.y&32u)!=0u {
        incoming+=sample_cache(surface.position,surface.normal,true).irradiance_weight.xyz;
    }
    var radiance=incoming*surface.albedo;
    if (camera.counts.y&8u)!=0u { radiance+=surface.emission; }
    return radiance;
}

@compute @workgroup_size(32)
fn trace_surfel_rays(@builtin(global_invocation_id) gid:vec3<u32>) {
    let slot=gid.x;
    if slot>=min(atomicLoad(&counters.ray_count),frame.counts.z) { return; }
    let id=rays[slot].w;
    let n=normalize(unpack_normal(surfels[id].normal));
    var rng=rng_init(vec2<u32>(slot),frame.counts.y);
    // Upstream first evaluates static-at-origin lighting. Authored JKA light
    // sources are baked into BSP lightmaps; intentionally omit this term so
    // that existing direct lighting is not added a second time. Preserve RNG.
    let discarded0=rng_pair(&rng); let discarded1=rng_float(&rng);
    var direction=cosine_direction(n,rng_pair(&rng));
    let sh=unpack_sh(surfels[id].radiance);
    let dom=vec3<f32>(dot(sh.c3.xyz,LUMA),dot(sh.c1.xyz,LUMA),dot(sh.c2.xyz,LUMA));
    let strength=sat(length(dom)/max(dot(sh.c0.xyz,LUMA),1e-4));
    if strength>0.05 && rng_float(&rng)<0.5*strength {
        let guided=cosine_direction(normalize(dom),rng_pair(&rng));
        if dot(guided,n)>0.0 { direction=guided; }
    }
    let hit=closest(surfels[id].position,direction,0.0001*camera.settings.z,camera.settings.x);
    var depth=-1.0;
    var radiance=vec3<f32>(0);
    if hit.kind==0u {
        if (camera.counts.y&16u)!=0u { radiance=max(vec3<f32>(0),sky_radiance(direction)); }
    } else {
        depth=hit.t;
        let surface=load_static_surface(hit,direction);
        if surface.valid {
            if surface.backface { depth*=0.5; }
            radiance=surfel_surface_radiance(surface,&rng);
        }
        // Unsupported materials/geometry remain depth occluders with no
        // invented albedo. Every scheduled ray gets a valid result.
    }
    rays[slot]=pack_ray(direction,depth,sanitize_radiance(max(vec3<f32>(0),radiance)),id);
}

// Wicked coverage spawn: independent 8x8 half-resolution subtiles, packed
// coverage/random/coordinate vote, minimum spacing, distance compensation,
// cell cap, frame budget, dead-list pop. Coverage and actual gather have
// already run at the same half-resolution sample positions.
var<workgroup> spawn_vote:atomic<u32>;
fn spawn_from_coverage(pixel:vec2<u32>,local_id:vec3<u32>,lane:u32,r:Receiver,coverage:vec4<f32>) {
    if lane==0u { atomicStore(&spawn_vote,0xffffffffu); }
    workgroupBarrier();
    var vote=0xffffffffu;
    var rng=rng_init(pixel,frame.counts.y);
    if r.position_valid.w>0.0 && coverage.z!=0.0 {
        let level=level_at(r.position_valid.xyz);
        let ci=cell_index(cell_of(r.position_valid.xyz,level),level);
        if atomicLoad(&grid[ci].count)<512u {
            vote=((u32(max(0.0,coverage.x))&255u)<<24u)|((u32(rng_float(&rng)*65535.0)&65535u)<<8u)|(local_id.x<<4u)|local_id.y;
            atomicMin(&spawn_vote,vote);
        }
    }
    workgroupBarrier();
    if vote==0xffffffffu || vote!=atomicLoad(&spawn_vote) { return; }
    let level=level_at(r.position_valid.xyz);
    let radius=cell_size(level);
    if coverage.y<sq(radius*spacing(level)) { return; }
    let distance_to_camera=distance(r.position_valid.xyz,frame.camera_scale.xyz);
    let world_per_pixel=2.0*distance_to_camera/(frame.projection.x*frame.projection.y);
    if rng_float(&rng)>sat(3.0*sq(16.0*world_per_pixel/radius)) || distance_to_camera<=0.0 { return; }
    // The receiver prepass does not carry primitive IDs. Obtain the exact
    // visible static triangle/barycentrics using the existing TLAS, and verify
    // against reconstructed position and normal before attaching. Never use
    // the depth-only reconstructed point as a surfel location.
    let dir=(r.position_valid.xyz-frame.camera_scale.xyz)/distance_to_camera;
    let tolerance=max(0.5,distance_to_camera*0.0005);
    trace_cull_mask=0x01u;
    let hit=closest(frame.camera_scale.xyz,dir,0.0,distance_to_camera+tolerance);
    if hit.kind==0u || abs(hit.t-distance_to_camera)>tolerance { return; }
    let surface=load_static_surface(hit,dir);
    if !surface.valid || surface.backface || max3(surface.albedo)<=0.001 || max3(surface.emission)>=2.0 { return; }
    if distance(surface.position,r.position_valid.xyz)>tolerance || dot(surface.normal,normalize(r.normal.xyz))<0.5 { return; }
    let request=atomicAdd(&pool.spawn_requests,1u);
    if request>=8192u || request>=atomicLoad(&pool.dead_count) { return; }
    let id=dead[atomicLoad(&pool.dead_count)-1u-request];
    let actual_radius=cell_size(level_at(surface.position));
    surfels[id]=PackedSurfel(PackedSH(),pack_normal(surface.normal),surface.position,pack_radius(actual_radius));
    attachments[id]=vec4<u32>(hit.geometry_index,hit.primitive_index,pack2x16float(hit.barycentrics),0u);
    store_state(id,State(0u,0u,0u,1.0));
    // Integrate initializes age-zero directional moments and variance next
    // frame, but the ray pass reads previous moments before integration.
    let depth=moment_distance(actual_radius);
    for(var j=0u;j<16u;j++) { store_moment(id,j,vec2<f32>(depth,sq(depth))); }
    atomicAdd(&pool.births,1u);
}

@compute @workgroup_size(8,8,1)
fn spawn_surfels(@builtin(global_invocation_id) gid:vec3<u32>,
    @builtin(local_invocation_id) local_id:vec3<u32>,@builtin(local_invocation_index) lane:u32) {
    let pixel=gid.xy*2u;
    var receiver:Receiver;
    var coverage=vec4<f32>(0);
    if all(gid.xy<frame.screen.zw) {
        receiver=receivers[pixel.x+pixel.y*frame.screen.x];
        coverage=coverage_output[gid.x+gid.y*frame.screen.z];
    }
    spawn_from_coverage(pixel,local_id,lane,receiver,coverage);
}

// Atlas-mode placement: Wicked surfel_coverageCS.hlsl spawn path without its
// GI output. The atlas is the lighting output, so this pass only keeps the
// camera-visible seen bits and elects spawns. Ported upstream pieces:
// - receivers reconstructed inline from the depth/normal prepass at the
//   half-resolution sample positions (pixel = DTid * 2), as Wicked does;
// - staggered subtile refresh: SURFEL_COVERAGE_REFRESH_PERIOD rotation,
//   forced on off-screen/disoccluded reprojection, missing history and
//   r_surfelForceRefresh. Deliberate deviation: no near-geometry rule
//   (SURFEL_COVERAGE_SKIP_MIN_DEPTH, 100 m = ~3937 map units). Upstream uses it
//   only because skipped screen tiles reuse reprojected GI and ghost up close;
//   atlas placement reuses nothing on screen, a skip only delays births and
//   seen marks by up to the period, and on JKA maps the rule refreshed every tile;
// - cooperative LDS cache of the group's shared base-level cell, prefix then
//   global tail in cell order; adjacent levels stay on the global path.
// One 8x8 group is one Wicked subtile, so the refresh vote is group-uniform.
// The LDS records hold only the geometry this pass reads, and seen bits for
// cached surfels are folded per group before the global atomicOr (same bits).
const PLACEMENT_LDS_SURFELS: u32 = 128u;
const PLACEMENT_REFRESH_PERIOD: u32 = 8u;
const PLACEMENT_DISOCCLUSION: f32 = 0.05;

struct PlacementParams {
    inverse_vp: mat4x4<f32>,
    previous_vp: mat4x4<f32>,
    // Current clip.w row in upstream units (linear view depth).
    depth_row: vec4<f32>,
    // history valid, force refresh, history read offset, history write offset
    controls: vec4<u32>,
    // x = upstream world units per JKA map unit
    scale: vec4<f32>,
}
@group(1) @binding(19) var<uniform> placement: PlacementParams;
@group(1) @binding(20) var prepass_depth: texture_depth_2d;
@group(1) @binding(21) var prepass_normals: texture_2d<f32>;
// Two half-resolution linear-depth planes, ping-ponged by controls.z/w.
@group(1) @binding(22) var<storage,read_write> placement_history: array<f32>;

var<workgroup> placement_refresh: atomic<u32>;
var<workgroup> placement_refresh_uniform: u32;
var<workgroup> placement_cell_min: atomic<u32>;
var<workgroup> placement_cell_max: atomic<u32>;
var<workgroup> placement_ids: array<u32,PLACEMENT_LDS_SURFELS>;
var<workgroup> placement_position_radius: array<vec4<f32>,PLACEMENT_LDS_SURFELS>;
var<workgroup> placement_normals: array<vec4<f32>,PLACEMENT_LDS_SURFELS>;
var<workgroup> placement_seen: array<atomic<u32>,4>;

// receivers.wgsl decode_oct and reconstruct, for one strided sample.
fn decode_prepass_normal(e: vec2<f32>) -> vec3<f32> {
    var n=vec3<f32>(e,1.0-abs(e.x)-abs(e.y));
    let t=max(-n.z,0.0);
    n.x+=select(t,-t,n.x>=0.0);
    n.y+=select(t,-t,n.y>=0.0);
    return normalize(n);
}
fn prepass_receiver(pixel: vec2<u32>) -> Receiver {
    var r=Receiver(vec4<f32>(0),vec4<f32>(0));
    if any(textureDimensions(prepass_depth)!=frame.screen.xy) || any(textureDimensions(prepass_normals,0)!=frame.screen.xy) { return r; }
    let d=textureLoad(prepass_depth,vec2<i32>(pixel),0);
    let e=textureLoad(prepass_normals,vec2<i32>(pixel),0).xy;
    if !(d>0.0 && d<=1.0 && all(abs(e)<=vec2<f32>(1.0))) { return r; }
    let uv=(vec2<f32>(pixel)+0.5)/vec2<f32>(frame.screen.xy);
    let h=placement.inverse_vp*vec4<f32>(2.0*uv.x-1.0,1.0-2.0*uv.y,d,1.0);
    if !(abs(h.w)>1e-12) { return r; }
    r.position_valid=vec4<f32>(h.xyz/h.w,1.0);
    r.normal=vec4<f32>(decode_prepass_normal(e),0.0);
    return r;
}
// screen.wgsl reproject_history validity, against the half-resolution depth
// this pass stored last frame. Static receivers: previous-camera projection.
fn placement_history_valid(position: vec3<f32>) -> bool {
    if placement.controls.x==0u { return false; }
    let previous=placement.previous_vp*vec4<f32>(position,1.0);
    if previous.w<=0.0 { return false; }
    let uv=previous.xy/previous.w*vec2<f32>(0.5,-0.5)+0.5;
    if !all(uv>=vec2<f32>(0)) || !all(uv<=vec2<f32>(1)) { return false; }
    let cell=min(vec2<u32>(uv*vec2<f32>(frame.screen.zw)),frame.screen.zw-vec2<u32>(1u));
    let expected=previous.w*placement.scale.x;
    let stored=placement_history[placement.controls.z+cell.x+cell.y*frame.screen.z];
    return abs(expected-stored)<=expected*PLACEMENT_DISOCCLUSION;
}
// spawn_coverage's radius/normal test and coverage terms for one LDS record.
fn placement_candidate(p:vec3<f32>,n:vec3<f32>,position_radius:vec4<f32>,normal:vec3<f32>,
    coverage:ptr<function,f32>,nearest:ptr<function,f32>) -> bool {
    let delta=p-position_radius.xyz;
    let dist2=dot(delta,delta);
    if dist2>=sq(position_radius.w) { return false; }
    let dot_n=dot(n,normal);
    if dot_n<=0.0 { return false; }
    *coverage+=sat(dot_n)*radial_weight(dist2,position_radius.w);
    if dot_n>0.5 { *nearest=min(*nearest,dist2); }
    return true;
}

@compute @workgroup_size(8,8,1)
fn spawn_atlas_surfels(@builtin(global_invocation_id) gid:vec3<u32>,
    @builtin(local_invocation_id) local_id:vec3<u32>,@builtin(local_invocation_index) lane:u32,
    @builtin(workgroup_id) group:vec3<u32>) {
    if lane==0u {
        atomicStore(&placement_refresh,0u);
        atomicStore(&placement_cell_min,0xffffffffu);
        atomicStore(&placement_cell_max,0u);
    }
    if lane<4u { atomicStore(&placement_seen[lane],0u); }
    workgroupBarrier();

    // Every lane stores this frame's depth history, refreshed or not.
    let in_bounds=all(gid.xy<frame.screen.zw);
    var receiver=Receiver(vec4<f32>(0),vec4<f32>(0));
    if in_bounds {
        receiver=prepass_receiver(gid.xy*2u);
        var depth=0.0;
        if receiver.position_valid.w>0.0 {
            depth=dot(placement.depth_row,vec4<f32>(receiver.position_valid.xyz,1.0));
            if !placement_history_valid(receiver.position_valid.xyz) {
                atomicOr(&placement_refresh,1u);
            }
        }
        placement_history[placement.controls.w+gid.x+gid.y*frame.screen.z]=depth;
    }
    workgroupBarrier();
    if lane==0u {
        let hash=(group.x*73856093u)^(group.y*19349663u);
        placement_refresh_uniform=select(0u,1u,placement.controls.y!=0u
            || ((hash+frame.counts.y)%PLACEMENT_REFRESH_PERIOD)==0u
            || atomicLoad(&placement_refresh)!=0u);
    }
    // Skipped subtiles reuse nothing and spawn nothing; their surfels are
    // re-marked seen within the period, below Wicked's 10-frame unseen limit.
    if workgroupUniformLoad(&placement_refresh_uniform)==0u { return; }

    let valid=in_bounds && receiver.position_valid.w>0.0;
    let p=receiver.position_valid.xyz;
    let n=receiver.normal.xyz;
    var level=0u;
    if valid {
        level=level_at(p);
        let cell=cell_index(cell_of(p,level),level);
        atomicMin(&placement_cell_min,cell);
        atomicMax(&placement_cell_max,cell);
    }
    workgroupBarrier();
    let shared_cell=atomicLoad(&placement_cell_min);
    var cached=0u;
    if shared_cell==atomicLoad(&placement_cell_max) {
        cached=min(atomicLoad(&grid[shared_cell].count),PLACEMENT_LDS_SURFELS);
        let offset=grid[shared_cell].offset;
        for(var i=lane;i<cached;i+=64u) {
            let id=cell_ids[offset+i];
            placement_ids[i]=id;
            placement_position_radius[i]=vec4<f32>(surfels[id].position,unpack_radius(surfels[id].radius));
            placement_normals[i]=vec4<f32>(normalize(unpack_normal(surfels[id].normal)),0.0);
        }
    }
    // All 64 lanes, including sky and out-of-bounds lanes, reach this barrier.
    workgroupBarrier();

    var coverage=0.0;
    var nearest=1e30;
    if valid {
        for(var l=level-min(level,1u);l<=min(level+1u,7u);l++) {
            let cell=cell_index(cell_of(p,l),l);
            let count=atomicLoad(&grid[cell].count);
            let offset=grid[cell].offset;
            // A non-zero cache means every valid lane shares this base cell.
            let prefix=select(0u,cached,l==level);
            for(var i=0u;i<prefix;i++) {
                if placement_candidate(p,n,placement_position_radius[i],placement_normals[i].xyz,&coverage,&nearest) {
                    let bit=1u<<(i&31u);
                    if (atomicLoad(&placement_seen[i>>5u])&bit)==0u { atomicOr(&placement_seen[i>>5u],bit); }
                }
            }
            for(var i=prefix;i<count;i++) {
                let id=cell_ids[offset+i];
                let delta=p-surfels[id].position;
                let dist2=dot(delta,delta);
                let radius=unpack_radius(surfels[id].radius);
                if dist2>=sq(radius) { continue; }
                let dot_n=dot(n,normalize(unpack_normal(surfels[id].normal)));
                if dot_n<=0.0 { continue; }
                if (atomicLoad(&states[id].properties)&(1u<<17u))==0u {
                    atomicOr(&states[id].properties,1u<<17u);
                }
                coverage+=sat(dot_n)*radial_weight(dist2,radius);
                if dot_n>0.5 { nearest=min(nearest,dist2); }
            }
        }
    }
    workgroupBarrier();
    for(var i=lane;i<cached;i+=64u) {
        if (atomicLoad(&placement_seen[i>>5u])&(1u<<(i&31u)))!=0u {
            let id=placement_ids[i];
            if (atomicLoad(&states[id].properties)&(1u<<17u))==0u {
                atomicOr(&states[id].properties,1u<<17u);
            }
        }
    }
    spawn_from_coverage(gid.xy*2u,local_id,lane,receiver,vec4<f32>(coverage,nearest,select(0.0,1.0,valid),0.0));
}
