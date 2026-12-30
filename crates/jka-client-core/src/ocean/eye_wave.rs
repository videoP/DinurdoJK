//! Height of the drawn ocean surface straight above/below the camera, solved on the GPU.
//!
//! The Ninja surface pushes its vertices sideways as well as up, so the height over one XZ comes from
//! inverting its own displacement: a one-thread compute pass per sea (`ninja_coast_capture.wgsl`,
//! `ninja_ocean_capture.wgsl`) writes it, and the CPU reads it a few frames later. That height is the
//! single source of truth for "is the eye under water" (tint, cull, lens). Lakes and Tidewater know
//! their height on the CPU and fill the same [`EyeWaveSample`].

/// Largest acceptable fixed-point residual, in JKA units. A solve that did not
/// converge (overturning crest) is dropped rather than trusted.
const MAX_RESIDUAL_UNITS: f32 = 8.0;
enum Readback {
    Idle,
    Copied,
    Mapping(std::sync::mpsc::Receiver<Result<(), wgpu::BufferAsyncError>>),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EyeWaveSample {
    pub slot: usize,
    /// Surface height over the eye above the pool plane, JKA units.
    pub height: f32,
    /// Where (render x, z, JKA units) and when (ocean seconds) the solve ran.
    pub eye_xz: [f32; 2],
    pub time: f32,
}

/// What a solve was for. `source` is the simulated field it read: a rebuilt field drops the sample.
#[derive(Clone)]
struct Request {
    slot: usize,
    source: wgpu::Buffer,
    eye_xz: [f32; 2],
    time: f32,
}

pub struct EyeWaveProbe {
    /// Two vec4: `[1]` is (height m, residual m, valid, 0), written by the surface's eye pass.
    result: wgpu::Buffer,
    readback: wgpu::Buffer,
    state: Readback,
    in_flight: Option<Request>,
    latest: Option<(EyeWaveSample, wgpu::Buffer)>,
}

impl EyeWaveProbe {
    pub fn new(device: &wgpu::Device) -> Self {
        let buffer = |label, usage| device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size: 32,
            usage,
            mapped_at_creation: false,
        });
        Self {
            result: buffer("Ocean eye wave probe result",
                wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::COPY_DST),
            readback: buffer("Ocean eye wave probe readback",
                wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST),
            state: Readback::Idle,
            in_flight: None,
            latest: None,
        }
    }

    /// Forgets the last sample (camera left the pool or the mode no longer needs it).
    pub fn clear(&mut self) {
        self.latest = None;
        self.in_flight = None;
    }

    pub fn latest(&self, slot: usize, source: &wgpu::Buffer) -> Option<EyeWaveSample> {
        let (sample, from) = self.latest.as_ref()?;
        (sample.slot == slot && from == source).then_some(*sample)
    }

    fn collect(&mut self, current: &wgpu::Buffer) {
        if matches!(self.state, Readback::Copied) {
            let (send, receive) = std::sync::mpsc::channel();
            self.readback.slice(..).map_async(wgpu::MapMode::Read, move |result| {
                let _ = send.send(result);
            });
            self.state = Readback::Mapping(receive);
        }
        let Readback::Mapping(receive) = &self.state else { return };
        let Ok(status) = receive.try_recv() else { return };
        let request = self.in_flight.take().filter(|request| request.source == *current);
        if status.is_ok() {
            if let (Some(request), Ok(view)) = (request, self.readback.slice(16..32).get_mapped_range()) {
                let value = |i: usize| f32::from_le_bytes(view[i * 4..i * 4 + 4].try_into().unwrap());
                let units = super::OCEAN_UNITS_PER_METER;
                let (height, residual, valid) = (value(0) * units, value(1) * units, value(2));
                // A failed solve keeps the previous sample (held, not zeroed to the flat plane).
                if valid > 0.5 && height.is_finite() && residual.is_finite() && residual <= MAX_RESIDUAL_UNITS {
                    let Request { slot, source, eye_xz, time } = request;
                    self.latest = Some((EyeWaveSample { slot, height, eye_xz, time }, source));
                }
            }
            self.readback.unmap();
        }
        self.state = Readback::Idle;
    }

    /// Collects a finished readback, lets `solve` write this frame's height into the result buffer and,
    /// when no copy is outstanding, queues the next readback. No CPU wait anywhere.
    pub fn encode(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        slot: usize,
        source: &wgpu::Buffer,
        eye_xz: [f32; 2],
        time: f32,
        solve: impl FnOnce(&mut wgpu::CommandEncoder, &wgpu::Buffer) -> bool,
    ) {
        self.collect(source);
        if !matches!(self.state, Readback::Idle) {
            return;
        }
        if !solve(encoder, &self.result) {
            self.clear();
            return;
        }
        encoder.copy_buffer_to_buffer(&self.result, 0, &self.readback, 0, 32);
        self.in_flight = Some(Request { slot, source: source.clone(), eye_xz, time });
        self.state = Readback::Copied;
    }
}
