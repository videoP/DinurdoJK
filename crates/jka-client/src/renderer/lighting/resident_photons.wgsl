// Mode 7: emit, intersect, deposit, bin and gather without a photon readback.
// Each occupied hash slot retains a uniform bounded reservoir. Exact spatial keys
// are checked at gather time, so hash collisions cannot leak energy or double
// count a photon. The reservoir weight accounts for every photon in its bucket.
enable wgpu_ray_query;
struct Photon { position:vec4<f32>, normal:vec3<f32>, patch_group:u32, incoming:vec3<f32>, next:u32 }
struct Job { first:u32, count:u32, cell:f32, batch:u32 }
struct Bucket { tag:atomic<u32>, head:atomic<u32>, seen:atomic<u32>, offset:u32 }
struct Replacement { index:vec4<u32>, photon:Photon }
struct Receiver { position:vec4<f32>, normal:vec3<f32>, patch_group:u32 }
@group(0) @binding(0) var scene:acceleration_structure;
@group(0) @binding(1) var<storage,read> emitter:array<vec4<f32>>;
@group(0) @binding(2) var<storage,read> normals:array<vec4<f32>>;
@group(0) @binding(3) var<storage,read_write> photons:array<Photon>;
@group(0) @binding(4) var<storage,read_write> fallback:array<atomic<u32>>;
@group(0) @binding(5) var<uniform> job:Job;
@group(0) @binding(6) var<storage,read_write> buckets:array<Bucket>;
@group(0) @binding(7) var<storage,read_write> retained:array<u32>;
@group(0) @binding(8) var<storage,read_write> allocation:array<atomic<u32>>;
@group(0) @binding(9) var<storage,read> replacements:array<Replacement>;
@group(0) @binding(10) var<storage,read> receivers:array<Receiver>;
@group(0) @binding(11) var<storage,read_write> results:array<f32>;
const PI:f32=3.141592653589793;
const CAP:u32=128u;
fn hash_u32(v:u32)->u32 {
    var x=v; x=x^(x>>16u);x=x*0x7feb352du;x=x^(x>>15u);x=x*0x846ca68bu;return x^(x>>16u);
}
fn sample01(i:u32,dim:u32)->f32 {return (f32(hash_u32(i+dim*0x9e3779b9u)>>8u)+0.5)*(1.0/16777216.0);}
fn direction(n0:vec3<f32>,two:bool,i:u32)->vec4<f32> {
    let u=sample01(i,3u);let phi=2.0*PI*sample01(i,4u);let s=sin(phi);let c=cos(phi);
    if dot(n0,n0)<0.5 {
        let z=1.0-2.0*u;let r=sqrt(max(1.0-z*z,0.0));return vec4(r*c,r*s,z,4.0*PI);
    }
    let n=select(n0,-n0,two && sample01(i,5u)<0.5);
    // Duff basis, same as scene::quad_basis, including the back hemisphere.
    let sign_z=select(-1.0,1.0,n.z>=0.0);let a=-1.0/(sign_z+n.z);let b=n.x*n.y*a;
    let x=vec3(1.0+sign_z*n.x*n.x*a,sign_z*b,-sign_z*n.x);
    let y=vec3(b,sign_z+n.y*n.y*a,-n.y);let r=sqrt(u);
    return vec4(x*(r*c)+y*(r*s)+n*sqrt(1.0-u),PI*select(1.0,2.0,two));
}
fn closest(origin:vec3<f32>,dir:vec3<f32>,mask:u32,limit:f32)->RayIntersection {
    var q:ray_query;
    rayQueryInitialize(&q,scene,RayDesc(0x200u,mask,0.001,limit,origin,dir));
    loop {if !rayQueryProceed(&q) {break;} if rayQueryGetCandidateIntersection(&q).kind==1u {rayQueryConfirmIntersection(&q);}}
    return rayQueryGetCommittedIntersection(&q);
}
fn request_cpu(i:u32) {let dst=atomicAdd(&fallback[0],1u);atomicStore(&fallback[1u+dst],i);}
@compute @workgroup_size(64)
fn emit_main(@builtin(global_invocation_id) id:vec3<u32>) {
    let i=job.first+id.x;if id.x>=job.batch || i>=job.count {return;}
    photons[i]=Photon(vec4(0.0),vec3(0.0),0u,vec3(0.0),0u);
    let n=emitter[0].xyz;let dir_pdf=direction(n,emitter[0].w!=0.0,i);let dir=dir_pdf.xyz;
    let kind=u32(emitter[1].x);var origin:vec3<f32>;var ray_range:f32;var scale:f32;var spread=0.0;
    if kind==0u {
        let center=emitter[2].xyz;let side=select(-1.0,1.0,dot(dir,n)>=0.0);
        origin=center+emitter[3].xyz*(sample01(i,0u)*2.0-1.0)+emitter[4].xyz*(sample01(i,1u)*2.0-1.0)+n*(side*0.1);
        ray_range=emitter[4].w;scale=3.0*emitter[3].w*(dir_pdf.w/PI);
    } else {
        let count=u32(emitter[1].y);let j=min(u32(sample01(i,2u)*f32(count)),count-1u);
        let p=emitter[2u+2u*j];let e=emitter[3u+2u*j];origin=p.xyz;ray_range=p.w;scale=dir_pdf.w*e.x;spread=e.y;
    }
    if !(ray_range>0.001) || dot(dir,dir)<0.5 {request_cpu(i);return;}
    let hit=closest(origin,dir,1u,ray_range);var limit=ray_range;
    if hit.kind!=0u {limit=min(limit,hit.t+0.001);}
    if emitter[1].z!=0.0 {let special_hit=closest(origin,dir,2u,limit);if special_hit.kind!=0u {request_cpu(i);return;}}
    if hit.kind==0u {return;}
    if !(hit.t>=0.0 && hit.t<=ray_range) || hit.primitive_index>=arrayLength(&normals) {request_cpu(i);return;}
    var normal=normals[hit.primitive_index].xyz;if dot(normal,dir)>0.0 {normal=-normal;}
    if dot(normal,normal)<=0.5 {return;}
    let p=origin+dir*hit.t;let d=distance(p,origin);var correction:f32;
    if kind==0u {let center=emitter[2].xyz+n*8.0;correction=clamp(1.0-pow(distance(p,center)/emitter[2].w,8.0),0.0,1.0);}
    else if kind==1u {correction=d*d/max(d*d+spread*spread,256.0);}
    else {let a=max(0.0,1.0-d/ray_range);correction=d*d*a*a*0.35;}
    let power=scale*correction/f32(job.count);
    if power>0.0 && power<3.4e38 {photons[i]=Photon(vec4(p,power),normal,0u,-dir,0u);}
}
@compute @workgroup_size(64)
fn patch_main(@builtin(global_invocation_id) id:vec3<u32>) {
    if id.x>=arrayLength(&replacements) {return;}
    let r=replacements[id.x];if r.index.x<arrayLength(&photons) {photons[r.index.x]=r.photon;}
}
fn cell_key(p:vec3<f32>)->vec3<i32> {return vec3<i32>(floor(p/job.cell));}
fn cell_tag(k:vec3<i32>)->u32 {
    let h=hash_u32(bitcast<u32>(k.x)^hash_u32(bitcast<u32>(k.y)+0x9e3779b9u)^hash_u32(bitcast<u32>(k.z)+0x85ebca6bu));
    return select(h,1u,h==0u);
}
// Linear probing keeps distinct hash tags in different reservoirs. Only a
// full 32-bit tag collision shares a reservoir, and the exact cell check
// during gather still prevents cross-cell light leakage or double counting.
fn claim_bucket(k:vec3<i32>)->u32 {
    let tag=cell_tag(k);let mask=arrayLength(&buckets)-1u;var b=tag&mask;
    // Load factor <= 0.5 even if every hit occupies a different cell.
    // Bound the loop anyway so a bad hash/driver cannot wedge the GPU.
    for(var probe=0u;probe<2u*arrayLength(&buckets);probe++) {
        let v=atomicCompareExchangeWeak(&buckets[b].tag,0u,tag);
        if v.exchanged || v.old_value==tag {return b;}
        if v.old_value!=0u {b=(b+1u)&mask;}
    }
    return 0xffffffffu;
}
fn find_bucket(k:vec3<i32>)->u32 {
    let tag=cell_tag(k);let mask=arrayLength(&buckets)-1u;var b=tag&mask;
    for(var j=0u;j<=mask;j++) {
        let v=atomicLoad(&buckets[b].tag);if v==tag{return b;}if v==0u{break;}
        b=(b+1u)&mask;
    }
    return 0xffffffffu;
}
@compute @workgroup_size(64)
fn link_main(@builtin(global_invocation_id) id:vec3<u32>) {
    let i=id.x;if i>=job.count || photons[i].position.w<=0.0 {return;}
    let b=claim_bucket(cell_key(photons[i].position.xyz));
    if b==0xffffffffu {atomicStore(&allocation[1],1u);return;}
    // index + 1 leaves zero as the empty-list sentinel. No list traversal
    // until the following dispatch, after all link writes have completed.
    let old=atomicExchange(&buckets[b].head,i+1u);photons[i].next=old;
    atomicAdd(&buckets[b].seen,1u);
}
@compute @workgroup_size(64)
fn compact_main(@builtin(global_invocation_id) id:vec3<u32>) {
    let b=id.x;if b>=arrayLength(&buckets) {return;}
    let seen=atomicLoad(&buckets[b].seen);if seen==0u {return;}
    let keep=min(seen,CAP);let offset=atomicAdd(&allocation[0],keep);buckets[b].offset=offset;
    var node=atomicLoad(&buckets[b].head);var j=0u;
    // Uniform reservoir without replacement. All allocations together are
    // <= launched photon count, since each photon appears in one bucket.
    while node!=0u && j<seen {
        let i=node-1u;let next=photons[i].next;
        var slot=j;if j>=CAP {slot=hash_u32(i^0x59a2d9f3u)%(j+1u);}
        if slot<keep {retained[offset+slot]=i;}j+=1u;node=next;
    }
}
@compute @workgroup_size(64)
fn gather_main(@builtin(global_invocation_id) id:vec3<u32>) {
    let i=id.x;if i>=arrayLength(&receivers) {return;}
    if atomicLoad(&allocation[1])!=0u {results[i]=-1.0;return;}
    let r=receivers[i];let p=r.position.xyz;let n=r.normal;let upper=r.position.w;
    if upper<=1e-8 {results[i]=0.0;return;}
    let r2=job.cell*job.cell;let k=cell_key(p);var total=0.0;
    for(var z=-1i;z<=1;z++){for(var y=-1i;y<=1;y++){for(var x=-1i;x<=1;x++){
        let wanted=k+vec3(x,y,z);let b=find_bucket(wanted);if b==0xffffffffu{continue;}let seen=atomicLoad(&buckets[b].seen);if seen==0u {continue;}
        let keep=min(seen,CAP);let weight=f32(seen)/f32(keep);let offset=buckets[b].offset;
        for(var j=0u;j<keep;j++) {
            let q=photons[retained[offset+j]];
            // Different cells sharing a hash bucket are sampled together but
            // evaluated only on the exact cell visit. This is unbiased.
            if any(cell_key(q.position.xyz)!=wanted) {continue;}
            let rp=r.patch_group;let qp=q.patch_group;
            if rp!=0u && qp!=0u && rp!=qp {continue;}
            if dot(n,q.normal)<0.65 {continue;}
            let delta=q.position.xyz-p;let h=dot(delta,q.normal);if abs(h)>1.0 {continue;}
            let d2=max(dot(delta,delta)-h*h,0.0);if d2>=r2 {continue;}
            let cosine=max(dot(q.normal,q.incoming),0.001);let shading=min(max(dot(n,q.incoming),0.0)/cosine,4.0);
            total+=q.position.w*weight*shading*(1.0-d2/r2);
        }
    }}}
    results[i]=clamp(total*2.0/(PI*r2),0.0,upper);
}
