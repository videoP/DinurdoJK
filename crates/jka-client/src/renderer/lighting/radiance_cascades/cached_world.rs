//! Storage for a fully converged, camera-independent World GI bake.
//!
//! Mirrors static_ao/sparse.rs and atlas_gpu.rs: zero-neutral tiles on disk,
//! asynchronous native Vulkan sparse residency and an explicitly dense fallback.
//! It deliberately accepts only final irradiance, not realtime surfel history.
//! A producer must use independent environmental sources and bake every chart
//! and its padding before publishing a cache. Do not use this to freeze a
//! camera-dependent method-4 atlas. cached_bake.rs drives the RNM producer,
//! readback, persistence, and resident receiver lifecycle.
use std::{collections::{BTreeMap, BTreeSet, VecDeque}, io::{self, Read, Write}, path::{Path, PathBuf}};
use wgpu::hal::vulkan::sparse_r8::{SparseBindTicket, SparseR8Image};

const MAGIC: &[u8; 8] = b"DJKGI002";
use super::super::cache_compat;
pub(super) fn version() -> u64 {
    static V: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    *V.get_or_init(|| cache_compat::fingerprint(&[
        b"rnm-illumination-v2", include_bytes!("cached_world.rs"), include_bytes!("cached_bake.rs"), include_bytes!("direct_input.rs"), include_bytes!("direct_input.wgsl"),
        include_bytes!("rnm_bake.rs"), include_bytes!("rnm_bake.wgsl"), include_bytes!("shared_surfels.rs"), include_bytes!("shared_fill.wgsl"), include_bytes!("transport.rs"), include_bytes!("transport.wgsl"), include_bytes!("trace.rs"),
        include_bytes!("trace.wgsl"), include_bytes!("emitters.rs"), include_bytes!("emitters.wgsl"),
        include_bytes!("static_scene.rs"), include_bytes!("sky_bake.rs"), include_bytes!("sky_bake.wgsl"),
        include_bytes!("../../../rt_core.wgsl"),
        include_bytes!("rnm_direct_cache.wgsl"),include_bytes!("transport_direct_cache.wgsl"),
        include_bytes!(concat!(env!("OUT_DIR"), "/djk_slang/lighting/rc_trace_bake_cached_generated.slang")),
        include_bytes!("../../static_ao/atlas.rs"), include_bytes!("../../static_ao/bvh.rs"),
    ]))
}
fn legacy_name(stem: &str) -> bool {
    let p: Vec<_> = stem.split('-').collect();
    p.len()==4 && p[..3].iter().all(|v|cache_compat::hex16(v)) && p[3].split_once('x').is_some_and(|(w,h)|w.parse::<u32>().is_ok() && h.parse::<u32>().is_ok())
}
pub(super) const TILE: u32 = 128;
const BPP: usize = 8; // little-endian RGBA16Float, linear, not tone mapped
const MAX_DIM: u32 = 16384;
const MAX_BYTES: usize = 512 * 1024 * 1024;
const UPLOAD_BYTES: usize = 4 * 1024 * 1024;
fn invalid(s: &str) -> io::Error { io::Error::new(io::ErrorKind::InvalidData, s) }
fn put(w: &mut impl Write, n: u32) -> io::Result<()> { w.write_all(&n.to_le_bytes()) }
fn get(r: &mut impl Read) -> io::Result<u32> { let mut b=[0;4]; r.read_exact(&mut b)?; Ok(u32::from_le_bytes(b)) }

