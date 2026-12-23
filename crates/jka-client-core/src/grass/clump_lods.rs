//! Single-triangle LODs of the Fluid Ninja clump tiles, made from the pack's lowest
//! mesh when it is loaded. HOST ADDITION: the level draws SM_Grass's own three LODs.
use glam::Vec3;
use std::collections::HashMap;
use std::ops::Range;

/// One LOD: triangles a tile (one per blade) and their root width, mesh cm. A tile is
/// about 10 x 12: every width covers it from the side.
pub(super) struct TriangleLod { pub blades: usize, pub width: f32 }

/// Share of a blade's lean that its triangle keeps. The shader widens distant tiles, lean
/// included: at full lean the blades would lie down and leave the skyline bare.
const LEAN: f32 = 0.5;

const POSITION: Range<usize> = 0..12;
const NORMAL: usize = 12;
const UV: usize = 20;

struct Vertices<'a> { bytes: &'a [u8], stride: usize }

impl Vertices<'_> {
    fn of(&self, index: u16) -> &[u8] { &self.bytes[usize::from(index) * self.stride..][..self.stride] }
    fn position(&self, index: u16) -> Vec3 {
        let vertex = self.of(index);
        Vec3::from_array(std::array::from_fn(|axis| f32::from_le_bytes(std::array::from_fn(|byte| vertex[axis * 4 + byte]))))
    }
    fn normal(&self, index: u16) -> Vec3 {
        let vertex = self.of(index);
        Vec3::from_array(std::array::from_fn(|axis| f32::from(vertex[NORMAL + axis] as i8)))
    }
    /// 1 at the root, 0 at the tip.
    fn v(&self, index: u16) -> u16 { let vertex = self.of(index); u16::from_le_bytes([vertex[UV + 2], vertex[UV + 3]]) }
}

/// Root corners and tip.
struct Blade { root: [u16; 2], tip: u16 }

/// A tile's triangles as blades: the parts that share corner positions, root first.
fn parts(vertices: &Vertices<'_>, indices: &[u16]) -> impl Iterator<Item = Vec<u16>> {
    fn find(parents: &mut [usize], mut at: usize) -> usize {
        while parents[at] != at { parents[at] = parents[parents[at]]; at = parents[at]; }
        at
    }
    let mut corners = HashMap::<[u8; 12], usize>::new();
    let nodes: Vec<usize> = indices.iter().map(|index| {
        let next = corners.len();
        *corners.entry(std::array::from_fn(|byte| vertices.of(*index)[POSITION][byte])).or_insert(next)
    }).collect();
    let mut parents: Vec<usize> = (0..corners.len()).collect();
    for triangle in nodes.chunks_exact(3) {
        for other in &triangle[1..] {
            let (a, b) = (find(&mut parents, triangle[0]), find(&mut parents, *other));
            parents[a] = b;
        }
    }
    let mut parts = std::collections::BTreeMap::<usize, Vec<u16>>::new();
    for (index, node) in indices.iter().zip(&nodes) { parts.entry(find(&mut parents, *node)).or_default().push(*index); }
    parts.into_values().map(|mut part| {
        part.sort_unstable_by_key(|index| std::cmp::Reverse(vertices.v(*index)));
        part
    }).collect::<Vec<_>>().into_iter()
}

fn blades(vertices: &Vertices<'_>, indices: &[u16]) -> Vec<Blade> {
    parts(vertices, indices).filter_map(|part| {
        let first = *part.first()?;
        let second = *part.iter().find(|index| vertices.position(**index) != vertices.position(first))?;
        Some(Blade { root: [first, second], tip: *part.last()? })
    }).collect()
}

