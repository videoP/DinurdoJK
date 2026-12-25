//! Presentation-only Electro Storm contacts. Resolve once while a completed
//! FX tick still owns its draws, before sharing them across render frames.
use super::{angles_to_axis, ClientGameState, FxDraw, PresentedEntity, WeaponFx};
use crate::fx::system::{LightningContact, StrikeMaterial};
use crate::renderer::{DynamicModelSurface, Ghoul2GpuSkinning, ModelGeometrySource};
use glam::Vec3;
use jka_assets::bsp::{MarkSurfaces, MATERIAL_MASK, SURF_SKY};
use jka_movement::{CollisionWorld, TraceQuery, TraceWorld};

pub struct StormScene<'a> {
    pub models: &'a [DynamicModelSurface],
    pub entities: &'a [PresentedEntity],
    pub followed: Option<&'a PresentedEntity>,
    pub game: &'a ClientGameState,
}

const SOLID: i32 = 1 | 0x1000;
const WATER: i32 = 4;
const MAX_PROBES: usize = 24; // Same ceiling as LightningGpu.
                              // Several generations of the 50-60 ms wide effect overlap. Budget the
                              // visible fan per caster per published FX tick, independent of cg_fxFPS.
const BODY_GROUPS: u8 = 3;

fn trace(world: &mut CollisionWorld, from: Vec3, to: Vec3, mask: i32) -> jka_movement::TraceResult {
    world.trace(TraceQuery {
        start: from.to_array(),
        end: to.to_array(),
        mins: [0.0; 3],
        maxs: [0.0; 3],
        mask,
        pass_entity: -1,
    })
}

fn clear(world: &mut CollisionWorld, from: Vec3, to: Vec3) -> bool {
    let hit = trace(world, from, to, SOLID);
    hit.fraction >= 1.0 && hit.start_solid == 0 && hit.all_solid == 0
}

fn material(flags: u32, contents: i32, jk2: bool) -> StrikeMaterial {
    if contents & WATER != 0 || (!jk2 && flags & MATERIAL_MASK == 13) {
        StrikeMaterial::Water
    } else if (jk2 && flags & 0x8000 != 0)
        || (!jk2 && matches!(flags & MATERIAL_MASK, 3 | 4 | 30 | 31))
    {
        // JKA solid/hollow metal, armor, electronics. JK2 uses METALSTEPS.
        StrikeMaterial::Metal
    } else {
        StrikeMaterial::Solid
    }
}

struct SurfaceHit {
    point: Vec3,
    normal: Vec3,
    material: StrikeMaterial,
}

struct Cast<'a> {
    world: &'a mut CollisionWorld,
    sheets: Option<&'a MarkSurfaces>,
    start: Vec3,
    jk2: bool,
}

impl Cast<'_> {
    fn first_hit(&mut self, end: Vec3) -> Option<SurfaceHit> {
        let start = self.start;
        let hit = trace(self.world, start, end, SOLID | WATER);
        if hit.all_solid != 0 || hit.start_solid != 0 {
            return None;
        }
        let sheet = self
            .sheets
            .and_then(|s| s.liquid_sheet_hit(start.to_array(), end.to_array()))
            .filter(|s| s.contents & WATER as u32 != 0 && s.fraction <= hit.fraction);
        let (point, normal, material) = if let Some(s) = sheet {
            (s.point, s.normal, StrikeMaterial::Water)
        } else if hit.fraction < 1.0 && hit.surface_flags as u32 & (SURF_SKY | 0x80000) == 0 {
            (
                hit.end,
                hit.normal,
                material(hit.surface_flags as u32, hit.contents, self.jk2),
            )
        } else {
            return None;
        };
        let point = Vec3::from_array(point);
        (point.distance_squared(start) >= 4.0).then_some(SurfaceHit {
            point,
            normal: Vec3::from_array(normal).try_normalize()?,
            material,
        })
    }

    /// Select a conductor near this authored ray, then trace three more rays
    /// from the hand. The tangent plane is only a guide, never a hit test.
    fn world_contact(
        &mut self,
        aim: Vec3,
        wide: bool,
        time: i32,
    ) -> Option<(Vec3, LightningContact)> {
        let delta = aim - self.start;
        let dir = delta.try_normalize()?;
        let mut limit = (delta.length() + 0.5).min(2048.0);
        let right = dir.any_orthonormal_vector();
        let up = dir.cross(right);
        let mut best = None;
        let mut score = f32::INFINITY;
        for (index, offset) in [Vec3::ZERO, right, -right, up, -up].into_iter().enumerate() {
            let end = self.start + (dir + offset * 0.145).normalize() * limit;
            let Some(hit) = self.first_hit(end) else {
                continue;
            };
            let distance = hit.point.distance(self.start);
            if index == 0 {
                limit = limit.min(distance + 36.0);
            }
            let bias = match hit.material {
                StrikeMaterial::Water => 0.57,
                StrikeMaterial::Metal => 0.68,
                StrikeMaterial::Solid => 1.0,
            };
            let cost = distance * bias
                + if index == 0 {
                    0.0
                } else {
                    0.18 * distance + 3.0
                };
            if cost < score {
                score = cost;
                best = Some(hit);
            }
        }
        let hit = best?;
        let side = dir
            .cross(hit.normal)
            .try_normalize()
            .unwrap_or_else(|| hit.normal.any_orthonormal_vector());
        let along = hit.normal.cross(side);
        let span = hit.point.distance(self.start);
        let radius = if wide {
            (span * 0.23).min(72.0)
        } else {
            (span * 0.16).min(46.0)
        };
        let phase = time.rem_euclid(10000) as f32 * std::f32::consts::TAU / 1000.0
            + dir.dot(Vec3::new(4.7, 6.1, 3.2));
        let tips = std::array::from_fn(|i| {
            let a = phase * (0.8 + 0.3 * i as f32) + 2.4 * i as f32;
            // Two banks plus a third contact downrange. Stagger the depth
            // so even a side view shows the strands separating.
            let (x, y) = [(-1.0, -0.65), (1.0, 0.18), (-0.12, 1.0)][i];
            let offset = (side * (x + 0.32 * a.cos()) + along * (y + 0.36 * a.sin())) * radius;
            // Near a ledge, retry closer in rather than placing an impact in air.
            for scale in [1.0, 0.5] {
                let end = hit.point + offset * scale - hit.normal * 2.0;
                if let Some(tip) = self.first_hit(end) {
                    return (tip.point.to_array(), tip.material);
                }
            }
            (hit.point.to_array(), hit.material)
        });
        Some((
            hit.point,
            LightningContact::Surface {
                normal: hit.normal.to_array(),
                material: hit.material,
                tips,
            },
        ))
    }
}

