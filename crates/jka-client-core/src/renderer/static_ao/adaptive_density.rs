//! Shared adaptive receiver-cell topology, extracted from baked AO.
//! Coordinates are half-open integer rectangles on a virtual fine grid.
//! A signal consumer chooses the grid density and supplies a sampler that
//! reconstructs receiver geometry at the requested UV; no positions/normals
//! are retained in the leaf records. The leaf visitor is deliberately separate
//! from the dense resolve, so a future tile atlas can retain the fine leaves.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::renderer) struct AdaptiveCell {
    pub(in crate::renderer) x0: u32,
    pub(in crate::renderer) y0: u32,
    pub(in crate::renderer) x1: u32,
    pub(in crate::renderer) y1: u32,
}


pub(in crate::renderer) fn cell_points(
    width: u32,
    cell: AdaptiveCell,
) -> [usize; 9] {
    let x0 = cell.x0;
    let y0 = cell.y0;
    let x1 = cell.x1.saturating_sub(1);
    let y1 = cell.y1.saturating_sub(1);
    let xc = (x0 + x1) / 2;
    let yc = (y0 + y1) / 2;
    let index = |x: u32, y: u32| y as usize * width as usize + x as usize;
    [
        index(x0, y0),
        index(x1, y0),
        index(x0, y1),
        index(x1, y1),
        index(xc, y0),
        index(xc, y1),
        index(x0, yc),
        index(x1, yc),
        index(xc, yc),
    ]
}


pub(in crate::renderer) fn subdivide_cell(
    cell: AdaptiveCell,
    output: &mut Vec<AdaptiveCell>,
) {
    let width = cell.x1 - cell.x0;
    let height = cell.y1 - cell.y0;
    if width <= 1 && height <= 1 {
        return;
    }
    let xm = if width > 1 {
        cell.x0 + width / 2
    } else {
        cell.x1
    };
    let ym = if height > 1 {
        cell.y0 + height / 2
    } else {
        cell.y1
    };
    let xs = if width > 1 {
        [(cell.x0, xm), (xm, cell.x1)]
    } else {
        [(cell.x0, cell.x1), (cell.x1, cell.x1)]
    };
    let ys = if height > 1 {
        [(cell.y0, ym), (ym, cell.y1)]
    } else {
        [(cell.y0, cell.y1), (cell.y1, cell.y1)]
    };
    for &(y0, y1) in &ys {
        if y0 >= y1 {
            continue;
        }
        for &(x0, x1) in &xs {
            if x0 < x1 {
                output.push(AdaptiveCell { x0, y0, x1, y1 });
            }
        }
    }
}


/// 4x4 pilot with a single 2x2 refinement of mixed cells (8x8 virtual grid).
/// Values are stored by leaf, not by a dense 8x8 geometry array. The caller
/// may keep the leaf stream for tile storage or resolve it to a single value.
/// This is a bounded coverage estimator; it is not a GPU atlas indirection.
pub(crate) const EDGE_FINE_GRID: u32 = 8;

/// Shared 2x, 4x, 8x storage levels. Lighting tests bilinear reconstruction,
/// while weather must preserve height discontinuities under point sampling.
pub(crate) fn storage_level(mut fits: impl FnMut(usize) -> bool) -> usize {
    if fits(0) { 0 } else if fits(1) { 1 } else { 2 }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::renderer) struct RefinementStats {
    pub samples: u32,
    pub leaves: u32,
    pub refined: u32,
}

fn center(cell: AdaptiveCell) -> [f32; 2] {
    [(cell.x0 + cell.x1) as f32 * (0.5 / EDGE_FINE_GRID as f32) - 0.5,
     (cell.y0 + cell.y1) as f32 * (0.5 / EDGE_FINE_GRID as f32) - 0.5]
}

