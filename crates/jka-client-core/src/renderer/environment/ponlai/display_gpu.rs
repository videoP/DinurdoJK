//! The colour grade LUT of Ponlai's SDR display (display-grade).
struct Image{texture:wgpu::Texture,view:wgpu::TextureView}
impl Image{
    fn new(device:&wgpu::Device,name:&str,size:[u32;3],format:wgpu::TextureFormat,dimension:wgpu::TextureDimension,usage:wgpu::TextureUsages)->Self{let texture=device.create_texture(&wgpu::TextureDescriptor{label:Some(name),size:wgpu::Extent3d{width:size[0],height:size[1],depth_or_array_layers:size[2]},mip_level_count:1,sample_count:1,dimension,format,usage,view_formats:&[]});let view=texture.create_view(&Default::default());Self{texture,view}}
    fn write(&self,queue:&wgpu::Queue,bytes:&[u8],bpp:u32){let size=self.texture.size();queue.write_texture(wgpu::TexelCopyTextureInfo{texture:&self.texture,mip_level:0,origin:wgpu::Origin3d::ZERO,aspect:wgpu::TextureAspect::All},bytes,wgpu::TexelCopyBufferLayout{offset:0,bytes_per_row:Some(size.width*bpp),rows_per_image:Some(size.height)},size);}
}
/// The original colour grade LUT alone, for the water's, the map's and the models'
/// grade. Constant upstream asset; the view keeps its texture alive.
pub(in crate::renderer) fn grade_lut(device:&wgpu::Device,queue:&wgpu::Queue)->wgpu::TextureView{
    let lut=Image::new(device,"Ponlai grade LUT",[32,32,32],wgpu::TextureFormat::Rgba16Float,wgpu::TextureDimension::D3,wgpu::TextureUsages::TEXTURE_BINDING|wgpu::TextureUsages::COPY_DST);
    lut.write(queue,include_bytes!("../../../../../../vendor/ponlai/grade.rgba16f"),8);
    lut.view
}
