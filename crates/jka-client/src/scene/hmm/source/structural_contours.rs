//! Contour extraction, supporting-line fits, and constrained triangulation.

use super::{PERIOD, SourceMesh, Structure, Tile};
use crate::scene::hmm::source::Point;
use spade::{ConstrainedDelaunayTriangulation, Point2, Triangulation, handles::FixedVertexHandle};
use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::{FRAC_PI_2, PI};

type Position = [f64; 3];

#[derive(Clone)]
pub(super) struct Path {
    points: Vec<Position>,
    closed: bool,
}

fn xy(p: Position) -> [f64; 2] {
    [p[0], p[1]]
}

struct ContourLevel<'a> {
    structure: &'a Structure,
    level: f64,
    elevation: f64,
    nodes: Vec<Position>,
    connections: Vec<[usize; 2]>,
    lookup: BTreeMap<usize, usize>,
}

impl ContourLevel<'_> {
    fn at(&self, x: usize, y: usize) -> f64 {
        let (w, h) = (self.structure.width, self.structure.height);
        self.structure.data[(y % h) * w + x % w]
    }

    fn edge(&mut self, x: usize, y: usize, axis: usize) -> usize {
        let key = (y * (self.structure.width + 1) + x) * 2 + axis;
        if let Some(&i) = self.lookup.get(&key) {
            return i;
        }
        let a = self.at(x, y);
        let b = self.at(x + usize::from(axis == 0), y + usize::from(axis == 1));
        let t = (self.level - a) / (b - a);
        let mut point = [x as f64, y as f64, self.elevation];
        point[axis] += t;
        let i = self.nodes.len();
        self.nodes.push(point);
        self.connections.push([usize::MAX; 2]);
        self.lookup.insert(key, i);
        i
    }

    fn connect(&mut self, a: usize, b: usize) {
        for (from, to) in [(a, b), (b, a)] {
            let neighbors = &mut self.connections[from];
            let slot = usize::from(neighbors[0] != usize::MAX);
            neighbors[slot] = to;
        }
    }

    fn append_paths(self, output: &mut Vec<Path>) {
        let mut seen = vec![false; self.nodes.len()];
        let open = (0..self.nodes.len()).filter(|&i| self.connections[i][1] == usize::MAX);
        for start in open.chain(0..self.nodes.len()) {
            if seen[start] {
                continue;
            }
            let (mut current, mut previous) = (start, usize::MAX);
            let mut points = Vec::new();
            while current != usize::MAX && !seen[current] {
                seen[current] = true;
                points.push(self.nodes[current]);
                let [a, b] = self.connections[current];
                (previous, current) = (current, if a == previous { b } else { a });
            }
            let closed = current == start && self.connections[start][1] != usize::MAX;
            if closed {
                points.push(points[0]);
                let area = points
                    .windows(2)
                    .map(|p| p[0][0] * p[1][1] - p[0][1] * p[1][0])
                    .sum::<f64>();
                // Isolated islands below this sampling scale belong to the material.
                if area.abs() < 5.0 {
                    continue;
                }
            }
            if points.len() >= 2 {
                output.push(Path { points, closed });
            }
        }
    }
}

