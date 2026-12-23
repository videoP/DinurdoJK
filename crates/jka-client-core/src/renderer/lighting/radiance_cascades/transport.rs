//! Static, sparse diffuse transport operator for Cached Relighting.
//! A node is a triangle-space surface patch. A row aggregates RGB transfer to
//! unique destination patches, a low-frequency sky visibility histogram, and
//! static emissive transfer. No individual ray paths or hit positions on disk.
use super::{cached_world::hash_bytes, static_scene::StaticScene};
use crate::renderer::{GpuVertex, lighting::cache_compat};
use bytemuck::{Pod, Zeroable};
use std::{io::{self, Read, Write}, path::{Path, PathBuf}, sync::mpsc::{self, Receiver}};
use wgpu::util::DeviceExt;

fn row_words(rays:u32)->usize {(9+rays as usize)*4}
pub(super) const MAX_NODES:u32=131_072;
const MAGIC:&[u8;8]=b"DJKTRN01";
const NONE:u32=u32::MAX;

fn version()->u64 {
    static V:std::sync::OnceLock<u64>=std::sync::OnceLock::new();
    *V.get_or_init(||cache_compat::fingerprint(&[
        b"triangle-patch-transfer-v2",include_bytes!("transport.rs"),include_bytes!("transport.wgsl"),
        include_bytes!("static_scene.rs"),include_bytes!("trace.wgsl"),include_bytes!("core_lib.wgsl"),
        include_bytes!("../../../rt_core.wgsl"),include_bytes!(concat!(env!("OUT_DIR"), "/djk_slang/lighting/rc_trace_bake_cached_generated.slang")),
    ]))
}
fn invalid(s:&str)->io::Error{io::Error::new(io::ErrorKind::InvalidData,s)}
fn legacy_name(s:&str)->bool{s.split_once('-').is_some_and(|(a,b)|cache_compat::hex16(a)&&cache_compat::hex16(b))}
fn validate(words:&[u32],nodes:u32,rays:u32)->io::Result<()> {
    let row_words=row_words(rays);
    if words.len()!=nodes as usize*row_words{return Err(invalid("transport extent"));}
    for row in words.chunks_exact(row_words) {
        // Header w: link count, and usable ray count in bits 16+.
        let count=(row[3]&0xffff) as usize;let usable=row[3]>>16;
        if count>rays as usize || usable>rays || (usable==0&&count!=0) || row[..3].iter().any(|&v|!f32::from_bits(v).is_finite()||f32::from_bits(v)<0.0){return Err(invalid("transport row"));}
        if row[4..36].iter().any(|&n|n>rays) || row[4..36].iter().sum::<u32>()>rays{return Err(invalid("transport sky weights"));}
        let mut sum=[0.0f32;3];
        for link in row[36..36+count*4].chunks_exact(4) {
            if link[0]>=nodes{return Err(invalid("transport destination"));}
            for c in 0..3 {let w=f32::from_bits(link[c+1]);if !w.is_finite()||w<0.0||w>1.0{return Err(invalid("transport weight"));}sum[c]+=w;}
        }
        if sum.iter().any(|&v|v>1.001){return Err(invalid("transport energy"));}
    }
    Ok(())
}
fn load(path:&Path,key:u64,nodes:u32,rays:u32)->io::Result<Vec<u32>> {
    if let Some(dir)=path.parent(){cache_compat::prune_versions(dir,"trn",version(),legacy_name);}
    let file=std::fs::File::open(path)?;
    let result=(||{
        let mut file=io::BufReader::new(file);let mut header=[0u8;20];file.read_exact(&mut header)?;
        if &header[..8]!=MAGIC||u64::from_le_bytes(header[8..16].try_into().unwrap())!=key||u32::from_le_bytes(header[16..20].try_into().unwrap())!=nodes{return Err(invalid("transport key/version"));}
        let mut r=flate2::read::DeflateDecoder::new(file);
        let mut words=vec![0u32;nodes as usize*row_words(rays)];
        r.read_exact(bytemuck::cast_slice_mut(&mut words))?;
        let mut sum=[0u8;8];r.read_exact(&mut sum)?;
        if u64::from_le_bytes(sum)!=hash_bytes(0xcbf29ce484222325,bytemuck::cast_slice(&words))||r.read(&mut [0])?!=0{return Err(invalid("transport checksum"));}
        validate(&words,nodes,rays)?;Ok(words)
    })();
    if let Err(e)=&result{cache_compat::remove_invalid(path,e);}
    result
}
fn save(path:&Path,key:u64,nodes:u32,rays:u32,words:&[u32])->io::Result<()> {
    validate(words,nodes,rays)?;
    if let Some(dir)=path.parent(){std::fs::create_dir_all(dir)?;}
    static NEXT:std::sync::atomic::AtomicU64=std::sync::atomic::AtomicU64::new(0);
    let tmp=path.with_extension(format!("trn.{}.{}.tmp",std::process::id(),NEXT.fetch_add(1,std::sync::atomic::Ordering::Relaxed)));
    let result=(||{
        let mut f=io::BufWriter::new(std::fs::OpenOptions::new().write(true).create_new(true).open(&tmp)?);
        f.write_all(MAGIC)?;f.write_all(&key.to_le_bytes())?;f.write_all(&nodes.to_le_bytes())?;
        let mut w=flate2::write::DeflateEncoder::new(f,flate2::Compression::fast());
        let bytes=bytemuck::cast_slice(words);w.write_all(bytes)?;w.write_all(&hash_bytes(0xcbf29ce484222325,bytes).to_le_bytes())?;
        let mut f=w.finish()?;f.flush()?;f.get_ref().sync_all()?;drop(f);
        std::fs::rename(&tmp,path)
    })();
    if result.is_err(){let _=std::fs::remove_file(&tmp);}result
}

