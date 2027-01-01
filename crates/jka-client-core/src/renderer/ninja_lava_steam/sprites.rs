//! Fixed vents over each exposed lava sheet release short-lived, drifting wisps.
use super::{AssetSearchPath, LavaExposure, Mat4, Renderer, Vec3, efx};
use crate::renderer::{aabb_intersects_clip_frustum, ninja_lava::activity_random, snow_clouds::{SmokeSprite, SmokeSprites}};

pub(super) const RANGE: f32 = 1664.0;
pub(super) const TOP: f32 = 80.0;
const NEAR: f32 = 272.0;
/// Wide sprites drawn at once, the nearest ones.
const BANKS: usize = 60;
const STEP: f32 = 224.0;
const WIDTH: f32 = 104.0; // half axes
const HEIGHT: f32 = 38.0;

#[derive(Default)]
pub(in crate::renderer) struct SteamSprites {
    pub(super) jka: bool,
    clip: Option<efx::SteamClip>,
    gpu: Option<SmokeSprites>,
    /// This frame's sprites; reused.
    list: Vec<SmokeSprite>,
    vents: Vec<[f32; 4]>,
    pub(in crate::renderer) count: u32,
    failed: bool,
}

impl Renderer {
    pub(super) fn prepare_steam_sprites(&mut self, exposure: &LavaExposure, eye: Vec3, view_proj: Mat4) {
        // Follow weather direction and its slow shifts. Gusts don't change
        // the travel distance. In still air the wisps just rise and spread.
        let [wx, wz] = self.weather_wind.sanitize().at(self.snow_wind_seconds());
        let heading = Vec3::new(wx, 0.0, wz).normalize_or_zero();
        let state = &mut self.ninja_lava_steam;
        let sprites = &mut state.sprites;
        if sprites.failed || (sprites.jka && !jka_fx::fx::render_enabled()) { return; }
        let list = &mut sprites.list;
        list.clear();
        let time = self.ninja_lava.time();
        let boxes = self.ninja_lava.steam_boxes();
        // Rank the vents, not their moving wisps. A new wisp starting upwind
        // mustn't evict a visible one in a full batch.
        let mut distances = [0.0_f32; BANKS];
        let limit = if sprites.jka { efx::VENTS } else { BANKS };
        // The small puffs may come close to the eye, the wide ones not.
        let (near, near_fade) = if sprites.jka { (48.0, 96.0) } else { (NEAR, 240.0) };
        let mut farthest = (0, RANGE);
        let glow = super::melt_glow();
        for (&(_, index), light) in state.selected.iter().zip(&state.light) {
            let b = &boxes[index];
            let body = &exposure.bodies[b.body];
            let color = Vec3::new(0.94, 0.76, 0.68) * light.dim() + light.color * 0.24 + glow;
            // Fit whole cells to the sheet. Only visit the camera's neighbourhood.
            let spacing = if sprites.jka { efx::STEP } else { STEP };
            let axis = |a: usize| {
                let length = (body.max[a] - body.min[a]).max(1.0);
                let n = (length / spacing).ceil() as i32;
                let step = length / n as f32;
                let cell = |p: f32| ((p - body.min[a]) / step).floor() as i32;
                (step, cell(eye[a] - RANGE).max(0)..=cell(eye[a] + RANGE).min(n - 1))
            };
            let (dx, xs) = axis(0);
            let (dz, zs) = axis(2);
            for z in zs {
                for x in xs.clone() {
                    let mut seed = (x as u32).wrapping_mul(0x8da6_b343)
                        ^ (z as u32).wrapping_mul(0xd816_3841) ^ (index as u32).wrapping_mul(0xcb1a_b31f);
                    let mut rand = || activity_random(&mut seed);
                    let x = body.min[0] + (0.18 + x as f32 + 0.64 * rand()) * dx;
                    let z = body.min[2] + (0.18 + z as f32 + 0.64 * rand()) * dz;
                    let centre = Vec3::new(x, body.plane + 24.0, z);
                    let distance = eye.distance(centre);
                    if distance <= near || distance >= farthest.1 { continue; }
                    let scale = (0.76 + 0.44 * rand()).min(dx.min(dz) / WIDTH);
                    let radius = WIDTH * scale;
                    let (reach, clearance) = if sprites.jka {
                        (Vec3::new(efx::SPREAD + 80.0, efx::TOP, efx::SPREAD + 80.0), efx::TOP)
                    } else { (Vec3::new(radius * 1.7, 56.0, radius * 1.7), TOP) };
                    if !aabb_intersects_clip_frustum((centre - reach).to_array(), (centre + reach).to_array(), view_proj)
                        || !exposure.open_around(b.body, x, z, radius * 0.24, clearance)
                        || body.footprint.closest_point([x, z]) != Some([x, z]) { continue; }
                    let slot = if list.len() < limit {
                        list.push(SmokeSprite { at: [0.0; 4], light: [0.0; 4] });
                        list.len() - 1
                    } else { farthest.0 };
                    distances[slot] = distance;
                    if list.len() == limit {
                        farthest = distances[..limit].iter().copied().enumerate()
                            .max_by(|a, b| a.1.total_cmp(&b.1)).expect("full sprite batch");
                    }
                    let fade = ((distance - near) / near_fade).min(1.0) * ((RANGE - distance) / 416.0).min(1.0);
                    if sprites.jka {
                        list[slot].at = [x, body.plane + efx::LIFT, z, fade];
                        continue;
                    }
                    // Stagger 5-7 second lifetimes. Travel stays inside the open
                    // radius and the return upstream happens at zero opacity.
                    let rate = (9.0 + (rand() * 4.0).floor()) / 64.0;
                    let age = (rand() + time * rate).fract();
                    let p = centre + heading * ((age - 0.5) * 0.44 * radius)
                        + Vec3::Y * (16.0 * age - 6.0);
                    let ramp = (age * 6.0).min((1.0 - age) * 3.5).min(1.0);
                    let life = ramp * ramp * (3.0 - 2.0 * ramp);
                    // A slower swell moves across neighbouring banks. Stagger
                    // each one slightly so they never pulse in a straight line.
                    let swell = (std::f32::consts::TAU * (x / 896.0 + z / 1280.0
                        - time * 3.0 / 64.0 + 0.22 * rand())).sin();
                    let opacity = (0.36 + 0.12 * swell) * life;
                    list[slot].at = p.extend(opacity * fade).to_array();
                    list[slot].light = color.extend(scale * (0.84 + 0.16 * age)).to_array();
                }
            }
        }
        if sprites.jka && !list.is_empty() {
            // A full batch ends at its farthest vent: fade toward it, so that vents do not
            // pop as the eye moves.
            let end = if list.len() == limit { farthest.1 } else { f32::INFINITY };
            sprites.vents.clear();
            sprites.vents.extend(list.iter().zip(distances).map(|(vent, distance)| {
                let [x, y, z, fade] = vent.at;
                [x, y, z, fade * ((end - distance) / 192.0).min(1.0)]
            }));
            list.clear();
            sprites.clip.get_or_insert_with(efx::SteamClip::load).sample(&sprites.vents, list, time, heading);
            // The puffs do not know their body: all take the light of the nearest one.
            let nearest = state.selected.iter().zip(&state.light).min_by(|a, b| a.0.0.total_cmp(&b.0.0));
            let dim = nearest.map_or(1.0, |(_, light)| light.dim());
            for puff in list.iter_mut() {
                let [r, g, b, size] = puff.light;
                let color = Vec3::new(r, g, b);
                puff.light = (color * dim + glow * color.max_element()).extend(size).to_array();
            }
        }
        sprites.count = list.len() as u32;
    }
}

