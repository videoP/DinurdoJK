//! What the renderer's vehicle effects (water wakes, wingtip vortices) need of the vehicles: `crate::vehicle_fx`.
use super::vehicles::vehicle_render_angles;
use super::{angles_to_axis, Matrix3x4, ghoul2_render_transform, model_bolt_matrix, transform_jka_model_point, Arc, Ghoul2Animator,
    PlayerPresenter, PresentedEntity, SaberModelAsset};
use crate::vehicle_fx::{HullPart, VehicleFrame, VehicleHull, VehicleSample};
use jka_assets::ghoul2::skin_glm_surface;
use jka_movement::{TraceQuery, TraceWorld};
use std::collections::BTreeMap;

/// The entity's teleport bit: it flips when the origin jumps.
const EF_TELEPORT_BIT: i32 = 8;
/// CONTENTS_SOLID, CONTENTS_LAVA and CONTENTS_WATER.
const MASK_BELOW: i32 = 0x1 | 0x2 | 0x4;
/// How far down the ground still matters to the air about a vehicle.
const GROUND_REACH: f32 = 4096.0;

/// A pose has come to rest when it has stayed the same for this long (ms).
const RESTS: i32 = 100;
/// Poses kept of a model: an X-wing has its wings shut and spread, with the gear in and out.
const MOST_POSES: usize = 8;

/// A vehicle model in a pose it rests in: its hull, and its wingtip pairs (left, right) in model space.
struct Shape {
    model: Arc<SaberModelAsset>,
    pose: Vec<Matrix3x4>,
    hull: Arc<VehicleHull>,
    tips: Vec<[[f32; 3]; 2]>,
}

struct Seen {
    time: i32,
    shape: usize,
    /// The pose it was last seen to change to and when, and its wingtips while it moves.
    pose: Vec<Matrix3x4>,
    since: i32,
    tips: Option<Vec<[[f32; 3]; 2]>>,
    flies: bool,
    axis: [[f32; 3]; 3],
    origin: [f32; 3],
    continuity: i32,
}

#[derive(Default)]
pub(in crate::cgame::player_presenter) struct VehicleFx {
    shapes: Vec<Shape>,
    seen: BTreeMap<u16, Seen>,
}

impl VehicleFx {
    pub(in crate::cgame::player_presenter) fn clear(&mut self) { *self = Self::default(); }
}

impl PlayerPresenter {
    /// Keep a vehicle's place for `vehicle_fx_samples`, in view or not: its wake is where it was.
    pub(in crate::cgame::player_presenter) fn note_vehicle_fx(&mut self, entity: &PresentedEntity, requested: &str, model: &Arc<SaberModelAsset>, time: i32) {
        let kind = self.vehicle_definition_for_model_request(requested).and_then(|definition| definition.vehicle_type.as_deref());
        // What walks stirs the water with its legs, as players do: it has no hull to cut it with.
        if kind.is_some_and(|kind| ["VH_ANIMAL", "VH_WALKER"].iter().any(|walks| kind.eq_ignore_ascii_case(walks))) { return; }
        let flies = kind.is_some_and(|kind| kind.eq_ignore_ascii_case("VH_FIGHTER"));
        let axis = angles_to_axis(vehicle_render_angles(entity.angles, kind));
        let VehicleFx { shapes, seen } = &mut self.vehicle_fx;
        let (shape, pose, since, tips) = match seen.remove(&entity.number).filter(|seen| Arc::ptr_eq(&shapes[seen.shape].model, model)) {
            Some(before) => (before.shape, before.pose, before.since, before.tips),
            None => {
                let known = shapes.iter().position(|shape| Arc::ptr_eq(&shape.model, model)).unwrap_or_else(|| {
                    shapes.push(shape(model, rest_pose(model).unwrap_or_default()));
                    shapes.len() - 1
                });
                (known, Vec::new(), time, None)
            }
        };
        let (axis, origin) = ghoul2_render_transform(entity, axis);
        let continuity = entity.state.field_i32("eFlags").unwrap_or(0) & EF_TELEPORT_BIT;
        self.vehicle_fx.seen.insert(entity.number, Seen { time, shape, pose, since, tips, flies, axis, origin, continuity });
    }