/// Producer supplies a stable fingerprint of ALL environmental lighting,
/// material/geometry and quality inputs, plus algorithm/chart-layout version.
/// No camera state, gameplay light, GPU buffer identity or runtime HashMap hash.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::renderer) struct Key {
    pub map_hash: u64,
    pub lighting_hash: u64,
    pub layout_hash: u64,
    pub size: [u32; 2],
}
impl Key {
    pub fn path(self, directory: &Path) -> PathBuf {
        directory.join("world-gi").join("illumination").join(format!("{:016x}",self.map_hash)).join(format!("v{:016x}-{:016x}-{:016x}-{:016x}-{}x{}.gi1", version(),self.map_hash,self.lighting_hash,self.layout_hash,self.size[0],self.size[1]))
    }
    pub(super) fn count(self) -> io::Result<u32> {
        if self.size.iter().any(|&v| v == 0 || v > MAX_DIM) { return Err(invalid("GI atlas dimensions")); }
        Ok(self.size[0].div_ceil(TILE) * self.size[1].div_ceil(TILE))
    }
    pub(super) fn rect(self, id: u32) -> Option<[u32; 4]> {
        if id >= self.count().ok()? { return None; }
        let nx = self.size[0].div_ceil(TILE);
        let (x,y) = (id % nx * TILE, id / nx * TILE);
        Some([x,y,TILE.min(self.size[0]-x),TILE.min(self.size[1]-y)])
    }
    fn write(self, w: &mut impl Write) -> io::Result<()> {
        for value in [self.map_hash,self.lighting_hash,self.layout_hash] { w.write_all(&value.to_le_bytes())?; }
        for value in self.size { put(w,value)?; }
        Ok(())
    }
    fn read(r: &mut impl Read) -> io::Result<Self> {
        let mut values=[0u64;3];
        for v in &mut values { let mut bytes=[0;8]; r.read_exact(&mut bytes)?; *v=u64::from_le_bytes(bytes); }
        Ok(Self { map_hash:values[0],lighting_hash:values[1],layout_hash:values[2],size:[get(r)?,get(r)?] })
    }
}

/// A zero tile is different from an unbaked tile. Only complete caches are
/// accepted on disk or uploaded; missing stored entries then mean exact zero.
/// Never discard a tile merely because its RGB is dark: alpha can be validity.
pub(in crate::renderer) struct BakeTiles {
    key: Key,
    done: Vec<bool>,
    tiles: BTreeMap<u32, Vec<u8>>,
    bytes: usize,
}
impl BakeTiles {
    pub fn new(key: Key) -> io::Result<Self> {
        Ok(Self { key,done:vec![false;key.count()? as usize],tiles:BTreeMap::new(),bytes:0 })
    }
    pub fn store(&mut self, id: u32, bytes: Vec<u8>) -> io::Result<()> {
        let [_,_,w,h]=self.key.rect(id).ok_or_else(|| invalid("GI tile index"))?;
        if bytes.len() != w as usize*h as usize*BPP || self.done[id as usize] {
            return Err(invalid("GI tile extent or duplicate"));
        }
        // Reject NaN/Inf in every half float (no dependency on a half crate).
        if bytes.chunks_exact(2).any(|v| u16::from_le_bytes([v[0],v[1]]) & 0x7c00 == 0x7c00) {
            return Err(invalid("non-finite GI tile"));
        }
        if bytes.iter().any(|&v| v != 0) {
            let total=self.bytes.checked_add(bytes.len()).ok_or_else(|| invalid("GI cache overflow"))?;
            if total>MAX_BYTES { return Err(invalid("GI cache payload budget")); }
            self.bytes=total;
            self.tiles.insert(id,bytes);
        }
        self.done[id as usize]=true;
        Ok(())
    }
    pub fn finish(self) -> io::Result<CompletedAtlas> {
        if self.done.iter().any(|&v| !v) { return Err(invalid("GI bake incomplete")); }
        Ok(CompletedAtlas {key:self.key,tiles:self.tiles})
    }
}

