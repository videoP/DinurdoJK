//! The spear in the world, on its line: flight, impact, the fish on it and the way back. JKA units and axes, no drawing.
use super::model::{Pose,SPEAR_TAIL,SPEAR_TIP};
use crate::app::fishing::SpearedFish;
use glam::{Mat3,Quat,Vec3};
use jka_movement::{TraceQuery,TraceWorld};

const SOLID:i32=1|0x1000;
pub(super) const WATER:i32=4;
const SURF_SKY:i32=0x2000;
/// Speed of a spear as it leaves the gun, units per second (40 units are a metre).
const LAUNCH_SPEED:f32=800.0;
/// How fast it comes onto the line of sight, per second.
const CONVERGE:f32=30.0;
/// Speed a spear loses to water, per second, and how hard it sinks there.
const WATER_DRAG:f32=2.2;
const SINK:f32=70.0;
const GRAVITY:f32=800.0;
/// How deep the tip goes into what it hits.
const EMBED:f32=3.0;
/// All the line there is.
pub(super) const LINE:f32=800.0;
/// Units of line per second that reeling takes in.
const REEL:f32=230.0;
/// Below this speed the spear no longer pierces: the shot is over, some 7 m out under water, and the line can be reeled
/// in. So it can after this many seconds.
const SPENT:f32=200.0;
const SHOT_SECONDS:f32=0.8;
/// The spear is back once its tail is this near the muzzle.
const HOME:f32=20.0;
/// How far the tip sticks out of a fish.
const THROUGH:f32=7.0;
/// Seconds of its way that a spear shows the renderer, which looks for a fish there and answers some frames later.
const TRACK:f32=0.15;
/// Seconds an obstacle holds the spear up before it is pulled past.
const SNAG:f32=0.5;

