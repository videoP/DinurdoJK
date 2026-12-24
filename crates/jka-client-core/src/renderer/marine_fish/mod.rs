//! Authored reef fish and Tidewater's generated open-water life, with persistent BSP water habitats.
use glam::{Mat4, Quat, Vec3};
use std::sync::{Arc, mpsc};
use wgpu::util::DeviceExt;
use crate::slang_runtime::Stage;
use crate::ocean::{OCEAN_UNITS_PER_METER as U, OceanSurface, upstream_coast::Source};
use population::{DRIFT, Habitat, HabitatKey, MAX_FISH, Population};

// Models below this index are Tidewater's procedural ones (meshes.bin); the rest are the authored reef fish.
const AUTHORED: usize = 21;
const PROCEDURAL_KINDS: usize = AUTHORED * 4;
const KINDS: usize = PROCEDURAL_KINDS + authored::FISH * authored::LODS;
const TAU: f32 = std::f32::consts::TAU;
// The steering weights and max_speed are upstream's; schools now follow set paths and do not use them.
#[allow(dead_code)]
#[derive(Clone, Copy)]
struct Species {
    name: &'static str, model: usize, mode: &'static str,
    length: [f32;2], band: [f32;2], depth: [f32;2], freq: [f32;2],
    cruise: f32, max_speed: f32, burst: f32, accel: f32, sep: f32, nbr: f32,
    w_sep: f32, w_ali: f32, w_coh: f32, w_goal: f32, flee: f32, home_radius: f32,
    amp: f32, ceiling: f32, min_depth: f32,
}
mod authored;
pub mod models;
mod population;
pub mod species;
use species::SPECIES;
/// Asks for a visible fish to leave its school for a lure. While the claim is listed the fish stays out of
/// its school, as the fishing code draws it instead.
#[derive(Clone, Debug)]
pub struct FishClaim {
    pub id: u64,
    /// Names in `species.rs` that suit the biting fish; empty if none do.
    pub names: &'static [&'static str],
    /// The lure, in render units.
    pub point: [f32; 3],
    /// Furthest a fish may come from and the length wanted, in metres.
    pub reach: f32,
    pub length: f32,
}
/// The fish picked for a claim: render units, and its length in metres.
#[derive(Clone, Copy, Debug)]
pub struct FishPick { pub id: u64, pub point: [f32; 3], pub velocity: [f32; 3], pub length: f32 }
/// What the schools react to this frame.
pub(super) struct Life<'a> {
    /// The server's `sv_serverid`; None while unknown.
    pub seed: Option<u32>,
    /// Presented server time in seconds.
    pub time: f64,
    /// Players the fish flee from.
    pub scare: &'a [Vec3],
    pub claims: &'a [FishClaim],
}
#[repr(C)]
#[derive(Clone,Copy,bytemuck::Pod,bytemuck::Zeroable)]
struct Instance { pos:[f32;4], q:[f32;4], swim:[f32;4], fade:[f32;4] }
#[repr(C)]
#[derive(Clone,Copy,bytemuck::Pod,bytemuck::Zeroable)]
struct Frame { vp:[[f32;4];4], eye:[f32;4], sun:[f32;4], light:[f32;4] }
struct Mesh { vertex:wgpu::Buffer,index:wgpu::Buffer,count:u32 }
struct Gpu { meshes:Vec<Mesh>, instances:wgpu::Buffer, frame:wgpu::Buffer, bind:wgpu::BindGroup,
    pipeline:wgpu::RenderPipeline, wire:Option<wgpu::RenderPipeline>, layout:wgpu::PipelineLayout, vertex:wgpu::ShaderModule, capacity:usize, key:(wgpu::TextureFormat,u32) }
