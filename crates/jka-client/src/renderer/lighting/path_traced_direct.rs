//! GPU-resident per-receiver Monte Carlo direct-light integration. All buffers
//! are bake-worker scratch, reused until the lighting job ends.
use super::{GpuTrace, AtomicBool, Ordering, Vec3};
use super::super::{StaticAoTexelSample, scene};
use super::super::super::lightmap_local as local;

pub(super) const RECEIVER_BATCH: usize = 65536;
type Receiver = [[f32;4];2];
type Piece = [[f32;4];2];
type ResultRow = [f32;4];
type SourceParams = [[f32;4];6];
pub(super) const MAX_SOURCES:usize=32;
const SHADER: &str = include_str!("path_traced_direct.wgsl");

pub(super) struct PathBake {
    pipeline: wgpu::ComputePipeline,
    receiver: wgpu::Buffer,
    params: wgpu::Buffer,
    pieces: wgpu::Buffer,
    result: wgpu::Buffer,
    readback: wgpu::Buffer,
    bind: wgpu::BindGroup,
    capacity: usize,
}
fn buffer(device: &wgpu::Device, label: &str, size: u64, usage: wgpu::BufferUsages) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {label:Some(label),size,usage,mapped_at_creation:false})
}
fn binding(device:&wgpu::Device,pipeline:&wgpu::ComputePipeline,tlas:&wgpu::Tlas,receiver:&wgpu::Buffer,params:&wgpu::Buffer,pieces:&wgpu::Buffer,result:&wgpu::Buffer)->wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor{label:Some("direct path bake"),layout:&pipeline.get_bind_group_layout(0),entries:&[
        wgpu::BindGroupEntry{binding:0,resource:tlas.as_binding()},
        wgpu::BindGroupEntry{binding:1,resource:receiver.as_entire_binding()},
        wgpu::BindGroupEntry{binding:2,resource:params.as_entire_binding()},
        wgpu::BindGroupEntry{binding:3,resource:pieces.as_entire_binding()},
        wgpu::BindGroupEntry{binding:4,resource:result.as_entire_binding()},
    ]})
}
impl PathBake {
    pub(super) fn new(device:&wgpu::Device,tlas:&wgpu::Tlas,has_special:bool)->Self {
        use wgpu::BufferUsages as U;
        let shader = if has_special { std::borrow::Cow::Borrowed(SHADER) } else {
            std::borrow::Cow::Owned(SHADER.replace("const HAS_SPECIAL: bool = true;", "const HAS_SPECIAL: bool = false;"))
        };
        let module=device.create_shader_module(wgpu::ShaderModuleDescriptor{label:Some("direct-only path tracing"),source:wgpu::ShaderSource::Wgsl(shader)});
        let pipeline=device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor{label:Some("direct-only path tracing"),layout:None,module:&module,entry_point:Some("main"),compilation_options:Default::default(),cache:None});
        let receiver=buffer(device,"direct path receivers",(RECEIVER_BATCH*32) as u64,U::STORAGE|U::COPY_DST);
        let params=buffer(device,"direct path parameters",(MAX_SOURCES*96) as u64,U::STORAGE|U::COPY_DST);
        let pieces=buffer(device,"direct path emitter pieces",32,U::STORAGE|U::COPY_DST);
        let result=buffer(device,"direct path integrated irradiance",(RECEIVER_BATCH*16) as u64,U::STORAGE|U::COPY_SRC);
        let readback=buffer(device,"direct path readback",(RECEIVER_BATCH*16) as u64,U::MAP_READ|U::COPY_DST);
        let bind=binding(device,&pipeline,tlas,&receiver,&params,&pieces,&result);
        Self{pipeline,receiver,params,pieces,result,readback,bind,capacity:1}
    }
    fn dispatch(&mut self,gpu:&GpuTrace,receivers:&[Receiver],params:&[SourceParams],pieces:&[Piece])->Result<Vec<ResultRow>,String> {
        if receivers.is_empty(){return Ok(Vec::new());}
        if receivers.len()>RECEIVER_BATCH || params.is_empty() || params.len()>MAX_SOURCES {return Err("invalid direct path batch dimensions".into());}
        let d=&gpu.device;let q=&gpu.queue;
        if pieces.len()>self.capacity {
            let capacity=pieces.len().checked_next_power_of_two().ok_or("too many emitter pieces")?;
            let bytes=(capacity as u64)*32;
            if bytes>u64::from(d.limits().max_storage_buffer_binding_size) {return Err("direct path emitter piece buffer exceeds device limit".into());}
            self.pieces=buffer(d,"direct path emitter pieces",bytes,wgpu::BufferUsages::STORAGE|wgpu::BufferUsages::COPY_DST);
            self.bind=binding(d,&self.pipeline,&gpu.tlas,&self.receiver,&self.params,&self.pieces,&self.result);
            self.capacity=capacity;
        }
        let _guard=crate::renderer::lighting::direct_bake_submit_guard();
        q.write_buffer(&self.receiver,0,bytemuck::cast_slice(receivers));
        q.write_buffer(&self.params,0,bytemuck::cast_slice(params));
        if !pieces.is_empty(){q.write_buffer(&self.pieces,0,bytemuck::cast_slice(pieces));}
        let bytes=(receivers.len()*16) as u64;
        let mut encoder=d.create_command_encoder(&wgpu::CommandEncoderDescriptor{label:Some("direct path dispatch")});
        {let mut pass=encoder.begin_compute_pass(&Default::default());pass.set_pipeline(&self.pipeline);pass.set_bind_group(0,&self.bind,&[]);pass.dispatch_workgroups((receivers.len() as u32).div_ceil(64),1,1);}
        encoder.copy_buffer_to_buffer(&self.result,0,&self.readback,0,bytes);
        let submission=q.submit([encoder.finish()]);
        let (tx,rx)=std::sync::mpsc::channel();
        self.readback.slice(..bytes).map_async(wgpu::MapMode::Read,move|r|{let _=tx.send(r);});
        // One synchronization per integrated receiver batch, never per ray.
        let values=(|| {
            d.poll(wgpu::PollType::Wait{submission_index:Some(submission),timeout:Some(std::time::Duration::from_secs(30))}).map_err(|e|format!("{e:?}"))?;
            rx.recv_timeout(std::time::Duration::from_secs(1)).map_err(|e|e.to_string())?.map_err(|e|e.to_string())?;
            let view=self.readback.slice(..bytes).get_mapped_range().map_err(|e|format!("{e:?}"))?;
            Ok(bytemuck::cast_slice::<u8,ResultRow>(&view).to_vec())
        })();
        self.readback.unmap();values
    }
}