pub(in crate::renderer) struct CompletedAtlas {
    key: Key,
    tiles: BTreeMap<u32,Vec<u8>>,
}
pub(super) fn hash_bytes(mut hash:u64, bytes:&[u8])->u64 {
    for &b in bytes {hash=(hash^u64::from(b)).wrapping_mul(0x100000001b3);}
    hash
}
impl CompletedAtlas {
    pub(super) fn into_tiles(self)->BTreeMap<u32,Vec<u8>> {self.tiles}
    fn write(&self, mut output: impl Write) -> io::Result<()> {
        output.write_all(MAGIC)?;
        let mut w=flate2::write::DeflateEncoder::new(output,flate2::Compression::default());
        self.key.write(&mut w)?;
        put(&mut w,self.tiles.len() as u32)?;
        let mut checksum=0xcbf29ce484222325;
        for (&id,bytes) in &self.tiles { put(&mut w,id)?; w.write_all(bytes)?;
            checksum=hash_bytes(hash_bytes(checksum,&id.to_le_bytes()),bytes); }
        w.write_all(&checksum.to_le_bytes())?;
        w.finish()?;
        Ok(())
    }
    fn read(mut input: impl Read, expected: Key) -> io::Result<Self> {
        let mut magic=[0;8]; input.read_exact(&mut magic)?;
        if &magic!=MAGIC { return Err(invalid("GI cache version")); }
        let mut r=flate2::read::DeflateDecoder::new(input);
        if Key::read(&mut r)?!=expected { return Err(invalid("GI cache inputs changed")); }
        let count=get(&mut r)?;
        if count>expected.count()? { return Err(invalid("GI tile count")); }
        let mut builder=BakeTiles::new(expected)?;
        let mut checksum=0xcbf29ce484222325;
        for _ in 0..count {
            let id=get(&mut r)?;
            let [_,_,w,h]=expected.rect(id).ok_or_else(|| invalid("GI cache tile index"))?;
            let n=w as usize*h as usize*BPP;
            if builder.bytes.checked_add(n).is_none_or(|v|v>MAX_BYTES) { return Err(invalid("GI cache payload budget")); }
            let mut bytes=vec![0;n]; r.read_exact(&mut bytes)?;
            if bytes.iter().all(|&v|v==0) { return Err(invalid("neutral GI tile must be omitted")); }
            checksum=hash_bytes(hash_bytes(checksum,&id.to_le_bytes()),&bytes);
            builder.store(id,bytes)?;
        }
        let mut sum=[0u8;8]; r.read_exact(&mut sum)?;
        if u64::from_le_bytes(sum)!=checksum {return Err(invalid("GI cache checksum"));}
        let mut extra=[0];
        if r.read(&mut extra)?!=0 { return Err(invalid("trailing GI cache data")); }
        builder.done.fill(true); // only the complete file format may imply zero tiles
        builder.finish()
    }
    pub fn load(path: &Path, expected: Key) -> io::Result<Self> {
        if let Some(dir)=path.parent(){
            cache_compat::prune_versions(dir,"gi1",version(),legacy_name);
            // Pre-per-map flat files in illumination/ itself.
            if let Some(root)=dir.parent().filter(|r|r.file_name().is_some_and(|n|n=="illumination")){cache_compat::prune_versions(root,"gi1",version(),legacy_name);}
        }
        let result=Self::read(io::BufReader::new(std::fs::File::open(path)?),expected);
        if let Err(e)=&result {cache_compat::remove_invalid(path,e);}
        if result.is_ok() {cache_compat::gi_illumination_access(path,version());} // GI_CACHE_POLICY_ONLY
        result
    }
    /// Run on a cache worker, never on the render thread. Atomic publish.
    pub fn save(&self, path: &Path) -> io::Result<()> {
        static NEXT: std::sync::atomic::AtomicU64=std::sync::atomic::AtomicU64::new(0);
        if let Some(parent)=path.parent() { std::fs::create_dir_all(parent)?; }
        let temp=path.with_extension(format!("gi1.{}.{}.tmp",std::process::id(),NEXT.fetch_add(1,std::sync::atomic::Ordering::Relaxed)));
        let result=(|| {
            let mut file=io::BufWriter::new(std::fs::OpenOptions::new().create_new(true).write(true).open(&temp)?);
            self.write(&mut file)?;
            file.flush()?; file.get_ref().sync_all()?; drop(file);
            std::fs::rename(&temp,path)
        })();
        if result.is_err() { let _=std::fs::remove_file(temp); }
        if result.is_ok() {cache_compat::gi_illumination_access(path,version());} // GI_CACHE_POLICY_ONLY
        result
    }
}

