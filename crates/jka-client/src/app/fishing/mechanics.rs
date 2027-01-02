//! CPU fishing rules ported from Tidewater Bites.js, CatchMinigame.js, Game.js (MIT).
use super::{approach::APPROACH_SECONDS, species::SPECIES, Species};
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
/// What a take on this tackle is like.
#[derive(Clone,Copy)]
pub(super) struct Rig{
    /// Share of the normal strike window.
    pub window:f32,
    /// Seconds before the first fish can show up.
    pub settle:f32,
    /// No tentative nibbles: a fly is either taken or refused.
    pub single_take:bool,
    /// 0..1 preference of small flies for small fish.
    pub light:f32,
    /// How readily each kind of feeder (`FOODS`) takes this tackle; 1 is indifferent.
    pub taste:[f32;4],
}
impl Default for Rig{fn default()->Self{Self{window:1.0,settle:SETTLE_SECONDS,single_take:false,light:0.0,taste:[1.0;4]}}}
fn light_bias(f:&Species,light:f32)->f32{1.0-light*0.96*(1.0-smooth(2.5,0.5,f.kg[0]))}
/// The one fish of fresh water, until there are models of freshwater fish (marine_fish/population.rs has the same).
pub(super) const FRESH_FISH:&str="White spotted pufferfish";
pub(super) fn pick(h:[f32;5],hour:f32,deep:f32,rig:&Rig,fresh:bool,rng:&mut Rng)->Option<usize>{
    if fresh{return SPECIES.iter().position(|f|f.name==FRESH_FISH).filter(|&i|weight(&SPECIES[i],h,hour,deep)>1e-4)}
    let weight=|f:&Species,h,hour,deep|weight(f,h,hour,deep)*light_bias(f,rig.light)*rig.taste[f.food as usize];
    let total=SPECIES.iter().map(|f|weight(f,h,hour,deep)).sum::<f32>();
    if total<1e-4{return None} let mut r=rng.next()*total;
    for (i,f) in SPECIES.iter().enumerate(){let w=weight(f,h,hour,deep);if w>0.0{r-=w;if r<=0.0{return Some(i)}}}
    SPECIES.iter().rposition(|f|weight(f,h,hour,deep)>0.0)
}
// Tidewater keeps its arcade 5 second scale; this is deliberately slower.
// Average seconds to a bite on still tackle in ordinary daytime water, before
// the short settling time below. Richness and light keep the source's scaling.
const QUIET_BITE_SECONDS:f32=46.5;
const SETTLE_SECONDS:f32=3.0;
/// Bites per second on still tackle. Zero where nothing lives.
fn bite_rate(h:[f32;5],hour:f32)->f32{
    let rich=h.iter().sum::<f32>(); if rich<0.05{return 0.0}
    let light=if hour>6.0&&hour<19.0{1.0}else{0.8};
    rich.clamp(0.35,1.6)*light/QUIET_BITE_SECONDS
}
/// How well the player works the tackle: a pull, then a drop and a pause.
/// Driven by the tackle's real travel, so reel and rod movement both count.
struct Technique{interest:f32,alarm:f32,stroke:f32,stroke_t:f32,peak:f32,rest:f32,fall:f32}
impl Technique{
    const PULL_SPEED:f32=0.2; // m/s; ignores idle rod sway
    const MIN_STROKE:f32=0.08; // metres; one reel step is enough
    const LONG_STROKE:f32=1.5; // seconds; longer is a steady retrieve
    const GAP:f32=0.12;
    const FAST:f32=1.0; // m/s; quick pulls without a pause alarm the fish
    const GAIN:f32=4.0;
    fn new()->Self{Self{interest:0.0,alarm:0.0,stroke:0.0,stroke_t:0.0,peak:0.0,rest:f32::INFINITY,fall:0.0}}
    fn end_stroke(&mut self){self.stroke=0.0;self.stroke_t=0.0;self.peak=0.0;}
    /// `pull` is travel along the line towards the rod, `drop` is sinking (m/s).
    fn step(&mut self,dt:f32,pull:f32,drop:f32,jig:bool){
        let (pause,linger)=if jig{(0.5,3.0)}else{(1.5,7.0)};
        self.alarm*=(-dt/4.0).exp();
        if pull>Self::PULL_SPEED {
            // Slow, closely spaced reel steps simply join into one retrieve.
            if self.rest>=Self::GAP && self.stroke>=Self::MIN_STROKE && self.peak>Self::FAST {
                self.alarm=(self.alarm+0.3).min(1.0);self.interest*=0.7;self.end_stroke();
            }
            self.stroke+=pull*dt;self.stroke_t+=dt;self.peak=self.peak.max(pull);
            self.rest=0.0;self.fall=0.0;
        }else{
            self.rest+=dt;self.fall+=drop.max(0.0)*dt;
            if self.rest>=pause {
                if self.stroke>=Self::MIN_STROKE && self.stroke_t<=Self::LONG_STROKE {
                    // A jig that drops back is better than one left hanging.
                    let gain=if !jig||self.fall>Self::MIN_STROKE{0.4}else{0.25};
                    self.interest+=(1.0-self.interest)*gain;
                }
                self.end_stroke();
            }
        }
        if self.rest>linger || self.stroke_t>Self::LONG_STROKE {self.interest*=(-dt/8.0).exp();}
    }
    /// Multiplier on the chance of a bite; 1 for tackle left alone.
    fn appeal(&self)->f32{
        // Fish mostly commit on the drop or the pause, not mid-lift.
        let moving=if self.rest>=Self::GAP{1.0}else if self.stroke_t>Self::LONG_STROKE{1.25}else{0.25};
        (1.0+Self::GAIN*self.interest)*moving*(1.0-0.6*smooth(0.3,1.0,self.alarm))
    }
}
pub(super) fn roll(i:usize,deep:f32,rng:&mut Rng)->f32 {
    let [a,b]=SPECIES[i].kg;
    // Surface retains the original small-fish-skewed roll. At full depth
    // larger individuals become common without exceeding species limits.
    a+(b-a)*rng.next().powf(2.2-1.35*deep.clamp(0.0,1.0))
}
#[derive(Clone,Copy,PartialEq,Eq)]
pub(super) enum Outcome{Fighting,Caught,Snapped,Escaped}
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Move { Rest, Run, Cut, Circle, Dive, Ascend, Rush, Skim, Shake, Rise, Air }
impl Move {
    pub fn surface_run(self) -> bool { matches!(self, Self::Rush | Self::Skim) }
}
#[derive(Clone, Copy, PartialEq)]
enum Style { Dart, Sprint, Dive, Jump, Heavy }
fn style(species: usize) -> Style {
    match SPECIES[species].name {
        "Ocean sunfish" => Style::Jump,
        "Great barracuda" | "Pilotfish" | "Black durgon" | "Scrawled filefish" => Style::Sprint,
        "Napoleon wrasse" | "Queen parrotfish" => Style::Heavy,
        "Redcoat" | "Hawaiian bigeye" | "Queen angelfish" => Style::Dive,
        _ if SPECIES[species].kg[1]>10.0 => Style::Heavy,
        _ if SPECIES[species].habitat[4]>=0.9 => Style::Dive,
        _ => Style::Dart,
    }
}
// Normalized loads. Even a locked reel leaves a margin before line failure.
const REEL_STALL:f32=0.82;
const BRAKE:f32=0.88;
const BREAK_TIME: f32 = 1.05;
/// How a rod and its line load up and give, in units of breaking load.
#[derive(Clone,Copy)]
pub(super) struct Gear{
    /// Metres of give per unit of load before the line's own stretch.
    pub compliance:f32,
    /// How much of the load turns the fish.
    pub traction:f32,
    /// Load at which an untouched reel gives line, and how fast.
    pub brake:f32, pub slip:f32,
    pub land_reach:f32,
    /// Line tied to the rod tip: nothing can be paid out past this.
    pub fixed:Option<f32>,
}
impl Default for Gear{fn default()->Self{Self{compliance:0.45,traction:1.0,brake:BRAKE,slip:0.36,land_reach:2.4,fixed:None}}}
/// Shortest a hand-held line gets.
const HAND_LINE_MIN:f32=1.1;
#[derive(Clone,Copy,PartialEq)]
enum Finish { Fresh, Surfacing, Turning, Spent }
// Accumulated loss of hook contact, in seconds at minimal slack.
const ESCAPE_TIME: f32 = 1.85;
const SLACK_GRACE: f32 = 0.22;
pub(super) struct Fight {
    pub species:usize,pub kg:f32,pub distance:f32,pub tension:f32,pub stamina:f32,pub surge:f32,
    power:f32, stamina_max:f32,max_distance:f32,slack:f32,overload:f32,pub action:Move, pub side:f32, pub counter:f32,
    last_pitch:Option<f32>, pump:f32, recovery:f32, pub bank:f32, pub beat:f32,

