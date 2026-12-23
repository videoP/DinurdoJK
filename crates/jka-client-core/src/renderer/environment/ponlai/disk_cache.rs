//! Lossless visible-dome cache. CPU disk I/O belongs on a worker; GPU readback
//! is polled and never waits for device idle. Payload is original FP16 radiance
//! (including pre-exposure), not a tone-mapped approximation.
use super::capture::{CaptureKey,Cube};
use sha2::{Digest,Sha256};
use std::{fs::{self,File,OpenOptions},io::{Read,Write},ops::Range,path::{Path,PathBuf},sync::{Arc,Mutex,atomic::{AtomicU8,Ordering}},time::{Duration,SystemTime}};

// Bump whenever the cube layout, rendering semantics or serialized header change.
// 07: captures before the haze-panorama vertex fix hold a black environment and meter probe.
// 08: the seen panorama (the sea's reflection) follows the environment's source.
// 09: the sea's haze light volumes (capture.rs SEA_HAZE_FACES) follow the seen panorama.
// 10: the payload is stored as losslessly packed chunks (`encode`), directly in the cache root.
const MAGIC:&[u8;8]=b"PONCUB10";
/// Least recently used captures beyond this are deleted after a save.
const DISK_BUDGET:u64=4<<30;
/// Ten cube layers, then everything after them (background, sources, read scale, meter).
const CHUNKS:usize=11;
/// Per chunk: live pixel count and packed length, both u32.
const TABLE:usize=CHUNKS*8;
const PACK_THREADS:usize=4;
const METER_BYTES:usize=16;
/// The environment's source (sky_bake ENVIRONMENT_SOURCE, RGBA16F rows), then its read scale
/// (f32, padded to 16 bytes), between the faces and the meter.
const ENVIRONMENT_BYTES:usize=super::sky_bake::ENVIRONMENT_SOURCE[0] as usize*super::sky_bake::ENVIRONMENT_SOURCE[1] as usize*8;
/// The seen panorama (sky_bake SEEN_PANORAMA, RGBA16F rows), right after the source.
const SEEN_BYTES:usize=super::sky_bake::SEEN_PANORAMA[0] as usize*super::sky_bake::SEEN_PANORAMA[1] as usize*8;
/// The sea's haze volumes (capture.rs `sea_haze_size`, RGBA16F rows, slice after slice), after the seen panorama.
fn haze_bytes()->usize{let [w,h,d]=super::capture::sea_haze_size();w as usize*h as usize*d as usize*8}
fn sources_bytes()->usize{ENVIRONMENT_BYTES+SEEN_BYTES+haze_bytes()}
const READ_BYTES:usize=16;
const DOWN_BYTES:usize=2*2*8;
const DOWN_PADDED:usize=2*wgpu::COPY_BYTES_PER_ROW_ALIGNMENT as usize;
fn faces_len(size:u32)->usize{size as usize*size as usize*10*8+DOWN_BYTES}
const HEADER:usize=8+32+4+4+12+32;
const MAX_SIZE:u32=4096;
fn payload_len(size:u32)->Result<usize,String>{
    if !(1..=MAX_SIZE).contains(&size){return Err("Ponlai cache face size out of range".into());}
    Ok(faces_len(size)+sources_bytes()+READ_BYTES+METER_BYTES)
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
fn chunk(size:u32,i:usize)->Range<usize>{
    let layer=size as usize*size as usize*8;
    if i+1<CHUNKS{i*layer..(i+1)*layer}else{i*layer..faces_len(size)+sources_bytes()+READ_BYTES+METER_BYTES}
}
/// Lossless: 16-bit channel deltas between neighbouring pixels, zigzagged and split into byte
/// planes, then deflated. Trailing zero pixels (the side faces render only their upper half) are
/// only counted. Returns the live pixel count and the packed bytes.
fn encode(raw:&[u8])->std::io::Result<(u32,Vec<u8>)>{
    let live=raw.chunks_exact(8).rposition(|p|p!=[0u8;8]).map_or(0,|i|i+1);
    let mut planes=vec![0u8;live*8];let mut last=[0u16;4];
    for (i,p) in raw.chunks_exact(8).take(live).enumerate(){for c in 0..4{
        let v=u16::from_le_bytes([p[c*2],p[c*2+1]]);let d=v.wrapping_sub(last[c]) as i16;last[c]=v;
        let [lo,hi]=(((d<<1)^(d>>15)) as u16).to_le_bytes();planes[c*live+i]=lo;planes[(c+4)*live+i]=hi;
    }}
    let mut w=flate2::write::DeflateEncoder::new(Vec::new(),flate2::Compression::fast());w.write_all(&planes)?;Ok((live as u32,w.finish()?))
}
/// `out` is the zeroed destination of the whole chunk.
fn decode(live:usize,packed:&[u8],out:&mut [u8])->std::io::Result<()>{
    if live>out.len()/8{return Err(std::io::ErrorKind::InvalidData.into());}
    let mut planes=vec![0u8;live*8];flate2::read::DeflateDecoder::new(packed).read_exact(&mut planes)?;
    let mut last=[0u16;4];
    for (i,p) in out.chunks_exact_mut(8).take(live).enumerate(){for c in 0..4{
        let z=u16::from_le_bytes([planes[c*live+i],planes[(c+4)*live+i]]);
        last[c]=last[c].wrapping_add((z>>1)^(z&1).wrapping_neg());p[c*2..c*2+2].copy_from_slice(&last[c].to_le_bytes());
    }}Ok(())
}
/// Runs every job on a few short-lived threads and waits for them; the first error wins.
fn each_chunk<T:Send>(jobs:Vec<T>,run:impl Fn(T)->std::io::Result<()>+Sync)->Result<(),String>{
    let jobs=Mutex::new(jobs.into_iter());let failed=Mutex::new(None);
    std::thread::scope(|s|for _ in 0..PACK_THREADS{s.spawn(||loop{
        let job=jobs.lock().unwrap_or_else(|e|e.into_inner()).next();
        let Some(job)=job else{break};
        if let Err(e)=run(job){failed.lock().unwrap_or_else(|e|e.into_inner()).get_or_insert(e.to_string());}
    });});
    failed.into_inner().unwrap_or_else(|e|e.into_inner()).map_or(Ok(()),|e|Err(format!("Ponlai cache packing: {e}")))
}
/// Worker only, after a save. Touches only this cache's own file names.
fn prune(root:&Path,budget:u64){
    let files=|dir:&Path|fs::read_dir(dir).into_iter().flatten().flatten().filter(|e|e.file_type().is_ok_and(|t|t.is_file())).map(|e|e.path()).collect::<Vec<_>>();
    let is_cube=|p:&Path|p.extension().is_some_and(|e|e=="cube16");
    let is_tmp=|p:&Path|p.extension().and_then(|e|e.to_str()).is_some_and(|e|e.starts_with("tmp-"));
    let mut cubes=vec![];
    for p in files(root){
        let Ok(m)=fs::metadata(&p) else{continue};let modified=m.modified().unwrap_or(SystemTime::UNIX_EPOCH);
        if is_cube(&p){cubes.push((modified,m.len(),p));}
        // A crashed write; a live one is seconds old.
        else if is_tmp(&p)&&modified.elapsed().is_ok_and(|t|t>Duration::from_secs(3600)){let _=fs::remove_file(&p);}
    }
    cubes.sort();let mut bytes=cubes.iter().map(|c|c.1).sum::<u64>();
    for (_,len,p) in cubes{if bytes<=budget{break;}if fs::remove_file(&p).is_ok(){bytes-=len;}}
    // Uncapped captures of versions up to 09 lived in a nested folder. Directories go only once empty.
    let mut old=root.join("ponlai").join("sky").join("ponlai");
    if old.is_dir(){
        for p in files(&old){if is_cube(&p)||is_tmp(&p){let _=fs::remove_file(&p);}}
        while old!=root&&fs::remove_dir(&old).is_ok()&&old.pop(){}
    }
}
/// Includes the full frozen scene digest, size, exposure, origin and layout version.
/// `root` is the sky cache folder itself; sky and cloud backends must be in scene_digest.
pub fn path(root:&Path,key:&CaptureKey)->PathBuf{
    let digest=Sha256::digest(key_bytes(key));let name=digest.iter().map(|b|format!("{b:02x}")).collect::<String>();
    root.join(format!("{name}.cube16"))
}
/// Exact bytes: five stationary faces, five cloud faces (C.rgb, T.a), then 2x2 background, top-left origin, RGBA16F little endian.
pub struct Payload{key:CaptureKey,bytes:Vec<u8>}
impl Payload{
    pub fn key(&self)->&CaptureKey{&self.key}
    fn new(key:CaptureKey,bytes:Vec<u8>)->Result<Self,String>{
        if bytes.len()!=validate_key(&key)?{return Err("invalid Ponlai cache payload length".into());}
        let meter=&bytes[bytes.len()-METER_BYTES..];
        if meter.chunks_exact(4).any(|v|!f32::from_le_bytes(v.try_into().unwrap()).is_finite()){return Err("nonfinite Ponlai cache irradiance".into());}
        let read=environment_read(&bytes);if !read.is_finite()||read<=0.{return Err("invalid Ponlai cache environment read".into());}Ok(Self{key,bytes})
    }
    /// Worker only. A bad entry is an error, never a successful stale sky.
    pub fn load(root:&Path,key:&CaptureKey)->Result<Option<Self>,String>{
        let n=validate_key(key)?;let file=path(root,key);let mut f=match File::open(&file){Ok(f)=>f,Err(e) if e.kind()==std::io::ErrorKind::NotFound=>return Ok(None),Err(e)=>return Err(e.to_string())};
        let len=f.metadata().map_err(|e|e.to_string())?.len();
        if len<(HEADER+TABLE) as u64||len>(HEADER+TABLE+n+n/8) as u64{return Err("Ponlai cache size mismatch".into());}
        let mut header=[0u8;HEADER];f.read_exact(&mut header).map_err(|e|e.to_string())?;
        if header[..HEADER-32]!=key_bytes(key){return Err("Ponlai cache identity mismatch".into());}
        let mut body=Vec::with_capacity(len as usize-HEADER);f.read_to_end(&mut body).map_err(|e|e.to_string())?;
        if body.len()<TABLE||Sha256::digest(&body)[..]!=header[HEADER-32..]{return Err("Ponlai cache checksum mismatch".into());}
        let (table,mut packed)=body.split_at(TABLE);
        let mut bytes=vec![0;n];let mut rest=&mut bytes[..];let mut jobs=Vec::with_capacity(CHUNKS);
        for (i,t) in table.chunks_exact(8).enumerate(){
            let word=|at:usize|u32::from_le_bytes(t[at..at+4].try_into().unwrap()) as usize;
            let (data,next)=packed.split_at_checked(word(4)).ok_or("Ponlai cache chunk out of bounds")?;packed=next;
            let (out,next)=std::mem::take(&mut rest).split_at_mut(chunk(key.size,i).len());rest=next;
            jobs.push((word(0),data,out));
        }
        each_chunk(jobs,|(live,data,out)|decode(live,data,out))?;
        // Eviction order is by last use.
        if let Ok(f)=OpenOptions::new().write(true).open(&file){let _=f.set_modified(SystemTime::now());}
        Self::new(key.clone(),bytes).map(Some)
    }
    /// Worker only. Atomic publication: a truncated or interrupted write is not a cache hit.
    pub fn save(&self,root:&Path)->Result<(),String>{
        let dest=path(root,&self.key);let dir=dest.parent().ok_or("invalid Ponlai cache path")?;
        fs::create_dir_all(dir).map_err(|e|e.to_string())?;
        let mut packed:Vec<_>=(0..CHUNKS).map(|_|(0u32,Vec::new())).collect();
        each_chunk(packed.iter_mut().enumerate().collect(),|(i,out)|{*out=encode(&self.bytes[chunk(self.key.size,i)])?;Ok(())})?;
        let mut body=Vec::with_capacity(TABLE+packed.iter().map(|c|c.1.len()).sum::<usize>());
        for (live,data) in &packed{body.extend_from_slice(&live.to_le_bytes());body.extend_from_slice(&(data.len() as u32).to_le_bytes());}
        for (_,data) in &packed{body.extend_from_slice(data);}
        static NEXT:std::sync::atomic::AtomicU64=std::sync::atomic::AtomicU64::new(0);
        let (mut f,tmp)=loop{
            let tmp=dest.with_extension(format!("tmp-{}-{}",std::process::id(),NEXT.fetch_add(1,Ordering::Relaxed)));
            match OpenOptions::new().create_new(true).write(true).open(&tmp){Ok(f)=>break (f,tmp),Err(e) if e.kind()==std::io::ErrorKind::AlreadyExists=>continue,Err(e)=>return Err(e.to_string())}
        };
        let result=(||->std::io::Result<()>{f.write_all(&key_bytes(&self.key))?;f.write_all(&Sha256::digest(&body))?;f.write_all(&body)?;f.sync_all()?;drop(f);fs::rename(&tmp,&dest)})();
        // On Windows an existing same-key cache may prevent replacement. Verify the winner.
        if let Err(e)=result{let _=fs::remove_file(&tmp);if Self::load(root,&self.key).ok().flatten().is_some(){return Ok(());}return Err(e.to_string());}
        prune(root,DISK_BUDGET);Ok(())
    }
    /// Upload on render owner; no atmospheric/cloud pipelines are needed for a hit.
    pub fn upload(self,device:&wgpu::Device,queue:&wgpu::Queue)->Result<Cube,String>{
        let n=self.key.size;if n>device.limits().max_texture_dimension_2d||device.limits().max_texture_array_layers<10{return Err("Ponlai cache exceeds GPU limits".into());}
        let mut cube=Cube::new(device,self.key);let faces=faces_len(n);
        let [ew,eh]=super::sky_bake::ENVIRONMENT_SOURCE;
        queue.write_texture(cube.environment_texture.as_image_copy(),&self.bytes[faces..faces+ENVIRONMENT_BYTES],wgpu::TexelCopyBufferLayout{offset:0,bytes_per_row:Some(ew*8),rows_per_image:Some(eh)},wgpu::Extent3d{width:ew,height:eh,depth_or_array_layers:1});
        let [sw,sh]=super::sky_bake::SEEN_PANORAMA;
        let [hw,hh,hd]=super::capture::sea_haze_size();let haze_at=faces+ENVIRONMENT_BYTES+SEEN_BYTES;
        queue.write_texture(cube.haze_texture.as_image_copy(),&self.bytes[haze_at..haze_at+haze_bytes()],wgpu::TexelCopyBufferLayout{offset:0,bytes_per_row:Some(hw*8),rows_per_image:Some(hh)},wgpu::Extent3d{width:hw,height:hh,depth_or_array_layers:hd});
        queue.write_texture(cube.seen_texture.as_image_copy(),&self.bytes[faces+ENVIRONMENT_BYTES..faces+ENVIRONMENT_BYTES+SEEN_BYTES],wgpu::TexelCopyBufferLayout{offset:0,bytes_per_row:Some(sw*8),rows_per_image:Some(sh)},wgpu::Extent3d{width:sw,height:sh,depth_or_array_layers:1});
        cube.environment_read=environment_read(&self.bytes);
        let layer_bytes=(faces-DOWN_BYTES)/2;
        queue.write_texture(wgpu::TexelCopyTextureInfo{texture:&cube.texture,mip_level:0,origin:wgpu::Origin3d::ZERO,aspect:wgpu::TextureAspect::All},&self.bytes[..layer_bytes],wgpu::TexelCopyBufferLayout{offset:0,bytes_per_row:Some(n*8),rows_per_image:Some(n)},wgpu::Extent3d{width:n,height:n,depth_or_array_layers:5});
        queue.write_texture(wgpu::TexelCopyTextureInfo{texture:&cube.texture,mip_level:0,origin:wgpu::Origin3d{x:0,y:0,z:5},aspect:wgpu::TextureAspect::All},&self.bytes[layer_bytes..faces-DOWN_BYTES],wgpu::TexelCopyBufferLayout{offset:0,bytes_per_row:Some(n*8),rows_per_image:Some(n)},wgpu::Extent3d{width:n,height:n,depth_or_array_layers:5});
        queue.write_texture(cube.down_texture.as_image_copy(),&self.bytes[faces-DOWN_BYTES..faces],wgpu::TexelCopyBufferLayout{offset:0,bytes_per_row:Some(16),rows_per_image:Some(2)},cube.down_texture.size());
        queue.write_texture(cube.irradiance_texture.as_image_copy(),&self.bytes[self.bytes.len()-METER_BYTES..],wgpu::TexelCopyBufferLayout{offset:0,bytes_per_row:None,rows_per_image:None},wgpu::Extent3d{width:1,height:1,depth_or_array_layers:1});Ok(cube)
    }
}
/// Bounded one-capture readback ticket. Drop superseded tickets instead of blocking.
pub struct Readback{key:CaptureKey,buffer:wgpu::Buffer,cloud_buffer:wgpu::Buffer,row:u32,environment_read:f32,state:Arc<AtomicU8>,cloud_state:Arc<AtomicU8>,worker:Option<std::sync::mpsc::Receiver<Result<Payload,String>>>}
impl Readback{
    pub fn start(device:&wgpu::Device,queue:&wgpu::Queue,cube:&Cube)->Result<Self,String>{
        validate_key(&cube.key)?;let n=cube.key.size;let row=(n*8).div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT)*wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let [ew,eh]=super::sky_bake::ENVIRONMENT_SOURCE;let down_offset=u64::from(row)*u64::from(n)*5;let environment_offset=down_offset+DOWN_PADDED as u64;
        let [sw,sh]=super::sky_bake::SEEN_PANORAMA;let seen_offset=environment_offset+ENVIRONMENT_BYTES as u64;
        let meter_offset=environment_offset+sources_bytes() as u64;let size=meter_offset+u64::from(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);if size>device.limits().max_buffer_size{return Err("Ponlai readback exceeds GPU buffer limit".into());}
        let buffer=device.create_buffer(&wgpu::BufferDescriptor{label:Some("Ponlai cube cache readback"),size,usage:wgpu::BufferUsages::MAP_READ|wgpu::BufferUsages::COPY_DST,mapped_at_creation:false});
        let cloud_buffer=device.create_buffer(&wgpu::BufferDescriptor{label:Some("Ponlai cloud layer cache readback"),size:down_offset,usage:wgpu::BufferUsages::MAP_READ|wgpu::BufferUsages::COPY_DST,mapped_at_creation:false});
        let mut encoder=device.create_command_encoder(&wgpu::CommandEncoderDescriptor{label:Some("Ponlai cube cache copy")});
        encoder.copy_texture_to_buffer(cube.texture.as_image_copy(),wgpu::TexelCopyBufferInfo{buffer:&buffer,layout:wgpu::TexelCopyBufferLayout{offset:0,bytes_per_row:Some(row),rows_per_image:Some(n)}},wgpu::Extent3d{width:n,height:n,depth_or_array_layers:5});
        encoder.copy_texture_to_buffer(wgpu::TexelCopyTextureInfo{texture:&cube.texture,mip_level:0,origin:wgpu::Origin3d{x:0,y:0,z:5},aspect:wgpu::TextureAspect::All},wgpu::TexelCopyBufferInfo{buffer:&cloud_buffer,layout:wgpu::TexelCopyBufferLayout{offset:0,bytes_per_row:Some(row),rows_per_image:Some(n)}},wgpu::Extent3d{width:n,height:n,depth_or_array_layers:5});
        encoder.copy_texture_to_buffer(cube.down_texture.as_image_copy(),wgpu::TexelCopyBufferInfo{buffer:&buffer,layout:wgpu::TexelCopyBufferLayout{offset:down_offset,bytes_per_row:Some(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT),rows_per_image:Some(2)}},cube.down_texture.size());
        encoder.copy_texture_to_buffer(cube.environment_texture.as_image_copy(),wgpu::TexelCopyBufferInfo{buffer:&buffer,layout:wgpu::TexelCopyBufferLayout{offset:environment_offset,bytes_per_row:Some(ew*8),rows_per_image:Some(eh)}},wgpu::Extent3d{width:ew,height:eh,depth_or_array_layers:1});
        encoder.copy_texture_to_buffer(cube.seen_texture.as_image_copy(),wgpu::TexelCopyBufferInfo{buffer:&buffer,layout:wgpu::TexelCopyBufferLayout{offset:seen_offset,bytes_per_row:Some(sw*8),rows_per_image:Some(sh)}},wgpu::Extent3d{width:sw,height:sh,depth_or_array_layers:1});
        let [hw,hh,hd]=super::capture::sea_haze_size();let haze_offset=seen_offset+SEEN_BYTES as u64;
        encoder.copy_texture_to_buffer(cube.haze_texture.as_image_copy(),wgpu::TexelCopyBufferInfo{buffer:&buffer,layout:wgpu::TexelCopyBufferLayout{offset:haze_offset,bytes_per_row:Some(hw*8),rows_per_image:Some(hh)}},wgpu::Extent3d{width:hw,height:hh,depth_or_array_layers:hd});
        encoder.copy_texture_to_buffer(cube.irradiance_texture.as_image_copy(),wgpu::TexelCopyBufferInfo{buffer:&buffer,layout:wgpu::TexelCopyBufferLayout{offset:meter_offset,bytes_per_row:None,rows_per_image:None}},wgpu::Extent3d{width:1,height:1,depth_or_array_layers:1});queue.submit([encoder.finish()]);
        let state=Arc::new(AtomicU8::new(0));let flag=state.clone();buffer.slice(..).map_async(wgpu::MapMode::Read,move|r|flag.store(if r.is_ok(){1}else{2},Ordering::Release));
        let cloud_state=Arc::new(AtomicU8::new(0));let flag=cloud_state.clone();cloud_buffer.slice(..).map_async(wgpu::MapMode::Read,move|r|flag.store(if r.is_ok(){1}else{2},Ordering::Release));
        Ok(Self{key:cube.key.clone(),buffer,cloud_buffer,row,environment_read:cube.environment_read,state,cloud_state,worker:None})
    }
    /// After regular nonblocking device polling. None = pending. Consume exactly once.
    /// A potentially hundreds-of-MiB row copy never runs on the render owner.
    pub fn try_take(&mut self)->Result<Option<Payload>,String>{
        use std::sync::mpsc::{self,TryRecvError};
        if let Some(rx)=self.worker.as_ref(){
            let result=match rx.try_recv(){Ok(result)=>result,Err(TryRecvError::Empty)=>return Ok(None),Err(TryRecvError::Disconnected)=>Err("Ponlai cube packing worker stopped".into())};
            self.worker=None;self.state.store(3,Ordering::Release);return result.map(Some);
        }
        match (self.state.load(Ordering::Acquire),self.cloud_state.load(Ordering::Acquire)){
            (0,0|1)|(1,0)=>return Ok(None), (1,1)=>{},_=>return Err("Ponlai layered readback failed or consumed".into())
        }
        let key=self.key.clone();let buffer=self.buffer.clone();let cloud_buffer=self.cloud_buffer.clone();let row=self.row as usize;let read=self.environment_read;
        let (tx,rx)=mpsc::sync_channel(1);
        // Mapping completed; the worker owns its buffer handle until the copy and unmap.
        // Dropping a superseded ticket cannot publish the worker's payload.
        std::thread::Builder::new().name("ponlai-cache-pack".into()).spawn(move||{
            let result=match (buffer.slice(..).get_mapped_range(),cloud_buffer.slice(..).get_mapped_range()){
                (Ok(data),Ok(cloud))=>pack_mapped(&key,row,read,&data,&cloud),_=>Err("Ponlai layered cache readback map failed".into())
            };
            buffer.unmap();cloud_buffer.unmap();let _=tx.send(result);
        }).map_err(|e|format!("Ponlai cache packing worker: {e}"))?;
        self.state.store(4,Ordering::Release);self.worker=Some(rx);Ok(None)
    }

}
/// Remove GPU row padding while preserving the original layer order and irradiance bytes.
/// Called on a worker after mapping, not from the renderer's frame loop.
fn pack_mapped(key:&CaptureKey,row:usize,read:f32,data:&[u8],cloud:&[u8])->Result<Payload,String>{
    let n=key.size as usize;let len=validate_key(key)?;
    let down=row.checked_mul(n).and_then(|v|v.checked_mul(5)).ok_or("Ponlai readback row overflow")?;
    let offset=down.checked_add(DOWN_PADDED).ok_or("Ponlai readback background overflow")?;
    let meter=offset.checked_add(sources_bytes()).ok_or("Ponlai readback environment overflow")?;
    let end=meter.checked_add(METER_BYTES).ok_or("Ponlai readback meter overflow")?;
    if row<n*8||end>data.len()||cloud.len()!=down{return Err("Ponlai readback row/meter out of bounds".into());}
    let mut bytes=Vec::with_capacity(len);
    for r in data[..down].chunks_exact(row).chain(cloud.chunks_exact(row)){bytes.extend_from_slice(&r[..n*8]);}
    for r in data[down..offset].chunks_exact(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT as usize){bytes.extend_from_slice(&r[..16]);}
    bytes.extend_from_slice(&data[offset..meter]);
    let mut read_bytes=[0u8;READ_BYTES];read_bytes[..4].copy_from_slice(&read.to_le_bytes());bytes.extend_from_slice(&read_bytes);
    bytes.extend_from_slice(&data[meter..end]);Payload::new(key.clone(),bytes)
}
/// The environment source's read scale, stored before the meter.
fn environment_read(bytes:&[u8])->f32{let at=bytes.len()-METER_BYTES-READ_BYTES;f32::from_le_bytes(bytes[at..at+4].try_into().unwrap())}

