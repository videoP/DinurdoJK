//! Original Tidewater procedural tackle meshes exported offline; CPU deformation
//! through the existing dynamic model route. Tackle retains the upstream material
//! channels. The fish are the authored reef fish, posed from their swim loops and lit with the pack's normal map and roughness.
use super::{Fishing,RodFrame,RodKind,State,Species,Tackle,U,SPECIES,blank::{Blank,fly_mesh},lerp,line_cast::Aerial,rod::Geometry};
use crate::{camera::Camera,renderer::{marine_fish::models,DynamicModelSurface,DynamicModelVertex,DynamicModelAlphaMode,DynamicWireframeClass,Ghoul2GpuSkinning,ModelGeometrySource}};
use glam::{Mat3,Quat,Vec3};
use std::{path::{Path,PathBuf},sync::Arc};
use jka_assets::pk3::AssetSearchPath;
#[derive(Clone,Copy)]
pub(super) struct Vertex{pub(super) p:Vec3,pub(super) n:Vec3,pub(super) color:[f32;3],pub(super) part:f32,pub(super) rough:f32,pub(super) metal:f32,pub(super) pattern:f32}
pub(super) struct Mesh{pub(super) verts:Vec<Vertex>,pub(super) indices:Arc<Vec<u32>>}
fn u32_at(b:&[u8],i:usize)->u32{u32::from_le_bytes(b[i..i+4].try_into().unwrap())}
// The external payload is untrusted. Bound the VFS read, validate the exact
// layout and reject invalid vertices/indices before constructing a draw.
const MAX_MESH_BYTES: usize = 8 * 1024 * 1024;
fn read_mesh(b: &[u8]) -> Result<Mesh, &'static str> {
    if b.len() < 8 { return Err("truncated header"); }
    let nv = u32_at(b, 0) as usize;
    let ni = u32_at(b, 4) as usize;
    if nv == 0 || ni == 0 || ni % 3 != 0 { return Err("invalid mesh counts"); }
    let stride = 52;
    let end = nv.checked_mul(stride).and_then(|n| n.checked_add(8)).ok_or("vertex size overflow")?;
    let size = ni.checked_mul(4).and_then(|n| n.checked_add(end)).ok_or("index size overflow")?;
    if size != b.len() { return Err("invalid mesh length"); }
    let mut verts = Vec::with_capacity(nv);
    for v in b[8..end].chunks_exact(stride) {
        let f: [f32;10] = std::array::from_fn(|i| f32::from_bits(u32_at(v, 4*i)));
        if f.iter().any(|x| !x.is_finite()) { return Err("non-finite vertex"); }
        let [rough,metal,pattern]:[f32;3]=std::array::from_fn(|i|f32::from_bits(u32_at(v,40+4*i)));
        if !rough.is_finite() || !metal.is_finite() || !pattern.is_finite() || !(0.0..=1.0).contains(&rough) || !(0.0..=1.0).contains(&metal) || !(0.0..=14.0).contains(&pattern) {return Err("invalid tackle material");}
        verts.push(Vertex { p:Vec3::new(f[0],f[1],f[2]), n:Vec3::new(f[3],f[4],f[5]), color:[f[6],f[7],f[8]], part:f[9],rough,metal,pattern });
    }
    let mut indices = Vec::with_capacity(ni);
    for i in b[end..].chunks_exact(4) {
        let index = u32_at(i,0);
        if index as usize >= nv { return Err("index out of bounds"); }
        indices.push(index);
    }
    super::tackle::bake_patterns(&mut verts,&indices);
    Ok(Mesh { verts, indices: Arc::new(indices) })
}
fn load_mesh(vfs: &mut AssetSearchPath, path: &str) -> Result<Mesh, String> {
    let asset = vfs.read(path, MAX_MESH_BYTES).map_err(|e| format!("{path}: {e}"))?
        .ok_or_else(|| format!("missing {path}"))?;
    read_mesh(&asset.bytes).map_err(|e| format!("{path}: {e}"))
}
pub(super) struct Meshes { rod:super::rod::Rod, tenkara:Blank, fly:Blank, flies:[Mesh;2], bobber:Mesh, lure:Mesh, assets:(PathBuf,Option<PathBuf>), line:Arc<Vec<u32>> }
fn sinking_lure()->Mesh{
    // Faceted 12 cm weighted jig hanging from its top eye. Small geometry,
    // cached with tackle meshes, using the existing dynamic model material.
    let p=[Vec3::ZERO,Vec3::new(0.0,-0.12,0.0),Vec3::new(0.022,-0.045,0.0),Vec3::new(0.0,-0.045,0.012),Vec3::new(-0.022,-0.045,0.0),Vec3::new(0.0,-0.045,-0.012)];
    let mut verts=Vec::with_capacity(24);
    for i in 0..4{
        let a=2+i;let b=2+(i+1)%4;
        for tri in [[0,b,a],[1,a,b]]{
            let n=(p[tri[1]]-p[tri[0]]).cross(p[tri[2]]-p[tri[0]]).normalize_or_zero();
            for j in tri{verts.push(Vertex{p:p[j],n,color:if j==0{[0.8,0.08,0.03]}else{[0.64,0.70,0.74]},part:0.0,rough:0.25,metal:0.85,pattern:0.0});}
        }
    }
    let indices=Arc::new((0..verts.len() as u32).collect());Mesh{verts,indices}
}
impl Meshes {
    pub(super) fn load(base: &Path, game: Option<&Path>, allow_overrides: bool) -> Result<Self, String> {
        let mut vfs = AssetSearchPath::open_game(base, game).map_err(|e| e.to_string())?;
        vfs.set_allow_asset_overrides(allow_overrides);
        let rod = super::rod::Rod::load(&mut vfs)?;
        let bobber = load_mesh(&mut vfs, "models/japro/fishing/tidewater/bobber.bin")?;
        let line = Arc::new((0..48u32).flat_map(|i| {let a=i*2;[a,a+1,a+2,a+1,a+3,a+2,a+2,a+1,a,a+2,a+3,a+1]}).collect());
        Ok(Self { rod, tenkara:Blank::tenkara(), fly:Blank::fly(), flies:[fly_mesh(true),fly_mesh(false)], bobber, lure:sinking_lure(), assets:(base.to_path_buf(),game.map(Path::to_path_buf)), line })
    }
}
pub(super) fn vertex(p:Vec3,n:Vec3,c:[f32;3],depth:bool)->DynamicModelVertex{
    // Tidewater Color and the opaque model fragment path both use linear RGB.
    // Do not apply an sRGB OETF to vertex colors before the fragment shader.
    DynamicModelVertex{position:(p*U).to_array(),normal:n.normalize_or_zero().to_array(),uv:[0.0;2],color:[c[0],c[1],c[2],1.0],depth_hack:if depth{1.0}else{0.0},water_wetness:0.0,foliage_wind:0.0}
}
pub(super) fn tackle_vertex(p:Vec3,n:Vec3,v:&Vertex,depth:bool)->DynamicModelVertex{
    let mut out=vertex(p,n,v.color,depth);
    // No base texture: the white fallback is constant at any UV. Use these
    // two unused channels exclusively for the tagged tackle CPU BRDF path.
    // Encode clearcoat class above the ordinary metalness range.
    let coat=if v.pattern==8.0{2.0}else if v.pattern==9.0{4.0}else{0.0};
    out.uv=[v.rough,v.metal+coat];out
}
pub(in crate::app) fn surface(vertices:Vec<DynamicModelVertex>,indices:Arc<Vec<u32>>,label:&'static str,unlit:bool,origin:Vec3)->DynamicModelSurface{
    DynamicModelSurface{ min_light: false, geometry_source:ModelGeometrySource::Other,authored_lighting:!unlit,material_trace:Some(Arc::from(label)),entity_num:u16::MAX,wireframe_class:DynamicWireframeClass::Effect,raster_visible:true,portal_only:false,vertices:Arc::new(vertices),indices,lighting_origin:(!unlit).then(||crate::scene::jka_position((origin*U).to_array())),rt_rigid:None,ao_glm:None,rt_skinned_key:None,ghoul2_gpu:None,cloth_gpu:None,fx_gpu_sprites:None,authored_glow:false,texture:None,alpha_mode:if unlit{DynamicModelAlphaMode::BlendUnlitDepthWrite}else{DynamicModelAlphaMode::Opaque}}
}
/// How a fish is drawn: held or hooked by the mouth, or placed by its middle.
struct Body{length:f32,at:Vec3,basis:Mat3,by_mouth:bool,
    /// Seconds into the authored swim loop.
    swim:f32,alpha:f32}
