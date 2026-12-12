//! Session-only bake benchmark coordination. No benchmark lighting cache is persisted.
use std::sync::{Mutex, atomic::{AtomicU64, Ordering}};
#[derive(Clone, Copy, Debug)]
pub(crate) struct Scope(pub glam::Mat4);
impl Scope {
    // Conservative homogeneous frustum test, with a guard band for edges.
    pub(crate) fn includes(self, points: &[[f32;3]]) -> bool {
        if points.len()==1 {
            let p=self.0 * glam::Vec3::from_array(points[0]).extend(1.0);
            let w=p.w.abs()*1.15+32.0;
            return p.x.abs()<=w && p.y.abs()<=w && p.w>=-32.0 && p.z<=p.w+32.0;
        }
        !(0..6).any(|plane| points.iter().all(|point| {
            let p=self.0 * glam::Vec3::from_array(*point).extend(1.0);
            let w = p.w.abs()*1.15 + 32.0;
            match plane {0=>p.x < -w,1=>p.x>w,2=>p.y < -w,3=>p.y>w,4=>p.w < -32.0, _=>p.z>p.w+32.0}
        }))
    }
}
static SCOPE: Mutex<Option<Scope>> = Mutex::new(None);
static GI_RUN: AtomicU64 = AtomicU64::new(0);
static SEQUENCE: AtomicU64 = AtomicU64::new(1);
static READY: AtomicU64 = AtomicU64::new(0);
static FAILED: AtomicU64 = AtomicU64::new(0);
pub(crate) fn set_scope(scope:Option<Scope>) { *SCOPE.lock().unwrap_or_else(|e|e.into_inner())=scope; }
pub(crate) fn scope()->Option<Scope>{*SCOPE.lock().unwrap_or_else(|e|e.into_inner())}
pub(crate) fn gi_run()->u64{GI_RUN.load(Ordering::Acquire)}
pub(crate) fn next_gi()->u64{let n=SEQUENCE.fetch_add(1,Ordering::Relaxed)|(1u64<<63);GI_RUN.store(n,Ordering::Release);n}
pub(crate) fn clear_gi(){GI_RUN.store(0,Ordering::Release);}
pub(crate) fn reset_ready(){READY.store(0,Ordering::Release);FAILED.store(0,Ordering::Release);}
pub(crate) fn ready(run:u64){if run!=0 {READY.store(run,Ordering::Release);}}
pub(crate) fn fail(run:u64){if run!=0 {FAILED.store(run,Ordering::Release);}}
pub(crate) fn is_ready(run:u64)->bool{run!=0 && READY.load(Ordering::Acquire)==run}
pub(crate) fn is_failed(run:u64)->bool{run!=0 && FAILED.load(Ordering::Acquire)==run}

// Only the sky validation job uses this sidecar; keep it generation-scoped.
static SKY_REPORT: Mutex<Option<(u64, std::path::PathBuf)>> = Mutex::new(None);
pub(crate) fn set_sky_report(run:u64,path:std::path::PathBuf) { *SKY_REPORT.lock().unwrap_or_else(|e|e.into_inner())=Some((run,path)); }
pub(crate) fn clear_sky_report() { *SKY_REPORT.lock().unwrap_or_else(|e|e.into_inner())=None; }
pub(crate) fn write_sky_report(run:u64,lines:&[String]) {
    let path=SKY_REPORT.lock().unwrap_or_else(|e|e.into_inner()).as_ref().filter(|(generation,_)|*generation==run).map(|(_,path)|path.clone());
    if let Some(path)=path {if let Err(e)=std::fs::write(&path,lines.join("\n")+"\n") {eprintln!("[SKY BENCH] report {}: {e}",path.display());} else {println!("[SKY BENCH] report: {}",path.display());}}
}

// Each direct benchmark generation owns a different timing sidecar. Cancelled
// generations cannot overwrite the next preset's report.
static DIRECT_REPORT: Mutex<Option<(u64, std::path::PathBuf)>> = Mutex::new(None);
pub(crate) fn set_direct_report(run:u64,path:std::path::PathBuf) {
    *DIRECT_REPORT.lock().unwrap_or_else(|e|e.into_inner())=Some((run,path));
}
pub(crate) fn clear_direct_report() { *DIRECT_REPORT.lock().unwrap_or_else(|e|e.into_inner())=None; }
pub(crate) fn write_direct_report(run:u64,lines:&[String]) {
    let path=DIRECT_REPORT.lock().unwrap_or_else(|e|e.into_inner()).as_ref().filter(|(generation,_)|*generation==run).map(|(_,path)|path.clone());
    if let Some(path)=path {if let Err(e)=std::fs::write(&path,lines.join("\n")+"\n") {eprintln!("[DIRECT BENCH] report {}: {e}",path.display());} else {println!("[DIRECT BENCH] report: {}",path.display());}}
}


