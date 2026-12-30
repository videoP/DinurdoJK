//! Runs the thunderstorm (`crate::thunderstorm`) while it rains: lightning for the renderer, thunder for the mixer.
use super::App;
use crate::audio::{RegisteredSound, SoundAssets};
use crate::thunderstorm::{Storm, StormFrame, StormSettings, THUNDER_CLIPS};
use jka_assets::pk3::AssetSearchPath;
use std::sync::{mpsc::{self, Receiver, TryRecvError}, Arc};

/// Hz: what is left of thunder from kilometres off.
const FAR_CUTOFF: f32 = 400.0;
const PEAK: f32 = 0.95;

/// Each clip as heard near and far.
type Claps = Vec<[Arc<RegisteredSound>; 2]>;

#[derive(Default)]
enum Clips {
    #[default]
    Unloaded,
    Loading(Receiver<Result<Claps, String>>),
    Ready(Claps),
    Failed,
}

#[derive(Default)]
pub(super) struct Thunderstorm {
    storm: Storm,
    frame: Option<Arc<StormFrame>>,
    clips: Clips,
}

impl Thunderstorm {
    pub(in crate::app) fn frame(&self) -> Option<Arc<StormFrame>> { self.frame.clone() }
}

fn clip_path(clip: usize) -> String { format!("sound/japro/thunder/thunder_{clip:02}.mp3") }

fn load(assets: AssetSearchPath) -> Result<Claps, String> {
    let mut assets = SoundAssets::new(assets);
    (0..THUNDER_CLIPS).map(|clip| {
        let path = clip_path(clip);
        let sound = assets.register(&path).map_err(|error| format!("{path}: {error}"))?;
        sound.near_and_far(FAR_CUTOFF, PEAK).ok_or_else(|| format!("{path}: empty"))
    }).collect()
}

impl App {
    pub(in crate::app) fn tick_thunderstorm(&mut self) {
        // The game's clock, so that a paused demo holds its strike and an export plays them at its own pace.
        let time = self.game_session.as_ref().map(|session| f64::from(session.cgame_time) / 1000.0);
        let Some(time) = time.filter(|_| self.video.thunderstorm && !self.front_end && self.loading.is_none()
            && self.effective_weather_type().is_rain()) else {
            self.thunderstorm = Default::default();
            return;
        };
        let settings = StormSettings {
            rate: self.video.lightning_rate, distance: self.video.lightning_distance, brightness: self.video.lightning_flash,
        };
        let (frame, claps) = self.thunderstorm.storm.update(time, self.camera.position, self.camera.forward(), settings);
        self.thunderstorm.frame = Some(Arc::new(frame));

        self.tick_thunder_clips();
        let Clips::Ready(clips) = &self.thunderstorm.clips else { return };
        let Some(sound) = self.game_session.as_mut().and_then(|session| session.sound_presenter.as_mut()) else { return };
        for clap in claps {
            let volume = clap.volume * self.video.thunder_volume;
            if volume <= 0.002 { continue; }
            sound.play_prepared(&clip_path(clap.clip), Arc::clone(&clips[clap.clip][usize::from(clap.far)]), volume);
        }
    }

    fn tick_thunder_clips(&mut self) {
        let result = match &self.thunderstorm.clips {
            Clips::Unloaded => {
                let (base, game) = (self.base.clone(), self.game.clone());
                let (done, clips) = mpsc::channel();
                let spawned = std::thread::Builder::new().name("thunder-clips".to_owned()).spawn(move || {
                    let _ = done.send(AssetSearchPath::open_game(&base, game.as_deref()).map_err(|error| error.to_string()).and_then(load));
                });
                self.thunderstorm.clips = if spawned.is_ok() { Clips::Loading(clips) } else { Clips::Failed };
                return;
            }
            Clips::Loading(clips) => match clips.try_recv() {
                Ok(result) => result,
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => Err("the loader stopped".to_owned()),
            },
            Clips::Ready(_) | Clips::Failed => return,
        };
        self.thunderstorm.clips = match result {
            Ok(clips) => Clips::Ready(clips),
            Err(error) => {
                self.push_console_line(format!("^3Thunder unavailable:^7 {error}"));
                Clips::Failed
            }
        };
    }
}