fn species_length(f:&Species,kg:f32)->f32{(kg.max(0.001)*1000.0/f.lw[0]).powf(1.0/f.lw[1])/100.0}
/// Loop seconds per radian of `beat`: an ordinary swim beats 14 rad/s, a fight up to twice that.
const SWIM:f32=0.12;
impl Fishing{
    pub(super) fn rebuild_draws(&mut self,cam:Camera,first_person:bool,frame:&RodFrame){
        let motion=&frame.motion;
        let Some(meshes)=self.mesh.take() else { self.draws=Arc::default(); return; };let eye=cam.position/U;let mut draws=Vec::with_capacity(3);
        // Both hands are busy: the rod is put down.
        if self.state==State::Grabbing {
            self.draw_held(&meshes,cam,&mut draws);
            self.draws=Arc::new(draws);self.mesh=Some(meshes);
            return;
        }
        meshes.draw_rod(self.rod,frame,first_person,&mut draws);
        if self.rod.casts_line() && matches!(self.state,State::Windup|State::Flick) {
            meshes.draw_aerial(self.rod,self.tackle,&self.aerial,eye,frame.tip,motion.bobber,&mut draws);
        }
        if self.state==State::Broken {
            // The fragment still attached to the tip recoils, then hangs loose.
            let t=motion.t;
            let spring=(-t*11.0).exp();
            let end=frame.tip.lerp(motion.bobber,0.74*spring)
                -Vec3::Y*(0.46*(1.0-spring))+frame.basis.x_axis*(t*24.0).sin()*(-t*6.0).exp()*0.65;
            let mut line=Vec::with_capacity(98);
            for i in 0..=48 {
                let u=i as f32/48.0;
                let wave=(t*35.0-u*7.0).sin()*(-t*5.0).exp()*0.26;
                let p=frame.tip.lerp(end,u)+frame.basis.x_axis*wave*(u*std::f32::consts::PI).sin();
                let w=(eye-p).cross(end-frame.tip).normalize_or_zero()*0.0015*eye.distance(p).max(1.0);
                for sign in [-1.0,1.0] {
                    let mut vert=vertex(p+w*sign,eye-p,[0.86,0.91,0.97],false);
                    vert.color[3]=((0.78-t)*4.0).clamp(0.0,1.0);
                    line.push(vert);
                }
            }
            draws.push(surface(line,Arc::clone(&meshes.line),"Fishing line recoil",true,frame.tip));
        }
        if self.out(){
            // Landed fish attaches to the left hand in the portrait, otherwise the tip. Compute
            // once here so the line and mouth share the same per-frame endpoint.
            let bobber=if self.state==State::Landing{self.presentation_hook(frame.tip,motion.t)}else{motion.bobber};
            if let Some(bite)=self.bite.as_ref().filter(|b|b.phase!=super::Phase::Wait) {
                let (kg,velocity,alpha)=match self.visitor.as_ref() {
                    Some(v) if bite.phase==super::Phase::Approach=>(v.shown_kg(),v.velocity,v.alpha()),
                    _=>(bite.kg,super::approach::orbit_velocity(bobber,self.fish_pos,self.t*2.15),1.0),
                };
                meshes.draw_visitor(bite.species,kg,self.fish_pos,velocity,alpha,motion.t*14.0,frame.tip,eye,&mut draws);
            }
            let fight=self.fight.as_ref();
            let chord=frame.tip.distance(bobber);
            let direction=(bobber-frame.tip).normalize_or_zero();
            let sideways=direction.cross(Vec3::Y).normalize_or_zero();
            let strain=fight.map_or(0.0,super::mechanics::Fight::strain);
            let sag=if let Some(f)=fight{
                let extra=(motion.line_out-chord).max(0.0);
                // Quadratic control-point sag (the midpoint deflects half this
                // amount). Deliberately readable slack, almost straight at load.
                (extra*(chord+extra)*1.5).sqrt().min(5.0)+0.08*(1.0-f.tension/0.3).clamp(0.0,1.0)
            }else if self.state==State::Landing{if self.portrait_hook.is_some(){0.16}else{0.0}}else if self.state==State::Floating{let extra=(motion.line_out-chord).max(0.0);(extra*(chord+extra)*1.5).sqrt().min(5.0)+0.02}else{motion.line_out*if self.state==State::Flying{0.03}else if self.state==State::Retrieving{0.028}else{0.07}+0.02};
            // Gravity projected normal to the line avoids doubling back along
            // a vertical leader; near vertical, slack bows slightly sideways.
            let gravity=-Vec3::Y+direction*direction.y;
            let slack_dir=if gravity.length_squared()>0.01{gravity.normalize_or_zero()}else{Vec3::X};
            // A fly line is heavy: it hangs to the water and lies on it.
            let sag=if self.rod==RodKind::Fly&&fight.is_none()&&self.state!=State::Landing{sag+0.10*chord}else{sag};
            let mut c=(frame.tip+bobber)*0.5+slack_dir*sag;if self.state==State::Flying{c-=(self.tip-self.tip_old)*2.0;}
            if self.rod.casts_line() {
                if self.state==State::Flying {meshes.draw_aerial(self.rod,self.tackle,&self.aerial,eye,frame.tip,bobber,&mut draws);}
                else{
                    let float=self.water.filter(|_|self.rod==RodKind::Fly&&matches!(self.state,State::Floating|State::Retrieving))
                        .map(|w|w.height+self.wave_offset+0.01);
                    meshes.draw_cast_line(self.rod,eye,frame.origin,strain,&mut draws,|t|{
                        let s=1.0-t;let vibration=(motion.t*std::f32::consts::TAU*10.0-t*18.0).sin()*strain*0.054*(std::f32::consts::PI*t).sin();
                        let mut p=frame.tip*s*s+c*2.0*s*t+bobber*t*t+sideways*vibration;
                        // Only the leader follows a sunk fly down.
                        if let Some(y)=float{p.y=lerp(p.y.max(y),p.y,((t-0.85)/0.15).clamp(0.0,1.0));}
                        p
                    });
                }
            }else{
            let mut line=Vec::with_capacity(98);
            for i in 0..=48{
                let t=i as f32/48.0;let s=1.0-t;
                let vibration=(motion.t*std::f32::consts::TAU*10.0-t*18.0).sin()*strain*0.054*(std::f32::consts::PI*t).sin();
                let p=frame.tip*s*s+c*2.0*s*t+bobber*t*t+sideways*vibration;
                let tangent=(c-frame.tip)*2.0*s+(bobber-c)*2.0*t+Vec3::X*1e-6;
                let to=eye-p;
                let thickness:f32=if fight.is_some(){0.00120}else{0.0008};
                let w=(tangent.normalize_or_zero().cross(to)+Vec3::Y*1e-6).normalize_or_zero()*thickness.max(to.length()*thickness);
                // A shaded edge and glint keep monofilament legible against pale sky reflections.
                line.push(vertex(p-w,to,[0.095,0.145,0.16],false));
                line.push(vertex(p+w,to,[0.70+strain*0.28,0.76+strain*0.16,0.78+strain*0.1],false));
            }
            draws.push(surface(line,Arc::clone(&meshes.line),"Tidewater line",true,frame.origin));
            }
            if self.state==State::Landing{if let Some((i,kg))=self.catch{meshes.draw_landed(i,kg,motion.t,eye,bobber,&mut draws);}}
            else if let Some(f)=fight {
                meshes.draw_swimming(f.species,f.kg,f.beat,f.facing+Vec3::Y*f.velocity.y,f.stamina,f.surge,
                    if f.action==super::Move::Shake{1.0}else{f.slack_risk()},f.bank,bobber,frame.tip,eye,1.0,"Hooked fish",&mut draws);
            }
            else if self.rod.casts_line(){
                // draw_aerial already placed the fly on a cast in the air.
                if self.state!=State::Flying{meshes.draw_fly(self.tackle,bobber,eye,horizontal_yaw(bobber-frame.tip),&mut draws);}
            }else if self.tackle==Tackle::SinkingLure{
                meshes.draw_lure(bobber,motion.t,&mut draws);
            }else{
                let n=self.wave_normal.normalize_or_zero();
                let tilt=if n.length_squared()>0.5{Quat::from_rotation_arc(Vec3::Y,n)}else{Quat::IDENTITY};
                let q=tilt*Quat::from_rotation_x(motion.dip*0.4);
                let scale=(eye.distance(bobber)/7.0).max(1.0);
                let bob=meshes.bobber.verts.iter().map(|v|tackle_vertex(bobber+q*v.p*scale,q*v.n,v,false)).collect();
                draws.push(surface(bob,Arc::clone(&meshes.bobber.indices),"Tidewater bobber",false,bobber));
            }
        }
        self.draws=Arc::new(draws);self.mesh=Some(meshes);
    }
}