// GI benchmark-only counters. Scheduled work is deliberately distinguished
// from executed rays (adaptive kernels may skip paths; visibility queries vary).
#[derive(Default,Clone)]
struct GiStage {
    wall_s:f64, visits:u64, dispatches:u64, readbacks:u64, bytes:u64,
    work:u64, gpu_samples:u64, gpu_ms:f64, max_gpu_ms:f64, max_allowance:u32,
}
#[derive(Clone)]
struct GiReport {
    run:u64, stages:std::collections::BTreeMap<&'static str,GiStage>,
    last_stage:Option<(&'static str,std::time::Instant)>, notes:Vec<String>,
}
static GI_REPORT:Mutex<Option<GiReport>>=Mutex::new(None);
pub(crate) fn begin_gi_report(run:u64) {
    *GI_REPORT.lock().unwrap_or_else(|e|e.into_inner())=Some(GiReport{run,stages:Default::default(),last_stage:None,notes:Vec::new()});
}
fn with_gi_report(run:u64,f:impl FnOnce(&mut GiReport)) {
    if run==0{return;}
    let mut guard=GI_REPORT.lock().unwrap_or_else(|e|e.into_inner());
    if let Some(r)=guard.as_mut().filter(|r|r.run==run){f(r);}
}
pub(crate) fn gi_stage(run:u64,stage:&'static str){
    let stage=if stage=="WORLD GI: PREVIEW"{"WORLD GI: BAKING"}else{stage};
    with_gi_report(run,|r|{
        let now=std::time::Instant::now();
        if let Some((old,started))=r.last_stage {
            if old==stage{return;}
            r.stages.entry(old).or_default().wall_s+=now.duration_since(started).as_secs_f64();
        }
        r.last_stage=if stage=="WORLD GI: RESIDENT"{None}else{Some((stage,now))};r.stages.entry(stage).or_default().visits+=1;
    });
}
pub(crate) fn gi_work(run:u64,stage:&'static str,dispatches:u64,work:u64,readbacks:u64,bytes:u64){
    with_gi_report(run,|r|{let s=r.stages.entry(stage).or_default();s.dispatches+=dispatches;s.work+=work;s.readbacks+=readbacks;s.bytes+=bytes;});
}
pub(crate) fn gi_note(run:u64,note:impl FnOnce()->String){with_gi_report(run,|r|r.notes.push(note()));}
pub(crate) fn gi_gpu(run:u64,stage:&'static str,allowance:u32,ms:f64){
    with_gi_report(run,|r|{let s=r.stages.entry(stage).or_default();s.gpu_samples+=1;s.gpu_ms+=ms;s.max_gpu_ms=s.max_gpu_ms.max(ms);s.max_allowance=s.max_allowance.max(allowance);});
}
pub(crate) fn finish_gi_report(run:u64,path:&std::path::Path)->std::io::Result<()> {
    let mut guard=GI_REPORT.lock().unwrap_or_else(|e|e.into_inner());
    if !guard.as_ref().is_some_and(|r|r.run==run){return Ok(());}
    let r=guard.take().unwrap();drop(guard);
    write_gi_report(r,path)
}
pub(crate) fn snapshot_gi_report(run:u64,path:&std::path::Path)->std::io::Result<()> {
    let r=GI_REPORT.lock().unwrap_or_else(|e|e.into_inner()).as_ref().filter(|r|r.run==run).cloned();
    if let Some(r)=r{write_gi_report(r,path)}else{Ok(())}
}
fn write_gi_report(mut r:GiReport,path:&std::path::Path)->std::io::Result<()> {
    if let Some((stage,started))=r.last_stage.take(){r.stages.entry(stage).or_default().wall_s+=started.elapsed().as_secs_f64();}
    use std::fmt::Write;
    let mut out=String::from("GI benchmark stage report\nWall seconds include scheduling/IO and are not GPU times. GPU samples use foreground-frame timestamps; missing samples are not zero GPU cost. Max GPU ms is a whole measured GI batch, not an individual dispatch. Work units: transport nodes or receiver/probe windows, not ray queries. Readback bytes are scheduled payload bytes, not driver memory. GPU timings include visible unpaced benchmark frames but omit hidden frames, unsupported timestamp devices and dropped samples; no hardware occupancy or exact secondary/shadow-ray count is claimed. Stage wall time ends at residency (not screenshot capture).\n");
    for note in r.notes{let _=writeln!(out,"{note}");}
    let _=writeln!(out,"stage,wall_s,visits,dispatches,scheduled_work_units,readbacks,readback_bytes,gpu_samples,sampled_gpu_ms,max_sampled_gpu_batch_ms,max_sampled_allowance");
    for (name,s) in r.stages{let _=writeln!(out,"{name},{:.3},{},{},{},{},{},{},{:.3},{:.3},{}",s.wall_s,s.visits,s.dispatches,s.work,s.readbacks,s.bytes,s.gpu_samples,s.gpu_ms,s.max_gpu_ms,s.max_allowance);}
    std::fs::write(path,out)
}