/// Sample only the few vertices used by the contact search. Bone indices
/// and the implicit last weight match the GPU skinning path.
fn skin_point(skin: &Ghoul2GpuSkinning, index: usize) -> Option<Vec3> {
    let v = skin.vertices.get(index)?;
    let count = v.weight_count.clamp(1, 4) as usize;
    let mut p = Vec3::ZERO;
    let mut remaining = 1.0;
    for i in 0..count {
        let b = skin.bones.get(v.bone_indices[i] as usize)?;
        let dot = |r: [f32; 4]| Vec3::from_slice(&r).dot(Vec3::from_array(v.position)) + r[3];
        let w = if i + 1 == count {
            remaining
        } else {
            v.weights[i]
        };
        p += Vec3::new(dot(b.row0), dot(b.row1), dot(b.row2)) * w;
        remaining -= w;
    }
    let [x, y, z] = skin.axis.map(Vec3::from_array);
    Some(Vec3::from_array(skin.origin) + x * p.x + y * p.y + z * p.z)
}

/// Find the nearest posed surface samples to four moving probes on the
/// caster-facing side. No model readback, full CPU skin or saved pose.
fn body_contacts(
    models: &[DynamicModelSurface],
    number: u16,
    origin: Vec3,
    start: Vec3,
    time: i32,
    group: Option<u8>,
) -> Option<[Vec3; 4]> {
    let front = (start - origin).try_normalize()?;
    let side = front.cross(Vec3::Z).try_normalize().unwrap_or(Vec3::X);
    let phase = time.rem_euclid(10000) as f32 * std::f32::consts::TAU / 1000.0;
    let probes: [Vec3; 4] = std::array::from_fn(|i| {
        let a = phase * (1.3 + 0.2 * i as f32) + i as f32 * 2.4;
        let (x, z) = if let Some(g) = group {
            // Sweep separate patches on the left, right and lower body.
            // Avoid twelve beams retracing the same four skinned vertices.
            let angle = a + 2.4 * f32::from(g);
            let (cx, cz) = [(-9.0, 14.0), (9.0, 13.0), (0.0, -4.0)][g as usize];
            (cx + angle.cos() * 9.0, cz + angle.sin() * 13.0)
        } else {
            (a.cos() * 15.0, 8.0 + a.sin() * 18.0)
        };
        origin + front * 14.0 + side * x + Vec3::Z * z
    });
    let mut nearest = [Vec3::ZERO; 4];
    let mut scores = [f32::INFINITY; 4];
    for surface in models
        .iter()
        .filter(|s| {
            s.entity_num == number
                && s.raster_visible
                && !s.portal_only
                && s.geometry_source == ModelGeometrySource::Ghoul2
        })
        .take(24)
    {
        let skin = surface.ghoul2_gpu.as_ref();
        let count = skin.map_or(surface.vertices.len(), |s| s.vertices.len());
        for index in (0..count).step_by(count.div_ceil(16).max(1)) {
            let p = if let Some(s) = skin {
                let Some(p) = skin_point(s, index) else {
                    continue;
                };
                p
            } else {
                Vec3::from_array(crate::scene::jka_position(surface.vertices[index].position))
            };
            if p.distance_squared(origin) > 48.0 * 48.0 {
                continue;
            }
            for i in 0..4 {
                let d = p.distance_squared(probes[i]);
                if d < scores[i] {
                    scores[i] = d;
                    nearest[i] = p + front * 0.65;
                }
            }
        }
    }
    scores[0].is_finite().then_some(nearest)
}

