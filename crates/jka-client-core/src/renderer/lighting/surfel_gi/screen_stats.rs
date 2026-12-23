use super::storage;
use bytemuck::{Pod, Zeroable};

const FRAMES: u32 = 8;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GroupStats {
    receivers: [u32; 4],
    candidates: [u32; 4],
    temporal: [u32; 4],
}

pub(super) struct Capture {
    pub(super) buffer: wgpu::Buffer,
    pub(super) frame: u32,
}

impl Capture {
    pub(super) fn new(device: &wgpu::Device, groups: [u32; 2]) -> Self {
        let rows = u64::from(groups[0]) * u64::from(groups[1]) * u64::from(FRAMES);
        Self {
            buffer: storage(
                device,
                "Surfel coverage group counters",
                rows * std::mem::size_of::<GroupStats>() as u64,
            ),
            frame: 0,
        }
    }

    pub(super) fn advance(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
    ) -> bool {
        self.frame += 1;
        if self.frame < FRAMES {
            return false;
        }
        let size = self.buffer.size();
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Surfel coverage readback"),
            size,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        encoder.copy_buffer_to_buffer(&self.buffer, 0, &readback, 0, size);
        let mapped = readback.clone();
        encoder.map_buffer_on_submit(&readback, wgpu::MapMode::Read, .., move |result| {
            if let Err(error) = result {
                eprintln!("[SurfelStats] Readback failed: {error}");
                return;
            }
            match mapped.slice(..).get_mapped_range() {
                Ok(bytes) => report(bytemuck::cast_slice(&bytes)),
                Err(error) => eprintln!("[SurfelStats] Readback range failed: {error}"),
            }
            mapped.unmap();
        });
        true
    }
}

fn report(groups: &[GroupStats]) {
    let mut visible = 0u64;
    let mut reused = 0u64;
    let mut near = 0u64;
    let mut shared = 0u64;
    let mut fresh_groups = 0u64;
    let mut shared_groups = 0u64;
    let mut candidates = 0u64;
    let mut base_candidates = 0u64;
    let mut shared_candidates = 0u64;
    let mut contributors = 0u64;
    let mut history_valid = 0u64;
    let mut history_blended = 0u64;
    for group in groups {
        let [v, r, n, s] = group.receivers.map(u64::from);
        let [all, base, lds, flags] = group.candidates.map(u64::from);
        let [valid, blended, contributing, _] = group.temporal.map(u64::from);
        visible += v;
        reused += r;
        near += n;
        shared += s;
        candidates += all;
        base_candidates += base;
        shared_candidates += lds;
        fresh_groups += flags & 1;
        shared_groups += (flags >> 1) & 1;
        history_valid += valid;
        history_blended += blended;
        contributors += contributing;
    }
    let fresh = visible - reused;
    let fraction = |count: u64, total: u64| count as f64 / total.max(1) as f64;
    eprintln!(
        "[SurfelStats] frames={FRAMES} visible={visible} fresh={fresh} near={near} history_only={reused} ({:.1}%) shared_receivers={shared} ({:.1}% of fresh) fresh_groups={fresh_groups} shared_groups={shared_groups} ({:.1}%)",
        100.0 * fraction(reused, visible),
        100.0 * fraction(shared, fresh),
        100.0 * fraction(shared_groups, fresh_groups),
    );
    eprintln!(
        "[SurfelStats] fresh_with_valid_history={history_valid} blended={history_blended} ({:.1}% of fresh)",
        100.0 * fraction(history_blended, fresh),
    );
    eprintln!(
        "[SurfelStats] candidates={candidates} positive_weight={contributors} ({:.1}%) base={base_candidates} shared={shared_candidates} ({:.1}% of all, {:.1}% of base) per_fresh_receiver={:.1}",
        100.0 * fraction(contributors, candidates),
        100.0 * fraction(shared_candidates, candidates),
        100.0 * fraction(shared_candidates, base_candidates),
        fraction(candidates, fresh),
    );
}
