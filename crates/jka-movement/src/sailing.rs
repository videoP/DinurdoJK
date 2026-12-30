//! jaPRO sailing state for the jaPRO prediction backend (`native/japro_sailing.c`).
//!
//! Predicted swimming must run the server's own analytic ocean, never the
//! rendered FFT. Static data comes from the client's BSP entity lump, exactly as
//! the jaPRO cgame reads it; per-ocean runtime state from `CS_SAILING_OCEANS`.
use crate::ffi::{self, NativeGuard};
use std::ffi::{c_char, CString};

/// One BSP entity, in entity-lump order, with its inline brush model bounds.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SailingSpawn {
    pub pairs: Vec<(String, String)>,
    pub model_bounds: Option<([f32; 3], [f32; 3])>,
}

impl SailingSpawn {
    /// Whether the jaPRO cgame would hand this entity to the sailing BG state.
    pub fn is_sailing_marker(&self) -> bool {
        self.pairs.iter().any(|(k, v)| {
            k.eq_ignore_ascii_case("classname")
                && ["misc_sailing_ocean", "misc_sailing_shore", "misc_sailing_current", "misc_dynamic_weather"]
                    .iter()
                    .any(|c| v.eq_ignore_ascii_case(c))
        })
    }
}

/// A `misc_sailing_current` whirlpool, read as `Sail_misc_sailing_current`
/// (native/japro_sailing.c) reads it for the BG current: origin = the origin key
/// plus the brush model's centre, radius = half the smaller XY extent (>= 16),
/// `type` "vortex" (the default), `direction` sign (+1 counter-clockwise from above).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SailingVortex {
    pub origin: [f32; 3],
    pub radius: f32,
    pub direction: f32,
}

/// The map's whirlpools, in entity order (the first `MAX_SAILING_CURRENTS` 32 currents,
/// as the BG table keeps them).
pub fn sailing_vortices(entities: &[SailingSpawn]) -> Vec<SailingVortex> {
    const MAX_SAILING_CURRENTS: usize = 32;
    let value = |entity: &SailingSpawn, key: &str| {
        entity.pairs.iter().rev().find(|(k, _)| k.eq_ignore_ascii_case(key)).map(|(_, v)| v.clone())
    };
    let float = |text: &str| text.trim().split_whitespace().next().and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0);
    let mut out = Vec::new();
    let mut currents = 0usize;
    for entity in entities {
        if !value(entity, "classname").is_some_and(|c| c.eq_ignore_ascii_case("misc_sailing_current")) { continue; }
        if currents >= MAX_SAILING_CURRENTS { break; }
        let Some((mins, maxs)) = entity.model_bounds else { continue; };
        let mut origin = [0.0f32; 3];
        if let Some(text) = value(entity, "origin") {
            for (slot, part) in origin.iter_mut().zip(text.split_whitespace()) { *slot = part.parse().unwrap_or(0.0); }
        }
        let origin = std::array::from_fn(|i| origin[i] + (mins[i] + maxs[i]) * 0.5);
        let radius = (maxs[0] - mins[0]).min(maxs[1] - mins[1]) * 0.5;
        if radius < 16.0 { continue; }
        if !value(entity, "type").is_none_or(|t| t.eq_ignore_ascii_case("vortex")) { continue; }
        currents += 1;
        let direction = value(entity, "direction").map_or(1.0, |d| float(&d));
        out.push(SailingVortex { origin, radius, direction: if direction < 0.0 { -1.0 } else { 1.0 } });
    }
    out
}

/// `sailingWaterspout_t`: a `misc_sailing_waterspout` this frame, as `ET_WATERSPOUT` carries it (map units, JKA axes).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SailingWaterspout {
    /// Mean-water (or ground) anchor.
    pub origin: [f32; 3],
    /// Outer reach of the wind, and the radius where it is strongest.
    pub radius: f32,
    pub core_radius: f32,
    pub height: f32,
    /// Units per second, positive counter-clockwise from above.
    pub tangential_speed: f32,
    pub inflow_speed: f32,
    pub lift_speed: f32,
    /// 0 dormant, 1 formed.
    pub intensity: f32,
    pub seed: u32,
}

