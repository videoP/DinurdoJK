//! Sauerract voxel acoustics: original classifier, region/portal bake and 2D
//! propagation run on a private simulation thread, not on the mixer or renderer.
//! Only copied OpenAL effect parameters cross into the existing native scene.
use std::sync::Arc;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct DebugCell {
    pub center: [f32; 3],
    pub outdoor: f32,
    pub near_wall: f32,
    pub boundary: u32,
    pub preset: i32,
    pub region: i32,
}
#[derive(Clone, Debug, Default)]
pub struct DebugSnapshot {
    pub cells: Vec<DebugCell>,
    pub paths: Vec<Vec<[f32; 3]>>,
    pub astar_cells: Vec<DebugCell>,
    pub total_cells: usize,
    pub cell_size: f32,
    pub astar_size: f32,
    pub ready: bool,
    pub cache_hit: bool,
}

#[cfg(windows)]
mod implementation {
    use super::*;
    use crate::{eal_native::{EchoFrame, EchoVoice, EchoPath, SceneFrame, MAX_SOURCES, ECHO_PATHS, FRAMES}, eal_worker::WorkerStatus, EchoGeometryInput};
    use jka_assets::bsp::{AcousticCollision, AcousticMesh, ACOUSTIC_SKY};
    use jka_echofield::{geometry::{SolidTraceScratch, SurfaceBvh, JKA_UNITS_PER_METER}, reverb::{ReverbSlot, base_slots}};
    use sha2::{Digest, Sha256};
    use std::{collections::HashMap, ffi::{c_char, c_void, CString}, fs, path::PathBuf, sync::{atomic::{AtomicBool, Ordering}, mpsc}, thread};

