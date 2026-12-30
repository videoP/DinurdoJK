//! Fish and coral shadows under Tidewater water: maps along the refracted sun, read by the underwater
//! receivers and the light shafts (`tw_fish_shadow.slang`). `renderer/marine_fish` draws the fish every frame;
//! `renderer/world/reef.rs` draws the corals only when their picture changes, since they stand still.
//! The other waters have no such receivers: `renderer/life_shadows.rs` lays the same maps over the scene.
//! DinurdoJK's own: Tidewater's fish cast none, and its corals go through its sun cascades.
use super::*;

/// `TW_FISH_SHADOW_TEXELS`.
const SIZE: u32 = 1024;
const MIPS: u32 = 7;
/// `TW_CORAL_SHADOW_TEXELS`, and the width of the corals' window (m).
const CORAL_SIZE: u32 = 2048;
pub const CORAL_SPAN_M: f32 = 64.0;
/// Width of the window, and how far ahead of the eye its centre is (m).
const SPAN_M: f32 = 40.0;
const AHEAD_M: f32 = 12.0;
/// x coverage, y coverage * height. Both blend by maximum.
pub const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rg16Float;

/// Where this frame's map lies, in metres from the water plane.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct FishShadowWindow {
    /// Centre (x, z), its height, 1 / width (0 = no map).
    pub at: [f32; 4],
    /// Sideways metres (x, z) per metre up along the refracted sun.
    pub slope: [f32; 4],
}

/// Sideways metres per metre up towards the sun, under water. None with the sun down.
pub fn sun_slope(sun: [f32; 3]) -> Option<[f32; 2]> {
    const ETA: f32 = 1.0 / 1.333;
    if sun[1] <= 0.02 { return None; }
    let up = (1.0 - ETA * ETA * (1.0 - sun[1] * sun[1])).max(0.0).sqrt().max(0.15);
    Some([sun[0] * ETA / up, sun[2] * ETA / up])
}

impl FishShadowWindow {
    /// `sun`: towards it, above the water. `eye`: metres from the water plane.
    pub fn new(sun: [f32; 3], eye: [f32; 3], forward: Vec3) -> Option<Self> {
        let slope = sun_slope(sun)?;
        Some(Self::around(Vec3::from_array(eye) + forward * AHEAD_M, slope, SPAN_M, SPAN_M / SIZE as f32))
    }
    /// The corals' window round `centre` (metres from the water plane).
    pub fn corals(centre: Vec3, slope: [f32; 2]) -> Self { Self::around(centre, slope, CORAL_SPAN_M, CORAL_SPAN_M / CORAL_SIZE as f32) }
    fn around(centre: Vec3, slope: [f32; 2], span: f32, texel: f32) -> Self {
        // Whole texels of a lattice fixed in the world, or the shadows' edges crawl as the camera moves.
        let snap = |v: f32, slope: f32| ((v - slope * centre.y) / texel).round() * texel + slope * centre.y;
        Self {
            at: [snap(centre.x, slope[0]), snap(centre.z, slope[1]), centre.y, 1.0 / span],
            slope: [slope[0], slope[1], 0.0, 0.0],
        }
    }
    /// Whether anything within `radius` metres of `p` (metres from the water plane) lands in the window.
    pub fn holds(&self, p: Vec3, radius: f32) -> bool {
        let rise = p.y - self.at[2];
        let reach = 0.5 / self.at[3] + radius * (1.0 + self.slope[0].hypot(self.slope[1]));
        (p.x - self.slope[0] * rise - self.at[0]).abs() < reach && (p.z - self.slope[1] * rise - self.at[1]).abs() < reach
    }
}

