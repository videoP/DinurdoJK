//! Submit handle for the shared `jka-background-cpu` lane, held by
//! presentation systems below the app (dynamic saber cuts). Jobs must be non
//! frame-critical and must not touch stateful physics; results go back through
//! the caller's own channel.
use std::sync::mpsc::{SyncSender, TrySendError};
use std::sync::OnceLock;

pub type Work = Box<dyn FnOnce() + Send + 'static>;

pub fn submit(tx: &SyncSender<Work>, job: impl FnOnce() + Send + 'static) -> Result<(), String> {
    tx.try_send(Box::new(job)).map_err(|error| match error {
        TrySendError::Full(_) => "background job queue is full".to_owned(),
        TrySendError::Disconnected(_) => "background worker stopped".to_owned(),
    })
}

#[derive(Clone)]
pub struct CpuJobHandle(SyncSender<Work>);

impl CpuJobHandle {
    pub fn new(lane: SyncSender<Work>) -> Self {
        Self(lane)
    }

    pub fn submit(&self, job: impl FnOnce() + Send + 'static) -> Result<(), String> {
        submit(&self.0, job)
    }
}

static SHARED: OnceLock<CpuJobHandle> = OnceLock::new();

/// Makes the lane available to the renderer (snow melt). The app calls it at startup.
pub fn install(handle: CpuJobHandle) {
    let _ = SHARED.set(handle);
}

/// None without an app, as in tests.
pub fn shared() -> Option<&'static CpuJobHandle> {
    SHARED.get()
}
