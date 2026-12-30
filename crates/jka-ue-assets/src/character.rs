//! Unreal player characters (for example a Fortnite body, head and hat) as
//! input for [`jka_assets::source1_rig::build_rig`], so they are rebound onto
//! the JKA humanoid exactly like Source models and play every JKA animation.
//!
//! Each part is an exported `*.skeletal.json` (CUE4Parse reference skeleton,
//! mesh-space bind vertices and per-section materials). In Unreal the parts
//! share the body's pose through a leader pose component, so they are merged
//! here into one skeleton by bone name; a part whose bind pose for a shared bone
//! differs from the body's is re-placed into the body's bind pose first.
use crate::transform::local;
use glam::{Mat4, Vec3};
use jka_assets::source1::{
    SourceBone, SourceJiggleParams, SourceSkeleton, JIGGLE_HAS_ANGLE_CONSTRAINT,
    JIGGLE_IS_FLEXIBLE,
};
use jka_assets::source1_rig::{RigDraw, RigGeometry, RigSurfaceSpec, RigVertex};
use serde_json::Value;
use std::collections::HashMap;

/// One exported skeletal mesh and the shader for each of its material sections.
pub struct CharacterPart<'a> {
    pub name: &'a str,
    pub mesh: &'a [u8],
    pub shaders: &'a [String],
    /// A rigid accessory (a helmet with only a `root` bone) is attached to a
    /// socket instead of sharing bones by name.
    pub attach: Option<&'a Socket>,
}

/// A skeleton socket: bone plus relative UE location (cm) and rotator
/// (pitch, yaw, roll in degrees).
#[derive(Clone, Debug)]
pub struct Socket {
    pub bone: String,
    pub location: [f32; 3],
    pub rotation: [f32; 3],
}

impl Socket {
    /// UE `FRotator::Quaternion`, then the usual handedness reflection.
    fn local(&self) -> Result<Mat4, String> {
        let half = |d: f32| (d.to_radians() * 0.5).sin_cos();
        let ((sp, cp), (sy, cy), (sr, cr)) = (
            half(self.rotation[0]),
            half(self.rotation[1]),
            half(self.rotation[2]),
        );
        let q = serde_json::json!({
            "X": cr * sp * sy - sr * cp * cy,
            "Y": -cr * sp * cy - sr * cp * sy,
            "Z": cr * cp * sy - sr * sp * cy,
            "W": cr * cp * cy + sr * sp * sy,
        });
        let [x, y, z] = self.location;
        local(&serde_json::json!({"Rotation": q, "Translation": {"X": x, "Y": y, "Z": z}}))
    }
}

const MAX_PART_BONES: usize = 2048;
const MAX_PART_VERTICES: usize = 2_000_000;

/// Unreal mannequin (Fortnite player skeleton) name to its ValveBiped
/// counterpart, which `build_rig` already maps onto `_humanoid`. Spine bones
/// are matched positionally there, so only their order matters. Metacarpals,
/// twist, deform and dynamic bones follow their nearest mapped ancestor.
fn valvebiped_name(name: &str) -> Option<String> {
    let lower = name.to_ascii_lowercase();
    let (stem, side) = match lower.strip_suffix("_l") {
        Some(stem) => (stem, "L"),
        None => match lower.strip_suffix("_r") {
            Some(stem) => (stem, "R"),
            None => (lower.as_str(), ""),
        },
    };
    let center = match stem {
        "pelvis" => Some("Pelvis"),
        "spine_01" => Some("Spine"),
        "spine_02" => Some("Spine1"),
        "spine_03" => Some("Spine2"),
        "spine_04" => Some("Spine3"),
        "spine_05" => Some("Spine4"),
        "neck_01" => Some("Neck1"),
        "neck_02" => Some("Neck2"),
        "head" => Some("Head1"),
        _ => None,
    };
    if side.is_empty() {
        return center.map(|bone| format!("ValveBiped.Bip01_{bone}"));
    }
    let limb = match stem {
        "clavicle" => "Clavicle",
        "upperarm" => "UpperArm",
        "lowerarm" => "Forearm",
        "hand" => "Hand",
        "thigh" => "Thigh",
        "calf" => "Calf",
        "foot" => "Foot",
        "ball" => "Toe0",
        // ValveBiped numbers digits thumb..pinky as Finger0..4, then 0n/0nn.
        _ => {
            let (finger, joint) = stem.rsplit_once('_')?;
            let digit = ["thumb", "index", "middle", "ring", "pinky"]
                .iter()
                .position(|f| *f == finger)?;
            // Finger1 (knuckle), Finger11, Finger12 for the index, and so on.
            let joint = match joint {
                "01" => "",
                "02" => "1",
                "03" => "2",
                _ => return None,
            };
            return Some(format!("ValveBiped.Bip01_{side}_Finger{digit}{joint}"));
        }
    };
    Some(format!("ValveBiped.Bip01_{side}_{limb}"))
}