    pub line_length:f32, pub line_rate:f32, pub velocity:Vec3,
    reach:f32, turn_time:f32, finish:Finish, jump_delay:f32, run_delay:f32,
    pub pull_side:f32, pub shake:f32, pub effort:f32, pub facing:Vec3,
    /// Depth at the strike; surface bobbers start shallow, jigs can hook deep.
    pub preferred_depth:f32,
    surface_y:Option<f32>,
    pub gear:Gear,
}
impl Fight {
    pub fn new(species:usize,kg:f32,distance:f32,rng:&mut Rng)->Self{
        let f=&SPECIES[species]; Self{species,kg,distance,tension:0.3,stamina:1.0,surge:0.0,
        power:((0.45+0.65*f.fight)*(kg/3.5).powf(0.48)).min(2.6),stamina_max:(f.stamina*(kg/f.kg[1]).max(0.15).powf(0.35)*1.7).max(5.0),
        max_distance:60.0_f32.max(distance+40.0),slack:0.0,overload:0.0,action:Move::Cut,side:if rng.next()<0.5{-1.0}else{1.0},counter:0.0,
        last_pitch:None,pump:0.0,recovery:0.0,bank:0.0,beat:0.0,
        line_length:(distance-0.12).max(0.1),line_rate:0.0,velocity:Vec3::ZERO,reach:distance,turn_time:1.65,finish:Finish::Fresh,jump_delay:1.5,run_delay:0.0,
        pull_side:0.0,shake:0.0,effort:0.0,facing:Vec3::ZERO,preferred_depth:0.12,surface_y:None,gear:Gear::default()}
    }
    // Effective rod + line compliance, in metres per normalized breaking load.
    fn compliance(&self)->f32 { self.gear.compliance + self.line_length*0.009 }
    fn load_at(&self,tip:Vec3,fish:Vec3)->f32 {
        ((tip.distance(fish)-self.line_length)/self.compliance()).max(0.0)
    }
    pub fn start_line(&mut self, tip:Vec3,fish:Vec3) {
        self.distance=tip.distance(fish);
        self.facing=super::horizontal(fish-tip).normalize_or_zero();
        self.line_length=(self.distance-0.3*self.compliance()).max(0.15).min(self.gear.fixed.unwrap_or(f32::INFINITY));
    }
    pub fn retain_paid_line(&mut self,paid:f32,tip:Vec3,fish:Vec3){
        // Lifting a fixed line sets the hook taut; there is no spool to clear.
        if self.gear.fixed.is_some(){return}
        self.line_length=self.line_length.max(paid).min(self.max_distance);
        self.tension=self.load_at(tip,fish);
    }
    // Only player aim contributes to technique. Camera tracking and cosmetic
    // tip oscillation must never pump the rod on the player's behalf.
    pub fn steer(&mut self, dt:f32, aim:Vec3, radial:Vec3, winding:bool) {
        self.reach=super::horizontal(radial).length();
        let pitch=aim.y.clamp(-1.0,1.0).asin();
        let change=(pitch-self.last_pitch.replace(pitch).unwrap_or(pitch)).clamp(-dt*2.5,dt*2.5);
        let side=super::horizontal(radial).normalize_or_zero().cross(Vec3::Y);
        let angle=super::horizontal(aim).normalize_or_zero().dot(side);
        let technique=match self.action {
            Move::Cut | Move::Circle | Move::Skim => smooth(0.04,0.42,-self.side*angle),
            // With no drag to give, a run has to be turned from the side.
            Move::Run if self.gear.fixed.is_some() => smooth(0.04,0.42,-self.side*angle),
            Move::Dive => smooth(0.05,0.58,pitch),
            Move::Rush if winding => 1.0,
            _ => 0.0,
        };
        self.counter+=(technique-self.counter)*super::easing(7.0,dt);
        if (0.3..=0.8).contains(&self.tension) && change>0.0 {
            self.pump=(self.pump+change).min(0.7);
        }
        self.recovery=if winding {(-change).clamp(0.0,self.pump)}else{0.0};
        self.pump=(self.pump-self.recovery-dt*0.08).max(0.0);
    }
    fn choose_move(&mut self, fish_depth:f32, depth:f32, rng:&mut Rng) {
        let kind=style(self.species);
        let roll=rng.next();
        let close=self.reach<8.0;
        let can_jump=self.jump_delay<=0.0 && self.preferred_depth<1.25 && depth>0.45;
        // Finish a surface charge with a broadside turn, even when exhausted.
        if self.finish==Finish::Surfacing {
            self.finish=Finish::Turning;
            self.action=Move::Circle;
            self.turn_time=1.8;
            self.side= -self.side;
            return;
        }
        if self.finish==Finish::Turning { self.finish=Finish::Spent; }

        // Big fish turn the opening cut into a sustained outward run. Without
        // this, jumpers could alternate leaps and rests for the entire fight
        // without ever testing the brake. Further runs fade with exhaustion.
        let strength=smooth(1.25,2.5,self.power);
        if strength>0.0 && self.stamina>0.42 && self.run_delay<=0.0 {
            self.action=Move::Run;
            self.turn_time=2.3+1.25*strength*self.stamina;
            self.run_delay=self.turn_time+4.0+rng.next()*3.0;
            return;
        }
        // A deep fish can make a surface pass once worked up into range.
        // Avoid climbing nearly vertical lines and shedding too much tension.
        let can_surface=self.finish==Finish::Fresh && self.stamina>0.42
            && self.jump_delay<=0.0 && self.slack<0.20 && depth>0.35
            && fish_depth<2.4_f32.min(self.reach*0.4);
        let chance=match kind {
            Style::Sprint=>0.75, Style::Dart=>0.62, Style::Jump=>0.32, _=>0.45,
        };
        if can_surface && rng.next()<chance {
            self.action=Move::Ascend;
            self.turn_time=1.65;
            self.jump_delay=3.0;
            if rng.next()<0.5 {self.side= -self.side;}
            return;
        }
        if self.action!=Move::Rest && rng.next()<0.26+0.60*(1.0-self.stamina) {
            self.action=Move::Rest;
            self.turn_time=0.36+rng.next()*0.48+0.88*(1.0-self.stamina);
            return;
        }
        if rng.next()<0.67 { self.side= -self.side; }
        self.action=if self.slack>0.4 {Move::Shake}
            else if can_jump && roll < if kind==Style::Jump{0.62}else if close{0.36}else{0.19} {Move::Rise}
            else if close && roll<0.66 {Move::Circle}
            else if depth>0.85 && roll<0.64 && matches!(kind,Style::Dive|Style::Heavy) {Move::Dive}
            else if roll>0.76 || (kind==Style::Dart && roll<0.30) {Move::Shake}
            else if roll>0.50 || kind==Style::Sprint {Move::Run}
            else {Move::Cut};
        self.turn_time=match self.action {
            Move::Shake=>0.95, Move::Rise=>1.6,
            Move::Circle=>1.55+rng.next()*1.1,
            _=>1.35+rng.next()*0.9+if kind==Style::Heavy{0.45}else{0.0},
        };
    }