#[derive(Clone,Copy)]
pub(super) struct Fish{
    pub(super) fish:SpearedFish,
    /// Its middle and axes in the spear.
    pub(super) seat:Pose,
    /// 1 when hit, 0 when it no longer fights.
    pub(super) energy:f32,pub(super) age:f32,pub(super) swim:f32,
    /// Whether it is out of the water, and seconds to the next drop of blood.
    pub(super) wet:bool,pub(super) bleed:f32,
    pub(super) best:bool,pub(super) forced:bool,
}
pub(super) enum Event{Wall(Vec3),Splash(Vec3),Loose(Vec3),Lost}
pub(super) struct Spear{
    pub(super) position:Vec3,pub(super) direction:Vec3,pub(super) velocity:Vec3,
    pub(super) age:f32,pub(super) stuck:bool,wet:bool,
    /// The shot is over: it hit something, ran out of speed or of line.
    pub(super) settled:bool,settled_age:f32,
    /// Line let out, and how fast it came in or went out during the last step.
    pub(super) line:f32,pub(super) rate:f32,
    /// Metres to the gun, for the display.
    pub(super) line_seen:f32,
    snag:f32,
    /// How far beside the line of sight it still flies.
    aside:Vec3,
    /// Where the tip was, with the age then.
    track:Vec<(f32,Vec3)>,
    pub(super) claim:u64,pub(super) fish:Option<Fish>,
}
/// Axes with JKA forward along `forward` and no roll.
pub(super) fn facing(forward:Vec3)->Mat3{
    let left=Vec3::Z.cross(forward).normalize_or(Vec3::Y);
    Mat3::from_cols(forward,left,forward.cross(left))
}
pub(super) fn wet(world:&mut impl TraceWorld,at:Vec3)->bool{world.point_contents(at.to_array(),jka_movement::ENTITY_NONE)&WATER!=0}
struct Hit{point:Vec3,normal:Vec3,sky:bool,inside:bool}
fn trace(world:&mut impl TraceWorld,start:Vec3,end:Vec3)->Option<Hit>{
    let hit=world.trace(TraceQuery{start:start.to_array(),end:end.to_array(),mins:[0.0;3],maxs:[0.0;3],pass_entity:jka_movement::ENTITY_NONE,mask:SOLID});
    // Some maps give liquid brushes solid bits.
    ((hit.fraction<1.0||hit.start_solid!=0)&&hit.contents&WATER==0).then(||Hit{point:Vec3::from_array(hit.end),normal:Vec3::from_array(hit.normal),
        sky:hit.surface_flags&SURF_SKY!=0,inside:hit.start_solid!=0})
}
impl Spear{
    /// Leaves `from` along `forward`, and comes onto the line of sight on its first metres: what is under the crosshair is
    /// hit at any distance, although the gun is held beside it.
    pub(super) fn launch(world:&mut impl TraceWorld,eye:Vec3,forward:Vec3,from:Vec3,claim:u64,events:&mut Vec<Event>)->Self{
        let direction=forward;
        let aside=from-eye-forward*(from-eye).dot(forward);
        let mut spear=Self{position:from,direction,velocity:direction*LAUNCH_SPEED,age:0.0,stuck:false,wet:wet(world,eye),settled:false,settled_age:0.0,
            line:LINE,rate:0.0,line_seen:0.0,snag:0.0,aside,track:vec![(0.0,eye)],claim,fish:None};
        // The gun may reach through a wall that the player stands against.
        if let Some(hit)=trace(world,eye,from+direction*SPEAR_TIP){spear.stick(hit.point,events);}
        spear
    }
    pub(super) fn tip(&self)->Vec3{self.position+self.direction*SPEAR_TIP}
    pub(super) fn tail(&self)->Vec3{self.position-self.direction*SPEAR_TAIL}
    pub(super) fn pose(&self)->Pose{Pose{basis:facing(self.direction),origin:self.position}}
    fn stick(&mut self,point:Vec3,events:&mut Vec<Event>){
        self.track.push((self.age,point));
        self.position=point+self.direction*(EMBED-SPEAR_TIP);self.velocity=Vec3::ZERO;self.stuck=true;self.settled=true;
        events.push(Event::Wall(point));
    }
    /// The stretch in which the shot may just have met a fish. None once the shot is long over.
    pub(super) fn strike(&self)->Option<(Vec3,Vec3)>{
        if self.fish.is_some()||self.settled_age>0.3{return None}
        Some((self.track.first()?.1,self.track.last()?.1))
    }
    /// The visible fish that the renderer took out of its school.
    pub(super) fn hit(&mut self,fish:SpearedFish,at:Vec3,velocity:Vec3){
        let along=(at-self.position).dot(self.direction);
        // The renderer answers a little late, and the spear has gone on meanwhile.
        self.position+=self.direction*(along-(SPEAR_TIP-THROUGH));
        let spear=self.pose();
        let turn=spear.basis.transpose();
        // Hit off centre, it stays so, but never beside the spear.
        let mut seat=turn*(at-self.position);
        let side=Vec3::new(0.0,seat.y,seat.z).clamp_length_max(fish.metres()*40.0*0.1);
        seat=Vec3::new(SPEAR_TIP-THROUGH,side.y,side.z);
        self.fish=Some(Fish{fish,seat:Pose{basis:turn*facing(velocity.normalize_or(self.direction)),origin:seat},energy:1.0,age:0.0,swim:0.0,
            wet:true,bleed:0.0,best:false,forced:false});
        self.velocity*=0.12;self.stuck=false;self.settled=true;
    }
    pub(super) fn fish_pose(&self)->Option<Pose>{
        let f=self.fish.as_ref()?;
        let mut pose=self.pose().then(f.seat);
        pose.basis*=Mat3::from_rotation_z(0.32*f.energy*(f.age*13.0).sin());
        Some(pose)
    }
    /// One step. True once the spear is back at `muzzle`.
    pub(super) fn step(&mut self,world:&mut impl TraceWorld,muzzle:Vec3,reel:bool,dt:f32,events:&mut Vec<Event>)->bool{
        self.age+=dt;
        if self.settled{self.settled_age+=dt;}
        // A teleport takes the player from the line.
        if self.tail().distance(muzzle)>LINE*1.6{events.push(Event::Lost);return true}
        let reel=reel&&self.settled;
        let from=self.tail().distance(muzzle);
        let pull=self.struggle(world,muzzle,reel,dt);
        if self.settled{
            let before=self.line.min(from.max(HOME));
            self.line=if reel{before-REEL*(1.0-0.72*pull)*dt}else if pull>0.0{(before+pull*70.0*dt).min(LINE)}else{self.line};
            self.rate=if reel||pull>0.0{(self.line-before)/dt.max(1e-4)}else{0.0};
        }
        if self.stuck{
            if reel||from>LINE{self.stuck=false;self.velocity=Vec3::ZERO;events.push(Event::Loose(self.tip()));}else{return false}
        }
        if self.settled{self.drift(world,dt);}else{self.fly(world,events,dt);}
        if self.stuck{return false}
        self.hold(world,muzzle,reel,dt);
        reel&&self.tail().distance(muzzle)<=HOME+2.0
    }
    fn fly(&mut self,world:&mut impl TraceWorld,events:&mut Vec<Event>,dt:f32){
        let tip=self.tip();
        self.enter(world,tip,events);
        if self.wet{self.velocity*=(-WATER_DRAG*dt).exp();}
        self.velocity.z-=(if self.wet{SINK}else{GRAVITY})*dt;
        self.direction=self.velocity.normalize_or(self.direction);
        let closer=self.aside*(1.0-(-CONVERGE*dt).exp());self.aside-=closer;
        let next=self.position+self.velocity*dt-closer;
        match trace(world,tip,next+self.direction*SPEAR_TIP){
            // Nothing to stick to: it falls back on its line.
            Some(hit) if hit.sky=>{self.velocity=Vec3::ZERO;self.settled=true;}
            Some(hit)=>self.stick(hit.point,events),
            None=>{
                self.position=next;self.track.push((self.age,self.tip()));
                self.settled=self.velocity.length()<SPENT||self.age>SHOT_SECONDS;
            }
        }
        while self.track.len()>2&&self.track[1].0<self.age-TRACK{self.track.remove(0);}
    }
    fn enter(&mut self,world:&mut impl TraceWorld,at:Vec3,events:&mut Vec<Event>){
        let now=wet(world,at);
        if now!=self.wet{self.wet=now;events.push(Event::Splash(at));}
    }
    /// Loose in the water, on the ground or in the air.
    fn drift(&mut self,world:&mut impl TraceWorld,dt:f32){
        self.wet=wet(world,self.position);
        if self.fish.is_none()||!self.wet{
            if self.wet{self.velocity*=(-2.5*dt).exp();}
            self.velocity.z-=(if self.wet{SINK}else{GRAVITY})*dt;
        }
        self.slide(world,self.velocity*dt,dt);
    }
    /// Moves the spear along what is in its way.
    fn slide(&mut self,world:&mut impl TraceWorld,step:Vec3,dt:f32){
        if step==Vec3::ZERO{return}
        let Some(hit)=trace(world,self.position,self.position+step)else{self.position+=step;self.snag=(self.snag-dt).max(0.0);return};
        if hit.inside{self.position+=step;return}
        self.velocity-=hit.normal*self.velocity.dot(hit.normal).min(0.0);
        self.velocity*=(-8.0*dt).exp();
        let along=step-hit.normal*step.dot(hit.normal).min(0.0)+hit.normal*0.05;
        if trace(world,self.position,self.position+along).is_none(){self.position+=along;}
    }
    /// The line: no further from the gun than what is let out. The spear trails tail first behind it.
    fn hold(&mut self,world:&mut impl TraceWorld,muzzle:Vec3,reel:bool,dt:f32){
        let away=self.tail()-muzzle;let distance=away.length();
        if distance<=self.line||distance<1e-3{return}
        let out=away/distance;
        self.velocity-=out*self.velocity.dot(out).max(0.0);
        if !self.settled{self.settled=true;self.velocity=Vec3::ZERO;}
        let before=self.position;
        let step=-out*(distance-self.line).min(900.0*dt);
        if self.snag>=SNAG{self.position+=step;}else{self.slide(world,step,dt);}
        // Held up by a wall or the edge of a reef: give it a moment, then let it through.
        if reel{
            if self.position.distance(before)<step.length()*0.3{self.snag+=dt;}
            // Turned about its tail, which is where the line pulls.
            let tail=self.tail();
            let turned=turn_towards(self.direction,out,6.0*dt);
            self.position=tail+turned*SPEAR_TAIL;self.direction=turned;
        }
    }
    /// The fish pulls away from the player and tires. Returns how hard it pulls, 0..1.
    fn struggle(&mut self,world:&mut impl TraceWorld,muzzle:Vec3,reel:bool,dt:f32)->f32{
        let at=self.position;
        let Some(f)=self.fish.as_mut()else{return 0.0};
        let (fight,stamina)=f.fish.fight();
        f.age+=dt;f.swim+=2.5*f.energy*dt;f.bleed-=dt;
        let effort=if reel{1.6}else{1.0};
        f.energy=(f.energy-dt*effort/(1.5+stamina*0.6)).max(0.0);
        if !wet(world,at){return 0.0}
        let away=(at-muzzle).normalize_or(Vec3::X);
        let side=Vec3::Z.cross(away).normalize_or(Vec3::Y);
        let run=(away+side*(f.age*2.7+f.fish.kg).sin()*1.1+Vec3::Z*(f.age*1.9).sin()*0.4).normalize_or(away);
        let pull=(0.25+0.75*fight)*f.energy;
        let wanted=run*pull*170.0-Vec3::Z*8.0*(1.0-f.energy);
        self.velocity+=(wanted-self.velocity)*(1.0-(-3.5*dt).exp());
        pull
    }
}
fn turn_towards(from:Vec3,to:Vec3,amount:f32)->Vec3{
    let whole=Quat::from_rotation_arc(from.normalize_or(Vec3::X),to.normalize_or(Vec3::X));
    (Quat::IDENTITY.slerp(whole,amount.clamp(0.0,1.0))*from).normalize_or(from)
}