/// One `path_corner` of a waterspout's path. `next` indexes `WaterspoutSpawn::path`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WaterspoutCorner { pub origin: [f32; 3], pub speed: f32, pub wait: f32, pub next: Option<usize> }

/// The map's own `misc_sailing_waterspout`, for servers that do not run it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WaterspoutSpawn {
    /// As it stands at the start; intensity 0 with START_OFF.
    pub state: SailingWaterspout,
    pub speed: f32,
    /// In travel order from `target`.
    pub path: Vec<WaterspoutCorner>,
    pub noise: String,
    /// `cloudColor` of the map's first `misc_dynamic_weather`.
    pub cloud_color: [f32; 3],
}

impl SailingSpawn {
    fn value(&self, key: &str) -> Option<&str> {
        self.pairs.iter().find(|(k, _)| k.eq_ignore_ascii_case(key)).map(|(_, v)| v.as_str())
    }
    fn is(&self, classname: &str) -> bool { self.value("classname").is_some_and(|c| c.eq_ignore_ascii_case(classname)) }
    fn number(&self, key: &str, default: f32) -> f32 {
        self.value(key).map_or(default, |v| v.split_whitespace().next().and_then(|v| v.parse().ok())
            .filter(|v: &f32| v.is_finite()).unwrap_or(0.0))
    }
    fn vector(&self, key: &str, default: [f32; 3]) -> [f32; 3] {
        let read = || {
            let mut parts = self.value(key)?.split_whitespace().map(|v| v.parse::<f32>().ok().filter(|v| v.is_finite()));
            Some([parts.next()??, parts.next()??, parts.next()??])
        };
        read().unwrap_or(default)
    }
    /// Whether `sailing_waterspout` reads this entity (besides `misc_dynamic_weather`).
    pub fn is_waterspout_part(&self) -> bool { self.is("misc_sailing_waterspout") || self.is("path_corner") }
}

impl WaterspoutSpawn {
    /// Where G_WaterspoutPath has carried it by `seconds`.
    pub fn origin_at(&self, seconds: f64) -> [f32; 3] {
        let (mut limit, mut clock, mut at) = (seconds.max(0.0), 0.0f64, self.state.origin);
        // When each corner was first reached; from the second time on its path repeats.
        let mut reached: Vec<Option<f64>> = vec![None; self.path.len()];
        let mut repeats = false;
        let mut next = (!self.path.is_empty()).then_some(0);
        while let Some(index) = next {
            let corner = self.path[index];
            let speed = if corner.speed > 0.0 { corner.speed } else { self.speed }.max(1.0);
            let way: [f32; 3] = std::array::from_fn(|axis| corner.origin[axis] - at[axis]);
            let length = way.iter().map(|v| v * v).sum::<f32>().sqrt();
            let leg = f64::from(length / speed);
            if clock + leg > limit {
                let part = ((limit - clock) / leg) as f32;
                return std::array::from_fn(|axis| at[axis] + way[axis] * part);
            }
            clock += leg;
            at = corner.origin;
            if !repeats {
                match reached[index] {
                    Some(first) if clock <= first => return at,
                    Some(first) => {
                        limit = clock + (limit - clock) % (clock - first);
                        repeats = true;
                    }
                    None => reached[index] = Some(clock),
                }
            }
            next = corner.next;
            if next.is_some() && corner.wait > 0.0 {
                clock += f64::from(corner.wait);
                if clock > limit { return at; }
            }
        }
        at
    }
}

