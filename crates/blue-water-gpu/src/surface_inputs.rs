//! CPU twins of the uniforms every promoted water surface reads: the metre-space camera and the
//! JKA admission boundary (footprint, sky contacts, PVS, roofs, whirlpools).
use bytemuck::{Pod, Zeroable};

/// `naval::camera::Camera` in the preserved camera.wgsl. JKA supplies scaled
/// metre-space matrices; its ordinary world and depth attachments stay in
/// native map units.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct SurfaceCamera {
    pub view: [[f32; 4]; 4],
    pub projection: [[f32; 4]; 4],
    pub view_projection: [[f32; 4]; 4],
    pub inverse_view: [[f32; 4]; 4],
    pub inverse_projection: [[f32; 4]; 4],
    pub inverse_view_projection: [[f32; 4]; 4],
    pub position_time: [f32; 4],
    pub viewport: [f32; 4],
    pub near: f32,
    pub far: f32,
    pub tan_half_fov_y: f32,
    pub aspect: f32,
    pub dt: f32,
    pub frame: u32,
    pub curvature: f32,
    pub padding: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct SurfaceBoundary {
    pub bounds: [f32; 4],
    /// Bottom relative to the water plane in metres; y enables floor clipping.
    pub depth: [f32; 4],
    pub counts: [u32; 4],
    pub scale: [f32; 4],
    pub tiles: [u32; 4],
    pub pvs: [[u32; 4]; 8],
    pub triangles: [[f32; 4]; 512],
    pub sky: [[f32; 4]; 16],
    /// Eight 32-bit candidate masks per 8x8 tile; exact edge tests still decide coverage.
    pub candidates: [[u32; 4]; 128],
    /// Shared weather roof texture transform in JKA units; zero extent disables it.
    pub sky_uv: [f32; 4],
    /// Water plane height in JKA units (the native material uses a local Y).
    pub sky_plane: [f32; 4],
    /// Sky-extended pools: the bed just inside the sky contacts, estimated at
    /// map load. Linear RGB and depth below the plane in metres (w; 0 = none).
    pub shelf: [f32; 4],
    /// Fluid Ninja whirlpools (Ninja ocean modes): native centre x, z (m), sea cut
    /// radius (m, 0.85 x the funnel's; 0 = none), rotation sign. The funnel draws
    /// over the cut and blends out over the sea to its full radius.
    pub vortex: [[f32; 4]; 2],
}

impl SurfaceBoundary {
    pub fn prepare_candidates(&mut self) {
        self.candidates = [[0; 4]; 128];
        let width = (self.bounds[2] - self.bounds[0]).max(0.0);
        let height = (self.bounds[3] - self.bounds[1]).max(0.0);
        let tolerance = self.scale[1];
        for tile in 0..64 {
            let x = tile % 8;
            let y = tile / 8;
            let lo = [self.bounds[0] + width * x as f32 / 8.0,
                self.bounds[1] + height * y as f32 / 8.0];
            let hi = [self.bounds[0] + width * (x + 1) as f32 / 8.0,
                self.bounds[1] + height * (y + 1) as f32 / 8.0];
            for index in 0..(self.counts[0] as usize).min(256) {
                let ab = self.triangles[index * 2];
                let c = self.triangles[index * 2 + 1];
                let minimum = [ab[0].min(ab[2]).min(c[0]), ab[1].min(ab[3]).min(c[1])];
                let maximum = [ab[0].max(ab[2]).max(c[0]), ab[1].max(ab[3]).max(c[1])];
                if maximum[0] + tolerance >= lo[0] && minimum[0] - tolerance <= hi[0]
                    && maximum[1] + tolerance >= lo[1] && minimum[1] - tolerance <= hi[1] {
                    let word = tile * 8 + index / 32;
                    self.candidates[word / 4][word % 4] |= 1 << (index % 32);
                }
            }
        }
    }
}
