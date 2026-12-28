//! TaystJK's "fog" particle cloud (codemp/rd-vulkan/tr_WorldEffects.cpp,
//! `CWeatherParticleCloud`): sixty large smoke sprites that drift with the wind in a
//! box around the camera and show only under the open sky.
//!
//! Host changes, all to fit HDR scenes and any frame rate:
//! - Friction, turn times and fades count seconds at 60 frames per second; TaystJK
//!   counts frames.
//! - Pushed by the weather wind so that the lightest sprites keep up with it (their
//!   own push would leave them far behind the flakes), the heaviest at a third.
//! - Blended over the scene in the cloud colour. Upstream adds grey, which on lit
//!   snow is invisible. Edges fade against walls and near the eye.
//! - Each sprite takes the light of the place it is in.
//! - Sprites behind the camera stay: upstream fades them in again on every turn.
use super::{
    bind, color_pass, depth, linear_sampler, pipeline_with_depth, sampler, texture, uniform, uniform_buffer,
    map_light_at, CloudLight, CloudView, MapLightSource, PassDesc, Slot, TargetKey, OVER,
};
use crate::pipeline_jobs::{hash_config, PipelineJobKey, PipelineJobManager};
use crate::renderer::{AssetSearchPath, Mat4, Vec3};
use crate::weather::CpuField;
use bytemuck::{Pod, Zeroable};

const SOURCE: &str = include_str!(concat!(env!("DJK_SHADER_DIR"), "/djk_slang/effects/snow_smoke.slang"));
const TEXTURE: &str = "gfx/effects/alpha_smoke2b.tga";
const BINDINGS: &[u32] = &[0, 1, 2, 3, 4];

const COUNT: usize = 60;
/// mWidth, mHeight: half the sprite's side.
const HALF_SIZE: f32 = 70.0;
/// mColor (all four channels).
const ALPHA: f32 = 0.2;
/// Alpha per second. mFade 5 shows or hides a sprite within 40 ms.
const FADE: f32 = 0.4;
/// How fast a sprite takes on the light of the place it drifts into, per second.
const LIGHT_FOLLOWS: f32 = 4.0;
/// mMass.
const MASS: [f32; 2] = [10.0, 30.0];
/// mSpawnRange, render axes: mSpawnPlaneDistance * 1.25 and the preset's height.
const RANGE: Vec3 = Vec3::new(625.0, 150.0, 625.0);
/// mFrictionInverse per frame, and the frame rate it is meant for.
const FRICTION_INVERSE: f32 = 0.7;
const FRAMES_PER_SECOND: f32 = 60.0;
/// mRotation (radians per second) and mRotationChangeTimer (frames).
const TURN: [f32; 2] = [-0.7, 0.7];
const TURN_FRAMES: [f32; 2] = [500.0, 2000.0];

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(in crate::renderer) struct SmokeSprite {
    /// Render position, alpha.
    pub at: [f32; 4],
    /// Lit colour, size multiplier.
    pub light: [f32; 4],
}

/// The two axes, then the sprites: `SmokeParams` in the shader.
const HEADER_SIZE: usize = 2 * size_of::<[f32; 4]>();

#[derive(Clone, Copy)]
struct Particle {
    position: Vec3,
    velocity: Vec3,
    alpha: f32,
    mass: f32,
    /// Light on it, linear; None until it shows.
    light: Option<Vec3>,
}

/// xorshift32.
struct Random(u32);
impl Random {
    fn pick(&mut self, [low, high]: [f32; 2]) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        low + (high - low) * (self.0 >> 8) as f32 / 16_777_216.0
    }
}

struct Cloud {
    particles: [Particle; COUNT],
    populated: bool,
    random: Random,
    turn: f32,
    turn_speed: f32,
    turn_left: f32,
}

impl Cloud {
    fn new() -> Self {
        let mut random = Random(0x9e37_79b9);
        Self {
            particles: std::array::from_fn(|_| Particle {
                position: Vec3::ZERO, velocity: Vec3::ZERO, alpha: 0.0, mass: random.pick(MASS), light: None,
            }),
            populated: false, random, turn: 0.0, turn_speed: 0.0, turn_left: 0.0,
        }
    }

