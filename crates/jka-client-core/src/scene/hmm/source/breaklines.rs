//! Experimental constrained source mesh for straight bevels, a JKA extension.

use super::{Heightfield, Point, SourceMesh, SourceVertex, find_candidate, valid_cache};
use spade::{ConstrainedDelaunayTriangulation, Point2, Triangulation, handles::FixedVertexHandle};
use std::collections::BTreeSet;

type Cdt = ConstrainedDelaunayTriangulation<Point2<f64>>;

struct Breakline {
    axis: usize,
    start: Point,
    end: Point,
    sign: i32,
    strength: f32,
}

fn detect(field: &Heightfield, threshold: f32) -> Vec<Breakline> {
    let mut lines = Vec::new();
    let extent = [field.width, field.height];
    for axis in 0..2 {
        let along = 1 - axis;
        let min_length = (extent[along] / 32).max(8);
        let radius = (extent[axis] / 256 + 1).min(4);
        for across in 1..extent[axis] {
            let point = |position| {
                let mut p = [0; 2];
                p[axis] = across;
                p[along] = position;
                p
            };
            let mut start = 0;
            let mut sign = 0;
            let mut strength = 0.0;
            for position in 0..=extent[along] + 1 {
                let curvature = if position > extent[along] {
                    0.0
                } else {
                    // A rounded bevel changes slope over several samples.
                    // Average along its length to ignore small chips in the edge trace.
                    (-2..=2).map(|offset| {
                        let p = point(position + offset);
                        let mut left = p;
                        let mut right = p;
                        left[axis] -= radius;
                        right[axis] += radius;
                        field.at(left) + field.at(right) - 2.0 * field.at(p)
                    }).sum::<f32>() * 0.2
                };
                let next_sign = if curvature >= threshold { 1 }
                    else if curvature <= -threshold { -1 }
                    else { 0 };
                if next_sign != sign {
                    let length = position - start - 1;
                    if sign != 0 && length >= min_length {
                        lines.push(Breakline { axis, start: point(start), end: point(position - 1), sign, strength });
                    }
                    start = position;
                    sign = next_sign;
                    strength = 0.0;
                }
                strength += curvature.abs();
            }
        }
    }
    lines.sort_unstable_by(|a, b| b.strength.total_cmp(&a.strength)
        .then(a.start.cmp(&b.start)).then(a.end.cmp(&b.end)));
    lines
}

fn same_shoulder(a: &Breakline, b: &Breakline, extent: [i32; 2]) -> bool {
    if a.axis != b.axis || a.sign != b.sign {
        return false;
    }
    let axis = a.axis;
    let nearby = (a.start[axis] - b.start[axis]).abs() <= (extent[axis] / 256 + 1).min(4);
    let along = 1 - axis;
    let overlap = a.end[along].min(b.end[along]) - a.start[along].max(b.start[along]);
    nearby && overlap * 4 >= (b.end[along] - b.start[along]) * 3
}

/// Mirror any boundary subdivision to the opposite side of the repeat.
fn insert(mesh: &mut Cdt, p: Point, field: &Heightfield) -> Option<FixedVertexHandle> {
    let add = |mesh: &mut Cdt, [x, y]: Point| mesh.insert(Point2::new(f64::from(x), f64::from(y))).ok();
    let main = add(mesh, p)?;
    let opposite = |value, extent| if value == 0 { extent } else if value == extent { 0 } else { value };
    let other = [opposite(p[0], field.width), opposite(p[1], field.height)];
    if p[0] != other[0] {
        add(mesh, [other[0], p[1]])?;
    }
    if p[1] != other[1] {
        add(mesh, [p[0], other[1]])?;
    }
    if p[0] != other[0] && p[1] != other[1] {
        add(mesh, other)?;
    }
    Some(main)
}

fn texel(p: Point2<f64>) -> Point {
    [p.x.round() as i32, p.y.round() as i32]
}

fn finish(mesh: &Cdt, field: &Heightfield, error: f32) -> Option<SourceMesh> {
    let mut result = SourceMesh {
        vertices: Vec::with_capacity(mesh.num_vertices()),
        indices: Vec::with_capacity(mesh.num_inner_faces() * 3),
        remaining_error: error,
        ..SourceMesh::default()
    };
    for handle in mesh.vertices() {
        let p = texel(handle.position());
        let mut vertex = SourceVertex { height: field.at(p), ..SourceVertex::default() };
        vertex.set_sample(p, field.width, field.height);
        result.vertices.push(vertex);
    }
    for face in mesh.inner_faces() {
        let [a, b, c] = face.vertices().map(|v| v.fix().index() as u32);
        result.indices.extend([a, c, b]);
    }
    valid_cache(&mut result, field.width, field.height, true).then_some(result)
}

pub(in crate::scene::hmm) fn generate_breaklines(
    field: &Heightfield, max_error: f32, max_triangles: i32,
) -> Option<SourceMesh> {
    // Limit work for the optional detector and refinement passes.
    if field.values.len() > 1024 * 1024 || max_triangles < 8 {
        return None;
    }
    let threshold = (max_error * 0.25).clamp(3.0 / 255.0, 8.0 / 255.0);
    let lines = detect(field, threshold);
    if lines.is_empty() {
        return None;
    }
    let mut mesh = Cdt::new();
    insert(&mut mesh, [0, 0], field)?;
    let budget = max_triangles as usize;
    let line_budget = (budget / 12).clamp(1, 32);
    let mut selected = Vec::with_capacity(line_budget);
    for line in lines {
        if selected.iter().any(|kept| same_shoulder(kept, &line, [field.width, field.height])) {
            continue;
        }
        let from = insert(&mut mesh, line.start, field)?;
        let to = insert(&mut mesh, line.end, field)?;
        // Creases are axis aligned, so any crossing is another integer sample.
        mesh.add_constraint_and_split(from, to, |p| {
            let [x, y] = texel(p);
            Point2::new(f64::from(x), f64::from(y))
        });
        if mesh.num_inner_faces() > budget {
            return None;
        }
        selected.push(line);
        if selected.len() == line_budget {
            break;
        }
    }

    // Seeded bevels can meet the coarse height tolerance while leaving visible
    // facets between constraints. Refine more tightly while retaining the same
    // triangle budget. Batch insertions also bound work on noisy sources.
    let refinement_error = max_error * 0.5;
    for pass in 0..=12 {
        let mut candidates = Vec::new();
        let mut error = 0.0_f32;
        for face in mesh.inner_faces() {
            let [a, b, c] = face.positions().map(texel);
            let (point, residual) = find_candidate(field, a, c, b);
            error = error.max(residual);
            if residual > refinement_error {
                candidates.push((point, residual));
            }
        }
        if candidates.is_empty() {
            return finish(&mesh, field, error);
        }
        if pass == 12 || mesh.num_inner_faces() >= budget {
            break;
        }
        candidates.sort_unstable_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        let before = mesh.num_vertices();
        let mut added = BTreeSet::new();
        for (point, _) in candidates {
            if added.insert(field.wrap_point(point)) {
                insert(&mut mesh, point, field)?;
            }
            if mesh.num_inner_faces() > budget {
                return None;
            }
            if mesh.num_vertices() - before >= 64 {
                break;
            }
        }
        if mesh.num_vertices() == before {
            break;
        }
    }
    None
}
