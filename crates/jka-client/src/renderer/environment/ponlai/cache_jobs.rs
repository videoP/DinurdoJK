//! Disk I/O and integrity hashing are not render-thread work. One outstanding
//! lookup or save, and one outstanding GPU readback. The scene owner coalesces
//! time slider changes and compares the returned key against the desired key.
use super::{capture::{CaptureKey,Cube},disk_cache::{Payload,Readback}};
use std::{path::PathBuf,sync::mpsc::{self,Receiver,TryRecvError}};

pub enum Event { Loaded(CaptureKey,Result<Option<Payload>,String>), Saved(CaptureKey,Result<(),String>) }
pub struct CacheJobs {root:PathBuf,io:Option<Receiver<Event>>,readback:Option<Readback>}
impl CacheJobs {
    pub fn new(root:PathBuf)->Self{Self{root,io:None,readback:None}}
    pub fn busy(&self)->bool{self.io.is_some()||self.readback.is_some()}
    pub fn lookup(&mut self,key:CaptureKey)->Result<bool,String>{
        if self.busy(){return Ok(false);}
        let root=self.root.clone();let (tx,rx)=mpsc::sync_channel(1);
        std::thread::Builder::new().name("ponlai-cache-load".into()).spawn(move||{let result=Payload::load(&root,&key);let _=tx.send(Event::Loaded(key,result));}).map_err(|e|e.to_string())?;
        self.io=Some(rx);Ok(true)
    }
    /// Submit once after the capture completion callback, not during a face.
    pub fn save_cube(&mut self,device:&wgpu::Device,queue:&wgpu::Queue,cube:&Cube)->Result<bool,String>{
        if self.busy(){return Ok(false);}
        self.readback=Some(Readback::start(device,queue,cube)?);Ok(true)
    }
    /// Call after the engine's normal device poll. Never waits for disk or GPU.
    pub fn poll(&mut self)->Result<Option<Event>,String>{
        if let Some(rx)=&self.io{
            match rx.try_recv(){Ok(event)=>{self.io=None;return Ok(Some(event));},Err(TryRecvError::Empty)=>return Ok(None),Err(TryRecvError::Disconnected)=>{self.io=None;return Err("Ponlai cache worker stopped".into());}}
        }
        if let Some(ticket)=&mut self.readback{
            let payload=match ticket.try_take(){Ok(None)=>return Ok(None),Ok(Some(payload))=>payload,Err(e)=>{self.readback=None;return Err(e);}};
            self.readback=None;let key=payload.key().clone();let root=self.root.clone();let(tx,rx)=mpsc::sync_channel(1);
            std::thread::Builder::new().name("ponlai-cache-save".into()).spawn(move||{let result=payload.save(&root);let _=tx.send(Event::Saved(key,result));}).map_err(|e|e.to_string())?;
            self.io=Some(rx);
        }
        Ok(None)
    }
}