// Some UE bodies (e.g. Colossus) skin a second, parallel deform arm.
// Mapping both copies leaves the unused mannequin in charge of the fit
// pivots. Transfer its automatic aliases to the weighted branch as a unit.
fn prefer_skinned_arms(
    index: &HashMap<String, usize>,
    parents: &[Option<usize>],
    vertices: &[RigVertex],
    bone_map: &HashMap<String, String>,
    bones: &mut [SourceBone],
) {
    for side in ["l", "r"] {
        let chain = |prefix: &str| {
            let [Some(c), Some(u), Some(f), Some(h)] =
                ["clavicle", "upperarm", "lowerarm", "hand"]
                    .map(|part| index.get(&format!("{prefix}{part}_{side}")).copied())
            else {
                return None;
            };
            (parents[u] == Some(c) && parents[f] == Some(u) && parents[h] == Some(f))
                .then_some((c, h))
        };
        let (Some((standard, _)), Some((deform, hand))) = (chain(""), chain("deform_")) else {
            continue;
        };
        if parents[standard] != parents[deform] {
            continue;
        }
        // Merged parents precede children. Include helpers and metacarpals
        // when checking whether the original arm is really unused.
        let mut branch = vec![None; bones.len()];
        for (i, parent) in parents.iter().enumerate() {
            branch[i] = if i == standard || i == deform {
                Some(i)
            } else {
                parent.and_then(|p| branch[p])
            };
        }
        if bone_map.keys().any(|name| index.get(name).is_some_and(|&i| branch[i].is_some())) {
            continue;
        }
        let mut weighted = vec![false; bones.len()];
        for vertex in vertices {
            for &(i, _) in &vertex.influences {
                weighted[i] = true;
            }
        }
        if !weighted[hand] || (0..bones.len()).any(|i| weighted[i] && branch[i] == Some(standard)) {
            continue;
        }
        for (name, &i) in index {
            if branch[i] != Some(standard) {
                continue;
            }
            if let Some(&j) = index.get(&format!("deform_{name}")) {
                if branch[j] == Some(deform) && valvebiped_name(name).is_some() {
                    bones[j].name = std::mem::replace(&mut bones[i].name, name.clone());
                }
            }
        }
    }
}

// Separate head and body exports can quantize neck weights differently.
// Match only coincident *open edges* in the merged bind pose. An isolated
// contact or a ring inside overlapping clothing is not a seam.
fn match_neck_boundaries(
    index: &HashMap<String, usize>,
    vertices: &mut [RigVertex],
    draws: &[RigDraw],
) {
    let neck = [index.get("neck_01"), index.get("neck_02")];
    if neck == [None, None] || draws.iter().all(|d| d.key.0 == 0) {
        return;
    }
    let key = |v: &RigVertex| {
        v.influences.iter().any(|(i, _)| neck.contains(&Some(i)))
            .then(|| v.position.map(|x| (x * 100.).round() as i32))
    };
    // Count by position across material and UV splits within each part.
    let keys: Vec<_> = vertices.iter().map(key).collect();
    let mut edges = HashMap::new();
    for draw in draws {
        for tri in draw.indices.chunks_exact(3) {
            let points = [0, 1, 2].map(|k| keys[tri[k] as usize]);
            for i in 0..3 {
                let j = (i + 1) % 3;
                let (Some(a), Some(b)) = (points[i], points[j]) else { continue };
                if a == b { continue; }
                let (pair, ids) = if a < b {
                    ([a, b], [tri[i], tri[j]])
                } else {
                    ([b, a], [tri[j], tri[i]])
                };
                edges.entry((draw.key.0, pair)).and_modify(|e| *e = None).or_insert(Some(ids));
            }
        }
    }
    let mut matches = HashMap::new();
    for (&(part, pair), ids) in &edges {
        if part == 0 || ids.is_none() { continue; }
        if let Some(Some(source)) = edges.get(&(0, pair)) {
            for (pos, &id) in pair.iter().zip(source) {
                matches.entry((part, *pos)).and_modify(|n: &mut u32| *n = (*n).min(id)).or_insert(id);
            }
        }
    }
    if matches.is_empty() { return; }
    // All UV copies in the matching part need the leader's skinning.
    for draw in draws.iter().filter(|d| d.key.0 != 0) {
        for &id in &draw.indices {
            let i = id as usize;
            let Some(pos) = keys[i] else { continue };
            if let Some(&source) = matches.get(&(draw.key.0, pos)) {
                let leader = &vertices[source as usize];
                if vertices[i].position != leader.position || vertices[i].influences != leader.influences {
                    let weights = leader.influences.clone();
                    vertices[i].position = leader.position;
                    vertices[i].influences = weights;
                }
            }
        }
    }
}

