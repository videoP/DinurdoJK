//! Bake-only hardware visibility queries. No frame-loop or runtime shader resources.
//! Alpha/transmission and patch twins are delegated to the exact CPU tracer only
//! when a ray actually encounters a potentially special caster.
use super::{StaticAoRenderTriangle, Vec3};
use crate::renderer::lighting::ray_tracing::{create_rt_triangle_blas, rt_triangle_blas_build_entry, RayTracedTriangleBlas};
use std::sync::{Mutex, atomic::{AtomicBool, AtomicU64, Ordering}};
use wgpu::util::DeviceExt;

#[path = "path_traced_direct.rs"]
pub mod path_traced_direct;
pub(super) const PATH_RECEIVER_BATCH:usize=path_traced_direct::RECEIVER_BATCH;
pub(super) const PATH_MAX_SOURCES:usize=path_traced_direct::MAX_SOURCES;

pub(super) type Ray = [[f32;4];2];
const BATCH: usize = 131072;
const FALLBACK: f32 = -2.0;
pub(super) fn ray(origin:Vec3, direction:Vec3, distance:f32)->Ray {
    [origin.extend(0.0).to_array(),direction.extend((distance-0.1).max(0.0)).to_array()]
}
const SHADER:&str = r#"
enable wgpu_ray_query;
struct Ray { origin: vec4<f32>, direction: vec4<f32> }
@group(0) @binding(0) var scene: acceleration_structure;
@group(0) @binding(1) var<storage,read> rays: array<Ray>;
@group(0) @binding(2) var<storage,read_write> results: array<f32>;
fn closest(r:Ray, mask:u32, limit:f32)->f32 {
    var q: ray_query;
    rayQueryInitialize(&q,scene,RayDesc(0x200u,mask,0.001,limit,r.origin.xyz,r.direction.xyz));
    loop { if (!rayQueryProceed(&q)) { break; }
        if (rayQueryGetCandidateIntersection(&q).kind == 1u) { rayQueryConfirmIntersection(&q); }
    }
    let h=rayQueryGetCommittedIntersection(&q);
    if h.kind == 0u { return -1.0; }
    return h.t;
}
@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) id:vec3<u32>) {
    let i=id.x;
    if i>=arrayLength(&rays) {return;}
    let r=rays[i];
    if r.direction.w<=0.001 || dot(r.direction.xyz,r.direction.xyz)<0.5 {results[i]=-1.0;return;}
    let hit=closest(r,1u,r.direction.w);
    var limit=r.direction.w;
    if hit>=0.0 {limit=min(limit,hit+0.001);}
    if closest(r,2u,limit)>=0.0 {results[i]=-2.0;} else {results[i]=hit;}
}
"#;

