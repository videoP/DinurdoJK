//! Lossless visible-dome cache. CPU disk I/O belongs on a worker; GPU readback
//! is polled and never waits for device idle. Payload is original FP16 radiance
//! (including pre-exposure), not a tone-mapped approximation.
use super::capture::{CaptureKey,Cube};
use sha2::{Digest,Sha256};
use std::{fs::{self,File,OpenOptions},io::{Read,Write},path::{Path,PathBuf},sync::{Arc,atomic::{AtomicU8,Ordering}}};

// Bump whenever the cube layout, rendering semantics or serialized header change.
const MAGIC:&[u8;8]=b"PONCUB03";
const METER_BYTES:usize=16;
const HEADER:usize=8+32+4+4+12+32;
const MAX_SIZE:u32=4096;
fn payload_len(size:u32)->Result<usize,String>{
    if !(1..=MAX_SIZE).contains(&size){return Err("Ponlai cache face size out of range".into());}
    Ok(size as usize*size as usize*6*8+METER_BYTES)
}
fn key_bytes(key:&CaptureKey)->Vec<u8>{
    let mut b=Vec::with_capacity(60);b.extend_from_slice(MAGIC);b.extend_from_slice(&key.scene_digest);
    b.extend_from_slice(&key.size.to_le_bytes());b.extend_from_slice(&key.pre_exposure_bits.to_le_bytes());
    for x in key.eye_bits{b.extend_from_slice(&x.to_le_bytes());}b
}
fn validate_key(key:&CaptureKey)->Result<usize,String>{
    let n=payload_len(key.size)?;let p=f32::from_bits(key.pre_exposure_bits);
    if !p.is_finite()||p<=0.||!p.recip().is_finite()||key.eye_bits.iter().any(|&x|!f32::from_bits(x).is_finite()) {return Err("invalid Ponlai cache key".into());}
    Ok(n)
}
/// Includes the full frozen scene digest, size, exposure, origin and layout version.
/// Caller passes the existing engine cache root; sky and cloud backends must be in scene_digest.
pub fn path(root:&Path,key:&CaptureKey)->PathBuf{
    let digest=Sha256::digest(key_bytes(key));let name=digest.iter().map(|b|format!("{b:02x}")).collect::<String>();
    root.join("sky").join("ponlai").join(format!("{name}.cube16"))
}
/// Exact bytes in WGPU cube-layer order, top-left origin, RGBA16F little endian.
pub struct Payload{key:CaptureKey,bytes:Vec<u8>}
impl Payload{
    pub fn key(&self)->&CaptureKey{&self.key}
    fn new(key:CaptureKey,bytes:Vec<u8>)->Result<Self,String>{
        if bytes.len()!=validate_key(&key)?{return Err("invalid Ponlai cache payload length".into());}
        let meter=&bytes[bytes.len()-METER_BYTES..];
        if meter.chunks_exact(4).any(|v|!f32::from_le_bytes(v.try_into().unwrap()).is_finite()){return Err("nonfinite Ponlai cache irradiance".into());}Ok(Self{key,bytes})
    }
    /// Worker only. A bad entry is an error, never a successful stale sky.
    pub fn load(root:&Path,key:&CaptureKey)->Result<Option<Self>,String>{
        let n=validate_key(key)?;let mut f=match File::open(path(root,key)){Ok(f)=>f,Err(e) if e.kind()==std::io::ErrorKind::NotFound=>return Ok(None),Err(e)=>return Err(e.to_string())};
        if f.metadata().map_err(|e|e.to_string())?.len()!=(HEADER+n) as u64{return Err("Ponlai cache size mismatch".into());}
        let mut header=[0u8;HEADER];f.read_exact(&mut header).map_err(|e|e.to_string())?;
        if header[..HEADER-32]!=key_bytes(key){return Err("Ponlai cache identity mismatch".into());}
        let mut bytes=vec![0;n];f.read_exact(&mut bytes).map_err(|e|e.to_string())?;
        if Sha256::digest(&bytes)[..]!=header[HEADER-32..]{return Err("Ponlai cache checksum mismatch".into());}
        Self::new(key.clone(),bytes).map(Some)
    }
    /// Worker only. Atomic publication: a truncated or interrupted write is not a cache hit.
    pub fn save(&self,root:&Path)->Result<(),String>{
        let dest=path(root,&self.key);let dir=dest.parent().ok_or("invalid Ponlai cache path")?;
        fs::create_dir_all(dir).map_err(|e|e.to_string())?;
        static NEXT:std::sync::atomic::AtomicU64=std::sync::atomic::AtomicU64::new(0);
        let (mut f,tmp)=loop{
            let tmp=dest.with_extension(format!("tmp-{}-{}",std::process::id(),NEXT.fetch_add(1,Ordering::Relaxed)));
            match OpenOptions::new().create_new(true).write(true).open(&tmp){Ok(f)=>break (f,tmp),Err(e) if e.kind()==std::io::ErrorKind::AlreadyExists=>continue,Err(e)=>return Err(e.to_string())}
        };
        let result=(||->std::io::Result<()>{f.write_all(&key_bytes(&self.key))?;f.write_all(&Sha256::digest(&self.bytes))?;f.write_all(&self.bytes)?;f.sync_all()?;drop(f);fs::rename(&tmp,&dest)})();
        // On Windows an existing same-key cache may prevent replacement. Verify the winner.
        if let Err(e)=result{let _=fs::remove_file(&tmp);if Self::load(root,&self.key).ok().flatten().is_some(){return Ok(());}return Err(e.to_string());}Ok(())
    }
    /// Upload on render owner; no atmospheric/cloud pipelines are needed for a hit.
    pub fn upload(self,device:&wgpu::Device,queue:&wgpu::Queue)->Result<Cube,String>{
        let n=self.key.size;if n>device.limits().max_texture_dimension_2d||device.limits().max_texture_array_layers<6{return Err("Ponlai cache exceeds GPU limits".into());}
        let cube=Cube::new(device,self.key);
        queue.write_texture(wgpu::TexelCopyTextureInfo{texture:&cube.texture,mip_level:0,origin:wgpu::Origin3d::ZERO,aspect:wgpu::TextureAspect::All},&self.bytes[..self.bytes.len()-METER_BYTES],wgpu::TexelCopyBufferLayout{offset:0,bytes_per_row:Some(n*8),rows_per_image:Some(n)},wgpu::Extent3d{width:n,height:n,depth_or_array_layers:6});
        queue.write_texture(cube.irradiance_texture.as_image_copy(),&self.bytes[self.bytes.len()-METER_BYTES..],wgpu::TexelCopyBufferLayout{offset:0,bytes_per_row:None,rows_per_image:None},wgpu::Extent3d{width:1,height:1,depth_or_array_layers:1});Ok(cube)
    }
}
/// Bounded one-capture readback ticket. Drop superseded tickets instead of blocking.
pub struct Readback{key:CaptureKey,buffer:wgpu::Buffer,row:u32,state:Arc<AtomicU8>,worker:Option<std::sync::mpsc::Receiver<Result<Payload,String>>>}
impl Readback{
    pub fn start(device:&wgpu::Device,queue:&wgpu::Queue,cube:&Cube)->Result<Self,String>{
        validate_key(&cube.key)?;let n=cube.key.size;let row=(n*8).div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT)*wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let meter_offset=u64::from(row)*u64::from(n)*6;let size=meter_offset+u64::from(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);if size>device.limits().max_buffer_size{return Err("Ponlai readback exceeds GPU buffer limit".into());}
        let buffer=device.create_buffer(&wgpu::BufferDescriptor{label:Some("Ponlai cube cache readback"),size,usage:wgpu::BufferUsages::MAP_READ|wgpu::BufferUsages::COPY_DST,mapped_at_creation:false});
        let mut encoder=device.create_command_encoder(&wgpu::CommandEncoderDescriptor{label:Some("Ponlai cube cache copy")});
        encoder.copy_texture_to_buffer(cube.texture.as_image_copy(),wgpu::TexelCopyBufferInfo{buffer:&buffer,layout:wgpu::TexelCopyBufferLayout{offset:0,bytes_per_row:Some(row),rows_per_image:Some(n)}},wgpu::Extent3d{width:n,height:n,depth_or_array_layers:6});
        encoder.copy_texture_to_buffer(cube.irradiance_texture.as_image_copy(),wgpu::TexelCopyBufferInfo{buffer:&buffer,layout:wgpu::TexelCopyBufferLayout{offset:meter_offset,bytes_per_row:None,rows_per_image:None}},wgpu::Extent3d{width:1,height:1,depth_or_array_layers:1});queue.submit([encoder.finish()]);
        let state=Arc::new(AtomicU8::new(0));let flag=state.clone();buffer.slice(..).map_async(wgpu::MapMode::Read,move|r|flag.store(if r.is_ok(){1}else{2},Ordering::Release));
        Ok(Self{key:cube.key.clone(),buffer,row,state,worker:None})
    }
    /// After regular nonblocking device polling. None = pending. Consume exactly once.
    /// A potentially hundreds-of-MiB row copy never runs on the render owner.
    pub fn try_take(&mut self)->Result<Option<Payload>,String>{
        use std::sync::mpsc::{self,TryRecvError};
        if let Some(rx)=self.worker.as_ref(){
            let result=match rx.try_recv(){Ok(result)=>result,Err(TryRecvError::Empty)=>return Ok(None),Err(TryRecvError::Disconnected)=>Err("Ponlai cube packing worker stopped".into())};
            self.worker=None;self.state.store(3,Ordering::Release);return result.map(Some);
        }
        match self.state.load(Ordering::Acquire){0=>return Ok(None),1=>{},_=>return Err("Ponlai readback failed or consumed".into())}
        let key=self.key.clone();let buffer=self.buffer.clone();let row=self.row as usize;
        let (tx,rx)=mpsc::sync_channel(1);
        // Mapping completed; the worker owns its buffer handle until the copy and unmap.
        // Dropping a superseded ticket cannot publish the worker's payload.
        std::thread::Builder::new().name("ponlai-cache-pack".into()).spawn(move||{
            let result=match buffer.slice(..).get_mapped_range(){Ok(data)=>pack_mapped(&key,row,&data),Err(e)=>Err(format!("Ponlai cache readback map: {e:?}"))};
            buffer.unmap();let _=tx.send(result);
        }).map_err(|e|format!("Ponlai cache packing worker: {e}"))?;
        self.state.store(4,Ordering::Release);self.worker=Some(rx);Ok(None)
    }

}
/// Remove GPU row padding while preserving the original layer order and irradiance bytes.
/// Called on a worker after mapping, not from the renderer's frame loop.
fn pack_mapped(key:&CaptureKey,row:usize,data:&[u8])->Result<Payload,String>{
    let n=key.size as usize;let len=validate_key(key)?;
    let offset=row.checked_mul(n).and_then(|v|v.checked_mul(6)).ok_or("Ponlai readback row overflow")?;
    let end=offset.checked_add(METER_BYTES).ok_or("Ponlai readback meter overflow")?;
    if row<n*8||end>data.len(){return Err("Ponlai readback row/meter out of bounds".into());}
    let mut bytes=Vec::with_capacity(len);
    for r in data[..offset].chunks_exact(row){bytes.extend_from_slice(&r[..n*8]);}
    bytes.extend_from_slice(&data[offset..end]);Payload::new(key.clone(),bytes)
}