    /// `CWeatherParticleCloud::Update`. `wind` in map units per second.
    fn update(&mut self, dt: f32, camera: Vec3, wind: Vec3, outside: impl Fn(Vec3) -> bool) {
        self.turn_left -= dt * FRAMES_PER_SECOND;
        if self.turn_left <= 0.0 {
            self.turn_speed = self.random.pick(TURN);
            self.turn_left = self.random.pick(TURN_FRAMES);
        }
        self.turn = (self.turn + self.turn_speed * dt).rem_euclid(std::f32::consts::TAU);
        let settle = 1.0 - FRICTION_INVERSE.powf(dt * FRAMES_PER_SECOND);
        for p in &mut self.particles {
            if !self.populated {
                p.position = camera + Vec3::from_array(RANGE.to_array().map(|half| self.random.pick([-half, half])));
            }
            p.velocity += (wind * (MASS[0] / p.mass) - p.velocity) * settle;
            p.position += p.velocity * dt;
            let mut offset = p.position - camera;
            let in_range = |offset: Vec3| offset.abs().cmple(RANGE).all();
            if !in_range(offset) && p.alpha <= 0.0 {
                // mRange.Wrap: around to the other end of the box.
                offset = Vec3::from_array(std::array::from_fn(|i| {
                    (offset[i] + RANGE[i]).rem_euclid(2.0 * RANGE[i]) - RANGE[i]
                }));
                p.position = camera + offset;
                p.velocity = Vec3::ZERO;
            }
            let change = if in_range(offset) && outside(p.position) { FADE } else { -FADE };
            p.alpha = (p.alpha + change * dt).clamp(0.0, ALPHA);
        }
        self.populated = true;
    }

    /// Lights the shown sprites with `at`; where that knows nothing they keep their
    /// light, and new ones take the others' average, or `weather` if there is none.
    fn light(&mut self, dt: f32, weather: Vec3, at: impl Fn(Vec3) -> Option<Vec3>) {
        let follow = 1.0 - (-LIGHT_FOLLOWS * dt).exp();
        let (mut sum, mut lit) = (Vec3::ZERO, 0.0);
        for p in &mut self.particles {
            if p.alpha <= 0.0 { p.light = None; continue; }
            // A sprite half in the ground shows its upper half.
            if let Some(new) = at(p.position).or_else(|| at(p.position + Vec3::Y * HALF_SIZE)) {
                p.light = Some(p.light.map_or(new, |old| old.lerp(new, follow)));
            }
            if let Some(light) = p.light { sum += light; lit += 1.0; }
        }
        let usual = if lit > 0.0 { sum / lit } else { weather };
        for p in &mut self.particles {
            if p.alpha > 0.0 { p.light.get_or_insert(usual); }
        }
    }
}

/// Shared sprite draw. Each emitter owns its uniforms so weather and
/// steam can draw in the same frame without overwriting each other's data.
pub(in crate::renderer) struct SmokeSprites {
    key: TargetKey,
    layout: wgpu::BindGroupLayout,
    pipeline_layout: wgpu::PipelineLayout,
    pipeline: Slot<wgpu::RenderPipeline>,
    view: wgpu::Buffer,
    params: wgpu::Buffer,
    image: wgpu::TextureView,
    sampler: wgpu::Sampler,
    // Lava tests the scene attachment directly. Its bindings never change.
    inline: Option<(wgpu::TextureFormat, wgpu::BindGroup)>,
    jka_steam: bool,
}

pub(in crate::renderer) struct Smoke {
    sprites: SmokeSprites,
    cloud: Cloud,
    color: Vec3,
    density: f32,
    clock: Option<f32>,
}

impl SmokeSprites {
    /// Sprites of one draw.
    pub const CAPACITY: usize = 1000;