const FIXTURE_SHADER: &str = r#"
struct Receiver { position: vec4<f32>, normal: vec4<f32> }
@group(0) @binding(0) var scene: acceleration_structure;
@group(0) @binding(1) var<storage,read> receivers: array<Receiver>;
@group(0) @binding(2) var<storage,read> params: array<vec4<f32>>;
@group(0) @binding(3) var<storage,read_write> results: array<vec4<f32>>;
// params: normal/two-sided, quad center/half-y, quad axis-x/nx,
// ny/AA/cutoff/quad radius; then position/radius and intensity/spread/falloff per piece.
fn safe_normal(v:vec3<f32>)->vec3<f32> {let d=dot(v,v); if d<=1e-20 {return vec3(0.0);} return v*inverseSqrt(d);}
fn vis(origin:vec3<f32>,dest:vec3<f32>,special:ptr<function,bool>,count:ptr<function,u32>)->f32 {
    let delta=dest-origin; let distance=length(delta)-0.1;
    if distance<=0.001 {return 1.0;}
    *count = *count + 1u;
    let r=Ray(vec4(origin,0.0),vec4(safe_normal(delta),distance));
    let hit=closest(r,1u,distance);
    var limit=distance; if hit>=0.0 {limit=min(limit,hit+0.001);}
    if closest(r,2u,limit)>=0.0 {*special = true;}
    return select(1.0,0.0,hit>=0.0);
}
fn form(center:vec3<f32>,ex:vec3<f32>,ey:vec3<f32>,p:vec3<f32>,n:vec3<f32>)->f32 {
    let d=center-p; let corners=array<vec3<f32>,4>(d-ex-ey,d+ex-ey,d+ex+ey,d-ex+ey);
    var clipped:array<vec3<f32>,8>; var len=0u;
    for(var i=0u;i<4u;i++){let a=corners[i];let b=corners[(i+1u)%4u];let da=dot(a,n);let db=dot(b,n);
        if da>0.0 {clipped[len]=a;len++;}
        if (da>0.0)!=(db>0.0) {clipped[len]=a+(b-a)*(da/(da-db));len++;}
    }
    if len<3u {return 0.0;}
    var sum=vec3(0.0);
    for(var i=0u;i<len;i++){let a=safe_normal(clipped[i]);let b=safe_normal(clipped[(i+1u)%len]);
        let x=clamp(dot(a,b),-1.0,1.0);let y=abs(x);
        let v=(0.8543985+(0.4965155+0.0145206*y)*y)/(3.417594+(4.1616724+y)*y);
        let k=select(0.5/sqrt(max(1.0-x*x,1e-7))-v,v,x>0.0);sum+=cross(a,b)*k;
    }
    return abs(dot(sum,n));
}
fn piece_weight(pr:vec4<f32>,e:vec4<f32>,p:vec3<f32>,n:vec3<f32>)->f32 {
    let delta=pr.xyz-p;let d=length(delta);if d<=0.0001 || d>=pr.w {return 0.0;}
    let toward=delta/d;let facing=max(dot(n,toward),0.0);let ln=params[0].xyz;
    var emission=1.0;if dot(ln,ln)>0.5 {let v=dot(ln,-toward);emission=select(max(v,0.0),abs(v),params[0].w>0.5);}
    if e.z>0.5 {return e.x*facing*emission/max(d*d+e.y*e.y,256.0);}
    let f=max(1.0-d/pr.w,0.0);return e.x*facing*emission*f*f*0.35;
}
fn cutoff(incident:f32)->f32 {let c=params[3].z;if c<0.0 {return 1.0;}return clamp((incident*c-0.0009765625)/0.0009765625,0.0,1.0);}
@compute @workgroup_size(64)
fn fixture_main(@builtin(global_invocation_id) id:vec3<u32>){
    let i=id.x;if i>=arrayLength(&receivers){return;}
    let r=receivers[i];let p=r.position.xyz;let n=r.normal.xyz;let origin=p+n*0.5;
    var special=false;var count=0u;var total=0.0;var lit=0.0;
    let nx=u32(params[2].w);let ny=u32(params[3].x);let aa=params[3].y;
    if nx>0u && ny>0u {
        let ln=params[0].xyz;let center=params[1].xyz;let ex=params[2].xyz;let ey=cross(ln,safe_normal(ex))*params[1].w;
        let side=dot(p-center,ln);let distance=length(center+ln*8.0-p);let radius=params[3].w;
        if (params[0].w<0.5 && side<=0.0) || distance>=radius {results[i]=vec4(0.0);return;}
        let scale=3.0*params[5].x/(4.0*max(length(ex),1.0)*max(params[1].w,1.0))*clamp(1.0-pow(distance/radius,8.0),0.0,1.0);
        let full=form(center,ex,ey,p,n)*scale;let fade=cutoff(full);
        if full<=0.0 || fade<=0.0 {results[i]=vec4(0.0);return;}
        let sx=ex/f32(nx);let sy=ey/f32(ny);let offset=ln*select(-0.1,0.1,side>=0.0);
        var weights:array<f32,16>;var pilot:array<f32,16>;
        for(var y=0u;y<ny;y++){for(var x=0u;x<nx;x++){
            let j=y*nx+x;let c=center+sx*(2.0*f32(x)+1.0-f32(nx))+sy*(2.0*f32(y)+1.0-f32(ny));
            let w=form(c,sx,sy,p,n)*scale;weights[j]=w; if w>0.0 {pilot[j]=vis(origin,c+offset,&special,&count);total+=w;}
        }}
        for(var y=0u;y<ny;y++){for(var x=0u;x<nx;x++){
            let j=y*nx+x;let w=weights[j];let v=pilot[j];if w<=0.0 {continue;}
            var mixed=false;
            if aa>=2.0 {
                for(var yy=max(i32(y)-1,0);yy<=min(i32(y)+1,i32(ny)-1);yy++) {for(var xx=max(i32(x)-1,0);xx<=min(i32(x)+1,i32(nx)-1);xx++){
                    let k=u32(yy)*nx+u32(xx);if weights[k]>0.0 && abs(pilot[k]-v)>0.0625 {mixed=true;}
                }}
            }
            if !mixed {lit+=w*v;continue;}
            let c=center+sx*(2.0*f32(x)+1.0-f32(nx))+sy*(2.0*f32(y)+1.0-f32(ny));let dx=sx*0.5;let dy=sy*0.5;
            var st=0.0;var sl=0.0;
            for(var cy=0u;cy<2u;cy++){for(var cx=0u;cx<2u;cx++){
                let child=c+dx*(2.0*f32(cx)-1.0)+dy*(2.0*f32(cy)-1.0);let cw=form(child,dx,dy,p,n)*scale;
                if cw>0.0 {st+=cw;sl+=cw*vis(origin,child+offset,&special,&count);}
            }}
            var cv=v;if st>0.0 {cv=sl/st;}lit+=w*cv;
        }}
        var resolved=0.0;if total>0.0 {resolved=full*clamp(lit/total,0.0,1.0);}
        results[i]=vec4(full*fade,resolved*fade,f32(count),select(0.0,1.0,special));return;
    }
    for(var j=4u;j+1u<arrayLength(&params);j+=2u){total+=piece_weight(params[j],params[j+1u],p,n);}
    let fade=cutoff(total);if fade<=0.0 || total<=0.0 {results[i]=vec4(0.0);return;}
    for(var j=4u;j+1u<arrayLength(&params);j+=2u){let w=piece_weight(params[j],params[j+1u],p,n);if w>0.0 {lit+=w*vis(origin,params[j].xyz,&special,&count);}}
    results[i]=vec4(total*fade,lit*fade,f32(count),select(0.0,1.0,special));
}
"#;
const FIXTURE_BATCH: usize = 65536;
#[path = "resident_photons.rs"]
pub mod resident_photons;
pub(super) use resident_photons::{GpuPhotonMap,GATHER_BATCH as PHOTON_BATCH};
struct FixtureIo {input:wgpu::Buffer,output:wgpu::Buffer,readback:wgpu::Buffer}
pub(super) struct GpuTrace {
    device:wgpu::Device, queue:wgpu::Queue,
    _blases:Vec<RayTracedTriangleBlas>, tlas:wgpu::Tlas,
    // Raw ray and fixture kernels serve mode 2 only; path and photon modes build neither.
    pipeline:Option<wgpu::ComputePipeline>, gate:Mutex<()>,
    fixture_pipeline:Option<wgpu::ComputePipeline>, fixture_io:Mutex<FixtureIo>,
    fixture_dispatches:AtomicU64, fixture_receivers:AtomicU64, fixture_fallbacks:AtomicU64,
    photon:Option<resident_photons::Backend>, photon_gather_count:AtomicU64, photon_rays:AtomicU64, photon_fallbacks:AtomicU64,
    photon_trace_ns:AtomicU64,photon_special_ns:AtomicU64,photon_gather_ns:AtomicU64,
    path:Option<Mutex<path_traced_direct::PathBake>>,
    path_dispatches:AtomicU64,path_receivers:AtomicU64,path_fallbacks:AtomicU64,
    path_dispatch_ns:AtomicU64,path_max_ns:AtomicU64,
    path_grouped_dispatches:AtomicU64,path_grouped_receivers:AtomicU64,path_saved_pilot_submissions:AtomicU64,
    fixture_dispatch_ns:AtomicU64,fixture_max_ns:AtomicU64,photon_gather_batches:AtomicU64,photon_gather_max_ns:AtomicU64,
    pub(super) failed:AtomicBool, rays:AtomicU64, special:AtomicU64,
}
impl GpuTrace {
    pub(super) fn new(device:&wgpu::Device,queue:&wgpu::Queue,triangles:&[StaticAoRenderTriangle],special:&[bool],path_mode:bool,enable_photons:bool)->Result<Self,String> {
        if !device.features().contains(wgpu::Features::EXPERIMENTAL_RAY_QUERY) {return Err("GPU direct bake requires hardware ray queries; select receiver mode 0 on this adapter".into());}
        let mut blases=Vec::new(); let mut masks=Vec::new();
        let photon_normals=if enable_photons {triangles.iter().zip(special).filter(|(_,s)|!**s).map(|(t,_)|{let [a,b,c]=t.positions.map(Vec3::from_array);(b-a).cross(c-a).normalize_or_zero()}).collect()} else {Vec::new()};
        for is_special in [false,true] {
            let positions:Vec<_>=triangles.iter().zip(special).filter(|(_,s)|**s==is_special).flat_map(|(t,_)|t.positions).collect();
            if positions.is_empty(){continue;}
            let count=u32::try_from(positions.len()).map_err(|_|"direct GPU geometry exceeds index range")?;
            let indices:Vec<_>=(0..count).collect();
            let b=create_rt_triangle_blas(device,"direct bake static casters",&positions,&indices,false).ok_or("direct GPU BLAS creation failed")?;
            blases.push(b); masks.push(if is_special {2}else{1});
        }
        // Empty scene needs no hardware visibility; caller handles it without this object.
        if blases.is_empty(){return Err("no direct GPU casters".into());}
        let mut tlas=device.create_tlas(&wgpu::CreateTlasDescriptor {label:Some("direct bake TLAS"),max_instances:blases.len() as u32,flags:wgpu::AccelerationStructureFlags::PREFER_FAST_TRACE,update_mode:wgpu::AccelerationStructureUpdateMode::Build});
        let identity=[1.0,0.0,0.0,0.0,0.0,1.0,0.0,0.0,0.0,0.0,1.0,0.0];
        for (i, (b, mask)) in blases.iter().zip(masks).enumerate() {
            // The path shader distinguishes ordinary and special geometry in
            // one traversal. The instance mask also serves as the hit class.
            let hit_class = if path_mode { u32::from(mask) } else { 0 };
            tlas[i] = Some(wgpu::TlasInstance::new(&b.blas, identity, hit_class, mask));
        }
        let pipeline=(!path_mode && !enable_photons).then(|| {
            let shader=device.create_shader_module(wgpu::ShaderModuleDescriptor {label:Some("direct bake ray queries"),source:wgpu::ShaderSource::Wgsl(SHADER.into())});
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {label:Some("direct bake ray queries"),layout:None,module:&shader,entry_point:Some("main"),compilation_options:Default::default(),cache:None})
        });
        let fixture_pipeline=(!path_mode && !enable_photons).then(|| {
            // Reuse the same closest-hit function and TLAS as the raw sun query.
            let closest=SHADER.split("fn closest").nth(1).unwrap().split("@compute").next().unwrap();
            let source=format!("enable wgpu_ray_query;\nstruct Ray {{ origin: vec4<f32>, direction: vec4<f32> }}\nfn closest{closest}\n{FIXTURE_SHADER}");
            let shader=device.create_shader_module(wgpu::ShaderModuleDescriptor{label:Some("direct fixture integration"),source:wgpu::ShaderSource::Wgsl(source.into())});
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor{label:Some("direct fixture integration"),layout:None,module:&shader,entry_point:Some("fixture_main"),compilation_options:Default::default(),cache:None})
        });
        let photon=if enable_photons {
            Some(resident_photons::Backend::new(device,&photon_normals,special.iter().any(|&v|v))?)
        }else{None};
        let buffer=|size,usage|device.create_buffer(&wgpu::BufferDescriptor{label:Some("direct fixture reusable scratch"),size,usage,mapped_at_creation:false});
        let fixture_io=Mutex::new(FixtureIo{
            input:buffer((FIXTURE_BATCH*32) as u64,wgpu::BufferUsages::STORAGE|wgpu::BufferUsages::COPY_DST),
            output:buffer((FIXTURE_BATCH*16) as u64,wgpu::BufferUsages::STORAGE|wgpu::BufferUsages::COPY_SRC),
            readback:buffer((FIXTURE_BATCH*16) as u64,wgpu::BufferUsages::MAP_READ|wgpu::BufferUsages::COPY_DST),
        });
        let mut encoder=device.create_command_encoder(&Default::default());
        let entries:Vec<_>=blases.iter().map(rt_triangle_blas_build_entry).collect();
        encoder.build_acceleration_structures(entries.iter(),[&tlas]);
        {
            let _guard=crate::renderer::lighting::direct_bake_submit_guard();
            let submission=queue.submit([encoder.finish()]);
            device.poll(wgpu::PollType::Wait{submission_index:Some(submission),timeout:Some(std::time::Duration::from_secs(30))}).map_err(|e|format!("direct GPU acceleration build: {e:?}"))?;
        }
        eprintln!("[DIRECT GPU] hardware BLAS/TLAS: {} triangles, {} instances",triangles.len(),blases.len());
        let path=path_mode.then(||Mutex::new(path_traced_direct::PathBake::new(device,&tlas,special.iter().any(|&v|v))));
        Ok(Self{path_dispatch_ns:AtomicU64::new(0),path_max_ns:AtomicU64::new(0),path_grouped_dispatches:AtomicU64::new(0),path_grouped_receivers:AtomicU64::new(0),path_saved_pilot_submissions:AtomicU64::new(0),fixture_dispatch_ns:AtomicU64::new(0),fixture_max_ns:AtomicU64::new(0),photon_gather_batches:AtomicU64::new(0),photon_gather_max_ns:AtomicU64::new(0),photon,photon_gather_count:AtomicU64::new(0),photon_rays:AtomicU64::new(0),photon_fallbacks:AtomicU64::new(0),photon_trace_ns:AtomicU64::new(0),photon_special_ns:AtomicU64::new(0),photon_gather_ns:AtomicU64::new(0),path,path_dispatches:AtomicU64::new(0),path_receivers:AtomicU64::new(0),path_fallbacks:AtomicU64::new(0),device:device.clone(),queue:queue.clone(),_blases:blases,tlas,pipeline,gate:Mutex::new(()),fixture_pipeline,fixture_io,fixture_dispatches:AtomicU64::new(0),fixture_receivers:AtomicU64::new(0),fixture_fallbacks:AtomicU64::new(0),failed:AtomicBool::new(false),rays:AtomicU64::new(0),special:AtomicU64::new(0)})
    }
    pub(super) fn trace(&self,rays:&[Ray],cancel:&AtomicBool)->Vec<f32>{
        let mut result=Vec::with_capacity(rays.len());
        for chunk in rays.chunks(BATCH) {
            if cancel.load(Ordering::Relaxed)||self.failed.load(Ordering::Relaxed){result.extend(std::iter::repeat_n(FALLBACK,chunk.len()));continue;}
            let _guard=self.gate.lock().unwrap();
            match self.dispatch(chunk) {
                Ok(v)=>{self.rays.fetch_add(v.len() as u64,Ordering::Relaxed);self.special.fetch_add(v.iter().filter(|&&x|x==FALLBACK).count() as u64,Ordering::Relaxed);result.extend(v);}
                Err(e)=>{eprintln!("[DIRECT GPU] query failed: {e}");self.failed.store(true,Ordering::Relaxed);result.extend(std::iter::repeat_n(FALLBACK,chunk.len()));}
            }
        }
        result
    }
    fn dispatch(&self,rays:&[Ray])->Result<Vec<f32>,String>{
        let d=&self.device;let bytes=(rays.len()*4) as u64;
        let pipeline=self.pipeline.as_ref().ok_or("raw GPU ray kernel is unavailable in path mode")?;
        let input=d.create_buffer_init(&wgpu::util::BufferInitDescriptor{label:Some("direct rays"),contents:bytemuck::cast_slice(rays),usage:wgpu::BufferUsages::STORAGE});
        let buffer=|usage|d.create_buffer(&wgpu::BufferDescriptor{label:None,size:bytes,usage,mapped_at_creation:false});
        let output=buffer(wgpu::BufferUsages::STORAGE|wgpu::BufferUsages::COPY_SRC);
        let readback=buffer(wgpu::BufferUsages::MAP_READ|wgpu::BufferUsages::COPY_DST);
        let group=d.create_bind_group(&wgpu::BindGroupDescriptor{label:None,layout:&pipeline.get_bind_group_layout(0),entries:&[
            wgpu::BindGroupEntry{binding:0,resource:self.tlas.as_binding()},wgpu::BindGroupEntry{binding:1,resource:input.as_entire_binding()},wgpu::BindGroupEntry{binding:2,resource:output.as_entire_binding()}]});
        let mut encoder=d.create_command_encoder(&Default::default());
        {let mut pass=encoder.begin_compute_pass(&Default::default());pass.set_pipeline(pipeline);pass.set_bind_group(0,&group,&[]);pass.dispatch_workgroups((rays.len() as u32).div_ceil(64),1,1);}
        encoder.copy_buffer_to_buffer(&output,0,&readback,0,bytes);
        let _guard=crate::renderer::lighting::direct_bake_submit_guard();let submission=self.queue.submit([encoder.finish()]);let (tx,rx)=std::sync::mpsc::channel();
        readback.slice(..).map_async(wgpu::MapMode::Read,move |r|{let _=tx.send(r);});
        d.poll(wgpu::PollType::Wait{submission_index:Some(submission),timeout:Some(std::time::Duration::from_secs(30))}).map_err(|e|format!("{e:?}"))?;
        rx.recv_timeout(std::time::Duration::from_secs(1)).map_err(|e|e.to_string())?.map_err(|e|e.to_string())?;
        let data=readback.slice(..).get_mapped_range().map_err(|e|format!("{e:?}"))?;
        let result=bytemuck::cast_slice::<u8,f32>(&data).to_vec();drop(data);readback.unmap();Ok(result)
    }
    fn dispatch_fixtures(&self, points:&[Ray],params:&[[f32;4]])->Result<Vec<[f32;4]>,String>{
        let fixture_pipeline=self.fixture_pipeline.as_ref().ok_or("GPU fixture kernel is unavailable in path mode")?;
        let io=self.fixture_io.lock().unwrap();let d=&self.device;
        let bytes=(points.len()*16) as u64;
        let parameters=d.create_buffer_init(&wgpu::util::BufferInitDescriptor{label:Some("direct fixture parameters"),contents:bytemuck::cast_slice(params),usage:wgpu::BufferUsages::STORAGE});
        let group=d.create_bind_group(&wgpu::BindGroupDescriptor{label:None,layout:&fixture_pipeline.get_bind_group_layout(0),entries:&[
            wgpu::BindGroupEntry{binding:0,resource:self.tlas.as_binding()},
            wgpu::BindGroupEntry{binding:1,resource:wgpu::BindingResource::Buffer(wgpu::BufferBinding{buffer:&io.input,offset:0,size:std::num::NonZeroU64::new((points.len()*32) as u64)})},
            wgpu::BindGroupEntry{binding:2,resource:parameters.as_entire_binding()},
            wgpu::BindGroupEntry{binding:3,resource:io.output.as_entire_binding()},
        ]});
        let mut encoder=d.create_command_encoder(&Default::default());
        {let mut pass=encoder.begin_compute_pass(&Default::default());pass.set_pipeline(fixture_pipeline);pass.set_bind_group(0,&group,&[]);pass.dispatch_workgroups((points.len() as u32).div_ceil(64),1,1);}
        encoder.copy_buffer_to_buffer(&io.output,0,&io.readback,0,bytes);
        let dispatch_started=std::time::Instant::now();
        let _guard=crate::renderer::lighting::direct_bake_submit_guard();self.queue.write_buffer(&io.input,0,bytemuck::cast_slice(points));let submission=self.queue.submit([encoder.finish()]);let (tx,rx)=std::sync::mpsc::channel();
        io.readback.slice(..bytes).map_async(wgpu::MapMode::Read,move |r|{let _=tx.send(r);});
        let polled=d.poll(wgpu::PollType::Wait{submission_index:Some(submission),timeout:Some(std::time::Duration::from_secs(30))});
        if let Err(e)=polled {io.readback.unmap();return Err(format!("{e:?}"));}
        match rx.recv_timeout(std::time::Duration::from_secs(1)) {Ok(Ok(()))=>{},other=>{io.readback.unmap();return Err(format!("fixture readback {other:?}"));}}
        let data=io.readback.slice(..bytes).get_mapped_range().map_err(|e|format!("{e:?}"))?;
        let result=bytemuck::cast_slice::<u8,[f32;4]>(&data).to_vec();drop(data);io.readback.unmap();
        let ns=dispatch_started.elapsed().as_nanos() as u64;self.fixture_dispatch_ns.fetch_add(ns,Ordering::Relaxed);self.fixture_max_ns.fetch_max(ns,Ordering::Relaxed);
        self.fixture_dispatches.fetch_add(1,Ordering::Relaxed);self.fixture_receivers.fetch_add(points.len() as u64,Ordering::Relaxed);
        self.rays.fetch_add(result.iter().map(|r|r[2] as u64).sum(),Ordering::Relaxed);
        Ok(result)
    }
    pub(super) fn timing_summary(&self)->String {
        let n=|v:&AtomicU64|v.load(Ordering::Relaxed);
        if self.photon.is_some(){format!("GPU photons: {} rays, {} CPU fallback rays, {} gathered receivers, {} gather submissions, emission+trace {:.3}s, special CPU {:.3}s, bin+gather+readback {:.3}s, max gather batch {:.3}ms, capacity {}",n(&self.photon_rays),n(&self.photon_fallbacks),n(&self.photon_gather_count),n(&self.photon_gather_batches),n(&self.photon_trace_ns) as f64*1e-9,n(&self.photon_special_ns) as f64*1e-9,n(&self.photon_gather_ns) as f64*1e-9,n(&self.photon_gather_max_ns) as f64*1e-6,PHOTON_BATCH)}
        else if self.path.is_some(){format!("GPU path: {} receivers, {} rays, {} dispatches, {} CPU fallback receivers, dispatch+wait+readback {:.3}s, max batch {:.3}ms, capacity {}, grouped submissions {}, grouped receivers {}, avoided pilot submissions {}",n(&self.path_receivers),n(&self.rays),n(&self.path_dispatches),n(&self.path_fallbacks),n(&self.path_dispatch_ns) as f64*1e-9,n(&self.path_max_ns) as f64*1e-6,PATH_RECEIVER_BATCH,n(&self.path_grouped_dispatches),n(&self.path_grouped_receivers),n(&self.path_saved_pilot_submissions))}
        else {format!("GPU receiver: {} rays, {} material/patch raw fallbacks, {} fixture dispatches, {} receivers, {} CPU fallback receivers, dispatch+wait+readback {:.3}s, max batch {:.3}ms, capacity {}",n(&self.rays),n(&self.special),n(&self.fixture_dispatches),n(&self.fixture_receivers),n(&self.fixture_fallbacks),n(&self.fixture_dispatch_ns) as f64*1e-9,n(&self.fixture_max_ns) as f64*1e-6,FIXTURE_BATCH)}
    }
    pub(super) fn report(&self){
        if self.path.is_some(){eprintln!("[DIRECT PATH] dispatch+wait+readback {:.3}s, max batch {:.3}ms, capacity {}",self.path_dispatch_ns.load(Ordering::Relaxed) as f64*1e-9,self.path_max_ns.load(Ordering::Relaxed) as f64*1e-6,PATH_RECEIVER_BATCH);}
        else if self.photon.is_some(){eprintln!("[DIRECT GPU PHOTONS] {} gather submissions, max batch {:.3}ms, capacity {}",self.photon_gather_batches.load(Ordering::Relaxed),self.photon_gather_max_ns.load(Ordering::Relaxed) as f64*1e-6,PHOTON_BATCH);}
        else {eprintln!("[DIRECT GPU] fixture dispatch+wait+readback {:.3}s, max batch {:.3}ms, capacity {}",self.fixture_dispatch_ns.load(Ordering::Relaxed) as f64*1e-9,self.fixture_max_ns.load(Ordering::Relaxed) as f64*1e-6,FIXTURE_BATCH);}
        if self.photon.is_some(){eprintln!("[DIRECT GPU PHOTONS] {} hardware photon rays, {} CPU material/patch fallbacks, {} GPU gathered receivers (resident photon map)",self.photon_rays.load(Ordering::Relaxed),self.photon_fallbacks.load(Ordering::Relaxed),self.photon_gather_count.load(Ordering::Relaxed));eprintln!("[DIRECT GPU PHOTONS] summed wall: emission+trace {:.3}s, special CPU {:.3}s, bin+gather+readback {:.3}s",self.photon_trace_ns.load(Ordering::Relaxed) as f64*1e-9,self.photon_special_ns.load(Ordering::Relaxed) as f64*1e-9,self.photon_gather_ns.load(Ordering::Relaxed) as f64*1e-9);return;}if self.path.is_some(){eprintln!("[DIRECT PATH] {} receiver evaluations, {} sampled visibility segments, {} integrated GPU dispatches, {} special/numeric CPU receiver fallbacks",self.path_receivers.load(Ordering::Relaxed),self.rays.load(Ordering::Relaxed),self.path_dispatches.load(Ordering::Relaxed),self.path_fallbacks.load(Ordering::Relaxed));return;}eprintln!("[DIRECT GPU] {} hardware visibility samples, {} raw material/patch fallbacks; {} fixture dispatches, {} integrated receivers, {} receiver fallbacks",self.rays.load(Ordering::Relaxed),self.special.load(Ordering::Relaxed),self.fixture_dispatches.load(Ordering::Relaxed),self.fixture_receivers.load(Ordering::Relaxed),self.fixture_fallbacks.load(Ordering::Relaxed));}
}

