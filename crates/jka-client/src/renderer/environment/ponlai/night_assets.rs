//! Original NightSky resources: packed catalogue + Milky Way mask and lunar maps.
//! Keep upstream colour spaces, longitude wrap, mip filtering and texture flipY.
use wgpu::util::DeviceExt;
use super::cloud_runtime::{Raster,ShaderLanguage};
const WORDS:&[u8]=include_bytes!("../../../../../../vendor/ponlai/assets/derived/sky-words.u32le");
const RECORDS:&[u8]=include_bytes!("../../../../../../vendor/ponlai/assets/derived/star-records.f32le");
const MOON_COLOUR:&[u8]=include_bytes!("../../../../../../vendor/ponlai/assets/sky/moon/moon_color.jpg");
const MOON_HEIGHT:&[u8]=include_bytes!("../../../../../../vendor/ponlai/assets/sky/moon/moon_height.png");
struct MoonMap{texture:wgpu::Texture,view:wgpu::TextureView}
impl MoonMap{
    fn new(device:&wgpu::Device,queue:&wgpu::Queue,encoder:&mut wgpu::CommandEncoder,label:&str,bytes:&[u8],format:wgpu::TextureFormat,expected:[u32;2],language:ShaderLanguage)->Result<Self,String>{
        let mut rgba=image::load_from_memory(bytes).map_err(|e|format!("{label}: {e}"))?.to_rgba8();let (w,h)=rgba.dimensions();
        if [w,h]!=expected{return Err(format!("{label}: unexpected source dimensions"));}
        // Three.TextureLoader's default flipY is true, including the two-byte height PNG.
        image::imageops::flip_vertical_in_place(&mut rgba);
        let mips=w.max(h).ilog2()+1;
        let texture=device.create_texture(&wgpu::TextureDescriptor{label:Some(label),size:wgpu::Extent3d{width:w,height:h,depth_or_array_layers:1},mip_level_count:mips,sample_count:1,dimension:wgpu::TextureDimension::D2,format,usage:wgpu::TextureUsages::COPY_DST|wgpu::TextureUsages::TEXTURE_BINDING|wgpu::TextureUsages::RENDER_ATTACHMENT,view_formats:&[]});
        queue.write_texture(wgpu::TexelCopyTextureInfo{texture:&texture,mip_level:0,origin:wgpu::Origin3d::ZERO,aspect:wgpu::TextureAspect::All},rgba.as_raw(),wgpu::TexelCopyBufferLayout{offset:0,bytes_per_row:Some(w*4),rows_per_image:Some(h)},wgpu::Extent3d{width:w,height:h,depth_or_array_layers:1});
        // GPU mip reduction: sRGB views decode/encode around the linear average,
        // while the height texture remains linear (its R/G encode a single height).
        let mip=Raster::mip(device,label,format,language)?;
        let sampler=device.create_sampler(&wgpu::SamplerDescriptor{label:Some("Ponlai moon mip"),min_filter:wgpu::FilterMode::Linear,mag_filter:wgpu::FilterMode::Linear,..Default::default()});
        let level=|i|texture.create_view(&wgpu::TextureViewDescriptor{base_mip_level:i,mip_level_count:Some(1),..Default::default()});
        for i in 1..mips{mip.encode(device,encoder,&sampler,&level(i-1),&level(i));}
        let view=texture.create_view(&Default::default());Ok(Self{texture,view})
    }
}
pub struct NightAssets{words:wgpu::Buffer,records:wgpu::Buffer,colour:MoonMap,height:MoonMap,sampler:wgpu::Sampler}
impl NightAssets{
    /// Initialize once per device on the resource worker; caller submits encoder before drawing.
    pub fn new(device:&wgpu::Device,queue:&wgpu::Queue,encoder:&mut wgpu::CommandEncoder,language:ShaderLanguage)->Result<Self,String>{
        if WORDS.len()!=155648*4||RECORDS.len()!=49152*16{return Err("Ponlai star catalogue ABI mismatch".into());}
        let storage=|label,contents|device.create_buffer_init(&wgpu::util::BufferInitDescriptor{label:Some(label),contents,usage:wgpu::BufferUsages::STORAGE});
        let colour=MoonMap::new(device,queue,encoder,"Ponlai moon colour",MOON_COLOUR,wgpu::TextureFormat::Rgba8UnormSrgb,[1024,512],language)?;
        let height=MoonMap::new(device,queue,encoder,"Ponlai moon height",MOON_HEIGHT,wgpu::TextureFormat::Rgba8Unorm,[512,256],language)?;
        let sampler=device.create_sampler(&wgpu::SamplerDescriptor{label:Some("Ponlai moon trilinear longitude wrap"),address_mode_u:wgpu::AddressMode::Repeat,address_mode_v:wgpu::AddressMode::ClampToEdge,mag_filter:wgpu::FilterMode::Linear,min_filter:wgpu::FilterMode::Linear,mipmap_filter:wgpu::MipmapFilterMode::Linear,anisotropy_clamp:4,..Default::default()});
        Ok(Self{words:storage("Ponlai star words",WORDS),records:storage("Ponlai star records",RECORDS),colour,height,sampler})
    }
    pub fn words(&self)->&wgpu::Buffer{&self.words}
    pub fn records(&self)->&wgpu::Buffer{&self.records}
    pub fn colour(&self)->&wgpu::TextureView{&self.colour.view}
    pub fn height(&self)->&wgpu::TextureView{&self.height.view}
    pub fn sampler(&self)->&wgpu::Sampler{&self.sampler}
}
