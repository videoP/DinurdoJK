//! What casts AO this frame: each distinct piece of geometry once, and where it is placed.
use super::{AoCaster, GLM_STRENGTH, STRENGTH};
use crate::renderer::{
    DynamicModelAlphaMode, DynamicModelSurface, Ghoul2GpuBone, ModelGeometrySource, RayTracedRigidInstance,
    StaticPropFrame, StaticPropSet, TriangleList,
};
use glam::{Mat4, Vec3, Vec4};
use jka_assets::md3::Model;
use std::{collections::HashMap, sync::Arc};

#[derive(Clone, Hash, PartialEq, Eq)]
pub(super) enum AssetId {
    Md3 { model: usize, frame: u32, surfaces: Vec<u32> },
    /// Triangle list identities, never pose or world transform: the parts of one GLM bone,
    /// an inline BSP model, or a reef template.
    Triangles(Vec<usize>),
}
impl AssetId {
    pub(super) fn of(triangles: &TriangleList) -> Self { Self::Triangles(vec![Arc::as_ptr(triangles) as usize]) }
}
/// Also keeps the pointers in `AssetId` alive.
#[derive(Clone)]
pub(super) enum AssetSource {
    Md3(Arc<Model>),
    Triangles(Vec<TriangleList>),
}
pub(super) struct Asset {
    pub(super) id: AssetId,
    pub(super) source: AssetSource,
    pub(super) character: bool,
}
impl Asset {
    pub(super) fn is_prop(&self) -> bool { matches!(self.id, AssetId::Md3 { .. }) }
}
pub(super) struct Placement {
    pub(super) asset: usize,
    pub(super) matrix: Mat4,
    pub(super) strength: f32,
    /// The character this is a bone of, below `Casters::characters`.
    pub(super) character: Option<usize>,
    pub(super) lower_leg: bool,
}

#[derive(Default)]
pub(super) struct Casters {
    pub(super) assets: Vec<Asset>,
    pub(super) placements: Vec<Placement>,
    pub(super) characters: usize,
    ids: HashMap<AssetId, usize>,
}
impl Casters {
    /// Everything whose pose or place can change from frame to frame.
    pub(super) fn posed(surfaces: &[DynamicModelSurface], inline: &[AoCaster]) -> Self {
        let mut result = Self::default();
        for caster in inline { result.place(caster, STRENGTH); }
        let mut md3 = Md3Instances::default();
        for surface in surfaces { md3.add(surface); }
        md3.place(&mut result);
        place_characters(surfaces, &mut result);
        result
    }
    pub(super) fn place(&mut self, caster: &AoCaster, strength: f32) {
        if valid_matrix(caster.matrix) {
            self.push(AssetId::of(&caster.triangles), AssetSource::Triangles(vec![Arc::clone(&caster.triangles)]),
                None, caster.matrix, strength * caster.strength);
        }
    }
    fn push(&mut self, id: AssetId, source: AssetSource, character: Option<usize>, matrix: Mat4, strength: f32) {
        let next = self.assets.len();
        let asset = *self.ids.entry(id.clone()).or_insert(next);
        if asset == next { self.assets.push(Asset { id, source, character: character.is_some() }); }
        self.placements.push(Placement { asset, matrix, strength, character, lower_leg: false });
    }
}

/// A map's resident props, collected once: they never move, only which of them are visible changes.
pub(super) struct PropCasters {
    set: Arc<StaticPropSet>,
    casters: Casters,
    /// The placement each resident surface belongs to.
    placement: Vec<Option<usize>>,
}
impl PropCasters {
    pub(super) fn new(frame: &StaticPropFrame) -> Self {
        let mut md3 = Md3Instances::default();
        let placement = frame.set.surfaces.iter().map(|prop| md3.add(&prop.surface)).collect();
        let mut casters = Casters::default();
        md3.place(&mut casters);
        Self { set: Arc::clone(&frame.set), casters, placement }
    }
    pub(super) fn belongs_to(&self, frame: &StaticPropFrame) -> bool { Arc::ptr_eq(&self.set, &frame.set) }
    /// The placements with a visible surface, each once.
    pub(super) fn visible(&self, frame: &StaticPropFrame) -> (&Casters, Vec<usize>) {
        let mut seen = vec![false; self.casters.placements.len()];
        let order = frame.visible[..frame.opaque_count].iter()
            .filter_map(|&surface| self.placement[surface as usize])
            .filter(|&index| !std::mem::replace(&mut seen[index], true)).collect();
        (&self.casters, order)
    }
}

/// MD3 surfaces gathered into one instance per placed model.
#[derive(Default)]
struct Md3Instances {
    instances: Vec<Md3Instance>,
    ids: HashMap<Md3InstanceId, usize>,
}
#[derive(Hash, PartialEq, Eq)]
struct Md3InstanceId {
    model: usize,
    frame: u32,
    transform: [u32; 12],
}
struct Md3Instance {
    model: Arc<Model>,
    frame: u32,
    surfaces: Vec<u32>,
    matrix: Mat4,
}
impl Md3Instances {
    /// The instance `surface` joined, if it casts.
    fn add(&mut self, surface: &DynamicModelSurface) -> Option<usize> {
        if !casts(surface) || !matches!(surface.geometry_source, ModelGeometrySource::Md3 | ModelGeometrySource::AnimatedMd3) {
            return None;
        }
        let s: &RayTracedRigidInstance = surface.rt_rigid.as_ref()?;
        let matrix = row_major_matrix(s.transform);
        if s.model.frames.len() != 1 || !valid_matrix(matrix) {
            return None;
        }
        let id = Md3InstanceId {
            model: Arc::as_ptr(&s.model) as usize,
            frame: s.frame,
            transform: s.transform.map(f32::to_bits),
        };
        let index = *self.ids.entry(id).or_insert_with(|| {
            self.instances.push(Md3Instance { model: Arc::clone(&s.model), frame: s.frame, surfaces: Vec::new(), matrix });
            self.instances.len() - 1
        });
        self.instances[index].surfaces.push(s.surface_index);
        Some(index)
    }
    /// One placement per instance, in order.
    fn place(self, casters: &mut Casters) {
        for mut i in self.instances {
            i.surfaces.sort_unstable();
            i.surfaces.dedup();
            let id = AssetId::Md3 { model: Arc::as_ptr(&i.model) as usize, frame: i.frame, surfaces: i.surfaces };
            casters.push(id, AssetSource::Md3(i.model), None, i.matrix, STRENGTH);
        }
    }
}