pub(super) struct ShadowMap {
    pub sampled: wgpu::TextureView,
    levels: Vec<wgpu::TextureView>,
    groups: Vec<wgpu::BindGroup>,
}
impl ShadowMap {
    pub fn fish(device: &wgpu::Device, pipeline: &wgpu::RenderPipeline) -> Self { Self::new(device, pipeline, "Tidewater fish shadows", SIZE, FORMAT) }
    fn new(device: &wgpu::Device, pipeline: &wgpu::RenderPipeline, label: &'static str, size: u32, format: wgpu::TextureFormat) -> Self {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d { width: size, height: size, depth_or_array_layers: 1 },
            mip_level_count: MIPS, sample_count: 1, dimension: wgpu::TextureDimension::D2, format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING, view_formats: &[],
        });
        let levels: Vec<_> = (0..MIPS).map(|level| texture.create_view(&wgpu::TextureViewDescriptor {
            base_mip_level: level, mip_level_count: Some(1), ..Default::default()
        })).collect();
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Tidewater fish shadow mips"), mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let layout = pipeline.get_bind_group_layout(0);
        let groups = levels[..levels.len() - 1].iter().map(|source| group(device, "Tidewater fish shadow mip", &layout, &[
            wgpu::BindingResource::TextureView(source), wgpu::BindingResource::Sampler(&sampler),
        ])).collect();
        Self { sampled: texture.create_view(&Default::default()), levels, groups }
    }

    pub fn encode(&self, encoder: &mut wgpu::CommandEncoder, mip: &wgpu::RenderPipeline, draw: impl FnOnce(&mut wgpu::RenderPass<'_>)) {
        fn pass<'e>(encoder: &'e mut wgpu::CommandEncoder, view: &wgpu::TextureView) -> wgpu::RenderPass<'e> {
            encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Tidewater life shadows"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view, depth_slice: None, resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
                })],
                ..Default::default()
            })
        }
        draw(&mut pass(encoder, &self.levels[0]));
        for (level, bind) in self.groups.iter().enumerate() {
            let mut pass = pass(encoder, &self.levels[level + 1]);
            pass.set_pipeline(mip);
            pass.set_bind_group(0, bind, &[]);
            pass.draw(0..3, 0..1);
        }
    }
}