/// The map's waterspout, as jaPRO's `SP_misc_sailing_waterspout` reads its keys. Only the first counts. `followTarget`
/// needs a server that moves the entity it names.
pub fn sailing_waterspout(entities: &[SailingSpawn]) -> Option<WaterspoutSpawn> {
    let spout = entities.iter().find(|entity| entity.is("misc_sailing_waterspout"))?;
    // BG_DynamicWeather( 0 ): the first that Sail_misc_dynamic_weather accepts.
    let weather = entities.iter().find(|entity| entity.is("misc_dynamic_weather")
        && entity.number("height", 0.0) > 0.0 && entity.number("curvatureRatio", 0.0) > 0.0);
    let origin = spout.vector("origin", [0.0; 3]);
    let radius = spout.number("radius", 1200.0).clamp(64.0, 32768.0);
    let authored = spout.number("height", 0.0);
    let height = if authored > 0.0 { authored.clamp(256.0, 262144.0) } else {
        weather.filter(|weather| weather.number("clouds", 1.0) != 0.0)
            .map_or(6000.0, |weather| (weather.vector("origin", [0.0; 3])[2] - origin[2]).clamp(256.0, 262144.0))
    };
    let direction = if spout.number("direction", 1.0) < 0.0 { -1.0 } else { 1.0 };
    let seed = spout.number("seed", 0.0) as i32 as u32;
    let mut path: Vec<WaterspoutCorner> = Vec::new();
    let mut seen: Vec<&str> = Vec::new();
    let mut target = spout.value("target").filter(|target| !target.is_empty());
    while let Some(name) = target {
        let at = seen.iter().position(|seen| seen.eq_ignore_ascii_case(name));
        let corner = entities.iter().find(|entity| entity.is("path_corner")
            && entity.value("targetname").is_some_and(|own| own.eq_ignore_ascii_case(name)));
        let index = at.or(corner.map(|_| path.len()));
        if let Some(last) = path.last_mut() { last.next = index; }
        let (None, Some(corner)) = (at, corner) else { break };
        seen.push(name);
        path.push(WaterspoutCorner {
            origin: corner.vector("origin", [0.0; 3]), speed: corner.number("speed", 0.0), wait: corner.number("wait", 0.0), next: None,
        });
        target = corner.value("target").filter(|target| !target.is_empty());
    }
    Some(WaterspoutSpawn {
        state: SailingWaterspout {
            origin, radius, height,
            core_radius: spout.number("coreRadius", 260.0).clamp(16.0, radius),
            tangential_speed: (spout.number("spinSpeed", 1000.0).abs() * direction).clamp(-8192.0, 8192.0),
            inflow_speed: spout.number("inflowSpeed", 220.0).clamp(0.0, 4096.0),
            lift_speed: spout.number("liftSpeed", 700.0).clamp(0.0, 4096.0),
            intensity: if spout.number("spawnflags", 0.0) as i32 & 1 != 0 { 0.0 } else { 1.0 },
            // The server also mixes in its entity number.
            seed: if seed != 0 { seed } else {
                (origin[0] as i32 as u32).wrapping_mul(73_856_093) ^ (origin[1] as i32 as u32).wrapping_mul(19_349_663)
            },
        },
        speed: spout.number("speed", 100.0),
        path,
        noise: spout.value("noise").unwrap_or(WATERSPOUT_NOISE).to_owned(),
        cloud_color: weather.map_or([1.0; 3], |weather| weather.vector("cloudColor", [1.0; 3])),
    })
}

/// The `noise` a waterspout has by default.
pub const WATERSPOUT_NOISE: &str = "sound/ambience/waterfall_huge_distant.wav";

/// The waterspout whose wind the server applies this frame (`CG_WaterspoutUpdate`), or None.
pub fn sailing_set_waterspout(spout: Option<&SailingWaterspout>) {
    let _guard = NativeGuard::new();
    let state = spout.map(|s| [s.origin[0], s.origin[1], s.origin[2], s.radius, s.core_radius, s.height,
        s.tangential_speed, s.inflow_speed, s.lift_speed, s.intensity]);
    // SAFETY: serialized by the native lock, which copies the ten floats before returning.
    unsafe { ffi::jka_sailing_set_waterspout(state.as_ref().map_or(std::ptr::null(), |s| s.as_ptr()), spout.map_or(0, |s| s.seed)) };
}

/// Drop every ocean, shore and current (map change or disconnect).
pub fn sailing_reset() {
    let _guard = NativeGuard::new();
    // SAFETY: serialized by the native lock; clears static BG tables.
    unsafe { ffi::jka_sailing_reset() };
}

