//! Optional progress reporting on the thread creating a graphics pipeline.
use core::{cell::Cell, time::Duration};
use std::time::Instant;

#[derive(Clone, Copy, Debug)]
pub enum Operation {
    Lookup,
    MemoryHit,
    DiskHit,
    DiskMiss,
    Prepare,
    Build,
    Unconfirmed,
    Saved,
    SaveFailed,
    NoDataToSave,
    Link,
}

#[derive(Clone, Copy)]
pub enum Event {
    Active {
        item: &'static str,
        activity: &'static str,
    },
    Finished {
        item: &'static str,
        operation: Operation,
        elapsed: Duration,
    },
}

type Observer = fn(Event);

thread_local! {
    static OBSERVER: Cell<Option<Observer>> = const { Cell::new(None) };
}

pub fn observe<T>(observer: fn(Event), create: impl FnOnce() -> T) -> T {
    struct Restore(Option<Observer>);
    impl Drop for Restore {
        fn drop(&mut self) {
            OBSERVER.set(self.0);
        }
    }
    let _restore = Restore(OBSERVER.replace(Some(observer)));
    create()
}

#[derive(Clone, Copy)]
pub(super) struct Progress {
    item: &'static str,
    observer: Option<Observer>,
}

impl Progress {
    pub(super) fn new(item: &'static str) -> Self {
        Self {
            item,
            observer: OBSERVER.get(),
        }
    }

    pub(super) fn observed(self) -> bool {
        self.observer.is_some()
    }

    pub(super) fn begin(self, activity: &'static str) -> Option<Instant> {
        let observer = self.observer?;
        observer(Event::Active {
            item: self.item,
            activity,
        });
        Some(Instant::now())
    }

    pub(super) fn end(self, start: Option<Instant>, operation: Operation) {
        if let (Some(observer), Some(start)) = (self.observer, start) {
            observer(Event::Finished {
                item: self.item,
                operation,
                elapsed: start.elapsed(),
            });
        }
    }

    pub(super) fn driver_result(
        self,
        start: Option<Instant>,
        seeded: bool,
        checked_disk: bool,
        feedback: ash::vk::PipelineCreationFeedback,
    ) {
        use ash::vk::PipelineCreationFeedbackFlags as Flags;
        let operation = if seeded {
            let valid = feedback.flags.contains(Flags::VALID);
            if valid
                && feedback
                    .flags
                    .contains(Flags::APPLICATION_PIPELINE_CACHE_HIT)
            {
                Operation::DiskHit
            } else if valid {
                Operation::DiskMiss
            } else {
                Operation::Unconfirmed
            }
        } else if checked_disk {
            Operation::DiskMiss
        } else {
            Operation::Build
        };
        self.end(start, operation);
    }
}

// Diagnostic-only host timings. Nested spans are inclusive; do not sum them
// across levels or interpret worker totals as elapsed wall time.
#[must_use]
pub(crate) struct ShaderProfile {
    phase: &'static str,
    start: Option<std::time::Instant>,
}
impl ShaderProfile {
    pub(crate) fn enabled() -> bool {
        static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        *ENABLED.get_or_init(|| std::env::var_os("DINURDOJK_SHADER_PROFILE")
            .is_some_and(|v| v == "1"))
    }
    pub(crate) fn new(phase: &'static str) -> Self {
        Self { phase, start: Self::enabled().then(std::time::Instant::now) }
    }
}
impl Drop for ShaderProfile {
    fn drop(&mut self) {
        if let Some(start) = self.start {
            let elapsed = start.elapsed();
            let end_us = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_micros();
            eprintln!("[SHADER PROFILE] phase={} thread={:?} ms={:.3} end_us={end_us}",
                self.phase, std::thread::current().id(), elapsed.as_secs_f64() * 1000.0);
        }
    }
}
