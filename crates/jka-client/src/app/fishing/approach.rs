//! A biting fish on its way to a lure: ours, or one another player's client told us about.
//! The bite itself is decided elsewhere. This only shows where its fish comes from: a visible fish
//! that leaves its school when a suitable one is near, otherwise one that comes up out of the deep.
use super::*;
use crate::renderer::marine_fish::{DrawnBy,FishClaim,FishPick};
use std::{sync::atomic::{AtomicU64,Ordering},time::Duration};

/// From the bite being decided to the fish reaching the lure.
pub(super) const APPROACH_SECONDS:f32=5.0;
/// The renderer answers within a frame or two. After this the fish comes out of the deep.
const PICK_SECONDS:f32=0.25;
/// Another player's client does not say how the bite ended, so the fish gives up after this long.
const REMOTE_SECONDS:f32=APPROACH_SECONDS+12.0;
/// How long a caught fish stays missing from its school, and any other one.
pub(in crate::app) const CAUGHT_GONE:Duration=Duration::from_secs(240);
pub(super) const AWAY_GONE:Duration=Duration::from_secs(3);

/// The visible schools (`renderer/marine_fish/species.rs`) of each catchable fish, in the order of `SPECIES`.
const VISIBLE:[&[&str];SPECIES.len()]=[
    &["scribbledAngel"],
    &["majesticAngel"],
    &["bluefaceAngel"],
    &["goldflakeAngel"],
    &["flagfinAngel"],
    &["bluelineAngel"],
    &["queenslandAngel"],
    &["clarionAngel"],
    &["multibarredAngel"],
    &["queenAngel"],
    &["moorishIdol","idolShoal"],
    &["blackDurgon","durgonShoal"],
    &["orangespottedFilefish"],
    &["klunzingerWrasse","wrasseShoal"],
    &["redcoat","redcoatShoal"],
    &["queenParrot"],
    &["aweoweo","aweoweoShoal"],
    &["scrawledFilefish"],
    &["fireGoby"],
    &["banggaiCardinal","cardinalShoal"],
    &["boxfish"],
    &["mandarinfish"],
    &["napoleonWrasse"],
    &["OceanSunfish"],
    &["BlackSpotCleanerWrasse"],
    &["BogaFish"],
    &["BrownMarbledGrouper"],
    &["ClownFish"],
    &["OcellatedEagleRay"],
    &["RibbontailStingray"],
    &["ZebraShark"],
    &["AtlanticFootballfish"],
    &["BarreleyeFish"],
    &["Black-axilChromis"],
    &["BlackwedgedButterflyfish"],
    &["ChileanDevilRay"],
    &["ClownTriggerfish"],
    &["GreatBarracuda"],
    &["Hagfish"],
    &["JohnDory"],
    &["Lanternfish"],
    &["MailedButterflyfish"],
    &["OrangeRoughy"],
    &["Pilotfish"],
    &["QuoysParrotfish"],
    &["Remora"],
    &["RoyalAngelfish"],
    &["ScallopedHammerheadShark"],
    &["SilverChimaera"],
    &["SleeperShark"],
    &["Soldierfish"],
    &["SplendidAlfonsino"],
    &["SplitfinFlashlightfish"],
    &["SpottedSardinella"],
    &["SwellShark"],
    &["TitanTriggerfish"],
    &["TricolorParrotfish"],
    &["WhaleShark"],
    &["WhiteSpottedPufferfish"],
    &["WhitetipReefShark"],
];
/// The entry of `SPECIES` that a visible school belongs to.
pub(in crate::app) fn species_of(school:&str)->Option<usize>{VISIBLE.iter().position(|names|names.contains(&school))}
/// Fish that are away from their schools, with the time at which they are back.
#[derive(Default)]
pub(in crate::app) struct Claims(Vec<(FishClaim,Option<Instant>)>);
impl Claims{
    fn open(&mut self,species:usize,kg:f32,lure:Vec3)->u64{
        static NEXT:AtomicU64=AtomicU64::new(1);
        let now=Instant::now();
        self.0.retain(|c|c.1.is_none_or(|until|until>now));
        let id=NEXT.fetch_add(1,Ordering::Relaxed);
        let length=fish_length_cm(species,kg)*0.01;
        // No further than the fish can swim in time.
        let reach=((length*3.5).max(1.2)*APPROACH_SECONDS).min(14.0);
        self.0.push((FishClaim{id,names:VISIBLE[species],point:(lure*U).to_array(),reach,length,strike:None,drawn_by:DrawnBy::Claimant},None));
        id
    }
    /// For a spear: takes whichever catchable fish it meets, but no whale shark. Give it the way of the spear with `strike`.
    pub(in crate::app) fn open_strike(&mut self)->u64{
        static CATCHABLE:std::sync::LazyLock<Vec<&'static str>>=std::sync::LazyLock::new(||{
            let mut names=VISIBLE.concat();names.retain(|n|*n!="WhaleShark");names
        });
        let id=self.open(0,0.0,Vec3::ZERO);
        if let Some(c)=self.0.last_mut(){c.0.names=CATCHABLE.as_slice();c.0.strike=Some([[0.0;3];2]);c.0.drawn_by=DrawnBy::School(None);}
        id
    }
    /// The last stretch the spear went, in render units.
    pub(in crate::app) fn strike(&mut self,id:u64,from:Vec3,to:Vec3){
        if let Some(c)=self.0.iter_mut().find(|c|c.0.id==id){c.0.strike=Some([from.to_array(),to.to_array()]);}
    }
    pub(in crate::app) fn drawn_by(&mut self,id:u64,who:DrawnBy){
        if let Some(c)=self.0.iter_mut().find(|c|c.0.id==id){c.0.drawn_by=who;}
    }
    pub(in crate::app) fn release(&mut self,id:u64,after:Duration){
        if let Some(c)=self.0.iter_mut().find(|c|c.0.id==id){c.0.drawn_by=DrawnBy::Claimant;c.1=Some(Instant::now()+after);}
    }
    pub(super) fn release_all(&mut self){
        let until=Instant::now()+AWAY_GONE;
        for c in &mut self.0{c.1.get_or_insert(until);}
    }
    pub(in crate::app) fn live(&self)->impl Iterator<Item=&FishClaim>+'_{
        let now=Instant::now();
        self.0.iter().filter(move |c|c.1.is_none_or(|until|until>now)).map(|c|&c.0)
    }
}
/// Where an inspecting fish swims round the lure. `out` is 1 at the edge of its circle, 0 at the lure.
pub(super) fn orbit(lure:Vec3,angle:f32,out:f32,length:f32,surface:f32,depth:f32)->Vec3{
    let mut p=lure+Vec3::new(angle.cos(),0.0,angle.sin())*out*(0.52+length*0.45);
    p.y=lure.y.min(surface-(0.05+length*0.1).min(depth*0.6));
    p
}
/// Its velocity there, for the drawing.
pub(super) fn orbit_velocity(lure:Vec3,position:Vec3,angle:f32)->Vec3{
    horizontal(lure-position)*2.0+Vec3::new(-angle.sin(),0.0,angle.cos())*0.35
}
#[derive(Clone,Copy)]
struct Start{age:f32,point:Vec3,velocity:Vec3,kg:f32,schooling:bool}
#[derive(Clone,Copy)]
pub(super) struct Visitor{
    pub claim:u64,pub species:usize,pub kg:f32,
    pub position:Vec3,pub velocity:Vec3,
    /// It took the lure and the strike set the hook.
    pub hooked:bool,
    age:f32,start:Option<Start>,
}
impl Visitor{
    pub(super) fn new(claims:&mut Claims,species:usize,kg:f32,lure:Vec3)->Self{
        Self{claim:claims.open(species,kg,lure),species,kg,position:lure,velocity:Vec3::ZERO,hooked:false,age:0.0,start:None}
    }
    /// A visible fish answers. Too late once another is on its way.
    pub(super) fn accept(&mut self,pick:&FishPick){
        if pick.id!=self.claim||self.start.is_some(){return}
        let velocity=Vec3::from_array(pick.velocity)/U;
        // Schools place a fish by its middle, a line by the mouth.
        let point=Vec3::from_array(pick.point)/U+velocity.normalize_or_zero()*pick.length*0.5;
        let f=&SPECIES[self.species];
        let kg=(f.lw[0]*(pick.length*100.0).powf(f.lw[1])/1000.0).clamp(self.kg*0.25,self.kg*4.0);
        self.begin(Start{age:self.age,point,velocity,kg,schooling:true});
    }
    fn begin(&mut self,start:Start){self.position=start.point;self.velocity=start.velocity;self.start=Some(start);}
    pub(super) fn visible(&self)->bool{self.start.is_some()}
    pub(super) fn overdue(&self)->bool{self.age>REMOTE_SECONDS}
    fn progress(&self,start:&Start)->f32{((self.age-start.age)/(APPROACH_SECONDS-start.age).max(0.1)).clamp(0.0,1.0)}
    /// The visible fish and the bite rarely weigh the same: the difference is spread over the approach.
    pub(super) fn shown_kg(&self)->f32{self.start.as_ref().map_or(self.kg,|s|lerp(s.kg,self.kg,self.progress(s)))}
    pub(super) fn alpha(&self)->f32{
        self.start.as_ref().map_or(0.0,|s|if s.schooling{1.0}else{(self.age-s.age).clamp(0.0,1.0)})
    }
    /// Swims to its circle round the lure and then stays on it.
    pub(super) fn step(&mut self,world:&mut impl TraceWorld,lure:Vec3,angle:f32,out:f32,surface:f32,floor:f32,dt:f32){
        self.age+=dt;
        let length=fish_length_cm(self.species,self.kg)*0.01;
        if self.start.is_none()&&self.age>=PICK_SECONDS{
            let point=from_the_deep(world,lure,length,surface,floor,self.claim);
            self.begin(Start{age:self.age,point,velocity:Vec3::ZERO,kg:self.kg,schooling:false});
        }
        let Some(start)=self.start else{return};
        let target=orbit(lure,angle,out,length,surface,surface-floor);
        let u=self.progress(&start);
        let mut next=target;
        if u<1.0{
            let time=(APPROACH_SECONDS-start.age).max(0.1);
            let distance=start.point.distance(target);
            // Leave in the direction it was already swimming, arrive facing the lure.
            let leave=(start.velocity*time).clamp_length_max(distance);
            let arrive=orbit_velocity(lure,target,angle).normalize_or_zero()*distance*0.5;
            let (u2,u3)=(u*u,u*u*u);
            next=start.point*(2.0*u3-3.0*u2+1.0)+leave*(u3-2.0*u2+u)+target*(3.0*u2-2.0*u3)+arrive*(u3-u2);
            let top=surface-0.06;
            next.y=next.y.clamp((floor+0.05).min(top),top);
        }
        if dt>0.0{
            let velocity=if u<1.0{(next-self.position)/dt}else{orbit_velocity(lure,next,angle)};
            self.velocity=self.velocity.lerp(velocity,easing(8.0,dt));
        }
        self.position=next;
    }
    /// Another player's fish: keeps circling, closing in on the lure and backing off again.
    pub(super) fn step_remote(&mut self,world:&mut impl TraceWorld,lure:Vec3,surface:f32,floor:f32,dt:f32){
        let near=(self.age-APPROACH_SECONDS).max(0.0);
        self.step(world,lure,self.age*2.15,0.55+0.45*(near*1.6).cos(),surface,floor,dt);
    }
    /// The same fish turning away from the lure, if it was ever seen.
    pub(super) fn leaver(&self,lure:Vec3)->Option<Leaver>{
        self.start?;
        let away=horizontal(self.position-lure).normalize_or_zero();
        let away=(away+horizontal(self.velocity)*0.4).normalize_or(Vec3::X);
        Some(Leaver{species:self.species,kg:self.shown_kg(),position:self.position,velocity:away*1.65-Vec3::Y*0.35,age:0.0})
    }
}
/// A point in open water below and to the side of the lure, for a fish that no visible one stands in for.
fn from_the_deep(world:&mut impl TraceWorld,lure:Vec3,length:f32,surface:f32,floor:f32,seed:u64)->Vec3{
    let distance=(4.5+length*2.0).min(7.0);
    let drop=((lure.y-floor)*0.7).clamp(0.0,2.5);
    let from=Vec3::new(lure.x,lure.y.min(surface-0.1),lure.z);
    let turn=(seed%64) as f32*2.4;
    let mut best=(0.0,from);
    for i in 0..8{
        let angle=turn+i as f32*std::f32::consts::FRAC_PI_4;
        let to=from+Vec3::new(angle.cos()*distance,-drop,angle.sin()*distance);
        let hit=trace(world,from,to,SOLID|BAD_LIQUID);
        if hit.start_solid!=0||hit.all_solid!=0{continue}
        if hit.fraction>best.0{best=(hit.fraction,from.lerp(to,hit.fraction*0.92));}
        if best.0>=1.0{break}
    }
    best.1
}
/// A fish that lost interest: swims off and fades.
pub(super) struct Leaver{pub species:usize,pub kg:f32,pub position:Vec3,pub velocity:Vec3,pub age:f32}
impl Leaver{
    const LIFE:f32=1.4;
    pub(super) fn step(&mut self,dt:f32)->bool{self.age+=dt;self.position+=self.velocity*dt;self.age<Self::LIFE}
    pub(super) fn alpha(&self)->f32{((Self::LIFE-self.age)/0.8).clamp(0.0,1.0)}
}
impl Fishing{
    pub(super) fn accept_fish(&mut self,pick:&FishPick){if let Some(v)=self.visitor.as_mut(){v.accept(pick);}}
    pub(super) fn advance_visitor(&mut self,world:&mut impl TraceWorld,dt:f32){
        let Some((species,kg))=self.bite.as_ref().filter(|b|b.phase==Phase::Approach).map(|b|(b.species,b.kg))else{return};
        let Some(w)=self.water else{return};
        if self.visitor.is_none(){
            self.visitor=Some(Visitor::new(&mut self.claims,species,kg,self.bobber));
            let [a,b]=SPECIES[species].kg;
            self.fish_signal=crate::emote_net_codec::fish_approach_id(species,(kg-a)/(b-a));
        }
        let (lure,angle,surface)=(self.bobber,self.t*2.15,w.height+self.wave_offset);
        if let Some(v)=self.visitor.as_mut(){
            v.step(world,lure,angle,1.0,surface,w.height-w.depth,dt);
            self.fish_pos=v.position;
        }
    }
    /// The bite is over: back to its school, or on the hook.
    pub(super) fn settle_visitor(&mut self){
        let Some(v)=self.visitor.as_mut()else{return};
        if self.bite.is_some(){return}
        if self.fight.is_some(){v.hooked=true;return}
        let v=*v;self.visitor=None;
        self.claims.release(v.claim,if v.hooked&&self.state==State::Landing{CAUGHT_GONE}else{AWAY_GONE});
        // A hooked fish that got away was already let go by the fight.
        if !v.hooked&&v.visible(){self.escape_fish(v.species,v.shown_kg(),self.fish_pos,v.velocity);}
    }
}
impl App{
    pub(in crate::app) fn accept_fish(&mut self,pick:FishPick){
        self.fishing.accept_fish(&pick);self.spearfishing.accept_fish(&pick);self.remote_fishing.accept_fish(&pick);
    }
    /// Visible fish that our own or another player's line has drawn away.
    pub(in crate::app) fn fish_claims(&self)->Arc<Vec<FishClaim>>{
        Arc::new(self.fishing.claims.live().chain(self.remote_fishing.claims.live()).chain(self.spearfishing.claims().live()).cloned().collect())
    }
    /// The number every client of this server and map shares.
    pub(in crate::app) fn fish_seed(&self)->Option<u32>{
        let system=self.game_session.as_ref()?.decoder.configstrings.get(&1)?;
        jka_protocol::commands::info_value(system,b"sv_serverid").map(|id|jka_protocol::commands::atoi(id) as u32)
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    struct Open;
    impl TraceWorld for Open{
        fn trace(&mut self,q:TraceQuery)->jka_movement::TraceResult{
            jka_movement::TraceResult::clear(q.end)
        }
        fn point_contents(&mut self,_:[f32;3],_:i32)->i32{WATER}
    }
    fn waiting(claims:&mut Claims)->Visitor{Visitor::new(claims,22,4.0,Vec3::new(3.0,-1.0,2.0))}
    #[test]
    fn a_visible_fish_swims_from_its_school_to_the_lure(){
        let mut claims=Claims::default();let mut v=waiting(&mut claims);
        assert!(claims.live().any(|c|c.id==v.claim&&c.names==["napoleonWrasse"]));
        let from=Vec3::new(10.0,-3.0,2.0);
        let pick=FishPick{id:v.claim,species:"napoleonWrasse",point:(from*U).to_array(),velocity:[0.0,0.0,U*0.5],length:0.5};
        v.accept(&FishPick{id:v.claim+1000,..pick});
        assert!(!v.visible());
        v.accept(&pick);
        assert!(v.visible()&&v.position.distance(from)<0.3&&v.alpha()==1.0);
        let lure=Vec3::new(3.0,-1.0,2.0);
        let mut world=Open;
        let (mut last,mut fastest)=(v.position,0.0_f32);
        for i in 0..310{
            v.step(&mut world,lure,i as f32*STEP*2.15,1.0,0.0,-8.0,STEP);
            fastest=fastest.max(v.position.distance(last)/STEP);last=v.position;
            assert!(v.position.y<0.0);
        }
        assert!(v.position.distance(lure)<1.0&&fastest<6.0);
        assert_eq!(v.shown_kg(),4.0);
    }
    #[test]
    fn a_strike_takes_every_catchable_school(){
        let mut claims=Claims::default();let id=claims.open_strike();
        claims.strike(id,Vec3::ZERO,Vec3::X);
        let c=claims.live().next().unwrap();
        assert!(c.strike==Some([[0.0;3],[1.0,0.0,0.0]])&&c.names.iter().all(|n|species_of(n).is_some())&&c.names.contains(&"idolShoal"));
    }
    #[test]
    fn a_released_fish_goes_back_and_a_caught_one_stays_away(){
        let mut claims=Claims::default();let (a,b)=(waiting(&mut claims),waiting(&mut claims));
        claims.release(a.claim,Duration::ZERO);claims.release(b.claim,CAUGHT_GONE);
        claims.release_all();
        assert_eq!(claims.live().map(|c|c.id).collect::<Vec<_>>(),[b.claim]);
    }
}