impl StormScene<'_> {
    fn actor_contact(
        &self,
        world: &mut CollisionWorld,
        number: u16,
        group: Option<u8>,
        start: Vec3,
        aim: Vec3,
        time: i32,
        hidden: u32,
    ) -> Option<(Vec3, LightningContact)> {
        let actors = self.followed.into_iter().chain(self.entities);
        let caster = actors.clone().find(|e| e.number == number)?;
        let wide = group.is_some();
        let forward = Vec3::from_array(angles_to_axis(caster.angles)[0]);
        let ray = (aim - start).try_normalize()?;
        let mut best = None;
        let mut score = f32::INFINITY;
        for target in actors {
            // Only client slots have hidden-combat bits. NPCs typically
            // live above that range and are identified by entity number.
            if (target.number < 32 && hidden & (1u32 << target.number) != 0)
                || !crate::cgame::crosshair::lightning_enemy(self.game, number, target)
            {
                continue;
            }
            let origin = Vec3::from_array(target.origin);
            let delta = origin + Vec3::Z * 7.0 - start;
            let distance = delta.length();
            let along = delta.dot(ray);
            if distance < 4.0 || (!wide && along <= 0.0) {
                continue;
            }
            let miss = (delta - ray * along).length();
            // ForceShootLightning: level 3 uses a 300-unit forward cone,
            // lower levels a 2048-unit trace. electrifyTime is replicated
            // as emplacedOwner, but no authoritative caster/victim pair is.
            let shock = target
                .state
                .field_i32("emplacedOwner")
                .unwrap_or(0)
                .wrapping_sub(time);
            let shocked = (1..=2000).contains(&shock);
            if wide {
                // ForceShootLightning tests the caster's forward cone.
                // The authored fan rays are random and can all miss an
                // enemy under the crosshair, especially at long range.
                let center = origin + Vec3::Z * 7.0 - Vec3::from_array(caster.origin);
                let range = center.length();
                let ahead = center.dot(forward);
                if range > 320.0 || ahead < 0.5 * range {
                    continue;
                }
                // Without a replicated shock, require a central target.
                if !shocked && (center - forward * ahead).length() > 16.0 + range * 0.30 {
                    continue;
                }
            } else if distance > 2048.0 || miss > if shocked { 32.0 } else { 15.0 } {
                continue;
            }
            let cost = miss + distance * 0.035 + if shocked { 0.0 } else { 45.0 };
            if cost >= score || !clear(world, start, origin + Vec3::Z * 7.0) {
                continue;
            }
            let Some([primary, mut a, mut b, mut c]) =
                body_contacts(self.models, target.number, origin, start, time, group)
            else {
                continue;
            };
            if !clear(world, start, primary) {
                continue;
            }
            for tip in [&mut a, &mut b, &mut c] {
                if !clear(world, start, *tip) {
                    *tip = primary;
                }
            }
            score = cost;
            best = Some((
                primary,
                LightningContact::Player {
                    tips: [a, b, c].map(|p| p.to_array()),
                    group: group.unwrap_or(0),
                },
            ));
        }
        best
    }
}

impl WeaponFx {
    pub(super) fn resolve_storm(&mut self, draws: &mut [FxDraw], scene: StormScene<'_>) {
        let Some(world) = self.collision_world.as_mut() else {
            return;
        };
        let mut count = 0;
        let mut focused = [0u8; 32];
        for draw in draws.iter_mut().rev() {
            let FxDraw::Lightning {
                style: 8,
                start,
                end,
                contact,
                ..
            } = draw
            else {
                continue;
            };
            let (owners, wide) = match *contact {
                LightningContact::Cast(mask) => (mask, false),
                LightningContact::WideCast(mask) => (mask, true),
                _ => continue,
            };
            let owner = (owners.count_ones() == 1).then(|| owners.trailing_zeros() as usize);
            let groups = owner.filter(|_| wide).map(|i| focused[i]);
            if groups.is_some_and(|g| g > BODY_GROUPS) {
                *contact = LightningContact::Covered;
                continue;
            }
            if count == MAX_PROBES {
                continue;
            }
            count += 1;
            let from = Vec3::from_array(*start);
            let aim = Vec3::from_array(*end);
            if let Some(i) = owner {
                if groups == Some(BODY_GROUPS) {
                    // Leave one peripheral discharge in the environment.
                    focused[i] += 1;
                } else if let Some((point, hit)) = scene.actor_contact(
                    world,
                    i as u16,
                    groups,
                    from,
                    aim,
                    self.time,
                    self.hidden_combat_owners,
                ) {
                    *end = point.to_array();
                    *contact = hit;
                    if wide {
                        focused[i] += 1;
                    }
                    continue;
                }
            }
            let mut cast = Cast {
                world,
                sheets: self.mark_surfaces.as_deref(),
                start: from,
                jk2: jka_assets::pk3::active_jk2().is_some(),
            };
            if let Some((to, hit)) = cast.world_contact(aim, wide, self.time) {
                *end = to.to_array();
                *contact = hit;
            }
        }
    }
}
