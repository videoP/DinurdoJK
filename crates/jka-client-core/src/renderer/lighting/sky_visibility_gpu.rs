//! Hardware sky openness, independent of the local emitter backend. Only
//! bounded bake dispatches; no runtime shading changes. Special alpha/patch
//! rays are evaluated by the original CPU reference, not approximated as opaque.
use super::{StaticAoRenderTriangle, StaticAoTexelSample, AtomicBool, Ordering, Vec3};
use crate::renderer::lighting::{direct_bake_submit_guard, ray_tracing::{create_rt_triangle_blas, rt_triangle_blas_build_entry, RayTracedTriangleBlas}};
use rayon::prelude::*;
use std::time::{Duration, Instant};
use wgpu::BufferUsages as U;

pub(super) const BATCH: usize = 32768;
pub(super) const DEFAULT_BATCH: usize = 8192;
const SHADER: &str = include_str!("sky_visibility_gpu.wgsl");

pub(super) fn record(report:&mut Vec<String>,line:String) {
    // Detailed per-page/setup output remains in the benchmark report.
    if !line.starts_with("[SKY GPU] page ") && !line.starts_with("[SKY GPU] BLAS/TLAS:") {println!("{line}");}
    else {rverbose!(2, "{line}");}
    report.push(line);
}