    fn advance_move(&mut self,dt:f32,fish_depth:f32,depth:f32,rng:&mut Rng) {
        self.jump_delay-=dt;
        self.run_delay-=dt;
        self.turn_time-=dt;
        if self.action==Move::Air {return}
        if self.finish==Finish::Fresh && self.stamina<0.42 && self.reach<6.5 && fish_depth<1.6 {
            self.finish=Finish::Surfacing;
            self.action=if depth>0.45 && self.jump_delay<=0.0 {Move::Rise}else{Move::Shake};
            self.turn_time=1.55;
        }else if self.action==Move::Ascend && fish_depth<=0.10 {
            // A short charge buys slack. Bank across the angler before the
            // fish can outrun the reel, then take the line back underwater.
            if self.reach>4.0 && self.slack<0.15 && rng.next()<0.48 {
                self.action=Move::Rush;
                self.turn_time=0.32+0.10*rng.next();
            }else{
                self.action=Move::Skim;
                self.turn_time=0.85+0.65*rng.next();
            }
        }else if self.action==Move::Rush && (self.turn_time<=0.0 || self.slack>0.30) {
            self.action=Move::Skim;
            self.turn_time=0.60+0.40*rng.next();
        }else if self.action==Move::Skim && self.turn_time<=0.0 {
            self.action=Move::Dive;
            self.turn_time=1.05+0.40*rng.next();
            self.jump_delay=3.5+2.0*rng.next();
        }else if self.turn_time<=0.0 {self.choose_move(fish_depth,depth,rng);}
        if self.action==Move::Rise && fish_depth<=self.surface_clearance(depth)+0.07 {
            self.action=Move::Air;
            self.jump_delay=4.8;
            self.velocity.y=2.9+0.95*self.stamina+1.25*smooth(0.2,6.0,self.kg);
        }
    }

