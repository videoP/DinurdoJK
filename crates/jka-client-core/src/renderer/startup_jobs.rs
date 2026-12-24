//! Renderer startup blocks that run beside each other.
//!
//! With an empty shader cache nearly all startup time is SPIR-V compiling. A
//! block needs only the device and a few layouts, so it starts as soon as those
//! exist and is joined where its result is first used.
use std::thread::{Builder, JoinHandle};
use std::time::Instant;

/// A running block.
pub(super) struct StartupJob<T> {
    name: &'static str,
    thread: JoinHandle<(T, f64)>,
}

pub(super) fn start<T: Send + 'static>(
    name: &'static str, work: impl FnOnce() -> T + Send + 'static,
) -> StartupJob<T> {
    // Renderer parts are built by value; the size is only reserved.
    let thread = Builder::new().name(format!("startup-{name}")).stack_size(16 << 20)
        .spawn(move || {
            let started = Instant::now();
            let value = work();
            (value, started.elapsed().as_secs_f64() * 1000.0)
        })
        .expect("spawn startup worker");
    StartupJob { name, thread }
}

impl<T> StartupJob<T> {
    /// Waits for the block and notes what it took.
    pub(super) fn join(self, times: &mut Vec<(&'static str, f64)>) -> T {
        let (value, ms) = self.thread.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic));
        times.push((self.name, ms));
        value
    }
}

/// Runs both at once and returns their results.
pub(crate) fn both<A, B: Send>(here: impl FnOnce() -> A, beside: impl FnOnce() -> B + Send) -> (A, B) {
    std::thread::scope(|scope| {
        let beside = Builder::new().name("startup-beside".into()).spawn_scoped(scope, beside)
            .expect("spawn startup worker");
        let here = here();
        (here, beside.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic)))
    })
}
