//! Shade for the folds the body sliders make: how much more of its surroundings each
//! vertex has in front of it than on the authored body. Bind pose, one pass at model
//! load; authored folds keep the shade their texture already has.
use crate::cgame::player_presenter::{Ghoul2GpuVertex, GlmModel, GlmSurface, HashMap, Vec3};
use jka_assets::body_shape::shapes::weld_key;
use rayon::prelude::*;

/// Surfaces further away than this do not shade a fold.
const REACH: f32 = 4.0;
/// Start just above the skin, so the triangles around a vertex count as its walls.
const LIFT: f32 = 0.08;
/// Changes below this are left out: a resized but open surface stays clean.
const LEAST: f32 = 0.03;

struct Wall {
    corners: [Vec3; 3],
    outward: Vec3,
    center: Vec3,
    surface: usize,
}

/// Triangles that can stand in front of a vertex, in cells of `REACH`.
#[derive(Default)]
struct Walls {
    walls: Vec<Wall>,
    cells: HashMap<[i32; 3], Vec<u32>>,
}

fn cell(p: Vec3) -> [i32; 3] {
    (p / REACH).floor().to_array().map(|v| v as i32)
}

impl Walls {
    fn push(&mut self, surface: usize, corners: [Vec3; 3], normals: [Vec3; 3]) {
        let face = (corners[1] - corners[0]).cross(corners[2] - corners[0]);
        let Some(face) = face.try_normalize() else { return };
        let center = (corners[0] + corners[1] + corners[2]) / 3.0;
        // Winding differs between sources; the normals say which side is out.
        let outward = if face.dot(normals[0] + normals[1] + normals[2]) < 0.0 { -face } else { face };
        self.cells.entry(cell(center)).or_default().push(self.walls.len() as u32);
        self.walls.push(Wall { corners, outward, center, surface });
    }

    fn of_model(glm: &GlmModel, lod: usize, visible: &dyn Fn(usize) -> bool) -> Self {
        let mut walls = Self::default();
        for surface in glm.lods.get(lod).iter().flat_map(|lod| &lod.surfaces) {
            if !visible(surface.surface_index) {
                continue;
            }
            for triangle in &surface.triangles {
                let Some([a, b, c]) = corners(triangle, |i| surface.vertices.get(i)) else { continue };
                walls.push(
                    surface.surface_index,
                    [a, b, c].map(|v| Vec3::from_array(v.position)),
                    [a, b, c].map(|v| Vec3::from_array(v.normal)),
                );
            }
        }
        walls
    }

    fn of_mesh(points: &[(Vec3, Vec3)], indices: &[u32]) -> Self {
        let mut walls = Self::default();
        for triangle in indices.chunks_exact(3) {
            let Some(at) = corners(&[triangle[0], triangle[1], triangle[2]], |i| points.get(i)) else { continue };
            walls.push(usize::MAX, at.map(|v| v.0), at.map(|v| v.1));
        }
        walls
    }

    /// Cosine-weighted part of the view above `position` that is covered, without `skip`'s own triangles.
    fn covered(&self, position: Vec3, normal: Vec3, skip: Option<usize>) -> f32 {
        let eye = position + normal * LIFT;
        let [x, y, z] = cell(eye);
        let mut sum = 0.0;
        for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    for &index in self.cells.get(&[x + dx, y + dy, z + dz]).into_iter().flatten() {
                        let wall = &self.walls[index as usize];
                        let near = (wall.center - eye).length_squared() / (REACH * REACH);
                        // Only fronts: cloth over skin must not darken its rim.
                        if near >= 1.0 || Some(wall.surface) == skip || wall.outward.dot(eye - wall.corners[0]) <= 0.0 {
                            continue;
                        }
                        sum += (1.0 - near * near) * form_factor(eye, normal, wall.corners);
                    }
                }
            }
        }
        sum
    }
}

fn corners<'a, T>(triangle: &[u32; 3], at: impl Fn(usize) -> Option<&'a T>) -> Option<[&'a T; 3]> {
    Some([at(triangle[0] as usize)?, at(triangle[1] as usize)?, at(triangle[2] as usize)?])
}

/// Lambert's form factor of a triangle from a point, cut at the point's horizon.
fn form_factor(eye: Vec3, normal: Vec3, corners: [Vec3; 3]) -> f32 {
    let rays = corners.map(|corner| corner - eye);
    let heights = rays.map(|ray| ray.dot(normal));
    if heights.iter().all(|&height| height <= 0.0) {
        return 0.0;
    }
    let mut above = [Vec3::ZERO; 4];
    let mut count = 0;
    for i in 0..3 {
        let next = (i + 1) % 3;
        if heights[i] > 0.0 {
            above[count] = rays[i];
            count += 1;
        }
        if (heights[i] > 0.0) != (heights[next] > 0.0) {
            above[count] = rays[i].lerp(rays[next], heights[i] / (heights[i] - heights[next]));
            count += 1;
        }
    }
    let sum: f32 = (0..count)
        .map(|i| {
            let (a, b) = (above[i], above[(i + 1) % count]);
            let side = a.cross(b);
            let length = side.length();
            if length > 1.0e-9 { length.atan2(a.dot(b)) * side.dot(normal) / length } else { 0.0 }
        })
        .sum();
    sum.abs() / std::f32::consts::TAU
}

