//! GPU-only adapter for completed direct-light pages. No CPU readback or
//! gameplay shader bindings. The sky-normal valid bit is a receiver mask, not
//! a replacement for the directional sky transport integral.
use crate::renderer::lighting::lightmap_sun::StaticSun;
use wgpu::util::DeviceExt;

pub(super) struct DirectInput { pub view:wgpu::TextureView, pub bytes:u64, pub pages:u32, pub local_pages:u32, pub sun_pages:u32 }
fn array_view(texture:&wgpu::Texture)->wgpu::TextureView {
    texture.create_view(&wgpu::TextureViewDescriptor{dimension:Some(wgpu::TextureViewDimension::D2Array),..Default::default()})
}
pub(super) fn dummy(device:&wgpu::Device)->wgpu::TextureView {
    array_view(&device.create_texture(&wgpu::TextureDescriptor{label:Some("GI no direct cache"),size:wgpu::Extent3d{width:1,height:1,depth_or_array_layers:1},mip_level_count:1,sample_count:1,dimension:wgpu::TextureDimension::D2,format:wgpu::TextureFormat::Rgba32Float,usage:wgpu::TextureUsages::TEXTURE_BINDING,view_formats:&[]}))
}
impl DirectInput {
    pub(super) fn spec(device:&wgpu::Device,state:&StaticSun)->Option<(u32,u32,u32,u64,bool,bool)> {
        if !state.gi_direct_ready(){return None;}
        let limits=device.limits();let (local,sun)=state.gi_direct_components();
        if !local&&!sun{return None;}
        let pages=u32::try_from(state.sky_normals.len()).ok()?;
        let width=state.sky_normals.iter().map(|p|p._texture.width()).max()?;
        let height=state.sky_normals.iter().map(|p|p._texture.height()).max()?.checked_add(1)?;
        let bytes=u64::from(width)*u64::from(height)*u64::from(pages)*16;
        if width>limits.max_texture_dimension_2d || height>limits.max_texture_dimension_2d || pages>limits.max_texture_array_layers || bytes>128*1024*1024 {return None;}
        let matches=state.sky_normals.iter().enumerate().any(|(i,p)| {let w=p._texture.width();let h=p._texture.height();
            (local&&state.local_totals.get(i).is_some_and(|q|q._texture.width()==w&&q._texture.height()==h)) ||
            (sun&&state.flux.get(i).is_some_and(|q|q._texture.width()==w&&q._texture.height()==h*2))});
        if !matches{return None;}
        Some((width,height,pages,bytes,local,sun))
    }
    pub fn build(device:&wgpu::Device,encoder:&mut wgpu::CommandEncoder,state:&StaticSun)->Option<Self> {
        let (width,height,pages,bytes,local,sun)=Self::spec(device,state)?;
        let limits=device.limits();
        let texture=device.create_texture(&wgpu::TextureDescriptor{label:Some("GI direct irradiance input"),size:wgpu::Extent3d{width,height,depth_or_array_layers:pages},mip_level_count:1,sample_count:1,dimension:wgpu::TextureDimension::D2,format:wgpu::TextureFormat::Rgba32Float,usage:wgpu::TextureUsages::STORAGE_BINDING|wgpu::TextureUsages::TEXTURE_BINDING,view_formats:&[]});
        let module=crate::renderer::screen_slang::ComputeProgram::new(device,"GI direct page adapter",include_str!("direct_input.wgsl").to_owned(),String::new());
        let pipeline=module.pipeline(device,"pack_direct");
        // Supply format-compatible dummy inputs for absent components. They are
        // never sampled when their component is disabled by the page flags.
        let float_dummy=device.create_texture(&wgpu::TextureDescriptor{label:Some("GI missing direct component"),size:wgpu::Extent3d{width:1,height:1,depth_or_array_layers:3},mip_level_count:1,sample_count:1,dimension:wgpu::TextureDimension::D2,format:wgpu::TextureFormat::R32Float,usage:wgpu::TextureUsages::TEXTURE_BINDING,view_formats:&[]});
        let dummy_local=array_view(&float_dummy);
        let dummy_sun=float_dummy.create_view(&wgpu::TextureViewDescriptor{dimension:Some(wgpu::TextureViewDimension::D2),array_layer_count:Some(1),..Default::default()});
        let no_detail=device.create_buffer_init(&wgpu::util::BufferInitDescriptor{label:Some("GI no fine lamp light"),contents:&[0;16],usage:wgpu::BufferUsages::STORAGE});
        let mut local_pages=0;let mut sun_pages=0;
        for (i,mask) in state.sky_normals.iter().enumerate(){
            let w=mask._texture.width();let h=mask._texture.height();
            let lamp=state.local_totals.get(i).filter(|p|local&&p._texture.width()==w&&p._texture.height()==h);
            let solar=state.flux.get(i).filter(|p|sun&&p._texture.width()==w&&p._texture.height()==h*2);
            local_pages+=u32::from(lamp.is_some());sun_pages+=u32::from(solar.is_some());
            let flags=u32::from(lamp.is_some())|2*u32::from(solar.is_some());
            // Only for this pass: the page's fine lamp corrections.
            let detail=state.adaptive_local.get(i).filter(|words|lamp.is_some()
                && crate::renderer::lighting::lightmap_sun::adaptive_sun::valid_local([w,h],words)
                && std::mem::size_of_val::<[u32]>(words) as u64<=limits.max_storage_buffer_binding_size as u64)
                .map(|words|device.create_buffer_init(&wgpu::util::BufferInitDescriptor{label:Some("GI fine lamp light"),contents:bytemuck::cast_slice(words),usage:wgpu::BufferUsages::STORAGE}));
            let params=device.create_buffer_init(&wgpu::util::BufferInitDescriptor{label:Some("GI direct page parameters"),contents:bytemuck::cast_slice(&[w,h,flags,u32::from(detail.is_some())]),usage:wgpu::BufferUsages::UNIFORM});
            let output=texture.create_view(&wgpu::TextureViewDescriptor{dimension:Some(wgpu::TextureViewDimension::D2),base_array_layer:i as u32,array_layer_count:Some(1),..Default::default()});
            let group=device.create_bind_group(&wgpu::BindGroupDescriptor{label:Some("GI direct page inputs"),layout:&pipeline.get_bind_group_layout(0),entries:&[
                wgpu::BindGroupEntry{binding:0,resource:params.as_entire_binding()},
                wgpu::BindGroupEntry{binding:1,resource:wgpu::BindingResource::TextureView(lamp.map_or(&dummy_local,|p|&p.view))},
                wgpu::BindGroupEntry{binding:2,resource:wgpu::BindingResource::TextureView(solar.map_or(&dummy_sun,|p|&p.view))},
                wgpu::BindGroupEntry{binding:3,resource:wgpu::BindingResource::TextureView(&mask.view)},
                wgpu::BindGroupEntry{binding:4,resource:wgpu::BindingResource::TextureView(&output)},
                wgpu::BindGroupEntry{binding:5,resource:detail.as_ref().unwrap_or(&no_detail).as_entire_binding()},
            ]});
            let mut pass=encoder.begin_compute_pass(&wgpu::ComputePassDescriptor{label:Some("GI direct page adapter"),timestamp_writes:None});
            pass.set_pipeline(&pipeline);pass.set_bind_group(0,&group,&[]);pass.dispatch_workgroups(w.div_ceil(8),(h+1).div_ceil(8),1);
        }
        if local_pages==0 && sun_pages==0{return None;}
        Some(Self{view:array_view(&texture),bytes,pages,local_pages,sun_pages})
    }
}
