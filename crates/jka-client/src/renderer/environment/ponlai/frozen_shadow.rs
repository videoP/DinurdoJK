//! Native bridge for the frozen (cut, no history) branch of upstream SunShadow.ts.
//! Not a BSP caster selector: caller must draw actual material-aware static casters
//! using the provided conventional depth projection, including upstream front push.
use glam::{Mat4,Vec3,Vec4};
use sha2::{Digest,Sha256};
use std::sync::{Arc,atomic::{AtomicU8,Ordering}};
use super::host::FrozenSun;
pub const FRONT_PUSH_METRES:f32=0.03;
#[derive(Clone,Copy)]pub struct Fit{pub clip:Mat4,pub coordinate:Mat4,pub front_push:Vec3}
/// Original SunShadow.fit. Inputs are in Ponlai Y-up metres. The caller supplies
/// the actual directional light position/target, caster bounds and receiver floor.
/// Light direction must already be lifted with KeyLift, and position adjusted as upstream.
pub fn fit(min:Vec3,max:Vec3,light:Vec3,target:Vec3,key:Vec3,floor:f32)->Result<Fit,String>{
    if ![min,max,light,target,key].iter().all(|v|v.is_finite())||!floor.is_finite()||!min.cmple(max).all()||(key.length()-1.).abs()>1e-4||(light-target).length_squared()<1e-6{return Err("invalid Ponlai shadow fit input".into());}
    let forward=(target-light).normalize();if forward.cross(Vec3::Y).length_squared()<1e-8{return Err("singular Ponlai light camera".into());}
    if (forward+key).length()>1e-4{return Err("Ponlai light camera must follow lifted key".into());}
    let view=Mat4::look_at_rh(light,target,Vec3::Y);let mut lo=Vec3::splat(f32::INFINITY);let mut hi=Vec3::splat(f32::NEG_INFINITY);
    for i in 0..8{let p=Vec3::new(if i&1!=0{max.x}else{min.x},if i&2!=0{max.y}else{min.y},if i&4!=0{max.z}else{min.z});let drop=(p.y-floor).max(0.)/key.y.max(0.02);for point in [p,p-key*drop]{let v=view.transform_point3(point);lo=lo.min(v);hi=hi.max(v);}}
    let margin=0.6;let near=(-hi.z-margin).max(0.1);let far=-lo.z+margin;
    if !(far>near){return Err("Ponlai shadow light camera behind casters".into());}
    let clip=Mat4::orthographic_rh(lo.x-margin,hi.x+margin,lo.y-margin,hi.y+margin,near,far)*view;
    // Three WebGPU shadow.matrix maps clip x/y to [0,1], z already [0,1].
    // SunShadow.shadowCoordinateMatrix flips Y then adds the negative depth bias.
    let uv=Mat4::from_cols(Vec4::new(0.5,0.,0.,0.),Vec4::new(0.,-0.5,0.,0.),Vec4::new(0.,0.,1.,0.),Vec4::new(0.5,0.5,-0.01/(far-near),1.));
    Ok(Fit{clip,coordinate:uv*clip,front_push:-key*FRONT_PUSH_METRES})
}
/// A one-shot immutable GPU snapshot. No live CSM alias, no reverse-Z reuse.
/// The actual depth bytes, not a guessed map ID, form the digest. Caller must
/// schedule only for frozen requests and poll on the normal renderer loop.
pub struct Ticket{texture:wgpu::Texture,buffer:wgpu::Buffer,fit:Fit,size:u32,row:u32,state:Arc<AtomicU8>,digest:Option<std::sync::mpsc::Receiver<[u8;32]>>}
impl Ticket{
    /// `draw` must encode the real BSP caster pass into CURRENT (layer 1), using
    /// LessEqual depth, clear 1, and the supplied Fit. Previous is unused on cuts.
    /// No fallback/no-geometry snapshot is produced on a draw error.
    pub fn start(device:&wgpu::Device,queue:&wgpu::Queue,fit:Fit,size:u32,draw:impl FnOnce(&mut wgpu::CommandEncoder,&wgpu::TextureView,Fit)->Result<(),String>)->Result<Self,String>{
        if size==0||size>device.limits().max_texture_dimension_2d||device.limits().max_texture_array_layers<2||!fit.clip.is_finite()||!fit.coordinate.is_finite(){return Err("invalid Ponlai shadow snapshot".into());}
        let row=(size*4).div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT)*wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;let bytes=u64::from(row)*u64::from(size)*2;if bytes>device.limits().max_buffer_size{return Err("Ponlai shadow readback too large".into());}
        let texture=device.create_texture(&wgpu::TextureDescriptor{label:Some("Ponlai frozen sun depth"),size:wgpu::Extent3d{width:size,height:size,depth_or_array_layers:2},mip_level_count:1,sample_count:1,dimension:wgpu::TextureDimension::D2,format:wgpu::TextureFormat::Depth32Float,usage:wgpu::TextureUsages::RENDER_ATTACHMENT|wgpu::TextureUsages::TEXTURE_BINDING|wgpu::TextureUsages::COPY_SRC,view_formats:&[]});
        let layer=|i|texture.create_view(&wgpu::TextureViewDescriptor{dimension:Some(wgpu::TextureViewDimension::D2),aspect:wgpu::TextureAspect::DepthOnly,base_array_layer:i,array_layer_count:Some(1),..Default::default()});
        let previous=layer(0);let current=layer(1);let mut encoder=device.create_command_encoder(&wgpu::CommandEncoderDescriptor{label:Some("Ponlai immutable shadow cut")});
        {let _pass=encoder.begin_render_pass(&wgpu::RenderPassDescriptor{label:Some("Ponlai inactive previous shadow"),color_attachments:&[],depth_stencil_attachment:Some(wgpu::RenderPassDepthStencilAttachment{view:&previous,depth_ops:Some(wgpu::Operations{load:wgpu::LoadOp::Clear(1.),store:wgpu::StoreOp::Store}),stencil_ops:None}),..Default::default()});}
        draw(&mut encoder,&current,fit)?;
        let buffer=device.create_buffer(&wgpu::BufferDescriptor{label:Some("Ponlai frozen depth identity"),size:bytes,usage:wgpu::BufferUsages::COPY_DST|wgpu::BufferUsages::MAP_READ,mapped_at_creation:false});
        encoder.copy_texture_to_buffer(wgpu::TexelCopyTextureInfo{texture:&texture,mip_level:0,origin:wgpu::Origin3d::ZERO,aspect:wgpu::TextureAspect::DepthOnly},wgpu::TexelCopyBufferInfo{buffer:&buffer,layout:wgpu::TexelCopyBufferLayout{offset:0,bytes_per_row:Some(row),rows_per_image:Some(size)}},texture.size());queue.submit([encoder.finish()]);
        let state=Arc::new(AtomicU8::new(0));let flag=state.clone();buffer.slice(..).map_async(wgpu::MapMode::Read,move|r|flag.store(if r.is_ok(){1}else{2},Ordering::Release));Ok(Self{texture,buffer,fit,size,row,state,digest:None})
    }
    pub fn try_take(&mut self)->Result<Option<FrozenSun>,String>{
        use std::sync::mpsc::TryRecvError;
        if let Some(rx)=self.digest.as_ref(){
            let content_digest=match rx.try_recv(){Ok(d)=>d,Err(TryRecvError::Empty)=>return Ok(None),Err(TryRecvError::Disconnected)=>return Err("Ponlai frozen depth hash worker failed".into())};
            self.digest=None;self.state.store(3,Ordering::Release);
            let depth=self.texture.create_view(&wgpu::TextureViewDescriptor{dimension:Some(wgpu::TextureViewDimension::D2Array),aspect:wgpu::TextureAspect::DepthOnly,..Default::default()});
            return Ok(Some(FrozenSun{depth,coordinate:self.fit.coordinate,to_previous:Mat4::IDENTITY,weight:1.,size:[self.size;2],ready:true,content_digest}));
        }
        match self.state.load(Ordering::Acquire){0=>return Ok(None),1=>{},_=>return Err("Ponlai frozen depth readback failed or consumed".into())}
        let (tx,rx)=std::sync::mpsc::channel();let buffer=self.buffer.clone();let size=self.size;let stride=self.row as usize;
        // Map callback only signals readiness. Walk and hash the depth buffer on
        // a worker, excluding row padding, without a render-thread memcpy.
        std::thread::Builder::new().name("ponlai-shadow-hash".into()).spawn(move||{
            let mut hash=Sha256::new();hash.update(b"ponlai-depth32-cut-v1");hash.update(size.to_le_bytes());
            // A mapping failure drops the sender; the poller reports the disconnect.
            let mapped=match buffer.slice(..).get_mapped_range(){Ok(data)=>{for row in data.chunks_exact(stride){hash.update(&row[..size as usize*4]);}true},Err(_)=>false};
            buffer.unmap();if mapped{let _=tx.send(hash.finalize().into());}
        }).map_err(|e|format!("Ponlai shadow hash worker: {e}"))?;
        self.state.store(4,Ordering::Release);self.digest=Some(rx);Ok(None)
    }
}
#[cfg(test)]mod tests{use super::*;#[test]fn uv_and_bias_match_clip(){let key=Vec3::new(1.,1.,0.).normalize();let f=fit(Vec3::splat(-1.),Vec3::splat(1.),key*10.,Vec3::ZERO,key,-3.).unwrap();let p=Vec3::new(0.2,0.3,-0.1);let c=f.clip.transform_point3(p);let u=f.coordinate.transform_point3(p);assert!((u.x-(c.x*0.5+0.5)).abs()<1e-6);assert!((u.y-(-c.y*0.5+0.5)).abs()<1e-6);assert!(u.z<c.z);assert!((f.front_push+key*0.03).length()<1e-6);}}