/// Per vertex the root (mesh xy) of its blade, toward which a burning blade shrinks.
pub(super) fn blade_roots(vertices: &[u8], stride: usize, indices: &[u16], ranges: impl Iterator<Item = Range<u32>>) -> Vec<[f32; 2]> {
    let mesh = Vertices { bytes: vertices, stride };
    let mut roots = vec![[0.0; 2]; vertices.len() / stride];
    for range in ranges {
        for part in parts(&mesh, &indices[range.start as usize..range.end as usize]) {
            let Some(first) = part.first().map(|index| mesh.position(*index)) else { continue };
            let second = part.iter().map(|index| mesh.position(*index)).find(|position| *position != first).unwrap_or(first);
            let root = ((first + second) * 0.5).truncate().to_array();
            for index in part { roots[usize::from(index)] = root; }
        }
    }
    roots
}

/// The blades that stand for the tile: evenly spread ones (always the one farthest from
/// those already taken), each replaced by the tallest blade around it.
fn spread(vertices: &Vertices<'_>, blades: &[Blade], count: usize) -> Vec<usize> {
    let roots: Vec<_> = blades.iter()
        .map(|blade| ((vertices.position(blade.root[0]) + vertices.position(blade.root[1])) * 0.5).truncate()).collect();
    let height = |blade: usize| vertices.position(blades[blade].tip).z;
    let Some(first) = (0..blades.len()).max_by(|a, b| height(*a).total_cmp(&height(*b))) else { return Vec::new() };
    let mut taken = vec![first];
    while taken.len() < count.min(blades.len()) {
        let gap = |blade: usize| taken.iter().map(|other| roots[blade].distance_squared(roots[*other])).fold(f32::INFINITY, f32::min);
        let Some(next) = (0..blades.len()).filter(|blade| !taken.contains(blade)).max_by(|a, b| gap(*a).total_cmp(&gap(*b)))
            else { break };
        taken.push(next);
    }
    let mut tallest = taken.clone();
    for blade in 0..blades.len() {
        let distance = |other: usize| roots[blade].distance_squared(roots[taken[other]]);
        let group = (0..taken.len()).min_by(|a, b| distance(*a).total_cmp(&distance(*b))).unwrap_or(0);
        if height(blade) > height(tallest[group]) { tallest[group] = blade; }
    }
    tallest
}

/// Append `lod` of the tile drawn by `source` to the mesh. Returns its index range.
pub(super) fn append(vertices: &mut Vec<u8>, stride: usize, indices: &mut Vec<u16>, source: Range<u32>, lod: &TriangleLod) -> Range<u32> {
    let first = indices.len() as u32;
    let mut added = Vec::new();
    let mut triangles = Vec::new();
    {
        let mesh = Vertices { bytes: vertices, stride };
        let blades = blades(&mesh, &indices[source.start as usize..source.end as usize]);
        for blade in spread(&mesh, &blades, lod.blades) {
            let Blade { root: [left, right], tip } = blades[blade];
            let (a, b, top) = (mesh.position(left), mesh.position(right), mesh.position(tip));
            let (middle, half) = ((a + b) * 0.5, (b - a).normalize_or(Vec3::X) * (lod.width * 0.5));
            let top = Vec3::new(middle.x, middle.y, 0.0).lerp(Vec3::new(top.x, top.y, 0.0), LEAN).with_z(top.z);
            let corners = [(left, middle - half), (right, middle + half), (tip, top)];
            // Keep the file's winding: counter-clockwise about the normals.
            let facing = (corners[1].1 - corners[0].1).cross(corners[2].1 - corners[0].1).dot(mesh.normal(left));
            let base = (vertices.len() + added.len()) / stride;
            let Ok(base) = u16::try_from(base + 2).map(|last| last - 2) else { break };
            for (index, position) in corners {
                added.extend(position.to_array().iter().flat_map(|v| v.to_le_bytes()));
                added.extend_from_slice(&mesh.of(index)[POSITION.end..]);
            }
            triangles.extend(if facing >= 0.0 { [base, base + 1, base + 2] } else { [base, base + 2, base + 1] });
        }
    }
    vertices.extend(added);
    indices.extend(triangles);
    first..indices.len() as u32
}