/// One state of a surface: its vertices with unit normals, and everything around it.
struct Scene<'a> {
    points: &'a [(Vec3, Vec3)],
    model: &'a Walls,
    /// A denser version of the surface, used in place of `skip` in `model`.
    own: Option<&'a Walls>,
    skip: Option<usize>,
}

impl Scene<'_> {
    fn covered(&self, index: usize) -> f32 {
        let (position, normal) = self.points[index];
        let own = self.own.map_or(0.0, |own| own.covered(position, normal, None));
        (own + self.model.covered(position, normal, self.skip)).min(0.95)
    }
}

/// Everything a slider moved in one LOD, with `REACH` around it.
fn changed_area(before: &GlmModel, after: &GlmModel, lod: usize) -> [Vec3; 2] {
    let vertices = |glm: &GlmModel| {
        glm.lods.get(lod).into_iter().flat_map(|lod| &lod.surfaces).flat_map(|surface| &surface.vertices)
            .map(|vertex| Vec3::from_array(vertex.position)).collect::<Vec<_>>()
    };
    let (before, after) = (vertices(before), vertices(after));
    let [low, high] = before.iter().zip(&after).filter(|(a, b)| a != b).flat_map(|(&a, &b)| [a, b]).fold(
        [Vec3::INFINITY, Vec3::NEG_INFINITY],
        |[low, high], p| [low.min(p), high.max(p)],
    );
    [low - REACH, high + REACH]
}

/// How much darker each vertex within `area` got, 0..1. Copies at one position agree, so UV
/// seams do not show.
fn darkening(before: &Scene<'_>, after: &Scene<'_>, [low, high]: [Vec3; 2]) -> Vec<f32> {
    let values = (0..after.points.len())
        .into_par_iter()
        .map(|index| {
            let (position, normal) = after.points[index];
            if position.cmplt(low).any() || position.cmpgt(high).any() || normal == Vec3::ZERO {
                return 0.0;
            }
            let now = after.covered(index);
            if now <= LEAST {
                return 0.0;
            }
            let open = (1.0 - now) / (1.0 - before.covered(index));
            ((1.0 - open - LEAST) / (1.0 - LEAST)).clamp(0.0, 1.0)
        })
        .collect::<Vec<_>>();
    let mut groups = HashMap::<[i32; 3], (f32, f32)>::new();
    for (point, value) in before.points.iter().zip(&values) {
        let sum = groups.entry(weld_key(point.0.to_array())).or_default();
        sum.0 += value;
        sum.1 += 1.0;
    }
    before.points.iter()
        .map(|point| groups.get(&weld_key(point.0.to_array())).map_or(0.0, |sum| sum.0 / sum.1))
        .collect()
}

fn glm_points(surface: &GlmSurface) -> Vec<(Vec3, Vec3)> {
    surface.vertices.iter()
        .map(|v| (Vec3::from_array(v.position), Vec3::from_array(v.normal).normalize_or_zero()))
        .collect()
}

pub(super) fn gpu_points(vertices: &[Ghoul2GpuVertex]) -> Vec<(Vec3, Vec3)> {
    vertices.iter()
        .map(|v| (Vec3::from_array(v.position), Vec3::from_array(v.normal).normalize_or_zero()))
        .collect()
}

/// Add a darkening to what the vertices already have.
pub(super) fn deepen(vertices: &mut [Ghoul2GpuVertex], darkening: &[f32]) {
    for (vertex, value) in vertices.iter_mut().zip(darkening) {
        vertex.set_fold(1.0 - (1.0 - vertex.fold()) * (1.0 - value));
    }
}

struct LodFolds {
    /// Per surface index: the whole-body sliders' darkening of the authored vertices.
    shape: HashMap<usize, Vec<f32>>,
    /// The model around a surface before and after the breast and glute sliders.
    size: Option<([Walls; 2], [Vec3; 2])>,
}

/// What `build_gpu_mesh_source` needs to shade one model's folds.
pub(in crate::cgame::player_presenter) struct BodyFolds {
    lods: Vec<LodFolds>,
}

