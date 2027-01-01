//! Capture admission. Only the newest desired frozen key may reach BSP display; the existing
//! displayed cube is retained by Display until install. Captured skies are never written to disk.
use super::capture::{CaptureKey,Cube};
#[derive(Clone,Debug,PartialEq,Eq)]enum Status{Idle,Wanted,Generating,Published}
pub struct Owner {desired:Option<CaptureKey>,status:Status,published:Option<CaptureKey>,diagnostic:Option<String>}
impl Default for Owner{fn default()->Self{Self{desired:None,status:Status::Idle,published:None,diagnostic:None}}}
impl Owner{
    /// A new setting supersedes the old request, not its displayed texture.
    pub fn desire(&mut self,key:Option<CaptureKey>){
        if self.desired==key{return;}
        self.status=if key.is_none(){Status::Idle}else if key==self.published{Status::Published}else{Status::Wanted};self.desired=key;
    }
    /// The desired key is not generating yet: the next `poll` asks for it.
    pub(super) fn waiting(&self)->bool{self.status==Status::Wanted}
    pub fn desired(&self)->Option<&CaptureKey>{self.desired.as_ref()}
    pub fn diagnostic(&mut self)->Option<String>{self.diagnostic.take()}
    /// The key to generate, emitted exactly once.
    pub fn poll(&mut self)->Option<CaptureKey>{
        if self.status!=Status::Wanted{return None;}
        self.status=Status::Generating;self.desired.clone()
    }
    /// Called by the host after Generation::finish, never on partially filled captures. No stale
    /// result replaces the displayed cube.
    pub fn generated(&mut self,cube:Cube)->Option<Cube>{
        if self.desired.as_ref()!=Some(&cube.key)||self.status!=Status::Generating{return None;}
        self.published=Some(cube.key.clone());self.status=Status::Published;Some(cube)
    }
    /// Stop retry storms on failed native shaders. Host may explicitly retry
    /// the same key or change settings. The old display remains untouched.
    pub fn generation_failed(&mut self,key:&CaptureKey,error:String){if self.desired.as_ref()==Some(key)&&self.status==Status::Generating{self.diagnostic=Some(error);}}
    pub fn retry(&mut self){if self.status==Status::Generating{self.status=Status::Wanted;}}
}
#[cfg(test)]mod tests{
    use super::*;
    fn key(n:u8)->CaptureKey{CaptureKey{scene_digest:[n;32],size:32,pre_exposure_bits:1f32.to_bits(),eye_bits:[0;3]}}
    #[test]fn newest_key_is_generated_once_and_the_shown_one_is_not(){let mut o=Owner::default();o.desire(Some(key(1)));o.desire(Some(key(2)));assert_eq!(o.poll(),Some(key(2)));assert_eq!(o.poll(),None);o.published=Some(key(1));o.desire(Some(key(1)));assert_eq!(o.status,Status::Published);assert_eq!(o.poll(),None);}
}