impl Renderer {
    /// Use the lava pass format after frame planning. Sprites alone need no post target.
    pub(in crate::renderer) fn prepare_steam_sprite_draw(&mut self, format: wgpu::TextureFormat,
        view_proj: Mat4, eye: Vec3) -> bool {
        let key = (format, self.msaa_samples);
        let depth = Some(crate::renderer::depth_format());
        let sprites = &mut self.ninja_lava_steam.sprites;
        if sprites.count == 0 { return false; }
        if sprites.gpu.as_ref().is_none_or(|gpu| gpu.key() != key || gpu.depth_format() != depth) {
            let made = AssetSearchPath::open_game(&self.base, self.detail_texture_game.as_deref())
                .map_err(|e| e.to_string())
                .and_then(|mut assets| SmokeSprites::new(&self.device, &self.queue, &mut assets, key, depth, sprites.jka));
            match made {
                Ok(gpu) => sprites.gpu = Some(gpu),
                Err(error) => {
                    log::warn!("[NINJA LAVA] Steam sprites unavailable ({error})");
                    sprites.failed = true;
                    return false;
                }
            }
        }
        let Some(gpu) = &mut sprites.gpu else { return false; };
        if !gpu.ready(&self.device, &mut self.pipeline_jobs, "lava steam sprites") { return false; }
        // A wide horizontal bank seen from above should show its breadth, while
        // its vertical reach stays low at grazing angles.
        let axes = if sprites.jka { Vec3::ONE } else { Vec3::new(WIDTH, HEIGHT, WIDTH) };
        let axis = |row| (view_proj.row(row).truncate() * axes).normalize_or_zero() * axes;
        // Whole turns across the lava clock's 4096-second wrap.
        let curl = std::f32::consts::TAU * (self.ninja_lava.time() * (7.0 / 64.0)).fract();
        let axes = [axis(0).extend(curl).to_array(), axis(1).extend(0.0).to_array()];
        gpu.upload(&self.queue, view_proj, eye, axes, &sprites.list);
        true
    }
}

impl SteamSprites {
    pub(in crate::renderer) fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        if let Some(gpu) = &self.gpu { gpu.draw_inline(pass, self.count); }
    }
}
