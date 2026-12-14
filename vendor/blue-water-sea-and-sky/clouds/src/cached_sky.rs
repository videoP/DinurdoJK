//! Model-independent timing for cached sky/cloud snapshots. Native producers retain
//! their own textures, geometry, irradiance, and GPU work admission.
pub const CAPTURE_SECONDS: f64 = 4.0;

/// Never catch up after a stall, demo seek, pause or device reset.
#[derive(Default, Debug)]
pub struct MotionClock {
    last: Option<f64>,
    pub seconds: f64,
    pub displacement: [f64; 2],
}
impl MotionClock {
    pub fn tick(&mut self, source_time: f64, frozen: bool, velocity: [f64; 2]) {
        if !source_time.is_finite() { self.last = None; return; }
        let dt = self.last.replace(source_time).map_or(0.0, |last| source_time - last);
        if frozen || !(0.0..=0.75).contains(&dt) || !velocity.iter().all(|v| v.is_finite()) { return; }
        let dt = dt.min(0.25);
        self.seconds += dt;
        for i in 0..2 { self.displacement[i] += velocity[i] * dt; }
    }
}

/// Slow captures extend the blend rather than queueing additional jobs.
pub fn fade_duration(capture_seconds: f64) -> f64 { capture_seconds.max(0.25) }
pub fn blend_fraction(age: f64, duration: f64) -> f32 { (age / duration.max(0.25)).clamp(0.0, 1.0) as f32 }
pub fn refresh_due(age: f64, duration: f64) -> bool { age >= duration }

/// Logical-time cadence. A producer admits at most one job, and calls publish
/// only after a complete snapshot is ready. No wall-clock catch-up queue.
#[derive(Debug)]
pub struct Refresh {
    published: f64,
    started: f64,
    fade: f64,
}
impl Default for Refresh {
    fn default() -> Self { Self { published: 0.0, started: 0.0, fade: CAPTURE_SECONDS } }
}
impl Refresh {
    pub fn due(&self, now: f64) -> bool { refresh_due(now - self.published, self.fade.max(CAPTURE_SECONDS)) }
    pub fn start(&mut self, now: f64) { self.started = now; }
    pub fn publish(&mut self, now: f64) { self.fade = fade_duration(now - self.started).max(CAPTURE_SECONDS); self.published = now; }
    pub fn blend(&self, now: f64) -> f32 { blend_fraction(now - self.published, self.fade) }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn clock_pauses_and_drops_stalls() {
        let mut c=MotionClock::default(); c.tick(1.,false,[2.,0.]); c.tick(1.25,false,[2.,0.]);
        c.tick(20.,false,[2.,0.]); c.tick(20.25,true,[2.,0.]);
        assert_eq!(c.seconds,0.25); assert_eq!(c.displacement,[0.5,0.]);
    }
    #[test] fn refresh_no_catch_up() {
        let mut r=Refresh::default(); assert!(!r.due(3.)); assert!(r.due(4.));
        r.start(4.); r.publish(10.); assert_eq!(r.blend(13.),0.5); assert!(!r.due(15.)); assert!(r.due(16.));
    }
}