pub(super) struct Backend<'a> {
    device: &'a wgpu::Device, queue: &'a wgpu::Queue,
    _blases: Vec<RayTracedTriangleBlas>, _tlas: wgpu::Tlas,
    pipeline: wgpu::ComputePipeline, has_special: bool,
    input: wgpu::Buffer, output: wgpu::Buffer, readback: wgpu::Buffer,
    uniform: wgpu::Buffer, group: wgpu::BindGroup,
}
impl<'a> Backend<'a> {
    pub(super) fn new(device: &'a wgpu::Device, queue: &'a wgpu::Queue,
        solid: &[StaticAoRenderTriangle], special: &[bool], sky: &[StaticAoRenderTriangle], report:&mut Vec<String>) -> Result<Self,String> {
        if !device.features().contains(wgpu::Features::EXPERIMENTAL_RAY_QUERY) { return Err("hardware ray queries not supported".into()); }
        if solid.len()!=special.len() { return Err("sky caster mask length mismatch".into()); }
        let validation=device.push_error_scope(wgpu::ErrorFilter::Validation);
        let internal=device.push_error_scope(wgpu::ErrorFilter::Internal);
        let memory=device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let result=(|| -> Result<Self,String> {
        let start=Instant::now();
        let mut blases=Vec::new(); let mut masks=Vec::new();
        for mask in [1u8,2,4] {
            let positions: Vec<[f32;3]> = if mask==4 {sky.iter().flat_map(|t|t.positions).collect()}
                else {solid.iter().zip(special).filter(|(_,s)| **s==(mask==2)).flat_map(|(t,_)|t.positions).collect()};
            if positions.is_empty(){continue;}
            let count=u32::try_from(positions.len()).map_err(|_|"sky GPU geometry exceeds index range")?;
            let indices:Vec<_>=(0..count).collect();
            blases.push(create_rt_triangle_blas(device,"sky visibility casters",&positions,&indices,false).ok_or("sky visibility BLAS creation failed")?);
            masks.push(mask);
        }
        if blases.is_empty(){return Err("empty sky visibility scene".into());}
        let mut tlas=device.create_tlas(&wgpu::CreateTlasDescriptor{label:Some("sky visibility TLAS"),max_instances:blases.len() as u32,flags:wgpu::AccelerationStructureFlags::PREFER_FAST_TRACE,update_mode:wgpu::AccelerationStructureUpdateMode::Build});
        let identity=[1.,0.,0.,0.,0.,1.,0.,0.,0.,0.,1.,0.];
        for (i,(b,mask)) in blases.iter().zip(masks).enumerate(){tlas[i]=Some(wgpu::TlasInstance::new(&b.blas,identity,0,mask));}
        let shader=device.create_shader_module(wgpu::ShaderModuleDescriptor{label:Some("sky visibility HW RT"),source:wgpu::ShaderSource::Wgsl(SHADER.into())});
        let pipeline=device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor{label:Some("sky visibility HW RT"),layout:None,module:&shader,entry_point:Some("main"),compilation_options:Default::default(),cache:None});
        let buffer=|size,usage|device.create_buffer(&wgpu::BufferDescriptor{label:Some("sky visibility scratch"),size,usage,mapped_at_creation:false});
        let input=buffer((BATCH*32) as u64,U::STORAGE|U::COPY_DST);
        let output=buffer((BATCH*20) as u64,U::STORAGE|U::COPY_SRC);
        let readback=buffer((BATCH*20) as u64,U::MAP_READ|U::COPY_DST);
        let uniform=buffer(16,U::UNIFORM|U::COPY_DST);
        let mut enc=device.create_command_encoder(&Default::default());
        let entries:Vec<_>=blases.iter().map(rt_triangle_blas_build_entry).collect();
        enc.build_acceleration_structures(entries.iter(),[&tlas]);
        {let _guard=direct_bake_submit_guard();let submission=queue.submit([enc.finish()]);
        device.poll(wgpu::PollType::Wait{submission_index:Some(submission),timeout:Some(Duration::from_secs(30))}).map_err(|e|format!("sky BVH build: {e:?}"))?;}
        let group=device.create_bind_group(&wgpu::BindGroupDescriptor{label:Some("sky visibility reusable bind group"),layout:&pipeline.get_bind_group_layout(0),entries:&[
            wgpu::BindGroupEntry{binding:0,resource:tlas.as_binding()},wgpu::BindGroupEntry{binding:1,resource:input.as_entire_binding()},
            wgpu::BindGroupEntry{binding:2,resource:output.as_entire_binding()},wgpu::BindGroupEntry{binding:3,resource:uniform.as_entire_binding()}]});
        record(report,format!("[SKY GPU] BLAS/TLAS: {} solid ({} special), {} sky triangles, {} instances, {:.3}s setup",solid.len(),special.iter().filter(|&&v|v).count(),sky.len(),blases.len(),start.elapsed().as_secs_f64()));
        Ok(Self{device,queue,_blases:blases,_tlas:tlas,pipeline,has_special:special.iter().any(|&v|v),input,output,readback,uniform,group})
        })();
        let memory=futures_lite::future::block_on(memory.pop());
        let internal=futures_lite::future::block_on(internal.pop());
        let validation=futures_lite::future::block_on(validation.pop());
        if let Some(e)=validation.or(internal).or(memory){return Err(format!("sky GPU setup: {e}"));}
        result
    }
    fn dispatch(&self, points:&[[[f32;4];2]], rays:usize, legacy:bool)->Result<Vec<[u32;5]>,String>{
        let d=self.device;
        let validation=d.push_error_scope(wgpu::ErrorFilter::Validation);
        let internal=d.push_error_scope(wgpu::ErrorFilter::Internal);
        let result=(|| -> Result<Vec<[u32;5]>,String> {
        let size=(points.len()*20) as u64;
        let params=[points.len() as u32,rays as u32,u32::from(legacy),u32::from(self.has_special)];
        let mut enc=d.create_command_encoder(&Default::default());
        {let mut pass=enc.begin_compute_pass(&Default::default());pass.set_pipeline(&self.pipeline);pass.set_bind_group(0,&self.group,&[]);pass.dispatch_workgroups(points.len() as u32,1,1);}
        enc.copy_buffer_to_buffer(&self.output,0,&self.readback,0,size);
        let _guard=direct_bake_submit_guard();
        self.queue.write_buffer(&self.input,0,bytemuck::cast_slice(points));
        self.queue.write_buffer(&self.uniform,0,bytemuck::cast_slice(&params));
        let sub=self.queue.submit([enc.finish()]);
        let (tx,rx)=std::sync::mpsc::channel();let slice=self.readback.slice(..size);
        slice.map_async(wgpu::MapMode::Read,move |r|{let _=tx.send(r);});
        if let Err(e)=d.poll(wgpu::PollType::Wait{submission_index:Some(sub),timeout:Some(Duration::from_secs(30))}) {self.readback.unmap();return Err(format!("sky GPU poll: {e:?}"));}
        if let Err(e)=rx.recv_timeout(Duration::from_secs(2)).map_err(|e|e.to_string()).and_then(|r|r.map_err(|e|e.to_string())) {self.readback.unmap();return Err(e);}
        let data=slice.get_mapped_range().map_err(|e|format!("sky readback: {e:?}"))?;
        let result=bytemuck::cast_slice::<u8,[u32;5]>(&data).to_vec();drop(data);self.readback.unmap();Ok(result)
        })();
        let internal=futures_lite::future::block_on(internal.pop());
        let validation=futures_lite::future::block_on(validation.pop());
        if let Some(e)=validation.or(internal){return Err(format!("sky GPU dispatch: {e}"));}
        result
    }
    pub(super) fn bake(&self,pages:&[Vec<Option<StaticAoTexelSample>>],rays:usize,legacy:bool,batch:usize,cancel:&AtomicBool,
        reference:&(impl Fn(StaticAoTexelSample,usize)->f32+Sync),mut progress:impl FnMut(u32,u32),report:&mut Vec<String>)->Result<Vec<Vec<f32>>,String>{
        assert!(batch>0 && batch<=BATCH && matches!(rays,16|32|64|128));
        let started=Instant::now(); let mut gpu_time=Duration::ZERO;let mut fallback_time=Duration::ZERO;
        let total=pages.iter().flatten().filter(|s|s.is_some()).count();if total==0{return Err("no valid sky receivers in benchmark scope".into());}let mut done=0usize;let mut exceptional=0usize;let mut batches=0usize;let mut max_dispatch=Duration::ZERO;
        let mut outputs=Vec::with_capacity(pages.len());
        for (page,texels) in pages.iter().enumerate(){
            let mut out=vec![-1.;texels.len()];
            let mut iter=texels.iter().enumerate().filter_map(|(i,s)|s.map(|v|(i,v)));
            loop {
                if cancel.load(Ordering::Relaxed){return Err("cancelled".into());}
                let entries:Vec<_>=iter.by_ref().take(batch).collect();if entries.is_empty(){break;}
                let points:Vec<_>=entries.iter().map(|(_,s)|[Vec3::from_array(s.position).extend(0.).to_array(),Vec3::from_array(s.normal).extend(0.).to_array()]).collect();
                if points.iter().any(|p|p.iter().flatten().any(|v|!v.is_finite()) || Vec3::from_array([p[1][0],p[1][1],p[1][2]]).length_squared()<0.5) {return Err("invalid sky receiver; CPU fallback required".into());}
                let tick=Instant::now();let result=self.dispatch(&points,rays,legacy)?;let dt=tick.elapsed();gpu_time+=dt;max_dispatch=max_dispatch.max(dt);batches+=1;
                if result.len()!=entries.len(){return Err("sky GPU result length mismatch".into());}
                if result.iter().any(|r|r[0]>rays as u32 || r[0] + r[1..].iter().map(|m|m.count_ones()).sum::<u32>() > rays as u32 || (rays..128).any(|i|r[1+i/32]&(1u32<<(i%32))!=0)) {return Err("sky GPU invalid visibility counts".into());}
                let tick=Instant::now();
                let values:Vec<_>=entries.par_iter().zip(&result).map(|((_,sample),r)|{
                    let mut open=r[0] as f32;let mut fallback=0usize;
                    for i in 0..rays {if r[1+i/32]&(1u32<<(i%32))!=0 {open+=reference(*sample,i);fallback+=1;}}
                    ((open/rays as f32).clamp(0.,1.),fallback)
                }).collect();
                fallback_time+=tick.elapsed();
                for ((i,_),(value,count)) in entries.into_iter().zip(values){out[i]=value;exceptional+=count;done+=1;}
                progress(done as u32,total.max(1) as u32);
            }
            record(report,format!("[SKY GPU] page {page}: {} valid / {} luxels",out.iter().filter(|v|**v>=0.).count(),out.len()));outputs.push(out);
        }
        record(report,format!("[SKY GPU] batch {batch}, {rays} rays/receiver: {done} receivers, {} hemisphere rays, {exceptional} exact CPU material/patch rays, {batches} submissions, GPU dispatch+wait+readback {:.3}s, max batch {:.3}s, CPU correction {:.3}s, wall {:.3}s",done*rays,gpu_time.as_secs_f64(),max_dispatch.as_secs_f64(),fallback_time.as_secs_f64(),started.elapsed().as_secs_f64()));
        Ok(outputs)
    }
}

