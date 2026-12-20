//! Native Ponlai atmosphere, clouds and cached HDR test renderer.
//! Upstream TSL is compiled with its own Three r187 builder; only the vertex/host ABI is adapted.
//! See PONLAI_HANDOFF.md in the delivery. All internal LUTs are 32-bit, as upstream.
#![allow(dead_code)]
use wgpu::util::DeviceExt;
pub mod cloud_runtime;
pub mod cloud_schedule;
pub mod haze_state;
pub mod haze_gpu;
pub mod generation;
pub mod day_cycle;
pub mod weather;
pub mod exposure_keys;
pub mod display_state;
pub mod display_gpu;
pub mod display_finish;
pub mod raster;
pub mod capture;
pub mod disk_cache;
pub mod night_assets;
pub mod sky_bake;
pub mod bsp_display;
pub mod bloom;
pub mod cache_jobs;
pub mod cache_owner;
pub mod host;
pub mod live;
pub mod frozen_shadow;
pub mod frozen_request;
pub mod bsp_shadow;
pub mod key_lift;
mod request_identity;
pub mod dome_inputs;
pub mod radiometry;
pub mod sky_track;
pub mod tune;
#[cfg(test)] mod upstream_tests;

/// Upstream's `fract(sin(dot(p,k))*K)` hashes (night sky, synoptic map, march jitter) take
/// arguments up to ~1e6. Vulkan/D3D only specify `sin` on [-pi,pi]; NVIDIA's fast range
/// reduction leaves bands of correlated values (the dotted Milky Way streaks). Reduce by 2pi
/// exactly first (Cody-Waite, products exact for |k| < 2^20), as the reference platform's
/// IEEE `sin` does, so the hashes decorrelate as authored. Only `sin( dot(` hash sites change.
const HASH_SIN:&str="float djk_hash_sin(float x){precise float k=round(x*0.15915494309189535);precise float r=x-k*6.0;r=r-k*0.28125;r=r-k*0.00193023681640625;r=r-k*5.070363386039389e-06;return sin(r);}\n";
fn slang_source(source:&str)->String{
    let source=source.replace("#include \"full_compat.slang\"",include_str!("../../../shader_modules/slang/bsp/full_compat.slang"));
    if source.contains("sin( dot("){format!("{HASH_SIN}{}",source.replace("sin( dot(","djk_hash_sin( dot("))}else{source}
}

const VERTEX: &str = r#"
struct Out { @builtin(position) position: vec4<f32>, @location(0) uv: vec2<f32> }
@vertex fn vertex(@builtin(vertex_index) i: u32) -> Out {
    let uv = array<vec2<f32>, 3>(vec2<f32>(0., -1.), vec2<f32>(0., 1.), vec2<f32>(2., 1.))[i];
    var out: Out;
    // Identical geometry/UV interpolation to three r187 QuadGeometry.
    out.position = vec4<f32>(uv.x * 2. - 1., 1. - uv.y * 2., 0., 1.);
    out.uv = uv;
    return out;
}
"#;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Medium {
    pub rayleigh_scale: f32,
    pub mie_scale: f32,
    pub aerosol: f32,
    pub ozone: [f32; 3],
    pub ozone_scale: f32,
    pub ground_albedo: [f32; 3],
}
impl Default for Medium {
    fn default() -> Self { Self { rayleigh_scale: 1., mie_scale: 2.5, aerosol: 1.,
        ozone: [0.00259, 0.00166, 0.], ozone_scale: 0.6, ground_albedo: [0.06, 0.08, 0.1] } }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    /// Ponlai coordinates: Y up, directions normalized by the caller.
    pub sun: [f32; 3], pub moon: [f32; 3],
    /// Radius from planet center, in km. Upstream default is 2 m over ground.
    pub radius_km: f32,
    pub fog_reach_km: f32,
    pub sun_illuminance: [f32; 3], pub moon_illuminance: [f32; 3],
    pub rayleigh_forward: f32, pub polarisation: f32, pub mie_g: f32,
    pub shadow_depth: f32, pub shadow_softness_degrees: f32,
    pub moon_rayleigh: f32, pub moon_mie: f32,
}
impl Default for View {
    fn default() -> Self { Self {
        sun: [0.30942637, 0.61885273, -0.7219949], moon: [0., -1., 0.],
        radius_km: 6360.002, fog_reach_km: 30., sun_illuminance: [0.6875; 3],
        moon_illuminance: [0.; 3], rayleigh_forward: 0.32, polarisation: 0.26,
        mie_g: 0.76, shadow_depth: 0.55, shadow_softness_degrees: 3.2,
        moon_rayleigh: 0.5492089, moon_mie: 4.0798373,
    } }
}