#[cfg(test)]
mod tests{
    use super::*;
    /// Water with a wall at x = 200, within reach of a shot.
    struct Wall;
    impl TraceWorld for Wall{
        fn trace(&mut self,q:TraceQuery)->jka_movement::TraceResult{
            let mut r=jka_movement::TraceResult::clear(q.end);
            let t=(200.0-q.start[0])/(q.end[0]-q.start[0]);
            if (0.0..1.0).contains(&t){r.fraction=t;r.contents=1;r.normal=[-1.0,0.0,0.0];r.end=std::array::from_fn(|i|q.start[i]+(q.end[i]-q.start[i])*t);}
            r
        }
        fn point_contents(&mut self,_:[f32;3],_:i32)->i32{WATER}
    }
    const GUN:Vec3=Vec3::new(20.0,-4.0,-4.0);
    fn shot(events:&mut Vec<Event>)->Spear{Spear::launch(&mut Wall,Vec3::ZERO,Vec3::X,GUN,1,events)}
    fn reel(spear:&mut Spear)->f32{
        for i in 0..6000{if spear.step(&mut Wall,GUN,true,0.01,&mut Vec::new()){return i as f32*0.01}}
        panic!("never came back: {}",spear.position);
    }
    #[test]
    fn a_miss_sticks_in_the_wall_until_it_is_reeled_in(){
        let mut events=Vec::new();let mut spear=shot(&mut events);
        for _ in 0..300{assert!(!spear.step(&mut Wall,GUN,false,0.01,&mut events));}
        assert!(spear.stuck&&(spear.tip().x-200.0-EMBED).abs()<0.2);
        assert!(spear.strike().is_none());
        let time=reel(&mut spear);
        assert!((0.3..4.0).contains(&time),"{time}");
        assert!(spear.direction.x>0.9,"it comes back tail first");
    }
    #[test]
    fn a_fish_tires_and_a_strong_one_takes_longer(){
        let times=[1usize,24].map(|number|{
            let mut spear=shot(&mut Vec::new());
            for _ in 0..15{spear.step(&mut Wall,GUN,false,0.01,&mut Vec::new());}
            let (from,to)=spear.strike().unwrap();
            assert!(to.x>from.x);
            let at=spear.tip()-Vec3::X*30.0+Vec3::Y;
            spear.hit(SpearedFish::numbered(number),at,Vec3::Y);
            let seen=spear.pose().then(spear.fish.unwrap().seat).origin;
            assert!(seen.distance(at)<4.0,"{seen} {at}");
            let time=reel(&mut spear);
            assert!(spear.fish.unwrap().energy<1.0);
            time
        });
        assert!(times[1]>times[0],"{times:?}");
    }
    #[test]
    fn facing_is_right_handed(){
        for forward in [Vec3::X,Vec3::new(0.3,-0.5,0.8).normalize(),Vec3::Z]{
            let basis=facing(forward);
            assert!((basis.determinant()-1.0).abs()<1e-5&&basis.x_axis.distance(forward)<1e-6);
        }
    }
}
