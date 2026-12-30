//! Optional client-side event preparation workers.
//!
//! The receive queue remains the authority for event ordering. Workers only
//! perform side-effect-free semantic preparation; all presenter/audio/FX state
//! mutation is applied later on the CGame thread in `receive_sequence` order.

use std::{
    sync::{
        atomic::{AtomicUsize, Ordering},
        OnceLock,
    },
    time::Instant,
};

use jka_assets::siege::SiegeClassVisual;
use rayon::prelude::*;

use crate::{
    audio::{SoundDecodeJob, SoundDecodeResult},
    thread_activity::{self, Task, ThreadSlot},
};

use super::{
    bleeding::{prepare_hit_blood, HitBlood},
    event_presenter::{prepare_event_visual, PreparedEventVisual},
    sound_presenter::{prepare_sound_event, PreparedSoundEvent, SoundPrepData},
    weapon_fx::{prepare_entity_event, FxEventAssets, PreparedFxEvent},
    ClientGameState, PresentationEvent,
};

const MAX_EVENT_WORKERS: usize = 8;

#[derive(Debug)]
pub struct PreparedPresentationEvent {
    pub event: PresentationEvent,
    pub duel_hidden: bool,
    pub sound: Option<PreparedSoundEvent>,
    pub fx: PreparedFxEvent,
    pub blood: HitBlood,
    pub visual: PreparedEventVisual,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct EventWorkerStats {
    pub jobs: u32,
    pub pool_threads: u32,
    pub parallel: bool,
    pub wall_ms: f64,
}

#[derive(Debug)]
pub struct PreparedEventBatch {
    pub events: Vec<PreparedPresentationEvent>,
    pub stats: EventWorkerStats,
}

pub struct SoundDecodeBatch {
    pub results: Vec<SoundDecodeResult>,
    pub stats: EventWorkerStats,
}

/// cg_eventWorkerMin: smallest event batch that goes to the pool. Waking the pool
/// costs 50-200 us and one event about 5 us, so ordinary batches stay on the caller.
pub const DEFAULT_PARALLEL_MIN: usize = 32;
static PARALLEL_MIN: AtomicUsize = AtomicUsize::new(DEFAULT_PARALLEL_MIN);

pub fn parallel_min() -> usize {
    PARALLEL_MIN.load(Ordering::Relaxed)
}

pub fn set_parallel_min(events: usize) {
    PARALLEL_MIN.store(events.max(2), Ordering::Relaxed);
}

static EVENT_WORKER_POOL: OnceLock<Option<rayon::ThreadPool>> = OnceLock::new();

fn requested_worker_count() -> usize {
    std::thread::available_parallelism()
        .map_or(1, |count| count.get())
        .saturating_sub(1)
        .clamp(1, MAX_EVENT_WORKERS)
}

fn worker_pool() -> Option<&'static rayon::ThreadPool> {
    EVENT_WORKER_POOL
        .get_or_init(|| {
            let workers = requested_worker_count();
            rayon::ThreadPoolBuilder::new()
                .num_threads(workers)
                .thread_name(|index| format!("jka-event-{index}"))
                .build()
                .map_err(|error| eprintln!("Event worker pool unavailable: {error}"))
                .ok()
        })
        .as_ref()
}

pub fn worker_count() -> usize {
    worker_pool().map_or(0, |pool| pool.current_num_threads())
}

fn prepare_one(
    event: PresentationEvent,
    game: &ClientGameState,
    siege_classes: &[SiegeClassVisual],
    sound_prep: Option<&SoundPrepData>,
    fx_assets: FxEventAssets<'_>,
) -> PreparedPresentationEvent {
    let duel_hidden = game.duel_hides_combat_event(&event);
    let fx = if duel_hidden { PreparedFxEvent::None }
        else { prepare_entity_event(&event, game, siege_classes, fx_assets) };
    // Non-flesh saber impacts use the sound authored in the effect.
    let sound = sound_prep
        .filter(|_| !duel_hidden && !fx.is_bloodless_saber_hit())
        .map(|prep| prepare_sound_event(&event, game, siege_classes, prep));
    let blood = if duel_hidden { HitBlood::default() }
        else { prepare_hit_blood(&event, game, fx_assets.vehicles) };
    let visual = prepare_event_visual(&event, game);
    PreparedPresentationEvent {
        event,
        duel_hidden,
        sound,
        fx,
        blood,
        visual,
    }
}

fn prepare_one_profiled(
    event: PresentationEvent,
    game: &ClientGameState,
    siege_classes: &[SiegeClassVisual],
    sound_prep: Option<&SoundPrepData>,
    fx_assets: FxEventAssets<'_>,
) -> PreparedPresentationEvent {
    // This function is only called from EVENT_WORKER_POOL. Rayon assigns a
    // stable 0-based index to each worker in that pool, so each event thread
    // gets its own independent profiler slot instead of colliding with the
    // map-job WORKER 0..7 slots.
    let _activity = rayon::current_thread_index()
        .and_then(ThreadSlot::event_worker)
        .map(|slot| thread_activity::activity(slot, Task::EventPrep));
    prepare_one(
        event,
        game,
        siege_classes,
        sound_prep,
        fx_assets,
    )
}

pub fn prepare_inline(
    event: PresentationEvent,
    game: &ClientGameState,
    siege_classes: &[SiegeClassVisual],
    sound_prep: Option<&SoundPrepData>,
    fx_assets: FxEventAssets<'_>,
) -> PreparedPresentationEvent {
    prepare_one(
        event,
        game,
        siege_classes,
        sound_prep,
        fx_assets,
    )
}