struct Spec {
    label: &'static str, source: &'static str, slang: &'static str, size: [u32; 2],
    format: wgpu::TextureFormat, uniform: u32, inputs: &'static [(u32, u32, usize)],
}
macro_rules! shader { ($name:literal) => { include_str!(concat!("../../../../../../vendor/ponlai/shaders/", $name, ".frag.wgsl")) }; }
macro_rules! slang { ($name:literal) => { include_str!(concat!("../../../../../../vendor/ponlai/slang/", $name, ".frag.wgsl.slang")) }; }
use wgpu::TextureFormat::{R32Float, Rg32Float, Rgba32Float};
// Each tuple: sampler binding, texture binding, source LUT index. Resource names/ABI are in vendor/ponlai/report.json.
const SPECS: [Spec; 10] = [
    Spec { label: "transmittance", source: shader!("atmosphere-transmittance"), slang: slang!("atmosphere-transmittance"), size:[256,64],format:Rgba32Float,uniform:0,inputs:&[] },
    Spec { label: "multiscat", source: shader!("atmosphere-multiscat"), slang: slang!("atmosphere-multiscat"), size:[192,32],format:Rgba32Float,uniform:0,inputs:&[(1,2,0)] },
    Spec { label: "table", source: shader!("atmosphere-table"), slang: slang!("atmosphere-table"), size:[1869,96],format:Rgba32Float,uniform:0,inputs:&[(1,2,0),(3,4,1)] },
    Spec { label: "table-mie", source: shader!("atmosphere-table-mie"), slang: slang!("atmosphere-table-mie"), size:[1869,96],format:Rg32Float,uniform:0,inputs:&[(1,2,0),(3,4,1)] },
    Spec { label: "sky-row", source: shader!("atmosphere-sky-row"), slang: slang!("atmosphere-sky-row"), size:[512,2],format:Rgba32Float,uniform:0,inputs:&[(1,2,2)] },
    Spec { label: "sky-row-mie", source: shader!("atmosphere-sky-row-mie"), slang: slang!("atmosphere-sky-row-mie"), size:[512,2],format:Rg32Float,uniform:0,inputs:&[(1,2,3)] },
    Spec { label: "fog-table", source: shader!("atmosphere-fog-table"), slang: slang!("atmosphere-fog-table"), size:[128,32],format:Rgba32Float,uniform:0,inputs:&[(1,2,2)] },
    Spec { label: "fog-table-mie", source: shader!("atmosphere-fog-table-mie"), slang: slang!("atmosphere-fog-table-mie"), size:[128,32],format:Rg32Float,uniform:0,inputs:&[(1,2,3)] },
    Spec { label: "shadow-mean", source: shader!("atmosphere-shadow-mean"), slang: slang!("atmosphere-shadow-mean"), size:[256,64],format:R32Float,uniform:0,inputs:&[] },
    // Clear scattering diagnostic only. NOT Ponlai's finished dome (no discs, cirrus, cloud or haze composite).
    Spec { label: "clear-equirect", source: shader!("atmosphere-equirect"), slang: slang!("atmosphere-equirect"), size:[0,0],format:Rgba32Float,uniform:2,inputs:&[(0,1,4),(3,4,5)] },
];

/// Exact WGSL uniform layout: offsets in f32 words, including padding and the unused vertex matrix.
fn pack(index: usize, m: Medium, v: View) -> Vec<f32> {
    let mut a = vec![0.; match index { 0|2|3|4|5=>24,1|6|7|8=>28,9=>40,_=>unreachable!() }];
    fn put(a: &mut [f32], offset: usize, v: [f32;3]) { a[offset..offset+3].copy_from_slice(&v); }
    match index {
        0..=3 => {
            a[0]=m.rayleigh_scale; a[1]=m.mie_scale; a[2]=m.aerosol;
            put(&mut a,4,m.ozone); a[7]=m.ozone_scale;
            if index==1 { put(&mut a,8,m.ground_albedo); }
        }
        4|5 => { put(&mut a,0,v.sun); put(&mut a,4,v.moon); a[7]=v.radius_km; }
        6..=8 => { a[0]=v.fog_reach_km; put(&mut a,4,v.sun); put(&mut a,8,v.moon); }
        9 => {
            a[0]=v.radius_km; put(&mut a,4,v.sun); a[7]=v.rayleigh_forward;
            a[8]=v.polarisation; a[9]=v.mie_g; a[10]=v.shadow_depth; a[11]=v.shadow_softness_degrees;
            put(&mut a,12,v.sun_illuminance); a[15]=v.moon_rayleigh;
            put(&mut a,16,v.moon); a[19]=v.moon_mie; put(&mut a,20,v.moon_illuminance);
        }
        _=>unreachable!(),
    }
    a
}