    pub fn new(
        device: &wgpu::Device, queue: &wgpu::Queue, assets: &mut AssetSearchPath, key: TargetKey,
        depth_format: Option<wgpu::TextureFormat>, jka_steam: bool,
    ) -> Result<Self, String> {
        let path = if jka_steam { "gfx/misc/steam.jpg" } else { TEXTURE };
        let asset = assets.read(path, 16 * 1024 * 1024).map_err(|error| error.to_string())?
            .ok_or_else(|| format!("missing texture {path}"))?;
        // The grey level is the sprite's opacity, not a colour.
        let data = crate::materials::decode_texture_data_with_color_space(path, &asset.bytes, true, true, false)?;
        let image = crate::renderer::textures::upload_texture(device, queue, &data).view.clone();
        let mut entries = vec![uniform(0), uniform(2), texture(3), sampler(4)];
        if depth_format.is_none() { entries.insert(1, depth(1, key.1 > 1)); }
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("JKA smoke sprites"), entries: &entries,
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("JKA snow smoke"), bind_group_layouts: &[Some(&layout)], immediate_size: 0,
        });
        let view = uniform_buffer(device, "JKA smoke view", size_of::<CloudView>());
        let params = uniform_buffer(device, "JKA smoke sprites", HEADER_SIZE + SmokeSprites::CAPACITY * size_of::<SmokeSprite>());
        let sampler = linear_sampler(device, wgpu::AddressMode::ClampToEdge);
        let inline = depth_format.map(|format| (format, device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Lava steam sprites"), layout: &layout, entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: view.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 2, resource: params.as_entire_binding() },
                bind(3, &image),
                wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::Sampler(&sampler) },
            ],
        })));
        Ok(Self { key, layout, pipeline_layout, pipeline: Slot::Pending, view, params, image, sampler, inline, jka_steam })
    }

    pub fn key(&self) -> TargetKey { self.key }

    pub fn depth_format(&self) -> Option<wgpu::TextureFormat> { self.inline.as_ref().map(|v| v.0) }

    pub fn ready(&mut self, device: &wgpu::Device, jobs: &mut PipelineJobManager, family: &'static str) -> bool {
        if matches!(self.pipeline, Slot::Pending) {
            let depth = self.depth_format();
            let job = PipelineJobKey::new(family, 0, hash_config(&(self.key, depth, self.jka_steam)));
            match jobs.take_ready::<Result<wgpu::RenderPipeline, String>>(job) {
                Some(Ok(ready)) => self.pipeline = Slot::Ready(ready),
                Some(Err(error)) => {
                    log::warn!("[{family}] smoke sprites unavailable ({error})");
                    self.pipeline = Slot::Failed;
                }
                None => {
                    let (device, layout, (format, samples)) = (device.clone(), self.pipeline_layout.clone(), self.key);
                    let (fragment, bindings) = if depth.is_some() {
                        (if self.jka_steam { "jka_steam_fs" } else { "steam_fs" }, &[0, 2, 3, 4][..])
                    } else { ("smoke_fs", BINDINGS) };
                    jobs.request(job, family, move || pipeline_with_depth(&device, PassDesc {
                        source: SOURCE, entries: ["smoke_vs", fragment], bindings, layout: &layout, vertices: &[],
                        format, blend: Some(OVER), cull: None, samples,
                    }, depth));
                }
            }
        }
        matches!(self.pipeline, Slot::Ready(_))
    }

    /// `axes`: half widths along the camera, `right` and `up` in the shader.
    pub fn upload(&self, queue: &wgpu::Queue, view_proj: Mat4, camera: Vec3, axes: [[f32; 4]; 2], sprites: &[SmokeSprite]) {
        queue.write_buffer(&self.view, 0, bytemuck::bytes_of(&CloudView::new(view_proj, camera)));
        queue.write_buffer(&self.params, 0, bytemuck::bytes_of(&axes));
        queue.write_buffer(&self.params, HEADER_SIZE as u64, bytemuck::cast_slice(&sprites[..sprites.len().min(Self::CAPACITY)]));
    }

    pub fn draw_inline(&self, pass: &mut wgpu::RenderPass<'_>, count: u32) {
        let (Slot::Ready(pipeline), Some((_, group))) = (&self.pipeline, &self.inline) else { return; };
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, group, &[]);
        pass.draw(0..6, 0..count);
    }
}