fn horizontal_yaw(d:Vec3)->f32{d.x.atan2(d.z)}
impl Meshes {
    pub(super) fn geometry(&self,kind:RodKind)->Geometry{match kind{RodKind::Spin=>self.rod.geometry,RodKind::Tenkara=>self.tenkara.geometry(),RodKind::Fly=>self.fly.geometry()}}
    pub(super) fn draw_rod(&self,kind:RodKind,frame:&RodFrame,first_person:bool,draws:&mut Vec<DynamicModelSurface>){
        match kind{RodKind::Spin=>self.rod.draw(frame,first_person,draws),RodKind::Tenkara=>self.tenkara.draw(frame,first_person,draws),RodKind::Fly=>self.fly.draw(frame,first_person,draws)}
    }
    fn draw_fly(&self,tackle:Tackle,at:Vec3,eye:Vec3,yaw:f32,draws:&mut Vec<DynamicModelSurface>){
        // A real fly is a centimetre long; keep it findable at a distance.
        let q=Quat::from_rotation_y(yaw);let scale=(eye.distance(at)/2.5).clamp(1.0,5.0);
        let mesh=&self.flies[usize::from(tackle==Tackle::SinkingLure)];
        let verts=mesh.verts.iter().map(|v|tackle_vertex(at+q*v.p*scale,q*v.n,v,false)).collect();
        draws.push(surface(verts,Arc::clone(&mesh.indices),"Tidewater lure",false,at));
    }
    /// Coloured casting line ending in a fine clear leader. `f` runs from the
    /// rod tip (0) to the fly (1).
    pub(super) fn draw_cast_line(&self,kind:RodKind,eye:Vec3,origin:Vec3,strain:f32,draws:&mut Vec<DynamicModelSurface>,f:impl Fn(f32)->Vec3){
        let (thick,dark,light)=if kind==RodKind::Fly{(0.0016,[0.26,0.36,0.06],[0.72,0.90,0.24])}else{(0.0010,[0.36,0.11,0.03],[0.98,0.42,0.12])};
        let mut line=Vec::with_capacity(98);
        for i in 0..=48{
            let t=i as f32/48.0;let p=f(t);let to=eye-p;
            let tangent=f((t+0.01).min(1.0))-f((t-0.01).max(0.0))+Vec3::X*1e-6;
            let leader=((t-0.82)/0.05).clamp(0.0,1.0);
            let thickness:f32=thick*(1.0-0.55*leader);
            let w=(tangent.normalize_or_zero().cross(to)+Vec3::Y*1e-6).normalize_or_zero()*thickness.max(to.length()*thickness);
            let tint=|c:[f32;3],clear:[f32;3]|std::array::from_fn(|i|lerp(c[i],clear[i],leader)+strain*0.15);
            line.push(vertex(p-w,to,tint(dark,[0.095,0.145,0.16]),false));
            line.push(vertex(p+w,to,tint(light,[0.70,0.76,0.78]),false));
        }
        draws.push(surface(line,Arc::clone(&self.line),"Tidewater line",true,origin));
    }
    pub(super) fn draw_aerial(&self,kind:RodKind,tackle:Tackle,aerial:&Aerial,eye:Vec3,tip:Vec3,fly:Vec3,draws:&mut Vec<DynamicModelSurface>){
        self.draw_cast_line(kind,eye,tip,0.0,draws,|t|aerial.curve(tip,fly,t));
        self.draw_fly(tackle,fly,eye,horizontal_yaw(fly-tip),draws);
    }
    pub(super) fn draw_remote_cast_line(&self,kind:RodKind,tackle:Tackle,eye:Vec3,tip:Vec3,fly:Vec3,surface_y:Option<f32>,draws:&mut Vec<DynamicModelSurface>){
        let chord=tip.distance(fly);let c=(tip+fly)*0.5-Vec3::Y*(chord*if kind==RodKind::Fly{0.12}else{0.04}+0.02);
        let float=surface_y.filter(|_|kind==RodKind::Fly).map(|y|y+0.01);
        self.draw_cast_line(kind,eye,tip,0.0,draws,|t|{
            let s=1.0-t;let mut p=tip*s*s+c*2.0*s*t+fly*t*t;
            if let Some(y)=float{p.y=lerp(p.y.max(y),p.y,((t-0.85)/0.15).clamp(0.0,1.0));}
            p
        });
        self.draw_fly(tackle,fly,eye,horizontal_yaw(fly-tip),draws);
    }
    fn draw_lure(&self,at:Vec3,t:f32,draws:&mut Vec<DynamicModelSurface>){
        let q=Quat::from_rotation_y(t*2.0)*Quat::from_rotation_z((t*4.0).sin()*0.18);
        let jig=self.lure.verts.iter().map(|v|tackle_vertex(at+q*v.p,q*v.n,v,false)).collect();
        draws.push(surface(jig,Arc::clone(&self.lure.indices),"Tidewater lure",false,at));
    }
    /// The cord between a spear gun and its spear, thicker than fishing line. `sag` hangs its middle, `strain` 0..1.
    pub(super) fn draw_tether(&self,eye:Vec3,from:Vec3,to:Vec3,sag:f32,strain:f32,draws:&mut Vec<DynamicModelSurface>){
        let c=(from+to)*0.5-Vec3::Y*sag*2.0;
        let mut line=Vec::with_capacity(98);
        for i in 0..=48{
            let t=i as f32/48.0;let s=1.0-t;
            let p=from*s*s+c*2.0*s*t+to*t*t;let to_eye=eye-p;
            let tangent=(c-from)*2.0*s+(to-c)*2.0*t+Vec3::X*1e-6;
            let w=(tangent.normalize_or_zero().cross(to_eye)+Vec3::Y*1e-6).normalize_or_zero()*0.0013_f32.max(to_eye.length()*0.0009);
            line.push(vertex(p-w,to_eye,[0.42,0.13,0.02],false));
            line.push(vertex(p+w,to_eye,[1.0,0.48+strain*0.2,0.12+strain*0.2],false));
        }
        draws.push(surface(line,Arc::clone(&self.line),"Spear line",true,from));
    }
    pub(super) fn draw_remote_line(&self,eye:Vec3,tip:Vec3,bobber:Vec3,tackle:Tackle,t:f32,draws:&mut Vec<DynamicModelSurface>){
        let sag=tip.distance(bobber)*0.04+0.02;
        let c=(tip+bobber)*0.5-Vec3::Y*sag;
        let mut line=Vec::with_capacity(98);
        for i in 0..=48{let t=i as f32/48.0;let s=1.0-t;let p=tip*s*s+c*2.0*s*t+bobber*t*t;let tangent=(c-tip)*2.0*s+(bobber-c)*2.0*t+Vec3::X*1e-6;let to=eye-p;let w=(tangent.normalize_or_zero().cross(to)+Vec3::Y*1e-6).normalize_or_zero()*0.0006_f32.max(to.length()*0.0006);for sign in [-1.0,1.0]{line.push(vertex(p+w*sign,to,[0.69,0.72,0.75],false));}}
        draws.push(surface(line,Arc::clone(&self.line),"Tidewater remote line",true,tip));
        if tackle==Tackle::SinkingLure{self.draw_lure(bobber,t,draws);return}
        let scale=(eye.distance(bobber)/7.0).clamp(1.0,3.0);
        let verts=self.bobber.verts.iter().map(|v|tackle_vertex(bobber+v.p*scale,v.n,v,false)).collect();
        draws.push(surface(verts,Arc::clone(&self.bobber.indices),"Tidewater remote bobber",false,bobber));
    }
}