fn decode_sound_profiled(job: SoundDecodeJob) -> SoundDecodeResult {
    let _activity = rayon::current_thread_index()
        .and_then(ThreadSlot::event_worker)
        .map(|slot| thread_activity::activity(slot, Task::EventSoundDecode));
    job.decode()
}

/// Decode already-staged compressed SFX bytes. The VFS read and the eventual
/// cache/audio mutation remain on the owner thread; workers only run codec CPU.
/// Indexed parallel collect keeps first-request order for deterministic commit.
pub fn decode_sound_batch(
    jobs: Vec<SoundDecodeJob>,
    workers_enabled: bool,
) -> SoundDecodeBatch {
    let started = Instant::now();
    let job_count = u32::try_from(jobs.len()).unwrap_or(u32::MAX);
    let pool = workers_enabled
        .then(worker_pool)
        .flatten()
        .filter(|_| jobs.len() > 1);

    let (results, parallel, pool_threads) = if let Some(pool) = pool {
        let results = pool.install(|| {
            jobs
                .into_par_iter()
                .map(decode_sound_profiled)
                .collect::<Vec<_>>()
        });
        (results, true, pool.current_num_threads() as u32)
    } else {
        (
            jobs.into_iter().map(SoundDecodeJob::decode).collect(),
            false,
            0,
        )
    };

    SoundDecodeBatch {
        results,
        stats: EventWorkerStats {
            jobs: job_count,
            pool_threads,
            parallel,
            wall_ms: started.elapsed().as_secs_f64() * 1000.0,
        },
    }
}

/// Prepare a receive-queue batch. `workers_enabled=false` deliberately runs
/// the identical semantic preparation on the CGame thread, making this a clean
/// A/B test of execution location rather than two behavior implementations.
///
/// Batches below `parallel_min` stay on the caller even when enabled: the
/// parallel dispatch barrier costs more than preparing a few cheap events.
pub fn prepare_batch(
    events: Vec<PresentationEvent>,
    game: &ClientGameState,
    siege_classes: &[SiegeClassVisual],
    sound_prep: Option<&SoundPrepData>,
    fx_assets: FxEventAssets<'_>,
    workers_enabled: bool,
) -> PreparedEventBatch {
    let started = Instant::now();
    let jobs = u32::try_from(events.len()).unwrap_or(u32::MAX);
    let pool = workers_enabled
        .then(worker_pool)
        .flatten()
        .filter(|_| events.len() >= parallel_min());

    let (events, parallel, pool_threads) = if let Some(pool) = pool {
        // Vec's indexed parallel iterator preserves input ordering on collect,
        // so the CGame application phase still sees receive_sequence order.
        let prepared = pool.install(|| {
            events
                .into_par_iter()
                .map(|event| {
                    prepare_one_profiled(
                        event,
                        game,
                        siege_classes,
                        sound_prep,
                        fx_assets,
                    )
                })
                .collect::<Vec<_>>()
        });
        (prepared, true, pool.current_num_threads() as u32)
    } else {
        (
            events
                .into_iter()
                .map(|event| {
                    prepare_one(
                        event,
                        game,
                        siege_classes,
                        sound_prep,
                        fx_assets,
                    )
                })
                .collect(),
            false,
            0,
        )
    };

    debug_assert!(events.windows(2).all(|pair| {
        pair[0].event.receive_sequence < pair[1].event.receive_sequence
    }));

    PreparedEventBatch {
        events,
        stats: EventWorkerStats {
            jobs,
            pool_threads,
            parallel,
            wall_ms: started.elapsed().as_secs_f64() * 1000.0,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jka_assets::saber::SaberDefinitions;
    use jka_protocol::{
        entity_event::EntityEvent,
        gamestate::{EntityState, ENTITY_FIELDS},
    };

    fn event(sequence: u64, kind: EntityEvent) -> PresentationEvent {
        PresentationEvent {
            receive_sequence: sequence,
            predicted_fire_command_time: None,
            source_entity_num: sequence as u16,
            entity_num: sequence as u16,
            event: kind,
            raw_event: kind as i32,
            parm: 0,
            position: [0.0; 3],
            event_only_entity: false,
            server_time: sequence as i32,
            state: EntityState {
                number: sequence as u16,
                fields: [0; ENTITY_FIELDS.len()],
            },
        }
    }

    #[test]
    fn worker_batch_preserves_receive_queue_order() {
        set_parallel_min(2);
        let game = ClientGameState::new();
        let definitions = FxEventAssets {
            sabers: &SaberDefinitions::default(),
            vehicles: None,
        };
        let prep = SoundPrepData::default();
        let input = vec![
            event(7, EntityEvent::EV_SABER_HIT),
            event(8, EntityEvent::EV_FOOTSTEP),
            event(9, EntityEvent::EV_SABER_BLOCK),
        ];
        let batch = prepare_batch(input, &game, &[], Some(&prep), definitions, true);
        let sequences = batch
            .events
            .iter()
            .map(|prepared| prepared.event.receive_sequence)
            .collect::<Vec<_>>();
        assert_eq!(sequences, vec![7, 8, 9]);
        assert_eq!(batch.stats.jobs, 3);
    }

    #[test]
    fn one_event_never_uses_parallel_barrier() {
        let game = ClientGameState::new();
        let definitions = FxEventAssets {
            sabers: &SaberDefinitions::default(),
            vehicles: None,
        };
        let prep = SoundPrepData::default();
        let batch = prepare_batch(
            vec![event(11, EntityEvent::EV_SABER_HIT)],
            &game,
            &[],
            Some(&prep),
            definitions,
            true,
        );
        assert!(!batch.stats.parallel);
        assert_eq!(batch.stats.pool_threads, 0);
    }
}
