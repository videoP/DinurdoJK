//! Picks which parts of the simulation work that is spread over frames run in this one, so that heavy parts of
//! different systems do not land in the same frame. The systems keep their simulations: each says what it has and
//! by when, runs as many parts as it is given, and carries on from there.
//!
//! Alone, a system gets every part whose time has come. A part waits only while another system has an uneven frame,
//! and never until a second part of its own would be owed. So every step is done before the next one begins, and at
//! a low frame rate, where parts come due in every frame, nothing waits.
//!
//! For parts with a deadline. How much open-ended work fits in a frame is another question (`WorldGiPacer`).

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum System {
    OceanFft,
    WindDrifts,
    /// Each simulated river, by its id.
    River(u64),
}

/// What a system has for this frame.
#[derive(Clone, Copy, Debug)]
pub struct Work {
    /// Parts left of the step under way.
    pub left: u32,
    /// Parts whose time has come, and the fraction of the next one. Below 0 between two steps.
    pub due: f64,
    /// Parts that come due per frame at this frame rate.
    pub per_frame: f64,
    /// The step begins: its first part goes with the inputs taken for it, and does not wait.
    pub begins: bool,
}

impl Work {
    /// A step of `count` parts, `done` of them run, that come due evenly over the `period` until the next step: the
    /// first at once. `elapsed` is the time since the step began and `frame` what a frame adds to it, all on the
    /// system's own clock. Period 0: every step runs whole, in its frame.
    pub fn evenly(count: u32, done: u32, elapsed: f64, period: f64, frame: f64) -> Self {
        let (left, begins) = (count.saturating_sub(done), done == 0);
        if period <= 0.0 { return Self { left, due: f64::INFINITY, per_frame: f64::INFINITY, begins }; }
        let parts = |time: f64| time / period * f64::from(count);
        Self { left, due: 1.0 + parts(elapsed) - f64::from(done), per_frame: parts(frame), begins }
    }
}

struct Job {
    system: System,
    /// It asked in this frame, and runs this many parts in it.
    asked: bool,
    ran: u32,
    /// `Work::due` of the next frame, if that is as long as this one.
    next_due: f64,
    /// Parts it runs in every frame at this frame rate. Waiting cannot get out of their way.
    steady: u32,
    /// More than those run in this frame, or are expected to until it has asked.
    heavy: bool,
}

/// One per renderer. Holds the systems that asked in the last frame.
#[derive(Default)]
pub struct FrameScheduler { jobs: Vec<Job> }

/// Whole parts; what is below 0 or too large saturates.
fn whole(parts: f64) -> u32 { parts as u32 }

impl FrameScheduler {
    /// Once per frame, before any system asks.
    pub fn begin_frame(&mut self) {
        self.jobs.retain(|job| job.asked);
        for job in &mut self.jobs {
            (job.asked, job.ran) = (false, 0);
            job.heavy = whole(job.next_due) > job.steady;
        }
    }

    /// How many more parts `system` runs now. It asks in every frame, also between two steps, so that the others
    /// know when its next one comes; and again in the same frame for a step that begins after one has ended.
    pub fn parts_now(&mut self, system: System, work: Work) -> u32 {
        let due = whole(work.due).min(work.left);
        let others_heavy = self.jobs.iter().any(|job| job.system != system && job.heavy);
        // A frame that adds no time (a photo, a pause) is none to wait for.
        let parts = if others_heavy && work.per_frame > 0.0 {
            // At most one part may be owed when the next frame comes.
            let must = whole(work.due + work.per_frame).saturating_sub(1).max(u32::from(work.begins));
            due.min(must)
        } else { due };
        let index = self.jobs.iter().position(|job| job.system == system).unwrap_or_else(|| {
            self.jobs.push(Job { system, asked: false, ran: 0, next_due: 0.0, steady: 0, heavy: false });
            self.jobs.len() - 1
        });
        let job = &mut self.jobs[index];
        job.asked = true;
        job.ran = job.ran.saturating_add(parts);
        job.next_due = work.due - f64::from(parts) + work.per_frame;
        job.steady = whole(work.per_frame);
        job.heavy = job.ran > job.steady;
        parts
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OTHER: System = System::River(1);

    /// A frame in which the other system begins a long step, after which it is idle for a while.
    fn busy_frame() -> FrameScheduler {
        let mut scheduler = FrameScheduler::default();
        scheduler.begin_frame();
        assert_eq!(scheduler.parts_now(OTHER, Work::evenly(1, 0, 0.0, 1.0, 0.1)), 1);
        scheduler
    }

    #[test]
    fn alone_every_part_runs_when_it_is_due() {
        let mut scheduler = FrameScheduler::default();
        for (elapsed, frame, done, parts) in [(0.0, 0.1, 0, 1), (0.1, 0.1, 1, 0), (0.25, 0.1, 1, 1), (0.9, 0.3, 2, 2), (0.3, 1.5, 0, 2)] {
            scheduler.begin_frame();
            assert_eq!(scheduler.parts_now(System::WindDrifts, Work::evenly(4, done, elapsed, 1.0, frame)), parts);
        }
    }

    #[test]
    fn a_part_waits_for_the_others_heavy_frame_and_runs_in_the_next() {
        let mut scheduler = busy_frame();
        assert_eq!(scheduler.parts_now(System::OceanFft, Work::evenly(2, 1, 0.5, 1.0, 0.1)), 0);
        scheduler.begin_frame();
        assert_eq!(scheduler.parts_now(System::OceanFft, Work::evenly(2, 1, 0.6, 1.0, 0.1)), 1);
    }

    #[test]
    fn nothing_waits_past_the_next_step_or_at_a_low_frame_rate() {
        // The next frame begins the next step.
        assert_eq!(busy_frame().parts_now(System::OceanFft, Work::evenly(2, 1, 0.95, 1.0, 0.1)), 1);
        // Frames longer than a part, and longer than a step.
        assert_eq!(busy_frame().parts_now(System::WindDrifts, Work::evenly(4, 1, 0.5, 1.0, 0.3)), 2);
        assert_eq!(busy_frame().parts_now(System::WindDrifts, Work::evenly(4, 0, 0.8, 1.0, 1.5)), 4);
        // A step that begins, a step that is not spread, and a clock that stands still.
        assert_eq!(busy_frame().parts_now(System::OceanFft, Work::evenly(2, 0, 0.0, 1.0, 0.1)), 1);
        assert_eq!(busy_frame().parts_now(System::OceanFft, Work::evenly(2, 1, 0.1, 0.0, 0.1)), 1);
        assert_eq!(busy_frame().parts_now(System::OceanFft, Work::evenly(2, 1, 0.5, 1.0, 0.0)), 1);
    }

    #[test]
    fn a_system_yields_to_one_that_is_expected_later_in_the_frame() {
        let mut scheduler = FrameScheduler::default();
        scheduler.begin_frame();
        // Its next step begins in the next frame.
        assert_eq!(scheduler.parts_now(OTHER, Work::evenly(1, 1, 0.95, 1.0, 0.1)), 0);
        scheduler.begin_frame();
        assert_eq!(scheduler.parts_now(System::OceanFft, Work::evenly(2, 1, 0.5, 1.0, 0.1)), 0);
    }
}