pub(super) fn extract(
    structure: &Structure,
    low: f64,
    high: f64,
    levels: usize,
    plateau: bool,
    margin: f64,
) -> Option<Vec<Path>> {
    let mut paths = Vec::new();
    let mut crossings = 0;
    for n in 0..levels {
        // Offset from exact quantized sample values to avoid ambiguous vertex hits.
        let level = low
            + (high - low) * (margin + (1.0 - 2.0 * margin) * n as f64 / (levels - 1) as f64)
            + 0.0137;
        let elevation = if plateau && n == 0 {
            low
        } else if plateau && n == levels - 1 {
            high
        } else {
            level
        };
        let mut contour = ContourLevel {
            structure,
            level,
            elevation,
            nodes: Vec::new(),
            connections: Vec::new(),
            lookup: BTreeMap::new(),
        };
        for y in 0..structure.height {
            for x in 0..structure.width {
                let z = [
                    contour.at(x, y),
                    contour.at(x + 1, y),
                    contour.at(x + 1, y + 1),
                    contour.at(x, y + 1),
                ];
                let above = z.map(|z| z > level);
                let mut crossings = [0; 4];
                let mut count = 0;
                let sides = [(x, y, 0), (x + 1, y, 1), (x, y + 1, 0), (x, y, 1)];
                for (i, &(x, y, axis)) in sides.iter().enumerate() {
                    if above[i] != above[(i + 1) % 4] {
                        crossings[count] = contour.edge(x, y, axis);
                        count += 1;
                    }
                }
                let [a, b, c, d] = crossings;
                if count == 2 {
                    contour.connect(a, b);
                } else if count == 4 {
                    // Bilinear asymptotic decider for ambiguous saddle cells.
                    if (z[0] - level) * (z[2] - level) > (z[1] - level) * (z[3] - level) {
                        contour.connect(a, b);
                        contour.connect(c, d);
                    } else {
                        contour.connect(a, d);
                        contour.connect(c, b);
                    }
                }
            }
        }
        crossings += contour.nodes.len();
        // Densely tangled candidates are a poor fit for the contour model.
        // Bound scratch across all levels and let adaptive refinement handle them.
        if crossings > structure.data.len() * 2 {
            return None;
        }
        contour.append_paths(&mut paths);
    }
    Some(paths)
}

fn distance_squared(p: Position, a: Position, b: Position) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len = dx * dx + dy * dy;
    let u = if len != 0.0 {
        (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / len).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (p[0] - a[0] - u * dx).powi(2) + (p[1] - a[1] - u * dy).powi(2)
}

fn simplify(path: &Path, epsilon: f64) -> Vec<usize> {
    let points = &path.points;
    if points.len() <= 3 {
        return (0..points.len()).collect();
    }
    let end = points.len() - 1;
    let mut keep = vec![false; points.len()];
    keep[0] = true;
    keep[end] = true;
    let mut pending = Vec::new();
    if path.closed {
        let opposite = (1..end)
            .max_by(|&a, &b| {
                distance_squared(points[a], points[0], points[0])
                    .total_cmp(&distance_squared(points[b], points[0], points[0]))
                    .then(b.cmp(&a))
            })
            .unwrap_or(1);
        keep[opposite] = true;
        pending.extend([(0, opposite), (opposite, end)]);
    } else {
        pending.push((0, end));
    }
    while let Some((a, b)) = pending.pop() {
        let mut worst = epsilon * epsilon;
        let mut candidate = None;
        for i in a + 1..b {
            let delta = distance_squared(points[i], points[a], points[b]);
            if delta > worst {
                worst = delta;
                candidate = Some(i);
            }
        }
        if let Some(i) = candidate {
            keep[i] = true;
            pending.extend([(a, i), (i, b)]);
        }
    }
    let out = keep
        .into_iter()
        .enumerate()
        .filter_map(|(i, keep)| keep.then_some(i))
        .collect::<Vec<_>>();
    if path.closed && out.len() < 4 {
        (0..points.len()).collect()
    } else {
        out
    }
}