struct PartBones {
    names: Vec<String>,
    parents: Vec<Option<usize>>,
    local: Vec<Mat4>,
    world: Vec<Mat4>,
}

fn part_bones(bones: &Value, part: &str) -> Result<PartBones, String> {
    let rows = bones
        .as_array()
        .filter(|a| !a.is_empty() && a.len() <= MAX_PART_BONES)
        .ok_or_else(|| format!("{part}: invalid bone list"))?;
    let mut out = PartBones {
        names: Vec::new(),
        parents: Vec::new(),
        local: Vec::new(),
        world: Vec::new(),
    };
    for (i, bone) in rows.iter().enumerate() {
        let name = bone["Name"]
            .as_str()
            .ok_or_else(|| format!("{part}: unnamed bone"))?
            .to_owned();
        let parent = match bone["ParentIndex"].as_i64() {
            Some(p) if p >= 0 && (p as usize) < i => Some(p as usize),
            Some(p) if p < 0 => None,
            _ => {
                return Err(format!(
                    "{part}: bone {name} is not stored after its parent"
                ))
            }
        };
        let local = local(&bone["Transform"]).map_err(|e| format!("{part}: bone {name}: {e}"))?;
        let world = parent.map_or(local, |p| out.world[p] * local);
        out.names.push(name);
        out.parents.push(parent);
        out.local.push(local);
        out.world.push(world);
    }
    Ok(out)
}

fn ue_vector(value: &Value) -> Option<Vec3> {
    let v = Vec3::new(
        value["X"].as_f64()? as f32,
        -(value["Y"].as_f64()? as f32),
        value["Z"].as_f64()? as f32,
    );
    v.is_finite().then_some(v)
}

fn rows3(m: &Mat4) -> [[f32; 4]; 3] {
    let c = m.to_cols_array_2d();
    [0, 1, 2].map(|r| [c[0][r], c[1][r], c[2][r], c[3][r]])
}

/// Name hints are deliberately conservative: facial hair and rigid headwear
/// are not ponytail springs. A custom humanoid mapping takes precedence.
fn hair_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    let compact: String = lower.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    !excluded_hair_name(&lower)
        && (compact.contains("ponytail") || compact.contains("pigtail")
            || lower.split(|c: char| !c.is_ascii_alphanumeric()).any(|token| {
                ["hair", "braid", "bangs"].iter().any(|prefix| token.starts_with(*prefix))
            }))
}

fn excluded_hair_name(name: &str) -> bool {
    let compact: String = name.to_ascii_lowercase().chars()
        .filter(|c| c.is_ascii_alphanumeric()).collect();
    ["eyebrow", "brow", "eyelash", "beard", "mustache", "moustache", "sideburn",
        "hairline", "haircap", "scalp", "hairpin", "hairclip", "hairtie", "face",
        "helmet", "socket", "earring", "jaw", "tongue", "lip", "cheek", "eyelid"].iter().any(|word| compact.contains(*word))
}

fn head_name(name: &str) -> bool {
    matches!(name.to_ascii_lowercase().as_str(),
        "head" | "head1" | "cranium" | "forward" | "valvebiped.bip01_head1")
}