/// Refine when neighboring pilot samples disagree in any channel. Relative
/// tolerance lets HDR callers use the same topology with a different signal
/// threshold. Visibility callers use absolute error only. Each leaf has an
/// area weight, so a refined cell never counts four times as much as a coarse
/// one. Caller supplies chart ownership/coverage checks and cancellation.
pub(in crate::renderer) fn refine_edge<const C: usize>(
    absolute_error: f32,
    relative_error: f32,
    mut sample: impl FnMut([f32; 2]) -> [f32; C],
    mut leaf: impl FnMut(AdaptiveCell, [f32; C]),
) -> ([f32; C], RefinementStats) {
    const N: usize = 4;
    const STEP: u32 = EDGE_FINE_GRID / N as u32;
    let pilot_cell = |x: usize, y: usize| AdaptiveCell {
        x0: x as u32 * STEP, y0: y as u32 * STEP,
        x1: (x as u32 + 1) * STEP, y1: (y as u32 + 1) * STEP,
    };
    let mut pilot = [[[0.0; C]; N]; N];
    for y in 0..N { for x in 0..N {
        pilot[y][x] = sample(center(pilot_cell(x,y)));
    }}
    let mut stats = RefinementStats { samples: (N*N) as u32, ..Default::default() };
    let mut total = [0.0; C];
    let mut emit = |cell: AdaptiveCell, value: [f32; C]| {
        let weight = ((cell.x1-cell.x0)*(cell.y1-cell.y0)) as f32
            / (EDGE_FINE_GRID*EDGE_FINE_GRID) as f32;
        for i in 0..C { total[i] += value[i]*weight; }
        leaf(cell,value);
    };
    // Reuse the AO's half-open subdivision. One tiny vector per edge, never
    // per leaf or full-atlas sample. Mixed cells use true new receiver rays.
    let mut children = Vec::with_capacity(4);
    for y in 0..N { for x in 0..N {
        let value = pilot[y][x];
        let mut mixed = false;
        'neighbors: for ny in y.saturating_sub(1)..=(y+1).min(N-1) {
            for nx in x.saturating_sub(1)..=(x+1).min(N-1) {
                for c in 0..C {
                    let other = pilot[ny][nx][c];
                    let threshold = absolute_error + relative_error*value[c].abs().max(other.abs());
                    if (value[c]-other).abs() > threshold { mixed = true; break 'neighbors; }
                }
            }
        }
        let cell = pilot_cell(x,y);
        if mixed {
            children.clear();
            subdivide_cell(cell,&mut children);
            stats.refined += 1;
            for &child in &children {
                emit(child,sample(center(child)));
                stats.samples += 1;
                stats.leaves += 1;
            }
        } else {
            emit(cell,value);
            stats.leaves += 1;
        }
    }}
    (total,stats)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn flat_signal_stays_coarse() {
        let (v,s) = refine_edge(0.0625,0.0,|_| [0.375],|_,_| {});
        assert_eq!(v,[0.375]);
        assert_eq!(s,RefinementStats { samples:16, leaves:16, refined:0 });
    }
    #[test]
    fn shadow_step_refines_only_its_neighborhood() {
        let mut cover = [[0u8;8];8];
        let (v,s) = refine_edge(0.0625,0.0,|p| [if p[0]<0.125 {1.0} else {0.0}],|cell,_| {
            for y in cell.y0..cell.y1 { for x in cell.x0..cell.x1 {
                cover[y as usize][x as usize] += 1;
            }}
        });
        assert_eq!(v,[0.625]);
        assert_eq!(s.refined,8);
        assert_eq!(s.samples,48);
        assert_eq!(s.leaves,40);
        assert!(cover.iter().flatten().all(|&n| n==1));
    }
    #[test]
    fn any_color_channel_can_refine() {
        let (_,s) = refine_edge(0.0625,0.0,|p| [0.0, if p[1]<0.0 {2.0} else {1.0}, 0.0],|_,_| {});
        assert_eq!(s.refined,8);
    }
    #[test]
    fn ao_split_keeps_odd_rectangles_and_thin_cells_covered() {
        let cell=AdaptiveCell{x0:2,y0:3,x1:3,y1:8};
        let mut children=Vec::new(); subdivide_cell(cell,&mut children);
        assert_eq!(children.len(),2);
        assert_eq!(children[0],AdaptiveCell{x0:2,y0:3,x1:3,y1:5});
        assert_eq!(children[1],AdaptiveCell{x0:2,y0:5,x1:3,y1:8});
    }
}
