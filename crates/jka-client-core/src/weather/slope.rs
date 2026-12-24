//! Which way the snow ground falls, for the downhill drift of the Fluid Ninja snow and
//! sand sims (`r_snowSlopeDrift`, `r_sandSlopeDrift`): UE's VeloFromLandscapeGradient
//! with the weather field's snow heights as the landscape. Built once per map.
use super::rain::WEATHER_NO_SURFACE_HEIGHT;
use super::CpuField;

/// Side of a cell in map units, 41 cm. A stair tread is no longer than this, so a
/// flight of stairs falls evenly instead of in single steps.
const CELL: f32 = 16.0;
/// Sim velocity per unit of slope: the Snow level's Stage 1 sim takes .3 of the height
/// difference in cm across one of its 33.3 cm landscape texels.
const PUSH: f32 = 0.3 * 100.0 / 3.0;
/// VeloFromLandscapeGradClamp. Limits the length, not each axis as in UE: BSP ramps are
/// far steeper than its landscape and would all drift diagonally.
const PUSH_MAX: f32 = 2.0;

pub struct SlopeField {
    /// Render-space XZ of the first cell's centre.
    first: [f32; 2],
    inv_cell: [f32; 2],
    size: [usize; 2],
    /// Downhill push along render X/Z, 127 = `PUSH_MAX`. At most 2 MB.
    push: Vec<[i8; 2]>,
}

impl SlopeField {
    pub fn build(field: &CpuField) -> Self {
        let info = field.info();
        let texels = [info.width as usize, info.height as usize];
        let texel: [f32; 2] = std::array::from_fn(|i| 1.0 / (info.inv_extent_xz[i] * texels[i] as f32));
        let stride = texel.map(|side| (CELL / side).round().max(1.0) as usize);
        let size: [usize; 2] = std::array::from_fn(|i| (texels[i] / stride[i]).max(1));
        let cell: [f32; 2] = std::array::from_fn(|i| texel[i] * stride[i] as f32);
        let storeys = |x: usize, z: usize| field.snow_storeys(x * stride[0] + stride[0] / 2, z * stride[1] + stride[1] / 2);
        let mut push = vec![[0i8; 2]; size[0] * size[1]];
        for z in 0..size[1] {
            for x in 0..size[0] {
                let own = storeys(x, z)[0];
                if own <= WEATHER_NO_SURFACE_HEIGHT + 1.0 { continue; }
                // The neighbour's storey this ground continues on.
                let near = |x: usize, z: usize| storeys(x, z).into_iter()
                    .filter(|&h| h > WEATHER_NO_SURFACE_HEIGHT + 1.0)
                    .min_by(|a, b| (a - own).abs().total_cmp(&(b - own).abs()));
                let along_x = (x > 0 && x + 1 < size[0]).then(|| (near(x - 1, z), near(x + 1, z)));
                let along_z = (z > 0 && z + 1 < size[1]).then(|| (near(x, z - 1), near(x, z + 1)));
                let mut fall = [fall(along_x, own, cell[0]) * PUSH, fall(along_z, own, cell[1]) * PUSH];
                let length = fall[0].hypot(fall[1]);
                if length > PUSH_MAX { fall = fall.map(|v| v * PUSH_MAX / length); }
                push[z * size[0] + x] = fall.map(|v| (v / PUSH_MAX * 127.0).round() as i8);
            }
        }
        Self {
            first: std::array::from_fn(|i| info.min_xz[i] + ((stride[i] / 2) as f32 + 0.5) * texel[i]),
            inv_cell: cell.map(f32::recip),
            size,
            push,
        }
    }