// Aspect-ratio-aware stratification preserves elongated strip emitters.
// AA controls the source sample count, independent of the receiver-edge AA.
fn grid(aa:u8,x:f32,y:f32)->(u32,u32){
    let count=match aa {0=>4u32,1=>8,2=>16,_=>32};
    let mut nx=1u32;let mut ny=count;
    while ny>1 && x/nx as f32>y/(ny as f32*0.5) {nx*=2;ny/=2;}
    (nx,ny)
}
fn piece(light:&scene::DynamicLight)->Piece {
    [[light.position[0],light.position[1],light.position[2],light.radius],
     [light.intensity,light.extra_distance,if light.falloff==scene::DynamicLightFalloff::InverseSquare{1.0}else{0.0},0.0]]
}
fn source(light:&scene::DynamicLight,shape:Option<&scene::LampShape>,aa:u8)->([[f32;4];6],Vec<Piece>){
    let ln=Vec3::from_array(light.emitter_normal).normalize_or_zero();
    let cutoff=if local::gpu_promoted(light){light.color.into_iter().fold(0.0f32,f32::max)}else{-1.0};
    // Exact integer float representation; same sample pattern across both atlas resolutions.
    let seed=((light.position[0].to_bits() ^ light.position[1].to_bits().rotate_left(11) ^ light.position[2].to_bits().rotate_left(22)) & 0x00ff_ffff) as f32;
    let mut params=[[0.0;4];6];
    params[3]=ln.extend(if light.emitter_two_sided {1.0}else{0.0}).to_array();
    params[4]=[light.intensity,cutoff,0.0,0.0];params[5][3]=seed;
    if let Some(q)=local::bake_quad(light,shape){
        let ex=Vec3::from_array(q.axis_x);let ey=ln.cross(ex.normalize_or_zero())*q.half_y;
        let(nx,ny)=grid(aa,ex.length(),q.half_y);
        params[0]=Vec3::from_array(q.center).extend(local::quad_radius(light,q)).to_array();
        params[1]=ex.extend(ex.length()).to_array();params[2]=ey.extend(q.half_y).to_array();
        params[4][2]=nx as f32;params[4][3]=ny as f32;params[5][2]=if aa>=2 {2.0}else{1.0};
        (params,Vec::new())
    }else{
        let pieces=shape.filter(|_|light.falloff==scene::DynamicLightFalloff::InverseSquare).map_or(&[][..],|s|s.pieces.as_slice());
        let pieces=if pieces.is_empty(){vec![piece(light)]}else{pieces.iter().map(|p|piece(&local::piece_light(light,p))).collect()};
        params[5][1]=pieces.len() as f32;(params,pieces)
    }
}

