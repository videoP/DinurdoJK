//! Persistent finishers, one outstanding job each, same-frame ordered submission.
use crate::renderer::{PlanarReflectionDebugMode, Renderer};
use std::{sync::mpsc, thread, time::Instant};

struct Job {
    encoder: wgpu::CommandEncoder,
    measure: bool,
}

pub(in crate::renderer) struct Finished {
    pub buffer: wgpu::CommandBuffer,
    pub milliseconds: f64,
}

pub(in crate::renderer) struct EncoderFinisher {
    request: Option<mpsc::SyncSender<Job>>,
    response: Option<mpsc::Receiver<Finished>>,
    join: Option<thread::JoinHandle<()>>,
    pending: bool,
}

impl EncoderFinisher {
    pub fn new(name: &str) -> Result<Self, String> {
        let (request, requests) = mpsc::sync_channel::<Job>(1);
        let (results, response) = mpsc::sync_channel(1);
        let join = thread::Builder::new()
            .name(name.into())
            .spawn(move || {
                while let Ok(job) = requests.recv() {
                    let started = job.measure.then(Instant::now);
                    let buffer = job.encoder.finish();
                    let milliseconds = started.map_or(0.0, |s| s.elapsed().as_secs_f64() * 1000.0);
                    if results
                        .send(Finished {
                            buffer,
                            milliseconds,
                        })
                        .is_err()
                    {
                        break;
                    }
                }
            })
            .map_err(|error| error.to_string())?;
        Ok(Self {
            request: Some(request),
            response: Some(response),
            join: Some(join),
            pending: false,
        })
    }

    pub fn dispatch(&mut self, encoder: wgpu::CommandEncoder, measure: bool) -> Result<(), String> {
        if self.pending {
            return Err("encoder finish already pending".into());
        }
        self.request
            .as_ref()
            .ok_or("encoder finish worker stopped")?
            .send(Job { encoder, measure })
            .map_err(|_| "encoder finish worker disconnected".to_string())?;
        self.pending = true;
        Ok(())
    }

    pub fn wait(&mut self) -> Result<Finished, String> {
        if !self.pending {
            return Err("no encoder finish pending".into());
        }
        let result = self
            .response
            .as_ref()
            .ok_or("encoder finish worker stopped")?
            .recv()
            .map_err(|_| "encoder finish worker failed".to_string());
        self.pending = false;
        result
    }
}

impl Drop for EncoderFinisher {
    fn drop(&mut self) {
        // Closing the result receiver first also releases an unconsumed result
        // and prevents shutdown from blocking on the bounded result channel.
        self.response.take();
        self.request.take();
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

/// Reflected views, the water simulation and the ray tracing scene build are
/// recorded before the world, so they are part of the prefix. The water's scene copies and surface follow the
/// models in the tail. With MSAA the caller must defer the scene resolve, or the
/// prefix and tail both resolve.
pub(super) fn eligible(
    mode: u32,
    debug: PlanarReflectionDebugMode,
) -> bool {
    mode != 0 && debug == PlanarReflectionDebugMode::Off
}

pub(super) fn ordered_buffers(
    prefix: Option<wgpu::CommandBuffer>,
    tail: wgpu::CommandBuffer,
    readback: Option<wgpu::CommandBuffer>,
) -> impl Iterator<Item = wgpu::CommandBuffer> {
    prefix
        .into_iter()
        .chain(std::iter::once(tail))
        .chain(readback)
}

impl Renderer {
    pub(in crate::renderer) fn set_encoder_finish_threads(
        &mut self,
        mode: u32,
    ) -> Result<(), String> {
        if mode > 2 {
            return Err("expected 0|1|2".into());
        }
        if self.encoder_finish_threads == mode {
            return Ok(());
        }
        // The world part is still finishing when the model part is handed over,
        // so each has its own worker.
        let (world, scene) = if mode == 2 {
            (
                Some(EncoderFinisher::new("jka-encoder-finish")?),
                Some(EncoderFinisher::new("jka-scene-finish")?),
            )
        } else {
            (None, None)
        };
        self.encoder_finisher = world;
        self.scene_encoder_finisher = scene;
        self.encoder_finish_threads = mode;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn split_finish_requires_the_conservative_raster_path() {
        let debug = PlanarReflectionDebugMode::Off;
        assert!(!eligible(0, debug));
        assert!(eligible(1, debug));
        assert!(eligible(2, debug));
        assert!(!eligible(2, PlanarReflectionDebugMode::BindingTest));
    }

    #[test]
    fn idle_worker_shutdown_and_empty_wait_are_bounded() {
        let mut worker = EncoderFinisher::new("test").unwrap();
        assert!(worker.wait().is_err());
        drop(worker);
    }
}