/// Deterministic subdivision independent of receiver texel density, camera,
/// time of day, lamp settings, sample target and bounce count.
pub(super) fn layout(scene:&StaticScene,vertices:&[GpuVertex],max_nodes:u32,requested_spacing:u32)->Result<(Vec<[u32;4]>,u32,f32),String>{
    use glam::Vec3;
    let tris=&scene.transport_triangles;
    let valid=|t:&[u32;4]| t[3]!=NONE && t[..3].iter().all(|&i|(i as usize)<vertices.len());
    let edges:Vec<f32>=tris.iter().map(|t| {
        if !valid(t){return 0.0;}
        let p=[0,1,2].map(|i|Vec3::from_array(vertices[t[i] as usize].position));
        if !p.iter().all(|p|p.is_finite())||(p[1]-p[0]).cross(p[2]-p[0]).length_squared()<1e-12{return 0.0;}
        p[0].distance(p[1]).max(p[1].distance(p[2])).max(p[2].distance(p[0]))
    }).collect();
    let mut spacing=requested_spacing as f32;
    let subdiv=|edge:f32,spacing:f32|if edge>0.0{(edge/spacing).ceil().clamp(1.0,32.0) as u32}else{0};
    let min_nodes=edges.iter().filter(|&&e|e>0.0).count();
    if min_nodes==0||min_nodes>max_nodes as usize{return Err("static transport triangle count exceeds bounded graph capacity".into());}
    loop {
        let count: u64=edges.iter().map(|&e|u64::from(subdiv(e,spacing)).pow(2)).sum();
        if count<=u64::from(max_nodes){break;}
        spacing*=1.5;
        if spacing>1.0e7{return Err("static transport layout exceeds graph capacity".into());}
    }
    let mut meta=vec![[0u32;4];1+tris.len()];let mut nodes=0u32;
    for (tri,(t,&edge)) in tris.iter().zip(&edges).enumerate(){
        let n=subdiv(edge,spacing);if n==0{continue;}
        meta[1+tri]=[nodes,n,0,0];
        let p=[0,1,2].map(|i|Vec3::from_array(vertices[t[i] as usize].position));
        let normal=[0,1,2].map(|i|Vec3::from_array(vertices[t[i] as usize].normal));
        let geometric=(p[1]-p[0]).cross(p[2]-p[0]).normalize_or_zero();
        for i in 0..n {for j in 0..n-i {
            for k in 0..if i+j<n-1{2}else{1} {
                let offset=(k+1) as f32/3.0;let u=(i as f32+offset)/n as f32;let v=(j as f32+offset)/n as f32;
                let pos=p[0]*(1.0-u-v)+p[1]*u+p[2]*v;
                let mut norm=(normal[0]*(1.0-u-v)+normal[1]*u+normal[2]*v).normalize_or_zero();
                if !norm.is_finite()||norm.length_squared()<0.5{norm=geometric;}
                meta.push([pos.x.to_bits(),pos.y.to_bits(),pos.z.to_bits(),tri as u32]);
                meta.push([norm.x.to_bits(),norm.y.to_bits(),norm.z.to_bits(),0]);
                nodes+=1;
            }
        }}
    }
    meta[0]=[tris.len() as u32,nodes,0,0];Ok((meta,nodes,spacing))
}

