//! Whether q3map2 would light a point: its ClusterForPointExt, for finding where TraceGrid lit a
//! light grid probe.
use super::{Bsp, CollisionNode, Plane, LIQUID_CONTENTS};
use std::ops::Range;

/// The BSP tree and the world brushes light can't pass, copied out of the map for a worker.
#[derive(Debug, Clone)]
pub struct OpenSpace {
    nodes: Vec<CollisionNode>,
    planes: Vec<Plane>,
    /// The opaque brushes in each leaf, in `leaf_brushes`; `None` for a solid leaf.
    leaves: Vec<Option<Range<usize>>>,
    leaf_brushes: Vec<u32>,
    /// Each brush's planes, in `side_planes`.
    brushes: Vec<Range<usize>>,
    side_planes: Vec<u32>,
}

impl OpenSpace {
    /// q3map2's GRID_EPSILON, for a probe where the grid puts it.
    pub const AT_PROBE: f32 = 0.0;
    /// For a probe it moved: q3map2's VERTEX_EPSILON with the sign turned. q3map2 accepts a point that far
    /// inside a brush, which can be just under the floor's drawn surface, where a trace sees no sky.
    pub const MOVED: f32 = 0.125;

    /// `None` without a BSP tree.
    pub fn new(bsp: &Bsp) -> Option<Self> {
        const CONTENTS_OPAQUE: u32 = 0x8000;
        const CONTENTS_TRANSLUCENT: u32 = 0x8000_0000;
        let tree = bsp.collision.as_ref()?;
        let world = bsp.models.first()?.brushes.clone();
        // SetupBrushes: no side may be translucent. In q3map2's JKA table each surfaceparm that makes
        // a side translucent also adds TRANSLUCENT or clears OPAQUE, except the liquids.
        let opaque: Vec<bool> = bsp.brushes.iter().enumerate().map(|(index, brush)| {
            world.contains(&index) && !brush.sides.is_empty() && bsp.brush_sides[brush.sides.clone()].iter().all(|side| {
                bsp.shaders.get(side.shader).is_some_and(|shader| shader.contents
                    & (CONTENTS_OPAQUE | CONTENTS_TRANSLUCENT | LIQUID_CONTENTS) == CONTENTS_OPAQUE)
            })
        }).collect();
        let mut side_planes = Vec::new();
        let brushes = bsp.brushes.iter().zip(&opaque).map(|(brush, &opaque)| {
            let first = side_planes.len();
            if opaque { side_planes.extend(bsp.brush_sides[brush.sides.clone()].iter().map(|side| side.plane as u32)); }
            first..side_planes.len()
        }).collect();
        let mut leaf_brushes = Vec::new();
        let leaves = tree.leaves.iter().map(|leaf| (leaf.cluster >= 0).then(|| {
            let first = leaf_brushes.len();
            leaf_brushes.extend(tree.leaf_brushes[leaf.brushes.clone()].iter()
                .filter(|&&brush| opaque[brush]).map(|&brush| brush as u32));
            first..leaf_brushes.len()
        })).collect();
        Some(Self { nodes: tree.nodes.clone(), planes: bsp.planes.clone(), leaves, leaf_brushes, brushes, side_planes })
    }

    /// False in a solid leaf and in an opaque brush, which includes the detail brushes the tree leaves
    /// out. `epsilon` is how far outside a brush still counts as inside it.
    pub fn contains(&self, point: [f32; 3], epsilon: f32) -> bool {
        let distance = |plane: usize| {
            let plane = &self.planes[plane];
            (0..3).map(|i| point[i] * plane.normal[i]).sum::<f32>() - plane.distance
        };
        // `CollisionTree::parse` rejects cycles, so this ends.
        let mut node = 0i32;
        while let Ok(index) = usize::try_from(node) {
            let Some(record) = self.nodes.get(index) else { return false; };
            node = record.children[usize::from(distance(record.plane) < 0.0)];
        }
        let Some(Some(brushes)) = self.leaves.get(-(node + 1) as usize) else { return false; };
        !self.leaf_brushes[brushes.clone()].iter().any(|&brush| {
            self.side_planes[self.brushes[brush as usize].clone()].iter().all(|&plane| distance(plane as usize) <= epsilon)
        })
    }
}