    // The handle can take up loose line freely. Once taut, outward thrust
    // and actual line extension both resist winding. Lowering the rod can
    // only recover an earlier loaded lift, and cannot bypass a stalled reel.
    fn wind_distance(&self,rate:f32,dt:f32,load:f32,thrust:f32)->f32 {
        if rate<=0.0 {return rate*dt}
        let contact=smooth(0.02,0.30,load);
        let resistance=load.max(contact*thrust);
        let leverage=1.0-smooth(0.28,REEL_STALL,resistance);
        let weight=smooth(0.38,1.85,self.power);
        let crank=rate*dt*(1.0-0.78*weight*contact);
        (crank+self.recovery*1.24)*leverage
    }
    pub fn break_risk(&self)->f32 { (self.overload/BREAK_TIME).clamp(0.0,1.0) }
    /// Reel is signed metres/second: positive winds in, negative pays out.
    /// The target is an independently moving fish, not a point attached to the rod.
    pub fn propose(&mut self,dt:f32,reel:f32,free_spool:bool,tip:Vec3,fish:Vec3,surface:f32,depth:f32,rng:&mut Rng)->Vec3 {
        self.surface_y=Some(surface);
        let tired=1.0-self.stamina;
        let clearance=self.surface_clearance(depth);
        self.advance_move(dt,surface-fish.y,depth,rng);
        let final_turn=matches!(self.finish,Finish::Surfacing|Finish::Turning);
        let energy=if final_turn{self.stamina.max(0.64)}else{self.stamina};
        let active=self.action!=Move::Rest;
        self.surge+=((if active{1.0}else{0.0})-self.surge)*super::easing(5.0,dt);
        let sprint=self.action.surface_run();
        self.beat+=dt*(6.0+13.0*energy+12.0*self.surge+if sprint{10.0*energy}else{0.0});
        let away=super::horizontal(fish-tip).normalize_or_zero();
        let across=away.cross(Vec3::Y)*self.side;
        let toward=(tip-fish).normalize_or_zero();
        let power=(0.78+0.98*self.power)*(0.43+0.57*energy)*(1.0-0.32*self.counter);
        let shake=if self.action==Move::Shake{(self.beat*0.67).sin()}else{0.0};
        let drive=match self.action {
            Move::Cut=>across*1.35+away*0.42,
            Move::Circle=>across*1.48+away*0.25,
            Move::Shake=>across*shake*1.45+away*(0.28+0.44*shake.abs()),
            Move::Ascend=>across*1.25+away*0.45,
            Move::Rush=>-away*0.74+across*0.67,
            Move::Skim=>across+away*0.12,
            Move::Run=>away*1.12+across*0.44,
            Move::Rest=>away*0.09+across*0.23,
            Move::Dive=>away*0.55+across*0.55,
            Move::Rise|Move::Air=>away*0.21+across*0.98,
        };
        // Speed across the line can be high even for a small fish. Keep
        // outward force tied to its power so the brake can still give line.
        let burst=energy*(1.0-0.40*self.counter);
        let mut swim=if sprint {
            let speed=1.65+burst*(2.45+0.65*self.power);
            drive*speed
        }else{
            let kick=match self.action {
                Move::Cut|Move::Circle|Move::Ascend=>1.45,
                Move::Run|Move::Dive=>0.90,
                _=>0.0,
            };
            (drive*power+across*(kick*burst)).clamp_length_max(5.25)
        };
        // A strong run can peel line even with a closed brake. With light
        // drag there must still be enough spool travel to ride out the run.
        swim-=away*(swim.dot(away)-2.55).max(0.0);
        let load=self.load_at(tip,fish);
        let outward=if self.action==Move::Air{self.velocity}else{swim};
        let pull=(-outward.dot(toward)).max(0.0);
        let thrust=pull*0.51+if self.action==Move::Dive{power*0.23}else{0.0};
        self.effort+=(energy*self.surge-self.effort)*super::easing(5.0,dt);
        self.shake=shake*smooth(0.03,0.38,load);
        let lateral=drive.dot(away.cross(Vec3::Y)).clamp(-1.0,1.0);
        self.pull_side+=(lateral*energy-self.pull_side)*super::easing(5.0,dt);
        let old=self.line_length;
        if let Some(fixed)=self.gear.fixed {
            // The off hand gathers slack and holds it lightly. A strong fish
            // pulls it back through the fingers; a beaten one is hand-lined in.
            if reel>0.0 && !free_spool {
                let beaten=smooth(0.40,0.25,self.stamina)*(1.0-smooth(0.40,0.80,load));
                let rate=0.9*(1.0-smooth(0.22,0.42,load)*(1.0-beaten));
                self.line_length=(old-rate*dt).max(HAND_LINE_MIN.min(old));
            }
            let hold=if free_spool{0.12}else{0.58};
            let slip=(self.load_at(tip,fish)-hold).max(0.0)*self.compliance();
            self.line_length=(self.line_length+slip.min(2.2*dt)).min(fixed);
        }else if free_spool {
            // Only one brake update per simulation step. The next fish move
            // can still increase load; never reset the line to the chord.
            self.line_length=light_drag_length(old,tip.distance(fish),self.max_distance,self.compliance(),dt);
        }else{
            let rate=reel.clamp(-super::HOLD_REEL_RATE,super::HOLD_REEL_RATE);
            let wind=self.wind_distance(rate,dt,load,thrust);
            self.line_length=(old-wind).clamp(0.15,self.max_distance);
            // Winding also palms the rim of a light click-pawl reel.
            let (brake,slip_rate)=if rate>0.0{(BRAKE,0.36)}else{(self.gear.brake,self.gear.slip)};
            let slip=(self.load_at(tip,fish)-brake).max(0.0)*self.compliance();
            // The closed brake has limited slip. A sustained run can
            // stretch the line faster than the brake can pay it out.
            self.line_length=(self.line_length+slip.min(slip_rate*dt)).min(self.max_distance);
        }
        self.line_rate=(old-self.line_length)/dt;
        let tension=self.load_at(tip,fish).min(1.6);
        // Retain lateral momentum under load. Even a tiring fish can circle
        // a taut line, especially during the last pass in front of the angler.
        let traction=toward*tension*self.gear.traction*(1.26+1.10*tired+0.66*self.counter+0.58*self.pump)
            /(0.93+self.power*0.19);
        let dive=match self.action {
            Move::Dive=>self.preferred_depth+1.35,
            Move::Rise|Move::Ascend=>-0.35,
            Move::Rush|Move::Skim=>0.015,
            Move::Circle|Move::Shake if self.preferred_depth<1.1=>0.015,
            Move::Cut if self.preferred_depth<0.65=>clearance*0.48,
            _=>self.preferred_depth,
        }.clamp(-0.35,(depth-0.04).max(clearance));
        let v=swim+traction+Vec3::Y*((surface-dive-fish.y)*3.0).clamp(-1.7,2.05);
        let previous=self.velocity;
        if self.action==Move::Air {
            self.velocity+=traction*dt-Vec3::Y*(9.81*dt);
        } else {
            self.velocity=self.velocity.lerp(v,super::easing(if sprint{10.0}else{6.0},dt));
        }
        // Cap yaw rate so a reversal curves the body through the turn
        // instead of flipping the mesh as its velocity crosses zero.
        let direction=super::horizontal(self.velocity).normalize_or_zero();
        if self.facing.length_squared()<0.5 {self.facing=direction;}
        if direction.length_squared()>0.5 && self.action!=Move::Air {
            let delta=self.facing.cross(direction).y.atan2(self.facing.dot(direction));
            self.facing=glam::Quat::from_rotation_y(delta.clamp(-5.5*dt,5.5*dt))*self.facing;
        }
        let turn=previous.cross(self.velocity).y/dt;
        self.bank+=(turn.clamp(-1.0,1.0)*0.55-self.bank)*super::easing(6.0,dt);
        let mut next=fish+self.velocity*dt;
        if self.action==Move::Air && next.y<=surface && self.velocity.y<0.0 {
            self.action=Move::Rest;
            self.turn_time=if self.finish==Finish::Surfacing{0.24}else{0.82};
            self.velocity.y= -1.5;
        }
        if self.action!=Move::Air {
            // Submerge gradually after a leap or a surface strike.
            let cover=if sprint || matches!(self.action,Move::Cut|Move::Circle|Move::Shake|Move::Rise|Move::Ascend){
                (clearance*0.14).min(0.035)
            }else{clearance};
            let limit=(surface-cover).max((fish.y-dt*1.35).min(surface));
            next.y=next.y.clamp(surface-(depth-0.02).max(clearance),limit);
        }
        let lift=self.line_rate.max(0.0)*0.68+self.pump*0.55+self.counter*0.35;
        if tension>0.22 {self.preferred_depth=(self.preferred_depth-dt*lift).max(clearance);}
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
        (0.65*smooth(0.74,1.0,self.tension)+0.35*self.break_risk()).max(self.break_risk())
    }
    pub fn slack_risk(&self)->f32 {
        (self.slack/ESCAPE_TIME).clamp(0.0,1.0)
    }
    pub fn bend_target(&self)->f32 {
        // Almost straight at zero load; pronounced flex even in the safe band.
        (0.012+0.48*self.tension.clamp(0.0,1.1)+0.045*self.surge*self.tension.clamp(0.0,1.0)).min(0.57)
    }
    pub fn resolve(&mut self,dt:f32,tip:Vec3,fish:Vec3,hand:Vec3,_rng:&mut Rng)->Outcome {
        self.distance=tip.distance(fish);
        let target=self.load_at(tip,fish);
        self.tension+=(target-self.tension)*(1.0-(-dt*12.0).exp());
        // Use the same excess line as the rendered sag. A large belly is
        // already loose even while the filtered rod tension is relaxing.
        let excess=(self.line_length-self.distance).max(0.0);
        let loose=excess>0.01 || (target<0.18 && self.tension<0.18);
        if loose {
            // Allow a brief turn or jump. Once contact has been lost for
            // longer, excess line and head shakes accelerate hook loss.
            let belly=smooth(0.04,1.10,excess);
            let shaking=if self.action==Move::Shake {0.55}else{0.0};
            let grace=(SLACK_GRACE-self.slack).clamp(0.0,dt);
            let exposed=dt-grace;
            let severity=1.4*belly+0.65*smooth(1.1,2.0,excess)+shaking;
            self.slack+=dt+exposed*severity;
            self.stamina=(self.stamina+exposed*(0.045+0.065*belly)).min(1.0);
            self.pump=0.0;
        } else if target>=0.25 && self.tension>=0.25 {
            // A flick of the rod cannot erase repeated losses of contact.
            self.slack=(self.slack-dt*1.05).max(0.0);
        }
        if !loose && (0.30..=0.80).contains(&self.tension) {
            let work=0.88-0.56*smooth(0.48,1.85,self.power)+0.86*self.counter+1.35*self.pump;
            self.stamina=(self.stamina-dt*work/self.stamina_max).max(0.0);
        }
        self.overload=if self.tension>1.0{self.overload+dt}else{(self.overload-dt*0.75).max(0.0)};
        // A short overload can be recovered from; there is time to see/hear
        // the rod strain before the line gives way.
        if self.overload>=BREAK_TIME{return Outcome::Snapped}
        if self.distance>self.max_distance+1.0{return Outcome::Escaped}
        if self.slack>=ESCAPE_TIME{return Outcome::Escaped}
        let horizontal=Vec3::new(fish.x-hand.x,0.0,fish.z-hand.z).length();
        // A close fish is not automatically landed. First exhaust it with
        // controlled pressure, then bring it close on a taut, safe line.
        // The horizontal reach exception permits landing off elevated piers.
        if !loose && self.finish==Finish::Spent && !matches!(self.action,Move::Air|Move::Rise) && self.stamina<=0.12 && (0.25..=0.85).contains(&self.tension) && self.line_length<=self.distance+0.1 &&
            (self.distance<1.2 || (horizontal<self.gear.land_reach && self.surface_y.is_none_or(|y|y-fish.y<=1.2))) {
            Outcome::Caught
        }else{Outcome::Fighting}
    }

}
#[derive(Clone,Copy,PartialEq,Eq)]
pub(super) enum Phase{Wait,Approach,Nibble,Take}
/// While waiting, `t` is a random amount of luck that `bite_rate` uses up, which
/// gives every moment the same chance of a bite. Afterwards it is in seconds.
pub(super) struct Bite{pub phase:Phase,t:f32,age:f32,technique:Technique,pulse:f32,nibbles:u32,pub species:usize,pub kg:f32,pub rig:Rig,
    /// The tackle is in a lake or a river, not the sea.
    pub fresh:bool,
    /// 1 for tackle riding as it should, less for a waterlogged fly.
    pub ride:f32}
