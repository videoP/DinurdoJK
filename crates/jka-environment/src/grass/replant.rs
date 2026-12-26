//! Background planting of a grass type the prepared map does not hold.
use super::GrassPopulation;
use crate::{map_jobs::MapJobPool, scene::{GrassPatch, GrassPlanting}};
use std::sync::{atomic::{AtomicBool, Ordering}, mpsc, Arc};

/// One planting under way. Dropping it cancels the work that has not started.
pub(super) struct Replant {
    pub population: GrassPopulation,
    patches: mpsc::Receiver<Vec<GrassPatch>>,
    cancel: Arc<AtomicBool>,
}

impl Replant {
    pub(super) fn start(planting: &Arc<GrassPlanting>, population: GrassPopulation) -> Self {
        let (sender, patches) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let (planting, stop) = (Arc::clone(planting), Arc::clone(&cancel));
        let spawned = std::thread::Builder::new().name("jka-grass-replant".into()).spawn(move || {
            crate::map_jobs::lower_vote_prewarm_thread_priority();
            let planted = MapJobPool::new_background(Arc::clone(&stop)).and_then(|jobs| planting.plant(population, &jobs));
            match planted {
                Ok(patches) => { let _ = sender.send(patches); }
                Err(error) if !stop.load(Ordering::Acquire) => eprintln!("Grass planting failed: {error}"),
                Err(_) => {}
            }
        });
        if let Err(error) = spawned { eprintln!("Grass planting could not start: {error}"); }
        Self { population, patches, cancel }
    }

    /// The planted patches once they are ready; empty when there are none.
    pub(super) fn poll(&self) -> Option<Vec<GrassPatch>> {
        match self.patches.try_recv() {
            Ok(patches) => Some(patches),
            Err(mpsc::TryRecvError::Empty) => None,
            Err(mpsc::TryRecvError::Disconnected) => Some(Vec::new()),
        }
    }
}

impl Drop for Replant {
    fn drop(&mut self) { self.cancel.store(true, Ordering::Release); }
}
