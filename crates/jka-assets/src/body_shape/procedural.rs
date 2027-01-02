//! Automatic, bind-space body shaping for humanoid Ghoul2 meshes.
//!
//! No vertex, topology or model-name dependency: joints and vertices are
//! transformed from the model's OWN bind pose. Flesh is measured displacements
//! (see `shapes.rs`). Age changes proportions below neutral and posture above it.
use super::shapes::{add, displace_lod, mul, Joints, Tissue, WeldedMesh};
use super::{dot, sub, BodyShapeParams};
use crate::ghoul2::{GlaAnimation, GlmModel, GlmSurface, GlmVertex, GlmWeight};
use crate::source1_rig::{FaceLandmarks, SourceJiggleBinding};
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Region { Torso, LeftArm, RightArm, LeftLeg, RightLeg, Head }

fn bone_name(name: &str) -> String {
    name.chars().filter(|c| c.is_ascii_alphanumeric()).flat_map(char::to_lowercase).collect()
}
fn landmark(bones: &GlaAnimation, names: &[&str]) -> Option<usize> {
    bones.skeleton.iter().position(|b| {
        let name = bone_name(&b.name);
        names.iter().any(|pattern| name == *pattern || name.ends_with(pattern))
    })
}
fn side(name: &str) -> Option<bool> {
    // true = left; never infer a side from a generic midline bone.
    if name.starts_with('l') || name.contains("left") || name.contains("bip01l") { Some(true) }
    else if name.starts_with('r') || name.contains("right") || name.contains("bip01r") { Some(false) }
    else { None }
}
fn region(name: &str) -> Region {
    let n = bone_name(name);
    if ["face", "cranium", "jaw", "eye", "brow", "lip", "head", "tongue"].iter().any(|s| n.contains(s)) {
        return Region::Head;
    }
    let arms = ["humerus", "radius", "hand", "wrist", "forearm", "upperarm", "finger", "thumb", "metacarpal", "hangtagbone"];
    let legs = ["femur", "tibia", "talus", "tarsal", "thigh", "calf", "shin", "foot", "toe", "tail"];
    // JKA names digits l_d1_j1 etc. Do not confuse other bone prefixes.
    if n == "mc5" { return Region::LeftArm; }
    if n == "mc7" { return Region::RightArm; }
    if arms.iter().any(|s| n.contains(s)) || n.starts_with("ld") || n.starts_with("rd") {
        return match side(&n) { Some(true) => Region::LeftArm, Some(false) => Region::RightArm, None => Region::Torso };
    }
    if legs.iter().any(|s| n.contains(s)) {
        return match side(&n) { Some(true) => Region::LeftLeg, Some(false) => Region::RightLeg, None => Region::Torso };
    }
    Region::Torso
}
fn dist(a: [f32;3], b: [f32;3]) -> f32 { dot(sub(a,b),sub(a,b)).sqrt() }
fn nearest_radial(p:[f32;3], a:[f32;3], b:[f32;3]) -> [f32;3] {
    let axis=sub(b,a);
    let t=(dot(sub(p,a),axis)/dot(axis,axis).max(1e-6)).clamp(0.0,1.0);
    sub(p,add(a,mul(axis,t)))
}
fn limb_radial(p: [f32; 3], a: [f32; 3], b: [f32; 3], c: [f32; 3]) -> [f32; 3] {
    let first = nearest_radial(p, a, b);
    let second = nearest_radial(p, b, c);
    if dot(first, first) <= dot(second, second) { first } else { second }
}

