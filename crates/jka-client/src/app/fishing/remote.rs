//! Receiver-side approximation of a cast. No remote gameplay authority, no
//! new packets. Only an accepted stock taunt plus an existing emote codeword.
use super::*;
use super::line_cast::{Aerial,forward_step,layout_target};
use crate::{emote_net::RemoteEmoteStart,emote_net_codec};
use jka_protocol::server::Snapshot;

// The stop ID ends a cast. This only bounds one whose stop was lost.
const CAST_LIFETIME_MS:i32=300_000;
#[derive(Clone,Copy)]
struct Cast {
    start:i32, power:f32, rod:RodKind, tackle:Tackle, aerial:Aerial, flags:i32, eye:Vec3, direction:Vec3,
    bobber:Option<Vec3>, velocity:Vec3, last_time:i32, landed:bool,
    /// Line length and (seabed, surface) heights once the tackle is in water.
    water:Option<(f32,f32,f32)>,
}
/// Local floating physics without reeling, payout or waves, which are not sent.
fn settle(rod:RodKind,tackle:Tackle,p:Vec3,tip:Vec3,(line,floor,surface):(f32,f32,f32),dt:f32)->Vec3{
    let mut next=p;
    if tackle==Tackle::SinkingLure{
        let ceiling=surface-0.06;let floor=floor.max(surface-rod.max_depth()).min(ceiling);
        next.y=(next.y-rod.sink_rate()*dt).clamp(floor,ceiling);
        let d=next-tip;let len=d.length();
        if len>line{next-=d.normalize_or_zero()*(len-line).min(3.0*dt);}
        next.y=next.y.clamp(floor,ceiling);
    }else{
        let d=horizontal(tip-next);let dy=tip.y-next.y;
        let reach=(line*line-dy*dy).max(0.0).sqrt();
        next+=d.normalize_or_zero()*(d.length()-reach).clamp(0.0,3.0*dt);
    }
    next
}
#[derive(Default)]
pub(in crate::app) struct RemoteFishing {
    meshes_tried:bool,
    casts:[Option<Cast>;32],
    /// Last [pitch,yaw] of each player that did not carry an emote ID. An ID
    /// bends the angles by up to 5.6 degrees, so a cast aims with these.
    aims:[Option<[f32;2]>;32],
    meshes:Option<visuals::Meshes>,
    draws:Vec<DynamicModelSurface>,
}
impl RemoteFishing {
    pub(in crate::app) fn clear_casts(&mut self){self.casts=[None;32];self.aims=[None;32];self.draws.clear();}
    pub(in crate::app) fn mask(&self)->u32{
        if self.meshes.is_none(){return 0}
        self.casts.iter().enumerate().fold(0,|m,(i,c)|m|if c.is_some(){1u32<<i}else{0})
    }
    pub(in crate::app) fn draws(&self)->&[DynamicModelSurface]{&self.draws}
    pub(super) fn trophy_meshes(&self)->Option<&visuals::Meshes>{self.meshes.as_ref()}
    pub(in crate::app) fn receives_trophies(&self)->bool{self.meshes.is_some()}
    pub(in crate::app) fn on_snapshot(&mut self,s:&Snapshot,starts:&[RemoteEmoteStart]){
        for (i,slot) in self.casts.iter_mut().enumerate(){
            if let Some(cast)=slot {
                let valid=s.entities.iter().find(|e|e.number as usize==i&&e.field_i32("eType")==Some(1)&&e.field_i32("clientNum")==Some(i as i32)).is_some_and(|e|{
                    let flags=e.field_i32("eFlags").unwrap_or(0);
                    flags&((1<<1)|(1<<9)|(1<<10))==0 && (flags^cast.flags)&(1<<3)==0 && e.field_i32("weapon")==Some(3) && e.field_i32("saberHolstered")==Some(2)
                });
                if !valid||s.server_time.saturating_sub(cast.start)>CAST_LIFETIME_MS{*slot=None;}
            }
        }
        for start in starts {
            if start.client_num>=32{continue}
            let slot=&mut self.casts[start.client_num];*slot=None;
            let Some((rod,lure,power))=emote_net_codec::fishing_cast(start.emote_id)else{continue};
            let Some(e)=s.entities.iter().find(|e|e.number as usize==start.client_num&&e.field_i32("eType")==Some(1)&&e.field_i32("weapon")==Some(3)&&e.field_i32("saberHolstered")==Some(2))else{continue};
            let flags=e.field_i32("eFlags").unwrap_or(0);if flags&((1<<1)|(1<<9)|(1<<10))!=0{continue}
            let field=|name|e.field_f32(name).unwrap_or(0.0);
            let [pitch,yaw]=self.aims[start.client_num].unwrap_or_else(||[field("apos.trBase[0]"),field("apos.trBase[1]")]);
            let (pitch,yaw)=(-pitch.to_radians(),yaw.to_radians());
            let eye=Vec3::from_array(scene::render_position([field("pos.trBase[0]"),field("pos.trBase[1]"),field("pos.trBase[2]")+36.0]))/U; // DEFAULT_VIEWHEIGHT
            let direction=Vec3::new(yaw.cos()*pitch.cos(),pitch.sin(),-yaw.sin()*pitch.cos()).normalize_or_zero();
            *slot=Some(Cast{start:start.server_time,power,rod:RodKind::from_wire(rod),tackle:Tackle::from_wire(lure),aerial:Aerial::default(),flags,eye,direction,bobber:None,velocity:Vec3::ZERO,last_time:start.server_time,landed:false,water:None});
        }
        // After the starts, so a cast sees the aim from the snapshot before it.
        let mut seen=0u32;
        for e in &s.entities {
            let i=usize::from(e.number);
            if i>=32||e.field_i32("eType")!=Some(1){continue}
            seen|=1<<i;
            let Some((pitch,yaw))=e.field_f32("apos.trBase[0]").zip(e.field_f32("apos.trBase[1]"))else{continue};
            if emote_net_codec::decode_snapshot_angles(yaw,pitch).is_none(){self.aims[i]=Some([pitch,yaw]);}
        }
        for (i,aim) in self.aims.iter_mut().enumerate(){if seen&(1<<i)==0{*aim=None;}}
    }
}
impl App {
    /// Connected to a remote server. Fishing needs no server permission.
    pub(in crate::app) fn fishing_network_allowed(&self)->bool {
        self.live_connected()&&self.game_session.as_ref().is_some_and(|s|s.live&&s.phase==SessionPhase::Playing)
    }
    pub(in crate::app) fn tick_remote_fishing(&mut self){
        if !self.fishing_network_allowed(){self.remote_fishing.clear_casts();return}
        if !self.remote_fishing.meshes_tried{
            // Without the assets other players' rods stay hidden; our own
            // cast reports the missing pk3.
            self.remote_fishing.meshes_tried=true;
            self.remote_fishing.meshes=visuals::Meshes::load(&self.base,self.game.as_deref(),self.video.allow_asset_overrides).ok();
        }
        let remote=&mut self.remote_fishing;remote.draws.clear();
        if remote.mask()==0{return}
        let (Some(session),Some(world),Some(meshes))=(self.game_session.as_ref(),self.map_collision.as_mut(),remote.meshes.as_ref())else{return};
        let footprints=self.prepared_map_cache.as_ref().and_then(|c|c.map.coastal_bathymetry.as_deref()).map_or(&[][..],|j|j.water_footprints());
        let water_map=water::WaterMap{sheets:self.map_mark_surfaces.as_deref(),oceans:&self.authored_oceans,footprints,promoted:&self.promoted_oceans};
        for (&client,&(grip,angles,time)) in session.player_presenter.remote_fishing_hands(){
            let Some(cast)=remote.casts.get_mut(client as usize).and_then(Option::as_mut)else{continue};
            let age=time.saturating_sub(cast.start).max(0) as f32*0.001;
            if age>CAST_LIFETIME_MS as f32*0.001{continue}
            let Some(hand)=RodHand::from_saber(grip)else{continue};
            let mut aim=self.camera;aim.yaw=angles[1].to_radians();aim.pitch=-angles[0].to_radians();
            let geometry=meshes.geometry(cast.rod);let pose=|s|cast.rod.pose(s);
            let idle=pose(State::Floating);let wind=pose(State::Windup);
            let elev=if age<0.35{lerp(wind.elev,pose(State::Flick).elev,(age/0.35).clamp(0.0,1.0))}else{lerp(pose(State::Flick).elev,idle.elev,((age-0.35)/0.4).clamp(0.0,1.0))};
            let motion=RodMotion{state:State::Flying,elev,side:idle.side,hand_offset:idle.hand,bend:0.02,load:0.15,bend_dir:-Vec3::Z,crank:0.0,bobber:Vec3::ZERO,line_out:0.0,dip:0.0,t:age};
            let (origin,basis)=motion.transform(aim,Some(hand),geometry.grip);
            let (tip,_)=geometry.bend(geometry.tip,Vec3::Y,motion.bend,motion.load,motion.bend_dir);
            let frame=RodFrame{motion,origin,basis,tip:origin+basis*tip};
            meshes.draw_rod(cast.rod,&frame,false,&mut remote.draws);
            if age<0.30{continue}
            if cast.bobber.is_none(){
                cast.bobber=Some(frame.tip);
                cast.velocity=launch_velocity(cast.eye,frame.tip,cast.direction,cast.power);
                if cast.rod.casts_line(){
                    let reach=cast.rod.reach(cast.power);
                    let target=layout_target(cast.eye,cast.direction,reach);
                    let behind=frame.tip-(target-frame.tip).normalize_or_zero()*reach*0.6;
                    cast.aerial.carry=reach*0.6;cast.aerial.cast(frame.tip,behind,target,reach);
                    cast.bobber=Some(behind);
                }
                cast.last_time=time;
            }
            // Collision is cosmetic only. Never claim the other client caught a fish.
            let mut elapsed=(time.saturating_sub(cast.last_time).max(0) as f32*0.001).min(0.12);cast.last_time=time;
            while elapsed>0.00001 {
                let dt=elapsed.min(STEP);elapsed-=dt;
                let p=cast.bobber.unwrap();
                if cast.landed {
                    let Some(water)=cast.water else{break};
                    cast.bobber=Some(settle(cast.rod,cast.tackle,p,frame.tip,water,dt));continue;
                }
                let next=if cast.rod.casts_line(){
                    let (next,down)=forward_step(&mut cast.aerial,frame.tip,p,dt);
                    if !down{cast.bobber=Some(next);continue}
                    next
                }else{cast.velocity.y-=9.81*dt;cast.velocity*=(-dt*0.25).exp();p+cast.velocity*dt};
                match water_map.cast_contact(world,p,next){
                    water::Contact::Clear=>{
                        cast.bobber=Some(next);
                        if horizontal(next-frame.tip).length()>22.0{cast.velocity.x*=0.5;cast.velocity.z*=0.5;}
                    },
                    water::Contact::Water(mut p,w)=>{
                        p.y=w.height;cast.bobber=Some(p);cast.landed=true;
                        let line=if cast.rod==RodKind::Tenkara{line_cast::TENKARA_LINE}else{frame.tip.distance(p)};
                        cast.water=Some((line.clamp(0.15,cast.rod.line_limit()),w.height-w.depth+0.04,w.height));
                    },
                    water::Contact::Ground(p)=>{cast.bobber=Some(p);cast.landed=true;},
                }
            }
            if let Some(p)=cast.bobber.filter(|_|cast.rod.casts_line()){
                let eye=self.camera.position/U;
                if cast.landed{meshes.draw_remote_cast_line(cast.rod,cast.tackle,eye,frame.tip,p,cast.water.map(|w|w.2),&mut remote.draws);}
                else{meshes.draw_aerial(cast.rod,cast.tackle,&cast.aerial,eye,frame.tip,p,&mut remote.draws);}
            }else if let Some(p)=cast.bobber{meshes.draw_remote_line(self.camera.position/U,frame.tip,p,cast.tackle,age,&mut remote.draws);}
        }
    }
}