// The special-material fallback must replay the same source estimator, not
// switch to a different area-light quadrature mid-shadow. Only an entirely
// missed horizon uses the existing analytic-cell CPU reference.
fn jitter(i:u32,salt:u32)->f32 {
    let mut x=i^salt;
    x=(x^(x>>16)).wrapping_mul(0x7feb352d);
    x=(x^(x>>15)).wrapping_mul(0x846ca68b);
    (( (x^(x>>16))>>8) as f32+0.5)/16777216.0
}
fn rectangle_cpu(params:&[[f32;4];6],p:Vec3,n:Vec3,incident:f32,visibility:impl Fn(Vec3)->f32)->Option<f32> {
    let vec=|a:[f32;4]|Vec3::new(a[0],a[1],a[2]);
    let center=vec(params[0]);let ex=vec(params[1]);let ey=vec(params[2]);let ln=vec(params[3]);
    let offset=ln*if (p-center).dot(ln)>=0.0 {0.1}else{-0.1};
    let nx=params[4][2] as u32;let ny=params[4][3] as u32;let seed=params[5][3] as u32;
    let sample=|x:u32,y:u32,second:bool| {
        let i=y*nx+x;
        let jx=jitter(i,seed^0x53a9e219);let jy=jitter(i,seed^0x6d2b79f5);
        let u=2.0*(x as f32+if second {1.0-jx}else{jx})/nx as f32-1.0;
        let v=2.0*(y as f32+if second {1.0-jy}else{jy})/ny as f32-1.0;
        let point=center+ex*u+ey*v;let d=point-p;let d2=d.length_squared().max(1e-6);let dir=d/d2.sqrt();
        let w=n.dot(dir).max(0.0)*ln.dot(dir).abs()/d2;
        (w,if w>0.0 {visibility(point+offset).clamp(0.0,1.0)}else{0.0})
    };
    let mut pilot=[(0.0f32,0.0f32);32];let mut total=0.0;let mut lit=0.0;
    for y in 0..ny {for x in 0..nx {
        let (w,v)=sample(x,y,false);pilot[(y*nx+x) as usize]=(w,v);total+=w;lit+=w*v;
    }}
    if total<=0.0 {return None;}
    if params[5][2]>1.5 {
        for y in 0..ny {for x in 0..nx {
            let (w,v)=pilot[(y*nx+x) as usize];
            let mixed=(y.saturating_sub(1)..=(y+1).min(ny-1)).any(|yy| (x.saturating_sub(1)..=(x+1).min(nx-1)).any(|xx| {
                let (other,vis)=pilot[(yy*nx+xx) as usize];
                (other>0.0 && (w<=0.0 || (vis-v).abs()>0.0625)) || (w>0.0 && other<=0.0) || (w>0.0 && v>0.001 && v<0.999)
            }));
            if mixed {let (w2,v2)=sample(x,y,true);total+=0.5*(w2-w);lit+=0.5*(w2*v2-w*v);}
        }}
    }
    (total>0.0).then(||incident*(lit/total).clamp(0.0,1.0))
}

