//! Cache-first admission. Only the newest desired frozen key may reach BSP
//! display; the existing displayed cube is retained by Display until install.
use std::path::PathBuf;
use super::{cache_jobs::{CacheJobs,Event},capture::{CaptureKey,Cube}};
#[derive(Clone,Debug,PartialEq,Eq)]enum Status{Unrequested,Lookup,Miss,Generating,Published}
pub enum Action{Idle,Generate(CaptureKey),Install(Cube)}
pub struct Owner {jobs:CacheJobs,desired:Option<CaptureKey>,status:Status,published:Option<CaptureKey>,diagnostic:Option<String>,
    /// False for a drag preview: generate directly, never read or write the disk cache.
    save:bool}
impl Owner{
    pub fn new(root:PathBuf)->Self{Self{jobs:CacheJobs::new(root),desired:None,status:Status::Unrequested,published:None,diagnostic:None,save:true}}
    /// A new setting supersedes the old request, not its displayed texture.
    /// In-flight disk work remains bounded; late results cannot be published.
    /// A drag preview: skip the disk lookup (Miss) and the save.
    pub fn desire_uncached(&mut self,key:CaptureKey){
        if self.desired.as_ref()==Some(&key){return;}
        self.status=if Some(&key)==self.published.as_ref(){Status::Published}else{Status::Miss};self.desired=Some(key);self.save=false;
    }
    pub fn desire(&mut self,key:Option<CaptureKey>){
        if self.desired==key{return;}
        self.save=true;
        self.status=if key.is_some()&&key==self.published{Status::Published}else{Status::Unrequested};self.desired=key;
    }
    pub(super) fn io_pending(&self)->bool{self.jobs.busy()}
    pub(super) fn lookup_pending(&self)->bool{self.desired.is_some()&&matches!(self.status,Status::Unrequested|Status::Lookup)}
    pub fn desired(&self)->Option<&CaptureKey>{self.desired.as_ref()}
    pub fn diagnostic(&mut self)->Option<String>{self.diagnostic.take()}
    /// Called on a device/display reset: a recorded key alone is not a texture.
    pub fn invalidate_display(&mut self){self.published=None;if self.status==Status::Published{self.status=Status::Unrequested;}}
    /// Poll after the engine's normal device poll. A hit uploads the cube without
    /// constructing any atmosphere/cloud pipelines. A miss is emitted exactly once.
    pub fn poll(&mut self,device:&wgpu::Device,queue:&wgpu::Queue)->Result<Action,String>{
        match self.jobs.poll(){
            Ok(Some(Event::Loaded(key,result))) if self.desired.as_ref()==Some(&key)&&self.status==Status::Lookup=>{
                match result{
                    Ok(Some(payload))=>match payload.upload(device,queue){Ok(cube)=>{self.status=Status::Published;self.published=Some(key);return Ok(Action::Install(cube));},Err(e)=>self.diagnostic=Some(e)},
                    Ok(None)=>{},Err(e)=>self.diagnostic=Some(e),
                }self.status=Status::Miss;
            },
            Ok(Some(Event::Saved(_,Err(e))))=>self.diagnostic=Some(e),
            Ok(_)=>{},Err(e)=>{self.diagnostic=Some(e);if self.status==Status::Lookup{self.status=Status::Miss;}}
        }
        let Some(key)=self.desired.clone()else{return Ok(Action::Idle)};
        match self.status{
            Status::Unrequested if !self.jobs.busy()=>{if self.jobs.lookup(key)?{self.status=Status::Lookup;}},
            Status::Miss=>{self.status=Status::Generating;return Ok(Action::Generate(key));},
            _=>{}
        }Ok(Action::Idle)
    }
    /// Called by the host after Generation::finish, never on partially filled
    /// captures. Save before returning ownership; cache failure does not hide
    /// an otherwise completed sky. No stale result replaces the displayed cube.
    pub fn generated(&mut self,device:&wgpu::Device,queue:&wgpu::Queue,cube:Cube)->Option<Cube>{
        if self.desired.as_ref()!=Some(&cube.key)||self.status!=Status::Generating{return None;}
        if self.save{match self.jobs.save_cube(device,queue,&cube){Ok(true)=>{},Ok(false)=>self.diagnostic=Some("Ponlai cache busy: completed cube will not be saved".into()),Err(e)=>self.diagnostic=Some(e)}}
        self.published=Some(cube.key.clone());self.status=Status::Published;Some(cube)
    }
    /// Stop retry storms on failed native shaders. Host may explicitly retry
    /// the same key or change settings. The old display remains untouched.
    pub fn generation_failed(&mut self,key:&CaptureKey,error:String){if self.desired.as_ref()==Some(key)&&self.status==Status::Generating{self.diagnostic=Some(error);}}
    pub fn retry(&mut self){if self.status==Status::Generating{self.status=Status::Miss;}}
}
#[cfg(test)]mod tests{
    use super::*;
    fn key(n:u8)->CaptureKey{CaptureKey{scene_digest:[n;32],size:32,pre_exposure_bits:1f32.to_bits(),eye_bits:[0;3]}}
    #[test]fn desired_replaces_stale_lookup_and_preserves_current_display(){let mut o=Owner::new(PathBuf::new());o.desire(Some(key(1)));o.status=Status::Lookup;o.desire(Some(key(2)));assert_eq!(o.status,Status::Unrequested);o.published=Some(key(1));o.desire(Some(key(1)));assert_eq!(o.status,Status::Published);o.invalidate_display();assert_eq!(o.status,Status::Unrequested);}
}