fn descriptor(size: [u32;2]) -> wgpu::TextureDescriptor<'static> {
    wgpu::TextureDescriptor {label:Some("Cached World GI HDR atlas"),size:wgpu::Extent3d {width:size[0],height:size[1],depth_or_array_layers:1},mip_level_count:1,sample_count:1,dimension:wgpu::TextureDimension::D2,format:wgpu::TextureFormat::Rgba16Float,usage:wgpu::TextureUsages::TEXTURE_BINDING|wgpu::TextureUsages::COPY_DST,view_formats:&[]}
}
fn sparse_texture(device: &wgpu::Device, size: [u32;2]) -> Result<(wgpu::Texture,SparseR8Image),String> {
    let desc=descriptor(size);
    let hal_desc=wgpu::hal::TextureDescriptor {label:desc.label,size:desc.size,mip_level_count:1,sample_count:1,dimension:desc.dimension,format:desc.format,usage:wgpu::TextureUses::RESOURCE|wgpu::TextureUses::COPY_DST,memory_flags:wgpu::hal::MemoryFlags::empty(),view_formats:Vec::new()};
    let (raw,sparse)={
        let hal=unsafe {device.as_hal::<wgpu::hal::api::Vulkan>()}.ok_or("not Vulkan")?;
        unsafe {hal.create_sparse_rgba16f_image(&hal_desc)}?
    };
    let texture=unsafe {device.create_texture_from_hal::<wgpu::hal::api::Vulkan>(raw,&desc,wgpu::TextureUses::UNINITIALIZED)};
    Ok((texture,sparse))
}
fn write_tile(queue:&wgpu::Queue,texture:&wgpu::Texture,rect:[u32;4],bytes:&[u8]) {
    let [x,y,width,height]=rect;
    queue.write_texture(wgpu::TexelCopyTextureInfo {texture,mip_level:0,origin:wgpu::Origin3d{x,y,z:0},aspect:wgpu::TextureAspect::All},bytes,wgpu::TexelCopyBufferLayout {offset:0,bytes_per_row:Some(width*BPP as u32),rows_per_image:Some(height)},wgpu::Extent3d{width,height,depth_or_array_layers:1});
}

/// Not bindable to shading until all uploads are queued. Native sparse memory
/// blocks are zeroed before uploading tiles (including partial hardware blocks).
/// The caller must discard this upload if its environmental key changes.
pub(in crate::renderer) struct Upload {
    key: Key,
    texture: wgpu::Texture,
    sparse: Option<SparseR8Image>,
    ticket: Option<SparseBindTicket>,
    clear: VecDeque<[u32;4]>,
    tiles: VecDeque<(u32,Vec<u8>)>,
    scratch: Vec<u8>,
    total:usize,
}
impl Upload {
    pub fn new(device:&wgpu::Device,queue:&wgpu::Queue,atlas:CompletedAtlas) -> Result<Self,String> {
        let key=atlas.key;
        let limit=device.limits().max_texture_dimension_2d;
        if key.size.iter().any(|&v|v>limit) {return Err("World GI atlas exceeds device texture limit".into());}
        let (texture,mut sparse)=match sparse_texture(device,key.size) {
            Ok((texture,sparse))=>(texture,Some(sparse)),
            Err(error)=>{
                if u64::from(key.size[0])*u64::from(key.size[1])*BPP as u64>MAX_BYTES as u64 {return Err(format!("World GI sparse unavailable and dense fallback too large: {error}"));}
                eprintln!("[WorldGI] native sparse unavailable; dense sampled atlas: {error}");
                (device.create_texture(&descriptor(key.size)),None)
            }
        };
        let mut ticket=None;
        let mut clear=VecDeque::new();
        if let Some(s)=sparse.as_mut() {
            let rects:Vec<_>=atlas.tiles.keys().map(|&id|key.rect(id).expect("validated tile")).collect();
            let [gx,gy]=s.granularity();
            let mut blocks=BTreeSet::new();
            for &[x,y,w,h] in &rects {
                for by in y/gy..=(y+h-1)/gy {for bx in x/gx..=(x+w-1)/gx {blocks.insert((bx,by));}}
            }
            clear.extend(blocks.into_iter().map(|(bx,by)| {let (x,y)=(bx*gx,by*gy);[x,y,gx.min(key.size[0]-x),gy.min(key.size[1]-y)]}));
            let hal=unsafe{queue.as_hal::<wgpu::hal::api::Vulkan>()}.ok_or("not Vulkan queue")?;
            ticket=unsafe{s.bind(&hal,&rects)}?;
        }
        let total=clear.len()+atlas.tiles.len();
        Ok(Self{key,texture,sparse,ticket,clear,tiles:atlas.tiles.into_iter().collect(),scratch:Vec::new(),total})
    }
    /// Call once per frame. Bounds the amount of upload work and never waits
    /// for a sparse bind fence on the render thread.
    pub fn step(&mut self,queue:&wgpu::Queue) -> bool {
        if let Some(ticket)=self.ticket {
            if !self.sparse.as_ref().is_some_and(|s|s.bind_complete(ticket)){return false;}
            self.ticket=None;
        }
        let mut budget=UPLOAD_BYTES;
        while budget>0 {
            if let Some(rect)=self.clear.pop_front() {
                let n=rect[2] as usize*rect[3] as usize*BPP;
                self.scratch.resize(n,0);
                write_tile(queue,&self.texture,rect,&self.scratch);
                budget=budget.saturating_sub(n);
            } else if let Some((id,bytes))=self.tiles.pop_front() {
                write_tile(queue,&self.texture,self.key.rect(id).expect("validated tile"),&bytes);
                budget=budget.saturating_sub(bytes.len());
            } else {break;}
        }
        self.clear.is_empty()&&self.tiles.is_empty()
    }
    pub fn progress(&self)->(usize,usize){(self.total-self.clear.len()-self.tiles.len(),self.total)}
    pub fn finish(self) -> Result<ResidentAtlas,String> {
        if self.ticket.is_some()||!self.clear.is_empty()||!self.tiles.is_empty(){return Err("World GI upload unfinished".into());}
        let view=self.texture.create_view(&wgpu::TextureViewDescriptor{dimension:Some(wgpu::TextureViewDimension::D2Array),array_layer_count:Some(1),..Default::default()});
        Ok(ResidentAtlas{key:self.key,texture:self.texture,view,sparse:self.sparse})
    }
}

