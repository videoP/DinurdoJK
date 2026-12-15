//! CPU fishing rules ported from Tidewater Bites.js, CatchMinigame.js, Game.js (MIT).
use super::{species::SPECIES, Species};
use glam::Vec3;

#[derive(Clone, Copy)]
pub(super) struct Rng(pub u32);
impl Rng {
    pub fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.0 as f64 / 4294967296.0) as f32 * (1.0 - f32::EPSILON)
    }
}
fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x-a)/(b-a)).clamp(0.0,1.0); t*t*(3.0-2.0*t)
}
pub(super) fn habitat(depth: f32, reef: f32, pier: f32) -> [f32;5] {
    if depth < 0.25 { return [0.0;5]; }
    [smooth(3.5,1.0,depth), smooth(12.0,-6.0,reef)*smooth(0.8,2.5,depth),
     smooth(9.0,2.0,pier)*smooth(0.6,2.0,depth), smooth(1.5,4.0,depth)*(1.0-smooth(18.0,30.0,depth)), smooth(16.0,28.0,depth)]
}
fn activity(pref:u8,h:f32)->f32 {
    let dawn=(-(h-6.5).powi(2)/2.5).exp(); let dusk=(-(h-18.5).powi(2)/2.5).exp();
    let night:f32=if h<5.5||h>19.5 {1.0}else{0.0}; let day=if h>7.0&&h<18.0{1.0}else{0.35};
    match pref {1=>0.25+0.75*day*(1.0-night),2=>0.3+0.7*dawn.max(dusk)+0.1*day,3=>0.15+0.85*night.max(dusk*0.8),_=>0.8+0.2*dawn.max(dusk)}
}
/// The habitat bands now follow the bait's depth below the surface, not the
/// water column's total depth. The latter only caps physically reachable depth
/// and excludes unfishable shallows. A surface float is shallow even offshore.
pub(super) fn lure_habitat(water_depth:f32,lure_depth:f32)->[f32;5] {
    if water_depth<0.25{return [0.0;5]}
    let depth=(1.0+lure_depth.max(0.0)).min(water_depth);
    habitat(depth,f32::INFINITY,f32::INFINITY)
}
// Fixed mechanical brake, in units of the line's breaking load. No target
// tension, stamina feedback or automatic slack correction. A fixed viscous
// resistance converts excess pulling force into payout speed (overdamped reel).
const LIGHT_DRAG_FRICTION:f32=0.20;
const LIGHT_DRAG_MOBILITY:f32=2.5; // m/s per unit of excess load
const LIGHT_DRAG_MAX_RATE:f32=2.2; // finite spool speed
pub(super) fn light_drag_length(length:f32,chord:f32,limit:f32,compliance:f32,dt:f32)->f32 {
    // Integrate the fixed brake + viscous law over dt without overshooting
    // into artificial slack during a fight.
    let excess=(chord-length-LIGHT_DRAG_FRICTION*compliance).max(0.0);
    let travel=excess*(1.0-(-LIGHT_DRAG_MOBILITY*dt/compliance).exp());
    (length+travel.min(LIGHT_DRAG_MAX_RATE*dt)).min(limit)
}
/// With no hooked fish, the open spool pays out only what the tackle
/// needs. No braking force, artificial extra slack, or automatic winding.
/// Collision and the finite spool limit still constrain movement.
pub(super) fn free_empty_length(length:f32,chord:f32,limit:f32)->f32 {
    length.max(chord).min(limit)
}
/// Depth preference is based on the lure's actual submerged depth, not
/// merely selecting a jig or casting a long line into shallow water.
pub(super) fn deep_lure_bias(lure_depth:f32,water_depth:f32)->f32 {
    smooth(1.5,8.0,lure_depth.min(water_depth).max(0.0))
}
fn weight(f:&Species,h:[f32;5],hour:f32,deep:f32)->f32 {
    // Retain the Tidewater habitat, time and rarity rules; prefer species
    // with larger adult sizes as the lure descends. Zero habitat stays zero.
    let large= smooth(0.8,9.0,f.kg[1]);
    let preference=1.0+deep.clamp(0.0,1.0)*(0.15+3.85*large-1.0);
    f.habitat.iter().zip(h).map(|(a,b)|a*b).sum::<f32>()*f.rarity*activity(f.time,hour)*preference
}
pub(super) fn pick(h:[f32;5],hour:f32,deep:f32,rng:&mut Rng)->Option<usize>{
    let total=SPECIES.iter().map(|f|weight(f,h,hour,deep)).sum::<f32>();
    if total<1e-4{return None} let mut r=rng.next()*total;
    for (i,f) in SPECIES.iter().enumerate(){let w=weight(f,h,hour,deep);if w>0.0{r-=w;if r<=0.0{return Some(i)}}}
    SPECIES.iter().rposition(|f|weight(f,h,hour,deep)>0.0)
}
pub(super) fn delay(h:[f32;5],hour:f32,rng:&mut Rng)->f32{
    let rich=h.iter().sum::<f32>(); if rich<0.05{return f32::INFINITY}
    let light=if hour>6.0&&hour<19.0{1.0}else{0.8};
    2.0-(1.0-rng.next()*0.98).ln()*(8.0/(rich.clamp(0.35,1.6)*light))*0.6
}
pub(super) fn roll(i:usize,deep:f32,rng:&mut Rng)->f32 {
    let [a,b]=SPECIES[i].kg;
    // Surface retains the original small-fish-skewed roll. At full depth
    // larger individuals become common without exceeding species limits.
    a+(b-a)*rng.next().powf(2.2-1.35*deep.clamp(0.0,1.0))
}
#[derive(Clone,Copy,PartialEq,Eq)]
pub(super) enum Outcome{Fighting,Caught,Snapped,Escaped}
pub(super) struct Fight {
    pub species:usize,pub kg:f32,pub distance:f32,pub tension:f32,pub stamina:f32,pub surge:f32,
    power:f32, stamina_max:f32,max_distance:f32,slack:f32,overload:f32,next_surge:f32,surge_t:f32,
    pub splashed:bool,
    pub line_length:f32, pub line_rate:f32, pub velocity:Vec3,
    heading:f32, turn_time:f32,
    /// Depth at the strike; surface bobbers start shallow, jigs can hook deep.
    pub preferred_depth:f32,
    surface_y:Option<f32>,
}
impl Fight {
    pub fn new(species:usize,kg:f32,distance:f32,rng:&mut Rng)->Self{
        let f=&SPECIES[species]; Self{species,kg,distance,tension:0.3,stamina:1.0,surge:0.0,
        power:((0.25+0.75*f.fight)*(kg/3.5).powf(0.55)).min(2.2),stamina_max:(f.stamina*(kg/f.kg[1]).max(0.15).powf(0.35)*1.7).max(5.0),
        max_distance:60.0_f32.max(distance+40.0),slack:0.0,overload:0.0,next_surge:1.2+rng.next()*2.0,surge_t:0.0,splashed:false,
        line_length:(distance-0.12).max(0.1),line_rate:0.0,velocity:Vec3::ZERO,heading:0.0,turn_time:0.0,preferred_depth:0.12,surface_y:None}
    }
    // Effective rod + line compliance, in metres per normalized breaking load.
    fn compliance(&self)->f32 { 0.45 + self.line_length*0.009 }
    fn load_at(&self,tip:Vec3,fish:Vec3)->f32 {
        ((tip.distance(fish)-self.line_length)/self.compliance()).max(0.0)
    }
    pub fn start_line(&mut self, tip:Vec3,fish:Vec3) {
        self.distance=tip.distance(fish);
        self.line_length=(self.distance-0.3*self.compliance()).max(0.15);
        self.heading=(fish.z-tip.z).atan2(fish.x-tip.x);
    }
    pub fn retain_paid_line(&mut self,paid:f32,tip:Vec3,fish:Vec3){
        self.line_length=self.line_length.max(paid).min(self.max_distance);
        self.tension=self.load_at(tip,fish);
    }
    /// Reel is signed metres/second: positive winds in, negative pays out.
    /// The target is an independently moving fish, not a point attached to the rod.
    pub fn propose(&mut self,dt:f32,reel:f32,free_spool:bool,tip:Vec3,fish:Vec3,surface:f32,depth:f32,rng:&mut Rng)->Vec3 {
        self.surface_y=Some(surface);
        let tired=1.0-self.stamina;
        self.next_surge-=dt;
        if self.next_surge<=0.0&&self.surge_t<=0.0 {
            self.surge_t=0.8+rng.next()*1.2*(1.0-tired*0.6);
            self.next_surge=(2.0+rng.next()*3.0)*(1.0+tired);
        }
        self.surge_t-=dt;
        self.surge+=((if self.surge_t>0.0{1.0}else{0.0})-self.surge)*(1.0-(-dt*6.0).exp());
        let old=self.line_length;
        if free_spool {
            // Only one brake update per simulation step. The next fish move
            // can still increase load; never reset the line to the chord.
            self.line_length=light_drag_length(old,tip.distance(fish),self.max_distance,self.compliance(),dt);
        }else{
            self.line_length=(old-reel.clamp(-super::HOLD_REEL_RATE,super::HOLD_REEL_RATE)*dt).clamp(0.15,self.max_distance);
            // Normal drag still gives on strong runs.
            let drag=(self.load_at(tip,fish)-0.90).max(0.0)*self.compliance();
            self.line_length=(self.line_length+drag.min(0.40*dt)).min(self.max_distance);
        }
        self.line_rate=(old-self.line_length)/dt;
        let pull=self.power*(0.40+0.85*self.surge)*(1.0-0.65*tired);
        self.turn_time-=dt;
        if self.turn_time<=0.0 {
            let away=(fish.z-tip.z).atan2(fish.x-tip.x);
            // Occasional inward runs create slack; most runs are outward or lateral.
            self.heading=away+(rng.next()-0.5)*if rng.next()<0.22{6.2}else{3.2};
            self.turn_time=0.65+rng.next()*1.8;
        }
        // Peak swim speed stays within the available payout + drag range;
        // big fish still run for longer and resist more strongly.
        let swim=Vec3::new(self.heading.cos(),0.0,self.heading.sin())*(pull*1.6).min(2.15);
        let toward=(tip-fish).normalize_or_zero();
        let tension=self.load_at(tip,fish).min(1.6);
        // Taut line physically pulls the fish toward the rod; tired fish yield more.
        let traction=toward*tension*(0.75+2.4*tired)/(0.8+self.power*0.40);
        let clearance=self.surface_clearance(depth);
        // A fish hooked deep initially fights deep, but can be pumped upward
        // by the same geometric line traction as a shallow-water fish.
        let dive=(self.preferred_depth+0.6*self.surge).clamp(clearance,(depth-0.04).max(clearance));
        let target_y=surface-dive;
        let v=swim+traction+Vec3::Y*((target_y-fish.y)*2.0).clamp(-1.0,1.0);
        self.velocity=self.velocity.lerp(v,1.0-(-dt*7.0).exp());
        let mut next=fish+self.velocity*dt;
        next.y=next.y.clamp(surface-(depth-0.02).max(clearance),surface-clearance);
        if reel>0.03&&tension>0.30{self.preferred_depth=(self.preferred_depth-dt*0.6).max(clearance);}
        next
    }
    pub fn surface_clearance(&self,depth:f32)->f32{
        let s=&SPECIES[self.species];
        let length=(self.kg*1000.0/s.lw[0]).powf(1.0/s.lw[1])/100.0;
        (0.08+length*0.15).min(0.40).min((depth-0.02).max(0.015))
    }
    // Presentation cues use the same normalized load as the fight, not a
    // separate cosmetic meter. A warning starts before the breaking threshold.
    pub fn strain(&self)->f32 {
        smooth(0.77,1.05,self.tension).max((self.overload/0.50).clamp(0.0,1.0))
    }
    pub fn slack_risk(&self)->f32 {
        smooth(0.45,2.6,self.slack)
    }
    pub fn bend_target(&self)->f32 {
        // Almost straight at zero load; pronounced flex even in the safe band.
        (0.012+0.48*self.tension.clamp(0.0,1.1)+0.045*self.surge*self.tension.clamp(0.0,1.0)).min(0.57)
    }
    pub fn resolve(&mut self,dt:f32,tip:Vec3,fish:Vec3,hand:Vec3,rng:&mut Rng)->Outcome {
        self.distance=tip.distance(fish);
        let target=self.load_at(tip,fish);
        self.tension+=(target-self.tension)*(1.0-(-dt*12.0).exp());
        // Only controlled pressure tires a fish. Slack gives it a chance to
        // recover; pulling too hard does not provide free stamina damage.
        let in_band=(0.35..=0.75).contains(&self.tension);
        if in_band {self.stamina=(self.stamina-dt/self.stamina_max).max(0.0);}
        else if self.tension<0.25 {self.stamina=(self.stamina+dt*0.06).min(1.0);}
        self.overload=if self.tension>1.0{self.overload+dt}else{(self.overload-dt*0.75).max(0.0)};
        // A short overload can be recovered from; there is time to see/hear
        // the rod strain before the line gives way.
        if self.overload>0.50{return Outcome::Snapped}
        self.slack=if self.tension<0.18{self.slack+dt}
            else{(self.slack-dt*if self.tension>=0.25{1.5}else{0.4}).max(0.0)};
        if self.distance>self.max_distance+1.0{return Outcome::Escaped}
        // Give the player a short grace period. Once slack persists, a fish
        // can shake the hook loose. Integrate a per-second hazard so changing
        // the physics step does not change the probability per second.
        if self.tension<0.18 && self.slack>0.55 {
            let panic=self.slack_risk();
            let hazard=(0.25+2.5*panic)*(0.65+0.7*self.stamina+0.45*self.surge);
            if self.slack>=3.5 || rng.next()<1.0-(-hazard*dt).exp(){return Outcome::Escaped}
        }
        let horizontal=Vec3::new(fish.x-hand.x,0.0,fish.z-hand.z).length();
        // A close fish is not automatically landed. First exhaust it with
        // controlled pressure, then bring it close on a taut, safe line.
        // The horizontal reach exception permits landing off elevated piers.
        if self.stamina<=0.12 && (0.25..=0.85).contains(&self.tension) && self.line_length<=self.distance+0.1 &&
            (self.distance<1.2 || (horizontal<2.4 && self.surface_y.is_none_or(|y|y-fish.y<=1.2))) {
            Outcome::Caught
        }else{Outcome::Fighting}
    }

}
#[derive(Clone,Copy,PartialEq,Eq)]
pub(super) enum Phase{Wait,Nibble,Take}
pub(super) struct Bite{pub phase:Phase,t:f32,pulse:f32,nibbles:u32,pub species:usize,pub kg:f32}
impl Bite{
    pub fn new(h:[f32;5],hour:f32,rng:&mut Rng)->Self{Self{phase:Phase::Wait,t:delay(h,hour,rng),pulse:0.0,nibbles:0,species:0,kg:0.0}}
    // (bite splash, missed bite)
    pub fn step(&mut self,dt:f32,h:[f32;5],hour:f32,deep:f32,dip:&mut f32,rng:&mut Rng)->(bool,bool){
        // The initial contact may have only a provisional shallow depth. If
        // later water sampling finds a usable habitat, restart the wait timer.
        if self.phase==Phase::Wait && !self.t.is_finite(){
            self.t=delay(h,hour,rng);
        }
        self.t-=dt;
        match self.phase{Phase::Nibble=>{*dip=(self.pulse.min(1.0)*std::f32::consts::PI).sin().max(0.0)*0.45;self.pulse+=dt*3.2},Phase::Take=>*dip+=(1.4-*dip)*(1.0-(-dt*14.0).exp()),Phase::Wait=>*dip=(*dip-dt*3.0).max(0.0)}
        if self.t>0.0{return(false,false)}
        match self.phase{
            Phase::Wait=>{let Some(i)=pick(h,hour,deep,rng)else{self.t=8.0;return(false,false)};self.species=i;self.kg=roll(i,deep,rng);self.phase=Phase::Nibble;self.nibbles=1+(rng.next()*3.0).floor() as u32;self.t=0.7+rng.next()*0.8;self.pulse=0.0;},
            Phase::Nibble=>{self.nibbles-=1;self.pulse=0.0;if self.nibbles>0{self.t=0.6+rng.next()*1.0;}else{self.phase=Phase::Take;self.t=2.4-SPECIES[self.species].fight*0.5;return(true,false)}},
            Phase::Take=>{*self=Self::new(h,hour,rng);return(false,true)}
        }(false,false)
    }
}

