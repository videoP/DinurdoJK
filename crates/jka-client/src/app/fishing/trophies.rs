//! Session-only catches. No persistent inventory and no server entities.
use super::*;
use crate::profile_wire::{self, FishSling};

const MAX_DROPS:usize=8;
const DROP_LIFE:f32=8.0;
/// Seconds a dead one is seen sinking, and in which it rolls over.
const LIMP_LIFE:f32=7.0;
const LIMP_ROLL:f32=2.5;

pub(super) struct DropFish {
    pub(super) species:usize, pub(super) kg:f32, pub(super) position:Vec3, velocity:Vec3, pub(super) yaw:f32,
    age:f32, grounded:bool, wet:bool, next_hop:f32,
    limp:Option<Limp>,
    pub(super) loose:Option<Loose>,
}
/// Landed and hopping back to the water, until someone punches it dead (`grab.rs`).
pub(super) struct Loose{water:Vec3,energy:f32}
/// Below this it lies still.
const TIRED:f32=0.2;
/// Dead: neither swims nor hops. It rolls over from how it was let go, still in the pose it died in.
struct Limp{from:Quat,swim:f32,since:f32}
/// Water a fish at `from` can go back to: first `near`, where it came out, then all around, closest first.
pub(super) fn waters(world:&mut impl TraceWorld,map:&water::WaterMap<'_>,from:Vec3,near:Option<Vec3>,ahead:Vec3)->Vec<Vec3>{
    let ahead=horizontal(near.map_or(ahead,|n|n-from)).try_normalize().or_else(||horizontal(ahead).try_normalize()).unwrap_or(Vec3::X);
    let mut spots=Vec::with_capacity(50);
    // A little beyond the edge it was pulled out at, if possible.
    if let Some(near)=near{spots.extend([near+ahead*1.5,near]);}
    for reach in [2.5,4.5,7.5,12.0]{
        for turn in [0.0,1.0,-1.0,2.0,-2.0,3.0,-3.0,4.0,-4.0,5.0,-5.0,6.0_f32]{
            spots.push(from+Quat::from_rotation_y(turn*std::f32::consts::FRAC_PI_6)*ahead*reach);
        }
    }
    spots.retain_mut(|p|{
        p.y=from.y;
        let water::ReleaseContact::Water(at)=map.release_contact(world,*p,*p-Vec3::Y*40.0)else{return false};
        *p=at;true
    });
    spots
}
/// The throw that takes a fish from `from` into the water. None if it cannot get there.
pub(super) fn toss(world:&mut impl TraceWorld,map:&water::WaterMap<'_>,from:Vec3,near:Option<Vec3>,ahead:Vec3)->Option<Vec3>{
    waters(world,map,from,near,ahead).into_iter().take(6).find_map(|to|{
        // The flattest arc that clears what is in the way.
        [1.0,1.35,1.8].into_iter().find_map(|high|{
            let across=horizontal(to-from);
            let up=(2.5+0.25*across.length())*high;
            let time=(up+(up*up+2.0*9.81*(from.y-to.y).max(0.0)).sqrt())/9.81;
            let velocity=across/time+Vec3::Y*up;
            clear_flight(world,map,from,velocity).then_some(velocity)
        })
    })
}
/// Whether a fish thrown like this meets water before anything else.
fn clear_flight(world:&mut impl TraceWorld,map:&water::WaterMap<'_>,from:Vec3,velocity:Vec3)->bool{
    const DT:f32=0.05;
    let (mut p,mut v)=(from-Vec3::Y*0.08,velocity);
    for _ in 0..80{
        let next=p+v*DT-Vec3::Y*(4.905*DT*DT);
        match map.release_contact(world,p,next){
            water::ReleaseContact::Clear=>p=next,
            water::ReleaseContact::Water(_)=>return true,
            water::ReleaseContact::Ground(..)=>return false,
        }
        v.y-=9.81*DT;
    }
    false
}
#[derive(Default)]
pub(super) struct Trophies {
    pub(super) request:u64,
    sling:FishSling,
    pub(super) drops:Vec<DropFish>,
    last:Option<Instant>,acc:f32,
    draws:Vec<DynamicModelSurface>,
}
impl Trophies {
    pub(super) fn has_local(&self)->bool{self.sling.iter().any(|&w|w!=0)||!self.drops.is_empty()}
}
impl Fishing {
    pub(in crate::app) fn sling(&self)->FishSling{self.trophies.sling}
    pub(in crate::app) fn trophy_draws(&self)->&[DynamicModelSurface]{&self.trophies.draws}
    pub(in crate::app) fn reset_trophies(&mut self){self.trophies=Default::default();if !self.active(){self.mesh=None;}}
    /// Tosses the landed fish back into the water.
    pub(super) fn throw_back(&mut self,world:&mut impl TraceWorld,map:&water::WaterMap<'_>,eye:Vec3,fwd:Vec3){
        let from=self.in_hand(world,eye);
        let toss=toss(world,map,from,Some(self.land_from),fwd);
        // No water within a throw: it falls towards where it came from.
        self.release_catch(from,toss.unwrap_or_else(||horizontal(self.land_from-from).clamp_length_max(2.4)*1.6+Vec3::Y*1.3));
        self.sounds.push(Sound::Cast);
    }
    pub(super) fn release_catch(&mut self,from:Vec3,velocity:Vec3){
        let Some((species,kg))=self.catch.take()else{return};
        self.spawn_drop(species,kg,from);
        if let Some(drop)=self.trophies.drops.last_mut(){drop.velocity=velocity;}
        self.set(State::Idle);self.say("Fish thrown back");
    }
    pub(super) fn escape_fish(&mut self,species:usize,kg:f32,position:Vec3,velocity:Vec3){
        let away=horizontal(position-self.tip).normalize_or_zero();
        let direction=(away+horizontal(velocity)*0.4).normalize_or_zero();
        if self.trophies.drops.len()>=MAX_DROPS{self.trophies.drops.remove(0);}
        self.trophies.drops.push(DropFish{species,kg,position,velocity:direction*1.65-Vec3::Y*0.55,
            yaw:direction.x.atan2(direction.z),age:DROP_LIFE-0.8,grounded:false,wet:true,next_hop:0.0,limp:None,loose:None});
    }
    fn spawn_drop(&mut self,species:usize,kg:f32,position:Vec3){
        if self.trophies.drops.len()>=MAX_DROPS{self.trophies.drops.remove(0);}
        let yaw=self.rng.next()*std::f32::consts::TAU;
        self.trophies.drops.push(DropFish{species,kg,position,velocity:Vec3::new(yaw.cos()*0.35,0.1,yaw.sin()*0.35),yaw,age:0.0,grounded:false,wet:false,next_hop:0.0,limp:None,loose:None});
    }
    /// Swings a fish from `from` onto the ground at `spot`. It wants back to `water`.
    pub(super) fn drop_loose(&mut self,species:usize,kg:f32,from:Vec3,spot:Vec3,water:Vec3){
        const FLIGHT:f32=0.5;
        self.spawn_drop(species,kg,from);
        if let Some(drop)=self.trophies.drops.last_mut(){
            drop.velocity=(spot+Vec3::Y*0.1-from)/FLIGHT+Vec3::Y*0.5*9.81*FLIGHT;
            drop.loose=Some(Loose{water,energy:1.0});
        }
    }
    /// Nobody is after it any more: an ordinary dropped fish.
    pub(super) fn stop_chasing(&mut self){
        for drop in &mut self.trophies.drops{if drop.loose.take().is_some(){drop.age=drop.age.min(1.0);drop.next_hop=drop.next_hop.min(1.2);}}
    }
    pub(super) fn drop_limp(&mut self,species:usize,kg:f32,position:Vec3,basis:Mat3,swim:f32,velocity:Vec3,wet:bool){
        if self.trophies.drops.len()>=MAX_DROPS{self.trophies.drops.remove(0);}
        let yaw=basis.z_axis.x.atan2(basis.z_axis.z);
        let velocity=if wet{velocity*0.2-Vec3::Y*0.3}else{velocity};
        self.trophies.drops.push(DropFish{species,kg,position,velocity,yaw,age:if wet{DROP_LIFE-LIMP_LIFE}else{0.0},grounded:false,wet,next_hop:0.0,
            limp:Some(Limp{from:Quat::from_mat3(&basis).normalize(),swim,since:0.0}),loose:None});
    }
    fn drop_sling_slot(&mut self,index:usize,expected:u16,position:Vec3)->bool{
        let Some(&word)=self.trophies.sling.get(index)else{return false};
        if word!=expected{return false}
        let Some((species,q))=profile_wire::unpack_fish(word)else{return false};
        let Some(spec)=SPECIES.get(species)else{return false};
        let kg=lerp(spec.kg[0],spec.kg[1],q);
        self.trophies.sling[index]=0;
        self.spawn_drop(species,kg,position);
        true
    }
    /// False when every place on the back is taken.
    pub(super) fn sling_fish(&mut self,species:usize,kg:f32)->bool{
        let Some(slot)=self.trophies.sling.iter_mut().find(|w|**w==0)else{return false};
        let range=SPECIES[species].kg;
        *slot=profile_wire::pack_fish(species,(kg-range[0])/(range[1]-range[0]));
        true
    }
    pub(super) fn sling_catch(&mut self){
        let Some((species,kg))=self.catch else{return};
        if !self.sling_fish(species,kg){self.say("Fish sling full - open Fish Inventory");return}
        self.catch=None;self.set(State::Idle);self.say("Fish slung on back");
        self.sounds.push(Sound::Bail);
    }
}
impl DropFish {
    /// Thrown from `from`; nobody is after it any more.
    pub(super) fn launch(&mut self,from:Vec3,velocity:Vec3){
        self.position=from;self.velocity=velocity;self.loose=None;self.age=0.4;self.grounded=false;
    }
    /// A direct punch: it bounces off the ground, much weaker.
    pub(super) fn knock(&mut self,away:Vec3){
        if let Some(loose)=&mut self.loose{loose.energy=(loose.energy-0.25).max(0.0);}
        self.velocity=away.normalize_or_zero()*0.5+Vec3::Y*1.5;self.grounded=false;
    }
    /// A punch grazed it: it jumps away, a little weaker.
    pub(super) fn startle(&mut self,away:Vec3){
        if let Some(loose)=&mut self.loose{loose.energy=(loose.energy-0.12).max(0.0);}
        self.velocity=away.normalize_or_zero()*1.1+Vec3::Y*1.8;self.grounded=false;
    }
    /// How hard it still thrashes on the ground.
    fn vigour(&self)->f32{self.loose.as_ref().map_or((1.0-self.age/5.0).clamp(0.0,1.0),|l|l.energy)}
    fn tick(&mut self,world:&mut impl TraceWorld,map:&water::WaterMap<'_>,dt:f32)->bool{
        self.age+=dt;
        if let Some(limp)=&mut self.limp{limp.since+=dt;}
        if self.loose.is_none()&&self.age>=DROP_LIFE{return false}
        if self.wet {
            let next=self.position+self.velocity*dt;
            let hit=trace(world,self.position,next,SOLID|BAD_LIQUID);
            if hit.fraction<1.0 || hit.start_solid!=0 {self.velocity=Vec3::ZERO;return self.limp.is_some()}
            self.position=next;return true
        }
        let length=fish_length_cm(self.species,self.kg)*0.01;
        let radius=(length*0.12).clamp(0.025,0.16);
        if let Some(loose)=self.loose.as_mut().filter(|l|self.grounded&&self.age>=self.next_hop&&l.energy>TIRED) {
            let to=horizontal(loose.water-self.position).normalize_or(Vec3::X);
            let direction=Quat::from_rotation_y(1.1*(self.age*7.1).sin())*to;
            let strength=0.7+0.3*loose.energy;
            self.yaw=direction.x.atan2(direction.z);
            self.velocity=(direction*1.35+Vec3::Y*1.9)*strength;
            loose.energy-=0.06;self.grounded=false;
        }else if self.grounded && self.limp.is_none() && self.loose.is_none() && self.age>=self.next_hop && self.age<4.5 {
            let strength=(1.0-self.age/5.0).max(0.0);
            self.yaw+=0.8*(self.age*7.1).sin();
            self.velocity=Vec3::new(self.yaw.cos()*0.7,1.25,self.yaw.sin()*0.7)*strength;
            self.grounded=false;self.next_hop=self.age+0.55;
        }
        if self.grounded{return true}
        self.velocity.y-=9.81*dt;
        let next=self.position+self.velocity*dt;
        // Sweep the bottom of the body, with the same promoted water detection
        // as fishing but without expensive habitat/depth queries or cast logs.
        let a=self.position-Vec3::Y*radius;let b=next-Vec3::Y*radius;
        match map.release_contact(world,a,b){
            water::ReleaseContact::Clear=>self.position=next,
            water::ReleaseContact::Ground(p,normal)=>{
                self.position=p+Vec3::Y*radius+normal*0.012;
                if normal.y>0.45 {self.velocity=Vec3::ZERO;self.grounded=true;
                    // Stunned by the first fall: time to find it.
                    self.next_hop=self.age+match &self.loose{Some(l) if l.energy>=1.0=>0.9,Some(_)=>0.3+0.5*(self.age*3.7).sin().abs(),None=>0.22};}
                else {self.velocity=(self.velocity-normal*self.velocity.dot(normal).min(0.0))*0.35;}
            },
            water::ReleaseContact::Water(p)=>{
                // Local release only: swim a short distance and fade rather
                // than injecting into the independent fish schools.
                self.wet=true;self.position=p;self.loose=None;
                if self.limp.is_some(){self.velocity=-Vec3::Y*0.3;self.age=self.age.max(DROP_LIFE-4.0);return true}
                self.yaw=self.velocity.x.atan2(self.velocity.z);
                self.velocity=Vec3::new(self.yaw.sin()*1.15,-0.5,self.yaw.cos()*1.15);
                self.age=self.age.max(DROP_LIFE-0.8);
            },
        }
        true
    }
    fn draw(&self,mesh:&visuals::Meshes,eye:Vec3,draws:&mut Vec<DynamicModelSurface>){
        let alpha=if self.loose.is_some(){1.0}else{((DROP_LIFE-self.age)/0.8).clamp(0.0,1.0)};
        if let Some(limp)=&self.limp{
            let k=(limp.since/LIMP_ROLL).min(1.0);
            let over=Quat::from_rotation_y(self.yaw)*Quat::from_rotation_z(2.4);
            let basis=Mat3::from_quat(limp.from.slerp(over,k*k*(3.0-2.0*k)));
            mesh.draw_trophy(self.species,self.kg,self.position,basis,false,0.0,limp.swim,alpha,eye,draws);
            return
        }
        let roll=if self.wet{0.0}else{std::f32::consts::FRAC_PI_2+0.6*(self.age*15.0).sin()*self.vigour()};
        let q=Quat::from_rotation_y(self.yaw)*Quat::from_rotation_z(roll);
        // The mesh leaves the hook head-up, then tumbles onto its side.
        let fall=(self.age/0.4).clamp(0.0,1.0);
        let basis=Mat3::from_quat((Quat::from_rotation_y(self.yaw)*Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)).slerp(q,fall));
        let flap=if self.wet{(self.age*18.0).sin()*0.09}else{(self.age*15.0).sin()*0.13*self.vigour()};
        mesh.draw_trophy(self.species,self.kg,self.position,basis,false,flap,if self.wet{self.age*2.5}else{0.0},alpha,eye,draws);
    }
}
impl App {
    pub(super) fn fish_inventory_valid(&self)->bool{
        let local=self.net.is_none()&&self.local_server.is_some()&&self.game_session.as_ref().is_some_and(|s|s.local&&s.phase==SessionPhase::Playing);
        (local||self.fishing_network_allowed()) && !self.front_end && self.loading.is_none()
            && self.current_player_state().is_some_and(|p|{
                let policy=super::super::PlayerViewPolicyState::from_player_state(p);
                policy.health>0&&policy.pm_type==0&&policy.team!=3
            }) && (!self.fishing.trophies.has_local()||self.fishing.trophies.request==self.latest_request_id)
    }
    pub(in crate::app) fn toggle_fish_inventory(&mut self){
        if self.overlay==OverlayMode::FishInventory{self.set_overlay(OverlayMode::None);return;}
        if !matches!(self.overlay,OverlayMode::None|OverlayMode::Console)||!self.fish_inventory_valid()||self.video.skip_ui||self.video_confirmation.is_some(){return;}
        // Do not offer a pause exploit during a fight, bite, or cast.
        if self.spearfishing.line_out(){self.push_console_line("Reel the spear in before opening Fish Inventory");return}
        if !matches!(self.fishing.state,State::Stowed|State::Idle|State::Landing){
            self.fishing.say(if self.fishing.grabbing(){"Finish off the fish first"}else{"Finish retrieving the line before opening Fish Inventory"});
            self.publish_transient_ui();return;
        }
        // set_overlay releases held controls through their original bindings,
        // including a reel held continuously through the landing.
        self.set_overlay(OverlayMode::FishInventory);
    }
    pub(super) fn drop_carried_fish(&mut self,i:usize,word:u16){
            // The player centre is a collision-safe fallback even in first
            // person, when the rendered back attachment may not be available.
            let location=self.current_player_state().and_then(|p|Some((p.field_i32("clientNum")? as u16,
                Vec3::from_array(scene::render_position([p.field_f32("origin[0]")?,p.field_f32("origin[1]")?,p.field_f32("origin[2]")?]))/U)));
            if let Some((client,origin))=location{
                let position=self.game_session.as_ref().and_then(|s|s.player_presenter.fish_sling_anchors().get(&client))
                    .map(|anchor|Vec3::from_array(anchor.point)/U).filter(|p|p.is_finite()&&p.distance(origin)<1.5).unwrap_or(origin+Vec3::Y*0.25);
                if self.fishing.drop_sling_slot(i,word,position){self.request_userinfo_send();self.publish_transient_ui();}
            }
    }
    /// `fishing test n`: the nth fish of the table on the hook, without a cast. It does not count as a record.
    pub(in crate::app) fn test_catch(&mut self,number:usize){
        if !self.fishing.active(){self.toggle_fishing();}
        let f=&mut self.fishing;
        if !matches!(f.state,State::Idle|State::Landing){return}
        let species=number.clamp(1,SPECIES.len())-1;let [a,b]=SPECIES[species].kg;
        f.catch=Some((species,(a+b)*0.5));f.forced_catch=true;f.new_best=false;f.land_from=f.tip;
        f.set(State::Landing);
        let mut shot_rng=f.rng;
        f.chase_camera.begin_landing(&mut shot_rng,f.view_yaw_deg,fish_length_cm(species,(a+b)*0.5));
        self.push_console_line(SPECIES[species].name);
        self.publish_transient_ui();
    }
    pub(in crate::app) fn fishing_catch_command(&mut self,sling:bool){
        if self.spearfishing.catch().is_some(){self.settle_speared_fish(sling);return}
        if self.fishing.state!=State::Landing || self.fishing.t<0.8{return}
        if sling{self.fishing.request_unhook();}else{self.fishing.settle=Some(false);}
        self.publish_transient_ui();
    }
    /// The throw that takes a fish from `from` into water, metres. None if there is none in reach.
    pub(in crate::app) fn toss_velocity(&mut self,from:Vec3)->Option<Vec3>{
        let world=self.map_collision.as_mut()?;
        let footprints=self.prepared_map_cache.as_ref().and_then(|c|c.map.coastal_bathymetry.as_deref()).map_or(&[][..],|j|j.water_footprints());
        let map=water::WaterMap{sheets:self.map_mark_surfaces.as_deref(),oceans:&self.authored_oceans,footprints,promoted:&self.promoted_oceans};
        toss(world,&map,from,None,self.camera.forward())
    }
    pub(in crate::app) fn clear_fishing_trophies(&mut self){
        let had_sling=self.fishing.sling().iter().any(|&w|w!=0);
        // Clear only the carry, not the independent fish already released.
        self.fishing.trophies.sling=Default::default();
        self.fishing.trophies.draws.clear();
        if had_sling{self.request_userinfo_send();}
        self.publish_transient_ui();
    }
    pub(in crate::app) fn tick_fishing_trophies(&mut self,now:Instant){
        if self.overlay==OverlayMode::FishInventory && !self.fish_inventory_valid(){
            self.set_overlay(OverlayMode::None);
        }
        let online=self.fishing_network_allowed();
        let local=self.net.is_none()&&self.local_server.is_some()&&self.game_session.as_ref().is_some_and(|s|s.local&&s.phase==SessionPhase::Playing);
        let valid_player=!self.fishing.trophies.has_local()||self.current_player_state().is_none_or(|p|{
            let policy=super::super::PlayerViewPolicyState::from_player_state(p);
            policy.health>0&&policy.pm_type==0&&policy.team!=3
        });
        // Stowing, switching weapons or opening a menu must not erase the catch.
        // Invalidation is map/session/death/policy based, not rod eligibility.
        if self.fishing.trophies.has_local() && (self.fishing.trophies.request!=self.latest_request_id||!(local||online)||!valid_player){
            let had_sling=self.fishing.sling().iter().any(|&w|w!=0);
            self.fishing.reset_trophies();
            if had_sling{self.request_userinfo_send();}
        }
        if let Some(splash)=self.fishing.spray.take_splash() {
            if (local||online) && !self.front_end && self.loading.is_none() {
                self.play_water_splashes(&[splash]);
            }
        }
        let f=&mut self.fishing;
        f.trophies.draws.clear();
        if !(local||online)||self.front_end||self.loading.is_some(){return}
        // Online, the remote receiver owns the meshes for other players.
        if !f.trophies.has_local() && !online && !f.spray.active(){f.trophies.last=None;return}
        let mut released:Option<f32>=None;let mut hops=Vec::new();
        let elapsed=f.trophies.last.replace(now).map_or(0.0,|last|now.saturating_duration_since(last).as_secs_f32());
        if !f.trophies.drops.is_empty(){
            if let Some(world)=self.map_collision.as_mut(){
                let footprints=self.prepared_map_cache.as_ref().and_then(|c|c.map.coastal_bathymetry.as_deref()).map_or(&[][..],|j|j.water_footprints());
                let map=water::WaterMap{sheets:self.map_mark_surfaces.as_deref(),oceans:&self.authored_oceans,footprints,promoted:&self.promoted_oceans};
                f.trophies.acc=(f.trophies.acc+elapsed).min(0.1);
                while f.trophies.acc>=STEP {
                    let spray=&mut f.spray;
                    f.trophies.drops.retain_mut(|d|{
                        let (wet,grounded)=(d.wet,d.grounded);
                        let keep=d.tick(world,&map,STEP);
                        if !wet && d.wet {
                            let strength=fish_splash(d.species,d.kg,0.8);
                            spray.emit(d.position,strength,d.velocity,Vec3::Y);
                            released=Some(released.map_or(strength,|r|r.max(strength)));
                        }
                        if grounded&&!d.grounded&&d.loose.is_some(){hops.push(d.position);}
                        keep
                    });f.trophies.acc-=STEP;
                }
            }else{f.trophies.drops.clear();}
        }else{f.trophies.acc=0.0;}
        if let Some(session)=self.game_session.as_mut(){
            if let Some(strength)=released {if let Some(sound)=session.sound_presenter.as_mut(){sound.play_local_effect(splash_sound(strength).clips());}}
            if let Some(sound)=session.sound_presenter.as_mut(){
                for at in hops{
                    let clips=Sound::Flop.clips();
                    sound.play_fx_sound(clips[at.x.to_bits() as usize%clips.len()],scene::jka_position((at*U).to_array()),jka_movement::ENTITY_WORLD as u16,0);
                }
            }
            if f.spray.active(){
                let wakes=jka_river::river_ninja::wake_enabled().then_some((&mut session.water_impacts.ripples,session.cgame_time));
                f.spray.draw(elapsed,self.camera.position/U,&mut f.trophies.draws,wakes);
            }
        }
        if let Some(mesh)=f.mesh.as_ref(){
            for drop in &f.trophies.drops{drop.draw(mesh,self.camera.position/U,&mut f.trophies.draws);}
        }
        let Some(session)=self.game_session.as_ref()else{return};
        let Some(mesh)=f.mesh.as_ref().or_else(||self.remote_fishing.trophy_meshes())else{return};
        for (&owner,anchor) in session.player_presenter.fish_sling_anchors(){
            let normal=Vec3::from_array(anchor.forward);
            let forward=horizontal(normal).normalize_or_zero();
            if forward.length_squared()<0.5{continue}
            let right=forward.cross(Vec3::Y);
            let up=right.cross(normal).normalize_or_zero();
            let time=session.cgame_time as f32*0.001;
            let movement=(anchor.speed/250.0).clamp(0.0,1.0);
            let packed=anchor.slots.map(|word|{
                let (species,q)=profile_wire::unpack_fish(word)?;
                let range=SPECIES.get(species)?.kg;
                let kg=lerp(range[0],range[1],q);
                let length=(fish_length_cm(species,kg)*0.01).min(1.05);
                Some((species,kg,(0.055+length*0.13).clamp(0.09,0.185)))
            });
            let mut x=-0.5*packed.iter().flatten().map(|a|a.2).sum::<f32>();
            for (i,(species,kg,width)) in packed.into_iter().flatten().enumerate(){
                let offset=x+width*0.5;
                x+=width;
                let stagger=(i%2) as f32;
                let phase=time*7.5+owner as f32+i as f32*0.55;
                let sway=movement*phase.sin()*0.075;
                let p=Vec3::from_array(anchor.point)/U-normal*(0.06+width*0.48+stagger*0.04)
                    +right*offset+up*(0.045-stagger*0.085);
                let basis=Mat3::from_cols(right,forward,Vec3::Y)
                    *Mat3::from_rotation_x(-0.095-movement*(0.09+0.06*phase.cos()))
                    *Mat3::from_rotation_y(-offset*0.4+sway)
                    *Mat3::from_rotation_z(0.20+0.05*stagger);
                mesh.draw_trophy(species,kg,p,basis,true,sway*0.22,0.0,1.0,self.camera.position/U,&mut f.trophies.draws);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn drop_one_slot_preserves_others_and_allows_new_sling(){
        let mut f=Fishing::default();
        for species in 0..4 {f.catch=Some((species,SPECIES[species].kg[0]));f.set(State::Landing);f.sling_catch();}
        let before=f.sling();
        assert!(!f.drop_sling_slot(1,before[0],Vec3::ZERO));
        assert!(f.drop_sling_slot(1,before[1],Vec3::ZERO));
        assert_eq!(f.sling(),[before[0],0,before[2],before[3]]);
        assert_eq!(f.trophies.drops.len(),1);
        f.catch=Some((4,SPECIES[4].kg[0]));f.set(State::Landing);f.sling_catch();
        assert!(f.catch.is_none() && f.sling()[1]!=0);
        assert_eq!(f.sling()[0],before[0]);assert_eq!(f.sling()[2],before[2]);assert_eq!(f.sling()[3],before[3]);
    }
    #[test]
    fn four_fish_survive_stow_and_fifth_remains_on_hook(){
        let mut f=Fishing::default();
        assert_eq!(SPECIES.len(),profile_wire::FISH_WIRE_SPECIES as usize);
        for species in 0..4 {f.catch=Some((species,SPECIES[species].kg[0]));f.set(State::Landing);f.sling_catch();assert!(f.state==State::Idle);}
        f.catch=Some((4,0.5));f.set(State::Landing);f.sling_catch();
        assert!(f.catch.is_some());assert!(f.state==State::Landing);
        f.release_catch(Vec3::ZERO,Vec3::Y);assert_eq!(f.trophies.drops.len(),1);assert!(f.catch.is_none());
        f.stop();assert_eq!(f.sling().iter().filter(|&&w|w!=0).count(),4);assert_eq!(f.trophies.drops.len(),1);
        f.reset_trophies();assert!(!f.trophies.has_local());
    }
}