impl Smoke {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, assets: &mut AssetSearchPath, key: TargetKey) -> Result<Self, String> {
        Ok(Self {
            sprites: SmokeSprites::new(device, queue, assets, key, None, false)?,
            cloud: Cloud::new(), color: Vec3::ZERO, density: 1.0, clock: None,
        })
    }

    pub fn key(&self) -> TargetKey { self.sprites.key() }

    /// Moves the sprites. True when they can be drawn this frame. `density` 1 is TaystJK's
    /// opacity; `map_light` if they take it.
    #[allow(clippy::too_many_arguments)]
    pub fn prepare(
        &mut self, device: &wgpu::Device, jobs: &mut PipelineJobManager, field: Option<&CpuField>, camera: Vec3,
        wind: [f32; 2], density: f32, light: CloudLight, map_light: Option<MapLightSource>, seconds: f32,
    ) -> bool {
        let ready = self.sprites.ready(device, jobs, "snow smoke");
        let Some(field) = field else { return false };
        let dt = self.clock.replace(seconds).map_or(0.0, |last| (seconds - last).clamp(0.0, 1.0));
        // COutside::PointOutside over the sprite's width.
        let outside = |p: Vec3| [(0.0, 0.0), (-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)].iter().all(|(x, z)| {
            field.exposure_at([p.x + x * HALF_SIZE, p.y, p.z + z * HALF_SIZE]) >= 0.5
        });
        self.cloud.update(dt, camera, Vec3::new(wind[0], 0.0, wind[1]), outside);
        let weather = light.ambient + light.sun;
        self.cloud.light(dt, weather, |at| match &map_light {
            Some(source) => {
                let [r, g, b, known] = map_light_at(source, at);
                (known > 0.0).then(|| Vec3::new(r, g, b).powf(2.2))
            }
            None => Some(weather),
        });
        (self.color, self.density) = (light.color, density);
        ready
    }

    pub fn set_view(&self, queue: &wgpu::Queue, view_proj: Mat4, camera: Vec3) {
        let inverse = view_proj.inverse();
        let at = |x: f32, y: f32| inverse.project_point3(Vec3::new(x, y, 0.5));
        let left = (at(-1.0, 0.0) - at(1.0, 0.0)).normalize_or_zero();
        let down = (at(0.0, -1.0) - at(0.0, 1.0)).normalize_or_zero();
        let (s, c) = self.cloud.turn.sin_cos();
        let axes = [left * c - down * s, down * c + left * s].map(|axis| (axis * -HALF_SIZE).extend(0.0).to_array());
        let sprites = self.cloud.particles.map(|p| SmokeSprite {
            at: p.position.extend(1.0 - (1.0 - p.alpha).powf(self.density)).to_array(),
            light: (self.color * p.light.unwrap_or(Vec3::ZERO)).extend(1.0).to_array(),
        });
        self.sprites.upload(queue, view_proj, camera, axes, &sprites);
    }

    pub fn draw(&self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder, scene: &wgpu::TextureView, depth: &wgpu::TextureView) {
        self.sprites.draw(device, encoder, scene, depth, COUNT as u32);
    }
}

impl SmokeSprites {
    pub fn draw(&self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder, scene: &wgpu::TextureView, depth: &wgpu::TextureView, count: u32) {
        let Slot::Ready(pipeline) = &self.pipeline else { return };
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("JKA snow smoke"), layout: &self.layout, entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: self.view.as_entire_binding() },
                bind(1, depth),
                wgpu::BindGroupEntry { binding: 2, resource: self.params.as_entire_binding() },
                bind(3, &self.image),
                wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::Sampler(&self.sampler) },
            ],
        });
        let mut pass = color_pass(encoder, "JKA snow smoke", scene, wgpu::LoadOp::Load);
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.draw(0..6, 0..count);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sprites_stay_around_the_camera_and_show_only_outside() {
        let mut cloud = Cloud::new();
        let mut camera = Vec3::ZERO;
        for _ in 0..1200 {
            camera.x += 4.0;
            cloud.update(1.0 / 60.0, camera, Vec3::new(0.0, 0.0, 180.0), |p| p.z > 0.0);
        }
        for p in &cloud.particles {
            // A sprite left behind fades within half a second, then wraps.
            let slack = Vec3::new(4.0 * 60.0, 1.0, 180.0);
            assert!((p.position - camera).abs().cmple(RANGE + slack).all(), "{:?}", p.position - camera);
            assert!((0.0..=ALPHA).contains(&p.alpha));
            if p.position.z < -180.0 { assert_eq!(p.alpha, 0.0); }
        }
        assert!(cloud.particles.iter().filter(|p| p.alpha > 0.0).count() > COUNT / 5);
    }

    #[test]
    fn sprites_in_unknown_places_borrow_the_light_of_the_others() {
        let mut cloud = Cloud::new();
        cloud.update(0.1, Vec3::ZERO, Vec3::ZERO, |_| true);
        cloud.light(0.1, Vec3::ONE, |_| None);
        assert!(cloud.particles.iter().all(|p| p.light == Some(Vec3::ONE)));
        for p in &mut cloud.particles { p.light = None; }
        cloud.light(0.1, Vec3::ONE, |p| (p.x > 0.0).then_some(Vec3::splat(0.25)));
        assert!(cloud.particles.iter().all(|p| p.light.unwrap().abs_diff_eq(Vec3::splat(0.25), 1.0e-4)));
    }

    #[test]
    fn frame_rate_does_not_change_the_drift() {
        let run = |fps: usize| {
            let mut cloud = Cloud::new();
            for _ in 0..fps * 2 { cloud.update(1.0 / fps as f32, Vec3::ZERO, Vec3::new(90.0, 0.0, 0.0), |_| true); }
            cloud.particles[0].velocity.x
        };
        assert!((run(30) - run(240)).abs() < 0.5);
    }
}