/// Error in the unquantized openness signal; exclude atlas holes, count mask disagreements.
pub(super) fn compare(label:&str, reference:&[Vec<f32>], actual:&[Vec<f32>], rays:usize,report:&mut Vec<String>) {
    let mut n=0usize;let mut mismatch=0usize;let mut above=[0usize;3];let mut sum=0f64;let mut sq=0f64;let mut max=0f32;let mut equal=0usize;let mut worst=(0usize,0usize,0f32,0f32);
    for (p,(a,b)) in reference.iter().zip(actual).enumerate(){
        let mut local=0usize;let mut local_max=0f32;
        for (i,(&x,&y)) in a.iter().zip(b).enumerate(){if (x<0.)!=(y<0.) || !x.is_finite() || !y.is_finite(){mismatch+=1;continue;}if x<0.{continue;}
            let err=(x-y).abs();n+=1;local+=1;sum+=err as f64;sq+=(err as f64).powi(2);if err>max {max=err;worst=(p,i,x,y);}local_max=local_max.max(err);equal+=usize::from(err<=1e-6);
            for (i,threshold) in [1./rays as f32+1e-6,0.05,0.10].into_iter().enumerate(){above[i]+=usize::from(err>threshold);}
        }
        record(report,format!("[SKY BENCH] {label} page {p}: {local} valid, max error {local_max:.6}"));
        mismatch+=a.len().abs_diff(b.len());
    }
    mismatch+=reference.len().abs_diff(actual.len());let denom=n.max(1) as f64;
    record(report,format!("[SKY BENCH] {label}: n={n}, mask/shape mismatch={mismatch}, equal={equal}, MAE={:.6}, RMSE={:.6}, max={max:.6}, >1 sample={}, >5%={}, >10%={}, worst page/index={}/{} ref={:.6} actual={:.6}",sum/denom,(sq/denom).sqrt(),above[0],above[1],above[2],worst.0,worst.1,worst.2,worst.3));
}