fn fit_line(
    points: &[Position],
    epsilon: f64,
    frame: f64,
    confidence: f64,
) -> ([f64; 2], [f64; 2]) {
    let a = points[0];
    let b = points[points.len() - 1];
    let delta = [b[0] - a[0], b[1] - a[1]];
    let length = delta[0].hypot(delta[1]);
    let center = [
        points.iter().map(|p| p[0]).sum::<f64>(),
        points.iter().map(|p| p[1]).sum::<f64>(),
    ]
    .map(|sum| sum / points.len() as f64);
    let (mut xx, mut covariance, mut yy) = (0.0, 0.0, 0.0);
    for p in points {
        let (x, y) = (p[0] - center[0], p[1] - center[1]);
        xx += x * x;
        covariance += x * y;
        yy += y * y;
    }
    let mut angle = 0.5 * (2.0 * covariance).atan2(xx - yy);
    let mut direction = [angle.cos(), angle.sin()];
    if direction[0] * delta[0] + direction[1] * delta[1] < 0.0 {
        angle += PI;
        direction = direction.map(|v| -v);
    }
    let error = |[u, v]: [f64; 2]| {
        points
            .iter()
            .map(|p| ((p[0] - center[0]) * v - (p[1] - center[1]) * u).abs())
            .fold(0.0, f64::max)
    };
    if length < 8.0 || error(direction) > epsilon * 1.2 {
        return (xy(a), delta.map(|v| v / length.max(f64::MIN_POSITIVE)));
    }
    if confidence > 0.30 && length >= 12.0 {
        let target = frame + ((angle - frame) / FRAC_PI_2).round() * FRAC_PI_2;
        let snapped = [target.cos(), target.sin()];
        if (angle - target).sin().abs() < 0.14 && error(snapped) <= epsilon * 1.15 {
            direction = snapped;
        }
    }
    (center, direction)
}

fn fit_path(
    path: &Path,
    knots: &[usize],
    structure: &Structure,
    epsilon: f64,
    frame: f64,
    confidence: f64,
) -> Option<Vec<Position>> {
    if !path.closed || knots.len() < 4 {
        return None;
    }
    let lines = knots
        .windows(2)
        .map(|span| fit_line(&path.points[span[0]..=span[1]], epsilon, frame, confidence))
        .collect::<Vec<_>>();
    let n = lines.len();
    let mut output = Vec::with_capacity(n + 1);
    for (i, &(b, db)) in lines.iter().enumerate() {
        let (a, da) = lines[(i + n - 1) % n];
        let det = da[0] * db[1] - da[1] * db[0];
        let p = path.points[knots[i]];
        let mut fitted = p;
        if det.abs() > 0.18 {
            let t = ((b[0] - a[0]) * db[1] - (b[1] - a[1]) * db[0]) / det;
            fitted[0] = a[0] + t * da[0];
            fitted[1] = a[1] + t * da[1];
        }
        let [x, y, _] = fitted;
        if !(x.is_finite()
            && y.is_finite()
            && x > 0.0
            && x < structure.width as f64
            && y > 0.0
            && y < structure.height as f64)
            || distance_squared(fitted, p, p) > (epsilon * 1.8).powi(2)
        {
            return None;
        }
        output.push(fitted);
    }
    output.push(output[0]);
    for (i, span) in knots.windows(2).enumerate() {
        let (a, b) = (output[i], output[i + 1]);
        let (u, v) = (path.points[span[0]], path.points[span[1]]);
        if (b[0] - a[0]) * (v[0] - u[0]) + (b[1] - a[1]) * (v[1] - u[1]) <= 0.0
            || path.points[span[0]..=span[1]]
                .iter()
                .any(|&p| distance_squared(p, a, b) > (epsilon * 1.85).powi(2))
        {
            return None;
        }
    }
    Some(output)
}

pub(super) fn regularize(paths: &[Path], structure: &Structure, epsilon: f64) -> Vec<Path> {
    let simplified = paths
        .iter()
        .map(|path| (path, simplify(path, epsilon)))
        .collect::<Vec<_>>();
    // A fourfold circular vote identifies the dominant orthogonal frame.
    let (mut c, mut s, mut sum) = (0.0_f64, 0.0_f64, 0.0_f64);
    for (path, knots) in &simplified {
        for span in knots.windows(2) {
            let (a, b) = (path.points[span[0]], path.points[span[1]]);
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let length = dx.hypot(dy);
            if length >= 12.0 {
                let angle = 4.0 * dy.atan2(dx);
                c += length * angle.cos();
                s += length * angle.sin();
                sum += length;
            }
        }
    }
    let frame = s.atan2(c) / 4.0;
    let confidence = if sum > 0.0 { c.hypot(s) / sum } else { 0.0 };
    simplified
        .into_iter()
        .map(|(path, knots)| {
            let points = fit_path(path, &knots, structure, epsilon, frame, confidence)
                .unwrap_or_else(|| knots.into_iter().map(|i| path.points[i]).collect());
            Path {
                points,
                closed: path.closed,
            }
        })
        .collect()
}

