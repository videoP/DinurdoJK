//! Decoded room parameters and guide samples shared by acoustic engines.
use super::{EalMap, EalObstruction, EalPreset, EnvironmentAt};
use jka_echofield::reverb::ReverbSlot;

pub(crate) fn millibels_to_amplitude(value: f32) -> f32 {
    10_f32.powf(value / 2000.0)
}

pub(crate) struct RoomPreset<'a> {
    words: &'a [u32],
    pub decay_time: f32,
    pub decay_lf_ratio: f32,
    pub decay_hf_ratio: f32,
    room_mb: f32,
    late_mb: f32,
}

impl<'a> RoomPreset<'a> {
    pub fn decode(preset: &'a EalPreset) -> Option<Self> {
        let words = &preset.eax_words;
        let f = |i: usize| f32::from_bits(words[i]);
        let m = |i: usize| words[i] as i32 as f32;
        let (decay_time, decay_lf_ratio, decay_hf_ratio, room_mb, late_mb) = match words.len() {
            14 => (f(3), 1.0, f(4), m(0), m(7)),
            28 => (f(6), f(8), f(7), m(3), m(14)),
            _ => return None,
        };
        Some(Self {
            words,
            decay_time,
            decay_lf_ratio,
            decay_hf_ratio,
            room_mb,
            late_mb,
        })
    }

    pub fn combined_late_gain(&self) -> f32 {
        millibels_to_amplitude(self.room_mb + self.late_mb)
    }

    pub fn efx(&self, mut room: ReverbSlot) -> Option<ReverbSlot> {
        let f = |i: usize| f32::from_bits(self.words[i]);
        let mb = |i: usize| millibels_to_amplitude(self.words[i] as i32 as f32);
        room.decay_time = self.decay_time;
        room.decay_hf_ratio = self.decay_hf_ratio;
        room.gain = millibels_to_amplitude(self.room_mb);
        room.late_gain = millibels_to_amplitude(self.late_mb);
        if self.words.len() == 28 {
            room.decay_lf_ratio = self.decay_lf_ratio;
            room.density = (f(1).powi(3) / 16.0).clamp(0.0, 1.0);
            room.diffusion = f(2);
            room.gain_hf = mb(4);
            room.gain_lf = mb(5);
            room.reflections_gain = mb(9);
            room.reflections_delay = f(10);
            room.reflections_pan = [f(11), f(12), f(13)];
            room.late_delay = f(15);
            room.late_pan = [f(16), f(17), f(18)];
            room.echo_time = f(19);
            room.echo_depth = f(20);
            room.modulation_time = f(21);
            room.modulation_depth = f(22);
            room.air_absorption_gain_hf = millibels_to_amplitude(f(23));
            room.hf_reference = f(24);
            room.lf_reference = f(25);
            room.room_rolloff = f(26);
        } else {
            // Preserve the caller's defaults for fields EAX2 lacks.
            room.gain_hf = mb(1);
            room.room_rolloff = f(2);
            room.reflections_gain = mb(5);
            room.reflections_delay = f(6);
            room.late_delay = f(8);
            room.density = (f(10).powi(3) / 16.0).clamp(0.0, 1.0);
            room.diffusion = f(11);
            room.air_absorption_gain_hf = millibels_to_amplitude(f(12));
        }
        let scalars = [
            room.density,
            room.diffusion,
            room.gain,
            room.gain_hf,
            room.gain_lf,
            room.decay_time,
            room.decay_hf_ratio,
            room.decay_lf_ratio,
            room.reflections_gain,
            room.reflections_delay,
            room.late_gain,
            room.late_delay,
            room.echo_time,
            room.echo_depth,
            room.modulation_time,
            room.modulation_depth,
            room.air_absorption_gain_hf,
            room.hf_reference,
            room.lf_reference,
            room.room_rolloff,
        ];
        if !(0.1..=20.0).contains(&room.decay_time)
            || !scalars
                .into_iter()
                .chain(room.reflections_pan)
                .chain(room.late_pan)
                .all(f32::is_finite)
        {
            return None;
        }
        for pan in [&mut room.reflections_pan, &mut room.late_pan] {
            let len = pan.iter().map(|x| x * x).sum::<f32>().sqrt().max(1.0);
            *pan = pan.map(|x| x / len);
        }
        Some(room)
    }
}

#[derive(Clone, Copy)]
enum GuideRegion {
    Preset(i32),
    Environment(i32),
}

pub(crate) struct GuideSample {
    pub position: [f32; 3],
    region: GuideRegion,
}

impl GuideSample {
    pub fn belongs_to(&self, env: EnvironmentAt<'_>) -> bool {
        match self.region {
            GuideRegion::Preset(id) => id == env.id,
            GuideRegion::Environment(index) => index == env.environment,
        }
    }
}

impl EalMap {
    pub(crate) fn authored_environment_at_jka(&self, point: [f32; 3]) -> Option<EnvironmentAt<'_>> {
        self.environment_at_jka(point)
            .filter(|env| env.environment >= -1)
    }

    pub(crate) fn authored_obstruction_at_jka(
        &self,
        listener: [f32; 3],
        source: [f32; 3],
    ) -> Option<EalObstruction> {
        let listener = self.authored_environment_at_jka(listener)?;
        let source = self.authored_environment_at_jka(source)?;
        let result = self.obstruction_between(listener.environment, source.environment)?;
        (result.index != -2).then_some(result.obstruction)
    }

    pub(crate) fn has_guide_points(&self) -> bool {
        !self.apertures.is_empty() || !self.diffraction_boxes.is_empty()
    }

    /// Candidate waypoints in game units. Each consumer validates them against its geometry.
    pub(crate) fn guide_points(&self) -> impl Iterator<Item = GuideSample> + '_ {
        let apertures = self.apertures.iter().flat_map(|a| {
            [0.5, 0.25, 0.75].map(|t| GuideSample {
                position: std::array::from_fn(|i| a.a[i] * (1.0 - t) + a.b[i] * t),
                region: GuideRegion::Preset(a.preset),
            })
        });
        let boxes = self.diffraction_boxes.iter().flat_map(|bounds| {
            let center = std::array::from_fn(|i| (bounds.mins[i] + bounds.maxs[i]) * 0.5);
            let offsets = (0..3).flat_map(move |axis| {
                [0.25, 0.75].map(move |t| {
                    let mut point = center;
                    point[axis] = bounds.mins[axis] * (1.0 - t) + bounds.maxs[axis] * t;
                    point
                })
            });
            std::iter::once(center)
                .chain(offsets)
                .map(|position| GuideSample {
                    position,
                    region: GuideRegion::Environment(bounds.zone),
                })
        });
        apertures
            .chain(boxes)
            .filter(|sample| sample.position.iter().all(|v| v.is_finite()))
    }
}
