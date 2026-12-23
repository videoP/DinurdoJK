//! Camera-independent RNM producer and persistent sampled HDR receiver.
//! A complete world atlas and (when present) model probe volume form one cache
//! generation. Sparse residency is only used for the sampled world atlas.
use super::{cached_world::{self, Key, BakeTiles, CompletedAtlas, Upload, ResidentAtlas, TILE},
    rnm_bake::{BakeSource, RnmBake}, trace::{self, Sources, Tracer}, emitters::Emitter,
    static_scene::StaticScene, rigid_scene::RigidScene};
use crate::renderer::{GpuImage, WorldGpu, lighting::ray_tracing::RayTracedShadowResources};
use std::{path::PathBuf, sync::mpsc::{self, Receiver}, collections::VecDeque};
use wgpu::util::DeviceExt;

const ROW: u32 = TILE * 8;
const TILE_BYTES: u64 = ROW as u64 * TILE as u64;
const BATCH: u32 = 16;
const VERSION: u64 = 0x524e4d0000000005;

#[derive(Clone, Copy)]
struct Pack { size:[u32;3], stride:[u32;2], cols:u32, extent:[u32;2] }
impl Pack {
    fn new(size:[u32;3],limit:u32)->Result<Self,String> {
        if size.contains(&0) {return Err("empty GI bake layout".into());}
        let limit=limit.min(16384);
        let stride=[size[0].div_ceil(TILE)*TILE,size[1].div_ceil(TILE)*TILE];
        let max_cols=limit/stride[0];
        let max_rows=limit/stride[1];
        if max_cols==0||max_rows==0||u64::from(max_cols)*u64::from(max_rows)<u64::from(size[2]) {return Err("packed World GI atlas exceeds texture limits; increase r_cachedWorldTexel".into());}
        let cols=((f64::from(size[2])*f64::from(stride[1])/f64::from(stride[0])).sqrt().ceil() as u32)
            .max(size[2].div_ceil(max_rows)).min(max_cols).min(size[2]).max(1);
        Ok(Self{size,stride,cols,extent:[cols*stride[0],size[2].div_ceil(cols)*stride[1]]})
    }
    /// Packed tile -> source coordinates. Padding tiles and unused slots are zero.
    fn source(self, key:Key,id:u32)->Option<(wgpu::Origin3d,wgpu::Extent3d)> {
        let [x,y,_,_]=key.rect(id)?;
        let z=x/self.stride[0]+(y/self.stride[1])*self.cols;
        let x=x%self.stride[0]; let y=y%self.stride[1];
        if z>=self.size[2]||x>=self.size[0]||y>=self.size[1] {return None;}
        Some((wgpu::Origin3d{x,y,z},wgpu::Extent3d{width:TILE.min(self.size[0]-x),height:TILE.min(self.size[1]-y),depth_or_array_layers:1}))
    }
}
#[derive(Clone, Copy)]
struct Keys { world:Key, probes:Option<Key> }
struct Payload { world:CompletedAtlas, probes:Option<CompletedAtlas> }