fn ramp(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn wrist_share(p: [f32; 3], elbow: [f32; 3], wrist: [f32; 3]) -> f32 {
    let forearm = sub(wrist, elbow);
    ramp(1.0 + dot(sub(p, wrist), forearm) / (0.18 * dot(forearm, forearm)).max(1e-5))
}

/// One uniform correction for the entire bind pose, including every LOD.
struct StatureFit {
    origin: [f32; 3],
    scale: f32,
    sole_z: f32,
}

impl StatureFit {
    fn apply(&self, p: [f32; 3]) -> [f32; 3] {
        let target = [self.origin[0], self.origin[1], self.sole_z];
        add(target, mul(sub(p, self.origin), self.scale))
    }
}

/// The skeleton supplies landmarks; no model names, precomputed blendshapes or
/// fixed vertex indices are used. A Source rig converted to Ghoul2 qualifies by
/// exactly the same test as a retail/custom GLM.
struct Anatomy {
    original: Vec<[f32;3]>,
    kinds: Vec<Region>,
    pelvis:[f32;3], neck:[f32;3], head:[f32;3],
    shoulders:[[f32;3];2], elbows:[[f32;3];2], wrists:[[f32;3];2],
    hips:[[f32;3];2], knees:[[f32;3];2], ankles:[[f32;3];2],
    ground:f32,
    params:BodyShapeParams,
}
impl Anatomy {
    fn build(glm:&GlmModel, gla:&GlaAnimation, native:Option<&[[f32;3]]>, params:BodyShapeParams) -> Option<Self> {
        if glm.num_bones < 20 || gla.skeleton.len() < glm.num_bones || glm.lods.is_empty() ||
            native.is_some_and(|p|p.len()!=gla.skeleton.len()) { return None; }
        let p:Vec<_> = gla.skeleton.iter().enumerate().map(|(i,b)| {
            native.map_or_else(|| std::array::from_fn(|j|b.base_pose[j][3]), |v|v[i])
        }).collect();
        let get = |names:&[&str]| landmark(gla,names).map(|i|p[i]);
        let pelvis = get(&["pelvis", "hips"])?;
        let chest = get(&["thoracic", "spine2", "chest", "upperchest"])?;
        let neck = get(&["cervical", "neck"]).unwrap_or(chest);
        let head = get(&["cranium", "head"])?;
        let shoulders = [get(&["lhumerus", "leftupperarm", "lupperarm"])?,get(&["rhumerus", "rightupperarm", "rupperarm"])?];
        let elbows = [get(&["lradius", "leftforearm", "lforearm"])?,get(&["rradius", "rightforearm", "rforearm"])?];
        let wrists = [get(&["lhand", "lefthand"])?,get(&["rhand", "righthand"])?];
        let hips = [get(&["lfemuryz", "leftthigh", "lthigh"])?,get(&["rfemuryz", "rightthigh", "rthigh"])?];
        let knees = [get(&["ltibia", "leftcalf", "lcalf"])?,get(&["rtibia", "rightcalf", "rcalf"])?];
        let ankles = [get(&["ltalus", "leftfoot", "lfoot"])?,get(&["rtalus", "rightfoot", "rfoot"])?];
        let mesh_ground = glm.lods[0].surfaces.iter().flat_map(|s|s.vertices.iter())
            .map(|v|v.position[2]).filter(|z|z.is_finite()).fold(f32::INFINITY,f32::min);
        // Meshes can include dangling capes, ornaments or sheathed equipment;
        // do not let their lowest vertex redefine the character's foot plane.
        let ankle_z=ankles[0][2].min(ankles[1][2]);
        let leg_len=(pelvis[2]-ankle_z).max(1.0);
        let ground=mesh_ground.clamp(ankle_z-0.3*leg_len, ankle_z-0.05*leg_len);
        if !ground.is_finite() || p.iter().flatten().any(|x|!x.is_finite()) ||
            !(head[2]>chest[2] && chest[2]>pelvis[2] && pelvis[2]>ground+1.0) ||
            !(ankles[0][2]<pelvis[2] && ankles[1][2]<pelvis[2]) ||
            dist(shoulders[0],shoulders[1])<2.0 || dist(hips[0],hips[1])<2.0 ||
            dist(shoulders[0],elbows[0])<2.0 || dist(hips[0],knees[0])<2.0 { return None; }
        Some(Self { original:p, kinds:gla.skeleton.iter().map(|b|region(&b.name)).collect(),
            pelvis,neck,head,shoulders,elbows,wrists,hips,knees,ankles,ground,params:params.clamped() })
    }
    fn joint_changes(&self) -> bool {
        let p = self.params;
        p.height != 0.5 || p.age != 0.5 || p.shoulders != 0.5 || p.hands != 0.5 || p.feet != 0.5 || p.head != 0.5
    }
    // Ratios measured from Vitruvian Age_Baby by scripts/measure_body_age.py.
    // Apply them around this rig's joints. Absolute donor displacements would
    // carry over its bind pose and move the feet off the ground.
    fn young_scale(&self, ratio: f32) -> f32 {
        1.0 + (ratio - 1.0) * self.params.young_share()
    }
    fn height_scales(&self) -> [f32;4] { // leg, torso, head, arm
        let height=(self.params.height-0.5)*2.0;
        [1.0+0.28*height, 1.0+0.23*height, 1.0+0.04*height, 1.0+0.20*height]
    }
    fn scales(&self) -> [f32;4] {
        let [leg, torso, head, arm] = self.height_scales();
        [
            leg * self.young_scale(0.2454),
            torso * self.young_scale(0.2936),
            head * self.young_scale(0.3843),
            arm * self.young_scale(0.2635),
        ]
    }
    fn map_z(&self,z:f32) -> f32 {
        self.map_z_with(z, self.scales())
    }
    fn map_z_with(&self, z: f32, [leg, torso, head, _]: [f32; 4]) -> f32 {
        let hip=self.pelvis[2];let base=self.ground;
        if z<=hip { base+(z-base)*leg }
        else if z<=self.neck[2] { base+(hip-base)*leg+(z-hip)*torso }
        else { base+(hip-base)*leg+(self.neck[2]-hip)*torso+(z-self.neck[2])*head }
    }
    /// Keep the sole and crown where Height alone would put them. Measure
    /// after the baked contour and skin weights, before moving the pivots.
    fn young_stature(&self, lod: &crate::ghoul2::GlmLod, mesh: &WeldedMesh,
        field: &[[f32; 3]], visible: &dyn Fn(usize) -> bool) -> StatureFit {
        let height = self.height_scales();
        let ankle = self.ankles[0][2].min(self.ankles[1][2]);
        let mut sole = [f32::INFINITY; 2];
        let mut crown = [self.map_z(self.head[2]), self.map_z_with(self.head[2], height)];
        for (surface, ids) in lod.surfaces.iter().zip(&mesh.ids) {
            if !visible(surface.surface_index) { continue; }
            for (v, &id) in surface.vertices.iter().zip(ids) {
                let z = v.position[2];
                if z > ankle && z < self.head[2] { continue; }
                // Exclude equipment and dangling clothes bound to the trunk.
                let kind = v.weights.iter().max_by(|a,b| a.weight.total_cmp(&b.weight))
                    .and_then(|w| surface.bone_references.get(w.local_bone_index))
                    .and_then(|&bone| self.kinds.get(bone)).copied();
                let shaped = z + field[id as usize][2];
                match kind {
                    Some(Region::Head) if z >= self.head[2] => {
                        crown[0] = crown[0].max(shaped);
                        crown[1] = crown[1].max(self.map_z_with(z, height));
                    }
                    Some(side @ (Region::LeftLeg | Region::RightLeg)) if z <= ankle => {
                        // Height stretches the leg centreline and carries the foot rigidly.
                        let i = usize::from(side == Region::RightLeg);
                        let radial = limb_radial(v.position, self.hips[i], self.knees[i], self.ankles[i]);
                        sole[0] = sole[0].min(shaped);
                        sole[1] = sole[1].min(z + (z - radial[2] - self.ground) * (height[0] - 1.0));
                    }
                    _ => {}
                }
            }
        }
        if !sole[0].is_finite() || crown[0] <= sole[0] || crown[1] <= sole[1] {
            // Partial models can lack feet. Use the skeleton's ground plane.
            sole = [self.ground; 2];
        }
        StatureFit {
            origin: [self.pelvis[0], self.pelvis[1], sole[0]],
            scale: (crown[1] - sole[1]) / (crown[0] - sole[0]),
            sole_z: sole[1],
        }
    }
    fn core(&self,p:[f32;3]) -> [f32;3] {
        let z = self.map_z(p[2]);
        if !self.params.is_young() { return [p[0], p[1], z]; }
        let hips = (self.hips[0][2] + self.hips[1][2]) * 0.5;
        let shoulders = (self.shoulders[0][2] + self.shoulders[1][2]) * 0.5;
        let t = ((p[2] - hips) / (shoulders - hips).max(1e-4)).clamp(0.0, 1.0);
        let width = self.young_scale(0.3251 + (0.2438 - 0.3251) * t);
        [
            self.pelvis[0] + (p[0] - self.pelvis[0]) * width,
            self.pelvis[1] + (p[1] - self.pelvis[1]) * self.young_scale(0.4018),
            z,
        ]
    }
    /// Forward bend of an old back at a height of the authored body, growing
    /// from the waist to the skull.
    fn stoop(&self,z:f32) -> [f32;3] {
        let elder = self.params.elder();
        if elder == 0.0 { return [0.;3]; }
        let torso=self.head[2]-self.pelvis[2];
        let t=((z-self.pelvis[2]-0.12*torso)/(0.88*torso)).clamp(0.0,1.0);
        [0.,-0.125*elder*torso*t.powf(1.8),-0.035*elder*torso*t.powf(1.5)]
    }
    fn map(&self,p:[f32;3], r:Region) -> [f32;3] {
        // Limbs and head follow the back as a whole.
        let bend=self.stoop(match r {
            Region::LeftArm => self.shoulders[0][2],
            Region::RightArm => self.shoulders[1][2],
            Region::LeftLeg|Region::RightLeg => self.pelvis[2],
            Region::Head => self.head[2],
            Region::Torso => p[2],
        });
        let mut mapped = self.stretch(p, r);
        // The donor shoulder morph primarily changes the shoulder cap. Carry
        // each whole arm with the wider frame, tapering into the upper chest.
        if self.params.shoulders != 0.5 {
            let mid = (self.shoulders[0][0] + self.shoulders[1][0]) * 0.5;
            let lateral = match r {
                Region::LeftArm => self.shoulders[0][0] - mid,
                Region::RightArm => self.shoulders[1][0] - mid,
                Region::Torso => {
                    let top = (self.shoulders[0][2] + self.shoulders[1][2]) * 0.5;
                    let h = (top - self.pelvis[2]).max(1e-4);
                    let t = (p[2] - top) / h;
                    (p[0] - mid) * ramp(1.0 + t / 0.55) * ramp(1.0 - t / 0.20)
                }
                _ => 0.0,
            };
            mapped[0] += lateral * 0.08 * (2.0 * self.params.shoulders - 1.0) * self.young_scale(0.2438);
        }
        // Uniform part of Vitruvian Hands_Size and Legs_FeetSize. The bake
        // removes these fitted scales from the per-vertex residuals.
        match r {
            Region::LeftArm | Region::RightArm if self.params.hands != 0.5 => {
                let i = usize::from(r == Region::RightArm);
                let share = wrist_share(p, self.elbows[i], self.wrists[i]);
                let scale = self.height_scales()[3] * self.young_scale(0.3742);
                let amount = 0.168 * (2.0 * self.params.hands - 1.0);
                mapped = add(mapped, mul(sub(p, self.wrists[i]), amount * share * scale));
            }
            Region::LeftLeg | Region::RightLeg if self.params.feet != 0.5 => {
                let i = usize::from(r == Region::RightLeg);
                let [x, y, z] = self.ankles[i];
                let shin = (self.knees[i][2] - z).max(1e-4);
                let share = ramp(1.0 - (p[2] - z) / (0.3 * shin));
                let amount = 0.283 * (2.0 * self.params.feet - 1.0);
                let offset = sub(p, [x, y, self.ground]);
                mapped = add(mapped, mul(offset, amount * share * self.young_scale(0.2454)));
            }
            _ => {}
        }
        add(mapped,bend)
    }
    fn stretch(&self,p:[f32;3], r:Region) -> [f32;3] {
        match r {
            Region::LeftArm|Region::RightArm => {
                let i=usize::from(r==Region::RightArm);
                let origin=self.shoulders[i];
                let old=sub(p,origin);
                let new=self.core(origin);
                let scale=self.scales()[3];
                // Centerline deformation applies to the shoulder; whole limb
                // follows at the original angle with updated length.
                let stretched = add(new, mul(old, scale));
                if !self.params.is_young() { return stretched; }
                let radial = limb_radial(p, origin, self.elbows[i], self.wrists[i]);
                let thickness = self.young_scale(0.3742) / self.young_scale(0.2635);
                add(stretched, mul(radial, scale * (thickness - 1.0)))
            }
            Region::LeftLeg|Region::RightLeg => {
                let i=usize::from(r==Region::RightLeg);
                let origin=self.hips[i];
                let radial=limb_radial(p,origin,self.knees[i],self.ankles[i]);
                // Lengthen the rest centerline along its authored directions.
                // A Z-only stretch changes the bind splay angle while keeping
                // the stock inward walking rotations, making the feet cross.
                // Preserve the radial offset so height does not inflate legs
                // or feet; beyond the ankle, the whole foot follows its pivot.
                let center=sub(p,radial);
                let shift=sub(self.core(origin),origin);
                let stretched = add(p,add(shift,mul(sub(center,origin),self.scales()[0]-1.0)));
                if !self.params.is_young() { return stretched; }
                // Below the ankle scale the foot with the leg length, so the
                // sole stays on the bind ground at the authored height.
                let shin = (self.knees[i][2] - self.ankles[i][2]).max(1e-4);
                let t = ((p[2] - self.ankles[i][2]) / (0.25 * shin)).clamp(0.0, 1.0);
                let radius = 0.2454 + (0.3221 - 0.2454) * t;
                add(stretched, mul(radial, self.young_scale(radius) - 1.0))
            }
            Region::Head => {
                let skull=self.head;
                let origin=self.core(skull);
                let s=self.scales()[2]*self.params.head_scale();
                let old=sub(p,skull);
                add(origin,[old[0]*s,old[1]*s,old[2]*s])
            }
            Region::Torso => self.core(p),
        }
    }
    /// Joints in the segment order of `shapes.bin`.
    fn segment_joints(&self) -> Joints {
        let hip=[self.pelvis[0],self.pelvis[1],0.5*(self.hips[0][2]+self.hips[1][2])];
        let limbs=|i:usize| [
            (self.shoulders[i],Some(self.elbows[i])),(self.elbows[i],Some(self.wrists[i])),(self.wrists[i],None),
            (self.hips[i],Some(self.knees[i])),(self.knees[i],Some(self.ankles[i])),(self.ankles[i],None),
        ];
        let (left,right)=(limbs(0),limbs(1));
        std::array::from_fn(|i| match i {
            0 => (hip,Some(self.neck)),
            1 => (self.head,None),
            2..=7 => left[i-2],
            _ => right[i-8],
        })
    }
}

/// All models with usable humanoid anatomy are eligible, regardless of paths or
/// whether a matching `.bodyshape` bundle was generated.
pub fn supports(glm:&GlmModel,gla:&GlaAnimation,native:Option<&[[f32;3]]>)->bool {
    Anatomy::build(glm,gla,native,BodyShapeParams::default()).is_some()
}

/// Part of a body under the pointer, for picking its slider.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BodyArea { Head, Shoulder, Chest, Back, Stomach, Side, Hips, Seat, Arm, Hand, Thigh, LowerLeg, Foot }

/// Finds the part of a body that bind-pose points belong to.
pub struct BodyAreas(Anatomy);

impl BodyAreas {
    /// `joints` are the shaped rest joints, `None` for the skeleton's own.
    pub fn new(glm:&GlmModel,gla:&GlaAnimation,joints:Option<&[[f32;3]]>)->Option<Self> {
        Anatomy::build(glm,gla,joints,BodyShapeParams::default()).map(Self)
    }

    /// `bone` is the point's strongest skin weight.
    pub fn at(&self,bone:usize,p:[f32;3])->BodyArea {area_at(&self.0,bone,p)}
}

fn area_at(shape:&Anatomy,bone:usize,p:[f32;3])->BodyArea {
    let hip=0.5*(shape.hips[0][2]+shape.hips[1][2]);
    let torso=(shape.neck[2]-hip).max(1e-3);
    let up=(p[2]-hip)/torso;
    // Hair and other added bones have no region of their own.
    let kind=shape.kinds.get(bone).copied()
        .unwrap_or(if p[2]>shape.neck[2] {Region::Head} else {Region::Torso});
    let (side,back)=((p[0]-shape.pelvis[0]).abs(),p[1]-shape.pelvis[1]);
    let sideways=back.abs()<0.5*side;
    match kind {
        Region::Head => BodyArea::Head,
        Region::LeftArm|Region::RightArm => {
            let i = usize::from(kind == Region::RightArm);
            if wrist_share(p, shape.elbows[i], shape.wrists[i]) > 0.5 { BodyArea::Hand }
            else if dist(p, shape.shoulders[i]) < 0.30 * dist(shape.shoulders[i], shape.elbows[i]) {
                BodyArea::Shoulder
            } else { BodyArea::Arm }
        }
        Region::LeftLeg|Region::RightLeg => {
            let i=usize::from(kind==Region::RightLeg);
            if p[2] <= shape.ankles[i][2] + 0.06 * torso {BodyArea::Foot}
            else if p[2]<shape.knees[i][2] {BodyArea::LowerLeg}
            else if up>-0.2 && back>0.0 && !sideways {BodyArea::Seat}
            else if up>-0.08 {BodyArea::Hips}
            else {BodyArea::Thigh}
        }
        Region::Torso if up > 0.75 && side > 0.36 * dist(shape.shoulders[0], shape.shoulders[1]) => BodyArea::Shoulder,
        Region::Torso if up<0.15 => if back>0.0 && !sideways {BodyArea::Seat} else {BodyArea::Hips},
        Region::Torso if up<0.52 => if sideways || back>0.0 {BodyArea::Side} else {BodyArea::Stomach},
        Region::Torso => if back>0.0 && !sideways {BodyArea::Back} else {BodyArea::Chest},
    }
}

/// Stock bodies have a handful of triangles between belt and chest, which turns
/// a round belly into a wedge. Split the long edges there before shaping. An edge
/// splits by its position alone, so seams and neighbouring surfaces stay closed.
pub fn refine_belly(glm:&mut GlmModel,gla:&GlaAnimation,native:Option<&[[f32;3]]>,params:BodyShapeParams) {
    if params.clamped().belly==0.0 {return;}
    let Some(shape)=Anatomy::build(glm,gla,native,params) else {return};
    let hip=0.5*(shape.hips[0][2]+shape.hips[1][2]);
    let torso=shape.neck[2]-hip;
    let inside=|p:[f32;3]| p[0].abs()<0.42*torso && p[2]>hip-0.22*torso && p[2]<hip+0.66*torso;
    let split=|a:[f32;3],b:[f32;3]| inside(a) && inside(b) && dist(a,b)>0.03*torso;
    for lod in &mut glm.lods {
        for surface in &mut lod.surfaces {
            // Bolts and anatomical markers are reference triangles, not skin.
            if glm.hierarchy.get(surface.surface_index).is_some_and(|h| h.name.starts_with('*')) { continue; }
            for _ in 0..2 {refine_surface(surface,&split);}
        }
    }
}

fn refine_surface(surface:&mut GlmSurface,split:&dyn Fn([f32;3],[f32;3])->bool) {
    let count=surface.vertices.len();
    if surface.texcoords.len()!=count || surface.triangles.iter().flatten().any(|&i|i as usize>=count) {return;}
    let mut middles=HashMap::<[u32;2],u32>::new();
    let mut triangles=Vec::with_capacity(surface.triangles.len());
    for &face in &surface.triangles {
        let mut middle=[None;3];
        for (k,slot) in middle.iter_mut().enumerate() {
            let (a,b)=(face[k],face[(k+1)%3]);
            if !split(surface.vertices[a as usize].position,surface.vertices[b as usize].position) {continue;}
            let edge=[a.min(b),a.max(b)];
            if let Some(&made)=middles.get(&edge) {*slot=Some(made);continue;}
            let made=surface.vertices.len() as u32;
            let vertex=halfway(&surface.vertices[a as usize],&surface.vertices[b as usize]);
            let (ta,tb)=(surface.texcoords[a as usize],surface.texcoords[b as usize]);
            surface.vertices.push(vertex);
            surface.texcoords.push([0.5*(ta[0]+tb[0]),0.5*(ta[1]+tb[1])]);
            middles.insert(edge,made);
            *slot=Some(made);
        }
        // Turn the triangle so its split edges come first.
        let turn=(0..3).find(|&t|match [middle[t],middle[(t+1)%3],middle[(t+2)%3]] {
            [None,None,None]|[Some(_),None,None]|[Some(_),Some(_),_] => true,
            _ => false,
        }).unwrap_or(0);
        let [a,b,c]=std::array::from_fn(|k|face[(k+turn)%3]);
        match std::array::from_fn(|k|middle[(k+turn)%3]) {
            [Some(ab),Some(bc),Some(ca)] => triangles.extend([[a,ab,ca],[ab,b,bc],[ca,bc,c],[ab,bc,ca]]),
            [Some(ab),Some(bc),None] => triangles.extend([[ab,b,bc],[a,ab,bc],[a,bc,c]]),
            [Some(ab),None,None] => triangles.extend([[a,ab,c],[ab,b,c]]),
            _ => triangles.push([a,b,c]),
        }
    }
    surface.triangles=triangles;
}

/// The vertex between two others, with their strongest four shared bones.
fn halfway(a:&GlmVertex,b:&GlmVertex) -> GlmVertex {
    let mut weights=Vec::<GlmWeight>::with_capacity(8);
    for w in a.weights.iter().chain(&b.weights) {
        match weights.iter_mut().find(|own|own.local_bone_index==w.local_bone_index) {
            Some(own) => own.weight+=0.5*w.weight,
            None => weights.push(GlmWeight{local_bone_index:w.local_bone_index,weight:0.5*w.weight}),
        }
    }
    let total:f32=weights.iter().map(|w|w.weight).sum();
    weights.sort_by(|x,y|y.weight.total_cmp(&x.weight));
    weights.truncate(4);
    let kept:f32=weights.iter().map(|w|w.weight).sum();
    if kept>0.0 {for w in &mut weights {w.weight*=total/kept;}}
    let normal=super::normalize(add(a.normal,b.normal));
    GlmVertex{
        normal:if dot(normal,normal)>0.0 {normal} else {a.normal},
        position:mul(add(a.position,b.position),0.5),
        weights,
    }
}

/// Where the face sliders find the eyes and mouth.
#[derive(Clone, Copy)]
pub enum FaceSource<'a> {
    /// The GLA's own face bones. Native GLMs are built around them.
    Skeleton,
    /// Measured on an imported head, whose proportions differ from the GLA's.
    Model(&'a FaceLandmarks),
    /// No usable face: the face sliders do nothing.
    Absent,
}

/// The GLA rest pose supplies stable landmarks even on coarse LODs. The
/// cranium pivot alone cannot locate a face on a custom head or a helmet.
struct FaceFit {
    grid: &'static super::shapes::FaceGrid,
    mouth: [f32; 3],
    mm_x: f32,
    mm_z: f32,
    weights: [f32; 8],
    facial_bones: Vec<bool>,
    facial_surfaces: Vec<bool>,
}

impl FaceFit {
    fn new(shape: &Anatomy, gla: &GlaAnimation, source: FaceSource, grid: &'static super::shapes::FaceGrid) -> Option<Self> {
        let (left, right, mut mouth) = match source {
            FaceSource::Skeleton => {
                let at = |names: &[&str]| landmark(gla, names).map(|i| shape.original[i]);
                let upper = add(at(&["ltlip2"])?, at(&["rtlip2"])?);
                let lower = add(at(&["lblip2"])?, at(&["rblip2"])?);
                (at(&["leye", "lefteye"])?, at(&["reye", "righteye"])?, mul(add(upper, lower), 0.25))
            }
            FaceSource::Model(face) => (face.eyes[0], face.eyes[1], face.mouth),
            FaceSource::Absent => return None,
        };
        let eyes = mul(add(left, right), 0.5);
        mouth[0] = eyes[0];
        let width = (left[0] - right[0]).abs();
        let height = eyes[2] - mouth[2];
        if !(1.0..=5.0).contains(&width) || !(1.0..=5.0).contains(&height)
            || mouth[1] >= shape.head[1] {
            return None;
        }
        Some(Self {
            grid, mouth, mm_x: 66.0 / width, mm_z: 70.0 / height,
            weights: std::array::from_fn(|i| {
                let weight = 2.0 * shape.params.face[i] - 1.0;
                // Cheekbones go past the donor shape at the top end.
                if i == 7 && weight > 0.0 { 1.3 * weight } else { weight }
            }),
            facial_bones: gla.skeleton.iter().map(|bone| {
                let name = bone_name(&bone.name);
                name.contains("eye") || name.contains("lip")
            }).collect(),
            facial_surfaces: match source {
                FaceSource::Model(face) => face.surfaces.clone(),
                _ => Vec::new(),
            },
        })
    }

    fn apply(&self, glm: &GlmModel, lod: &crate::ghoul2::GlmLod, mesh: &WeldedMesh, field: &mut [[f32; 3]]) {
        let mut done = vec![false; field.len()];
        for (surface, ids) in lod.surfaces.iter().zip(&mesh.ids) {
            // Include separate teeth and eye surfaces, but leave unrelated
            // hair, accessories and head bolts alone.
            let named = glm.hierarchy.get(surface.surface_index).is_some_and(|h| {
                let name = h.name.to_ascii_lowercase();
                !name.starts_with('*') && ["face", "teeth", "eye", "mouth"].iter().any(|s| name.contains(s))
            });
            let skinned = self.facial_surfaces.get(surface.surface_index) == Some(&true);
            if !named && !skinned && !surface.bone_references.iter().any(|&b| self.facial_bones.get(b) == Some(&true)) {
                continue;
            }
            for &id in ids {
                let i = id as usize;
                if !mesh.head[i] || done[i] { continue; }
                done[i] = true;
                let [x, y, z] = sub(mesh.positions[i], self.mouth);
                // Share a frontal displacement through both lids and eyes.
                // Fade behind the cheeks and in front of the nose.
                let depth = y * self.mm_z;
                let fade = ramp((78.0 - depth) / 32.0) * ramp((depth + 50.0) / 18.0);
                if fade == 0.0 { continue; }
                let d = self.grid.sample(x * self.mm_x, z * self.mm_z, &self.weights);
                let delta = [d[0] / self.mm_x, d[1] / self.mm_z, d[2] / self.mm_z];
                field[i] = add(field[i], mul(delta, fade));
            }
        }
    }
}

/// Deform every LOD once during model registration. The topology, UVs, weights,
/// surface indices, and animation files are unchanged. New joint pivots are
/// returned for height, age, shoulder span and head, hand or foot scale.
/// `visible` tells which surfaces are drawn: hidden alternates must not push the
/// worn clothing around. `added` are the bones an import has beyond the skeleton,
/// such as hair; they and their vertices follow the part they hang from. An error
/// leaves the model as it was.
pub fn apply(glm:&mut GlmModel,gla:&GlaAnimation,female:bool,params:BodyShapeParams,native:Option<&[[f32;3]]>,
    face:FaceSource,visible:&dyn Fn(usize)->bool,added:&mut [SourceJiggleBinding]) -> Result<Option<Vec<[f32;3]>>,String> {
    let Some(mut shape)=Anatomy::build(glm,gla,native,params) else {
        return Err("model has no recognizable humanoid bind anatomy".into());
    };
    for bone in added.iter() {
        let kind=shape.kinds.get(bone.parent_gla).copied().unwrap_or(Region::Torso);
        shape.kinds.push(kind);
    }
    let shape=shape;
    let params=shape.params;
    if params.is_neutral(){return Ok(None);}
    let tissue=if Tissue::needed(params) {Some(Tissue::new(female,&shape.segment_joints(),params)?)} else {None};
    let face = if params.face != [0.5; 8] {
        super::shapes::shapes()?.face.as_ref().and_then(|grid| FaceFit::new(&shape, gla, face, grid))
    } else { None };
    let part=|bone:usize| match shape.kinds.get(bone) {
        Some(Region::LeftArm) => 1, Some(Region::RightArm) => 2, Some(Region::Head) => 3, _ => 0,
    };
    let mut lods=Vec::with_capacity(glm.lods.len());
    let mut stature = None;
    for lod in &glm.lods {
        // Seam vertices may have distinct bone weights and must still meet.
        let mesh=WeldedMesh::new(lod,part,|surface| tissue.is_some() && visible(surface))?;
        let mut field=tissue.as_ref().map_or_else(||vec![[0.;3];mesh.positions.len()],|t|t.displace(&mesh));
        if let Some(face) = &face {
            face.apply(glm, lod, &mesh, &mut field);
        }
        if shape.joint_changes() {
            let mut moved=vec![([0.;3],0.0f32);field.len()];
            for (surf,ids) in lod.surfaces.iter().zip(&mesh.ids) {
                for (vertex,&id) in surf.vertices.iter().zip(ids) {
                    let id=id as usize;
                    let from=add(mesh.positions[id],field[id]);
                    let (mut sum,mut total)=([0.;3],0.0);
                    for w in &vertex.weights {
                        let kind=surf.bone_references.get(w.local_bone_index).and_then(|&bone|shape.kinds.get(bone));
                        if let Some(&kind)=kind.filter(|_|w.weight>0.0 && w.weight.is_finite()) {
                            sum=add(sum,mul(shape.map(from,kind),w.weight));
                            total+=w.weight;
                        }
                    }
                    let to=if total>1e-5 {mul(sum,1.0/total)} else {shape.map(from,Region::Torso)};
                    moved[id].0=add(moved[id].0,sub(to,mesh.positions[id]));
                    moved[id].1+=1.0;
                }
            }
            for (value,(sum,count)) in field.iter_mut().zip(moved) {*value=mul(sum,1.0/count);}
            if params.is_young() {
                let fit = stature.get_or_insert_with(|| shape.young_stature(lod, &mesh, &field, visible));
                for (&p, d) in mesh.positions.iter().zip(&mut field) {
                    *d = sub(fit.apply(add(p, *d)), p);
                }
            }
        }
        let mut shaped=lod.clone();
        displace_lod(&mut shaped,&mesh.ids,&mesh.positions,&field)?;
        lods.push(shaped);
    }
    glm.lods=lods;
    if shape.joint_changes() {
        for (bone,&kind) in added.iter_mut().zip(&shape.kinds[shape.original.len()..]) {
            let mapped=shape.map(std::array::from_fn(|k|bone.rest_frame[k][3]),kind);
            let mapped=stature.as_ref().map_or(mapped,|fit|fit.apply(mapped));
            for (row,value) in bone.rest_frame.iter_mut().zip(mapped) {row[3]=value;}
        }
        Ok(Some(shape.original.iter().zip(&shape.kinds).enumerate().map(|(i,(&p,&r))| {
            // Entity origin and its root-space attachment frame must never
            // drift merely because the character became shorter/taller.
            let name=bone_name(&gla.skeleton[i].name);
            if name=="modelroot" || name=="root" { return p; }
            let mapped = shape.map(p,r);
            stature.as_ref().map_or(mapped, |fit| fit.apply(mapped))
        }).collect()))
    }else{Ok(None)}
}

#[cfg(test)]
mod tests {
    use super::super::{cross, normalize};
    use super::*;
    use crate::ghoul2::{GlmLod, GlmSurface, GlmVertex, GlmWeight};
    use crate::skeleton::{humanoid_reference,HumanoidRig};
    fn model() -> GlmModel {
        let gla=humanoid_reference(HumanoidRig::Jka53);
        let vertices=[[-2.0,0.0,45.0],[2.0,0.0,45.0],[2.0,0.0,48.0],[-2.0,0.0,48.0]];
        let surface=GlmSurface { surface_index:0,
            vertices:vertices.iter().map(|&p|GlmVertex{position:p,normal:[0.,-1.,0.],weights:vec![GlmWeight{local_bone_index:0,weight:1.}]}).collect(),
            texcoords:vec![[0.,0.];4],triangles:vec![[0,1,2],[0,2,3]],bone_references:vec![13] };
        let ground=GlmSurface{surface_index:2,
            vertices:vec![GlmVertex{position:[0.,0.,0.],normal:[0.,0.,1.],weights:vec![GlmWeight{local_bone_index:0,weight:1.}]}],
            texcoords:vec![[0.,0.]],triangles:vec![],bone_references:vec![6]};
        GlmModel{name:"custom-any-model".into(),anim_name:"players/_humanoid/_humanoid".into(),num_bones:53,
            hierarchy:Vec::new(),lods:vec![GlmLod{surfaces:vec![surface.clone(),GlmSurface{surface_index:1,..surface},ground]}]}
    }
    #[test]
    fn automatic_detection_and_exact_neutral() {
        let gla=humanoid_reference(HumanoidRig::Jka53);
        let mut glm=model();let original=glm.clone();
        assert!(supports(&glm,&gla,None));
        assert!(apply(&mut glm,&gla,true,BodyShapeParams::default(),None,FaceSource::Skeleton,&|_|true,&mut []).unwrap().is_none());
        assert_eq!(glm.lods[0].surfaces[0].vertices[0].position,original.lods[0].surfaces[0].vertices[0].position);
    }
    #[test]
    fn tissue_keeps_joint_pivots_and_seams_welded() {
        let gla=humanoid_reference(HumanoidRig::Jka53);let mut glm=model();
        let p=BodyShapeParams{weight:1.0,muscle:1.0,..Default::default()};
        assert!(apply(&mut glm,&gla,true,p,None,FaceSource::Skeleton,&|_|true,&mut []).unwrap().is_none());
        for (a,b) in glm.lods[0].surfaces[0].vertices.iter().zip(&glm.lods[0].surfaces[1].vertices) {
            assert_eq!(a.position,b.position);
            assert!(a.normal.iter().all(|x|x.is_finite()));
        }
        assert_ne!(glm.lods[0].surfaces[0].vertices[0].position,model().lods[0].surfaces[0].vertices[0].position);
    }
    #[test]
    fn height_retargets_joint_links() {
        let gla=humanoid_reference(HumanoidRig::Jka53);let mut glm=model();
        let pivots=apply(&mut glm,&gla,true,BodyShapeParams{height:1.0,..Default::default()},None,FaceSource::Skeleton,&|_|true,&mut []).unwrap().unwrap();
        assert_eq!(pivots.len(),53);
        let old=gla.skeleton[13].base_pose[2][3]-gla.skeleton[1].base_pose[2][3];
        assert!((pivots[13][2]-pivots[1][2]-old).abs()>0.05);
        assert!(pivots.iter().flatten().all(|x|x.is_finite()));
    }
    #[test]
    fn frame_moves_arms_together_and_scales_from_wrist_and_sole() {
        for rig in [HumanoidRig::Jka53, HumanoidRig::Jk2_72] {
            let gla = humanoid_reference(rig);
            let mut glm = model();
            glm.num_bones = gla.skeleton.len();
            let params = BodyShapeParams { shoulders: 1., hands: 1., feet: 1., ..Default::default() };
            let a = Anatomy::build(&glm, &gla, None, params).unwrap();
            for (i, arm, leg) in [(0, Region::LeftArm, Region::LeftLeg), (1, Region::RightArm, Region::RightLeg)] {
                let shoulder = a.map(a.shoulders[i], arm);
                let wrist = a.map(a.wrists[i], arm);
                assert!(dist(sub(wrist, shoulder), sub(a.wrists[i], a.shoulders[i])) < 1e-4);
                let finger = add(a.wrists[i], mul(normalize(sub(a.wrists[i], a.elbows[i])), 2.));
                assert!((dist(a.map(finger, arm), wrist) - 2. * 1.168).abs() < 1e-4);
                let foot = [a.ankles[i][0], a.ankles[i][1], a.ground];
                let toe = a.map(add(foot, [0., -3., 0.]), leg);
                assert!((toe[2] - a.ground).abs() < 1e-4);
                assert!((dist(toe, foot) - 3. * 1.283).abs() < 1e-4);
            }
            let left = a.map(a.shoulders[0], Region::LeftArm);
            let right = a.map(a.shoulders[1], Region::RightArm);
            assert!(dist(left, right) > dist(a.shoulders[0], a.shoulders[1]));
        }
    }
    #[test]
    fn head_size_scales_the_head_and_its_hair_around_the_skull() {
        let gla = humanoid_reference(HumanoidRig::Jka53);
        let mut glm = model();
        let params = BodyShapeParams { head: 1.0, ..Default::default() };
        let skull = landmark(&gla, &["cranium"]).unwrap();
        let chest = landmark(&gla, &["thoracic"]).unwrap();
        let before: Vec<[f32; 3]> = gla.skeleton.iter().map(|b| std::array::from_fn(|k| b.base_pose[k][3])).collect();
        let at = add(before[skull], [0., 4., 2.]);
        let mut hair = [SourceJiggleBinding {
            name: "hair".into(), parent_gla: skull, parent_jiggle: None,
            rest_frame: [[1., 0., 0., at[0]], [0., 1., 0., at[1]], [0., 0., 1., at[2]]],
            parameters: Default::default(), length: 1.0, source_sdk_scale: None,
        }];
        let pivots = apply(&mut glm, &gla, true, params, None, FaceSource::Skeleton, &|_| true, &mut hair).unwrap().unwrap();
        assert!(dist(pivots[skull], before[skull]) < 1e-4);
        assert!(dist(pivots[chest], before[chest]) < 1e-4);
        let moved = std::array::from_fn(|k| hair[0].rest_frame[k][3]);
        assert!(dist(moved, add(before[skull], [0., 4.6, 2.3])) < 1e-4);
    }
    #[test]
    fn young_age_changes_proportions_at_the_selected_height() {
        for rig in [HumanoidRig::Jka53, HumanoidRig::Jk2_72] {
            let gla = humanoid_reference(rig);
            let mut glm = model();
            glm.num_bones = gla.skeleton.len();
            let shape = Anatomy::build(&glm, &gla, None, BodyShapeParams::default()).unwrap();
            let sole = landmark(&gla, &["ltalus"]).unwrap();
            let head = landmark(&gla, &["cranium"]).unwrap();
            let hip = landmark(&gla, &["lfemuryz"]).unwrap();
            let knee = landmark(&gla, &["ltibia"]).unwrap();
            let ends = &mut glm.lods[0].surfaces[2];
            ends.bone_references = vec![sole, head];
            ends.vertices[0].position = add(shape.ankles[0], [0., 0., -3.]);
            let mut crown = ends.vertices[0].clone();
            crown.position = add(shape.head, [0., 0., 6.]);
            crown.weights[0].local_bone_index = 1;
            ends.vertices.push(crown);
            ends.texcoords.push([0.; 2]);
            for height in [0.0, 0.5, 1.0] {
                let params = BodyShapeParams { height, ..Default::default() };
                let mut adult = glm.clone();
                let baseline = apply(&mut adult, &gla, false, params, None, FaceSource::Skeleton,&|_|true,&mut []).unwrap();
                let baseline = baseline.as_deref().unwrap_or(&shape.original);
                let mut young = glm.clone();
                let params = BodyShapeParams { age: 0.0, ..params };
                let pivots = apply(&mut young, &gla, false, params, None, FaceSource::Skeleton,&|_|true,&mut []).unwrap().unwrap();
                assert_eq!(pivots[0], shape.original[0]);
                for i in 0..2 {
                    let z = |m: &GlmModel| m.lods[0].surfaces[2].vertices[i].position[2];
                    assert!((z(&young) - z(&adult)).abs() < 1e-4, "{rig:?} height={height} end={i}");
                }
                let ratio = |p: &[[f32; 3]]| dist(p[hip], p[knee]) / dist(p[hip], p[head]);
                assert!(ratio(&pivots) < ratio(baseline));
            }
        }
    }
    #[test]
    fn age_bends_the_back_forward_and_leaves_the_legs() {
        let gla=humanoid_reference(HumanoidRig::Jka53);let mut glm=model();
        let pivots=apply(&mut glm,&gla,true,BodyShapeParams{age:1.0,..Default::default()},None,FaceSource::Skeleton,&|_|true,&mut []).unwrap().unwrap();
        let moved=|names:&[&str]| {
            let i=landmark(&gla,names).unwrap();
            sub(pivots[i],std::array::from_fn(|k|gla.skeleton[i].base_pose[k][3]))
        };
        assert!(moved(&["cranium"])[1]<-1.0);
        assert_eq!(moved(&["ltalus"]),[0.;3]);
        assert_eq!(moved(&["lradius"]),moved(&["lhand"]));
    }
    #[test]
    fn body_areas_follow_the_skeleton() {
        let gla=humanoid_reference(HumanoidRig::Jka53);let glm=model();
        let shape=Anatomy::build(&glm,&gla,None,BodyShapeParams::default()).unwrap();
        let bone=|name:&str| landmark(&gla,&[name]).unwrap();
        let hip=0.5*(shape.hips[0][2]+shape.hips[1][2]);
        let torso=shape.neck[2]-hip;
        let at=|x:f32,y:f32,up:f32| [shape.pelvis[0]+x,shape.pelvis[1]+y,hip+up*torso];
        let areas=BodyAreas::new(&glm,&gla,None).unwrap();
        let area=|name:&str,p| areas.at(bone(name),p);
        assert_eq!(area("thoracic",at(1.0,-4.0,0.7)),BodyArea::Chest);
        assert_eq!(area("thoracic",at(1.0,4.0,0.7)),BodyArea::Back);
        assert_eq!(area("pelvis",at(0.5,-4.0,0.3)),BodyArea::Stomach);
        assert_eq!(area("pelvis",at(5.0,0.5,0.3)),BodyArea::Side);
        assert_eq!(area("pelvis",at(1.0,4.0,0.0)),BodyArea::Seat);
        assert_eq!(area("cranium",shape.head),BodyArea::Head);
        assert_eq!(area("lradius",shape.elbows[0]),BodyArea::Arm);
        assert_eq!(area("lhumerus",shape.shoulders[0]),BodyArea::Shoulder);
        assert_eq!(area("lhand",shape.wrists[0]),BodyArea::Hand);
        assert_eq!(area("ltalus",shape.ankles[0]),BodyArea::Foot);
        assert_eq!(area("ltibia",mul(add(shape.ankles[0],shape.knees[0]),0.5)),BodyArea::LowerLeg);
    }
    #[test]
    fn a_belly_gets_triangles_without_opening_seams() {
        let gla=humanoid_reference(HumanoidRig::Jka53);let mut glm=model();
        refine_belly(&mut glm,&gla,None,BodyShapeParams::default());
        assert_eq!(glm.lods[0].surfaces[0].triangles.len(),2);
        refine_belly(&mut glm,&gla,None,BodyShapeParams{belly:0.5,..Default::default()});
        let surface=&glm.lods[0].surfaces[0];
        assert!(surface.triangles.len()>2);
        assert_eq!(surface.vertices.len(),surface.texcoords.len());
        let area:f32=surface.triangles.iter().map(|t| {
            let [a,b,c]=t.map(|i|surface.vertices[i as usize].position);
            let n=cross(sub(b,a),sub(c,a));0.5*dot(n,n).sqrt()
        }).sum();
        assert!((area-12.0).abs()<1e-3);
        for (a,b) in surface.vertices.iter().zip(&glm.lods[0].surfaces[1].vertices) {assert_eq!(a.position,b.position);}
        assert!(surface.vertices.iter().all(|v|(v.weights.iter().map(|w|w.weight).sum::<f32>()-1.0).abs()<1e-5));
    }
    #[test]
    fn leg_length_changes_preserve_bind_directions_on_both_rigs() {
        for rig in [HumanoidRig::Jka53,HumanoidRig::Jk2_72] {
            let gla=humanoid_reference(rig);
            let mut glm=model();glm.num_bones=gla.skeleton.len();
            for height in [0.,0.25,0.75,1.] {
                let params=BodyShapeParams{height,..Default::default()};
                let shape=Anatomy::build(&glm,&gla,None,params).unwrap();
                let mut shaped=glm.clone();
                let pivots=apply(&mut shaped,&gla,true,params,None,FaceSource::Skeleton,&|_|true,&mut []).unwrap().unwrap();
                for side in ["l","r"] {
                    let ids=[format!("{side}femuryz"),format!("{side}tibia"),format!("{side}talus")]
                        .map(|name|landmark(&gla,&[&name]).unwrap());
                    for pair in ids.windows(2) {
                        let old=sub(shape.original[pair[1]],shape.original[pair[0]]);
                        let new=sub(pivots[pair[1]],pivots[pair[0]]);
                        let expected=mul(old,shape.scales()[0]);
                        assert!(dist(new,expected)<2e-5,"{rig:?} {params:?} {side}: {new:?} vs {expected:?}");
                    }
                }
            }
        }
    }
    #[test]
    fn height_preserves_leg_cross_sections_and_foot_size() {
        let gla=humanoid_reference(HumanoidRig::Jka53);let glm=model();
        for height in [0.,1.] {
            let shape=Anatomy::build(&glm,&gla,None,BodyShapeParams{height,..Default::default()}).unwrap();
            for (i,region) in [(0,Region::LeftLeg),(1,Region::RightLeg)] {
                for (a,b) in [(shape.hips[i],shape.knees[i]),(shape.knees[i],shape.ankles[i])] {
                    let center=add(a,mul(sub(b,a),0.5));
                    let radial=mul(normalize(cross(sub(b,a),[0.,1.,0.])),1.5);
                    let mapped=shape.map(center,region);
                    for offset in [radial,mul(radial,-1.)] {
                        assert!(dist(sub(shape.map(add(center,offset),region),mapped),offset)<2e-5);
                    }
                }
                let ankle=shape.ankles[i];
                let foot_offset=add(mul(normalize(sub(ankle,shape.knees[i])),2.),[0.,-2.,0.]);
                assert!(dist(sub(shape.map(add(ankle,foot_offset),region),shape.map(ankle,region)),foot_offset)<2e-5);
            }
        }
    }
    #[test]
    fn jk2_and_converted_source_native_pivots_are_eligible() {
        let gla=humanoid_reference(HumanoidRig::Jk2_72);
        let mut glm=model();
        glm.num_bones=72;
        let original:Vec<_>=gla.skeleton.iter().map(|b|b.base_pose.map(|row|row[3])).collect();
        assert!(supports(&glm,&gla,None));
        assert!(supports(&glm,&gla,Some(&original)));
        let pivots=apply(&mut glm,&gla,true,
            BodyShapeParams{height:0.9,..Default::default()},Some(&original),FaceSource::Skeleton,&|_|true,&mut []).unwrap().unwrap();
        assert_eq!(pivots.len(),72);
        assert_eq!(pivots[0],original[0]);
        assert!(pivots.iter().flatten().all(|x|x.is_finite()));
    }
    #[test]
    fn malformed_or_non_humanoid_rigs_are_not_shaped() {
        let gla=humanoid_reference(HumanoidRig::Jka53);
        let mut glm=model();glm.num_bones=1;
        assert!(!supports(&glm,&gla,None));
        assert!(apply(&mut glm,&gla,true,BodyShapeParams::default(),None,FaceSource::Skeleton,&|_|true,&mut []).is_err());
    }
    #[test]
    fn shape_extremes_preserve_faces_weights_and_uvs() {
        let gla=humanoid_reference(HumanoidRig::Jka53);
        let original=model();
        for p in [
            BodyShapeParams{muscle:0.,weight:0.,height:0.,waist:0.,hips:0.,thighs:0.,..Default::default()},
            BodyShapeParams{muscle:1.,weight:1.,height:1.,belly:1.,waist:1.,hips:1.,thighs:1.,age:1.,
                shoulders:1.,torso:1.,arms:1.,hands:1.,calves:1.,feet:1.,head:1.,face:[0.5;8]},
        ] {
            let mut glm=original.clone();
            let joints=apply(&mut glm,&gla,true,p,None,FaceSource::Skeleton,&|_|true,&mut []).unwrap().unwrap();
            assert_eq!(joints.len(),gla.skeleton.len());
            for (old,new) in original.lods[0].surfaces.iter().zip(&glm.lods[0].surfaces) {
                assert_eq!(old.triangles,new.triangles);
                assert_eq!(old.texcoords,new.texcoords);
                assert_eq!(old.bone_references,new.bone_references);
                for (v,w) in old.vertices.iter().zip(&new.vertices) {
                    assert_eq!(v.weights,w.weights);
                    assert!(w.position.iter().chain(w.normal.iter()).all(|x|x.is_finite()));
                }
            }
        }
    }

}