#[derive(Default)]
struct Graph {
    vertices: Vec<(Point, f64)>,
    by_point: BTreeMap<Point, usize>,
    constraints: BTreeSet<[usize; 2]>,
}

impl Graph {
    fn add(&mut self, p: Point, height: f64) -> Option<usize> {
        if let Some(&i) = self.by_point.get(&p) {
            return ((self.vertices[i].1 - height).abs() < 1e-6).then_some(i);
        }
        let i = self.vertices.len();
        self.vertices.push((p, height));
        self.by_point.insert(p, i);
        Some(i)
    }

    fn mirror_boundary(&mut self) -> Option<()> {
        let count = self.vertices.len();
        for i in 0..count {
            let ([x, y], height) = self.vertices[i];
            if x == 0 || x == PERIOD {
                self.add([PERIOD - x, y], height)?;
            }
            if y == 0 || y == PERIOD {
                self.add([x, PERIOD - y], height)?;
            }
        }
        Some(())
    }
}

pub(super) fn triangulate(
    tile: Tile,
    structure: &Structure,
    paths: &[Path],
    epsilon: f64,
    budget: usize,
) -> Option<SourceMesh> {
    let mut graph = Graph::default();
    for path in paths {
        let mut previous: Option<usize> = None;
        for i in simplify(path, epsilon) {
            let p = path.points[i];
            let point = tile.point(xy(p));
            let current = graph.add(point, p[2])?;
            if let Some(a) = previous.filter(|&a| a != current) {
                graph.constraints.insert([a.min(current), a.max(current)]);
            }
            previous = Some(current);
        }
        if graph.vertices.len() > budget + 4 {
            return None;
        }
    }
    for p in [[0, 0], [PERIOD, 0], [PERIOD, PERIOD], [0, PERIOD]] {
        graph.add(p, structure.data[0])?;
    }
    graph.mirror_boundary()?;
    if graph.vertices.len() > budget + 4 {
        return None;
    }

    // CDT covers convex hull and holes in one mesh, including all contour
    // constraints. Reject intersections introduced when simplifying or fitting.
    let vertices = graph
        .vertices
        .iter()
        .map(|&([x, y], _)| Point2::new(f64::from(x), f64::from(y)))
        .collect();
    let constraints = graph.constraints.into_iter().collect::<Vec<_>>();
    let mut conflicts = false;
    let cdt = ConstrainedDelaunayTriangulation::<Point2<f64>>::try_bulk_load_cdt(
        vertices,
        constraints.clone(),
        |_| {
            conflicts = true;
        },
    )
    .ok()?;
    if conflicts
        || cdt.num_inner_faces() > budget
        || constraints.iter().any(|&[a, b]| {
            !cdt.exists_constraint(
                FixedVertexHandle::from_index(a),
                FixedVertexHandle::from_index(b),
            )
        })
    {
        return None;
    }
    let mut mesh = SourceMesh::default();
    mesh.vertices
        .extend(graph.vertices.into_iter().map(|(p, z)| tile.vertex(p, z)));
    for face in cdt.inner_faces() {
        let [a, b, c] = face.vertices().map(|vertex| vertex.fix().index() as u32);
        mesh.indices.extend([a, c, b]);
    }
    tile.validate(&mut mesh).then_some(mesh)
}
