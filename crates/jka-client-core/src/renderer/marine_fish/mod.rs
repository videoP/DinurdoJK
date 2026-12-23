//! Tidewater's generated anatomy and skin, with persistent BSP water habitats.
use glam::{Mat4, Quat, Vec3};
use std::sync::{Arc, mpsc};
use wgpu::util::DeviceExt;
use crate::slang_runtime::Stage;
use crate::ocean::{OCEAN_UNITS_PER_METER as U, OceanSurface, upstream_coast::Source};

const MAX_SIDE: usize = 1025;
const MAX_FISH: usize = 384; // Per density tier, per authored water body.
const DENSITY_TIERS: usize = 4;
// Every tile of water gets its own set of species; larger surfaces grow the tiles.
const TILE_METERS: f32 = 80.0;
const MAX_TILES_SIDE: usize = 12;
// How far a school can wander outside the tile that owns it.
const TILE_MARGIN_METERS: f32 = 60.0;
const KINDS: usize = 21 * 4;
const STEP: f32 = 1.0 / 30.0;
const TAU: f32 = std::f32::consts::TAU;
#[derive(Clone, Copy)]
struct Species {
    name: &'static str, model: usize, mode: &'static str,
    length: [f32;2], band: [f32;2], depth: [f32;2], freq: [f32;2],
    cruise: f32, max_speed: f32, burst: f32, accel: f32, sep: f32, nbr: f32,
    w_sep: f32, w_ali: f32, w_coh: f32, w_goal: f32, flee: f32, home_radius: f32,
    amp: f32, ceiling: f32, min_depth: f32,
}
pub mod species;
use species::SPECIES;
// A fixed map-space raster per authored water surface, not a camera-centred window.
#[derive(Clone, Copy)]
struct HabitatKey { slot: usize, origin: [f32; 2], size: [usize; 2], cell: f32, plane: f32 }
impl HabitatKey {
    fn new(slot: usize, s: &OceanSurface) -> Option<Self> {
        let extent = [(s.maximum[0]-s.minimum[0]).max(0.0), (s.maximum[1]-s.minimum[1]).max(0.0)];
        if !extent.iter().all(|v| v.is_finite()) { return None; }
        // Keep metre resolution on ordinary maps. The existing BSP raster has a
        // 1025-sample limit; enlarge the spacing only for exceptionally large surfaces.
        let cell = U.max(extent[0].max(extent[1])/(MAX_SIDE-6) as f32);
        let origin = [s.minimum[0]-2.0*cell,s.minimum[1]-2.0*cell];
        let size = extent.map(|v| ((v/cell).ceil() as usize+5).clamp(5,MAX_SIDE));
        Some(Self { slot, origin, size, cell, plane: s.plane_height })
    }
}
// Over water deeper than their authored band, open-water species stay in the top layer.
const DEEP_SWIM_METERS: f32 = 20.0;
// Chance per tile and density tier that a species with no in-band water spawns over
// deeper water instead. Reef, bottom and nursery species never do.
fn deep_water_chance(name: &str) -> f32 {
    match name {
        "bait" | "jack" => 0.35,
        "needlefish" => 0.30,
        "silverside" | "barracuda" => 0.25,
        "yellowtail" | "eagleRay" => 0.20,
        "turtle" | "tarpon" => 0.15,
        _ => 0.0,
    }
}
struct Habitat { key: HabitatKey, bed: Vec<f32> }
impl Habitat {
    fn column(&self, p: Vec3, sp: Species, length: f32) -> Option<(f32,f32)> {
        let x = (p.x-self.key.origin[0])/self.key.cell;
        let z = (p.z-self.key.origin[1])/self.key.cell;
        let [nx,nz] = self.key.size;
        if x < 0.0 || z < 0.0 || x >= (nx-1) as f32 || z >= (nz-1) as f32 { return None; }
        let (x,z)=(x.floor() as usize,z.floor() as usize);
        let mut floor = f32::NEG_INFINITY;
        for dz in 0..=1 { for dx in 0..=1 {
            let h = self.bed[(z+dz)*nx+x+dx];
            if !h.is_finite() || h >= 0.0 { return None; }
            floor=floor.max(h);
        }}
        if -floor/U < sp.min_depth { return None; }
        if deep_water_chance(sp.name) > 0.0 { floor=floor.max(-DEEP_SWIM_METERS*U); }
        let lo=self.key.plane+floor+(if sp.mode=="glide" {0.04} else {0.18+length*0.35})*U;
        let hi=self.key.plane+(sp.ceiling.min(-0.15)-length*0.20)*U;
        (lo<hi).then_some((lo,hi))
    }
}
struct Rng(u32);
impl Rng {
    fn next(&mut self)->f32 { self.0=self.0.wrapping_add(0x6d2b79f5); let mut t=self.0; t=(t^(t>>15)).wrapping_mul(t|1); t^=t.wrapping_add((t^(t>>7)).wrapping_mul(t|61)); ((t^(t>>14))>>8) as f32 / 16777216.0 }
    fn range(&mut self,a:f32,b:f32)->f32 { a+(b-a)*self.next() }
    fn heading(&mut self)->Vec3 { let a=self.next()*TAU; Vec3::new(a.cos(),0.0,a.sin()) }
}
#[derive(Clone,Copy)]
struct Fish { p: Vec3, v: Vec3, home: Vec3, sp: usize, group: usize, length:f32, depth:f32, phase:f32, seed:f32, bend:f32, age:f32 }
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
        assert_eq!(read(&mut at) as usize,KINDS);
        let mut meshes=Vec::with_capacity(KINDS);
        for _ in 0..KINDS {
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
struct Population {
    habitat: Arc<Habitat>,
    // Home-sampling range in habitat cells: [min x, max x, min z, max z].
    tile: [f32; 4], fish: Vec<Fish>, snapshot: Vec<Fish>, active: Vec<bool>,
    // Contiguous group endpoints and cumulative tier boundaries. A density edit
    // selects a prefix of complete groups; hidden groups retain their state.
    group_ends: Vec<usize>, tier_ends: [usize; DENSITY_TIERS],
}
fn density_group_count(tier_ends: &[usize; DENSITY_TIERS], density: f32) -> usize {
    let density = if density.is_finite() { density.clamp(0.0, DENSITY_TIERS as f32) } else { 1.0 };
    let full = density.floor() as usize;
    let base = if full == 0 { 0 } else { tier_ends[full - 1] };
    if full == DENSITY_TIERS { return base; }
    let fraction = density - full as f32;
    base + ((tier_ends[full] - base) as f32 * fraction).ceil() as usize
}
impl Population {
    fn tiles(habitat: Habitat) -> Vec<Self> {
        let habitat=Arc::new(habitat);
        let key=habitat.key;
        let span=key.size.map(|n|(n-3) as f32);
        let side=span.map(|v|((v*key.cell/(TILE_METERS*U)).ceil() as usize).clamp(1,MAX_TILES_SIDE));
        let step=[span[0]/side[0] as f32,span[1]/side[1] as f32];
        let mut tiles=Vec::new();
        for z in 0..side[1] { for x in 0..side[0] {
            let tile=[1.0+x as f32*step[0],1.0+(x+1) as f32*step[0],1.0+z as f32*step[1],1.0+(z+1) as f32*step[1]];
            let mut p=Self::empty(Arc::clone(&habitat),tile);
            p.seed((z*MAX_TILES_SIDE+x) as u32);
            if !p.fish.is_empty() { tiles.push(p); }
        }}
        // Keep a record of a fishless surface so it is not requested again.
        if tiles.is_empty() { tiles.push(Self::empty(habitat,[0.0;4])); }
        tiles
    }
    fn empty(habitat: Arc<Habitat>, tile: [f32;4]) -> Self {
        Self { habitat, tile, fish:Vec::new(),snapshot:Vec::new(),active:Vec::new(),group_ends:Vec::new(),tier_ends:[0; DENSITY_TIERS] }
    }
    fn near(&self, eye: Vec3) -> bool {
        let k=&self.habitat.key;
        let at=|axis:usize,cells:f32|k.origin[axis]+cells*k.cell;
        let dx=(at(0,self.tile[0])-eye.x).max(eye.x-at(0,self.tile[1])).max(0.0);
        let dz=(at(1,self.tile[2])-eye.z).max(eye.z-at(1,self.tile[3])).max(0.0);
        dx.hypot(dz) < (65.0+TILE_MARGIN_METERS)*U
    }
    fn seed(&mut self, tile_id: u32) {
        self.fish.clear(); self.group_ends.clear(); let h=&self.habitat;
        let mut rng=Rng(h.key.origin[0].to_bits().rotate_left(11)^h.key.origin[1].to_bits().rotate_left(23)^(h.key.slot as u32).wrapping_mul(83492791)^tile_id.wrapping_mul(2654435761));
        // Upstream homes are hand-authored around its reef/bay. For BSP maps,
        // search the corresponding depth bands in the real water footprint.
        // Build deterministic additional populations in the existing background
        // worker, independent of the camera and of the current density setting.
        // Tier zero preserves the original RNG sequence and population exactly.
        for tier in 0..DENSITY_TIERS {
            let tier_start = self.fish.len();
            let mut order:Vec<usize>=(0..SPECIES.len()).collect();
            for i in (1..order.len()).rev(){let j=(rng.next()*(i+1) as f32) as usize;order.swap(i,j);}
            for spid in order {
                let sp=SPECIES[spid];
                let count=match sp.mode {"bait"=>64,"fry"=>32,"school"=>24,"mill"|"hover"=>16,"forage"=>8,"pair"=>2,"patrol"=>6,"jumper"=>8,_=>1};
                if self.fish.len()-tier_start+count>MAX_FISH {continue;}
                let mut home=None;
                // Prefer the authored depth band; only then consider deeper water.
                for deep in [false,true] {
                    if home.is_some() || (deep && rng.next()>=deep_water_chance(sp.name)) {break;}
                    for _ in 0..160 {
                        let p=Vec3::new(h.key.origin[0]+rng.range(self.tile[0],self.tile[1])*h.key.cell,h.key.plane,h.key.origin[1]+rng.range(self.tile[2],self.tile[3])*h.key.cell);
                        let Some((lo,hi))=h.column(p,sp,sp.length[1]) else{continue};
                        // For open-water species this saturates at DEEP_SWIM_METERS.
                        let depth=(h.key.plane-lo)/U+if sp.mode=="glide" {0.04}else{0.18+sp.length[1]*0.35};
                        if depth<sp.band[0]||(!deep&&depth>sp.band[1]) {continue;}
                        home=Some(Vec3::new(p.x,(lo+hi)*0.5,p.z));break;
                    }
                }
                let Some(home)=home else{continue};
                let group=self.fish.len(); let heading=rng.heading();
                for _ in 0..count {
                    let length=rng.range(sp.length[0],sp.length[1]);
                    let depth=rng.range(sp.depth[0],sp.depth[1]);
                    let mut p=home+rng.heading()*rng.range(0.0,(length*(count as f32).sqrt()).max(0.3))*U;
                    let Some((lo,hi))=h.column(p,sp,length).or_else(||{p=home;h.column(p,sp,length)}) else{continue};
                    p.y=lo+(hi-lo)*depth;
                    self.fish.push(Fish{p,v:heading*sp.cruise*length*U,home,sp:spid,group,length,depth,phase:rng.next()*TAU,seed:rng.next()*0.9,bend:0.0,age:0.0});
                }
                if self.fish.len() > group { self.group_ends.push(self.fish.len()); }
            }
            self.tier_ends[tier] = self.group_ends.len();
        }
    }
    fn enabled_count(&self, density: f32) -> usize {
        let groups = density_group_count(&self.tier_ends, density);
        if groups == 0 { 0 } else { self.group_ends[groups - 1] }
    }
    fn simulate(&mut self, eye:Vec3, dt:f32, density:f32, scared:bool) {
        let count = self.enabled_count(density);
        let h=&self.habitat;
        // Upstream Fish.update: activate by horizontal group-centre distance + radius.
        // Inactive groups retain their positions, velocities, phase and local clock.
        self.active.resize(count,false);
        let mut start=0;
        while start<count {
            let group=self.fish[start].group;
            let mut end=start+1;
            while end<count && self.fish[end].group==group {end+=1;}
            let members=&self.fish[start..end];
            let centre=members.iter().map(|f|f.p).sum::<Vec3>()/members.len() as f32;
            let radius=members.iter().map(|f|f.p.distance(centre)).fold(0.0_f32,f32::max);
            let d=Vec3::new(centre.x-eye.x,0.0,centre.z-eye.z).length();
            self.active[start..end].fill(d<65.0*U+radius);
            start=end;
        }
        self.snapshot.clear();self.snapshot.extend_from_slice(&self.fish[..count]);
        for (id,f) in self.fish[..count].iter_mut().enumerate() {
            let sp=SPECIES[f.sp];let scale=f.length*U;
            if !self.active[id]{continue;}
            f.age+=dt; let time=f.age;
            let mut sep=Vec3::ZERO;let mut ali=Vec3::ZERO;let mut coh=Vec3::ZERO;let mut n=0.0;
            for (j,o) in self.snapshot.iter().enumerate().skip(f.group).take_while(|(_,o)|o.group==f.group) {
                if j==id{continue;}let d=o.p-f.p;let r=d.length()/scale;
                if r>0.001&&r<sp.nbr {n+=1.0;ali+=o.v/scale;coh+=d/scale;if r<sp.sep{sep-=d.normalize_or_zero()*(1.0-r/sp.sep);}}
            }
            let seed=f.seed/0.9;
            let spin=if f.group%2==0 {1.0}else{-1.0};
            let (angle,radius,mut want)=match sp.mode {
                "mill"|"pair" => (time*if sp.mode=="pair"{0.25}else{0.12}*spin+seed*0.8,sp.home_radius*(0.5+0.5*seed),sp.cruise),
                "hover" => (seed*TAU+(time*0.3+seed*9.0).sin()*0.4,sp.home_radius*seed.sqrt(),sp.cruise*(0.3+0.7*(time*0.8+seed*20.0).sin().max(0.0))),
                "lurk" => (time*0.05+seed*6.0,sp.home_radius,sp.cruise*0.6),
                "glide" if (time+f.seed*70.0).rem_euclid(65.0)>52.0 => (0.0,0.0,0.0),
                _ => (time*(0.13+sp.cruise*0.06)+f.group as f32*2.399,sp.home_radius.min(12.0)*0.65,sp.cruise),
            };
            let mut goal=f.home+Vec3::new(angle.cos(),0.0,angle.sin())*radius*U;
            if want==0.0 {goal=f.p;}
            // The bait school tightens and mills around its centre when threatened;
            // jacks circle it and periodically make a pass through it.
            let mut bait_center=Vec3::ZERO;let mut bait_n=0.0;
            if matches!(sp.mode,"bait"|"patrol") {
                for o in &self.snapshot {if SPECIES[o.sp].mode=="bait" && o.p.distance(f.p)<30.0*U {bait_center+=o.p;bait_n+=1.0;}}
                if bait_n>0.0 {bait_center/=bait_n;
                    if scared && sp.mode=="bait" && bait_center.distance(eye)<12.0*U {
                        let a=time*0.8+seed*TAU;goal=bait_center+Vec3::new(a.cos(),(seed-0.5)*0.5,a.sin())*1.1*U;want=sp.cruise*1.4;
                    }else if sp.mode=="patrol"&&bait_center.distance(f.p)<30.0*U {
                        let a=time*0.35*spin+seed*TAU;let dash=(time*0.4+seed*11.0).sin()>0.8;
                        goal=bait_center+Vec3::new(a.cos(),0.0,a.sin())*(if dash{0.5}else{5.0+2.0*seed})*U;want=sp.cruise*if dash{2.2}else{1.3};
                    }
                }
            }
            let delta=goal-f.p;let arrive=(delta.length()/(0.3*U).max(scale*4.0)).min(1.0);
            let mut steer=(delta.normalize_or_zero()*want*arrive-f.v/scale)*sp.w_goal+sep*sp.w_sep;
            if n>0.0 {steer+=(ali/n-f.v/scale)*sp.w_ali+(coh/n)*sp.w_coh;}
            let away=f.p-eye;let flee=scared && away.length()<sp.flee*U;
            if flee {let k=1.0-away.length()/(sp.flee*U);let d=away.normalize_or_zero();steer+=Vec3::new(d.x,d.y*0.4,d.z)*(k*k*12.0+k*3.0)*sp.accel;}
            if let Some((lo,hi))=h.column(f.p,sp,f.length){
                let mut depth=f.depth;
                if sp.mode=="surface" {depth=0.95;}
                if sp.mode=="turtle" && (time+f.seed*20.0).rem_euclid(65.0)>60.0 {depth=0.98;}
                let y=lo+(hi-lo)*depth;steer.y+=(y-f.p.y)/scale*0.8;
            }
            let speed=if flee {sp.burst}else{sp.max_speed};
            if h.column(f.p+f.v*0.7,sp,f.length).is_none(){steer-=f.v/scale*3.0;}
            if sp.mode!="turtle" {steer.y-=f.v.y/scale*1.5;}
            let old=f.v;f.v+=steer.clamp_length_max(sp.accel*4.0*(if flee{4.0}else{1.0}))*scale*dt;
            f.v=f.v.clamp_length_max(speed*scale);
            let vertical=(if sp.mode=="turtle"{0.3}else{0.15})*U+Vec3::new(f.v.x,0.0,f.v.z).length()*0.4;
            f.v.y=f.v.y.clamp(-vertical,vertical);
            let mut p=f.p+f.v*dt;
            if let Some((lo,hi))=h.column(p,sp,f.length){p.y=p.y.clamp(lo,hi);f.p=p;}else{f.v=(f.home-f.p).normalize_or_zero()*sp.cruise*scale;}
            let turn=old.normalize_or_zero().cross(f.v.normalize_or_zero()).y;
            f.bend=(f.bend*0.8+turn*0.2).clamp(-0.3,0.3);
            f.phase=(f.phase+TAU*(sp.freq[0]+sp.freq[1]*f.v.length()/scale)*dt).rem_euclid(TAU);
        }
    }
}
#[derive(Default)]
pub(super) struct MarineFish {
    source:Option<Arc<Source>>, pending:Option<(Arc<Source>,usize,mpsc::Receiver<Result<Vec<Population>,String>>)>,
    populations:Vec<Population>, failed:Vec<usize>,
    gpu:Option<Gpu>, draws:Vec<(usize,u32,u32)>, upload:Vec<Instance>, acc:f32,
    wire_enabled:bool,
}
impl MarineFish {
    pub(super) fn clear(&mut self) {
        self.source=None; self.pending=None; self.populations.clear(); self.failed.clear(); self.pause();
    }
    pub(super) fn pause(&mut self) { self.draws.clear();self.acc=0.0; }
    #[allow(clippy::too_many_arguments)]
    pub(super) fn prepare(&mut self, device:&wgpu::Device, queue:&wgpu::Queue, source:Option<&Arc<Source>>, surfaces:&[OceanSurface], eye:Vec3, vp:Mat4, height:u32, dt:f32,_time:f32, sun:crate::scene::DirectionalSun, format:wgpu::TextureFormat,samples:u32,wire:bool,density:f32,scared:bool) {
        self.draws.clear();self.wire_enabled=wire;
        let Some(source)=source else{self.clear();return};
        let same=self.source.as_ref().is_some_and(|s|Arc::ptr_eq(s,source));
        if !same {self.clear();self.source=Some(Arc::clone(source));}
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
                    let src=Arc::clone(source);let (tx,rx)=mpsc::channel();
                    match std::thread::Builder::new().name("marine-fish-habitat".into()).spawn(move||{
                        let result=src.marine_fish_bed(slot,key.plane,key.origin,key.size,key.cell).map(|bed|Population::tiles(Habitat{key,bed}));let _=tx.send(result);
                    }) {Ok(_)=>self.pending=Some((Arc::clone(source),slot,rx)),Err(e)=>{self.failed.push(slot);eprintln!("Marine fish habitat worker: {e}");}}
                }else{self.failed.push(slot);}
            }
        }
        self.acc=(self.acc+dt).min(0.10);while self.acc>=STEP {
            for p in self.populations.iter_mut().filter(|p|p.near(eye)) {p.simulate(eye,STEP,density,scared);} self.acc-=STEP;
        }
        let mut batches:[Vec<Instance>;KINDS]=std::array::from_fn(|_|Vec::new());
        let rows=vp.transpose();
        let planes=[rows.w_axis+rows.x_axis,rows.w_axis-rows.x_axis,rows.w_axis+rows.y_axis,rows.w_axis-rows.y_axis,rows.z_axis,rows.w_axis-rows.z_axis];
        let px_scale=rows.y_axis.truncate().length()*height as f32*0.5;
        for f in self.populations.iter().filter(|p|p.near(eye)).flat_map(|p|p.fish[..p.enabled_count(density)].iter()) {
            let dist=f.p.distance(eye);if dist>(45.0+f.length)*U{continue;}
            let r=0.7*f.length*U;
            if planes.iter().any(|p|p.dot(f.p.extend(1.0)) < -r*p.truncate().length()){continue;}
            let sp=SPECIES[f.sp];let pixels=f.length*U*px_scale/dist.max(0.1*U);
            if pixels<1.2{continue;}
            let lod=if pixels>=320.0{0}else if pixels>=80.0{1}else if pixels>=22.0{2}else{3};
            let dir=f.v.normalize_or_zero();let yaw=dir.x.atan2(dir.z);let pitch=-dir.y.clamp(-1.0,1.0).asin();
            let q=Quat::from_rotation_y(yaw)*Quat::from_rotation_x(pitch);
            let mut instance=Instance{pos:[f.p.x,f.p.y,f.p.z,f.length],q:q.to_array(),swim:[f.phase,sp.amp,f.bend,sp.model as f32+f.seed],fade:[1.0,0.0,0.0,0.0]};
            let smooth=|v:f32|{let t=v.clamp(0.0,1.0);t*t*(3.0-2.0*t)};
            let kind=sp.model*4+lod;
            if dist>40.5*U {
                instance.fade[0]=1.0-smooth((dist/U-40.5)/(45.0+f.length-40.5));
                batches[kind].push(instance);
            } else if lod<3 && pixels<[320.0,80.0,22.0][lod]*1.15 {
                let threshold=[320.0,80.0,22.0][lod];
                let f=smooth((pixels-threshold)/(threshold*0.15));
                instance.fade=[f,0.0,0.0,0.0];batches[kind].push(instance);
                instance.fade=[f,1.0,0.0,0.0];batches[kind+1].push(instance);
            } else {batches[kind].push(instance);}
        }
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
        queue.write_buffer(&g.frame,0,bytemuck::bytes_of(&Frame{vp:vp.to_cols_array_2d(),eye:eye.extend(0.0).to_array(),sun:dir.extend(0.0).to_array(),light:light.extend(0.0).to_array()}));
    }
    pub(super) fn draw(&self,pass:&mut wgpu::RenderPass<'_>){
        let Some(g)=&self.gpu else{return};if self.draws.is_empty(){return;}
        for pipeline in std::iter::once(&g.pipeline).chain(g.wire.iter().filter(|_|self.wire_enabled)) {
            pass.set_pipeline(pipeline);pass.set_bind_group(0,&g.bind,&[]);pass.set_vertex_buffer(1,g.instances.slice(..));
            for &(kind,start,end) in &self.draws{let m=&g.meshes[kind];pass.set_vertex_buffer(0,m.vertex.slice(..));pass.set_index_buffer(m.index.slice(..),wgpu::IndexFormat::Uint32);pass.draw_indexed(0..m.count,0,start..end);}
        }
    }
}

#[cfg(test)]
mod density_tests {
    use super::density_group_count;

    #[test]
    fn density_selects_monotonic_complete_group_prefixes() {
        let tiers = [8, 15, 24, 30];
        for (density, expected) in [(0.25,2),(0.5,4),(1.0,8),(1.5,12),(2.0,15),(4.0,30),(99.0,30),(f32::NAN,8)] {
            assert_eq!(density_group_count(&tiers,density),expected);
        }
        assert_eq!(density_group_count(&[0,0,0,0],4.0),0);
    }
}
