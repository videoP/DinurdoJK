//! `r_riverPromotionDebug`: what river promotion decided for each body of
//! authored water, and where its sources and drains are. BSP (Z-up) coordinates.
use super::{Body, Face};
use jka_assets::bsp::{Bsp, DebugVolumeMesh};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Not shaped or painted like a river.
    NotRiver,
    /// A river candidate that keeps its authored draw.
    Rejected,
    River,
}

#[derive(Clone, Debug)]
pub struct Terminal {
    pub source: bool,
    pub reason: &'static str,
    /// Centre of the strip, on the water.
    pub position: [f32; 3],
    /// Simulation cells that add or remove water.
    pub cells: Vec<[f32; 3]>,
    /// Units it holds the water above (or below) the map's own level, before `r_riverPromotionFlow`.
    pub push: f32,
}

#[derive(Clone, Debug)]
pub struct BodyDebug {
    pub shader: String,
    pub outcome: Outcome,
    pub reason: String,
    pub plan: Option<u64>,
    pub center: [f32; 3],
    pub triangles: Vec<[[f32; 3]; 3]>,
    /// Painted flow samples: position and direction with speed.
    pub flow: Vec<([f32; 3], [f32; 2])>,
    pub terminals: Vec<Terminal>,
    pub dx: f32,
}

impl BodyDebug {
    pub(in crate::scene) fn new(bsp: &Bsp, body: &Body) -> Self {
        let extent = (body.max[0] - body.min[0]).max(body.max[1] - body.min[1]);
        let reason = if body.candidate {
            String::new()
        } else if body.faces.iter().all(Face::is_fall) {
            "waterfall".to_owned()
        } else if extent < 384.0 || body.area < 8192.0 {
            "too small for a river".to_owned()
        } else if body.elongation < 2.0 {
            format!(
                "broad water without a fast steady flow (shape {:.1}, painted speed {:.0}, a river needs 3.5 or {:.0})",
                body.elongation, body.speed, super::FAST_FLOW
            )
        } else {
            format!(
                "not enough river evidence (shape {:.1}, painted speed {:.0}, drop {:.0}, {} water effects)",
                body.elongation, body.speed, body.max[2] - body.min[2], body.evidence
            )
        };
        Self {
            shader: body.faces.first().map_or_else(String::new, |f| {
                String::from_utf8_lossy(&bsp.shaders[f.shader].name).into_owned()
            }),
            outcome: if body.candidate { Outcome::Rejected } else { Outcome::NotRiver },
            reason,
            plan: None,
            center: std::array::from_fn(|k| (body.min[k] + body.max[k]) * 0.5),
            triangles: body.faces.iter().flat_map(|f| f.triangles.iter().map(|t| t.points)).collect(),
            flow: Vec::new(),
            terminals: Vec::new(),
            dx: 0.0,
        }
    }
}

const RIVER: [u8; 4] = [40, 140, 255, 90];
const REJECTED: [u8; 4] = [255, 150, 30, 100];
const NOT_RIVER: [u8; 4] = [150, 150, 150, 70];
const SOURCE: [u8; 4] = [40, 255, 90, 200];
const DRAIN: [u8; 4] = [255, 45, 40, 200];
const FLOW: [u8; 4] = [255, 255, 255, 255];

/// Water tint, source and drain cells with a beacon over each, and flow arrows.
pub fn mesh(bodies: &[BodyDebug]) -> Option<DebugVolumeMesh> {
    // Clear of the authored sheet and of small waves; the view is depth tested.
    const LIFT: f32 = 6.0;
    let mut mesh = DebugVolumeMesh::default();
    for body in bodies {
        let color = match body.outcome {
            Outcome::NotRiver => NOT_RIVER,
            Outcome::Rejected => REJECTED,
            Outcome::River => RIVER,
        };
        for triangle in &body.triangles {
            let base = mesh.positions.len() as u32;
            mesh.positions.extend(triangle.map(|p| [p[0], p[1], p[2] + LIFT]));
            mesh.colors.extend([color; 3]);
            mesh.triangle_indices.extend([base, base + 1, base + 2]);
        }
        for &(p, v) in &body.flow {
            let speed = v[0].hypot(v[1]);
            if speed < 1.0 {
                continue;
            }
            let d = v.map(|c| c / speed);
            let z = p[2] + LIFT + 2.0;
            let at = |along: f32, side: f32| {
                [p[0] + d[0] * along - d[1] * side, p[1] + d[1] * along + d[0] * side, z]
            };
            mesh.push_line(at(-24.0, 0.0), at(24.0, 0.0), FLOW);
            mesh.push_line(at(24.0, 0.0), at(12.0, 8.0), FLOW);
            mesh.push_line(at(24.0, 0.0), at(12.0, -8.0), FLOW);
        }
        for terminal in &body.terminals {
            let color = if terminal.source { SOURCE } else { DRAIN };
            let half = body.dx * 0.5;
            for c in &terminal.cells {
                let z = c[2] + LIFT + 4.0;
                mesh.push_polygon(
                    &[
                        [c[0] - half, c[1] - half, z],
                        [c[0] + half, c[1] - half, z],
                        [c[0] + half, c[1] + half, z],
                        [c[0] - half, c[1] + half, z],
                    ],
                    color,
                );
            }
            let p = terminal.position;
            mesh.push_box([p[0] - 6.0, p[1] - 6.0, p[2]], [p[0] + 6.0, p[1] + 6.0, p[2] + 256.0], color);
        }
    }
    (!mesh.is_empty()).then_some(mesh)
}

/// The same answer in words, for the console.
pub fn describe(bodies: &[BodyDebug]) -> Vec<String> {
    let mut lines = vec![
        "River promotion: blue = river, orange = rejected river, gray = other water, green = source, red = drain, arrows = painted flow".to_owned(),
    ];
    for body in bodies {
        let c = body.center;
        let kind = match body.outcome {
            Outcome::NotRiver => "not a river",
            Outcome::Rejected => "^3REJECTED river^7",
            Outcome::River => "^5RIVER^7",
        };
        let reason = if body.reason.is_empty() { String::new() } else { format!(": {}", body.reason) };
        lines.push(format!("{} at {:.0} {:.0} {:.0}: {kind}{reason}", body.shader, c[0], c[1], c[2]));
        for t in &body.terminals {
            let p = t.position;
            lines.push(format!(
                "  {} at {:.0} {:.0} {:.0} ({}, {} cells, holds the water at {:+.1})",
                if t.source { "^2SOURCE^7" } else { "^1DRAIN^7" }, p[0], p[1], p[2], t.reason, t.cells.len(),
                t.push * jka_river::river_runtime::promotion_flow()
            ));
        }
    }
    if bodies.is_empty() {
        lines.push("no authored water on this map".to_owned());
    }
    lines
}