#[cfg(test)]mod tests{
    use super::*;
    fn key()->CaptureKey{CaptureKey{scene_digest:[9;32],size:3,pre_exposure_bits:4f32.to_bits(),eye_bits:[0;3]}}
    #[test]fn padded_rows_and_meter_are_lossless(){
        let k=key();let n=k.size as usize;let stride=256;let offset=stride*n*6;
        let mut data=vec![0xcc;offset+256];let mut expect=vec![];
        for i in 0..n*6{for j in 0..n*8{let b=(i*n*8+j) as u8;data[i*stride+j]=b;expect.push(b);}}
        data[offset..offset+16].fill(0);expect.extend_from_slice(&[0;16]);
        assert_eq!(pack_mapped(&k,stride,&data).unwrap().bytes,expect);
        assert!(pack_mapped(&k,stride,&data[..offset+15]).is_err());assert!(pack_mapped(&k,n*8-1,&data).is_err());
    }
    #[test]fn roundtrip_and_corruption(){
        let root=std::env::temp_dir().join(format!("ponlai-cache-test-{}",std::process::id()));let _=fs::remove_dir_all(&root);
        let k=key();let p=Payload::new(k.clone(),vec![7;448]).unwrap();assert!(Payload::load(&root,&k).unwrap().is_none());p.save(&root).unwrap();assert_eq!(Payload::load(&root,&k).unwrap().unwrap().bytes,p.bytes);
        let mut other=k.clone();other.scene_digest[0]=8;assert_ne!(path(&root,&k),path(&root,&other));assert!(Payload::load(&root,&other).unwrap().is_none());
        let mut b=fs::read(path(&root,&k)).unwrap();*b.last_mut().unwrap()^=1;fs::write(path(&root,&k),b).unwrap();assert!(Payload::load(&root,&k).is_err());let _=fs::remove_dir_all(root);
    }
}