    /// The pose a vehicle noted this frame is drawn in: its hull and wingtips are where its wings are.
    pub(in crate::cgame::player_presenter) fn note_vehicle_fx_pose(&mut self, number: u16, model: &Arc<SaberModelAsset>, pose: &[Matrix3x4], time: i32) {
        let VehicleFx { shapes, seen } = &mut self.vehicle_fx;
        let Some(seen) = seen.get_mut(&number).filter(|seen| Arc::ptr_eq(&shapes[seen.shape].model, model)) else { return };
        if !same_pose(&seen.pose, pose, 0.02) { (seen.pose, seen.since) = (pose.to_vec(), time); }
        if same_pose(&shapes[seen.shape].pose, pose, 0.2) {
            seen.tips = None;
            return;
        }
        // Set back in time, a demo starts over.
        if time < seen.since { seen.since = time; }
        if time - seen.since >= RESTS {
            let known = shapes.iter().position(|shape| Arc::ptr_eq(&shape.model, model) && same_pose(&shape.pose, pose, 0.2));
            let room = shapes.iter().filter(|shape| Arc::ptr_eq(&shape.model, model)).count() < MOST_POSES;
            if let Some(index) = known.or_else(|| room.then(|| { shapes.push(shape(model, pose.to_vec())); shapes.len() - 1 })) {
                (seen.shape, seen.tips) = (index, None);
                return;
            }
        }
        seen.tips = trail_tags(model, pose).ok().map(|tags| wingtips(&shapes[seen.shape].hull, &tags));
    }

    /// The vehicles presented at `now`. None without any.
    pub fn vehicle_fx_samples(&mut self, now: i32) -> Option<Arc<VehicleFrame>> {
        let VehicleFx { shapes, seen } = &mut self.vehicle_fx;
        seen.retain(|_, seen| seen.time == now);
        if seen.is_empty() { return None; }
        let mut below = self.collision_world.as_mut().map(|world| crate::net::PredictionWorld {
            world, solids: &self.presentation_solids, client_num: self.viewer_client,
        });
        let vehicles = seen.iter().map(|(&id, seen)| {
            let shape = &shapes[seen.shape];
            let above_ground = below.as_mut().filter(|_| seen.flies).and_then(|world| {
                let [x, y, z] = seen.origin;
                let hit = world.trace(TraceQuery { start: seen.origin, end: [x, y, z - GROUND_REACH], mins: [0.0; 3], maxs: [0.0; 3],
                    pass_entity: i32::from(id), mask: MASK_BELOW });
                (hit.fraction < 1.0).then_some(hit.fraction * GROUND_REACH)
            });
            VehicleSample { id, hull: Arc::clone(&shape.hull), axis: seen.axis, origin: seen.origin, flies: seen.flies, above_ground,
                airless: below.as_ref().is_some_and(|below| below.world.in_space(seen.origin)),
                moving: seen.tips.is_some(),
                tips: seen.tips.as_ref().unwrap_or(&shape.tips).iter().map(|pair| pair.map(|tip| transform_jka_model_point(tip, seen.axis, seen.origin))).collect(),
                continuity: seen.continuity }
        }).collect();
        Some(Arc::new(VehicleFrame { time_ms: now, vehicles }))
    }
}

fn rest_pose(model: &SaberModelAsset) -> Result<Vec<Matrix3x4>, String> {
    model.bind_animation_pose(Ghoul2Animator::new(&model.animation_gla).evaluate_pose_openjk_root(&model.animation_gla, 0)?)
}

/// Whether no bone is off by more than `units` where the vehicle ends, some 250 units out.
fn same_pose(a: &[Matrix3x4], b: &[Matrix3x4], units: f32) -> bool {
    a.len() == b.len() && a.iter().flatten().flatten().zip(b.iter().flatten().flatten()).enumerate()
        .all(|(i, (a, b))| (a - b).abs() <= if i % 4 == 3 { units } else { units / 250.0 })
}

fn trail_tags(model: &SaberModelAsset, pose: &[Matrix3x4]) -> Result<Vec<[f32; 3]>, String> {
    let mut tags = Vec::new();
    for i in 1..=4 {
        if let Some(bolt) = model_bolt_matrix(&model.glm, &model.gla, pose, &format!("*trail{i}"))? { tags.push([bolt[0][3], bolt[1][3], bolt[2][3]]); }
    }
    Ok(tags)
}