#[cfg(test)]mod tests{
    use super::*;
    fn key()->CaptureKey{CaptureKey{scene_digest:[9;32],size:3,pre_exposure_bits:4f32.to_bits(),eye_bits:[0;3]}}
    #[test]fn padded_rows_and_meter_are_lossless(){
        let k=key();let n=k.size as usize;let stride=256;let down=stride*n*5;let offset=down+DOWN_PADDED;let meter=offset+sources_bytes();
        let mut data=vec![0xcc;meter+256];let mut expect=vec![];
        for i in 0..n*5{for j in 0..n*8{let b=(i*n*8+j) as u8;data[i*stride+j]=b;expect.push(b);}}
        let clouds=vec![19u8;down];expect.extend(std::iter::repeat_n(19u8,n*n*5*8));
        for i in 0..2{let at=down+i*256;data[at..at+16].fill(40+i as u8);expect.extend_from_slice(&data[at..at+16]);}
        data[offset..meter].fill(3);expect.extend(std::iter::repeat_n(3u8,sources_bytes()));
        let mut read=[0u8;READ_BYTES];read[..4].copy_from_slice(&2f32.to_le_bytes());expect.extend_from_slice(&read);
        data[meter..meter+16].fill(0);expect.extend_from_slice(&[0;16]);
        assert_eq!(pack_mapped(&k,stride,2.,&data,&clouds).unwrap().bytes,expect);
        assert!(pack_mapped(&k,stride,2.,&data[..meter+15],&clouds).is_err());assert!(pack_mapped(&k,n*8-1,2.,&data,&clouds).is_err());assert!(pack_mapped(&k,stride,0.,&data,&clouds).is_err());
    }
    #[test]fn roundtrip_and_corruption(){
        let root=std::env::temp_dir().join(format!("ponlai-cache-test-{}",std::process::id()));let _=fs::remove_dir_all(&root);
        let k=key();let p=Payload::new(k.clone(),vec![7;payload_len(k.size).unwrap()]).unwrap();assert!(Payload::load(&root,&k).unwrap().is_none());p.save(&root).unwrap();assert_eq!(Payload::load(&root,&k).unwrap().unwrap().bytes,p.bytes);
        let mut other=k.clone();other.scene_digest[0]=8;assert_ne!(path(&root,&k),path(&root,&other));assert!(Payload::load(&root,&other).unwrap().is_none());
        let mut b=fs::read(path(&root,&k)).unwrap();*b.last_mut().unwrap()^=1;fs::write(path(&root,&k),b).unwrap();assert!(Payload::load(&root,&k).is_err());let _=fs::remove_dir_all(root);
    }
    #[test]fn chunks_are_lossless_and_drop_the_empty_tail(){
        let mut raw:Vec<u8>=(0..4096u32).flat_map(|i|(i.wrapping_mul(40503) as u16).to_le_bytes()).collect();raw[4096..].fill(0);
        let (live,packed)=encode(&raw).unwrap();assert_eq!(live,512);
        let mut out=vec![0;raw.len()];decode(live as usize,&packed,&mut out).unwrap();assert_eq!(out,raw);
        assert_eq!(encode(&[0;64]).unwrap().0,0);assert!(decode(2,&packed,&mut [0;8]).is_err());
        assert_eq!(chunk(3,CHUNKS-1).end,payload_len(3).unwrap());
    }
    #[test]fn prune_keeps_recent_and_removes_the_nested_folder(){
        let root=std::env::temp_dir().join(format!("ponlai-prune-test-{}",std::process::id()));let _=fs::remove_dir_all(&root);
        let old=root.join("ponlai").join("sky").join("ponlai");fs::create_dir_all(&old).unwrap();fs::write(old.join("a.cube16"),[0;4]).unwrap();
        for (i,name) in ["a.cube16","b.cube16","keep.txt"].iter().enumerate(){
            fs::write(root.join(name),[0;8]).unwrap();
            OpenOptions::new().write(true).open(root.join(name)).unwrap().set_modified(SystemTime::UNIX_EPOCH+Duration::from_secs(1000+i as u64)).unwrap();
        }
        prune(&root,8);
        assert!(!root.join("a.cube16").exists()&&root.join("b.cube16").exists()&&root.join("keep.txt").exists()&&!root.join("ponlai").exists());
        let _=fs::remove_dir_all(root);
    }
}