struct Pending { buffer:wgpu::Buffer, signal:Receiver<Result<(),String>>, first:u32, count:u32 }
struct Capture { pack:Pack,key:Key,builder:BakeTiles,next:u32,pending:Option<Pending>,world_covered:u64,world_lit:u64 }
impl Capture {
    fn new(pack:Pack,key:Key)->Result<Self,String>{Ok(Self{pack,key,builder:BakeTiles::new(key).map_err(|e|e.to_string())?,next:0,pending:None,world_covered:0,world_lit:0})}
    fn step(&mut self,device:&wgpu::Device,encoder:&mut wgpu::CommandEncoder,texture:&wgpu::Texture,world:bool)->Result<bool,String>{
        if let Some(pending)=self.pending.take(){
            match pending.signal.try_recv(){
                Ok(Ok(()))=>{},
                Ok(Err(e))=>return Err(e),
                Err(mpsc::TryRecvError::Empty)=>{self.pending=Some(pending);return Ok(false);},
                Err(e)=>return Err(e.to_string()),
            }
            {
                let mapped=pending.buffer.slice(..).get_mapped_range().map_err(|e|e.to_string())?;
                for i in 0..pending.count {
                    let id=pending.first+i;
                    let mut bytes=vec![0u8;TILE_BYTES as usize];
                    if let Some((_,extent))=self.pack.source(self.key,id){
                        let offset=i as usize*TILE_BYTES as usize;
                        for y in 0..extent.height as usize {
                            let n=extent.width as usize*8; let row=y*ROW as usize;
                            bytes[row..row+n].copy_from_slice(&mapped[offset+row..offset+row+n]);
                        }
                    }
                    // RNM alpha is the coverage mask used by the BSP receiver's
                    // normalized bilinear interpolation. Preserve it even for
                    // black RGB; zero-alpha padding must remain zero. Count only
                    // for the one-time world readback, never in the render path.
                    if world {
                        for pixel in bytes.chunks_exact(8) {
                            if u16::from_le_bytes([pixel[6],pixel[7]]) & 0x7fff != 0 {
                                self.world_covered+=1;
                                if pixel[..6].chunks_exact(2).any(|v|u16::from_le_bytes([v[0],v[1]]) & 0x7fff != 0) {
                                    self.world_lit+=1;
                                }
                            }
                        }
                    }
                    self.builder.store(id,bytes).map_err(|e|e.to_string())?;
                }
            }
            pending.buffer.unmap();
        }
        let total=self.key.count().map_err(|e|e.to_string())?;
        if self.next>=total {
            if world {
                rverbose!(2, "[WorldGI] RNM readback: {} covered layer texels, {} with nonzero irradiance (all four layers)",self.world_covered,self.world_lit);
                if self.world_covered==0 {return Err("World GI readback contains no covered RNM texels".into());}
            }
            return Ok(true);
        }
        let first=self.next; let count=(total-first).min(BATCH); self.next+=count;
        let buffer=device.create_buffer(&wgpu::BufferDescriptor{label:Some("World GI tiled bake readback"),size:u64::from(count)*TILE_BYTES,usage:wgpu::BufferUsages::COPY_DST|wgpu::BufferUsages::MAP_READ,mapped_at_creation:false});
        for i in 0..count {
            if let Some((mut origin,extent))=self.pack.source(self.key,first+i){
                if world {let [x,y,_,_]=self.key.rect(first+i).expect("validated tile");origin=wgpu::Origin3d{x,y,z:0};}
                encoder.copy_texture_to_buffer(wgpu::TexelCopyTextureInfo{texture,mip_level:0,origin,aspect:wgpu::TextureAspect::All},wgpu::TexelCopyBufferInfo{buffer:&buffer,layout:wgpu::TexelCopyBufferLayout{offset:u64::from(i)*TILE_BYTES,bytes_per_row:Some(ROW),rows_per_image:Some(TILE)}},extent);
            }
        }
        let (tx,signal)=mpsc::channel();
        encoder.map_buffer_on_submit(&buffer,wgpu::MapMode::Read,..,move |result|{let _=tx.send(result.map_err(|e|e.to_string()));});
        self.pending=Some(Pending{buffer,signal,first,count});
        Ok(false)
    }
    fn finish(self)->Result<CompletedAtlas,String>{self.builder.finish().map_err(|e|e.to_string())}
}

