//! `cg_speedTrail 2`: remembers a speeding player's last poses and adds one
//! smear surface per body part, stretched toward where that part was
//! `REACH_MS` ago (renderer/models/speed_smear.rs).

use std::collections::VecDeque;
use std::sync::Arc;

use glam::{Mat3, Vec3};

use crate::renderer::{DynamicModelAlphaMode, DynamicModelSurface, Ghoul2GpuBone, MeshKey};

const REACH_MS: i32 = 100;
/// Spending Force under Force Speed throws the smear back this much farther.
const SURGE_REACH_MS: f32 = 110.0;
const SAMPLE_MS: i32 = 10;
const FADE_IN_MS: f32 = 120.0;
const FADE_OUT_MS: f32 = 250.0;
/// Farther than this between two frames is a teleport.
const TELEPORT_DISTANCE: f32 = 256.0;

/// Surfaces that move together: one bone palette under one transform.
#[derive(Clone)]
struct Part {
    /// First mesh of the part, and which of several equal ones it is (dual hilts).
    name: MeshKey,
    nth: usize,
    bones: Arc<Vec<Ghoul2GpuBone>>,
    axis: [[f32; 3]; 3],
    origin: [f32; 3],
}

struct Pose {
    time: i32,
    parts: Vec<Part>,
}

#[derive(Default)]
pub(in crate::cgame) struct SpeedSmear {
    poses: VecDeque<Pose>,
    last: Option<(i32, [f32; 3])>,
    strength: f32,
}

impl SpeedSmear {
    /// Fades toward `active` and returns this frame's smear surfaces. `power` below 1
    /// weakens them while Force Speed runs out.
    pub(super) fn advance(
        &mut self, time: i32, origin: [f32; 3], active: bool, power: f32, surge: f32, draws: &[DynamicModelSurface],
    ) -> Vec<DynamicModelSurface> {
        let elapsed = match self.last {
            Some((last, from)) if (0..=500).contains(&(time - last))
                && Vec3::from_array(from).distance(Vec3::from_array(origin)) <= TELEPORT_DISTANCE => time - last,
            _ => {
                self.poses.clear();
                0
            }
        };
        self.last = Some((time, origin));
        self.strength = if active {
            (self.strength + elapsed as f32 / FADE_IN_MS).min(1.0)
        } else {
            (self.strength - elapsed as f32 / FADE_OUT_MS).max(0.0)
        };

        let (parts, members) = parts(draws);
        let target = time - REACH_MS - (SURGE_REACH_MS * surge) as i32;
        let oldest = time - REACH_MS - SURGE_REACH_MS as i32;
        while self.poses.get(1).is_some_and(|pose| pose.time <= oldest) { self.poses.pop_front(); }
        let past: Vec<_> = parts.iter().map(|part| self.past_bones(part, target)).collect();
        if self.poses.back().is_none_or(|pose| time - pose.time >= SAMPLE_MS) {
            self.poses.push_back(Pose { time, parts });
        }
        if self.strength <= 0.0 { return Vec::new(); }

        let mut meshes: Vec<(usize, &MeshKey)> = Vec::new();
        let mut smears = Vec::new();
        for (surface, part) in members {
            let (Some(past), Some(skin)) = (past[part].as_ref(), surface.ghoul2_gpu.as_ref()) else { continue };
            // Later shader stages repeat the mesh.
            if meshes.contains(&(part, &skin.mesh_key)) { continue; }
            meshes.push((part, &skin.mesh_key));
            let mut smear = surface.clone();
            smear.alpha_mode = if surface.alpha_mode == DynamicModelAlphaMode::Mask {
                DynamicModelAlphaMode::MaskBlend
            } else {
                DynamicModelAlphaMode::Blend
            };
            smear.rt_rigid = None;
            smear.ao_glm = None;
            smear.rt_skinned_key = None;
            smear.authored_glow = false;
            if let Some(gpu) = smear.ghoul2_gpu.as_mut() {
                gpu.capsule_proxy = None;
                gpu.color[3] = self.strength * power;
                gpu.speed_smear = Some(Arc::clone(past));
            }
            smears.push(smear);
        }
        smears
    }

    /// The fade-out has ended.
    pub(super) fn finished(&self) -> bool { self.strength <= 0.0 }

    /// Bones of `part` at `target`, in the model space it has now. A history that
    /// does not reach back that far yet gives its oldest pose.
    fn past_bones(&self, part: &Part, target: i32) -> Option<Arc<Vec<Ghoul2GpuBone>>> {
        let find = |pose: &'_ Pose| pose.parts.iter()
            .find(|past| past.name == part.name && past.nth == part.nth && past.bones.len() == part.bones.len())
            .cloned();
        let index = self.poses.iter().rposition(|pose| pose.time <= target).unwrap_or(0);
        let first = self.poses.get(index)?;
        let from = find(first)?;
        let (to, blend) = match self.poses.get(index + 1) {
            Some(second) if second.time > first.time => (
                find(second)?,
                ((target - first.time) as f32 / (second.time - first.time) as f32).clamp(0.0, 1.0),
            ),
            _ => (from.clone(), 0.0),
        };
        let now = Mat3::from_cols_array_2d(&part.axis);
        if now.determinant().abs() < 1.0e-6 { return None; }
        let to_model = now.inverse();
        let weighted = |past: &Part, weight: f32| (
            to_model * Mat3::from_cols_array_2d(&past.axis) * weight,
            to_model * (Vec3::from_array(past.origin) - Vec3::from_array(part.origin)) * weight,
        );
        let (from_space, to_space) = (weighted(&from, 1.0 - blend), weighted(&to, blend));
        Some(Arc::new(from.bones.iter().zip(to.bones.iter()).map(|(a, b)| {
            let mut columns = [Vec3::ZERO; 4];
            for (bone, (rotation, offset)) in [(a, &from_space), (b, &to_space)] {
                for (index, column) in columns.iter_mut().enumerate() {
                    *column += *rotation * Vec3::new(bone.row0[index], bone.row1[index], bone.row2[index]);
                }
                columns[3] += *offset;
            }
            Ghoul2GpuBone {
                row0: columns.map(|column| column.x),
                row1: columns.map(|column| column.y),
                row2: columns.map(|column| column.z),
            }
        }).collect()))
    }
}

/// Every solid GPU-skinned surface with the index of its part.
fn parts(draws: &[DynamicModelSurface]) -> (Vec<Part>, Vec<(&DynamicModelSurface, usize)>) {
    let mut parts: Vec<Part> = Vec::new();
    let mut members = Vec::new();
    for surface in draws {
        let Some(skin) = surface.ghoul2_gpu.as_ref().filter(|skin| skin.skin_gore.is_none()) else { continue };
        if !surface.raster_visible || surface.portal_only || surface.fx_gpu_sprites.is_some()
            || surface.cloth_gpu.is_some()
            || !matches!(surface.alpha_mode, DynamicModelAlphaMode::Opaque
                | DynamicModelAlphaMode::Mask | DynamicModelAlphaMode::BlendDepthWrite)
        {
            continue;
        }
        let index = parts.iter().position(|part| Arc::ptr_eq(&part.bones, &skin.bones)
            && part.origin == skin.origin && part.axis == skin.axis).unwrap_or_else(|| {
                parts.push(Part {
                    name: skin.mesh_key.clone(),
                    nth: parts.iter().filter(|part| part.name == skin.mesh_key).count(),
                    bones: Arc::clone(&skin.bones),
                    axis: skin.axis,
                    origin: skin.origin,
                });
                parts.len() - 1
            });
        members.push((surface, index));
    }
    (parts, members)
}