/// Promote existing, skin-relevant hair chains before the shared rebind can
/// merge their weights into Head. Unweighted intermediate joints are kept
/// when they drive weighted descendants; unused terminal markers are not.
fn promote_hair_bones(
    names: &[String],
    socket_attached: &[bool],
    rigid: &[Mat4],
    geometry: &RigGeometry,
    bone_map: &HashMap<String, String>,
    bones: &mut [SourceBone],
) {
    let count = bones.len();
    let mut under_head = vec![false; count];
    let mut hair = vec![false; count];
    for i in 0..count {
        let parent = bones[i].parent;
        let is_head = head_name(&bones[i].name);
        under_head[i] = is_head || parent.is_some_and(|p| under_head[p]);
        let explicit_map = bone_map.contains_key(&names[i].to_ascii_lowercase());
        let humanoid = explicit_map || valvebiped_name(&names[i]).is_some() || is_head;
        hair[i] = under_head[i] && !humanoid && !socket_attached[i]
            && !excluded_hair_name(&names[i])
            && (hair_name(&names[i]) || parent.is_some_and(|p| hair[p]));
    }
    if !hair.iter().any(|&v| v) { return; }

    // Accumulate direct vertex influences (not just dominant weights). The
    // centroid gives leaf joints with no authored tip marker a useful lever.
    // Only vertices in drawable sections participate; count shared vertices once.
    let mut mass = vec![0.0f32; count];
    let mut weighted_position = vec![Vec3::ZERO; count];
    for (pool, draws) in &geometry.lods {
        let mut used = vec![false; pool.len()];
        for draw in draws {
            for &index in &draw.indices { used[index as usize] = true; }
        }
        for (vertex, used) in pool.iter().zip(used) {
            if !used { continue; }
            for &(i, w) in &vertex.influences {
                if hair[i] && w.is_finite() && w > 0.0 {
                    mass[i] += w;
                    weighted_position[i] += Vec3::from_array(vertex.position) * w;
                }
            }
        }
    }
    let mut subtree = mass.clone();
    let mut subtree_position = weighted_position.clone();
    let mut best_child: Vec<Option<usize>> = vec![None; count];
    let origin = |i: usize| rigid[i].w_axis.truncate();
    let valid_span = |span: Vec3| span.is_finite() && span.length_squared() > 1e-6;
    for i in (0..count).rev() {
        if !hair[i] { continue; }
        if let Some(p) = bones[i].parent.filter(|&p| hair[p]) {
            subtree[p] += subtree[i];
            let child_position = subtree_position[i];
            subtree_position[p] += child_position;
            // Prefer the child with the most actual skin influence. A bare
            // end marker still provides a direction if no weighted child does.
            let span = origin(i) - origin(p);
            if valid_span(span) && best_child[p].is_none_or(|old| {
                subtree[i] > subtree[old] || (subtree[i] == subtree[old]
                    && span.length_squared() > (origin(old) - origin(p)).length_squared())
            }) {
                best_child[p] = Some(i);
            }
        }
    }
    for i in 0..count {
        if !hair[i] || subtree[i] <= 0.0 { continue; }
        let mut span = best_child[i].map_or(Vec3::ZERO, |child| origin(child) - origin(i));
        if !valid_span(span) && mass[i] > 0.0 {
            span = weighted_position[i] / mass[i] - origin(i);
        }
        if !valid_span(span) {
            // A coincident intermediate joint can still use the weighted
            // downstream geometry to determine a useful spring direction.
            span = subtree_position[i] / subtree[i] - origin(i);
        }
        if !valid_span(span) {
            // An actual weighted leaf at its pivot has no geometric tip;
            // extend the preceding hair segment, but never invent a head axis.
            if let Some(p) = bones[i].parent.filter(|&p| hair[p]) {
                span = origin(i) - origin(p);
            }
        }
        if !valid_span(span) { continue; }
        let length = span.length();
        let axis = rigid[i].inverse().transform_vector3(span / length).normalize_or_zero();
        if !length.is_finite() || !valid_span(axis) { continue; }
        bones[i].jiggle_axis = Some(axis.to_array());
        // Same bending spring family as native GLM hair, with a modest cone
        // for chains. These are generated defaults, not Unreal AnimDynamics.
        bones[i].jiggle = Some(SourceJiggleParams {
            flags: JIGGLE_IS_FLEXIBLE | JIGGLE_HAS_ANGLE_CONSTRAINT,
            length,
            tip_mass: 15.0,
            yaw_stiffness: 28.0,
            pitch_stiffness: 28.0,
            yaw_damping: 7.0,
            pitch_damping: 7.0,
            angle_limit: 35.0f32.to_radians(),
            ..Default::default()
        });
    }
}

/// [`character_rig_input_mapped`] for the standard UE mannequin skeleton.
pub fn character_rig_input(
    model_name: &str,
    parts: &[CharacterPart],
) -> Result<(SourceSkeleton, RigGeometry), String> {
    character_rig_input_mapped(model_name, parts, &HashMap::new())
}