impl Bite{
    fn luck(rng:&mut Rng)->f32{-(1.0-rng.next()*0.98).ln()}
    pub fn new(rng:&mut Rng)->Self{Self{phase:Phase::Wait,t:Self::luck(rng),age:0.0,technique:Technique::new(),pulse:0.0,nibbles:0,species:0,kg:0.0,rig:Rig::default(),fresh:false,ride:1.0}}
    /// A fly that lands softly is taken for food at first and then ignored; a
    /// line slapped on the water puts the fish down.
    pub fn presented(mut self,rig:Rig,quality:f32)->Self{
        self.rig=rig;
        self.technique.interest=0.9*quality.clamp(0.0,1.0);
        self.technique.alarm=0.8*(1.0-quality.clamp(0.0,1.0));
        self
    }
    // Preserve the rolled species whenever its size range fits. Otherwise use
    // the closest size class so a large debug fish has believable proportions.
    pub fn force_weight(&mut self,kg:f32) {
        let distance=|s:&Species| (kg-kg.clamp(s.kg[0],s.kg[1])).abs();
        if distance(&SPECIES[self.species])>0.0 {
            if let Some((i,_))=SPECIES.iter().enumerate().min_by(|(_,a),(_,b)|distance(a).total_cmp(&distance(b))){
                self.species=i;
            }
        }
        self.kg=kg;
    }
    /// Tackle movement caused by the player, in metres per second.
    pub fn work(&mut self,dt:f32,pull:f32,drop:f32,jig:bool) {
        if self.phase==Phase::Wait {self.technique.step(dt,pull,drop,jig);}
    }
    pub fn approaching(&self)->bool {self.phase==Phase::Approach || self.phase==Phase::Nibble && self.pulse<0.0}
    pub fn approach(&self)->f32 {
        // Enter once from outside. Between tentative bites the fish makes
        // shorter excursions, closing again before the next contact.
        if self.phase==Phase::Take {return 1.0}
        if self.phase==Phase::Approach {return 0.0}
        if self.pulse<0.0 {return smooth(-2.4,0.0,self.pulse)}
        1.0-0.48*smooth(0.8,1.7,self.pulse)*smooth(0.0,0.45,self.t)
    }
    // (bite splash, missed bite)
    pub fn step(&mut self,dt:f32,h:[f32;5],hour:f32,deep:f32,dip:&mut f32,rng:&mut Rng)->(bool,bool){
        if self.phase==Phase::Wait {
            // Current depth and habitat apply, not those at the splashdown.
            self.age+=dt;
            let rate=bite_rate(h,hour)*self.technique.appeal()*self.ride;
            // The approach comes out of the wait, so bites are no rarer for it.
            if self.age>self.rig.settle&&rate>0.0 {self.t-=dt/(1.0/rate-APPROACH_SECONDS).max(1.0);}
        }else{self.t-=dt;}
        match self.phase{Phase::Nibble=>{*dip=(self.pulse.clamp(0.0,1.0)*std::f32::consts::PI).sin().max(0.0)*0.45;self.pulse+=dt*3.2},Phase::Take=>*dip+=(1.4-*dip)*(1.0-(-dt*14.0).exp()),Phase::Wait|Phase::Approach=>*dip=(*dip-dt*3.0).max(0.0)}
        if self.t>0.0{return(false,false)}
        match self.phase{
            Phase::Wait=>{let Some(i)=pick(h,hour,deep,&self.rig,self.fresh,rng)else{self.t=Self::luck(rng);return(false,false)};self.species=i;let small=SPECIES[i].kg[0];self.kg=small+(roll(i,deep,rng)-small)*(1.0-0.4*self.rig.light);self.phase=Phase::Approach;self.nibbles=if self.rig.single_take{1}else{1+(rng.next()*3.0).floor() as u32};self.t=APPROACH_SECONDS;},
            Phase::Approach=>{self.phase=Phase::Nibble;self.t=1.45+rng.next()*0.8;self.pulse=-2.4;},
            Phase::Nibble=>{self.nibbles-=1;self.pulse=0.0;if self.nibbles>0{self.t=0.6+rng.next()*1.0;}else{self.phase=Phase::Take;self.t=(2.4-SPECIES[self.species].fight*0.5)*self.rig.window;return(true,false)}},
            Phase::Take=>{*self=Self::new(rng);return(false,true)}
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
        let large=&SPECIES[22];let small=&SPECIES[4];
        assert!(weight(large,habitat,12.0,1.0)>weight(large,habitat,12.0,0.0));
        assert!(weight(small,habitat,12.0,1.0)<weight(small,habitat,12.0,0.0));
        let mut a=Rng(123);let mut b=a;
        let shallow=roll(22,0.0,&mut a);let deep=roll(22,1.0,&mut b);
        assert!(deep>shallow && deep<=SPECIES[22].kg[1]);
    }
    fn worked(seconds:f32,jig:bool,motion:impl Fn(f32)->(f32,f32))->Technique{
        let mut t=Technique::new();let dt=1.0/60.0;
        for i in 0..(seconds/dt) as usize{let (pull,drop)=motion(i as f32*dt);t.step(dt,pull,drop,jig);}
        t
    }
    #[test]
    fn lift_drop_pause_attracts_and_thrashing_repels() {
        let jigging=|t:f32|match t%1.8{x if x<0.4=>(1.0,0.0),x if x<0.8=>(0.0,1.0),_=>(0.0,0.0)};
        assert!(worked(12.5,true,jigging).appeal()>3.0);
        let twitch=|t:f32|(if t%3.5<0.2{0.75}else{0.0},0.0);
        assert!(worked(17.0,false,twitch).appeal()>3.0);
        let steady=worked(12.0,true,|_|(1.3,0.0)).appeal();
        assert!(steady>1.0 && steady<1.5);
        assert!(worked(12.0,true,|t|(if t%0.4<0.2{1.3}else{0.0},0.0)).appeal()<0.5);
        assert_eq!(worked(12.0,false,|_|(0.0,0.0)).appeal(),1.0);
    }
    #[test]
    fn bites_need_habitat_and_a_short_settle() {
        for seed in 1..200 {
            let mut r=Rng(seed);let mut b=Bite::new(&mut r);let mut dip=0.0;
            for _ in 0..170 {b.step(1.0/60.0,[1.0;5],12.0,0.0,&mut dip,&mut r);}
            assert!(b.phase==Phase::Wait);
            for _ in 0..600 {b.step(1.0,[0.0;5],12.0,0.0,&mut dip,&mut r);}
            assert!(b.phase==Phase::Wait);
        }
    }
    #[test]
    fn a_bite_starts_with_an_approach() {
        for seed in 1..50 {
            let mut r=Rng(seed);let mut b=Bite::new(&mut r);let mut dip=0.0;
            let mut step=|b:&mut Bite,dip:&mut f32|b.step(1.0/60.0,[1.0;5],12.0,0.0,dip,&mut r);
            while b.phase==Phase::Wait {step(&mut b,&mut dip);}
            assert!(b.phase==Phase::Approach && b.kg>0.0);
            let mut seconds=0.0;
            while b.phase==Phase::Approach {assert!(b.approaching() && b.approach()==0.0 && dip==0.0);step(&mut b,&mut dip);seconds+=1.0/60.0;}
            assert!((seconds-APPROACH_SECONDS).abs()<0.1 && b.phase==Phase::Nibble && b.approaching());
        }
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
    fn each_tackle_draws_its_own_feeders() {
        use super::super::{line_cast::RodKind,species::Food,Tackle};
        let share=|rod:RodKind,tackle:Tackle,h:[f32;5],food:Food|{
            let mut r=Rng(7);let rig=rod.rig(tackle);
            (0..4000).filter(|_|pick(h,12.0,0.0,&rig,false,&mut r).is_some_and(|i|SPECIES[i].food==food)).count()
        };
        let top=lure_habitat(20.0,0.0);let mid=lure_habitat(20.0,2.0);
        assert!(share(RodKind::Tenkara,Tackle::Bobber,top,Food::Drift)>share(RodKind::Spin,Tackle::Bobber,top,Food::Drift));
        assert!(share(RodKind::Spin,Tackle::Bobber,top,Food::Graze)>share(RodKind::Fly,Tackle::Bobber,top,Food::Graze));
        let hunters=|rod|share(rod,Tackle::SinkingLure,mid,Food::Hunt);
        assert!(hunters(RodKind::Spin)>hunters(RodKind::Fly)&&hunters(RodKind::Fly)>hunters(RodKind::Tenkara));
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
        let mut r=Rng(9);let mut f=Fight::new(15,1.0,10.0,&mut r);
        let fish=Vec3::new(10.0,0.0,0.0);f.start_line(Vec3::ZERO,fish);
        let initial=f.load_at(Vec3::ZERO,fish);
        assert!(f.load_at(-Vec3::X*0.5,fish)>initial);
        assert!(f.load_at(Vec3::X*0.5,fish)<initial);
        let before=f.line_length;f.propose(1.0/60.0,-super::super::HOLD_REEL_RATE,false,Vec3::ZERO,fish,0.0,2.0,&mut r);
        assert!(f.line_length>before);
        assert!(f.load_at(Vec3::ZERO,fish)<initial);
    }
    #[test]
    fn fixed_line_never_pays_out_and_a_light_reel_does() {
        let fish=Vec3::new(5.5,0.0,0.0);let dt=1.0/60.0;
        let run=|gear:Gear,reel:f32|{
            let mut r=Rng(9);let mut f=Fight::new(15,1.0,5.5,&mut r);f.gear=gear;
            f.start_line(Vec3::ZERO,fish);f.line_length=f.line_length.min(5.0);
            let before=f.line_length;
            for _ in 0..60{f.propose(dt,reel,false,-Vec3::X,fish,0.0,2.0,&mut r);}
            (before,f.line_length)
        };
        let fixed=Gear{compliance:1.1,fixed:Some(5.5),..Gear::default()};
        assert!(run(fixed,0.0).1<=5.5);
        let light=Gear{compliance:0.7,brake:0.52,slip:1.9,..Gear::default()};
        let (before,free)=run(light,0.0);let (_,palmed)=run(light,0.9);
        assert!(free>before+0.5 && palmed<free);
    }
    #[test]
    fn fresh_fish_cannot_be_landed_by_reeling_nearby() {
        let mut r=Rng(9);let mut f=Fight::new(15,1.0,1.0,&mut r);
        let tip=Vec3::ZERO;let fish=Vec3::X;
        f.start_line(tip,fish);f.line_length=f.distance-0.55*f.compliance();
        f.tension=0.55;f.line_rate=1.3;
        assert!(f.resolve(1.0/60.0,tip,fish,tip,&mut r)==Outcome::Fighting);
        f.stamina=0.1;
        assert!(f.resolve(1.0/60.0,tip,fish,tip,&mut r)==Outcome::Fighting);
        f.finish=Finish::Spent;
        assert!(f.resolve(1.0/60.0,tip,fish,tip,&mut r)==Outcome::Caught);
    }
    #[test]
    fn tired_fish_surfaces_and_turns_before_landing() {
        let mut r=Rng(3);
        let mut f=Fight::new(22,20.0,4.0,&mut r);
        f.stamina=0.1;
        f.jump_delay=0.0;
        f.advance_move(0.016,0.1,3.0,&mut r);
        assert!(f.action==Move::Air && f.finish==Finish::Surfacing);
        f.action=Move::Rest;
        f.choose_move(0.1,3.0,&mut r);
        assert!(f.action==Move::Circle && f.finish==Finish::Turning);
        f.choose_move(0.1,3.0,&mut r);
        assert!(f.finish==Finish::Spent);
    }
    #[test]
    fn debug_weight_selects_a_matching_size_and_preserves_exact_mass() {
        let mut r=Rng(5);
        let mut b=Bite::new(&mut r);
        b.force_weight(25.25);
        assert_eq!(b.kg,25.25);
        let [lo,hi]=SPECIES[b.species].kg;
        assert!((lo..=hi).contains(&b.kg));
    }
    #[test]
    fn heavy_opening_run_breaks_an_untended_line_but_light_drag_saves_it() {
        for release in [false,true] {
            let mut rng=Rng(51);
            let tip=Vec3::Y*2.0;
            let mut fish=Vec3::new(20.0,-0.12,0.0);
            let mut f=Fight::new(22,25.0,tip.distance(fish),&mut rng);
            f.start_line(tip,fish);
            let mut outcome=Outcome::Fighting;
            for _ in 0..300 {
                let dt=1.0/60.0;
                fish=f.propose(dt,0.0,release,tip,fish,0.0,5.0,&mut rng);
                outcome=f.resolve(dt,tip,fish,Vec3::ZERO,&mut rng);
                if outcome!=Outcome::Fighting {break}
            }
            assert!(outcome==if release{Outcome::Fighting}else{Outcome::Snapped});
        }
    }
    #[test]
    fn reel_stalls_before_break_and_still_allows_payout() {
        let mut rng=Rng(3);
        let mut f=Fight::new(22,24.0,8.0,&mut rng);
        f.recovery=0.02;
        assert_eq!(f.wind_distance(1.3,0.02,0.86,0.0),0.0);
        assert_eq!(f.wind_distance(1.3,0.02,0.45,1.0),0.0);
        assert!(f.wind_distance(-0.7,0.02,1.2,1.0)<0.0);
        assert!(f.wind_distance(1.3,0.02,0.0,1.0)>0.0);
    }
    #[test]
    fn prolonged_slack_and_overload_fail_without_free_fatigue() {
        for (tension,expected) in [(0.0,Outcome::Escaped),(1.4,Outcome::Snapped)] {
            let mut r=Rng(9);let mut f=Fight::new(15,1.0,10.0,&mut r);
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
        let mut r=Rng(5);let mut f=Fight::new(15,1.0,10.0,&mut r);
        let tip=Vec3::ZERO;let fish=Vec3::X*10.0;
        f.line_length=11.0;f.tension=0.0;
        for _ in 0..24 {assert!(f.resolve(1.0/60.0,tip,fish,tip,&mut r)==Outcome::Fighting);}
        assert!(f.slack>0.35);
        f.line_length=10.0-0.55*f.compliance();f.tension=0.55;
        f.resolve(1.0/60.0,tip,fish,tip,&mut r);
        assert!(f.slack>0.35);
        for _ in 0..45 {assert!(f.resolve(1.0/60.0,tip,fish,tip,&mut r)==Outcome::Fighting);}
        assert!(f.slack<0.001);
        let safe_bend=f.bend_target();
        f.tension=0.92;
        assert!(f.strain()>0.0 && f.bend_target()>safe_bend);
        f.tension=0.0;
        assert!(f.bend_target()<safe_bend*0.1);
    }
    #[test]
    fn excess_line_accelerates_escape_and_restores_fish_energy() {
        let mut rng=Rng(4);
        for (extra,escaped) in [(0.03,false),(1.0,true)] {
            let mut f=Fight::new(15,1.0,10.0,&mut rng);
            f.line_length=10.0+extra;
            f.stamina=0.4;
            let mut outcome=Outcome::Fighting;
            for _ in 0..60 {
                outcome=f.resolve(1.0/60.0,Vec3::ZERO,Vec3::X*10.0,Vec3::ZERO,&mut rng);
                if outcome!=Outcome::Fighting {break}
            }
            assert_eq!(outcome==Outcome::Escaped,escaped);
            assert!(f.stamina>0.4);
        }
    }
    #[test]
    fn prolonged_slack_escape_has_a_predictable_limit() {
        let mut ticks=Vec::new();
        for seed in 1..33 {
            let mut r=Rng(seed);let mut f=Fight::new(15,1.0,10.0,&mut r);
            f.line_length=11.0;f.tension=0.0;
            let mut escaped=0;
            for i in 1..=220 {if f.resolve(1.0/60.0,Vec3::ZERO,Vec3::X*10.0,Vec3::ZERO,&mut r)==Outcome::Escaped{escaped=i;break;}}
            assert!((53..=59).contains(&escaped));ticks.push(escaped);
        }
        assert!(ticks.iter().all(|&n|n==ticks[0]));
    }
    #[test]
    fn opposing_a_cut_builds_control_and_a_pump_only_recovers_earned_line() {
        let mut r=Rng(11);
        let mut f=Fight::new(15,1.0,10.0,&mut r);
        f.side=1.0;
        f.tension=0.55;
        for _ in 0..30 {
            f.steer(1.0/60.0,(Vec3::X-Vec3::Z).normalize(),Vec3::X,false);
        }
        assert!(f.counter>0.9);
        f.steer(1.0/60.0,Vec3::X,Vec3::X,true);
        assert_eq!(f.recovery,0.0);
        f.steer(1.0/60.0,(Vec3::X+Vec3::Y).normalize(),Vec3::X,false);
        let earned=f.pump;
        f.steer(1.0/60.0,Vec3::X,Vec3::X,true);
        assert!(f.recovery>0.0 && f.recovery<=earned);
    }
    #[test]
    fn fish_is_not_attached_to_moving_tip() {
        let mut r=Rng(9);let mut f=Fight::new(15,1.0,10.0,&mut r);
        let fish=Vec3::new(10.0,-0.1,0.0);f.start_line(Vec3::ZERO,fish);
        let next=f.propose(1.0/60.0,0.0,false,-Vec3::X,fish,0.0,2.0,&mut r);
        assert!(next.distance(fish)<0.1);
    }
}
