//! Mode 7: GPU-resident first-hit photons and sparse density reconstruction.
//! Only special-material IDs and final receiver irradiance cross to the CPU.
use super::{GpuTrace, Ray, Vec3, AtomicBool, Ordering};
use crate::renderer::lighting::direct_bake_submit_guard;
use crate::renderer::slang_source::{slang_file, SlangSource};
use blue_water_gpu::shader_host::entry::{acceleration_structure, read, uniform, write};
use wgpu::{BufferUsages as U, util::DeviceExt};
const SHADER:&str=slang_file!("lighting/direct_bake_photons");
const TRACE_BATCH:usize=32768;
// Bound expensive gather dispatches so surface configuration can drain work.
pub(in crate::renderer::lighting::lightmap_sun) const GATHER_BATCH:usize=65536;
const GATHER_DISPATCH:usize=8192;
type Record=[[f32;4];3];
pub(super) struct Backend {
    emit:wgpu::ComputePipeline,patch:wgpu::ComputePipeline,link:wgpu::ComputePipeline,
    compact:wgpu::ComputePipeline,gather:wgpu::ComputePipeline,normals:wgpu::Buffer,has_special:bool,
}
pub(in crate::renderer::lighting::lightmap_sun) struct GpuPhotonMap {photons:wgpu::Buffer,buckets:wgpu::Buffer,retained:wgpu::Buffer,job:wgpu::Buffer,allocation:wgpu::Buffer,pending:std::sync::Mutex<Option<wgpu::CommandBuffer>>}
fn buffer(d:&wgpu::Device,label:&str,size:u64,usage:U)->wgpu::Buffer {
    d.create_buffer(&wgpu::BufferDescriptor{label:Some(label),size,usage,mapped_at_creation:false})
}
fn upload(d:&wgpu::Device,label:&str,contents:&[u8],usage:U)->wgpu::Buffer {
    d.create_buffer_init(&wgpu::util::BufferInitDescriptor{label:Some(label),contents,usage})
}
fn binding(binding:u32,buffer:&wgpu::Buffer)->wgpu::BindGroupEntry<'_> {wgpu::BindGroupEntry{binding,resource:buffer.as_entire_binding()}}
fn group(d:&wgpu::Device,pipeline:&wgpu::ComputePipeline,entries:&[wgpu::BindGroupEntry<'_>])->wgpu::BindGroup {
    d.create_bind_group(&wgpu::BindGroupDescriptor{label:Some("resident photons"),layout:&pipeline.get_bind_group_layout(0),entries})
}
fn dispatch(encoder:&mut wgpu::CommandEncoder,pipeline:&wgpu::ComputePipeline,bind:&wgpu::BindGroup,count:u32) {
    if count==0{return;}let mut pass=encoder.begin_compute_pass(&Default::default());
    pass.set_pipeline(pipeline);pass.set_bind_group(0,bind,&[]);pass.dispatch_workgroups(count.div_ceil(64),1,1);
}
fn check(cancel:&AtomicBool)->Result<(),String> {
    if cancel.load(Ordering::Relaxed){return Err("cancelled".into());}
    if crate::renderer::device_lost(){return Err("device lost during photon bake".into());}Ok(())
}
fn readback<T:bytemuck::Pod>(d:&wgpu::Device,staging:&wgpu::Buffer,count:usize,submission:wgpu::SubmissionIndex)->Result<Vec<T>,String> {
    let bytes=(count*std::mem::size_of::<T>()) as u64;let(tx,rx)=std::sync::mpsc::channel();
    staging.slice(..bytes).map_async(wgpu::MapMode::Read,move|r|{let _=tx.send(r);});
    if let Err(e)=d.poll(wgpu::PollType::Wait{submission_index:Some(submission),timeout:Some(std::time::Duration::from_secs(30))}) {staging.unmap();return Err(format!("resident photon wait: {e:?}"));}
    match rx.recv_timeout(std::time::Duration::from_secs(1)){Ok(Ok(()))=>{},other=>{staging.unmap();return Err(format!("resident photon readback: {other:?}"));}}
    let view=match staging.slice(..bytes).get_mapped_range(){Ok(v)=>v,Err(e)=>{staging.unmap();return Err(format!("resident photon mapping: {e:?}"));}};
    let result=bytemuck::cast_slice::<u8,T>(&view).to_vec();drop(view);staging.unmap();Ok(result)
}
impl Backend {
    pub(super) fn new(d:&wgpu::Device,normals:&[Vec3],has_special:bool)->Result<Self,String> {
        let limits=d.limits();if limits.max_storage_buffers_per_shader_stage<6{return Err("resident photons require six storage buffer bindings".into());}
        if normals.len() as u64*16>u64::from(limits.max_storage_buffer_binding_size).min(limits.max_buffer_size){return Err("resident photon normals exceed device limit".into());}
        let normal_data:Vec<_>=if normals.is_empty(){vec![[0.0f32;4]]}else{normals.iter().map(|n|n.extend(0.0).to_array()).collect()};
        let validation=d.push_error_scope(wgpu::ErrorFilter::Validation);
        let shader=SlangSource::new(SHADER);
        let pipeline=|entry:&str,entries:&[wgpu::BindGroupLayoutEntry]|shader.compute_pipeline(d,entry,entry,entries);
        let backend=Self{
            emit:pipeline("emit_main",&[acceleration_structure(0),read(1),read(2),write(3),write(4),uniform(5)]),
            patch:pipeline("patch_main",&[write(3),read(9)]),
            link:pipeline("link_main",&[write(3),uniform(5),write(6),write(8)]),
            compact:pipeline("compact_main",&[write(3),write(6),write(7),write(8)]),
            gather:pipeline("gather_main",&[write(3),uniform(5),write(6),write(7),write(8),read(10),write(11)]),
            normals:upload(d,"photon caster normals",bytemuck::cast_slice(&normal_data),U::STORAGE),has_special};
        if let Some(error)=crate::renderer::block_on(validation.pop()){return Err(format!("resident photon shader validation: {error}"));}Ok(backend)
    }
}
impl GpuTrace {
    pub(in crate::renderer::lighting::lightmap_sun) fn prepare_resident_photon_map(&self,params:&[[f32;4]],count:u32,cell:f32,cancel:&AtomicBool,cpu_hit:impl Fn(u32)->Option<Record>+Sync,report:impl Fn(u32)+Sync)->Result<GpuPhotonMap,String> {
        use rayon::prelude::*;
        check(cancel)?;let backend=self.photon.as_ref().ok_or("resident photon backend unavailable")?;let d=&self.device;let q=&self.queue;
        if count==0 || !cell.is_finite() || cell<=0.0{return Err("invalid photon count or cell size".into());}
        // Sparse hash, independent of total map volume. Maximum resident
        // per-fixture data is about 11 MiB for the original 131k photon cap.
        let bucket_count=(count*2).next_power_of_two().max(4096);
        let limit=u64::from(d.limits().max_storage_buffer_binding_size).min(d.limits().max_buffer_size);
        if u64::from(count)*48>limit || u64::from(bucket_count)*16>limit || params.len() as u64*16>limit{return Err("resident photon map exceeds device storage limits".into());}
        let mut params=params.to_vec();params[1][2]=if backend.has_special{1.0}else{0.0};
        let emitter=upload(d,"photon emitter geometry",bytemuck::cast_slice(&params),U::STORAGE);
        let photons=buffer(d,"resident photon hits",u64::from(count)*48,U::STORAGE);
        let buckets=buffer(d,"photon hash buckets",u64::from(bucket_count)*16,U::STORAGE);
        let retained=buffer(d,"photon reservoirs",u64::from(count)*4,U::STORAGE);
        let allocation=buffer(d,"photon reservoir allocator and error",8,U::STORAGE);
        let fallback=buffer(d,"special photon IDs",u64::from(count+1)*4,U::STORAGE|U::COPY_SRC);
        // A small uniform per dispatch avoids write_buffer/submit per ray batch.
        // Keep at most one fixture's emission command buffer queued at once.
        let job=upload(d,"photon gather job",bytemuck::cast_slice(&[0u32,count,cell.to_bits(),count]),U::UNIFORM);
        let staging=buffer(d,"photon special count",4,U::MAP_READ|U::COPY_DST);
        let mut trace_encoder=d.create_command_encoder(&Default::default());
        for first in (0..count).step_by(TRACE_BATCH){
            check(cancel)?;let batch=(count-first).min(TRACE_BATCH as u32);
            let trace_job=upload(d,"photon emit job",bytemuck::cast_slice(&[first,count,cell.to_bits(),batch]),U::UNIFORM);
            let emit=group(d,&backend.emit,&[wgpu::BindGroupEntry{binding:0,resource:self.tlas.as_binding()},binding(1,&emitter),binding(2,&backend.normals),binding(3,&photons),binding(4,&fallback),binding(5,&trace_job)]);
            dispatch(&mut trace_encoder,&backend.emit,&emit,batch);
        }
        trace_encoder.copy_buffer_to_buffer(&fallback,0,&staging,0,4);
        let trace_started=std::time::Instant::now();
        let special_count={
            let _guard=direct_bake_submit_guard();check(cancel)?;
            let submission=q.submit([trace_encoder.finish()]);
            readback::<u32>(d,&staging,1,submission)?[0]
        };
        self.photon_trace_ns.fetch_add(trace_started.elapsed().as_nanos() as u64,Ordering::Relaxed);
        self.photon_rays.fetch_add(u64::from(count),Ordering::Relaxed);report(45);
        if special_count>count{return Err("invalid special photon count".into());}check(cancel)?;
        let mut encoder=d.create_command_encoder(&Default::default());
        if special_count>0{
            let special_started=std::time::Instant::now();
            let bytes=u64::from(special_count)*4;let ids_staging=buffer(d,"photon special IDs readback",bytes,U::MAP_READ|U::COPY_DST);
            let mut copy=d.create_command_encoder(&Default::default());copy.copy_buffer_to_buffer(&fallback,4,&ids_staging,0,bytes);
            let ids={let _guard=direct_bake_submit_guard();check(cancel)?;let submission=q.submit([copy.finish()]);readback::<u32>(d,&ids_staging,special_count as usize,submission)?};
            if ids.iter().any(|&i|i>=count){return Err("invalid special photon index".into());}
            self.photon_fallbacks.fetch_add(u64::from(special_count),Ordering::Relaxed);
            let patches:Vec<[[f32;4];4]>=ids.into_par_iter().filter_map(|i|{if cancel.load(Ordering::Relaxed){return None;}let p=cpu_hit(i)?;Some([[f32::from_bits(i),0.0,0.0,0.0],p[0],p[1],p[2]])}).collect();
            check(cancel)?;
            if !patches.is_empty(){
                if patches.len() as u64*64>limit{return Err("special photon replacement buffer exceeds device limit".into());}
                let records=upload(d,"exact CPU special photons",bytemuck::cast_slice(&patches),U::STORAGE);
                let bind=group(d,&backend.patch,&[binding(3,&photons),binding(9,&records)]);dispatch(&mut encoder,&backend.patch,&bind,patches.len() as u32);
            }
            self.photon_special_ns.fetch_add(special_started.elapsed().as_nanos() as u64,Ordering::Relaxed);
        }
        // Separate passes ensure every hit and list link is written before
        // reservoir traversal. Each bucket allocates at most its hit count.
        let link=group(d,&backend.link,&[binding(3,&photons),binding(5,&job),binding(6,&buckets),binding(8,&allocation)]);dispatch(&mut encoder,&backend.link,&link,count);
        let compact=group(d,&backend.compact,&[binding(3,&photons),binding(6,&buckets),binding(7,&retained),binding(8,&allocation)]);dispatch(&mut encoder,&backend.compact,&compact,bucket_count);
        check(cancel)?;let pending=std::sync::Mutex::new(Some(encoder.finish()));
        report(55);rverbose!(2, "[DIRECT GPU PHOTONS] resident fixture: {count} emitted, {special_count} exact CPU fallback IDs, {bucket_count} hash buckets, kernel {cell:.1}u");
        Ok(GpuPhotonMap{photons,buckets,retained,job,allocation,pending})
    }
    pub(in crate::renderer::lighting::lightmap_sun) fn gather_photons(&self,map:&GpuPhotonMap,points:&[Ray],cancel:&AtomicBool)->Result<Vec<f32>,String> {
        if points.is_empty(){return Ok(Vec::new());}check(cancel)?;
        if points.len()>GATHER_BATCH{return Err("photon gather batch exceeds bound".into());}
        let backend=self.photon.as_ref().ok_or("resident photon gather unavailable")?;let io=self.fixture_io.lock().unwrap();let d=&self.device;let q=&self.queue;let bytes=(points.len()*4) as u64;
        let mut encoder=d.create_command_encoder(&Default::default());
        // Several short compute passes, one submission and one scalar readback.
        // Input/output offsets are aligned (8192 records per full dispatch).
        for first in (0..points.len()).step_by(GATHER_DISPATCH) {
            let count=(points.len()-first).min(GATHER_DISPATCH);
            let bind=group(d,&backend.gather,&[binding(3,&map.photons),binding(5,&map.job),binding(6,&map.buckets),binding(7,&map.retained),binding(8,&map.allocation),
                wgpu::BindGroupEntry{binding:10,resource:wgpu::BindingResource::Buffer(wgpu::BufferBinding{buffer:&io.input,offset:(first*32) as u64,size:std::num::NonZeroU64::new((count*32) as u64)})},
                wgpu::BindGroupEntry{binding:11,resource:wgpu::BindingResource::Buffer(wgpu::BufferBinding{buffer:&io.output,offset:(first*4) as u64,size:std::num::NonZeroU64::new((count*4) as u64)})},
            ]);
            dispatch(&mut encoder,&backend.gather,&bind,count as u32);
        }
        encoder.copy_buffer_to_buffer(&io.output,0,&io.readback,0,bytes);
        let gather_started=std::time::Instant::now();
        let values={
            let _guard=direct_bake_submit_guard();check(cancel)?;
            q.write_buffer(&io.input,0,bytemuck::cast_slice(points));
            // First gather also executes the pending bin build, with no extra
            // queue synchronization. Later resolutions reuse the same map.
            let pending=map.pending.lock().unwrap().take();
            let submission=q.submit(pending.into_iter().chain(std::iter::once(encoder.finish())));
            readback::<f32>(d,&io.readback,points.len(),submission)?
        };
        let ns=gather_started.elapsed().as_nanos() as u64;
        self.photon_gather_ns.fetch_add(ns,Ordering::Relaxed);self.photon_gather_batches.fetch_add(1,Ordering::Relaxed);self.photon_gather_max_ns.fetch_max(ns,Ordering::Relaxed);
        if values.iter().any(|v|!v.is_finite() || *v<0.0){return Err("resident photon hash/gather failed; no partial map cached".into());}
        self.photon_gather_count.fetch_add(points.len() as u64,Ordering::Relaxed);Ok(values)
    }
}