    /// Downhill velocity at the cells of a square sim window, in its UE axes (u = map X,
    /// v = minus render Z). `centre` and `extent` are in map units.
    pub fn fill(&self, centre: [f32; 2], extent: f32, strength: f32, cells: usize, out: &mut [[f32; 2]]) {
        let scale = strength * PUSH_MAX / 127.0;
        let offset = |i: usize| ((i as f32 + 0.5) / cells as f32 - 0.5) * extent;
        // Cell and blend toward the next one, on the map only.
        let locate = |axis: usize, position: f32| {
            let p = (position - self.first[axis]) * self.inv_cell[axis];
            (p >= 0.0 && p < (self.size[axis] - 1) as f32).then(|| (p as usize, p.fract()))
        };
        let columns: Vec<Option<(usize, f32)>> = (0..cells).map(|i| locate(0, centre[0] + offset(i))).collect();
        for (row, line) in out.chunks_exact_mut(cells).enumerate() {
            let Some((z, fz)) = locate(1, centre[1] - offset(row)) else { line.fill([0.0; 2]); continue };
            let near = &self.push[z * self.size[0]..][..self.size[0]];
            let far = &self.push[(z + 1) * self.size[0]..][..self.size[0]];
            for (value, column) in line.iter_mut().zip(&columns) {
                let Some((x, fx)) = *column else { *value = [0.0; 2]; continue };
                let blend = |axis: usize| {
                    let along = |cells: &[[i8; 2]]| {
                        let (a, b) = (f32::from(cells[x][axis]), f32::from(cells[x + 1][axis]));
                        a + (b - a) * fx
                    };
                    let (a, b) = (along(near), along(far));
                    (a + (b - a) * fz) * scale
                };
                *value = [blend(0), -blend(1)];
            }
        }
    }
}

/// Height lost per unit along an axis: the gentler of the two sides, and nothing where
/// they disagree. Kerbs, ledges, roof edges and ridges have a slope on one side only,
/// so snow does not shoot over them.
fn fall(sides: Option<(Option<f32>, Option<f32>)>, own: f32, cell: f32) -> f32 {
    let Some((Some(before), Some(after))) = sides else { return 0.0 };
    let (above, below) = (before - own, own - after);
    if above * below <= 0.0 { return 0.0; }
    above.signum() * above.abs().min(below.abs()) / cell
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::weather::rain::WeatherOcclusionInfo;

    /// 512 x 512 units of ground, 8 per texel.
    fn slopes(height: impl Fn(f32, f32) -> f32) -> SlopeField {
        let info = WeatherOcclusionInfo { min_xz: [0.0; 2], inv_extent_xz: [1.0 / 512.0; 2], width: 64, height: 64 };
        let ground: Vec<[f32; 3]> = (0..64 * 64).map(|i| {
            let y = height((i % 64) as f32 * 8.0 + 4.0, (i / 64) as f32 * 8.0 + 4.0);
            [y, WEATHER_NO_SURFACE_HEIGHT, WEATHER_NO_SURFACE_HEIGHT]
        }).collect();
        SlopeField::build(&CpuField::new(info, vec![[0.0; 4]; 64 * 64]).with_snow_ground(ground, Vec::new()))
    }

    /// The push at a point, in the sim's axes.
    fn push(field: &SlopeField, x: f32, z: f32) -> [f32; 2] {
        let mut out = [[0.0; 2]];
        field.fill([x, z], 1.0, 1.0, 1, &mut out);
        out[0]
    }

    #[test]
    fn snow_is_pushed_downhill_with_the_authored_strength() {
        let close = |a: [f32; 2], b: [f32; 2]| assert!((a[0] - b[0]).abs() < 0.02 && (a[1] - b[1]).abs() < 0.02, "{a:?} {b:?}");
        // Falls toward +x, one in ten.
        close(push(&slopes(|x, _| -0.1 * x), 250.0, 250.0), [1.0, 0.0]);
        // Falls toward +z: minus v in the sim.
        close(push(&slopes(|_, z| -0.1 * z), 250.0, 250.0), [0.0, -1.0]);
        // A steep ramp keeps its direction at the limit.
        close(push(&slopes(|x, z| -0.8 * x - 0.6 * z), 250.0, 250.0), [1.6, -1.2]);
        // Stairs: 8 up per 16 along.
        close(push(&slopes(|x, _| (x / 16.0).floor() * 8.0), 250.0, 250.0), [-2.0, 0.0]);
    }

    #[test]
    fn ledges_and_ridges_push_nothing() {
        let ledge = slopes(|x, _| if x < 256.0 { 128.0 } else { 0.0 });
        let kerb = slopes(|x, _| if x < 256.0 { 8.0 } else { 0.0 });
        let ridge = slopes(|x, _| -(x - 248.0).abs());
        for x in [230.0, 244.0, 256.0, 268.0, 280.0] {
            assert_eq!(push(&ledge, x, 250.0), [0.0, 0.0]);
            assert_eq!(push(&kerb, x, 250.0), [0.0, 0.0]);
        }
        assert!(push(&ridge, 200.0, 250.0)[0] < -1.9 && push(&ridge, 300.0, 250.0)[0] > 1.9);
        // Off the map.
        assert_eq!(push(&ridge, -40.0, 250.0), [0.0, 0.0]);
    }
}