/// Merge `parts` (the first defines shared bones) into a rig skeleton and a
/// single-LOD geometry whose surface keys are (part, 0, section).
///
/// Bones are matched onto the JKA humanoid by name: `bone_map` (lower-case
/// source bone name to a ValveBiped or `_humanoid` bone name) first, then the
/// built-in UE mannequin names (`pelvis`, `spine_01`, `upperarm_l`, ...). Bones
/// matching neither inherit from their nearest mapped ancestor, so a game with
/// its own skeleton only needs to name its main limb and spine bones.
pub fn character_rig_input_mapped(
    model_name: &str,
    parts: &[CharacterPart],
    bone_map: &HashMap<String, String>,
) -> Result<(SourceSkeleton, RigGeometry), String> {
    let mut names: Vec<String> = Vec::new();
    let mut parents: Vec<Option<usize>> = Vec::new();
    let mut worlds: Vec<Mat4> = Vec::new();
    let mut socket_attached = Vec::new();
    let mut index_of: HashMap<String, usize> = HashMap::new();
    let mut geometry = RigGeometry::default();
    let mut pool: Vec<RigVertex> = Vec::new();
    let mut draws = Vec::new();
    for (part_index, part) in parts.iter().enumerate() {
        let mesh: Value =
            serde_json::from_slice(part.mesh).map_err(|e| format!("{}: {e}", part.name))?;
        let bones = part_bones(&mesh["bones"], part.name)?;
        // Merge by name; a new bone's parent was merged before it. An attached
        // part keeps its own bones, its root parented to the socket bone.
        let socket = match part.attach {
            Some(socket) => {
                let bone = *index_of
                    .get(&socket.bone.to_ascii_lowercase())
                    .ok_or_else(|| {
                        format!(
                            "{}: socket bone {} is not in the merged skeleton",
                            part.name, socket.bone
                        )
                    })?;
                Some((
                    bone,
                    socket
                        .local()
                        .map_err(|e| format!("{}: socket: {e}", part.name))?,
                ))
            }
            None => None,
        };
        let mut merged = Vec::with_capacity(bones.names.len());
        for i in 0..bones.names.len() {
            if let Some((socket_bone, socket_local)) = socket {
                let (parent, local) = match bones.parents[i] {
                    Some(p) => (merged[p], bones.local[i]),
                    None => (socket_bone, socket_local * bones.local[i]),
                };
                names.push(format!("{}_{}", part.name, bones.names[i]));
                parents.push(Some(parent));
                worlds.push(worlds[parent] * local);
                socket_attached.push(true);
                merged.push(names.len() - 1);
                continue;
            }
            let key = bones.names[i].to_ascii_lowercase();
            let index = match index_of.get(&key) {
                Some(&found) => found,
                None => {
                    let parent = bones.parents[i].map(|p| merged[p]);
                    let world =
                        parent.map_or(bones.local[i], |p: usize| worlds[p] * bones.local[i]);
                    names.push(bones.names[i].clone());
                    parents.push(parent);
                    worlds.push(world);
                    socket_attached.push(false);
                    index_of.insert(key, names.len() - 1);
                    names.len() - 1
                }
            };
            merged.push(index);
        }
        // Bind-pose correction from this part's skeleton into the merged one.
        let correction: Vec<Mat4> = (0..bones.names.len())
            .map(|i| worlds[merged[i]] * bones.world[i].inverse())
            .collect();
        let rows = mesh["vertices"]
            .as_array()
            .filter(|a| !a.is_empty() && a.len() <= MAX_PART_VERTICES)
            .ok_or_else(|| format!("{}: invalid vertex list", part.name))?;
        let base = pool.len();
        for (v, row) in rows.iter().enumerate() {
            let position = ue_vector(&row["Position"])
                .ok_or_else(|| format!("{}: vertex {v} position", part.name))?;
            let normal = ue_vector(&row["Normal"]).unwrap_or(Vec3::Z);
            let mut influences = Vec::new();
            let mut blend = Mat4::ZERO;
            for influence in row["Influences"].as_array().into_iter().flatten() {
                let (Some(bone), Some(weight)) =
                    (influence["Bone"].as_u64(), influence["Weight"].as_f64())
                else {
                    continue;
                };
                let (bone, weight) = (bone as usize, weight as f32);
                if weight <= 0. || !weight.is_finite() {
                    continue;
                }
                let Some(&target) = merged.get(bone) else {
                    return Err(format!(
                        "{}: vertex {v} references bone {bone} outside its skeleton",
                        part.name
                    ));
                };
                influences.push((target, weight));
                blend += correction[bone] * weight;
            }
            let total: f32 = influences.iter().map(|(_, w)| w).sum();
            if total <= 1e-6 {
                return Err(format!("{}: vertex {v} has no skinning weights", part.name));
            }
            let blend = blend * (1. / total);
            let uv = &row["Uv"];
            pool.push(RigVertex {
                position: blend.transform_point3(position).to_array(),
                normal: blend
                    .transform_vector3(normal)
                    .normalize_or(Vec3::Z)
                    .to_array(),
                uv: [
                    uv["U"].as_f64().unwrap_or(0.) as f32,
                    uv["V"].as_f64().unwrap_or(0.) as f32,
                ],
                influences,
            });
        }
        let indices: Vec<u32> = mesh["indices"]
            .as_array()
            .ok_or_else(|| format!("{}: no indices", part.name))?
            .iter()
            .map(|i| {
                i.as_u64()
                    .filter(|&i| (i as usize) < rows.len())
                    .map(|i| (i as usize + base) as u32)
            })
            .collect::<Option<_>>()
            .ok_or_else(|| format!("{}: index outside vertices", part.name))?;
        for (section_index, section) in mesh["sections"]
            .as_array()
            .into_iter()
            .flatten()
            .enumerate()
        {
            let first = section["first_index"].as_u64().unwrap_or(0) as usize;
            let end = first + 3 * section["triangles"].as_u64().unwrap_or(0) as usize;
            let Some(slice) = indices.get(first..end) else {
                return Err(format!(
                    "{}: section {section_index} outside indices",
                    part.name
                ));
            };
            let Some(shader) = part.shaders.get(section_index).filter(|s| !s.is_empty()) else {
                continue;
            };
            // The Y reflection mirrors handedness, so winding is reversed too.
            let mut tris = slice.to_vec();
            for tri in tris.chunks_exact_mut(3) {
                tri.swap(1, 2);
            }
            let key = (part_index, 0, section_index);
            geometry.surfaces.push(RigSurfaceSpec {
                key,
                name: format!("{}_{section_index}", part.name),
                shader: shader.clone(),
                vmt_candidates: Vec::new(),
            });
            draws.push(RigDraw { key, indices: tris });
        }
    }
    if draws.is_empty() {
        return Err(format!("{model_name}: no drawable sections"));
    }
    match_neck_boundaries(&index_of, &mut pool, &draws);
    geometry.lods.push((pool, draws));
    // The rig skeleton is rigid. A scaled bone (Fortnite heads scale
    // `faceAttach`) still moves its children, so rigid world frames are taken
    // from the scaled hierarchy and the locals rebuilt between them.
    let rigid: Vec<Mat4> = worlds
        .iter()
        .map(|w| {
            let (_, rotation, translation) = w.to_scale_rotation_translation();
            Mat4::from_rotation_translation(rotation, translation)
        })
        .collect();
    let mut bones: Vec<SourceBone> = (0..names.len())
        .map(|i| {
            let local = parents[i].map_or(rigid[i], |p| rigid[p].inverse() * rigid[i]);
            let (_, rotation, translation) = local.to_scale_rotation_translation();
            SourceBone {
                name: bone_map
                    .get(&names[i].to_ascii_lowercase())
                    .cloned()
                    .or_else(|| valvebiped_name(&names[i]))
                    .unwrap_or_else(|| names[i].clone()),
                parent: parents[i],
                bind_position: translation.to_array(),
                bind_quaternion: rotation.to_array(),
                pose_to_bone: rows3(&rigid[i].inverse()),
                jiggle: None,
                jiggle_axis: None,
            }
        })
        .collect();
    prefer_skinned_arms(&index_of, &parents, &geometry.lods[0].0, bone_map, &mut bones);
    // Use only the original UE skeleton for hair recognition, never surface
    // height, scalp geometry or newly generated bones.
    promote_hair_bones(&names, &socket_attached, &rigid, &geometry, bone_map, &mut bones);
    Ok((
        SourceSkeleton {
            model_name: model_name.to_owned(),
            bones,
        },
        geometry,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_transfer_aliases_to_a_complete_replacement_arm() {
        let mut mesh: Value = serde_json::from_slice(&one_triangle_character()).unwrap();
        let mut joints = vec![mesh["bones"][0].clone()];
        for prefix in ["", "deform_"] {
            for (k, name) in ["clavicle", "upperarm", "lowerarm", "hand", "index_metacarpal", "index_01"]
                .iter().enumerate()
            {
                let mut joint = mesh["bones"][1].clone();
                joint["Name"] = json!(format!("{prefix}{name}_r"));
                joint["ParentIndex"] = json!(if k == 0 { 0 } else { joints.len() - 1 });
                joints.push(joint);
            }
        }
        mesh["bones"] = json!(joints);
        for vertex in mesh["vertices"].as_array_mut().unwrap() {
            vertex["Influences"][0]["Bone"] = json!(10);
        }
        mesh["vertices"][1]["Influences"][0]["Bone"] = json!(12);
        let fit = |mesh: &Value, map| {
            let data = serde_json::to_vec(mesh).unwrap();
            let shaders = vec!["skin".to_owned()];
            let part = CharacterPart { name: "body", mesh: &data, shaders: &shaders, attach: None };
            character_rig_input_mapped("test", &[part], &map).unwrap().0.bones
        };
        let bones = fit(&mesh, HashMap::new());
        assert_eq!(bones[4].name, "hand_r");
        assert_eq!(bones[10].name, "ValveBiped.Bip01_R_Hand");
        assert_eq!(bones[12].name, "ValveBiped.Bip01_R_Finger1");
        let map = HashMap::from([("deform_hand_r".to_owned(), "Custom".to_owned())]);
        assert_eq!(fit(&mesh, map)[10].name, "Custom");
        mesh["vertices"][2]["Influences"][0]["Bone"] = json!(5);
        assert_eq!(fit(&mesh, HashMap::new())[10].name, "deform_hand_r");
        mesh["vertices"][2]["Influences"][0]["Bone"] = json!(10);
        mesh["bones"][10]["ParentIndex"] = json!(8);
        assert_eq!(fit(&mesh, HashMap::new())[10].name, "deform_hand_r");
    }

    #[test]
    fn neck_transfer_requires_a_shared_boundary() {
        let names = HashMap::from([("neck_01".to_owned(), 0)]);
        let make = |x, y, w| RigVertex {
            position: [x, y, 0.],
            normal: [0., 0., 1.],
            uv: [0., 0.],
            influences: vec![(0, w), (1, 1. - w)],
        };
        let mut vertices = vec![
            make(0., 0., 0.8), make(1., 0., 0.8), make(0., 1., 0.8),
            make(0., 0., 0.7), make(1., 0., 0.7), make(0., -1., 0.7),
        ];
        let mut draws = [
            RigDraw { key: (0, 0, 0), indices: vec![0, 1, 2] },
            RigDraw { key: (1, 0, 0), indices: vec![4, 3, 5] },
        ];
        match_neck_boundaries(&names, &mut vertices, &draws);
        assert_eq!(vertices[0].influences, vertices[3].influences);
        assert_eq!(vertices[1].influences, vertices[4].influences);
        assert_eq!(vertices[5].influences[0].1, 0.7);
        draws[0].indices.extend([1, 0, 2]);
        vertices[3] = make(0., 0., 0.6);
        match_neck_boundaries(&names, &mut vertices, &draws);
        assert_eq!(vertices[3].influences[0].1, 0.6);
    }

    fn one_triangle_character() -> Vec<u8> {
        let bone = |name: &str, parent: i64, y: f64| json!({"Name": name, "ParentIndex": parent, "Transform": {"Translation": {"X": 0.0, "Y": y, "Z": 10.0}}});
        let vertex = |x: f64| json!({"Position": {"X": x, "Y": 0.0, "Z": 0.0}, "Normal": {"X": 0.0, "Y": 0.0, "Z": 1.0}, "Uv": {"U": 0.0, "V": 0.0}, "Influences": [{"Bone": 1, "Weight": 1.0}]});
        serde_json::to_vec(&json!({
            "bones": [bone("Hips", -1, 0.0), bone("Chest", 0, 5.0)],
            "vertices": [vertex(0.0), vertex(1.0), vertex(2.0)],
            "indices": [0, 1, 2],
            "sections": [{"first_index": 0, "triangles": 1, "material": null}],
        }))
        .unwrap()
    }

    #[test]
    fn a_bone_map_names_skeletons_that_do_not_use_the_mannequin_names() {
        let mesh = one_triangle_character();
        let shaders = vec!["skin".to_owned()];
        let part = CharacterPart {
            name: "body",
            mesh: &mesh,
            shaders: &shaders,
            attach: None,
        };

        // Without a map the custom names stay as they are...
        let (plain, _) = character_rig_input("t", std::slice::from_ref(&part)).unwrap();
        assert_eq!(
            plain
                .bones
                .iter()
                .map(|b| b.name.as_str())
                .collect::<Vec<_>>(),
            ["Hips", "Chest"]
        );

        // ...and a map (case-insensitive) renames them for the rig fit.
        let map = HashMap::from([
            ("hips".to_owned(), "ValveBiped.Bip01_Pelvis".to_owned()),
            ("chest".to_owned(), "ValveBiped.Bip01_Spine2".to_owned()),
        ]);
        let (mapped, _) = character_rig_input_mapped("t", &[part], &map).unwrap();
        assert_eq!(
            mapped
                .bones
                .iter()
                .map(|b| b.name.as_str())
                .collect::<Vec<_>>(),
            ["ValveBiped.Bip01_Pelvis", "ValveBiped.Bip01_Spine2"]
        );
    }

    #[test]
    fn hair_chain_uses_authored_pivots_and_local_axes_without_reweighting() {
        let bone = |name: &str, parent: i32, x: f32, z: f32| json!({
            "Name": name, "ParentIndex": parent,
            "Transform": {"Translation": {"X": x, "Y": 0.0, "Z": z}}
        });
        let vertex = |bone: usize, x: f32, z: f32| json!({
            "Position": {"X": x, "Y": 0.0, "Z": z},
            "Normal": {"X": 0.0, "Y": 0.0, "Z": 1.0},
            "Influences": [{"Bone": bone, "Weight": 1.0}]
        });
        let mesh = serde_json::to_vec(&json!({
            "bones": [
                bone("pelvis", -1, 0., 0.),
                bone("head", 0, 0., 10.),
                bone("dyn_hair_01", 1, 0., 2.),
                bone("segment_02", 2, 4., 0.),
                bone("end", 3, 0., -3.),
                bone("eyebrow_hair", 1, 1., 1.),
                bone("hair_other", 0, 1., 0.),
                bone("hair_unused", 1, 0., 1.)
            ],
            "vertices": [vertex(3, 4., 11.), vertex(5, 1., 11.), vertex(6, 1., 0.)],
            "indices": [0, 1, 2],
            "sections": [{"first_index": 0, "triangles": 1}]
        })).unwrap();
        let shaders = vec!["skin".to_owned()];
        let (skeleton, geometry) = character_rig_input("hair_test", &[CharacterPart {
            name: "body", mesh: &mesh, shaders: &shaders, attach: None,
        }]).unwrap();
        let bones = &skeleton.bones;
        let root = &bones[2];
        let child = &bones[3];
        assert_eq!(root.parent, Some(1));
        assert_eq!(child.parent, Some(2));
        assert_eq!(root.bind_position, [0., 0., 2.]);
        assert_eq!(child.bind_position, [4., 0., 0.]);
        // Unweighted root still drives its weighted descendant. Its spring
        // goes sideways, not along Source's default local +Z.
        assert!((root.jiggle.unwrap().length - 4.).abs() < 1e-5);
        assert!((Vec3::from_array(root.jiggle_axis.unwrap()) - Vec3::X).length() < 1e-5);
        assert!((child.jiggle.unwrap().length - 3.).abs() < 1e-5);
        assert!((Vec3::from_array(child.jiggle_axis.unwrap()) + Vec3::Z).length() < 1e-5);
        for i in [0, 1, 4, 5, 6, 7] {
            assert!(bones[i].jiggle.is_none(), "unexpected spring: {}", bones[i].name);
        }
        assert_eq!(geometry.lods[0].0[0].influences, vec![(3, 1.0)]);
    }

    #[test]
    fn fortnite_bones_take_valvebiped_names() {
        assert_eq!(
            valvebiped_name("upperarm_l").as_deref(),
            Some("ValveBiped.Bip01_L_UpperArm")
        );
        assert_eq!(
            valvebiped_name("ball_r").as_deref(),
            Some("ValveBiped.Bip01_R_Toe0")
        );
        assert_eq!(
            valvebiped_name("spine_03").as_deref(),
            Some("ValveBiped.Bip01_Spine2")
        );
        assert_eq!(
            valvebiped_name("head").as_deref(),
            Some("ValveBiped.Bip01_Head1")
        );
        assert_eq!(
            valvebiped_name("thumb_01_l").as_deref(),
            Some("ValveBiped.Bip01_L_Finger0")
        );
        assert_eq!(
            valvebiped_name("index_02_r").as_deref(),
            Some("ValveBiped.Bip01_R_Finger11")
        );
        assert_eq!(
            valvebiped_name("pinky_03_l").as_deref(),
            Some("ValveBiped.Bip01_L_Finger42")
        );
        assert_eq!(valvebiped_name("index_metacarpal_l"), None);
        assert_eq!(valvebiped_name("dyn_tags"), None);
    }
}