impl Meshes {
    /// Draws nothing until the species has been read in, or if its files are missing. `bend` moves the body sideways
    /// and up in body lengths, given how far a point is behind the mouth (0..1).
    fn draw_fish(&self,species:usize,body:Body,eye:Vec3,label:&'static str,draws:&mut Vec<DynamicModelSurface>,bend:impl Fn(f32)->[f32;2]){
        let Some(model)=models::get(&self.assets.0,self.assets.1.as_deref(),species)else{return};
        if body.alpha<=0.0{return}
        let lod=models::Model::lod(eye.distance(body.at)/body.length.max(0.01));
        let (bones,mouth)=model.pose(lod,body.swim,bend);
        let mesh=model.mesh(lod);
        let origin=body.at-if body.by_mouth{body.basis*mouth*body.length}else{Vec3::ZERO};
        let mut draw=surface(Vec::new(),Arc::clone(&mesh.indices),label,false,body.at);
        draw.ghoul2_gpu=Some(Ghoul2GpuSkinning{capsule_proxy:None,skin_gore:None,speed_smear:None, view_model: false,foliage_wind:false,mesh_key:mesh.key.clone(),
            vertices:Arc::clone(&mesh.vertices),indices:Arc::clone(&mesh.indices),bones:Arc::new(bones),heat_bone:0,
            axis:[body.basis.x_axis,body.basis.y_axis,body.basis.z_axis].map(|a|crate::scene::jka_position((a*body.length*U).to_array())),
            origin:crate::scene::jka_position((origin*U).to_array()),color:[1.0,1.0,1.0,body.alpha],
            uv_xform:[1.0,1.0,0.0,0.0],uv_cross:[0.0;4],specular:None,deform:Default::default(),env_map:false,
            jiggle_offsets:Default::default(),source_material:Some(model.material.clone())});
        draw.texture=Some(Arc::clone(&model.texture));
        draw.alpha_mode=if body.alpha<0.999{DynamicModelAlphaMode::MaskBlend}else{DynamicModelAlphaMode::Mask};
        draws.push(draw);
        if let Some(glow)=&model.glow {
            let mut light=draws.last().unwrap().clone();
            light.texture=Some(Arc::clone(glow));
            light.alpha_mode=DynamicModelAlphaMode::Additive;
            light.authored_lighting=false;
            if let Some(skin)=&mut light.ghoul2_gpu {skin.source_material=None;}
            draws.push(light);
        }
    }
    fn draw_landed(&self,species:usize,kg:f32,t:f32,eye:Vec3,hook:Vec3,draws:&mut Vec<DynamicModelSurface>){
        let Some(f)=SPECIES.get(species)else{return};
        let yaw=(eye.x-hook.x).atan2(eye.z-hook.z)+(t*2.6).sin()*0.25*(-t*0.4).exp();
        let basis=Mat3::from_quat(Quat::from_rotation_y(yaw))*Mat3::from_cols(Vec3::Z,Vec3::X,Vec3::Y);
        let flap=(t*11.0).sin()*0.9*(-t*0.5).exp();
        let body=Body{length:species_length(f,kg),at:hook,basis,by_mouth:true,swim:t*0.5,alpha:1.0};
        self.draw_fish(species,body,eye,"Landed fish",draws,|tail|[flap*tail*tail*0.15,0.0]);
    }
    /// The model faces +Z. Its mouth is at the position used by the line solver; the tail wiggles, not the mouth.
    #[allow(clippy::too_many_arguments)]
    fn draw_swimming(&self,species:usize,kg:f32,beat:f32,velocity:Vec3,stamina:f32,surge:f32,shake:f32,bank:f32,hook:Vec3,tip:Vec3,eye:Vec3,alpha:f32,label:&'static str,draws:&mut Vec<DynamicModelSurface>){
        let Some(f)=SPECIES.get(species)else{return};
        let horizontal=Vec3::new(velocity.x,0.0,velocity.z);
        let fallback=Vec3::new(hook.x-tip.x,0.0,hook.z-tip.z).normalize_or_zero();
        let forward=if horizontal.length_squared()>0.0025{horizontal.normalize_or_zero()}else if fallback.length_squared()>0.5{fallback}else{Vec3::Z};
        let yaw=forward.x.atan2(forward.z)+shake*0.38*(beat*0.58).sin();
        let basis=Mat3::from_quat(Quat::from_rotation_y(yaw)*Quat::from_rotation_x((-velocity.y*0.30).clamp(-1.0,1.0))*
            Quat::from_rotation_z(bank+0.85*(1.0-stamina*3.0).max(0.0)+shake*0.23*beat.sin()));
        // The authored loop swims; a struggle bends the body further.
        let amp=0.082*surge+0.078*shake;
        let body=Body{length:species_length(f,kg),at:hook,basis,by_mouth:true,swim:beat*SWIM,alpha};
        self.draw_fish(species,body,eye,label,draws,|tail|{
            let phase=beat-tail*5.0;
            [phase.sin()*amp*tail*tail,phase.cos()*0.045*tail*surge]
        });
    }
    /// A fish near a lure, ours or another player's. Not drawn at zero alpha.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_visitor(&self,species:usize,kg:f32,position:Vec3,velocity:Vec3,alpha:f32,beat:f32,tip:Vec3,eye:Vec3,draws:&mut Vec<DynamicModelSurface>){
        self.draw_swimming(species,kg,beat,velocity,0.65,0.0,0.0,0.18,position,tip,eye,alpha,"Fishing approach",draws);
    }
    /// `swim` is in seconds; a fish out of the water keeps still apart from `flap`.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_trophy(&self,species:usize,kg:f32,position:Vec3,basis:Mat3,hanging:bool,flap:f32,swim:f32,alpha:f32,eye:Vec3,draws:&mut Vec<DynamicModelSurface>){
        let Some(f)=SPECIES.get(species)else{return};
        let length=species_length(f,kg);
        // Preserve species/relative size but prevent the largest offshore fish
        // from dragging through the floor when carried on a humanoid back.
        let length=if hanging{length.min(1.05)}else{length};
        let body=Body{length,at:position,basis,by_mouth:hanging,swim,alpha};
        self.draw_fish(species,body,eye,if hanging{"Slung fish"}else{"Released fish"},draws,|tail|[flap*tail*tail,0.0]);
    }
}