fn shape(model: &Arc<SaberModelAsset>, pose: Vec<Matrix3x4>) -> Shape {
    let (hull, tips) = measure(model, &pose).unwrap_or_else(|error| {
        println!("Vehicle effects unavailable on {}: {error}", model.glm.name);
        Default::default()
    });
    Shape { model: Arc::clone(model), pose, hull: Arc::new(hull), tips }
}

/// The coarsest mesh in a pose, in one part for each group of surfaces named alike but for a number (l_wing1, l_wing2).
fn measure(model: &SaberModelAsset, pose: &[Matrix3x4]) -> Result<(VehicleHull, Vec<[[f32; 3]; 2]>), String> {
    let lod = model.glm.lods.last().ok_or("no mesh")?;
    let mut parts: BTreeMap<String, HullPart> = BTreeMap::new();
    let grow = |mins: &mut [f32; 3], maxs: &mut [f32; 3], p: [f32; 3]| for i in 0..3 {
        mins[i] = mins[i].min(p[i]);
        maxs[i] = maxs[i].max(p[i]);
    };
    let empty = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
    let mut hull = VehicleHull { parts: Vec::new(), mins: empty.0, maxs: empty.1 };
    for surface in &lod.surfaces {
        // Tags, caps and the damaged parts a skin or the model turns off.
        if !model.surfaces.iter().any(|asset| asset.surface_index == surface.surface_index && asset.default_visible) { continue; }
        let Some(name) = model.glm.hierarchy.get(surface.surface_index).map(|node| node.name.to_ascii_lowercase()) else { continue };
        if name.starts_with('*') || surface.triangles.is_empty() { continue; }
        let part = parts.entry(name.trim_end_matches(|c: char| c.is_ascii_digit()).to_owned())
            .or_insert_with(|| HullPart { mins: empty.0, maxs: empty.1, ..Default::default() });
        let first = part.vertices.len() as u32;
        for vertex in skin_glm_surface(surface, pose)?.vertices {
            grow(&mut part.mins, &mut part.maxs, vertex.position);
            part.vertices.push(vertex.position);
        }
        part.triangles.extend(surface.triangles.iter().map(|corners| corners.map(|corner| first + corner)));
    }
    hull.parts = parts.into_values().collect();
    for part in &hull.parts {
        grow(&mut hull.mins, &mut hull.maxs, part.mins);
        grow(&mut hull.mins, &mut hull.maxs, part.maxs);
    }
    if hull.parts.is_empty() || !hull.mins.iter().chain(&hull.maxs).all(|v| v.is_finite()) { return Err("no visible surfaces".to_owned()); }
    let tips = wingtips(&hull, &trail_tags(model, pose)?);
    Ok((hull, tips))
}

/// The left and right tag at about the same height and length each, else the ends of the mesh. Model y is to the left.
fn wingtips(hull: &VehicleHull, tags: &[[f32; 3]]) -> Vec<[[f32; 3]; 2]> {
    let middle = 0.5 * (hull.mins[1] + hull.maxs[1]);
    let outboard = 0.25 * (hull.maxs[1] - hull.mins[1]); // half of the half span
    let mut right: Vec<_> = tags.iter().copied().filter(|tag| tag[1] < middle - outboard).collect();
    let mut pairs = Vec::new();
    for &left in tags.iter().filter(|tag| tag[1] > middle + outboard) {
        let apart = |tag: &[f32; 3]| (tag[0] - left[0]).abs() + (tag[2] - left[2]).abs();
        let Some(nearest) = (0..right.len()).min_by(|&a, &b| apart(&right[a]).total_cmp(&apart(&right[b]))) else { break };
        pairs.push([left, right.swap_remove(nearest)]);
    }
    if pairs.is_empty() {
        let end = |side: f32| hull.parts.iter().flat_map(|part| &part.vertices).copied().max_by(|a, b| (a[1] * side).total_cmp(&(b[1] * side)));
        pairs.extend(end(1.0).zip(end(-1.0)).map(|(left, right)| [left, right]));
    }
    pairs
}