    // Preserve the source's 5 units/metre acoustic maths, including all
    // empirical thresholds and A* tolerances. Convert only at the boundary.
    const SCALE: f32 = 5.0 / JKA_UNITS_PER_METER as f32;
    const CELL: f32 = 32.0 / SCALE;
    const DEBUG_RADIUS: f32 = 512.0;
    const TICK_MS: u64 = 50;
    const CACHE_MOVE: f32 = 1.0 / SCALE;
    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct ResultVoice { direct: f32, hf: f32, send: f32, apparent: [f32;3], virtual_gain: f32, virtual_hf: f32, path: u32 }
    const _: [(); 36] = [(); std::mem::size_of::<ResultVoice>()];
    const _: [(); 32] = [(); std::mem::size_of::<DebugCell>()];
    unsafe extern "C" {
        fn djk_saur_init(user: *mut c_void, ray: unsafe extern "C" fn(*mut c_void,*const f32,*const f32,f32)->f32,
            lo: *const f32, hi: *const f32, cache: *const c_char, cancelled: unsafe extern "C" fn(*mut c_void)->i32) -> i32;
        fn djk_saur_save(cache: *const c_char) -> i32;
        fn djk_saur_count() -> i32;
        fn djk_saur_update(pos: *const f32, now: i32, shape: *mut ReverbSlot) -> i32;
        fn djk_saur_source(pos: *const f32, out: *mut ResultVoice);
        fn djk_saur_debug_cells(radius: f32, out: *mut DebugCell, cap: i32) -> i32;
        fn djk_saur_debug_path(points: *mut f32, cap: i32) -> i32;
        fn djk_saur_debug_astar(radius: f32, out: *mut DebugCell, cap: i32) -> i32;
        fn djk_saur_hud() -> f32;
    }
    struct Geometry { collision: Arc<AcousticCollision>, surfaces: SurfaceBvh, scratch: SolidTraceScratch, stop: Arc<AtomicBool> }
    unsafe extern "C" fn cancelled(user: *mut c_void) -> i32 {
        i32::from(unsafe { &*user.cast::<Geometry>() }.stop.load(Ordering::Relaxed))
    }
    unsafe extern "C" fn ray(user: *mut c_void, origin: *const f32, direction: *const f32, radius: f32) -> f32 {
        // Pointers are to the three scalar arrays in the C++ stack frame.
        // Catch a host geometry panic rather than unwind through the C ABI.
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let g = unsafe { &mut *user.cast::<Geometry>() };
            if g.stop.load(Ordering::Relaxed) || !radius.is_finite() || radius <= 0.0 { return 0.0; }
            let o = unsafe { std::slice::from_raw_parts(origin,3) };
            let d = unsafe { std::slice::from_raw_parts(direction,3) };
            let from = std::array::from_fn(|i| f64::from(o[i] / SCALE));
            let to = std::array::from_fn(|i| f64::from((o[i] + d[i]*radius) / SCALE));
            let surface = g.surfaces.nearest(from,to,0.0);
            let solid = match g.scratch.trace(&g.collision,from,to) {
                Ok(hits) => hits.iter().map(|h| h.enter).fold(1.0_f64,f64::min),
                Err(_) => return 0.0,
            };
            // A sky surface is an acoustic escape, never a reflective ceiling.
            // Solid brush starts still block, including cells inside the wall.
            let fraction = match surface {
                Some(hit) if hit.flags & ACOUSTIC_SKY != 0 && solid > 0.0 && hit.fraction <= solid + 0.0001 => 1.0,
                Some(hit) => solid.min(hit.fraction),
                None => solid,
            };
            (fraction.clamp(0.0,1.0) as f32)*radius
        })).unwrap_or(0.0)
    }
    fn cache_path(c: &AcousticCollision, m: &AcousticMesh, stop: &AtomicBool) -> Result<PathBuf,String> {
        let mut hash=Sha256::new(); hash.update(b"DJK-SAUERRACT-03/scale-5-32/cell32/rays128/static");
        for p in &m.vertices { for x in p { hash.update(x.to_bits().to_le_bytes()); } }
        for t in &m.triangles[..m.world_triangles()] { for x in t { hash.update(x.to_le_bytes()); } }
        hash.update(&m.acoustic_flags[..m.world_triangles()]);
        for p in &c.planes { for x in p.normal.into_iter().chain([p.distance]) { hash.update(x.to_bits().to_le_bytes()); } }
        for b in &c.brushes { for x in [b.sides.start,b.sides.end,b.shader] { hash.update((x as u64).to_le_bytes()); } }
        for b in &c.brush_sides { for x in [b.plane,b.shader] { hash.update((x as u64).to_le_bytes()); } }
        for s in &c.shaders { hash.update(s.contents.to_le_bytes()); hash.update(s.surface_flags.to_le_bytes()); }
        for m in &c.models { for x in m.mins.into_iter().chain(m.maxs) { hash.update(x.to_bits().to_le_bytes()); } }
        for x in [c.world_brushes.start,c.world_brushes.end] { hash.update((x as u64).to_le_bytes()); }
        for n in &c.collision.nodes { hash.update((n.plane as u64).to_le_bytes()); for x in n.children { hash.update(x.to_le_bytes()); } }
        for l in &c.collision.leaves { for x in [l.brushes.start,l.brushes.end] { hash.update((x as u64).to_le_bytes()); } }
        for &i in &c.collision.leaf_brushes { hash.update((i as u64).to_le_bytes()); }
        if stop.load(Ordering::Relaxed) { return Err("Sauerract cancelled".into()); }
        let root=jka_assets::pk3::installed_dinurdojk_directory().unwrap_or_else(|| std::env::current_exe().unwrap_or_else(|_|PathBuf::from("DinurdoJK.exe")).with_file_name("DinurdoJK"));
        let root=root.join("cache").join("audio").join("sauerract");
        Ok(root.join(format!("{:x}.acg",hash.finalize())))
    }
    fn cpath(p: &std::path::Path)->Result<CString,String> { CString::new(p.to_str().ok_or("non-UTF8 Sauerract cache path")?).map_err(|e|e.to_string()) }
    #[derive(Clone, Copy, Default)]
    struct Voice { id: u64, position: [f32;3], active:u32 }
    struct Request { now: u64, listener:[f32;3], voices:[Voice;MAX_SOURCES] }
    struct Cached { source:[f32;3], listener:[f32;3], now:u64, value:ResultVoice, smoothed:f32, path:Vec<[f32;3]> }
    fn distance(a:[f32;3],b:[f32;3])->f32 { (0..3).map(|i|(a[i]-b[i]).powi(2)).sum::<f32>().sqrt() }
    fn direction(from:[f32;3],to:[f32;3])->[f32;3] { let d=distance(from,to).max(1e-6); std::array::from_fn(|i|(to[i]-from[i])/d) }
    fn dry()->EchoFrame { let mut f=EchoFrame::new(base_slots(0.0,1.0,0.0)); f.slot_gain=[0.0;4]; f }
    pub(crate) struct Runtime {
        stop:Arc<AtomicBool>, tx:mpsc::SyncSender<Request>, results:mpsc::Receiver<Box<EchoFrame>>,
        latest:Box<EchoFrame>, next:u64, rate:u32, last_ids:[u64;MAX_SOURCES],
    }
    impl Drop for Runtime { fn drop(&mut self){self.stop.store(true,Ordering::Release);} }
    impl Runtime {
        pub fn new(input: EchoGeometryInput,rate:u32,status:Arc<WorkerStatus>)->Result<Self,String>{
            let stop=Arc::new(AtomicBool::new(false)); let stopped=stop.clone();
            let (tx,rx)=mpsc::sync_channel(1); let (out,results)=mpsc::sync_channel(1);
            thread::Builder::new().name("sauerract-acoustics".into()).spawn(move||{
                if let Err(e)=run(input,stopped.clone(),rx,out,&status) {
                    if !stopped.load(Ordering::Relaxed) { eprintln!("SAUERRACT: {e}; dry OpenAL 3D"); *status.sauerract_error.lock().unwrap_or_else(|e|e.into_inner())=Some(e); }
                }
            }).map_err(|e|e.to_string())?;
            Ok(Self{stop,tx,results,latest:Box::new(dry()),next:0,rate,last_ids:[0;MAX_SOURCES]})
        }
        pub fn latest(&self)->&EchoFrame { &self.latest }
        pub fn update(&mut self, sequence:u64,frame:&SceneFrame)->&EchoFrame {
            while let Ok(value)=self.results.try_recv(){self.latest=value;}
            let now=sequence.saturating_mul(FRAMES as u64).saturating_mul(1000)/u64::from(self.rate.max(1));
            let ids=std::array::from_fn(|i|if frame.voices[i].active!=0 {frame.voices[i].id} else {0});
            if now>=self.next || ids!=self.last_ids {
                let req=Request{now,listener:frame.listener,voices:std::array::from_fn(|i|{let v=&frame.voices[i]; Voice{id:v.id,position:v.position,active:v.active}})};
                if self.tx.try_send(req).is_ok(){self.next=now.saturating_add(TICK_MS);self.last_ids=ids;}
            }
            self.latest()
        }
    }
    fn run(input:EchoGeometryInput,stop:Arc<AtomicBool>,rx:mpsc::Receiver<Request>,out:mpsc::SyncSender<Box<EchoFrame>>,status:&WorkerStatus)->Result<(),String>{
        let (collision,mesh)=input.load(&||stop.load(Ordering::Relaxed))?;
        let model=collision.models.first().ok_or("no BSP world bounds")?;
        let lo=model.mins.map(|x|x*SCALE);let hi=model.maxs.map(|x|x*SCALE);
        if (0..3).any(|i|!lo[i].is_finite()||!hi[i].is_finite()||lo[i]>=hi[i]||lo[i].abs()>1e7||hi[i].abs()>1e7){return Err("invalid BSP acoustic bounds".into());}
        let cache=cache_path(&collision,&mesh,&stop)?;
        let cache_c=cpath(&cache)?;
        let surfaces=SurfaceBvh::build_range_cancellable(mesh.clone(),0..mesh.world_triangles(),&||stop.load(Ordering::Relaxed)).map_err(str::to_owned)?;
        let mut geometry=Box::new(Geometry{collision,surfaces,scratch:SolidTraceScratch::default(),stop:stop.clone()});
        let user=(&mut *geometry as *mut Geometry).cast::<c_void>();
        println!("SAUERRACT: loading/baking 3D acoustic grid (128 rays/cell, {:.1} JKA units/cell)",CELL);
        let code=unsafe{djk_saur_init(user,ray,lo.as_ptr(),hi.as_ptr(),cache_c.as_ptr(),cancelled)};
        if code<0 {return Err(match code { -2 => "Sauerract grid exceeds 1,000,000 candidate cells", -3 => "Sauerract native bake failed", _ => "Sauerract bake cancelled" }.into());}
        if code==0 && !stop.load(Ordering::Relaxed){
            if let Some(parent)=cache.parent(){let _=fs::create_dir_all(parent);}
            static SERIAL:std::sync::atomic::AtomicU64=std::sync::atomic::AtomicU64::new(0);
            let tmp=cache.with_extension(format!("{}.{}.tmp",std::process::id(),SERIAL.fetch_add(1,Ordering::Relaxed)));
            if let Ok(tmp_c)=cpath(&tmp){
                if unsafe{djk_saur_save(tmp_c.as_ptr())}!=0 && !stop.load(Ordering::Relaxed){let _=fs::rename(&tmp,&cache);}
                let _=fs::remove_file(&tmp);
            }
        }
        let total=unsafe{djk_saur_count()}.max(0) as usize;
        println!("SAUERRACT: {} {} acoustic voxels",if code==1 {"loaded"} else {"baked"},total);
        status.sauerract_ready.store(true,Ordering::Release);
        let mut cache_voices=HashMap::<u64,Cached>::new(); let mut last_now=0;
        while let Ok(mut req)=rx.recv(){
            if stop.load(Ordering::Relaxed){break;}
            while let Ok(new)=rx.try_recv(){req=new;}
            let debug=crate::eal_worker::sauerract_debug_mask();
            let debug_paths=debug&4!=0;
            let mut result=Box::new(dry());
            let p=req.listener.map(|x|x*SCALE);
            let now=req.now.min(i32::MAX as u64) as i32;
            let mut slot=result.slots[0];
            let baked=unsafe{djk_saur_update(p.as_ptr(),now,&mut slot)}!=0;
            if baked{result.slots[0]=slot;result.slot_gain=[1.0,0.0,0.0,0.0];}
            else{result.slot_gain=[0.0;4];}
            result.direction_smoothing=0.25;
            result.disable_authored_diffraction=1;
            result.update_draining_sources=1;
            let elapsed=req.now.saturating_sub(last_now).clamp(1,250) as f32;last_now=req.now;
            let blend=(elapsed/250.0).min(1.0);
            let mut path_count=0; let mut dbg=DebugSnapshot{total_cells:total,cell_size:CELL,astar_size:CELL,ready:true,cache_hit:code==1,..Default::default()};
            cache_voices.retain(|id,_|req.voices.iter().any(|v|v.active!=0&&v.id==*id));
            let mut order: Vec<usize>=(0..MAX_SOURCES).filter(|&i| req.voices[i].active!=0).collect();
            order.sort_by_key(|&i| cache_voices.get(&req.voices[i].id).map_or(0,|c|c.now));
            for i in order {
                let v=&req.voices[i];
                if v.active==0||v.id==0{continue;}
                let mut voice=EchoVoice{id:v.id,direct_gain:1.0,direct_cutoff:1.0,send_cutoff:[1.0;4],..Default::default()};
                if v.active==3 {voice.direct_gain=0.0; if baked{voice.send_gain[0]=unsafe{djk_saur_hud()};} result.voices[i]=voice;continue;}
                let refresh=cache_voices.get(&v.id).is_none_or(|c| (debug_paths&&c.path.is_empty()&&c.value.path!=0) || req.now.saturating_sub(c.now)>=100 && (distance(c.source,v.position)>CACHE_MOVE||distance(c.listener,req.listener)>CACHE_MOVE || (c.value.direct<0.999 && c.value.path==0 && req.now.saturating_sub(c.now)>=250)));
                if refresh {
                    let mut value=ResultVoice::default(); let pos=v.position.map(|x|x*SCALE);
                    unsafe{djk_saur_source(pos.as_ptr(),&mut value)};
                    let mut path=Vec::new();
                    if debug_paths && value.path!=0 {path.resize(256,[0.0;3]);let n=unsafe{djk_saur_debug_path(path.as_mut_ptr().cast(),256)}.clamp(0,256) as usize;path.truncate(n);for p in &mut path{*p=p.map(|x|x/SCALE);}}
                    let smoothed=cache_voices.get(&v.id).map_or(value.direct,|c|c.smoothed);
                    cache_voices.insert(v.id,Cached{source:v.position,listener:req.listener,now:req.now,value,smoothed,path});
                }
                let c=cache_voices.get_mut(&v.id).unwrap();
                c.smoothed+=(c.value.direct-c.smoothed)*blend;
                voice.direct_gain=c.smoothed.clamp(0.0,1.0);voice.direct_cutoff=c.value.hf.clamp(0.0,1.0);
                // Keep game attenuation. The 0.35 baseline gives the baked
                // room a send for visible sounds; obstructed paths retain
                // the upstream path-dependent reverb and secondary dry voice.
                if baked{voice.send_gain[0]=c.value.send.max(0.35).clamp(0.0,1.0);}
                if c.value.path!=0 && path_count<ECHO_PATHS{
                    let apparent=c.value.apparent.map(|x|x/SCALE);
                    result.paths[path_count]=EchoPath{direction:direction(req.listener,apparent),gain:(c.smoothed*c.value.virtual_gain).clamp(0.0,1.0),cutoff:c.value.virtual_hf.clamp(0.0,1.0),delay:0.0};
                    voice.paths=1;voice.path_start=path_count as u32;path_count+=1;
                    if debug_paths&&!c.path.is_empty(){dbg.paths.push(c.path.clone());}
                }
                result.voices[i]=voice;
            }
            if debug!=0 {
                if debug&32!=0 {
                dbg.cells.resize(4096,DebugCell::default());
                let n=unsafe{djk_saur_debug_cells(DEBUG_RADIUS,dbg.cells.as_mut_ptr(),4096)}.clamp(0,4096) as usize;dbg.cells.truncate(n);
                }
                if debug&8!=0 {
                dbg.astar_cells.resize(2048,DebugCell::default());
                let n=unsafe{djk_saur_debug_astar(DEBUG_RADIUS,dbg.astar_cells.as_mut_ptr(),2048)}.clamp(0,2048) as usize;dbg.astar_cells.truncate(n);
                }
                for cell in dbg.cells.iter_mut().chain(&mut dbg.astar_cells){cell.center=cell.center.map(|x|x/SCALE);}
                if let Ok(mut state)=status.sauerract_debug.try_lock(){*state=Some(Arc::new(dbg));}
            } else if let Ok(mut state)=status.sauerract_debug.try_lock(){*state=None;}
            match out.try_send(result){Ok(())|Err(mpsc::TrySendError::Full(_))=>{},Err(mpsc::TrySendError::Disconnected(_))=>break}
        }
        Ok(())
    }
}
#[cfg(windows)]
pub(crate) use implementation::Runtime;
