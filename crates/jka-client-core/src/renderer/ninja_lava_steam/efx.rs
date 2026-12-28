//! JKA steam over lava: additive gfx/misc/steam sprites from two authored effects, a
//! low creeping billow and a thinner rising wisp. One burst of each is sampled with the
//! game's FX scheduler when the mode loads; each vent then plays them turned and
//! scattered over a wide patch.
use super::Vec3;
use crate::renderer::ninja_lava::activity_random;
use crate::renderer::snow_clouds::{SmokeSprite, SmokeSprites};
use jka_fx::fx::system::{FxDraw, FxSystem};

pub(super) const TOP: f32 = 96.0;
/// Nearest vents that steam: about 14 puffs each.
pub(super) const VENTS: usize = 40;
/// Vent spacing over the sheet.
pub(super) const STEP: f32 = 448.0;
/// Radius of a vent's patch.
pub(super) const SPREAD: f32 = 144.0;
/// Puff centres over the lava; `jka_steam_fs` feathers what hangs below them.
pub(super) const LIFT: f32 = 14.0;
const STEP_MS: usize = 10;
/// Longest delay plus life of the effects.
const BURST_MS: usize = 1650;
/// Time between a vent's bursts.
const PERIOD_MS: usize = 400;
const FADE_IN_MS: f32 = 200.0;
/// Share of the bursts that are billows.
const BILLOWS: f32 = 0.6;

struct Puff {
    offset: Vec3,
    radius: f32,
    rgb: Vec3,
}

/// One burst, a puff list per `STEP_MS`.
type Take = Vec<Vec<Puff>>;

pub(super) struct SteamClip {
    billow: Take,
    wisp: Take,
}

fn sample_burst(name: &str, efx: &[u8]) -> Take {
    let mut system = FxSystem::new();
    let id = system.register(name, &mut |_| Some(efx.to_vec()));
    system.play_effect_dir(id, [0.0; 3], [0.0, 0.0, 1.0]);
    (0..BURST_MS).step_by(STEP_MS).map(|ms| {
        system.adjust_time(ms as i32);
        system.frame().draws.into_iter().filter_map(|draw| {
            let FxDraw::Sprite { origin, radius, rgba, .. } = draw else { return None };
            // The stock additive shader has its alpha baked into vertex RGB.
            let rgb = Vec3::new(rgba[0] as f32, rgba[1] as f32, rgba[2] as f32) / 255.0;
            Some(Puff { offset: crate::scene::render_position(origin).into(), radius, rgb })
        }).collect()
    }).collect()
}

impl SteamClip {
    pub(super) fn load() -> Self {
        Self {
            billow: sample_burst("djk/lava_steam_billow", include_bytes!("steam_billow.efx")),
            wisp: sample_burst("djk/lava_steam_wisp", include_bytes!("steam_wisp.efx")),
        }
    }

    /// Puffs of the vents (position, opacity) at `time`.
    pub(super) fn sample(&self, vents: &[[f32; 4]], out: &mut Vec<SmokeSprite>, time: f32, wind: Vec3) {
        for &[x, y, z, fade] in vents {
            let phase = (x * 0.013 + z * 0.027).rem_euclid(1.0);
            let clock = (time * 1000.0) as usize + (phase * PERIOD_MS as f32) as usize;
            for (back, age) in (clock % PERIOD_MS..BURST_MS).step_by(PERIOD_MS).enumerate() {
                // Each burst keeps its own kind, spot and turn for its whole life.
                let burst = (clock / PERIOD_MS).wrapping_sub(back) as u32;
                let mut seed = x.to_bits() ^ z.to_bits().rotate_left(16) ^ burst.wrapping_mul(0x8da6_b343);
                let mut rand = || activity_random(&mut seed);
                let take = if rand() < BILLOWS { &self.billow } else { &self.wisp };
                let angle = std::f32::consts::TAU * rand();
                let reach = SPREAD * rand().sqrt();
                let centre = Vec3::new(x + reach * angle.cos(), y, z + reach * angle.sin());
                let (sin, cos) = (std::f32::consts::TAU * rand()).sin_cos();
                let size = 0.8 + 0.4 * rand();
                let alpha = fade * (age as f32 / FADE_IN_MS).min(1.0);
                for puff in &take[age / STEP_MS] {
                    if out.len() == SmokeSprites::CAPACITY { return; }
                    let o = puff.offset;
                    let p = centre + Vec3::new(o.x * cos - o.z * sin, o.y, o.x * sin + o.z * cos)
                        + wind * (age as f32 * 0.02);
                    out.push(SmokeSprite { at: p.extend(alpha).to_array(), light: puff.rgb.extend(puff.radius * size).to_array() });
                }
            }
        }
    }
}