// One bounded submission can integrate receivers belonging to multiple lamps.
// Source IDs are exact small integers in position.w; discrete pieces use a
// packed-table base offset in ex_half.w (unused by discrete emitters).
fn submit(gpu:&GpuTrace,input:&[Receiver],params:&[SourceParams],pieces:&[Piece],cancel:&AtomicBool)->Option<Vec<ResultRow>> {
    if input.is_empty(){return Some(Vec::new());}
    if cancel.load(Ordering::Relaxed)||gpu.failed.load(Ordering::Relaxed){return None;}
    let Some(path)=gpu.path.as_ref() else {gpu.failed.store(true,Ordering::Relaxed);return None;};
    let mut path=path.lock().unwrap_or_else(|e|e.into_inner());
    if cancel.load(Ordering::Relaxed)||gpu.failed.load(Ordering::Relaxed){return None;}
    let started=std::time::Instant::now();
    let result=path.dispatch(gpu,input,params,pieces);
    let ns=started.elapsed().as_nanos() as u64;
    gpu.path_dispatch_ns.fetch_add(ns,Ordering::Relaxed);gpu.path_max_ns.fetch_max(ns,Ordering::Relaxed);
    match result {
        Ok(values)=>{
            gpu.path_dispatches.fetch_add(1,Ordering::Relaxed);
            gpu.path_receivers.fetch_add(input.len() as u64,Ordering::Relaxed);
            gpu.rays.fetch_add(values.iter().map(|v|v[3] as u64).sum(),Ordering::Relaxed);
            Some(values)
        }
        Err(e)=>{eprintln!("[DIRECT PATH] dispatch failed: {e}");gpu.failed.store(true,Ordering::Relaxed);None}
    }
}
fn receiver(s:&StaticAoTexelSample,source:usize)->Receiver {
    [Vec3::from_array(s.position).extend(source as f32).to_array(),Vec3::from_array(s.normal).extend(0.0).to_array()]
}
fn resolve(gpu:&GpuTrace,light:&scene::DynamicLight,shape:Option<&scene::LampShape>,aa:u8,source_params:&SourceParams,
    samples:&[StaticAoTexelSample],values:&[ResultRow],cancel:&AtomicBool,
    fallback:&(impl Fn(StaticAoTexelSample,Vec3)->f32+Sync))->Vec<(f32,f32)> {
    let needs_cpu=|v:&ResultRow|v[2]>0.0 || !v[0].is_finite() || !v[1].is_finite();
    let one=|sample:StaticAoTexelSample,v:&ResultRow| {
        if cancel.load(Ordering::Relaxed){return (0.0,0.0);}
        if !needs_cpu(v){return (v[0].max(0.0),v[1].clamp(0.0,v[0].max(0.0)));}
        gpu.path_fallbacks.fetch_add(1,Ordering::Relaxed);
        let p=Vec3::from_array(sample.position);let n=Vec3::from_array(sample.normal).normalize_or_zero();
        let vis=|target|if cancel.load(Ordering::Relaxed){0.0}else{fallback(sample,target)};
        if source_params[5][2]!=0.0 {
            let a=local::fixture_unoccluded(light,shape,p,n);
            let weight=local::gpu_cutoff_weight(light,a);
            if a<=1e-8 || weight<=0.0 {return (0.0,0.0);}
            if let Some(b)=rectangle_cpu(source_params,p,n,a,&vis) {return (a*weight,b*weight);}
        }
        let (a,b)=local::fixture_irradiance(light,shape,p,n,aa,vis);
        let weight=local::gpu_cutoff_weight(light,a);(a*weight,b*weight)
    };
    if values.iter().any(needs_cpu) {
        use rayon::prelude::*;
        samples.par_iter().zip(values.par_iter()).map(|(&sample,v)|one(sample,v)).collect()
    }else{samples.iter().zip(values).map(|(&sample,v)|one(sample,v)).collect()}
}
pub(super) type Job<'a>=(&'a scene::DynamicLight,Option<&'a scene::LampShape>,&'a [StaticAoTexelSample]);
pub(super) fn fixtures_many(gpu:&GpuTrace,jobs:&[Job<'_>],aa:u8,cancel:&AtomicBool,
    fallback:impl Fn(StaticAoTexelSample,Vec3)->f32+Sync)->Vec<Vec<(f32,f32)>> {
    let count:usize=jobs.iter().map(|job|job.2.len()).sum();
    // Caller caps the group. Empty fixtures require no dispatch.
    if count==0 || cancel.load(Ordering::Relaxed) || gpu.failed.load(Ordering::Relaxed){return jobs.iter().map(|j|vec![(0.0,0.0);j.2.len()]).collect();}
    if jobs.len()>MAX_SOURCES || count>RECEIVER_BATCH {
        return jobs.iter().map(|&(light,shape,samples)|fixtures(gpu,light,shape,aa,samples,cancel,&fallback)).collect();
    }
    let mut input=Vec::with_capacity(count);let mut params=Vec::with_capacity(jobs.len());let mut pieces=Vec::new();
    for (id,&(light,shape,samples)) in jobs.iter().enumerate(){
        let (mut source_params,source_pieces)=source(light,shape,aa);
        source_params[5][0]=count as f32;
        if source_params[5][2]==0.0 {
            // f32 can represent every integer up to 2^24 exactly.
            if pieces.len().saturating_add(source_pieces.len())>16_777_216 {
                return jobs.iter().map(|&(l,s,r)|fixtures(gpu,l,s,aa,r,cancel,&fallback)).collect();
            }
            source_params[1][3]=pieces.len() as f32;
        }
        pieces.extend(source_pieces);params.push(source_params);
        input.extend(samples.iter().map(|s|receiver(s,id)));
    }
    if (pieces.len().max(1).next_power_of_two() as u64)*32>u64::from(gpu.device.limits().max_storage_buffer_binding_size) {
        return jobs.iter().map(|&(l,s,r)|fixtures(gpu,l,s,aa,r,cancel,&fallback)).collect();
    }
    let Some(values)=submit(gpu,&input,&params,&pieces,cancel) else {return jobs.iter().map(|j|vec![(0.0,0.0);j.2.len()]).collect();};
    let nonempty=jobs.iter().filter(|j|!j.2.is_empty()).count();
    if nonempty>1 {
        gpu.path_grouped_dispatches.fetch_add(1,Ordering::Relaxed);
        gpu.path_grouped_receivers.fetch_add(count as u64,Ordering::Relaxed);
        gpu.path_saved_pilot_submissions.fetch_add((nonempty-1) as u64,Ordering::Relaxed);
    }
    let mut offset=0;
    jobs.iter().zip(&params).map(|(&(light,shape,samples),p)|{
        let end=offset+samples.len();let out=resolve(gpu,light,shape,aa,p,samples,&values[offset..end],cancel,&fallback);offset=end;out
    }).collect()
}
pub(super) fn fixtures(gpu:&GpuTrace,light:&scene::DynamicLight,shape:Option<&scene::LampShape>,aa:u8,samples:&[StaticAoTexelSample],cancel:&AtomicBool,
    fallback:impl Fn(StaticAoTexelSample,Vec3)->f32+Sync)->Vec<(f32,f32)> {
    let (mut params,pieces)=source(light,shape,aa);
    let mut result=Vec::with_capacity(samples.len());
    for chunk in samples.chunks(RECEIVER_BATCH){
        if cancel.load(Ordering::Relaxed)||gpu.failed.load(Ordering::Relaxed){result.extend(std::iter::repeat_n((0.0,0.0),chunk.len()));continue;}
        let input:Vec<Receiver>=chunk.iter().map(|s|receiver(s,0)).collect();
        params[5][0]=chunk.len() as f32;
        if let Some(values)=submit(gpu,&input,std::slice::from_ref(&params),&pieces,cancel){
            result.extend(resolve(gpu,light,shape,aa,&params,chunk,&values,cancel,&fallback));
        }else{result.extend(std::iter::repeat_n((0.0,0.0),chunk.len()));}
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn aspect_grid_preserves_strips(){assert_eq!(grid(3,128.0,1.0),(32,1));assert_eq!(grid(3,1.0,128.0),(1,32));assert_eq!(grid(2,4.0,4.0),(4,4));}
}