#[repr(C)]
#[derive(Clone,Copy,Pod,Zeroable)]
struct Params{counts:[u32;4],page:[u32;4],settings:[f32;4],packed:[u32;4],borders:[u32;4]}
struct Pipelines{build:wgpu::ComputePipeline,inject:wgpu::ComputePipeline,propagate:wgpu::ComputePipeline}
struct Pending{buffer:wgpu::Buffer,signal:Receiver<Result<(),String>>}
enum GraphState{Initial,Loading(Receiver<io::Result<Vec<u32>>>),Building(u32),Ready}
#[derive(Clone,Copy)]
enum Solve{Inject(u32),Propagate{iteration:u32,next:u32},Ready(u32)}
struct GpuGraph {meta:wgpu::Buffer,edges:wgpu::Buffer,work:wgpu::Buffer}
pub(super) struct Transport {
    pub(super) key:u64,
    bench_run:u64,
    path:PathBuf,nodes:u32,rays:u32,lamp_samples:u32,layout:Option<Vec<[u32;4]>>,gpu:Option<GpuGraph>,
    state:GraphState,pending:Option<Pending>,pipelines:Option<Pipelines>,inputs:Option<[u32;21]>,solve:Solve,
}
impl Transport {
    pub(super) fn invalidate_lighting(&mut self){self.inputs=None;self.solve=Solve::Inject(0);}
    pub(super) fn new(device:&wgpu::Device,scene:&StaticScene,vertices:&[GpuVertex],directory:&Path,map_hash:u64,quality:[u32;3],bench_run:u64)->Result<Self,String>{
        let [rays,requested_spacing,lamp_samples]=quality;
        let row_bytes=row_words(rays) as u64*4;
        let limits=device.limits();let binding=u64::from(limits.max_storage_buffer_binding_size).min(limits.max_buffer_size);
        let max_nodes=MAX_NODES.min((binding/row_bytes) as u32);
        let (mut meta,nodes,spacing)=layout(scene,vertices,max_nodes,requested_spacing)?;
        meta[0][2]=9+rays; meta[0][3]=rays;
        if meta.len() as u64*16>binding{return Err("static transport metadata exceeds GPU storage limit".into());}
        let key=hash_bytes(scene.content_hash,bytemuck::cast_slice(&meta));
        let path=directory.join("world-gi").join("transport").join(format!("v{:016x}-{map_hash:016x}-{key:016x}.trn",version()));
        let run=bench_run;
        crate::renderer::light_bench::gi_note(run,||format!("transport_nodes={nodes} spacing={spacing:.1} transport_rays={rays} graph_edge_bytes={} graph_metadata_bytes={} graph_work_bytes={}",u64::from(nodes)*row_bytes,meta.len()*16,u64::from(nodes)*80));
        rverbose!(1, "[WorldGI] static transport: {nodes} patches, spacing {spacing:.0} units (requested {requested_spacing}), {rays} rays/patch, {:.1} MiB transfer capacity",u64::from(nodes) as f64*row_bytes as f64/1048576.0);
        Ok(Self{key,bench_run,path,nodes,rays,lamp_samples,layout:Some(meta),gpu:None,state:GraphState::Initial,pending:None,pipelines:None,inputs:None,solve:Solve::Inject(0)})
    }
    fn allocate(&mut self,device:&wgpu::Device){
        if self.gpu.is_some(){return;}
        let layout=self.layout.take().expect("transport layout before allocation");
        let meta=device.create_buffer_init(&wgpu::util::BufferInitDescriptor{label:Some("Cached GI surface patches"),contents:bytemuck::cast_slice(&layout),usage:wgpu::BufferUsages::STORAGE});
        let buffer=|label:&str,size,usage|device.create_buffer(&wgpu::BufferDescriptor{label:Some(label),size,usage,mapped_at_creation:false});
        let edges=buffer("Cached GI sparse transfer",u64::from(self.nodes)*row_words(self.rays) as u64*4,wgpu::BufferUsages::STORAGE|wgpu::BufferUsages::COPY_SRC|wgpu::BufferUsages::COPY_DST);
        let work=buffer("Cached GI patch injection and ping-pong",u64::from(self.nodes)*80,wgpu::BufferUsages::STORAGE);
        self.gpu=Some(GpuGraph{meta,edges,work});
    }
    pub(super) fn bindings(&self)->(&wgpu::Buffer,&wgpu::Buffer,u32){
        let slot=match self.solve{Solve::Ready(slot)=>slot,_=>0};let gpu=self.gpu.as_ref().expect("transport bindings after solve");(&gpu.meta,&gpu.work,slot)
    }
    pub(super) fn progress(&self)->Option<(u32,&'static str)>{
        match &self.state{
            GraphState::Initial|GraphState::Loading(_)=>Some((0,"WORLD GI: TRANSPORT CACHE")),
            GraphState::Building(next)=>Some(((u64::from(*next)*1000/u64::from(self.nodes)) as u32,"WORLD GI: BUILDING TRANSPORT")),
            GraphState::Ready=>match self.solve{Solve::Inject(n)=>Some(((u64::from(n)*1000/u64::from(self.nodes)) as u32,"WORLD GI: INJECTING LIGHT")),Solve::Propagate{next,..}=>Some(((u64::from(next)*1000/u64::from(self.nodes)) as u32,"WORLD GI: PROPAGATING")),Solve::Ready(_)=>None},
        }
    }
    /// Start reading the cached graph from disk; called as soon as a bake is
    /// known to be needed so the read overlaps bake setup. Idempotent.
    pub(super) fn start_load(&mut self){
        if !matches!(self.state,GraphState::Initial){return;}
        let (path,key,nodes,rays)=(self.path.clone(),self.key,self.nodes,self.rays);let(tx,rx)=mpsc::channel();
        std::thread::spawn(move||{let _=tx.send(load(&path,key,nodes,rays));});self.state=GraphState::Loading(rx);
    }
    fn poll_save(&mut self){
        let Some(p)=self.pending.take()else{return};
        match p.signal.try_recv(){
            Ok(Ok(()))=>{
                let result=p.buffer.slice(..).get_mapped_range().map(|mapped|{let mut words=vec![0u32;self.nodes as usize*row_words(self.rays)];bytemuck::cast_slice_mut(&mut words).copy_from_slice(&mapped);words});
                p.buffer.unmap();
                if let Ok(words)=result{let(path,key,nodes,rays)=(self.path.clone(),self.key,self.nodes,self.rays);std::thread::spawn(move||match save(&path,key,nodes,rays,&words){Ok(())=>rverbose!(1, "[WorldGI] transport cache saved: {}",path.display()),Err(e)=>eprintln!("[WorldGI] transport save failed: {e}")});}
            },
            Err(mpsc::TryRecvError::Empty)=>self.pending=Some(p),
            _=>eprintln!("[WorldGI] transport cache readback failed"),
        }
    }
    #[allow(clippy::too_many_arguments)]
    pub(super) fn record(&mut self,device:&wgpu::Device,queue:&wgpu::Queue,encoder:&mut wgpu::CommandEncoder,
        inputs:[u32;21],bounces:u32,budget:u32,segment_cost:u32,normal_bias:f32,distance:f32,
        scene_group:&dyn Fn(&wgpu::ComputePipeline,&[u32])->wgpu::BindGroup,pages:&wgpu::Buffer,direct:&wgpu::TextureView)->Result<bool,String>{
        self.poll_save();
        self.allocate(device);
        let gpu=self.gpu.as_ref().expect("allocated transport graph");
        let run=self.bench_run;
        if self.inputs!=Some(inputs){self.inputs=Some(inputs);self.solve=Solve::Inject(0);}
        if matches!(self.state,GraphState::Initial){self.start_load();return Ok(false);}
        if let GraphState::Loading(rx)=&self.state{
            match rx.try_recv(){
                Ok(Ok(words))=>{queue.write_buffer(&gpu.edges,0,bytemuck::cast_slice(&words));rverbose!(1, "[WorldGI] static transport cache hit: {}",self.path.display());crate::renderer::light_bench::gi_note(run,||"transport_cache=hit".into());self.state=GraphState::Ready;},
                Err(mpsc::TryRecvError::Empty)=>return Ok(false),
                Ok(Err(e))=>{rverbose!(1,"[WorldGI] transport cache miss: {e}");crate::renderer::light_bench::gi_note(run,||format!("transport_cache=miss ({e})"));self.state=GraphState::Building(0);},
                Err(_)=>self.state=GraphState::Building(0),
            }
        }
        if matches!(self.state,GraphState::Ready)&&matches!(self.solve,Solve::Ready(_)){return Ok(true);}
        if budget==0{return Ok(false);}
        if self.pipelines.is_none(){
            let module=super::trace::bake_module(device)?;
            self.pipelines=Some(Pipelines{build:super::pipeline(device,&module,"transport_build"),inject:super::pipeline(device,&module,"transport_inject"),propagate:super::pipeline(device,&module,"transport_propagate")});
        }
        let pipelines=self.pipelines.as_ref().unwrap();
        let (pipeline,start,cost,iteration,bindings,scene_bindings)=match self.state{
            GraphState::Building(n)=>(&pipelines.build,n,self.rays,0,&[0,11,13][..],&[0,3,4,5,6,7,8,9,10,11][..]),
            GraphState::Ready=>match self.solve{
                Solve::Inject(n)=>(&pipelines.inject,n,segment_cost.saturating_mul((self.lamp_samples*4).min(64)).max(1),0,&[0,5,11,13,14,16][..],&[0,3,4,5,6,7,8,9,10,11,12,13][..]),
                Solve::Propagate{iteration,next}=>(&pipelines.propagate,next,1,iteration,&[0,11,13,14][..],&[][..]),
                Solve::Ready(_)=>return Ok(true),
            },
            _=>return Ok(false),
        };
        // Spend the frame allowance on multiple bounded dispatches of this
        // stage, rather than silently discarding it after the first 8192 nodes.
        let total=(self.nodes-start).min((budget/cost).clamp(1,8192*32));
        let scene=scene_group(pipeline,scene_bindings);
        let stage=match self.state{GraphState::Building(_)=>"WORLD GI: BUILDING TRANSPORT",_=>match self.solve{Solve::Inject(_)=>"WORLD GI: INJECTING LIGHT",_=>"WORLD GI: PROPAGATING"}};
        crate::renderer::light_bench::gi_work(run,stage,u64::from(total.div_ceil(8192)),u64::from(total),0,0);
        let end=start+total;
        let mut cursor=start;
        while cursor<end {
        let start=cursor;
        let count=(end-start).min(8192);
        let params=Params{counts:[self.nodes,start,count,iteration],page:[0;4],settings:[normal_bias,distance,0.0,0.0],packed:[0;4],borders:[u32::from(inputs[0]&super::trace::EMISSION!=0),self.lamp_samples,0,0]};
        let uniform=device.create_buffer_init(&wgpu::util::BufferInitDescriptor{label:Some("Cached GI transport dispatch"),contents:bytemuck::bytes_of(&params),usage:wgpu::BufferUsages::UNIFORM});
        let entries:Vec<_>=bindings.iter().map(|&binding|wgpu::BindGroupEntry{binding,resource:match binding{0=>uniform.as_entire_binding(),5=>pages.as_entire_binding(),11=>gpu.meta.as_entire_binding(),13=>gpu.edges.as_entire_binding(),16=>wgpu::BindingResource::TextureView(direct),_=>gpu.work.as_entire_binding()}}).collect();
        let group=device.create_bind_group(&wgpu::BindGroupDescriptor{label:Some("Cached GI transport buffers"),layout:&pipeline.get_bind_group_layout(1),entries:&entries});
        {let mut pass=encoder.begin_compute_pass(&wgpu::ComputePassDescriptor{label:Some("Cached GI transport"),timestamp_writes:None});pass.set_pipeline(pipeline);pass.set_bind_group(0,&scene,&[]);pass.set_bind_group(1,&group,&[]);pass.dispatch_workgroups(count.div_ceil(64),1,1);}
        cursor+=count;
        }
        let next=end;
        if matches!(self.state,GraphState::Building(_)){
            if next<self.nodes{self.state=GraphState::Building(next);}else{
                let buffer=device.create_buffer(&wgpu::BufferDescriptor{label:Some("GI transport cache readback"),size:gpu.edges.size(),usage:wgpu::BufferUsages::COPY_DST|wgpu::BufferUsages::MAP_READ,mapped_at_creation:false});
                encoder.copy_buffer_to_buffer(&gpu.edges,0,&buffer,0,gpu.edges.size());
                crate::renderer::light_bench::gi_work(run,stage,0,0,1,gpu.edges.size());
                let(tx,signal)=mpsc::channel();encoder.map_buffer_on_submit(&buffer,wgpu::MapMode::Read,..,move|r|{let _=tx.send(r.map_err(|e|e.to_string()));});
                self.pending=Some(Pending{buffer,signal});self.state=GraphState::Ready;
                rverbose!(1,"[WorldGI] static transport graph built; injecting current sources");
            }
        }else{
            self.solve=match self.solve{
                Solve::Inject(_)=>if next<self.nodes{Solve::Inject(next)}else if bounces<=1{Solve::Ready(2)}else{Solve::Propagate{iteration:0,next:0}},
                Solve::Propagate{iteration,..}=>if next<self.nodes{Solve::Propagate{iteration,next}}else if iteration+1>=bounces-1{Solve::Ready(3-(iteration&1))}else{Solve::Propagate{iteration:iteration+1,next:0}},
                other=>other,
            };
        }
        // The following frame consumes the completed solution, after all
        // injection/propagation writes have been submitted in queue order.
        Ok(false)
    }
}