impl BodyFolds {
    /// `authored`: before any slider, if the whole-body ones moved it. `unsized_body`: before
    /// the breast and glute sliders, if they did. All three share one topology.
    pub(in crate::cgame::player_presenter) fn new(
        authored: Option<&GlmModel>,
        unsized_body: Option<&GlmModel>,
        glm: &GlmModel,
        visible: &dyn Fn(usize) -> bool,
    ) -> Option<Self> {
        if authored.is_none() && unsized_body.is_none() {
            return None;
        }
        let shaped = unsized_body.unwrap_or(glm);
        let lods = (0..glm.lods.len())
            .map(|lod| {
                let before = Walls::of_model(shaped, lod, visible);
                let shape = authored
                    .map(|authored| Self::shape(authored, shaped, &before, lod, visible))
                    .unwrap_or_default();
                let size = unsized_body.map(|body| {
                    ([before, Walls::of_model(glm, lod, visible)], changed_area(body, glm, lod))
                });
                LodFolds { shape, size }
            })
            .collect();
        Some(Self { lods })
    }

    fn shape(
        authored: &GlmModel,
        shaped: &GlmModel,
        shaped_walls: &Walls,
        lod: usize,
        visible: &dyn Fn(usize) -> bool,
    ) -> HashMap<usize, Vec<f32>> {
        let (Some(from), Some(to)) = (authored.lods.get(lod), shaped.lods.get(lod)) else { return HashMap::new() };
        let walls = Walls::of_model(authored, lod, visible);
        let area = changed_area(authored, shaped, lod);
        from.surfaces.iter().zip(&to.surfaces)
            .filter(|(a, b)| a.surface_index == b.surface_index && a.vertices.len() == b.vertices.len())
            .map(|(a, b)| {
                let (before, after) = (glm_points(a), glm_points(b));
                let values = darkening(
                    &Scene { points: &before, model: &walls, own: None, skip: None },
                    &Scene { points: &after, model: shaped_walls, own: None, skip: None },
                    area,
                );
                (b.surface_index, values)
            })
            .collect()
    }

    pub(super) fn shape_of(&self, lod: usize, surface: usize) -> Option<&[f32]> {
        Some(self.lods.get(lod)?.shape.get(&surface)?.as_slice())
    }

    /// Darkening by the breast and glute sliders. With `front`, the surface is denser than in the
    /// model and its own triangles are used instead.
    pub(super) fn size_of(
        &self,
        lod: usize,
        surface: usize,
        before: &[(Vec3, Vec3)],
        after: &[(Vec3, Vec3)],
        front: Option<&[u32]>,
    ) -> Option<Vec<f32>> {
        let ([model_before, model_after], area) = self.lods.get(lod)?.size.as_ref()?;
        if before.len() != after.len() {
            return None;
        }
        let own = front.map(|front| [Walls::of_mesh(before, front), Walls::of_mesh(after, front)]);
        let skip = own.is_some().then_some(surface);
        Some(darkening(
            &Scene { points: before, model: model_before, own: own.as_ref().map(|own| &own[0]), skip },
            &Scene { points: after, model: model_after, own: own.as_ref().map(|own| &own[1]), skip },
            *area,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A long groove along Z, walls rising at `degrees` from flat, opening toward +Y.
    fn groove(degrees: f32) -> (Vec<(Vec3, Vec3)>, Vec<u32>) {
        let (sin, cos) = degrees.to_radians().sin_cos();
        let mut points = Vec::new();
        for z in 0..=60 {
            for x in -40i32..=40 {
                let run = x as f32 * 0.2;
                let side = if x == 0 { 0.0 } else { -(x.signum() as f32) * sin };
                points.push((
                    Vec3::new(run * cos, run.abs() * sin, z as f32 * 0.2 - 6.0),
                    Vec3::new(side, cos, 0.0).normalize(),
                ));
            }
        }
        let mut indices = Vec::new();
        for z in 0..60u32 {
            for x in 0..80u32 {
                let i = z * 81 + x;
                indices.extend_from_slice(&[i, i + 81, i + 1, i + 1, i + 81, i + 82]);
            }
        }
        (points, indices)
    }

    #[test]
    fn a_groove_darkens_by_its_opening_and_flat_skin_stays_clean() {
        let (flat, indices) = groove(0.0);
        let none = Walls::default();
        let all = [Vec3::NEG_INFINITY, Vec3::INFINITY];
        for degrees in [20.0f32, 49.0, 75.0] {
            let (bent, _) = groove(degrees);
            let (before, after) = (Walls::of_mesh(&flat, &indices), Walls::of_mesh(&bent, &indices));
            let values = darkening(
                &Scene { points: &flat, model: &none, own: Some(&before), skip: None },
                &Scene { points: &bent, model: &none, own: Some(&after), skip: None },
                all,
            );
            // The open part of the view at the bottom is cos(angle); REACH lets in a little more.
            let bottom = values[30 * 81 + 40];
            let exact = 1.0 - degrees.to_radians().cos();
            assert!(bottom <= exact + 0.01 && bottom >= exact * 0.6 - LEAST, "{degrees}: {bottom} {exact}");
            let back = darkening(
                &Scene { points: &bent, model: &none, own: Some(&after), skip: None },
                &Scene { points: &flat, model: &none, own: Some(&before), skip: None },
                all,
            );
            assert!(back.iter().all(|&value| value == 0.0));
        }
    }
}
