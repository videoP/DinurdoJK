//! Small native adapter compiled by serve.py with the renderer's HMM modules.

use std::io::{self, Read, Write};

// serve.py inserts absolute paths here so rustc can load the shared modules.
mod scene {
    pub(crate) mod hmm {
        // SHARED_MODULES

        use glam::Vec3;
        use std::sync::Arc;

        const FNV_OFFSET: u64 = 14_695_981_039_346_656_037;
        fn hash_word(hash: u64, word: u32) -> u64 {
            word.to_le_bytes().into_iter().fold(hash, |hash, byte| {
                (hash ^ u64::from(byte)).wrapping_mul(1_099_511_628_211)
            })
        }

        mod cache {
            use super::source::SourceMesh;

            // Preview batches always expand through the clipper, so they do
            // not need the runtime's disk cache or per-instance slopes.
            pub(crate) struct SourceEntry {
                pub id: u64,
                pub geometry: SourceMesh,
                pub slopes: Vec<[f32; 2]>,
            }
        }

        #[repr(C)]
        #[derive(Clone, Copy, bytemuck::Zeroable, bytemuck::Pod)]
        struct GpuVertex {
            position: [f32; 3],
            uv: [f32; 2],
            lightmap_uv: [f32; 2],
        }

        #[derive(Clone, Copy)]
        struct FadeRecord {
            base: [f32; 3],
        }

        struct HmmMesh {
            vertices: Vec<GpuVertex>,
            records: Vec<FadeRecord>,
            indices: Vec<u32>,
        }

        fn bilateral(samples: &[u8], width: u32, height: u32, radius: i32, sigma: f32) -> Vec<u8> {
            let spatial_sigma = radius as f32 * 0.6;
            let spatial = (-radius..=radius)
                .flat_map(|dy| {
                    (-radius..=radius).map(move |dx| {
                        let weight =
                            (-(dx * dx + dy * dy) as f32 / (2.0 * spatial_sigma.powi(2))).exp();
                        (dx, dy, weight)
                    })
                })
                .collect::<Vec<_>>();
            let range: [f32; 256] =
                std::array::from_fn(|delta| (-(delta as f32 / sigma).powi(2) * 0.5).exp());
            let (width, height) = (width as i32, height as i32);
            let at =
                |x, y| samples[(source::wrap(y, height) * width + source::wrap(x, width)) as usize];
            samples
                .iter()
                .enumerate()
                .map(|(index, &center)| {
                    let (x, y) = (index as i32 % width, index as i32 / width);
                    let (mut sum, mut weight) = (0.0, 0.0);
                    for &(dx, dy, spatial_weight) in &spatial {
                        let sample = at(x + dx, y + dy);
                        let w = spatial_weight * range[usize::from(center.abs_diff(sample))];
                        sum += f32::from(sample) * w;
                        weight += w;
                    }
                    (sum / weight).round() as u8
                })
                .collect()
        }

        const UNITS_PER_TILE: f32 = 128.0;
        const PARALLAX_SCALE: f32 = 0.06;

        fn project_tile(
            mut geometry: source::SourceMesh,
            repeats: u32,
            tile: [f32; 2],
            relief_scale: f32,
        ) -> Result<HmmMesh, &'static str> {
            geometry.build_uv_index();
            let extent = repeats as f32;
            let corner = |u, v| project::Corner {
                pos: Vec3::new(
                    (u - extent * 0.5) * tile[0],
                    0.0,
                    (v - extent * 0.5) * tile[1],
                ),
                normal: Vec3::Y,
                uv: [u, v],
            };
            let [a, b, c, d] = [
                corner(0.0, 0.0),
                corner(0.0, extent),
                corner(extent, extent),
                corner(extent, 0.0),
            ];
            let batch = project::HmmBatch {
                triangles: vec![[a, b, c], [a, c, d]],
                source: Arc::new(cache::SourceEntry {
                    id: 1,
                    geometry,
                    slopes: Vec::new(),
                }),
                scale: relief_scale,
                bias: -relief_scale * 0.5,
                instanceable: false,
                edges: vec![0; 2],
            };
            let mesh = project::triangulate(&batch, 0.0)?;
            let mut result = HmmMesh {
                vertices: Vec::with_capacity(mesh.vertices.len()),
                records: Vec::with_capacity(mesh.vertices.len()),
                indices: mesh.indices,
            };
            for vertex in mesh.vertices {
                result.vertices.push(GpuVertex {
                    position: (vertex.base + vertex.displacement).to_array(),
                    uv: vertex.uv,
                    lightmap_uv: vertex.uv.map(|value| value / extent),
                });
                result.records.push(FadeRecord {
                    base: vertex.base.to_array(),
                });
            }
            Ok(result)
        }