/// The corals' map and the id of the picture it holds.
pub(super) struct CoralMap { pub map: ShadowMap, id: u64 }
impl CoralMap {
    /// Has `slot` hold picture `id`, drawn by `draw` unless it is there already. True when the map is a new one.
    pub fn hold(slot: &mut Option<Self>, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder, mip: &wgpu::RenderPipeline,
        format: wgpu::TextureFormat, id: u64, draw: impl FnOnce(&mut wgpu::RenderPass<'_>)) -> bool {
        if slot.as_ref().is_some_and(|held| held.id == id) { return false; }
        let new = slot.is_none();
        let held = slot.get_or_insert_with(|| Self { map: ShadowMap::new(device, mip, "Coral shadows", CORAL_SIZE, format), id });
        held.map.encode(encoder, mip, draw);
        held.id = id;
        new
    }
}

/// The maps for water without Tidewater's lighting (`renderer/life_shadows.rs`), each made when first drawn.
/// z: coverage * height of the bed under the caster.
pub const DECAL_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
pub struct DecalMaps { mip: wgpu::RenderPipeline, fish: Option<ShadowMap>, corals: Option<CoralMap> }
impl DecalMaps {
    pub fn new(device: &wgpu::Device) -> Result<Self, String> {
        Ok(Self { mip: mip_pipeline(device, "Life shadow decal mip", DECAL_FORMAT)?, fish: None, corals: None })
    }
    /// The fish's and the corals' map. While only one exists it stands in for the other, whose window is then zero.
    pub fn sampled(&self) -> Option<[&wgpu::TextureView; 2]> {
        let (fish, corals) = (self.fish.as_ref().map(|map| &map.sampled), self.corals.as_ref().map(|held| &held.map.sampled));
        Some([fish.or(corals)?, corals.or(fish)?])
    }
    pub fn encode_fish(&mut self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder, draw: impl FnOnce(&mut wgpu::RenderPass<'_>)) {
        self.fish.get_or_insert_with(|| ShadowMap::new(device, &self.mip, "Fish shadow decal", SIZE, DECAL_FORMAT))
            .encode(encoder, &self.mip, draw);
    }
    pub fn encode_corals(&mut self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder, id: u64, draw: impl FnOnce(&mut wgpu::RenderPass<'_>)) {
        CoralMap::hold(&mut self.corals, device, encoder, &self.mip, DECAL_FORMAT, id, draw);
    }
}

impl OceanGpu {
    /// The way sunlight travelled under the camera's water in the last prepared view (render axes), for
    /// choosing casters. None when no receiver would show their shadows.
    pub fn tidewater_fish_sun(&self) -> Option<Vec3> {
        self.tidewater_lighting()?;
        let post = self.tidewater.as_ref()?.post.as_ref()?;
        let [x, z] = sun_slope(post.frame.sun_dir)?;
        Some(-Vec3::new(x, 1.0, z).normalize())
    }

    /// Where to draw the fish's shadows this frame, once `prepare_tidewater` has run.
    pub fn tidewater_fish_window(&self, forward: Vec3) -> Option<(FishShadowWindow, f32)> {
        self.tidewater_lighting()?;
        let r = self.tidewater.as_ref()?;
        if !r.res.lighting.as_ref()?.is_fresh() { return None; }
        let post = r.post.as_ref()?;
        Some((FishShadowWindow::new(post.frame.sun_dir, post.params.cam_pos, forward)?, post.plane))
    }

    /// Draws the map with `draw` and shows it to the receivers and the light shafts until the next frame.
    pub fn encode_tidewater_fish_shadows(&mut self, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder,
        window: FishShadowWindow, draw: impl FnOnce(&mut wgpu::RenderPass<'_>)) {
        let Some(r) = self.tidewater.as_mut() else { return };
        let (Some(p), Some(lighting), Some(post)) = (&r.pipelines.lighting, &r.res.lighting, &mut r.post) else { return };
        lighting.fish_shadow().encode(encoder, p.fish_mip(), draw);
        lighting.show_fish_shadows(queue, &window);
        post.params.fish = window;
    }

    /// Sideways metres per metre up towards the sun under the camera's water, and that water's height (map
    /// units), in the last prepared view. None when no receiver would show coral shadows.
    pub fn tidewater_coral_sun(&self) -> Option<([f32; 2], f32)> {
        self.tidewater_lighting()?;
        let post = self.tidewater.as_ref()?.post.as_ref()?;
        Some((sun_slope(post.frame.sun_dir)?, post.plane))
    }

    /// Shows the coral shadows to the receivers and the light shafts until the next frame. `draw` runs only when
    /// the map does not hold picture `id` yet (`renderer/world/reef.rs`).
    pub fn show_tidewater_coral_shadows(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder,
        window: FishShadowWindow, plane: f32, id: u64, draw: impl FnOnce(&mut wgpu::RenderPass<'_>)) {
        let Some(r) = self.tidewater.as_mut() else { return };
        let (Some(p), Some(lighting), Some(post)) = (&r.pipelines.lighting, &mut r.res.lighting, &mut r.post) else { return };
        // The camera changed waters since the picture was laid out: the next frame's fits again.
        if !lighting.is_fresh() || post.plane != plane { return; }
        lighting.draw_coral_shadows(device, encoder, p.fish_mip(), id, draw);
        lighting.show_coral_shadows(queue, &window);
        post.params.coral = window;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_follows_the_refracted_sun_on_a_fixed_lattice() {
        // Overhead sun: straight down. At the horizon the ray is still steep (Snell).
        assert_eq!(sun_slope([0.0, 1.0, 0.0]), Some([0.0, 0.0]));
        let low = sun_slope([0.9995, 0.03, 0.0]).unwrap();
        assert!(low[0] > 1.0 && low[0] < 1.2, "{low:?}");
        assert!(sun_slope([1.0, 0.0, 0.0]).is_none());
        let texel = SPAN_M / SIZE as f32;
        let uv = |w: FishShadowWindow, p: [f32; 3]| (p[0] - w.slope[0] * (p[1] - w.at[2]) - w.at[0]) * w.at[3];
        let sun = [0.5, 0.8, 0.33];
        let a = FishShadowWindow::new(sun, [3.0, -5.0, 1.0], Vec3::X).unwrap();
        let b = FishShadowWindow::new(sun, [3.37, -4.6, 1.2], Vec3::X).unwrap();
        // A fixed point moves by whole texels when the camera does.
        let moved = (uv(a, [10.0, -9.0, 2.0]) - uv(b, [10.0, -9.0, 2.0])) * SPAN_M / texel;
        assert!((moved - moved.round()).abs() < 0.01, "{moved}");
    }

    #[test]
    fn coral_window_holds_what_shades_it() {
        let w = FishShadowWindow::corals(Vec3::new(3.0, -8.0, 1.0), [0.8, 0.0]);
        assert!(w.holds(Vec3::new(3.0, -8.0, 1.0), 0.1));
        // 5 m higher along the ray lands in the same place.
        assert!(w.holds(Vec3::new(3.0 + 31.0 + 4.0, -3.0, 1.0), 0.1));
        assert!(!w.holds(Vec3::new(3.0 + 38.0, -8.0, 1.0), 0.1));
    }
}
