//! Static height field for the separate Blue Water shore renderer; never changes the shallow-water solver atlas.
use super::Geometry;

/// Rows in one `Geometry::shore_band`.
pub const SHORE_BAND_ROWS: usize = 16;

impl Geometry {
    /// Z-up/JKA XY samples at `origin + (x,y)*cell`, relative to `level`, in map units.
    /// Unknown or ambiguous columns remain NaN. The renderer leaves their waves unmodified.
    /// `beach`: also read dry triangle terrain that rises above the water plane inside the
    /// authored footprint (beaches whose water brush extends under the sand), when the
    /// column has no downward-facing surface above the water (so bridge decks stay out).
    pub fn upstream_shore_heights(
        &self,
        origin: [f32; 2],
        size: [usize; 2],
        cell: f32,
        level: f32,
        footprint: &[super::FootprintTriangle],
        beach: bool,
    ) -> Result<Vec<f32>, String> {
        let [nx, ny] = size;
        if nx < 2
            || ny < 2
            || nx > 1025
            || ny > 1025
            || !cell.is_finite()
            || cell < 1.0
            || !level.is_finite()
            || origin.iter().any(|v| !v.is_finite())
        {
            return Err("invalid upstream shore raster bounds".into());
        }
        let mut heights = vec![f32::NAN; nx * ny];
        for (band, out) in heights.chunks_mut(SHORE_BAND_ROWS * nx).enumerate() {
            self.shore_band(origin, size, cell, level, footprint, beach, band, None, out);
        }
        Ok(heights)
    }

    /// Rows `band * SHORE_BAND_ROWS ..` of `upstream_shore_heights`, so that a caller can spread the raster over
    /// threads. `out` holds those rows and starts as NaN. Cells not in `wanted` (laid out like `out`) stay NaN.
    #[allow(clippy::too_many_arguments)]
    pub fn shore_band(
        &self,
        origin: [f32; 2],
        [nx, ny]: [usize; 2],
        cell: f32,
        level: f32,
        footprint: &[super::FootprintTriangle],
        beach: bool,
        band: usize,
        wanted: Option<&[bool]>,
        out: &mut [f32],
    ) {
        // Bin the static geometry by small raster blocks so distant brushes never enter a column solve.
        let y0 = band * SHORE_BAND_ROWS;
        let y1 = (y0 + SHORE_BAND_ROWS).min(ny);
        let is_wanted = |x: usize, y: usize| wanted.is_none_or(|w| w[(y - y0) * nx + x]);
        let rows = [origin[1] + y0 as f32 * cell, origin[1] + (y1 - 1) as f32 * cell];
        let in_rows = |b: [[f32; 2]; 2]| b[1][1] >= rows[0] && b[0][1] <= rows[1];
        let row_solids: Vec<_> = (0..self.solids.len()).filter(|&i| in_rows(self.solids[i].bounds)).collect();
        let row_triangles: Vec<_> = (0..self.triangles.len()).filter(|&i| in_rows(self.triangles[i].bounds)).collect();
        for x0 in (0..nx).step_by(16) {
            let x1 = (x0 + 16).min(nx);
            if !(y0..y1).any(|y| (x0..x1).any(|x| is_wanted(x, y))) {
                continue;
            }
            let low = [origin[0] + x0 as f32 * cell, origin[1] + y0 as f32 * cell];
            let high = [
                origin[0] + (x1 - 1) as f32 * cell,
                origin[1] + (y1 - 1) as f32 * cell,
            ];
            let overlaps =
                |b: [[f32; 2]; 2]| (0..2).all(|a| b[1][a] >= low[a] && b[0][a] <= high[a]);
            let solids: Vec<_> = row_solids.iter().copied()
                .filter(|&i| overlaps(self.solids[i].bounds))
                .collect();
            let triangles: Vec<_> = row_triangles.iter().copied()
                .filter(|&i| overlaps(self.triangles[i].bounds))
                .collect();
            let water: Vec<_> = footprint
                .iter()
                .copied()
                .filter(|t| overlaps(super::bounds(t.iter().copied())))
                .collect();
            for y in y0..y1 {
                for x in x0..x1 {
                    if !is_wanted(x, y) {
                        continue;
                    }
                    let at = [origin[0] + x as f32 * cell, origin[1] + y as f32 * cell];
                    let column = self.classify_column(at, level, &solids, &triangles, true);
                    if beach && (column.overhang || column.bed.is_none()) {
                        let lowest_up = triangles
                            .iter()
                            .filter_map(|&i| {
                                let t = &self.triangles[i];
                                (t.normal[2] > super::EPS).then(|| t.height(at)).flatten()
                            })
                            .filter(|h| *h >= f64::from(level))
                            .min_by(f64::total_cmp);
                        let roofed = |top: f64| triangles.iter().any(|&i| {
                            let t = &self.triangles[i];
                            t.normal[2] < -super::EPS
                                && t.height(at).is_some_and(|z| z >= f64::from(level) && z <= top)
                        });
                        if let Some(bank) = lowest_up.filter(|h| !roofed(*h)) {
                            out[(y - y0) * nx + x] = bank as f32 - level;
                            continue;
                        }
                    }
                    if !column.overhang {
                        let mut bed = column.bed;
                        if !water.iter().any(|t| super::contains(*t, at)) {
                            // Triangle terrain can rise above water without a solid brush. Outside the
                            // authored water, read its nearest upward bank too; above wet water, retain
                            // the column solve so bridge decks never become fictitious islands.
                            let bank = triangles
                                .iter()
                                .filter_map(|&i| {
                                    let t = &self.triangles[i];
                                    (t.normal[2] > super::EPS).then(|| t.height(at)).flatten()
                                })
                                .filter(|h| *h >= f64::from(level))
                                .min_by(f64::total_cmp);
                            if let Some(bank) = bank {
                                bed = Some(bed.map_or(bank as f32, |b| b.max(bank as f32)));
                            }
                        }
                        if let Some(bed) = bed {
                            out[(y - y0) * nx + x] = bed - level;
                        }
                    }
                }
            }
        }
    }
}