        pub(crate) fn run(
            args: &[String],
            bytes: &[u8],
            mut output: impl std::io::Write,
        ) -> Result<(), Box<dyn std::error::Error>> {
            if let [op, method, format, shader] = args {
                if op == "map" {
                    return maps::generate(bytes, method, format, shader, output);
                }
            }
            if let [op, channel, limit] = args {
                if op == "field" {
                    return maps::prepare(bytes, channel, limit.parse()?, output);
                }
            }
            let [
                algorithm,
                channel,
                tolerance,
                budget,
                max_size,
                repeats,
                radius,
                sigma,
                format,
            ] = args
            else {
                return Err("expected nine meshing settings".into());
            };
            let (tolerance, budget, max_size, repeats, radius, sigma) = (
                tolerance.parse::<f32>()?,
                budget.parse::<i32>()?,
                max_size.parse::<u32>()?,
                repeats.parse::<u32>()?,
                radius.parse::<i32>()?,
                sigma.parse::<f32>()?,
            );
            if !(0.0..=1.0).contains(&tolerance)
                || !(2..=32768).contains(&budget)
                || !(16..=1024).contains(&max_size)
                || !(1..=3).contains(&repeats)
                || !(0..=8).contains(&radius)
                || !(1.0..=255.0).contains(&sigma)
            {
                return Err("meshing setting out of range".into());
            }
            let timer = std::time::Instant::now();
            let (mut samples, width, height) = if format == "field" {
                let (width, height, samples) = maps::unpack(bytes, 8, 1, 1024)?;
                (samples.to_vec(), width, height)
            } else {
                let image = maps::decode(bytes, format)?;
                let (width, height) = image.dimensions();
                let samples = match channel.as_str() {
                    "rend2" => generated_height::generated_height_samples(image.as_raw()),
                    "red" => image.pixels().map(|pixel| pixel[0]).collect(),
                    "alpha" => image.pixels().map(|pixel| pixel[3]).collect(),
                    _ => return Err("unknown height channel".into()),
                };
                source::prepare_heightmap(samples, width, height, max_size)
            };
            if width < 2 || height < 2 {
                return Err(
                    "the prepared heightmap needs at least two samples on each axis".into(),
                );
            }
            if radius != 0 {
                samples = bilateral(&samples, width, height, radius, sigma);
            }
            let field = source::Heightfield::from_samples(&samples, width as i32, height as i32);
            let algorithm = algorithm::HmmAlgorithm::parse(algorithm).ok_or("unknown algorithm")?;
            let (stop, geometry) =
                source::generate_for_algorithm(&field, algorithm, tolerance, budget);
            if geometry.indices.is_empty() {
                return Err("the mesher could not build a periodic tile".into());
            }
            let (source_triangles, residual) =
                (geometry.indices.len() / 3, geometry.remaining_error);
            let extent = width.max(height) as f32;
            let tile = [width, height].map(|size| size as f32 / extent * UNITS_PER_TILE);
            let relief_scale = PARALLAX_SCALE * (tile[0] + tile[1]) * 0.5;
            let mut mesh = project_tile(geometry, repeats, tile, relief_scale)?;
            let projected_triangles = mesh.indices.len() / 3;
            if algorithm == algorithm::HmmAlgorithm::Simplify {
                let tolerance = (tolerance * relief_scale).min(0.35);
                if let Some(reduction) = simplify::Reduction::new(&mesh, tolerance) {
                    reduction.apply(&mut mesh);
                }
            }
            let elapsed_us = timer.elapsed().as_micros().min(u128::from(u32::MAX)) as u32;
            for word in [
                0x314d4d48,
                width,
                height,
                source_triangles as u32,
                projected_triangles as u32,
                mesh.vertices.len() as u32,
                mesh.indices.len() as u32,
                stop as u32,
                elapsed_us,
                residual.to_bits(),
            ] {
                output.write_all(&word.to_le_bytes())?;
            }
            output.write_all(&samples)?;
            // Four-byte alignment for the browser's typed geometry arrays.
            output.write_all(&[0; 3][..samples.len().wrapping_neg() & 3])?;
            for v in mesh.vertices {
                for value in v
                    .position
                    .into_iter()
                    .map(|component| component / UNITS_PER_TILE)
                    .chain(v.uv)
                {
                    output.write_all(&value.to_le_bytes())?;
                }
            }
            for index in mesh.indices {
                output.write_all(&index.to_le_bytes())?;
            }
            Ok(())
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    let mut bytes = Vec::new();
    io::stdin().read_to_end(&mut bytes)?;
    let mut output = io::BufWriter::new(io::stdout().lock());
    scene::hmm::run(&args, &bytes, &mut output)?;
    output.flush()?;
    Ok(())
}