/// Replace the sailing BG state with this map's markers. Ocean indices follow
/// the entity order, which is the server's spawn order for the same BSP.
pub fn sailing_load(entities: &[SailingSpawn]) {
    let _guard = NativeGuard::new();
    // SAFETY: serialized by the native lock.
    unsafe { ffi::jka_sailing_reset() };
    for entity in entities.iter().filter(|e| e.is_sailing_marker()) {
        let owned: Vec<(CString, CString)> = entity
            .pairs
            .iter()
            .filter_map(|(k, v)| Some((CString::new(k.as_str()).ok()?, CString::new(v.as_str()).ok()?)))
            .collect();
        let keys: Vec<*const c_char> = owned.iter().map(|(k, _)| k.as_ptr()).collect();
        let values: Vec<*const c_char> = owned.iter().map(|(_, v)| v.as_ptr()).collect();
        let (mins, maxs) = entity
            .model_bounds
            .as_ref()
            .map_or((std::ptr::null(), std::ptr::null()), |(a, b)| (a.as_ptr(), b.as_ptr()));
        // SAFETY: the key/value pointers live in `owned` for the call; the native
        // side copies what it keeps into BG structs before returning.
        unsafe { ffi::jka_sailing_spawn(keys.as_ptr(), values.as_ptr(), keys.len() as i32, mins, maxs) };
    }
}

/// Apply `CS_SAILING_OCEANS + index`. False when rejected (no such ocean, or
/// a malformed string), in which case the ocean keeps its previous state.
pub fn sailing_apply_ocean_state(index: usize, state: &[u8]) -> bool {
    let Ok(state) = CString::new(state) else { return false };
    let _guard = NativeGuard::new();
    // SAFETY: serialized by the native lock; `state` outlives the call.
    unsafe { ffi::jka_sailing_apply_ocean_state(index as i32, state.as_ptr()) != 0 }
}

/// Apply `CS_DYNAMIC_WEATHER + index` (the map's wind, which the sea's
/// spectrum reads). False when rejected.
pub fn sailing_apply_weather_state(index: usize, state: &[u8]) -> bool {
    let Ok(state) = CString::new(state) else { return false };
    let _guard = NativeGuard::new();
    // SAFETY: serialized by the native lock; `state` outlives the call.
    unsafe { ffi::jka_sailing_apply_weather_state(index as i32, state.as_ptr()) != 0 }
}

/// `SAILING_SEA_MAX_WAVES`: two physics tiles of 128 waves.
pub const SAILING_SEA_MAX_WAVES: usize = 256;

/// One physics wave as an FFT lattice entry: the texel at signed index
/// (`nx`, `nz`) of tile `cascade` holds (`re`, `im`, `m`), its twin at
/// (-`nx`, -`nz`) the conjugate and -`m`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SailingSeaWave {
    pub cascade: u32,
    pub nx: i32,
    pub nz: i32,
    pub re: f32,
    pub im: f32,
    pub m: f32,
}

/// `BG_SailingSea`: the sea physics floats in, which the Hybrid ocean draws.
/// Lengths in metres in Blue Water's frame except the swell (map units).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SailingSea {
    pub significant_height: f32,
    pub direction_degrees: f32,
    pub peak_wavelength: f32,
    pub choppiness: f32,
    pub wind_speed: f32,
    pub tile_sizes: [f32; 3],
    pub fft_blend: f32,
    pub swell_amplitude: f32,
    pub swell_wavelength: f32,
    pub swell_speed: f32,
    pub swell_steepness: f32,
    pub waves: Vec<SailingSeaWave>,
}