/// Integrate the entire fixture on the GPU. Read back two scalar irradiance
/// values per receiver, not a ray list. Only special intersections replay CPU.
pub(super) fn fixtures(gpu:&GpuTrace, light:&super::scene::DynamicLight, shape:Option<&super::scene::LampShape>,
    aa:u8,samples:&[super::StaticAoTexelSample],cancel:&AtomicBool,
    fallback:impl Fn(super::StaticAoTexelSample,Vec3)->f32+Sync)->Vec<(f32,f32)> {
    use super::super::lightmap_local as local;
    use super::scene::DynamicLightFalloff;
    use rayon::prelude::*;
    let normal=Vec3::from_array(light.emitter_normal).normalize_or_zero();
    let mut params=vec![normal.extend(if light.emitter_two_sided {1.0}else{0.0}).to_array(),[0.0;4],[0.0;4],[0.0,aa as f32,if local::gpu_promoted(light){light.color.into_iter().fold(0.0f32,f32::max)}else{-1.0},0.0]];
    let mut push_piece=|l:&super::scene::DynamicLight| {params.push(Vec3::from_array(l.position).extend(l.radius).to_array());params.push([l.intensity,l.extra_distance,if l.falloff==DynamicLightFalloff::InverseSquare {1.0}else{0.0},0.0]);};
    if let Some(q)=local::bake_quad(light,shape){
        push_piece(light);
        let (nx,ny)=local::quad_bake_grid(Vec3::from_array(q.axis_x).length(),q.half_y);
        params[1]=Vec3::from_array(q.center).extend(q.half_y).to_array();params[2]=Vec3::from_array(q.axis_x).extend(nx as f32).to_array();params[3][0]=ny as f32;params[3][3]=local::quad_radius(light,q);
    } else {
        let pieces=shape.filter(|_|light.falloff==DynamicLightFalloff::InverseSquare).map_or(&[][..],|s|s.pieces.as_slice());
        if pieces.is_empty(){push_piece(light);}else{for piece in pieces {push_piece(&local::piece_light(light,piece));}}
    }
    let cpu=|s:super::StaticAoTexelSample|{let (a,b)=local::fixture_irradiance(light,shape,Vec3::from_array(s.position),Vec3::from_array(s.normal),aa,|target|fallback(s,target));let w=local::gpu_cutoff_weight(light,a);(a*w,b*w)};
    let mut result=Vec::with_capacity(samples.len());
    for chunk in samples.chunks(FIXTURE_BATCH){
        if cancel.load(Ordering::Relaxed)||gpu.failed.load(Ordering::Relaxed){result.extend(std::iter::repeat_n((0.0,0.0),chunk.len()));continue;}
        let points:Vec<Ray>=chunk.iter().map(|s|[Vec3::from_array(s.position).extend(0.0).to_array(),Vec3::from_array(s.normal).extend(0.0).to_array()]).collect();
        match gpu.dispatch_fixtures(&points,&params){
            Ok(values)=>{gpu.fixture_fallbacks.fetch_add(values.iter().filter(|v|v[3]>0.5).count() as u64,Ordering::Relaxed);
                let resolved:Vec<_>=chunk.par_iter().zip(&values).map(|(&s,v)|if cancel.load(Ordering::Relaxed){(0.0,0.0)}else if v[3]>0.5 {cpu(s)}else{(v[0],v[1])}).collect();result.extend(resolved);}
            Err(e)=>{eprintln!("[DIRECT GPU] fixture integration failed: {e}");gpu.failed.store(true,Ordering::Relaxed);result.extend(std::iter::repeat_n((0.0,0.0),chunk.len()));}
        }
    }
    result
}

/// Direct path estimator, integrated on GPU rather than returning raw ray hits.
pub(super) fn path_fixtures(gpu:&GpuTrace,light:&super::scene::DynamicLight,shape:Option<&super::scene::LampShape>,aa:u8,samples:&[super::StaticAoTexelSample],cancel:&AtomicBool,fallback:impl Fn(super::StaticAoTexelSample,Vec3)->f32+Sync)->Vec<(f32,f32)> {
    path_traced_direct::fixtures(gpu,light,shape,aa,samples,cancel,fallback)
}

/// Group center samples from multiple fixtures without changing the estimator.
pub(super) fn path_fixture_group(gpu:&GpuTrace,jobs:&[(&super::scene::DynamicLight,Option<&super::scene::LampShape>,&[super::StaticAoTexelSample])],aa:u8,cancel:&AtomicBool,
    fallback:impl Fn(super::StaticAoTexelSample,Vec3)->f32+Sync)->Vec<Vec<(f32,f32)>> {
    path_traced_direct::fixtures_many(gpu,jobs,aa,cancel,fallback)
}