/// Keep the original opaque-only policy, and reject synthetic stages.
fn casts(surface: &DynamicModelSurface) -> bool {
    !surface.portal_only && !surface.authored_glow && surface.alpha_mode == DynamicModelAlphaMode::Opaque
}

/// One placement per bone of each posed GLM.
fn place_characters(surfaces: &[DynamicModelSurface], casters: &mut Casters) {
    struct Bone {
        parts: Vec<(Arc<str>, TriangleList)>,
        matrix: Mat4,
        character: usize,
        lower_leg: bool,
    }
    let mut placed = Vec::<Bone>::new();
    let mut ids = HashMap::new();
    let mut characters = HashMap::new();
    for surface in surfaces.iter().filter(|s| casts(s) && s.geometry_source == ModelGeometrySource::Ghoul2 && s.cloth_gpu.is_none()) {
        let Some(s) = surface.ao_glm.as_ref() else {
            continue;
        };
        // GPU draws may have their transform adjusted after presentation;
        // read the final submitted transform and pose if available.
        let (bones, axis, origin) = surface
            .ghoul2_gpu
            .as_ref()
            .map_or((&s.bones, s.axis, s.origin), |gpu| (&gpu.bones, gpu.axis, gpu.origin));
        // What an entity wears and holds is part of it. The last two numbers are not single entities.
        let character = if surface.entity_num < 1022 { usize::from(surface.entity_num) } else { Arc::as_ptr(bones) as usize };
        let next = characters.len();
        let character = *characters.entry(character).or_insert(next);
        for group in s.groups.iter() {
            let Some(bone) = bones.get(group.bone as usize) else {
                continue;
            };
            let matrix = glm_matrix(bone, axis, origin);
            if !valid_matrix(matrix) {
                continue;
            }
            // One field for all selected triangles assigned to one bone
            // of this submitted model instance (not a field per material).
            let id = (Arc::as_ptr(bones) as usize, group.bone, matrix.to_cols_array().map(f32::to_bits));
            let index = *ids.entry(id).or_insert_with(|| {
                placed.push(Bone { parts: Vec::new(), matrix, character, lower_leg: group.lower_leg });
                placed.len() - 1
            });
            placed[index].parts.push((Arc::clone(&s.mesh_key), Arc::clone(&group.triangles)));
        }
    }
    casters.characters = characters.len();
    for mut bone in placed {
        // Stable authored mesh ordering for the disk content hash; pointer
        // identity is only a resident lookup accelerator, not disk identity.
        bone.parts.sort_unstable_by(|a, b| {
            a.0.cmp(&b.0)
                .then_with(|| (Arc::as_ptr(&a.1) as usize).cmp(&(Arc::as_ptr(&b.1) as usize)))
        });
        bone.parts.dedup_by(|a, b| Arc::ptr_eq(&a.1, &b.1));
        let parts: Vec<TriangleList> = bone.parts.into_iter().map(|(_, triangles)| triangles).collect();
        let id = AssetId::Triangles(parts.iter().map(|p| Arc::as_ptr(p) as usize).collect());
        casters.push(id, AssetSource::Triangles(parts), Some(bone.character), bone.matrix, GLM_STRENGTH);
        if let Some(placement) = casters.placements.last_mut() { placement.lower_leg = bone.lower_leg; }
    }
}

pub(super) fn row_major_matrix(m: [f32; 12]) -> Mat4 {
    Mat4::from_cols(
        Vec4::new(m[0], m[4], m[8], 0.),
        Vec4::new(m[1], m[5], m[9], 0.),
        Vec4::new(m[2], m[6], m[10], 0.),
        Vec4::new(m[3], m[7], m[11], 1.),
    )
}
fn valid_matrix(m: Mat4) -> bool {
    m.is_finite() && m.determinant().abs() >= 1e-8
}

fn glm_matrix(bone: &Ghoul2GpuBone, axis: [[f32; 3]; 3], origin: [f32; 3]) -> Mat4 {
    // Bind-space skin matrix -> posed JKA model space -> entity JKA space ->
    // render axes [x,z,-y]. Same order as CPU transform_model_point and GPU skinning.
    let [a, b, c] = [bone.row0, bone.row1, bone.row2];
    let skin = Mat4::from_cols(
        Vec4::new(a[0], b[0], c[0], 0.),
        Vec4::new(a[1], b[1], c[1], 0.),
        Vec4::new(a[2], b[2], c[2], 0.),
        Vec4::new(a[3], b[3], c[3], 1.),
    );
    let col = |v: [f32; 3], w| Vec3::from_array(crate::scene::render_position(v)).extend(w);
    let entity = Mat4::from_cols(col(axis[0], 0.), col(axis[1], 0.), col(axis[2], 0.), col(origin, 1.));
    entity * skin
}
