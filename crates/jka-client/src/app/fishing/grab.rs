//! Unhooking a catch: it is swung onto dry ground, hops back towards the water, and has to be
//! punched dead first. First person with bare fists, whatever weapon the player holds.
use super::*;

/// How far from the angler the fish is put down, metres.
const SPOT:f32=1.25;
/// Longest reach, from the eye to the fish.
const REACH:f32=2.4;
/// The stock left and right punch and their length, which is also the time until the next one.
const PUNCHES:[(&str,f32);2]=[("BOTH_MELEE1",0.4),("BOTH_MELEE2",0.65)];
/// Direct hits a fish takes.
const HITS:u8=3;
/// Seconds the fish is held up before it goes on the back, and those watching one swim away.
const HOLD:f32=0.9;
const GONE:f32=0.8;
/// Walking off this far gives the fish up.
const LEFT_BEHIND:f32=10.0;

#[derive(Clone,Copy,Default)]
enum Stage{#[default] Loose,Held{species:usize,kg:f32,from:Vec3},Gone}
#[derive(Clone,Copy)]
pub(super) struct Grab{
    stage:Stage,
    /// Seconds in `Held` or `Gone`, and since the last punch.
    t:f32,since:f32,pressed:bool,
    /// Index into `PUNCHES` of the last one, and the direct hits so far.
    punch:usize,hits:u8,
    /// Throw it back was chosen; the next step does it, as it needs the map.
    pub(super) back:bool,
    /// A direct hit for the blood: where, which way it sprays, and the length of the fish. Metres.
    pub(super) wound:Option<(Vec3,Vec3,f32)>,
    /// Where the fish is from the aim, radians; right is positive.
    turn:f32,
    /// The right hand as last drawn, metres.
    pub(super) hand:Option<Vec3>,
}
impl Default for Grab{fn default()->Self{Self{stage:Stage::Loose,t:0.0,since:1.0,pressed:false,punch:1,hits:0,back:false,wound:None,turn:0.0,hand:None}}}
impl Grab{pub(super) fn press(&mut self){self.pressed=true;}}

#[derive(Clone,Copy,PartialEq,Eq,Debug)]
enum Blow{Direct,Glancing,Far,Misses}
/// What a punch along `aim` does. Head and tail only take a glancing one.
fn blow(eye:Vec3,aim:Vec3,fish:Vec3,along:Vec3,length:f32)->Blow{
    let size=(0.09+length*0.10).min(0.28);
    let (mut miss,mut reach)=(f32::INFINITY,f32::INFINITY);
    for i in 0..=8{
        let to=fish+along*length*0.6*(i as f32/8.0-0.5)-eye;
        let off=(to-aim*to.dot(aim).max(0.0)).length();
        if off<miss{miss=off;reach=to.length();}
    }
    if miss>size*2.2{Blow::Misses}else if reach>REACH{Blow::Far}else if miss>size{Blow::Glancing}else{Blow::Direct}
}
/// Level dry ground beside the angler: far from the water, but no further out of view than needed.
fn dry_spot(world:&mut impl TraceWorld,map:&water::WaterMap<'_>,eye:Vec3,fwd:Vec3,water:Vec3,side:f32)->Option<Vec3>{
    let ahead=horizontal(fwd).normalize_or(Vec3::X);
    let from=eye-Vec3::Y*0.4;
    let mut best:Option<(f32,Vec3)>=None;
    for turn in [0.0,0.25,-0.25,0.5,-0.5,0.75,-0.75,1.0_f32]{
        let to=from+Quat::from_rotation_y(turn*side*std::f32::consts::PI)*ahead*SPOT;
        let hit=trace(world,from,to,SOLID|BAD_LIQUID);
        if hit.fraction<1.0||hit.start_solid!=0{continue}
        let water::ReleaseContact::Ground(point,normal)=map.release_contact(world,to,to-Vec3::Y*2.2)else{continue};
        if normal.y<0.7||contents(world,point+Vec3::Y*0.05)&(WATER|BAD_LIQUID)!=0{continue}
        let score=horizontal(water-point).length().min(2.5)-turn.abs()*0.6;
        if best.is_none_or(|(old,_)|score>old){best=Some((score,point));}
    }
    best.map(|b|b.1)
}
impl Fishing{
    pub(in crate::app) fn grabbing(&self)->bool{self.state==State::Grabbing}
    /// Torso animation of the player: the stock melee stance, and its punches.
    pub(in crate::app) fn torso(&self)->Option<&'static str>{
        let (punch,length)=PUNCHES[self.grab.punch];
        self.grabbing().then_some(if self.grab.since<length{punch}else{"BOTH_STAND6"})
    }
    pub(super) fn grab_title(&self)->&'static str{
        match self.grab.stage{
            Stage::Held{..}=>"GOT IT",Stage::Gone=>"GONE",
            Stage::Loose if self.grab.turn.abs()>2.2=>"PUNCH THE FISH - BEHIND YOU",
            Stage::Loose if self.grab.turn>0.6=>"PUNCH THE FISH - RIGHT",
            Stage::Loose if self.grab.turn< -0.6=>"PUNCH THE FISH - LEFT",
            Stage::Loose=>"PUNCH THE FISH",
        }
    }
    /// The next step does it: it needs the map.
    pub(super) fn request_unhook(&mut self){
        if self.catch.is_none(){return}
        if self.sling().iter().all(|&w|w!=0){self.say("Fish sling full - open Fish Inventory");return}
        self.settle=Some(true);
    }
    pub(super) fn unhook_catch(&mut self,world:&mut impl TraceWorld,map:&water::WaterMap<'_>,eye:Vec3,fwd:Vec3){
        let Some((species,kg))=self.catch else{return};
        let water=trophies::waters(world,map,eye,Some(self.land_from),fwd).first().copied().unwrap_or(self.land_from);
        let side=if self.rng.next()<0.5{-1.0}else{1.0};
        // Wading, or on a post: there is nowhere to put it down.
        let Some(spot)=dry_spot(world,map,eye,fwd,water,side)else{self.sling_catch();return};
        let from=self.in_hand(world,eye);
        self.catch=None;
        self.drop_loose(species,kg,from,spot,water);
        self.set(State::Grabbing);self.notice_t=0.0;self.sounds.push(Sound::Flop);
    }
    /// The landed fish at arm's length, so that nothing between the rod tip and the angler stops it.
    pub(super) fn in_hand(&self,world:&mut impl TraceWorld,eye:Vec3)->Vec3{
        let arm=(self.presentation_hook(self.tip,self.t)-eye).clamp_length_max(0.9);
        eye+arm*(trace(world,eye,eye+arm,SOLID|BAD_LIQUID).fraction*0.9)
    }
    /// Throws the fish on the ground into the water.
    pub(super) fn throw_loose(&mut self,world:&mut impl TraceWorld,map:&water::WaterMap<'_>,eye:Vec3,fwd:Vec3){
        self.grab.back=false;
        let Some(i)=self.trophies.drops.iter().position(|d|d.loose.is_some())else{return};
        let from=self.trophies.drops[i].position+Vec3::Y*0.25;
        if from.distance(eye)>REACH{self.say("Out of reach - step closer");return}
        let Some(velocity)=trophies::toss(world,map,from,Some(self.land_from),fwd)else{self.let_go();return};
        self.trophies.drops[i].launch(from,velocity);
        self.set(State::Idle);self.say("Fish thrown back");self.sounds.push(Sound::Cast);
    }
    pub(super) fn step_grab(&mut self,eye:Vec3,aim:Vec3,dt:f32){
        self.grab.t+=dt;self.grab.since+=dt;
        // Holding the button goes on punching, as in melee.
        let pressed=std::mem::take(&mut self.grab.pressed)||self.down;
        match self.grab.stage{
            Stage::Held{..}=>{if self.grab.t>=HOLD{self.end_grab();self.set(State::Idle);self.say("Fish slung on back");self.sounds.push(Sound::Bail);}return}
            Stage::Gone=>{if self.grab.t>=GONE{self.set(State::Idle);}return}
            Stage::Loose=>{}
        }
        let Some(i)=self.trophies.drops.iter().position(|d|d.loose.is_some())else{
            self.grab.stage=Stage::Gone;self.grab.t=0.0;self.say("It flopped back into the water");
            self.report=Some("[fishing] The fish got back into the water".into());return
        };
        let fish=&mut self.trophies.drops[i];
        let to=horizontal(fish.position-eye);let ahead=horizontal(aim).normalize_or(Vec3::X);
        self.grab.turn=to.dot(ahead.cross(Vec3::Y)).atan2(to.dot(ahead));
        if to.length()>LEFT_BEHIND{self.let_go();return}
        // The view has only just left the portrait.
        if !pressed||self.grab.since<PUNCHES[self.grab.punch].1||self.t<0.3{return}
        self.grab.since=0.0;self.grab.punch^=1;self.sounds.push(Sound::Swing);
        let along=Vec3::new(fish.yaw.sin(),0.0,fish.yaw.cos());
        let length=fish_length_cm(fish.species,fish.kg)*0.01;
        match blow(eye,aim,fish.position,along,length){
            Blow::Direct if self.grab.hits+1<HITS=>{
                self.grab.hits+=1;
                self.grab.wound=Some((fish.position,(Vec3::Y-aim*0.6).normalize(),length));
                fish.knock(to);self.sounds.push(Sound::Punch);
                self.say(if self.grab.hits+1==HITS{"Direct hit - one more"}else{"Direct hit"});
            }
            // The last one kills it, and the hand comes back with it.
            Blow::Direct=>{
                self.grab.wound=Some((fish.position,(Vec3::Y-aim*0.6).normalize(),length*1.5+0.3));
                let fish=self.trophies.drops.remove(i);
                self.grab.stage=Stage::Held{species:fish.species,kg:fish.kg,from:fish.position};self.grab.t=0.0;
                self.notice_t=0.0;self.sounds.push(Sound::Punch);
            }
            Blow::Glancing=>{fish.startle(to);self.sounds.push(Sound::Flop);self.say("Glancing hit - aim for the middle");}
            Blow::Far=>self.say("Out of reach - step closer"),
            Blow::Misses=>self.say("Missed"),
        }
    }
    pub(super) fn let_go(&mut self){
        if !matches!(self.grab.stage,Stage::Loose){return}
        self.stop_chasing();self.set(State::Idle);self.say("Fish released");
    }
    /// A fish in the hands is kept, one on the ground is left to itself.
    pub(super) fn end_grab(&mut self){
        if !self.grabbing(){return}
        if let Stage::Held{species,kg,..}=self.grab.stage{self.sling_fish(species,kg);self.grab.stage=Stage::Loose;}
        self.stop_chasing();
    }
    pub(super) fn draw_held(&self,meshes:&visuals::Meshes,cam:Camera,draws:&mut Vec<DynamicModelSurface>){
        let Stage::Held{species,kg,from}=self.grab.stage else{return};
        let (eye,fwd)=(cam.position/U,cam.forward());
        let right=fwd.cross(Vec3::Y).normalize_or(Vec3::X);let up=right.cross(fwd);
        let hands=self.grab.hand.unwrap_or(eye+fwd*0.5-up*0.2)+fwd*(0.08+fish_length_cm(species,kg)*0.0015);
        let k=(self.grab.t/0.25).min(1.0);let k=k*k*(3.0-2.0*k);
        // Held across the view, back up. It is dead.
        meshes.draw_trophy(species,kg,from.lerp(hands,k),Mat3::from_cols(fwd,up,right),false,0.0,0.0,1.0,eye,draws);
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    const EYE:Vec3=Vec3::new(0.0,1.6,0.0);
    fn loose()->Fishing{
        let mut f=Fishing::default();
        f.drop_loose(1,0.5,Vec3::new(1.0,0.1,0.0),Vec3::new(1.0,0.1,0.0),Vec3::new(4.0,0.0,0.0));
        f.set(State::Grabbing);f.t=1.0;f
    }
    fn punch(f:&mut Fishing,aim:Vec3){f.grab.since=1.0;f.grab.press();f.step_grab(EYE,aim,STEP);}
    #[test]
    fn aim_decides_how_hard_a_punch_lands(){
        let fish=Vec3::new(1.0,0.1,0.0);let at=|p:Vec3|(p-EYE).normalize();
        let try_at=|p,fish|blow(EYE,at(p),fish,Vec3::Z,0.3);
        assert_eq!(try_at(fish,fish),Blow::Direct);
        assert_eq!(try_at(fish+Vec3::Z*0.28,fish),Blow::Glancing);
        assert_eq!(try_at(fish+Vec3::Z*0.9,fish),Blow::Misses);
        let far=Vec3::new(3.0,0.1,0.0);
        assert_eq!(try_at(far,far),Blow::Far);
    }
    #[test]
    fn a_punched_fish_goes_on_the_back_and_a_lost_one_does_not(){
        let mut f=loose();
        let aim=(f.trophies.drops[0].position-EYE).normalize();
        for hit in 1..HITS{
            punch(&mut f,aim);
            assert!(f.trophies.drops.len()==1&&f.grab.hits==hit&&f.grab.wound.take().is_some());
        }
        // Too soon after the last punch.
        f.grab.press();f.step_grab(EYE,aim,STEP);
        assert!(f.trophies.drops.len()==1);
        punch(&mut f,aim);
        assert!(f.trophies.drops.is_empty()&&f.torso()==Some(PUNCHES[0].0)&&f.sling()==[0;4]);
        for _ in 0..60{if f.grabbing(){f.step_grab(EYE,aim,STEP);}}
        assert!(f.state==State::Idle&&f.sling()[0]!=0);
        let mut f=loose();
        f.trophies.drops[0].loose=None; // reached the water
        for _ in 0..60{if f.grabbing(){f.step_grab(EYE,aim,STEP);}}
        assert!(f.state==State::Idle&&f.sling()==[0;4]);
    }
    #[test]
    fn stowing_keeps_a_held_fish_and_leaves_a_loose_one(){
        let mut f=loose();f.stop();
        assert!(!f.active()&&f.trophies.drops.len()==1&&f.trophies.drops[0].loose.is_none());
        let mut f=loose();
        let aim=(f.trophies.drops[0].position-EYE).normalize();
        for _ in 0..HITS{punch(&mut f,aim);}
        f.stop();
        assert!(f.sling()[0]!=0&&f.trophies.drops.is_empty());
    }
}