struct Pass { layout: wgpu::BindGroupLayout, pipeline: wgpu::RenderPipeline }
impl Pass {
    fn new(device: &wgpu::Device, spec: &Spec, vertex: &wgpu::ShaderModule, language:cloud_runtime::ShaderLanguage) -> Result<Self,String> {
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry { binding, visibility: wgpu::ShaderStages::FRAGMENT, ty, count: None };
        let mut entries = vec![entry(spec.uniform, wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset:false,min_binding_size:None })];
        for &(s,t,_) in spec.inputs {
            entries.push(entry(s,wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)));
            entries.push(entry(t,wgpu::BindingType::Texture{sample_type:wgpu::TextureSampleType::Float{filterable:true},view_dimension:wgpu::TextureViewDimension::D2,multisampled:false}));
        }
        let layout=device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor{label:Some(spec.label),entries:&entries});
        let pl=device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor{label:Some(spec.label),bind_group_layouts:&[Some(&layout)],immediate_size:0});
        // Three's material group is group 1. The native full-screen vertex has no camera group.
        // This is the sole change to the emitted fragment text; no scattering equations are edited.
        let source=spec.source.replace("@group( 1 )","@group( 0 )");
        let mut ids:Vec<u32>=entries.iter().map(|e|e.binding).collect();ids.sort_unstable();
        let fs=match language {
            cloud_runtime::ShaderLanguage::Wgsl=>device.create_shader_module(wgpu::ShaderModuleDescriptor{label:Some(spec.label),source:wgpu::ShaderSource::Wgsl(source.into())}),
            cloud_runtime::ShaderLanguage::SlangExperimental=>{
                // Exactly the same descriptor-group relocation as WGSL.
                let source=slang_source(spec.slang).replace(", 1)]]",", 0)]]").replace("space1)","space0)");
                crate::renderer::world::shader_input::prepare_capsule_stage(device,&source,"main",crate::slang_runtime::Stage::Fragment,&Default::default(),&[ids.as_slice()],(1,1,1))?
            }
        };
        let pipeline=device.create_render_pipeline(&wgpu::RenderPipelineDescriptor{
            label:Some(spec.label),layout:Some(&pl),
            vertex:wgpu::VertexState{module:vertex,entry_point:Some("vertex"),compilation_options:Default::default(),buffers:&[]},
            fragment:Some(wgpu::FragmentState{module:&fs,entry_point:Some("main"),compilation_options:Default::default(),targets:&[Some(spec.format.into())]}),
            primitive:Default::default(),depth_stencil:None,multisample:Default::default(),multiview_mask:None,cache:None,
        });
        Ok(Self{layout,pipeline})
    }
}
struct Lut { _texture: wgpu::Texture, view: wgpu::TextureView }
impl Lut {
    fn new(device:&wgpu::Device,s:&Spec)->Self{
        let texture=device.create_texture(&wgpu::TextureDescriptor{label:Some(s.label),size:wgpu::Extent3d{width:s.size[0],height:s.size[1],depth_or_array_layers:1},mip_level_count:1,sample_count:1,dimension:wgpu::TextureDimension::D2,format:s.format,usage:wgpu::TextureUsages::TEXTURE_BINDING|wgpu::TextureUsages::RENDER_ATTACHMENT|wgpu::TextureUsages::COPY_SRC,view_formats:&[]});
        let view=texture.create_view(&Default::default());Self{_texture:texture,view}
    }
}
/// Construct on the pipeline-job worker, not in the render loop. No runtime caller yet.
pub struct Atmosphere { passes: Vec<Pass>, luts: Vec<Lut>, sampler: wgpu::Sampler, medium: Option<Medium>, cut: Option<[f32;4]> }
impl Atmosphere {
    pub fn new(device:&wgpu::Device)->Result<Self,String>{Self::new_with_language(device,cloud_runtime::ShaderLanguage::Wgsl)}
    pub fn new_with_language(device:&wgpu::Device,language:cloud_runtime::ShaderLanguage)->Result<Self,String>{
        if !device.features().contains(wgpu::Features::FLOAT32_FILTERABLE){return Err("Ponlai requires upstream float32-filterable LUTs; no reduced-precision substitute".into());}
        let vertex=match language {
            cloud_runtime::ShaderLanguage::Wgsl=>device.create_shader_module(wgpu::ShaderModuleDescriptor{label:Some("Ponlai fullscreen triangle"),source:wgpu::ShaderSource::Wgsl(VERTEX.into())}),
            cloud_runtime::ShaderLanguage::SlangExperimental=>crate::renderer::world::shader_input::prepare_capsule_stage(device,include_str!("fullscreen.slang"),"vertex",crate::slang_runtime::Stage::Vertex,&Default::default(),&[&[]],(1,1,1))?,
        };
        let scope=device.push_error_scope(wgpu::ErrorFilter::Validation);
        let passes=SPECS.iter().map(|s|Pass::new(device,s,&vertex,language)).collect::<Result<Vec<_>,_>>();
        if let Some(e)=futures_lite::future::block_on(scope.pop()){return Err(format!("Ponlai atmosphere pipeline: {e}"));}
        let passes=passes?;
        let luts=SPECS[..9].iter().map(|s|Lut::new(device,s)).collect();
        let sampler=device.create_sampler(&wgpu::SamplerDescriptor{label:Some("Ponlai LUT clamp-linear"),mag_filter:wgpu::FilterMode::Linear,min_filter:wgpu::FilterMode::Linear,..Default::default()});
        Ok(Self{passes,luts,sampler,medium:None,cut:None})
    }
    fn draw(&self,device:&wgpu::Device,encoder:&mut wgpu::CommandEncoder,index:usize,m:Medium,v:View,target:&wgpu::TextureView){
        let spec=&SPECS[index];let pass=&self.passes[index];let data=pack(index,m,v);
        // Immutable per-dispatch uniforms: no later queue.write_buffer can overwrite an earlier recorded pass.
        let buffer=device.create_buffer_init(&wgpu::util::BufferInitDescriptor{label:Some(spec.label),contents:bytemuck::cast_slice(&data),usage:wgpu::BufferUsages::UNIFORM});
        let mut entries=vec![wgpu::BindGroupEntry{binding:spec.uniform,resource:buffer.as_entire_binding()}];
        for &(s,t,lut) in spec.inputs {
            entries.push(wgpu::BindGroupEntry{binding:s,resource:wgpu::BindingResource::Sampler(&self.sampler)});
            entries.push(wgpu::BindGroupEntry{binding:t,resource:wgpu::BindingResource::TextureView(&self.luts[lut].view)});
        }
        let bg=device.create_bind_group(&wgpu::BindGroupDescriptor{label:Some(spec.label),layout:&pass.layout,entries:&entries});
        let mut rp=encoder.begin_render_pass(&wgpu::RenderPassDescriptor{label:Some(spec.label),color_attachments:&[Some(wgpu::RenderPassColorAttachment{view:target,depth_slice:None,resolve_target:None,ops:wgpu::Operations{load:wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),store:wgpu::StoreOp::Store}})],..Default::default()});
        rp.set_pipeline(&pass.pipeline);rp.set_bind_group(0,&bg,&[]);rp.draw(0..3,0..1);
    }
    /// Records the exact upstream updateSync dependency order. Submit this encoder before recording consumers.
    /// The caller must submit every encoded update in order, not discard its command buffer.
    pub fn update(&mut self,device:&wgpu::Device,encoder:&mut wgpu::CommandEncoder,m:Medium,v:View){
        let static_dirty=self.medium!=Some(m);let cut=[v.sun[1],v.moon[1],v.radius_km,v.fog_reach_km];
        if static_dirty{for i in 0..4{self.draw(device,encoder,i,m,v,&self.luts[i].view);}self.medium=Some(m);}
        if static_dirty||self.cut!=Some(cut){for i in 4..9{self.draw(device,encoder,i,m,v,&self.luts[i].view);}self.cut=Some(cut);}
    }
    pub fn lut_view(&self,index:usize)->Option<&wgpu::TextureView>{self.luts.get(index).map(|l|&l.view)}
    /// Clear-atmosphere radiance only. Destination must be Rgba32Float; no tone mapping applied.
    pub fn encode_clear_panorama(&self,device:&wgpu::Device,encoder:&mut wgpu::CommandEncoder,v:View,target:&wgpu::TextureView)->Result<(),&'static str>{
        if self.cut!=Some([v.sun[1],v.moon[1],v.radius_km,v.fog_reach_km]){return Err("update Ponlai LUTs before rendering clear radiance");}
        let m=self.medium.ok_or("Ponlai atmosphere not baked")?;self.draw(device,encoder,9,m,v,target);Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn exact_atmosphere_uniform_offsets(){
        let m=Medium::default();let v=View::default();
        let a=pack(1,m,v);assert_eq!(a.len()*4,112);assert_eq!(&a[4..7],&m.ozone);assert_eq!(&a[8..11],&m.ground_albedo);
        let a=pack(4,m,v);assert_eq!(a.len()*4,96);assert_eq!(a[7],v.radius_km);
        let a=pack(9,m,v);assert_eq!(a.len()*4,160);assert_eq!(&a[12..15],&v.sun_illuminance);assert_eq!(&a[20..23],&v.moon_illuminance);
    }
}
