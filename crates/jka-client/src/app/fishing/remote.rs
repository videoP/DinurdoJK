//! Receiver-side approximation of a cast. No remote gameplay authority, no
//! new packets. Only an accepted stock taunt plus an existing emote codeword.
use super::*;
use crate::{emote_net::RemoteEmoteStart,emote_net_codec};
use jka_protocol::server::Snapshot;

const CAST_LIFETIME_MS:i32=10_000;
#[derive(Clone,Copy)]
struct Cast {
    start:i32, power:f32, flags:i32, direction:Vec3,
    bobber:Option<Vec3>, velocity:Vec3, last_time:i32, landed:bool,
}
#[derive(Default)]
pub(in crate::app) struct RemoteFishing {
    enabled:bool,
    casts:[Option<Cast>;32],
    meshes:Option<visuals::Meshes>,
    draws:Vec<DynamicModelSurface>,
}
impl RemoteFishing {
    pub(in crate::app) fn clear_casts(&mut self){self.casts=[None;32];self.draws.clear();}
    pub(in crate::app) fn mask(&self)->u32{
        if !self.enabled||self.meshes.is_none(){return 0}
        self.casts.iter().enumerate().fold(0,|m,(i,c)|m|if c.is_some(){1u32<<i}else{0})
    }
    pub(in crate::app) fn draws(&self)->&[DynamicModelSurface]{&self.draws}
    pub(super) fn trophy_meshes(&self)->Option<&visuals::Meshes>{self.meshes.as_ref()}
    pub(in crate::app) fn receives_trophies(&self)->bool{self.enabled&&self.meshes.is_some()}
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
            let Some(power)=emote_net_codec::fishing_cast_power(start.emote_id)else{continue};
            let Some(e)=s.entities.iter().find(|e|e.number as usize==start.client_num&&e.field_i32("eType")==Some(1)&&e.field_i32("weapon")==Some(3)&&e.field_i32("saberHolstered")==Some(2))else{continue};
            let flags=e.field_i32("eFlags").unwrap_or(0);if flags&((1<<1)|(1<<9)|(1<<10))!=0{continue}
            let yaw=e.field_f32("apos.trBase[1]").unwrap_or(0.0).to_radians();
            let pitch=-e.field_f32("apos.trBase[0]").unwrap_or(0.0).to_radians();
            let direction=Vec3::new(yaw.cos()*pitch.cos(),pitch.sin(),-yaw.sin()*pitch.cos()).normalize_or_zero();
            *slot=Some(Cast{start:start.server_time,power,flags,direction,bobber:None,velocity:Vec3::ZERO,last_time:start.server_time,landed:false});
        }
    }
}
impl App {
    fn fishing_network_policy(&self)->bool {
        self.live_connected()&&!self.live_input.is_jk2()&&!self.nwh_visibility_restricted()
            &&self.server_restrictions()==super::super::restrictions::ServerRestrictions::default()
            &&self.game_session.as_ref().is_some_and(|s|s.live&&s.phase==SessionPhase::Playing&&s.client_game.gametype()==0)
    }
    pub(in crate::app) fn fishing_network_allowed(&self)->bool{self.remote_fishing.enabled&&self.fishing_network_policy()}
    pub(in crate::app) fn enable_fishing_network(&mut self){
        if !self.fishing_network_policy(){self.push_console_line("Fishing online is limited to unrestricted JKA FFA; join a server that permits it first");return}
        match visuals::Meshes::load(&self.base,self.game.as_deref(),self.video.allow_asset_overrides){
            Ok(meshes)=>{self.remote_fishing.meshes=Some(meshes);self.remote_fishing.enabled=true;self.push_console_line("Fishing online enabled for this connection. Equip your saber, then use fishing; the server holsters it before the cast.");}
            Err(e)=>self.push_console_line(format!("Fishing assets unavailable: {e}")),
        }
    }
    pub(in crate::app) fn disable_fishing_network(&mut self){
        if self.net.is_some(){self.stop_fishing();self.clear_fishing_trophies();self.fishing.reset_trophies();}
        self.remote_fishing=Default::default();
    }
    pub(in crate::app) fn tick_remote_fishing(&mut self){
        if !self.remote_fishing.enabled{return}
        if !self.fishing_network_allowed(){self.remote_fishing.clear_casts();return}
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
            let idle=pose(State::Floating);let wind=pose(State::Windup);
            let elev=if age<0.35{lerp(wind.elev,pose(State::Flick).elev,(age/0.35).clamp(0.0,1.0))}else{lerp(pose(State::Flick).elev,idle.elev,((age-0.35)/0.4).clamp(0.0,1.0))};
            let motion=RodMotion{state:State::Flying,elev,side:idle.side,hand_offset:idle.hand,bend:0.02,load:0.15,bend_dir:-Vec3::Z,crank:0.0,bobber:Vec3::ZERO,line_out:0.0,dip:0.0,t:age};
            let (origin,basis)=motion.transform(aim,Some(hand),meshes.rod.grip);
            let (tip,_)=rod::bend(meshes.rod.tip,Vec3::Y,motion.bend,motion.load,motion.bend_dir);
            let frame=RodFrame{motion,origin,basis,tip:origin+basis*tip};
            meshes.rod.draw(&frame,false,&mut remote.draws);
            if age<0.30{continue}
            if cast.bobber.is_none(){
                cast.bobber=Some(frame.tip);let f=cast.direction;
                cast.velocity=(horizontal(f)+Vec3::Y*(f.y.max(-0.2)+0.35)).normalize_or_zero()*(7.0+13.0*cast.power);
                cast.last_time=time;
            }
            // Collision is cosmetic only. Never claim the other client caught a fish.
            let mut elapsed=(time.saturating_sub(cast.last_time).max(0) as f32*0.001).min(0.12);cast.last_time=time;
            while elapsed>0.00001&&!cast.landed {
                let dt=elapsed.min(STEP);elapsed-=dt;
                let p=cast.bobber.unwrap();cast.velocity.y-=9.81*dt;cast.velocity*=(-dt*0.25).exp();
                let next=p+cast.velocity*dt;
                match water_map.cast_contact(world,p,next){
                    water::Contact::Clear=>cast.bobber=Some(next),
                    water::Contact::Water(mut p,w)=>{p.y=w.height;cast.bobber=Some(p);cast.landed=true;},
                    water::Contact::Ground(p)=>{cast.bobber=Some(p);cast.landed=true;},
                }
            }
            if let Some(p)=cast.bobber{meshes.draw_remote_line(self.camera.position/U,frame.tip,p,&mut remote.draws);}
        }
    }
}