#[cfg(test)]
mod line_tests {
    use super::*;
    #[test]
    fn deep_lures_prefer_larger_existing_fish() {
        assert_eq!(deep_lure_bias(0.5,80.0),0.0);
        assert_eq!(deep_lure_bias(8.0,1.0),0.0);
        assert_eq!(deep_lure_bias(8.0,30.0),1.0);
        let habitat=[0.0,0.0,0.0,0.6,1.0];
        let jack=&SPECIES[11];let grunt=&SPECIES[4];
        assert!(weight(jack,habitat,12.0,1.0)>weight(jack,habitat,12.0,0.0));
        assert!(weight(grunt,habitat,12.0,1.0)<weight(grunt,habitat,12.0,0.0));
        let mut a=Rng(123);let mut b=a;
        let shallow=roll(15,0.0,&mut a);let deep=roll(15,1.0,&mut b);
        assert!(deep>shallow && deep<=SPECIES[15].kg[1]);
    }
    #[test]
    fn habitat_follows_lure_depth_not_seabed() {
        assert_eq!(lure_habitat(30.0,0.0),lure_habitat(80.0,0.0));
        assert_eq!(lure_habitat(80.0,0.0)[4],0.0);
        assert!(lure_habitat(80.0,24.0)[4]>0.5);
        assert_eq!(lure_habitat(2.0,24.0)[4],0.0);
        assert_eq!(lure_habitat(0.1,0.0),[0.0;5]);
    }
    #[test]
    fn light_drag_is_passive_and_never_resets_tension() {
        let dt=1.0/60.0;let c=0.5;
        assert_eq!(light_drag_length(12.0,10.0,60.0,c,dt),12.0);
        assert_eq!(light_drag_length(10.0,10.05,60.0,c,dt),10.0);
        let slow=light_drag_length(10.0,10.3,60.0,c,dt);
        let fast=light_drag_length(10.0,11.0,60.0,c,dt);
        assert!(10.0<slow&&slow<fast&&fast<=10.0+LIGHT_DRAG_MAX_RATE*dt);
        assert!((11.0-fast)/c>1.0); // a hard pull remains dangerous
        assert_eq!(light_drag_length(60.0,65.0,60.0,c,dt),60.0);
        // Slack cannot be automatically retrieved, even while RMB is held.
        assert_eq!(light_drag_length(fast,8.0,60.0,c,dt),fast);
    }
    #[test]
    fn empty_spool_releases_without_drag_or_artificial_slack() {
        assert_eq!(free_empty_length(10.0,10.02,60.0),10.02);
        assert_eq!(free_empty_length(12.0,10.0,60.0),12.0);
        assert_eq!(free_empty_length(59.9,61.0,60.0),60.0);
    }
    #[test]
    fn geometry_controls_tension_and_payout_releases_it() {
        let mut r=Rng(9);let mut f=Fight::new(1,1.0,10.0,&mut r);
        let fish=Vec3::new(10.0,0.0,0.0);f.start_line(Vec3::ZERO,fish);
        let initial=f.load_at(Vec3::ZERO,fish);
        assert!(f.load_at(-Vec3::X*0.5,fish)>initial);
        assert!(f.load_at(Vec3::X*0.5,fish)<initial);
        let before=f.line_length;f.propose(1.0/60.0,-super::super::HOLD_REEL_RATE,false,Vec3::ZERO,fish,0.0,2.0,&mut r);
        assert!(f.line_length>before);
        assert!(f.load_at(Vec3::ZERO,fish)<initial);
    }
    #[test]
    fn fresh_fish_cannot_be_landed_by_reeling_nearby() {
        let mut r=Rng(9);let mut f=Fight::new(1,1.0,1.0,&mut r);
        let tip=Vec3::ZERO;let fish=Vec3::X;
        f.start_line(tip,fish);f.line_length=f.distance-0.55*f.compliance();
        f.tension=0.55;f.line_rate=1.3;
        assert!(f.resolve(1.0/60.0,tip,fish,tip,&mut r)==Outcome::Fighting);
        f.stamina=0.1;
        assert!(f.resolve(1.0/60.0,tip,fish,tip,&mut r)==Outcome::Caught);
    }
    #[test]
    fn prolonged_slack_and_overload_fail_without_free_fatigue() {
        for (tension,expected) in [(0.0,Outcome::Escaped),(1.4,Outcome::Snapped)] {
            let mut r=Rng(9);let mut f=Fight::new(1,1.0,10.0,&mut r);
            let tip=Vec3::ZERO;let fish=Vec3::X*10.0;
            f.start_line(tip,fish);f.line_length=f.distance-tension*f.compliance();
            f.tension=tension;
            let mut result=Outcome::Fighting;
            for _ in 0..240 {result=f.resolve(1.0/60.0,tip,fish,tip,&mut r);if result!=Outcome::Fighting{break}}
            assert!(result==expected);
            assert!(f.stamina>0.99);
        }
    }
    #[test]
    fn slack_grace_recovery_and_visible_strain() {
        let mut r=Rng(5);let mut f=Fight::new(1,1.0,10.0,&mut r);
        let tip=Vec3::ZERO;let fish=Vec3::X*10.0;
        f.line_length=11.0;f.tension=0.0;
        for _ in 0..24 {assert!(f.resolve(1.0/60.0,tip,fish,tip,&mut r)==Outcome::Fighting);}
        assert!(f.slack>0.35);
        f.line_length=10.0-0.55*f.compliance();f.tension=0.55;
        for _ in 0..30 {assert!(f.resolve(1.0/60.0,tip,fish,tip,&mut r)==Outcome::Fighting);}
        assert!(f.slack<0.001);
        let safe_bend=f.bend_target();
        f.tension=0.92;
        assert!(f.strain()>0.0 && f.bend_target()>safe_bend);
        f.tension=0.0;
        assert!(f.bend_target()<safe_bend*0.1);
    }
    #[test]
    fn prolonged_slack_escape_has_seeded_variation_and_a_limit() {
        let mut ticks=Vec::new();
        for seed in 1..33 {
            let mut r=Rng(seed);let mut f=Fight::new(1,1.0,10.0,&mut r);
            f.line_length=11.0;f.tension=0.0;
            let mut escaped=0;
            for i in 1..=220 {if f.resolve(1.0/60.0,Vec3::ZERO,Vec3::X*10.0,Vec3::ZERO,&mut r)==Outcome::Escaped{escaped=i;break;}}
            assert!((33..=211).contains(&escaped));ticks.push(escaped);
        }
        assert!(ticks.iter().any(|&n|n!=ticks[0]));
    }
    #[test]
    fn fish_is_not_attached_to_moving_tip() {
        let mut r=Rng(9);let mut f=Fight::new(1,1.0,10.0,&mut r);
        let fish=Vec3::new(10.0,-0.1,0.0);f.start_line(Vec3::ZERO,fish);
        let next=f.propose(1.0/60.0,0.0,false,-Vec3::X,fish,0.0,2.0,&mut r);
        assert!(next.distance(fish)<0.1);
    }
}