pub(in crate::renderer) struct ResidentAtlas {
    pub key: Key,
    pub texture: wgpu::Texture,
    pub view: wgpu::TextureView,
    sparse: Option<SparseR8Image>,
}
impl ResidentAtlas {
    pub fn resident_bytes(&self)->u64 {self.sparse.as_ref().map_or(u64::from(self.key.size[0])*u64::from(self.key.size[1])*BPP as u64,SparseR8Image::resident_bytes)}
    pub fn is_sparse(&self)->bool {self.sparse.is_some()}
}

#[cfg(test)]
mod tests {
    use super::*;
    fn key()->Key{Key{map_hash:1,lighting_hash:2,layout_hash:3,size:[129,128]}}
    #[test]
    fn illumination_paths_are_map_scoped() {
        let k=key();let root=Path::new("cache/relighting");
        let a=k.path(root);let b=Key{map_hash:k.map_hash+1,..k}.path(root);
        assert_ne!(a.parent(),b.parent());
        let probe=Key{layout_hash:k.layout_hash^0x50524f424553,size:[64,64],..k}.path(root);
        assert_eq!(a.parent(),probe.parent());
    }
    #[test]
    fn roundtrip_keeps_nonzero_and_distinguishes_unbaked() {
        let mut b=BakeTiles::new(key()).unwrap();
        let zero=vec![0;128*128*BPP];
        b.store(0,zero.clone()).unwrap();
        assert!(b.finish().is_err());
        let mut b=BakeTiles::new(key()).unwrap();
        b.store(0,zero).unwrap();
        let mut edge=vec![0;128*BPP]; edge[6]=1; // nonzero alpha only
        b.store(1,edge.clone()).unwrap();
        let cache=b.finish().unwrap(); assert_eq!(cache.tiles.len(),1);
        let mut bytes=Vec::new(); cache.write(&mut bytes).unwrap();
        let loaded=CompletedAtlas::read(bytes.as_slice(),key()).unwrap();
        assert_eq!(loaded.tiles.get(&1),Some(&edge));
        assert!(CompletedAtlas::read(bytes.as_slice(),Key{lighting_hash:4,..key()}).is_err());
    }
    #[test]
    fn rejects_invalid_half_and_duplicate() {
        let mut b=BakeTiles::new(key()).unwrap();
        let mut edge=vec![0;128*BPP]; edge[1]=0x7c;
        assert!(b.store(1,edge).is_err());
        b.store(1,vec![0;128*BPP]).unwrap();
        assert!(b.store(1,vec![0;128*BPP]).is_err());
    }
}
