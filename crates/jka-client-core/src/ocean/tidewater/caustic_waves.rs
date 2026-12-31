//! The two short-wave cascades of Tidewater's FFT ocean, for the caustics of the waters that run
//! without it (renderer/lighting/water_caustics.rs). The kernels, the spectrum and the tiles are
//! Tidewater's; the sea is its default one, with the weather's wind.

use super::*;

const LAYERS: u32 = 2;
const TEXELS: u64 = 256 * 256 * LAYERS as u64;

/// Layers of `CausticWaves::derivatives`.
pub const BROAD_LAYER: u32 = 0;
pub const FINE_LAYER: u32 = 1;

/// The CPU side: the spectrum's parameters and clock.
#[derive(Clone)]
pub struct CausticSea {
    fft: spectrum::OceanFft,
    wind: Option<(f32, f32)>,
}

impl CausticSea {
    pub fn new() -> Self {
        Self { fft: spectrum::OceanFft::new(Default::default()), wind: None }
    }

    /// `wind` in map units and renderer degrees. The spectrum is only built again for another wind.
    fn set_wind(&mut self, wind: super::super::AtmosphericWind) {
        // As TidewaterSettings::resolved.
        let speed = (wind.speed / OCEAN_UNITS_PER_METER).clamp(0.5, 30.0);
        let direction = wind.direction.rem_euclid(360.0);
        if self.wind == Some((speed, direction)) { return; }
        self.wind = Some((speed, direction));
        let (local, swell) = (spectrum::WaveSystem::local_default(), spectrum::WaveSystem::swell_default());
        self.fft.local.wind_speed = f64::from(speed);
        self.fft.local.wind_direction = f64::from(direction);
        self.fft.swell.wind_direction = f64::from(direction) + swell.wind_direction - local.wind_direction;
        self.fft.update_spectrum_uniforms();
        // The last two cascades alone, as layers 0 and 1.
        let params = &mut self.fft.params;
        for layer in 0..LAYERS as usize {
            let cascade = spectrum::CASCADES - LAYERS as usize + layer;
            params.sizes[layer] = params.sizes[cascade];
            params.cuts[layer] = params.cuts[cascade];
        }
    }
}

pub struct CausticWaves {
    init: [(Kernel, wgpu::BindGroup); 3],
    transform: [(Kernel, wgpu::BindGroup); 2],
    group0: wgpu::BindGroup,
    ocean: wgpu::Buffer,
    /// Slopes and stretch per layer, two mip levels.
    pub derivatives: wgpu::TextureView,
    /// Per layer: level 0, and level 1, which the caller fills from it after `encode`.
    pub levels: [[wgpu::TextureView; 2]; LAYERS as usize],
}

impl CausticWaves {
    pub fn new(device: &wgpu::Device) -> Result<Self, String> {
        use wgpu::BufferUsages as U;
        let layout0 = group0_layout(device);
        let k = |label, source, table, workgroup| kernel(device, &layout0, label, source, table, workgroup);
        let init = k("Water caustics init spectrum", source!("OceanFFT__Init_Spectrum"), INIT, (16, 16, 1))?;
        let conjugate = k("Water caustics conjugate", source!("OceanFFT__Conjugate"), CONJUGATE, (16, 16, 1))?;
        let copy_h0 = k("Water caustics copy h0", source!("OceanFFT__Copy_H0"), COPY_H0, (16, 16, 1))?;
        let rows = k("Water caustics FFT rows", source!("OceanFFT__FFT_Rows"), ROWS, (128, 1, 1))?;
        let columns = k("Water caustics FFT columns", source!("OceanFFT__FFT_Columns"), COLUMNS, (128, 1, 1))?;

        let storage = |label, bytes_per_texel: u64| device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label), size: TEXELS * bytes_per_texel, usage: U::STORAGE, mapped_at_creation: false,
        });
        let h0 = storage("Water caustics h0", 16);
        let wave = storage("Water caustics wave data", 16);
        let tmp = storage("Water caustics FFT tmp", 32);
        // Outputs of the column kernel nothing reads here.
        let foam = storage("Water caustics FFT foam", 4);
        let mip_source = storage("Water caustics mip source", 32);
        let displacement = mip_texture(device, "Water caustics displacement", 256, LAYERS, 1, false);
        let ocean = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Water caustics ocean params"), size: spectrum::OCEAN_PARAMS_BYTES as u64,
            usage: U::UNIFORM | U::COPY_DST, mapped_at_creation: false,
        });
        // The kernels read only its dt, for the foam.
        let frame = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Water caustics frame"), contents: bytemuck::bytes_of(&Frame::defaults()), usage: U::UNIFORM,
        });
        let group0 = group0(device, &layout0, &frame, &samplers(device), &shorebreak::Field::new(device, 1), 0);

        let derivatives = mip_texture(device, "Water caustics derivatives", 256, LAYERS, 2, true);
        let texture = derivatives.sampled.texture();
        let levels = std::array::from_fn(|layer| std::array::from_fn(|level| texture.create_view(&wgpu::TextureViewDescriptor {
            label: Some("Water caustics derivatives level"),
            dimension: Some(wgpu::TextureViewDimension::D2),
            base_array_layer: layer as u32, array_layer_count: Some(1),
            base_mip_level: level as u32, mip_level_count: Some(1),
            ..Default::default()
        })));

        fn b(buffer: &wgpu::Buffer) -> wgpu::BindingResource<'_> { buffer.as_entire_binding() }
        let bound = |kernel: Kernel, resources: &[wgpu::BindingResource<'_>]| {
            let bind = group(device, "Water caustics waves", &kernel.layout, resources);
            (kernel, bind)
        };
        Ok(Self {
            init: [
                bound(init, &[b(&ocean), b(&h0), b(&wave)]),
                bound(conjugate, &[b(&h0), b(&tmp)]),
                bound(copy_h0, &[b(&h0), b(&tmp), b(&foam)]),
            ],
            transform: [
                bound(rows, &[b(&ocean), b(&h0), b(&wave), b(&tmp)]),
                bound(columns, &[b(&ocean), b(&tmp), b(&foam), b(&mip_source),
                    wgpu::BindingResource::TextureView(&displacement.mips[0]),
                    wgpu::BindingResource::TextureView(&derivatives.mips[0])]),
            ],
            group0, ocean, derivatives: derivatives.sampled, levels,
        })
    }

    /// The waves `dt` seconds on, into level 0 of the derivatives. At most once per submission.
    pub fn encode(&self, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder, sea: &mut CausticSea,
        wind: super::super::AtmosphericWind, dt: f32) {
        sea.set_wind(wind);
        let frame = sea.fft.update(f64::from(dt));
        queue.write_buffer(&self.ocean, 0, &frame.params);
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("Water caustics waves"), timestamp_writes: None,
        });
        pass.set_bind_group(0, &self.group0, &[]);
        let mut run = |(kernel, bind): &(Kernel, wgpu::BindGroup), [x, y, z]: [u32; 3]| {
            pass.set_pipeline(&kernel.pipeline);
            pass.set_bind_group(1, bind, &[]);
            pass.dispatch_workgroups(x, y, z);
        };
        if frame.init.is_some() {
            for step in &self.init { run(step, [256 / 16, 256 / 16, LAYERS]); }
        }
        for step in &self.transform { run(step, [256, LAYERS, 1]); }
    }
}
