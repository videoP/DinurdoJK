//! Profile tints the body part of the selected slider. It redraws that part's
//! triangles from the vertices just skinned, so shape, pose and jiggle match.
use super::{
    Arc, DynamicModelAlphaMode, DynamicModelSurface, Ghoul2GpuMeshSource, HashMap, PlayerPresenter,
};
use jka_assets::body_shape::procedural::BodyArea;

#[derive(Default)]
pub(super) struct ProfileHighlight {
    areas: Vec<BodyArea>,
    /// By mesh key, which names the body it was shaped for.
    meshes: HashMap<crate::renderer::MeshKey, LabelledMesh>,
}

struct LabelledMesh {
    /// One per triangle.
    labels: Vec<BodyArea>,
    /// The highlighted triangles, until `areas` changes.
    indices: Option<Arc<Vec<u32>>>,
}

/// Every slider step makes new meshes; drop the old ones past this many.
const MAX_MESHES: usize = 64;

impl PlayerPresenter {
    pub fn set_profile_highlight(&mut self, areas: &[BodyArea]) {
        if self.profile_highlight.areas != areas {
            self.profile_highlight.areas = areas.to_vec();
            self.profile_highlight.meshes.values_mut().for_each(|mesh| mesh.indices = None);
        }
    }

    /// Tint the selected parts of the surface at `draws[base]`.
    pub(super) fn push_profile_highlight(
        &mut self,
        draws: &mut Vec<DynamicModelSurface>,
        base: usize,
        mesh: &Ghoul2GpuMeshSource,
        promoted: bool,
    ) {
        if self.profile_highlight.areas.is_empty() {
            return;
        }
        let Some(pick) = self.profile_body_pick.as_ref().filter(|pick| pick.shaped()) else { return };
        let Some(base) = draws.get(base) else { return };
        let (key, vertices) = if promoted {
            (&mesh.key, &mesh.vertices)
        } else {
            (&mesh.base_key, &mesh.base_vertices)
        };
        let ProfileHighlight { areas, meshes } = &mut self.profile_highlight;
        if meshes.get(key).is_none_or(|known| known.labels.len() != base.indices.len() / 3) {
            let Some(body) = pick.areas() else { return };
            let labels = base.indices.chunks_exact(3).map(|face| {
                let corners = [face[0], face[1], face[2]].map(|i| &vertices[i as usize]);
                let middle = std::array::from_fn(|k| corners.iter().map(|v| v.position[k]).sum::<f32>() / 3.0);
                let bone = corners.iter().flat_map(|v| v.bone_indices.iter().zip(&v.weights))
                    .max_by(|a, b| a.1.total_cmp(b.1)).map_or(usize::MAX, |(bone, _)| *bone as usize);
                body.at(bone, middle)
            }).collect();
            if meshes.len() >= MAX_MESHES {
                meshes.clear();
            }
            meshes.insert(key.clone(), LabelledMesh { labels, indices: None });
        }
        let Some(known) = meshes.get_mut(key) else { return };
        let labels = &known.labels;
        let indices = Arc::clone(known.indices.get_or_insert_with(|| {
            Arc::new(base.indices.chunks_exact(3).zip(labels)
                .filter(|(_, area)| areas.contains(area))
                .flat_map(|(face, _)| face.iter().copied())
                .collect())
        }));
        if indices.is_empty() {
            return;
        }
        let mut overlay = Self::clone_surface_with_material(
            base, None, DynamicModelAlphaMode::BlendUnlit, [1.0, 0.2, 0.2, 0.5]);
        overlay.indices = indices;
        overlay.rt_rigid = None;
        overlay.ao_glm = None;
        overlay.rt_skinned_key = None;
        overlay.authored_glow = false;
        overlay.lighting_origin = None;
        draws.push(overlay);
    }
}