/// Ocean `index`'s sea, built (or rebuilt after an ocean/weather change) by
/// the native BG code, or None without that ocean.
pub fn sailing_sea(index: usize) -> Option<SailingSea> {
    let mut params = [0.0f32; 13];
    let mut raw = vec![0.0f32; SAILING_SEA_MAX_WAVES * 6];
    let _guard = NativeGuard::new();
    // SAFETY: serialized by the native lock; writes 13 params and at most
    // SAILING_SEA_MAX_WAVES * 6 floats.
    let count = unsafe {
        ffi::jka_sailing_sea(index as i32, params.as_mut_ptr(), raw.as_mut_ptr(), SAILING_SEA_MAX_WAVES as i32)
    };
    if count < 0 {
        return None;
    }
    let waves = raw.chunks_exact(6).take(count as usize).map(|w| SailingSeaWave {
        cascade: w[0] as u32, nx: w[1] as i32, nz: w[2] as i32, re: w[3], im: w[4], m: w[5],
    }).collect();
    Some(SailingSea {
        significant_height: params[0], direction_degrees: params[1], peak_wavelength: params[2],
        choppiness: params[3], wind_speed: params[4], tile_sizes: [params[5], params[6], params[7]],
        fft_blend: params[8], swell_amplitude: params[9], swell_wavelength: params[10],
        swell_speed: params[11], swell_steepness: params[12], waves,
    })
}

/// The predicted analytic surface height at (x, y) and server time `time_ms`,
/// or `None` outside every ocean volume.
pub fn sailing_wave_height(x: f32, y: f32, time_ms: i32) -> Option<f32> {
    let mut height = 0.0f32;
    let _guard = NativeGuard::new();
    // SAFETY: serialized by the native lock; writes one float.
    (unsafe { ffi::jka_sailing_wave_height(x, y, time_ms, &mut height) } != 0).then_some(height)
}

#[cfg(test)]
mod waterspout_tests {
    use super::*;

    fn entity(pairs: &[(&str, &str)]) -> SailingSpawn {
        SailingSpawn { pairs: pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(), model_bounds: None }
    }

    #[test]
    fn a_patrol_waits_turns_back_and_repeats() {
        let corner = |x, wait, next| WaterspoutCorner { origin: [x, 0.0, 0.0], speed: 0.0, wait, next };
        let mut spout = WaterspoutSpawn { speed: 100.0, path: vec![corner(200.0, 1.0, Some(1)), corner(-100.0, 0.0, Some(0))], ..Default::default() };
        // 2 s out, 1 s wait, 3 s to the far corner and 3 s back: 7 s a round.
        for (seconds, x) in [(0.0, 0.0), (1.0, 100.0), (2.5, 200.0), (4.0, 100.0), (6.0, -100.0), (7.0, 0.0), (9.5, 200.0), (11.0, 100.0), (704.0, 100.0)] {
            assert!((spout.origin_at(seconds)[0] - x).abs() < 0.1, "{seconds}: {:?}", spout.origin_at(seconds));
        }
        spout.path[1].next = None;
        assert_eq!(spout.origin_at(1000.0)[0], -100.0);
        assert_eq!(WaterspoutSpawn::default().origin_at(5.0), [0.0; 3]);
    }

    #[test]
    fn a_waterspout_takes_its_keys_the_cloud_base_and_a_patrol_path() {
        let spout = sailing_waterspout(&[
            entity(&[("classname", "misc_dynamic_weather"), ("origin", "0 0 9000"), ("height", "2000"), ("curvatureRatio", "50")]),
            entity(&[("classname", "misc_sailing_waterspout"), ("origin", "10 20 1000"), ("coreRadius", "400"),
                ("direction", "-1"), ("target", "a"), ("spawnflags", "1")]),
            entity(&[("classname", "path_corner"), ("targetname", "b"), ("target", "a"), ("origin", "5 0 0")]),
            entity(&[("classname", "path_corner"), ("targetname", "a"), ("target", "b"), ("speed", "300")]),
        ]).unwrap();
        assert_eq!((spout.state.origin, spout.state.height, spout.state.core_radius), ([10.0, 20.0, 1000.0], 8000.0, 400.0));
        assert_eq!((spout.state.tangential_speed, spout.state.intensity), (-1000.0, 0.0));
        assert_eq!(spout.path.iter().map(|corner| corner.next).collect::<Vec<_>>(), [Some(1), Some(0)]);
        assert_eq!((spout.path[0].speed, spout.path[1].origin), (300.0, [5.0, 0.0, 0.0]));
        assert!(sailing_waterspout(&[entity(&[("classname", "path_corner")])]).is_none());
    }
}