impl Gpu {
    fn new(device:&wgpu::Device, format:wgpu::TextureFormat, samples:u32, capacity:usize)->Self {
        let bytes=include_bytes!("meshes.bin");
        assert_eq!(&bytes[..4],b"TWF1");
        let mut at=4;
        let read=|at:&mut usize|{let n=u32::from_le_bytes(bytes[*at..*at+4].try_into().unwrap());*at+=4;n};
        assert_eq!(read(&mut at) as usize,PROCEDURAL_KINDS);
        let mut meshes=Vec::with_capacity(PROCEDURAL_KINDS);
        for _ in 0..PROCEDURAL_KINDS {
            let nv=read(&mut at) as usize; let ni=read(&mut at);
            let end=at+nv*40;
            let vertex=device.create_buffer_init(&wgpu::util::BufferInitDescriptor{label:Some("Tidewater fish mesh"),contents:&bytes[at..end],usage:wgpu::BufferUsages::VERTEX});
            at=end; let end=at+ni as usize*4;
            let index=device.create_buffer_init(&wgpu::util::BufferInitDescriptor{label:Some("Tidewater fish indices"),contents:&bytes[at..end],usage:wgpu::BufferUsages::INDEX});
            at=end;meshes.push(Mesh{vertex,index,count:ni});
        }
        let buffer=|label,size,usage|device.create_buffer(&wgpu::BufferDescriptor{label:Some(label),size,usage,mapped_at_creation:false});
        let instances=buffer("Marine fish instances",(capacity*std::mem::size_of::<Instance>()) as u64,wgpu::BufferUsages::VERTEX|wgpu::BufferUsages::COPY_DST);
        let frame=buffer("Marine fish frame",std::mem::size_of::<Frame>() as u64,wgpu::BufferUsages::UNIFORM|wgpu::BufferUsages::COPY_DST);
        let layout=device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor{label:Some("Marine fish frame"),entries:&[wgpu::BindGroupLayoutEntry{binding:0,visibility:wgpu::ShaderStages::VERTEX_FRAGMENT,ty:wgpu::BindingType::Buffer{ty:wgpu::BufferBindingType::Uniform,has_dynamic_offset:false,min_binding_size:None},count:None}]});
        let bind=device.create_bind_group(&wgpu::BindGroupDescriptor{label:Some("Marine fish frame"),layout:&layout,entries:&[wgpu::BindGroupEntry{binding:0,resource:frame.as_entire_binding()}]});
        let pl=device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor{label:Some("Marine fish"),bind_group_layouts:&[Some(&layout)],immediate_size:0});
        let vertex=Self::shader(device,"vs",Stage::Vertex);
        let pipeline=Self::pipeline(device,&pl,&vertex,format,samples,false);
        Self{meshes,instances,frame,bind,pipeline,wire:None,layout:pl,vertex,capacity,key:(format,samples)}
    }
    fn shader(device:&wgpu::Device,entry:&str,stage:Stage)->wgpu::ShaderModule {
        super::compile_host_slang(device,include_str!("fish.slang"),entry,stage)
            .unwrap_or_else(|error| panic!("fish shader {entry}: {error}"))
    }
    fn pipeline(device:&wgpu::Device,layout:&wgpu::PipelineLayout,vertex:&wgpu::ShaderModule,format:wgpu::TextureFormat,samples:u32,wire:bool)->wgpu::RenderPipeline {
        const V:[wgpu::VertexAttribute;3]=wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x4];
        const I:[wgpu::VertexAttribute;4]=wgpu::vertex_attr_array![3=>Float32x4,4=>Float32x4,5=>Float32x4,6=>Float32x4];
        let entry=if wire {"fs_wire"} else {"fs"};
        let fragment=Self::shader(device,entry,Stage::Fragment);
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor{label:Some("Tidewater procedural fish"),layout:Some(layout),vertex:wgpu::VertexState{module:vertex,entry_point:Some("vs"),compilation_options:Default::default(),buffers:&[Some(wgpu::VertexBufferLayout{array_stride:40,step_mode:wgpu::VertexStepMode::Vertex,attributes:&V}),Some(wgpu::VertexBufferLayout{array_stride:64,step_mode:wgpu::VertexStepMode::Instance,attributes:&I})]},fragment:Some(wgpu::FragmentState{module:&fragment,entry_point:Some(entry),compilation_options:Default::default(),targets:&[Some(format.into())]}),primitive:wgpu::PrimitiveState{cull_mode:None,polygon_mode:if wire {wgpu::PolygonMode::Line}else{wgpu::PolygonMode::Fill},..Default::default()},depth_stencil:Some(wgpu::DepthStencilState{format:super::depth_format(),depth_write_enabled:Some(!wire),depth_compare:Some(if wire {wgpu::CompareFunction::Always} else {super::camera_depth_compare()}),stencil:Default::default(),bias:Default::default()}),multisample:wgpu::MultisampleState{count:samples,..Default::default()},multiview_mask:None,cache:crate::pipeline_cache::get().as_ref()})
    }
    fn ensure_wire(&mut self, device:&wgpu::Device) {
        if self.wire.is_none() && device.features().contains(wgpu::Features::POLYGON_MODE_LINE) {
            self.wire=Some(Self::pipeline(device,&self.layout,&self.vertex,self.key.0,self.key.1,true));
        }
    }
}
#[derive(Default)]
pub(super) struct MarineFish {
    source:Option<Arc<Source>>, pending:Option<(Arc<Source>,usize,mpsc::Receiver<Result<Vec<Population>,String>>)>,
    populations:Vec<Population>, failed:Vec<usize>,
    gpu:Option<Gpu>, draws:Vec<(usize,u32,u32)>, upload:Vec<Instance>,
    wire_enabled:bool, authored:Reef, seed:u32, frame:u32,
    /// Fish out of their schools: claim, population, fish.
    taken:Vec<(u64,usize,usize)>, answered:Vec<u64>, picks:Vec<FishPick>,
}
/// The authored fish, read once on a worker when fish are first shown. Without the pack they are not drawn.
#[derive(Default)]
enum Reef { #[default] Idle, Loading(mpsc::Receiver<Result<authored::Files,String>>), Ready(Box<authored::Authored>), Missing }
impl MarineFish {
    pub(super) fn clear(&mut self) {
        self.source=None; self.pending=None; self.populations.clear(); self.failed.clear(); self.taken.clear(); self.pause();
    }
    pub(super) fn pause(&mut self) { self.draws.clear(); }
    pub(super) fn take_picks(&mut self)->Vec<FishPick> { std::mem::take(&mut self.picks) }
    /// Sends the nearest suitable fish to each new lure and returns those whose claim has ended.
    fn answer(&mut self,claims:&[FishClaim],density:f32,time:f64) {
        self.answered.retain(|id|claims.iter().any(|c|c.id==*id));
        self.taken.retain(|t|claims.iter().any(|c|c.id==t.0));
        for claim in claims {
            if self.answered.contains(&claim.id) {continue;}
            self.answered.push(claim.id);
            if let Some((population,fish,pick))=self.pick(claim,density,time) {
                self.taken.push((claim.id,population,fish));self.picks.push(pick);
            }
        }
    }
    fn pick(&self,claim:&FishClaim,density:f32,time:f64)->Option<(usize,usize,FishPick)> {
        let lure=Vec3::from_array(claim.point);
        let mut best:Option<(f32,(usize,usize,FishPick))>=None;
        for (pi,p) in self.populations.iter().enumerate() {
            let plane=p.habitat.key.plane;
            if !p.near(lure)||lure.y>plane+U||lure.y<plane-80.0*U {continue;}
            for (gi,g) in p.groups[..p.enabled_groups(density)].iter().enumerate() {
                let sp=SPECIES[g.sp];
                if !claim.names.contains(&sp.name)||(sp.model>=AUTHORED&&!matches!(self.authored,Reef::Ready(_))) {continue;}
                let s=p.clock(gi,time);
                let away=g.home+p.centre(g,s)-lure;
                if away.x.hypot(away.z)>(claim.reach+DRIFT)*U+g.spread*1.5 {continue;}
                for i in g.first..g.end {
                    if self.taken.iter().any(|t|(t.1,t.2)==(pi,i)) {continue;}
                    let mut f=p.fish[i];
                    // A flight is only kept up to date while its school is near the camera.
                    if g.seen!=self.frame {f.drift=Vec3::ZERO;f.rush=Vec3::ZERO;}
                    let base=p.at(g,&f,s);let point=p.displaced(gi,&f,base);
                    let distance=point.distance(lure);
                    if distance>claim.reach*U {continue;}
                    let score=distance*(1.0+0.5*(f.length/claim.length.max(0.01)).ln().abs());
                    if best.as_ref().is_some_and(|b|b.0<=score)||!p.open_to(point,lure,sp,f.length) {continue;}
                    let velocity=(p.at(g,&f,s+0.1)-base)*10.0+f.rush;
                    best=Some((score,(pi,i,FishPick{id:claim.id,point:point.to_array(),velocity:velocity.to_array(),length:f.length})));
                }
            }
        }
        best.map(|b|b.1)
    }
    #[allow(clippy::too_many_arguments)]
    pub(super) fn prepare(&mut self, device:&wgpu::Device, queue:&wgpu::Queue, source:Option<&Arc<Source>>, surfaces:&[OceanSurface], eye:Vec3, vp:Mat4, height:u32, dt:f32, sun:crate::scene::DirectionalSun, format:wgpu::TextureFormat,samples:u32,wire:bool,density:f32,life:Life<'_>,assets:(&std::path::Path,Option<&std::path::Path>)) {
        self.draws.clear();self.wire_enabled=wire;
        let Some(source)=source else{self.clear();return};
        if life.seed.is_some_and(|seed|seed!=self.seed) {self.clear();self.seed=life.seed.unwrap_or(0);}
        let same=self.source.as_ref().is_some_and(|s|Arc::ptr_eq(s,source));
        if !same {self.clear();self.source=Some(Arc::clone(source));}
        match &self.authored {
            Reef::Idle=>self.authored=Reef::Loading(authored::load(assets.0.to_path_buf(),assets.1.map(|p|p.to_path_buf()))),
            Reef::Loading(rx)=>match rx.try_recv() {
                Ok(Ok(files))=>self.authored=Reef::Ready(Box::new(authored::Authored::new(device,queue,files))),
                Ok(Err(error))=>{eprintln!("Reef fish: {error}; not drawn");self.authored=Reef::Missing;}
                Err(mpsc::TryRecvError::Disconnected)=>{eprintln!("Reef fish: loader stopped; not drawn");self.authored=Reef::Missing;}
                Err(mpsc::TryRecvError::Empty)=>{}
            },
            Reef::Ready(_)|Reef::Missing=>{}
        }
        let completed=self.pending.as_ref().and_then(|(_,_,rx)|match rx.try_recv(){Ok(v)=>Some(v),Err(mpsc::TryRecvError::Disconnected)=>Some(Err("worker disconnected".into())),Err(mpsc::TryRecvError::Empty)=>None});
        if let Some(result)=completed {
            let (src,slot,_)=self.pending.take().unwrap();
            if Arc::ptr_eq(&src,source) {
                match result {Ok(tiles)=>{eprintln!("Marine fish habitat {slot}: {} fish at 1x, {} at 4x, {} tiles",tiles.iter().map(|p|p.enabled_count(1.0)).sum::<usize>(),tiles.iter().map(|p|p.enabled_count(4.0)).sum::<usize>(),tiles.len());self.populations.extend(tiles);},Err(e)=>{self.failed.push(slot);eprintln!("Marine fish habitat unavailable: {e}");}}
            }
        }
        // Load each authored surface once in the background, nearest first. Never discard a population
        // because another surface becomes closer, or because the camera moves.
        if self.pending.is_none() {
            let nearest=surfaces.iter().enumerate().filter_map(|(slot,s)| {
                if self.failed.contains(&slot)||self.populations.iter().any(|p|p.habitat.key.slot==slot){return None;}
                let x=eye.x.clamp(s.minimum[0],s.maximum[0]);let z=eye.z.clamp(s.minimum[1],s.maximum[1]);
                let d=Vec3::new(x-eye.x,0.0,z-eye.z).length_squared();
                Some((slot,s,d))
            }).min_by(|a,b|a.2.total_cmp(&b.2));
            if let Some((slot,s,_))=nearest {
                if let Some(key)=HabitatKey::new(slot,s) {
                    let src=Arc::clone(source);let (tx,rx)=mpsc::channel();let seed=self.seed;
                    match std::thread::Builder::new().name("marine-fish-habitat".into()).spawn(move||{
                        let result=src.marine_fish_bed(slot,key.plane,key.origin,key.size,key.cell).map(|bed|Population::tiles(Habitat{key,bed},seed));let _=tx.send(result);
                    }) {Ok(_)=>self.pending=Some((Arc::clone(source),slot,rx)),Err(e)=>{self.failed.push(slot);eprintln!("Marine fish habitat worker: {e}");}}
                }else{self.failed.push(slot);}
            }
        }
        self.answer(life.claims,density,life.time);
        self.frame=self.frame.wrapping_add(1);
        let dt=dt.clamp(0.0,0.05);
        let mut batches:[Vec<Instance>;KINDS]=std::array::from_fn(|_|Vec::new());
        let rows=vp.transpose();
        let planes=[rows.w_axis+rows.x_axis,rows.w_axis-rows.x_axis,rows.w_axis+rows.y_axis,rows.w_axis-rows.y_axis,rows.z_axis,rows.w_axis-rows.z_axis];
        let px_scale=rows.y_axis.truncate().length()*height as f32*0.5;
        for (pi,p) in self.populations.iter_mut().enumerate().filter(|(_,p)|p.near(eye)) {for gi in 0..p.enabled_groups(density) {
            let g=&p.groups[gi];let sp=SPECIES[g.sp];
            let rig=match (&self.authored,sp.model.checked_sub(AUTHORED)) {(_,None)=>None,(Reef::Ready(a),Some(i))=>Some((i,a.fish[i])),_=>continue};
            let s=p.clock(gi,life.time);
            let away=g.home+p.centre(g,s)-eye;
            if away.x.hypot(away.z)>(45.0+sp.length[1]+DRIFT)*U+g.spread*1.5 {continue;}
            let fresh=g.seen.wrapping_add(1)!=self.frame;
            p.groups[gi].seen=self.frame;
            for i in p.groups[gi].first..p.groups[gi].end {
            let (base,at)=p.advance(gi,i,s,dt,life.scare,fresh);
            if self.taken.iter().any(|t|(t.1,t.2)==(pi,i)) {p.fish[i].shown=0.0;continue;}
            p.fish[i].shown=(p.fish[i].shown+dt*0.5).min(1.0);
            let length=p.fish[i].length;
            let dist=at.distance(eye);if dist>(45.0+length)*U{continue;}
            let r=0.7*length*U;
            if planes.iter().any(|plane|plane.dot(at.extend(1.0)) < -r*plane.truncate().length()){continue;}
            let pixels=length*U*px_scale/dist.max(0.1*U);
            if pixels<1.2{continue;}
            let lod=if pixels>=320.0{0}else if pixels>=80.0{1}else if pixels>=22.0{2}else{3};
            let velocity=p.velocity(gi,i,s,base);
            let beats=p.beats(gi,i,life.time,s);
            let f=&mut p.fish[i];
            let ahead=velocity.normalize_or_zero();
            let dir=if ahead!=Vec3::ZERO{ahead}else if f.heading!=Vec3::ZERO{f.heading}else{Vec3::Z};
            // The turn per 1/30 s, smoothed over about 0.15 s.
            if f.heading!=Vec3::ZERO&&dt>0.0 {
                let turn=f.heading.cross(dir).y/(dt*30.0);
                f.bend=(f.bend+(turn-f.bend)*(1.0-(-dt*6.7).exp())).clamp(-0.3,0.3);
            }
            f.heading=dir;
            let f=*f;
            let yaw=dir.x.atan2(dir.z);let pitch=-dir.y.clamp(-1.0,1.0).asin();
            let q=Quat::from_rotation_y(yaw)*Quat::from_rotation_x(pitch);
            let phase=beats.rem_euclid(1.0) as f32*TAU;
            let mut instance=Instance{pos:[at.x,at.y,at.z,length],q:q.to_array(),swim:[phase,sp.amp,f.bend,sp.model as f32+f.seed],fade:[1.0,0.0,0.0,0.0]};
            if let Some((layer,rig))=rig {
                let clip=(beats/f64::from(authored::LOOP_SECONDS)).rem_euclid(1.0) as f32;
                instance.swim=[clip,rig.first_matrix as f32,f.bend,layer as f32];instance.fade[2]=rig.joints as f32;
            }
            let smooth=|v:f32|{let t=v.clamp(0.0,1.0);t*t*(3.0-2.0*t)};
            let kind=sp.model*4+lod;
            if dist>40.5*U || f.shown<1.0 {
                instance.fade[0]=(1.0-smooth((dist/U-40.5)/(45.0+length-40.5)))*smooth(f.shown);
                batches[kind].push(instance);
            } else if lod<3 && pixels<[320.0,80.0,22.0][lod]*1.15 {
                let threshold=[320.0,80.0,22.0][lod];
                let f=smooth((pixels-threshold)/(threshold*0.15));
                instance.fade[..2].copy_from_slice(&[f,0.0]);batches[kind].push(instance);
                instance.fade[..2].copy_from_slice(&[f,1.0]);batches[kind+1].push(instance);
            } else {batches[kind].push(instance);}
            }
        }}
        self.upload.clear();for (kind,b) in batches.iter().enumerate(){if !b.is_empty(){let start=self.upload.len() as u32;self.upload.extend_from_slice(b);self.draws.push((kind,start,self.upload.len() as u32));}}
        if self.upload.is_empty(){return;}
        if self.gpu.as_ref().is_none_or(|g|g.key!=(format,samples)){self.gpu=Some(Gpu::new(device,format,samples,MAX_FISH*2));}
        let g=self.gpu.as_mut().unwrap();
        if self.upload.len()>g.capacity {
            g.capacity=self.upload.len().next_power_of_two();
            g.instances=device.create_buffer(&wgpu::BufferDescriptor{label:Some("Marine fish instances"),size:(g.capacity*std::mem::size_of::<Instance>()) as u64,usage:wgpu::BufferUsages::VERTEX|wgpu::BufferUsages::COPY_DST,mapped_at_creation:false});
        }
        if wire {g.ensure_wire(device);}
        let dir=(-Vec3::from_array(sun.direction)).normalize_or_zero();let dir=if dir.length_squared()<0.1{Vec3::Y}else{dir};
        let light=Vec3::from_array(sun.color)*(sun.intensity/255.0).clamp(0.0,2.0)+Vec3::splat(0.06);
        queue.write_buffer(&g.instances,0,bytemuck::cast_slice(&self.upload));
        let frame=Frame{vp:vp.to_cols_array_2d(),eye:eye.extend(authored::FRAMES as f32).to_array(),sun:dir.extend(0.0).to_array(),light:light.extend(0.0).to_array()};
        queue.write_buffer(&g.frame,0,bytemuck::bytes_of(&frame));
        if let Reef::Ready(a)=&mut self.authored {
            if self.draws.iter().any(|d|d.0>=PROCEDURAL_KINDS) {a.prepare(device,queue,&frame,format,samples,wire);}
        }
    }
    pub(super) fn draw(&self,pass:&mut wgpu::RenderPass<'_>){
        let Some(g)=&self.gpu else{return};if self.draws.is_empty(){return;}
        for pipeline in std::iter::once(&g.pipeline).chain(g.wire.iter().filter(|_|self.wire_enabled)) {
            pass.set_pipeline(pipeline);pass.set_bind_group(0,&g.bind,&[]);pass.set_vertex_buffer(1,g.instances.slice(..));
            for &(kind,start,end) in self.draws.iter().filter(|d|d.0<PROCEDURAL_KINDS){let m=&g.meshes[kind];pass.set_vertex_buffer(0,m.vertex.slice(..));pass.set_index_buffer(m.index.slice(..),wgpu::IndexFormat::Uint32);pass.draw_indexed(0..m.count,0,start..end);}
        }
        if let Reef::Ready(a)=&self.authored {
            if self.draws.iter().any(|d|d.0>=PROCEDURAL_KINDS) {
                pass.set_vertex_buffer(1,g.instances.slice(..));
                a.draw(pass,self.wire_enabled,self.draws.iter().filter(|d|d.0>=PROCEDURAL_KINDS).map(|&(k,s,e)|(k-PROCEDURAL_KINDS,s,e)));
            }
        }
    }
}