struct ProbeUpload { texture:wgpu::Texture,info:wgpu::Buffer,pack:Pack,key:Key,tiles:VecDeque<(u32,Vec<u8>)>,total:usize }
impl ProbeUpload {
    fn new(device:&wgpu::Device,pack:Pack,key:Key,atlas:CompletedAtlas,grid:([f32;3],[f32;3],[u32;3]))->Self{
        let [width,height,depth_or_array_layers]=pack.size;
        let texture=device.create_texture(&wgpu::TextureDescriptor{label:Some("Cached World GI entity irradiance"),size:wgpu::Extent3d{width,height,depth_or_array_layers},mip_level_count:1,sample_count:1,dimension:wgpu::TextureDimension::D3,format:wgpu::TextureFormat::Rgba16Float,usage:wgpu::TextureUsages::COPY_DST|wgpu::TextureUsages::TEXTURE_BINDING,view_formats:&[]});
        let info=probe_info(device,grid);
        let tiles:VecDeque<_>=atlas.into_tiles().into_iter().collect();let total=tiles.len();
        Self{texture,info,pack,key,tiles,total}
    }
    fn step(&mut self,queue:&wgpu::Queue)->bool{
        for _ in 0..BATCH {
            let Some((id,bytes))=self.tiles.pop_front() else{return true};
            if let Some((origin,extent))=self.pack.source(self.key,id){
                queue.write_texture(wgpu::TexelCopyTextureInfo{texture:&self.texture,mip_level:0,origin,aspect:wgpu::TextureAspect::All},&bytes,wgpu::TexelCopyBufferLayout{offset:0,bytes_per_row:Some(ROW),rows_per_image:Some(TILE)},extent);
            }
        }
        self.tiles.is_empty()
    }
}
fn probe_info(device:&wgpu::Device,grid:([f32;3],[f32;3],[u32;3]))->wgpu::Buffer{
    let info=crate::renderer::lighting::upload::irradiance_volume_uniform(grid.0,grid.1,grid.2,1.0);
    device.create_buffer_init(&wgpu::util::BufferInitDescriptor{label:Some("Cached World GI probe layout"),contents:bytemuck::bytes_of(&info),usage:wgpu::BufferUsages::UNIFORM})
}
fn next_resident_id()->u64{
    static NEXT:std::sync::atomic::AtomicU64=std::sync::atomic::AtomicU64::new(1);
    (1u64<<60)|NEXT.fetch_add(1,std::sync::atomic::Ordering::Relaxed)
}
/// `_atlas` is None while the dense bake texture itself is resident; the
/// sparse cache atlas replaces it once the background persist completes.
struct Resident { id:u64, _atlas:Option<ResidentAtlas>,pages:Vec<GpuImage>,probes:Option<(wgpu::TextureView,wgpu::Buffer)> }
enum State {
    Initial, Loading(Receiver<Result<Payload,String>>), NeedBake, Baking(RnmBake),
    Uploading{world:Upload,probes:Option<ProbeUpload>},
    Ready(Resident), Failed,
}
/// Background work after a bake is already resident: read the HDR tiles back,
/// save the cache generation (not for benchmark runs), then upload the sparse
/// atlas and swap it in. Dropped if the lighting key changes.
struct Persist { keys:Keys, stage:PersistStage }
enum PersistStage {
    Capturing{bake:RnmBake,world:Capture,probes:Option<Capture>,world_done:bool},
    Saving(Receiver<CompletedAtlas>),
    Uploading(Upload),
}
pub(super) struct CachedBake {
    directory:PathBuf,map_hash:u64,layout_hash:u64,geometry_hash:u64,pack:Pack,page_count:u32,
    bench_run:u64, bench_scope:Option<crate::renderer::light_bench::Scope>,
    samples:u32,bounces:u32,sampling_quality:[u32;3],probe_pack:Option<Pack>,grid:Option<([f32;3],[f32;3],[u32;3])>,
    chart_triangles: Vec<crate::renderer::StaticAoLightmapTriangle>,
    chart_lookup: wgpu::Buffer,
    keys:Option<Keys>,state:State,stable_since:std::time::Instant,debounce:bool,persist:Option<Persist>,
    preview:Option<(u64,GpuImage)>,
    resident_history:VecDeque<(Key,Resident,u64)>,
    transport:Option<super::transport::Transport>, transport_scene:Option<u64>,
    direct_identity:Option<(u64,Option<u64>)>, direct_input:Option<super::direct_input::DirectInput>, direct_prepared:bool,
}
impl CachedBake {
    pub(super) fn new(device:&wgpu::Device,source:BakeSource,world:&WorldGpu)->Result<Self,String>{
        let cache=&world.static_ao_source.as_ref().ok_or("World GI missing map cache source")?.cache;
        let page_count=u32::try_from(source.sizes.len()).map_err(|_|"World GI page count")?;
        let texel=crate::renderer::world_gi_texel();
        let samples=crate::renderer::world_gi_samples(); let bounces=crate::renderer::world_gi_bounces();
        let mut charts=crate::renderer::static_ao::atlas::build_lighting_charts(source.triangles,source.sizes,texel,&device.limits())?;
        let bench_run=crate::renderer::light_bench::gi_run();
        let scope=if bench_run!=0 {crate::renderer::light_bench::scope()}else{None};
        let size=charts.size;
        let pack=Pack::new([size[0],size[1],4],device.limits().max_texture_dimension_2d)?;
        charts.lookup[..4].copy_from_slice(&[pack.cols,size[0],size[1],page_count]);
        let chart_lookup=device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label:Some("cached world chart lookup"), contents:bytemuck::cast_slice(&charts.lookup), usage:wgpu::BufferUsages::STORAGE,
        });
        let grid=source.grid.filter(|_|scope.is_none()).filter(|(_,_,b)|!b.contains(&0)).filter(|(_,_,b)|{
            let l=device.limits().max_texture_dimension_3d; b[0]<=l&&b[1]<=l/2&&b[2]<=l/3
        });
        let probe_pack=grid.map(|(_,_,b)|Pack::new([b[0],b[1]*2,b[2]*3],16384)).transpose()?;
        let mut hash=cached_world::hash_bytes(VERSION,bytemuck::cast_slice(&[size[0],size[1],page_count,pack.cols,texel]));
        hash=cached_world::hash_bytes(hash,bytemuck::cast_slice(source.sizes));
        hash=cached_world::hash_bytes(hash,bytemuck::cast_slice(&world.remap_texture_hashes));
        for t in source.triangles {hash=cached_world::hash_bytes(hash,bytemuck::cast_slice(&t.positions));hash=cached_world::hash_bytes(hash,bytemuck::cast_slice(&t.normals));hash=cached_world::hash_bytes(hash,bytemuck::cast_slice(&t.uvs));hash=cached_world::hash_bytes(hash,bytemuck::cast_slice(&[t.material,t.owner,t.patch_group,t.texture as u32]));}
        if let Some((origin,cell,bounds))=grid {hash=cached_world::hash_bytes(hash,bytemuck::cast_slice(&origin));hash=cached_world::hash_bytes(hash,bytemuck::cast_slice(&cell));hash=cached_world::hash_bytes(hash,bytemuck::cast_slice(&bounds));}
        hash=cached_world::hash_bytes(hash,bytemuck::cast_slice(&charts.lookup));
        let geometry_hash=hash;
        let sampling_quality=crate::renderer::world_gi_sampling_quality();
        let hash=cached_world::hash_bytes(hash,bytemuck::cast_slice(&[samples,bounces]));
        let hash=cached_world::hash_bytes(hash,bytemuck::cast_slice(&sampling_quality));
        let hash=cached_world::hash_bytes(hash,&crate::renderer::world_gi_surfel_stride().to_le_bytes());
        rverbose!(1, "[WorldGI] quality: samples={samples}, bounces={bounces}, transport rays={}, requested spacing={}, lamp samples={}",sampling_quality[0],sampling_quality[1],sampling_quality[2]);
        if let Some(scope)=scope {charts.triangles.retain(|t|scope.includes(&t.positions));}
        Ok(Self{bench_run,bench_scope:scope,directory:cache.relighting_directory.clone(),map_hash:cache.map_hash,layout_hash:hash,geometry_hash,pack,page_count,samples,bounces,sampling_quality,probe_pack,grid,chart_triangles:charts.triangles,chart_lookup,keys:None,state:State::Initial,stable_since:std::time::Instant::now(),debounce:true,persist:None,preview:None,resident_history:VecDeque::new(),transport:None,transport_scene:None,direct_identity:None,direct_input:None,direct_prepared:false})
    }
    pub(super) fn chart_lookup(&self)->&wgpu::Buffer { &self.chart_lookup }
    pub(super) fn atlas_layout(&self)->[u32;4]{[self.pack.cols,self.pack.size[0],self.pack.size[1],self.page_count]}
    pub(super) fn prepare(&mut self,device:&wgpu::Device,source:Option<BakeSource>,camera:[f32;3]){
        if let State::Baking(bake)=&mut self.state {bake.update_camera(camera);}
        if matches!(self.state,State::NeedBake){
            crate::renderer::light_bench::gi_stage(self.bench_run,"WORLD GI: PREPARING");
            let geometry=self.directory.join("world-gi").join("geometry").join(format!("v{:016x}-{:016x}-{:016x}.geo",super::rnm_bake::geometry_version(),self.map_hash,self.geometry_hash));
            self.state=match source.ok_or_else(||"missing GI bake receivers".to_owned()).and_then(|s| {
                let sizes=[[self.pack.size[0],self.pack.size[1]]];
                let packed_source=BakeSource { triangles:&self.chart_triangles, sizes:&sizes, visibility:s.visibility, grid:self.grid };
                RnmBake::new_at(device,packed_source,sizes[0],self.samples,self.bounces,(self.pack.extent,self.pack.cols),camera,if self.bench_scope.is_some() {None}else{Some(&geometry)},self.bench_scope)
            }){
                Ok(bake)=>{let(id,image)=bake.preview_image();self.preview=Some(((1u64<<59)|id,image.clone()));State::Baking(bake)},Err(e)=>{eprintln!("[WorldGI] bake setup failed: {e}");State::Failed}
            };
        }
    }
    pub(super) fn resident(&self)->bool {matches!(self.state,State::Ready(_))}
    pub(super) fn failed(&self)->bool {matches!(self.state,State::Failed)}
    pub(super) fn receiver(&self)->Option<(u64,&wgpu::TextureView)> {
        if let State::Ready(r)=&self.state {return Some((r.id,&r.pages.first()?.view));}
        self.preview.as_ref().map(|(id,image)|(*id,&image.view))
    }
    pub(super) fn progress(&self)->Option<(u32,&'static str)> {
        match &self.state {
            State::Initial|State::Loading(_)=>Some((0,"WORLD GI: CACHE CHECK")),
            State::NeedBake=>Some((0,"WORLD GI: PREPARING")),
            State::Baking(b)=>self.transport.as_ref().and_then(|t|t.progress()).or_else(||Some(b.progress())), 
            State::Uploading{world,probes}=>{
                let (done,total)=world.progress();
                let (pd,pt)=probes.as_ref().map_or((0,0),|p|(p.total-p.tiles.len(),p.total));
                Some((((done+pd) as u64*1000/(total+pt).max(1) as u64).min(994) as u32,"WORLD GI: RESTORING CACHE"))
            },
            State::Ready(_)|State::Failed=>None,
        }
    }
    pub(super) fn pages(&self)->Option<(u64,&[GpuImage])>{match &self.state {State::Ready(r)=>Some((r.id,&r.pages)),_=>None}}
    pub(super) fn probes(&self)->Option<(u64,&wgpu::TextureView,&wgpu::Buffer)>{match &self.state {State::Ready(r)=>r.probes.as_ref().map(|(v,b)|(r.id,v,b)),_=>None}}
    // Retain at most two previously finished GPU generations, no readback or
    // upload on an A/B toggle. Only keep final atlases (including probes).
    // Account for the full probe texture conservatively and keep active state
    // outside the history budget, as in the direct resident cache.
    fn archive_ready(&mut self) {
        let Some(key)=self.keys.map(|k|k.world) else {return;};
        if self.bench_run!=0 || self.persist.is_some() {return;}
        if !matches!(&self.state,State::Ready(r) if r._atlas.is_some()) {return;}
        let State::Ready(r)=std::mem::replace(&mut self.state,State::Initial) else {unreachable!()};
        let probe_bytes=self.probe_pack.map_or(0,|p|p.size.into_iter().map(u64::from).product::<u64>()*8);
        let bytes=r._atlas.as_ref().map_or(0,ResidentAtlas::resident_bytes).saturating_add(probe_bytes);
        const BUDGET:u64=256*1024*1024;
        if bytes>BUDGET{return;}
        self.resident_history.retain(|(k,_,_)|*k!=key);
        self.resident_history.push_back((key,r,bytes));
        while self.resident_history.len()>2 || self.resident_history.iter().map(|(_,_,b)|*b).sum::<u64>()>BUDGET {self.resident_history.pop_front();}
    }
    fn begin_load(&self,keys:Keys)->State{
        let directory=self.directory.clone();let (tx,rx)=mpsc::channel();
        std::thread::spawn(move||{let result=(||{
            let world=CompletedAtlas::load(&keys.world.path(&directory),keys.world)?;
            let probes=keys.probes.map(|k|CompletedAtlas::load(&k.path(&directory),k)).transpose()?;
            Ok::<_,std::io::Error>(Payload{world,probes})
        })().map_err(|e|e.to_string());let _=tx.send(result);});
        State::Loading(rx)
    }
    fn upload(&self,device:&wgpu::Device,queue:&wgpu::Queue,keys:Keys,payload:Payload)->Result<State,String>{
        let world=Upload::new(device,queue,payload.world)?;
        let probes=match (self.probe_pack,keys.probes,payload.probes,self.grid){
            (Some(pack),Some(key),Some(atlas),Some(grid))=>Some(ProbeUpload::new(device,pack,key,atlas,grid)),
            (None,None,None,None)=>None,
            _=>return Err("incomplete World GI probe payload".into()),
        };Ok(State::Uploading{world,probes})
    }
    /// The converged bake's own textures as the resident receiver and probes.
    fn bake_resident(&self,device:&wgpu::Device,bake:&RnmBake)->Result<Resident,String>{
        let (_,image)=bake.preview_image();
        let pages=vec![image.clone();self.page_count as usize];
        let probes=match (self.probe_pack,self.grid,bake.probe_texture()){
            (None,_,_)=>None,
            (Some(_),Some(grid),Some(texture))=>Some((texture.create_view(&Default::default()),probe_info(device,grid))),
            _=>return Err("World GI probe bake missing".into()),
        };
        Ok(Resident{id:next_resident_id(),_atlas:None,pages,probes})
    }
    /// One bounded step of the background persist; never blocks the frame.
    fn step_persist(&mut self,device:&wgpu::Device,queue:&wgpu::Queue,encoder:&mut wgpu::CommandEncoder){
        let Some(Persist{keys,stage})=self.persist.take() else{return};
        let run=self.bench_run;
        let result=(||->Result<Option<PersistStage>,String>{Ok(Some(match stage{
            PersistStage::Capturing{mut bake,mut world,mut probes,mut world_done}=>{
                let stats_done=bake.poll_sampling_stats();
                if !world_done{let before=world.next;world_done=world.step(device,encoder,bake.world_texture(),true)?;let n=u64::from(world.next-before);if n!=0{crate::renderer::light_bench::gi_work(run,"WORLD GI: READBACK",0,n,1,n*TILE_BYTES);}}
                let probes_done=if world_done{if let Some(p)=probes.as_mut(){let before=p.next;let done=p.step(device,encoder,bake.probe_texture().ok_or("World GI probe bake missing")?,false)?;let n=u64::from(p.next-before);if n!=0{crate::renderer::light_bench::gi_work(run,"WORLD GI: READBACK",0,n,1,n*TILE_BYTES);}done}else{true}}else{false};
                if !(world_done&&probes_done&&stats_done){return Ok(Some(PersistStage::Capturing{bake,world,probes,world_done}));}
                crate::renderer::light_bench::gi_note(run,||format!("world_covered_layer_texels={} world_nonzero_layer_texels={}",world.world_covered,world.world_lit));
                drop(bake);
                let world=world.finish()?;let probes=probes.map(Capture::finish).transpose()?;
                if run!=0 {PersistStage::Uploading(Upload::new(device,queue,world)?)}else{
                    let directory=self.directory.clone();let(tx,rx)=mpsc::channel();
                    // Save the world last: an interrupted write must not publish
                    // a new generation before its companion probes are complete.
                    std::thread::spawn(move||{let saved=(||{if let Some((p,k))=probes.as_ref().zip(keys.probes){p.save(&k.path(&directory))?;}world.save(&keys.world.path(&directory))})();if let Err(e)=saved{eprintln!("[WorldGI] cache write failed: {e}");}else{rverbose!(1,"[WorldGI] cache saved");}let _=tx.send(world);});
                    PersistStage::Saving(rx)
                }
            },
            PersistStage::Saving(rx)=>match rx.try_recv(){
                Ok(world)=>PersistStage::Uploading(Upload::new(device,queue,world)?),
                Err(mpsc::TryRecvError::Empty)=>PersistStage::Saving(rx),
                Err(e)=>return Err(e.to_string()),
            },
            PersistStage::Uploading(mut world)=>{
                if !world.step(queue){return Ok(Some(PersistStage::Uploading(world)));}
                let atlas=world.finish()?;
                if let State::Ready(r)=&mut self.state {
                    rverbose!(1, "[WorldGI] sparse cache atlas swapped in: sparse={} {:.1} MiB",atlas.is_sparse(),atlas.resident_bytes() as f64/1048576.0);
                    crate::renderer::light_bench::gi_note(run,||format!("resident_world_sparse={} resident_world_bytes={}",atlas.is_sparse(),atlas.resident_bytes()));
                    r.pages=vec![GpuImage::new(atlas.texture.clone(),atlas.view.clone());self.page_count as usize];
                    r.id=next_resident_id();r._atlas=Some(atlas);
                }
                return Ok(None);
            },
        }))})();
        match result{
            Ok(Some(stage))=>self.persist=Some(Persist{keys,stage}),
            Ok(None)=>{},
            Err(e)=>eprintln!("[WorldGI] cache persist failed: {e}; the baked texture stays resident"),
        }
    }
    #[allow(clippy::too_many_arguments)]
    pub(super) fn record(&mut self,device:&wgpu::Device,queue:&wgpu::Queue,encoder:&mut wgpu::CommandEncoder,tracer:&Tracer,scene:&StaticScene,rt:&RayTracedShadowResources,rigid:Option<&RigidScene>,sky:&wgpu::TextureView,mut sources:Sources,lamps:&[Emitter],sky_hash:u64,ray_budget:u32,direct:Option<&crate::renderer::lighting::lightmap_sun::StaticSun>,timer:&mut dyn FnMut(&mut wgpu::CommandEncoder,u8,bool))->bool{
        sources.flags &= !(trace::LOCAL_DIRECT|trace::LOCAL_BOUNCE|trace::FEEDBACK);
        if !lamps.is_empty(){sources.flags|=trace::MAP_LAMPS;}
        let inputs=Tracer::bake_inputs(&sources,lamps,sky_hash);
        if direct.is_some_and(|s|s.capture_pending()){return false;}
        // A changed completed generation may replace a component without changing
        // the light sources seen by GI. Hash the stable dependency only once.
        let direct_hash=direct.and_then(|s|{
            if !s.gi_direct_ready(){self.direct_identity=None;return None;}
            if !self.direct_identity.is_some_and(|(generation,_)|generation==s.generation){
                let key=super::direct_input::DirectInput::spec(device,s).and_then(|(_,_,_,_,local,sun)|s.gi_direct_key(local,sun));
                self.direct_identity=Some((s.generation,key));
            }
            self.direct_identity.and_then(|(_,key)|key)
        });
        // Lighting-only version: do not invalidate reusable receiver geometry.
        if self.transport_scene!=Some(scene.content_hash) {
            self.transport_scene=Some(scene.content_hash);
            self.transport=match super::transport::Transport::new(device,scene,&scene.transport_vertices,&self.directory,self.map_hash,self.sampling_quality,self.bench_run) {
                Ok(t)=>Some(t),Err(e)=>{eprintln!("[WorldGI] static transport unavailable, using explicit RNM paths: {e}");None}
            };
        }
        let hash=cached_world::hash_bytes(scene.content_hash, b"surface-transport-rnm-v2");
        let hash=cached_world::hash_bytes(hash,&self.transport.as_ref().map_or(0,|t|t.key).to_le_bytes());
        let hash=cached_world::hash_bytes(hash,bytemuck::cast_slice(&inputs));
        let hash=cached_world::hash_bytes(hash,&direct_hash.unwrap_or(0).to_le_bytes());
        let key=Key{map_hash:self.map_hash,lighting_hash:hash,layout_hash:self.layout_hash,size:self.pack.extent};
        let keys=Keys{world:key,probes:self.probe_pack.map(|p|Key{size:p.extent,layout_hash:self.layout_hash^0x50524f424553,..key})};
        if self.keys.is_none_or(|k|k.world!=key){
            // Settle only real lighting changes (or a direct cache still
            // finishing); the first key of a fresh map/layout starts at once.
            self.debounce=self.keys.is_some() || (direct.is_some() && direct_hash.is_none());
            // Remove the target before archiving the departing generation so
            // budget eviction cannot discard the requested hit.
            let cached=self.resident_history.iter().position(|(k,_,_)|*k==key).and_then(|i|self.resident_history.remove(i));
            self.archive_ready();
            self.keys=Some(keys);self.state=State::Initial;self.persist=None;self.preview=None;if let Some(t)=self.transport.as_mut(){t.invalidate_lighting();}self.direct_input=None;self.direct_prepared=false;self.stable_since=std::time::Instant::now();
            if let Some((_,mut resident,_))=cached {
                resident.id=next_resident_id();self.state=State::Ready(resident);
                rverbose!(1,"[WorldGI] resident history hit; no upload or tracing");
            }
            return false;}
        if matches!(self.state,State::Ready(_)){self.step_persist(device,queue,encoder);return true;}
        if self.bench_run!=0 {if let Some((_,stage))=self.progress(){crate::renderer::light_bench::gi_stage(self.bench_run,stage);}}
        if matches!(self.state,State::Initial){
            if !self.debounce || self.stable_since.elapsed()>=std::time::Duration::from_millis(200){
                self.state=if self.bench_run!=0 {State::NeedBake}else{self.begin_load(keys)};
                if matches!(self.state,State::NeedBake){if let Some(t)=self.transport.as_mut(){t.start_load();}}
            }
            return false;
        }
        let state=std::mem::replace(&mut self.state,State::Failed);
        let result=(||->Result<State,String>{Ok(match state{
            State::Loading(rx)=>match rx.try_recv(){
                Ok(Ok(payload))=>{rverbose!(1,"[WorldGI] cache hit; restoring HDR atlas and probes");self.upload(device,queue,keys,payload)?},
                Ok(Err(e))=>{rverbose!(1,"[WorldGI] cache miss: {e}; baking complete world");State::NeedBake},
                Err(mpsc::TryRecvError::Empty)=>State::Loading(rx),Err(_)=>State::NeedBake,
            },
            State::Baking(mut bake)=>{
                if ray_budget!=0 {
                    if !self.direct_prepared {
                        self.direct_input=direct.filter(|_|direct_hash.is_some()).and_then(|d|super::direct_input::DirectInput::build(device,encoder,d));
                        self.direct_prepared=true;
                        crate::renderer::light_bench::gi_note(self.bench_run,||format!("direct_cache_available={} direct_cache_active={} direct_cache_pages={} direct_cache_local_pages={} direct_cache_sun_pages={} direct_cache_bytes={} direct_cache_key={:?}",direct_hash.is_some(),self.direct_input.is_some(),self.direct_input.as_ref().map_or(0,|d|d.pages),self.direct_input.as_ref().map_or(0,|d|d.local_pages),self.direct_input.as_ref().map_or(0,|d|d.sun_pages),self.direct_input.as_ref().map_or(0,|d|d.bytes),direct_hash));
                        if self.direct_input.is_some(){return Ok(State::Baking(bake));}
                    }
                    tracer.record_bake(device,queue,encoder,&mut bake,self.transport.as_mut(),scene,rt,rigid,sky,sources,lamps,sky_hash,ray_budget,self.direct_input.as_ref().map(|d|&d.view),timer)?;
                }
                if bake.converged(&inputs){
                    self.direct_input=None;
                    if self.bench_run!=0 || crate::logging::renderer_verbose_enabled(1) {bake.queue_sampling_stats(device,encoder);}
                    rverbose!(1, "[WorldGI] converged; bake texture resident, cache readback/save in background; solve_wall_s={:.3}",self.stable_since.elapsed().as_secs_f64());
                    crate::renderer::light_bench::gi_note(self.bench_run,||format!("solve_wall_s={:.3}",self.stable_since.elapsed().as_secs_f64()));
                    let world=Capture::new(self.pack,keys.world)?;
                    let probes=self.probe_pack.zip(keys.probes).map(|(pack,key)|Capture::new(pack,key)).transpose()?;
                    let resident=self.bake_resident(device,&bake)?;
                    self.persist=Some(Persist{keys,stage:PersistStage::Capturing{bake,world,probes,world_done:false}});
                    crate::renderer::light_bench::gi_stage(self.bench_run,"WORLD GI: RESIDENT");
                    self.preview=None;State::Ready(resident)
                }else{State::Baking(bake)}
            },
            State::Uploading{mut world,mut probes}=>{
                let ready=world.step(queue);let probe_ready=probes.as_mut().is_none_or(|p|p.step(queue));
                if ready&&probe_ready{
                    let atlas=world.finish()?;
                    let image=GpuImage::new(atlas.texture.clone(),atlas.view.clone());
                    let pages=vec![image;self.page_count as usize];
                    let probes=probes.map(|p|(p.texture.create_view(&Default::default()),p.info));
                    rverbose!(1, "[WorldGI] resident: sparse={} {:.1} MiB; tracing stopped",atlas.is_sparse(),atlas.resident_bytes() as f64/1048576.0);
                    crate::renderer::light_bench::gi_note(self.bench_run,||format!("resident_world_sparse={} resident_world_bytes={}",atlas.is_sparse(),atlas.resident_bytes()));
                    crate::renderer::light_bench::gi_stage(self.bench_run,"WORLD GI: RESIDENT");
                    self.preview=None;State::Ready(Resident{id:next_resident_id(),_atlas:Some(atlas),pages,probes})
                }else{State::Uploading{world,probes}}
            },
            other=>other,
        })})();
        self.state=match result{Ok(state)=>state,Err(e)=>{eprintln!("[WorldGI] cached bake failed: {e}");self.preview=None;State::Failed}};
        // A cache miss: read the transport graph while the bake sets up.
        if matches!(self.state,State::NeedBake){if let Some(t)=self.transport.as_mut(){t.start_load();}}
        // Bind groups are rebuilt at the beginning of the following frame.
        false
    }
}
