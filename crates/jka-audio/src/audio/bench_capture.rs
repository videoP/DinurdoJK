//! Opt-in single-producer/single-consumer final-mix capture. One session per
//! device. The callback never allocates, locks, writes files or waits here.
use std::sync::{Arc, atomic::{AtomicBool, AtomicU64, Ordering}};

struct Ring {
    slots: Box<[AtomicU64]>,
    write: AtomicU64,
    read: AtomicU64,
    frames: AtomicU64,
    dropped: AtomicU64,
    armed: AtomicBool,
    target: u64,
}

/// Main-thread end of the capture. Drain frequently (before capacity fills).
/// A nonzero drop count invalidates sample alignment; do not repair with zeros.
pub struct BenchCapture { ring: Arc<Ring> }
pub(super) struct Producer { ring: Arc<Ring>, left: Option<f32> }

impl BenchCapture {
    pub(super) fn new(target: u64, capacity: usize) -> Result<(Self, Producer), String> {
        if target == 0 || !(1..=1_048_576).contains(&capacity) {
            return Err("capture requires positive frames and capacity <= 1048576".into());
        }
        let ring = Arc::new(Ring {
            slots: (0..capacity).map(|_| AtomicU64::new(0)).collect(),
            write: AtomicU64::new(0), read: AtomicU64::new(0), frames: AtomicU64::new(0),
            dropped: AtomicU64::new(0), armed: AtomicBool::new(false), target,
        });
        Ok((Self { ring: ring.clone() }, Producer { ring, left: None }))
    }
    /// Arm once, before dispatching the measurement events. First complete
    /// master L/R pair after arming is frame zero (not a device timestamp).
    pub fn arm(&mut self) { self.ring.armed.store(true, Ordering::Release); }
    pub fn frames_seen(&self) -> u64 { self.ring.frames.load(Ordering::Acquire) }
    pub fn dropped_frames(&self) -> u64 { self.ring.dropped.load(Ordering::Acquire) }
    pub fn done(&self) -> bool { self.frames_seen() == self.ring.target }
    /// Returns complete interleaved pairs; consumer allocation is permitted.
    pub fn drain(&mut self, dst: &mut Vec<f32>) {
        let mut read = self.ring.read.load(Ordering::Relaxed);
        let write = self.ring.write.load(Ordering::Acquire);
        while read < write {
            let pair = self.ring.slots[(read % self.ring.slots.len() as u64) as usize].load(Ordering::Relaxed);
            dst.push(f32::from_bits(pair as u32));
            dst.push(f32::from_bits((pair >> 32) as u32));
            read += 1;
        }
        self.ring.read.store(read, Ordering::Release);
    }
}
impl Producer {
    pub(super) fn sample(&mut self, left: bool, sample: f32) {
        if left {
            self.left = (self.ring.armed.load(Ordering::Acquire)
                && self.ring.frames.load(Ordering::Relaxed) < self.ring.target).then_some(sample);
            return;
        }
        let Some(left) = self.left.take() else { return; };
        let write = self.ring.write.load(Ordering::Relaxed);
        let read = self.ring.read.load(Ordering::Acquire);
        if write - read < self.ring.slots.len() as u64 {
            let pair = u64::from(left.to_bits()) | (u64::from(sample.to_bits()) << 32);
            self.ring.slots[(write % self.ring.slots.len() as u64) as usize].store(pair, Ordering::Relaxed);
            self.ring.write.store(write + 1, Ordering::Release);
        } else {
            self.ring.dropped.fetch_add(1, Ordering::Relaxed);
        }
        self.ring.frames.fetch_add(1, Ordering::Release);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_capture_pairs_drops_and_stops() {
        let (mut capture, mut producer) = BenchCapture::new(4, 2).unwrap();
        producer.sample(true, 9.); capture.arm(); producer.sample(false, 9.);
        for i in 0..3 { producer.sample(true, i as f32); producer.sample(false, -(i as f32)); }
        let mut pcm = Vec::new(); capture.drain(&mut pcm);
        assert_eq!(pcm, [0., -0., 1., -1.]);
        producer.sample(true, 3.); producer.sample(false, -3.);
        producer.sample(true, 4.); producer.sample(false, -4.);
        capture.drain(&mut pcm);
        assert_eq!(pcm, [0., -0., 1., -1., 3., -3.]);
        assert!(capture.done()); assert_eq!(capture.dropped_frames(), 1);
    }
}
