//! Logical texture sizes and allocator reservations, queried only on request.
use crate::renderer::Renderer;

/// Payload estimate from format, mip extents and samples. Driver alignment and
/// allocator slack are deliberately excluded; the allocator report covers those.
pub(in crate::renderer) fn texture_bytes(texture: &wgpu::Texture) -> u64 {
    let format = texture.format();
    let (block_width, block_height) = format.block_dimensions();
    let block_bytes = format.block_copy_size(None).unwrap_or(4) as u64;
    (0..texture.mip_level_count())
        .map(|mip| {
            let width = (texture.width() >> mip).max(1).div_ceil(block_width) as u64;
            let height = (texture.height() >> mip).max(1).div_ceil(block_height) as u64;
            let depth = if texture.dimension() == wgpu::TextureDimension::D3 {
                (texture.depth_or_array_layers() >> mip).max(1)
            } else {
                texture.depth_or_array_layers()
            };
            width
                * height
                * depth as u64
                * block_bytes
                * texture.sample_count() as u64
        })
        .sum()
}

impl Renderer {
    pub(in crate::renderer) fn print_memory_report(&self) {
        let mib = 1024.0 * 1024.0;
        if let Some(sky) = &self.realtime_sky_normals {
            let stream = self.world.as_ref().and_then(|w| w.sky_normal_buffer.as_ref()).map_or(0, |b| b.size());
            println!("MEMORY GPU realtime sky normals: target {:.2} MiB, static vertex stream {:.2} MiB",
                texture_bytes(&sky.texture) as f64 / mib, stream as f64 / mib);
        }
        if let Some(vram) = super::vram::query(&self.adapter.get_info()) {
            println!(
                "MEMORY GPU dedicated VRAM (DXGI, whole process incl. driver): {:.2} MiB used of {:.2} MiB OS budget ({:.0}%); GPU-visible system memory {:.2} MiB",
                vram.usage as f64 / mib, vram.budget as f64 / mib,
                vram.usage as f64 * 100.0 / vram.budget as f64,
                vram.shared_usage as f64 / mib,
            );
        }
        if let Some(report) = self.device.generate_allocator_report() {
            println!(
                "MEMORY GPU allocator: live {:.2} MiB, reserved {:.2} MiB, unused reservation {:.2} MiB; {} allocations, {} blocks",
                report.total_allocated_bytes as f64 / mib,
                report.total_reserved_bytes as f64 / mib,
                report.total_reserved_bytes.saturating_sub(report.total_allocated_bytes) as f64 / mib,
                report.allocations.len(), report.blocks.len(),
            );
            // Blocks describe ranges in the original allocation order. Do
            // this before sorting allocations by size. Empty capacity is
            // different from unused space stranded in a live block.
            let mut empty = (0usize, 0u64);
            let mut occupied = (0usize, 0u64);
            let mut sparse = (0usize, 0u64);
            let mut blocks = Vec::with_capacity(report.blocks.len());
            for block in &report.blocks {
                let allocations = &report.allocations[block.allocations.clone()];
                let used = allocations.iter().map(|a| a.size).sum::<u64>();
                let slack = block.size.saturating_sub(used);
                if allocations.is_empty() {
                    empty.0 += 1;
                    empty.1 += block.size;
                } else {
                    occupied.0 += 1;
                    occupied.1 += slack;
                    if used <= block.size / 4 {
                        sparse.0 += 1;
                        sparse.1 += slack;
                    }
                    blocks.push((slack, used, block.size, allocations));
                }
            }
            println!("MEMORY GPU blocks: {} empty ({:.2} MiB), {} occupied ({:.2} MiB slack), {} <=25% occupied ({:.2} MiB slack subset)",
                empty.0, empty.1 as f64 / mib, occupied.0, occupied.1 as f64 / mib,
                sparse.0, sparse.1 as f64 / mib);
            blocks.sort_unstable_by_key(|(slack, _, _, _)| std::cmp::Reverse(*slack));
            for (slack, used, capacity, allocations) in blocks.into_iter().take(8) {
                let mut largest = allocations.iter().collect::<Vec<_>>();
                largest.sort_unstable_by_key(|a| std::cmp::Reverse(a.size));
                let labels = largest.into_iter().take(3).map(|a| format!("{} ({:.1} MiB)", a.name, a.size as f64 / mib))
                    .collect::<Vec<_>>().join(", ");
                println!("MEMORY GPU block: {:.1}/{:.1} MiB live, {:.1} MiB slack, {} allocations; largest: {labels}",
                    used as f64 / mib, capacity as f64 / mib, slack as f64 / mib, allocations.len());
            }
            let mut allocations = report.allocations;
            allocations.sort_unstable_by_key(|allocation| std::cmp::Reverse(allocation.size));
            for allocation in allocations.iter().take(8) {
                println!(
                    "MEMORY GPU allocation: {:.2} MiB {}",
                    allocation.size as f64 / mib,
                    allocation.name
                );
            }
            // Per-label totals: repeated per-scene resources show up as count x size.
            let mut by_label = std::collections::HashMap::<&str, (u64, usize)>::new();
            for allocation in &allocations {
                let entry = by_label.entry(allocation.name.as_str()).or_default();
                entry.0 += allocation.size;
                entry.1 += 1;
            }
            let mut by_label: Vec<_> = by_label.into_iter().collect();
            by_label.sort_unstable_by_key(|(_, (bytes, _))| std::cmp::Reverse(*bytes));
            for (name, (bytes, count)) in by_label.iter().take(20) {
                println!("MEMORY GPU label total: {:.2} MiB in {count} x {name}", *bytes as f64 / mib);
            }
        } else {
            println!("MEMORY GPU allocator: report unavailable on this backend");
        }
        for (name, bytes) in self.targets.memory_categories() {
            println!(
                "MEMORY GPU targets {name}: {:.2} MiB logical payload",
                bytes as f64 / mib
            );
        }
        if let Some(blend) = &self.dynamic_model_renderer.legacy_blend {
            println!("MEMORY GPU legacy model blend: {:.2} MiB logical payload", blend.bytes() as f64 / mib);
        }
        if let Some(blend) = &self.world_encoded_blend {
            println!("MEMORY GPU legacy world blend: {:.2} MiB logical payload", blend.bytes() as f64 / mib);
        }
        let (pinned_count, pinned_bytes) = crate::renderer::image_cache::pinned_pixel_bytes(&self.image_cache);
        println!("MEMORY CPU GPU image cache: {pinned_count} pinned source buffers, {:.2} MiB (may overlap prepared map data)", pinned_bytes as f64 / mib);
        if !self.studio_scenes.is_empty() {
            let mut images = std::collections::HashSet::new();
            let mut unique = 0_u64;
            let mut aliases = 0_u64;
            let mut targets = 0_u64;
            let mut active = 0;
            for source in self.studio_scenes.values() {
                if source.size.width > 1 || source.size.height > 1 { active += 1; }
                targets += source.targets.memory_categories().iter().map(|(_, bytes)| bytes).sum::<u64>();
                targets += source.offscreen_output.as_ref().map_or(0, texture_bytes);
                if let Some(world) = source.world.as_ref() {
                    for image in world.textures.iter().chain(&world.lightmaps).chain(&world.deluxemaps) {
                        let bytes = texture_bytes(&image._texture);
                        if images.insert(image._texture.clone()) { unique += bytes; } else { aliases += bytes; }
                    }
                }
            }
            println!("MEMORY GPU Studio: {} retained scenes, {} active views; separate targets {:.2} MiB, unique world images {:.2} MiB, shared image aliases {:.2} MiB (counted once in unique images)",
                self.studio_scenes.len(), active, targets as f64 / mib, unique as f64 / mib, aliases as f64 / mib);
            // CPU data each retained scene's world keeps after upload.
            fn bytes<T>(items: &Vec<T>) -> usize { items.capacity() * std::mem::size_of::<T>() }
            let mut lightmaps = std::collections::HashSet::new();
            let mut indices = std::collections::HashSet::new();
            let mut totals = [0usize; 6];
            for world in self.studio_scenes.values().filter_map(|scene| scene.world.as_ref()) {
                totals[0] += bytes(&world.inspector_vertices.world) + bytes(&world.inspector_vertices.inline) + bytes(&world.inspector_textures)
                    + bytes(&world.inspector_lightmaps);
                totals[1] += bytes(&world.static_ao_gpu_vertices) + bytes(&world.static_ao_source_to_gpu);
                totals[2] += bytes(&world.coarse_batches) + bytes(&world.full_batches) + bytes(&world.auto4_batches)
                    + world.coarse_visible_batches_by_cluster.iter().chain(&world.full_visible_batches_by_cluster)
                        .map(bytes).sum::<usize>()
                    + world.auto4_plan_refs.iter().map(bytes).sum::<usize>();
                if indices.insert(std::sync::Arc::as_ptr(&world.remap_index_source) as usize) {
                    totals[3] += bytes(&world.remap_index_source);
                }
                if lightmaps.insert(std::sync::Arc::as_ptr(&world.lightmap_base_data) as usize) {
                    totals[4] += world.lightmap_base_data.iter().map(|image| image.pixel_storage_bytes()).sum::<usize>();
                }
                totals[5] += bytes(&world.raster_glass_static) + bytes(&world.legacy_dlight_surfaces)
                    + bytes(&world.legacy_dlight_triangle_surfaces);
            }
            println!("MEMORY CPU Studio scene worlds: inspector {:.2} MiB, static-AO vertex copies {:.2}, batches/PVS lists {:.2}, AUTO4 source indices {:.2}, base lightmaps {:.2}, glass/dlight surfaces {:.2}",
                totals[0] as f64 / mib, totals[1] as f64 / mib, totals[2] as f64 / mib, totals[3] as f64 / mib,
                totals[4] as f64 / mib, totals[5] as f64 / mib);
        }
        if let Some(world) = self.world.as_ref() {
            let pixels: usize = world
                .lightmap_base_data
                .iter()
                .map(|image| image.pixel_storage_bytes())
                .sum();
            println!(
                "MEMORY CPU renderer: base lightmaps {:.2} MiB ({} collection owners), retained indexed vertices {:.2} MiB",
                pixels as f64 / mib, std::sync::Arc::strong_count(&world.lightmap_base_data),
                (world.static_ao_gpu_vertices.capacity() * std::mem::size_of::<crate::scene::GpuVertex>()) as f64 / mib,
            );
            let images: u64 = world
                .textures
                .iter()
                .chain(world.lightmaps.iter())
                .chain(world.deluxemaps.iter())
                .map(|image| texture_bytes(&image._texture))
                .sum();
            println!("MEMORY GPU world: textures/lightmaps/deluxemaps {:.2} MiB logical payload, vertex/index buffers {:.2} MiB",
                images as f64 / mib, (world.vertex_buffer.size() + world.index_buffer.size()) as f64 / mib);
            // The older total above sums material slots and can overcount a
            // single shared texture hundreds of times. Attribute unique GPU
            // handles by union of their use bits, never by qpath alone.
            let mut unique = std::collections::HashMap::<wgpu::Texture, u8>::new();
            for (index, image) in world.textures.iter().enumerate() {
                let usage = world.remap_texture_usage.get(index).copied().unwrap_or(0) & 3;
                *unique.entry(image._texture.clone()).or_default() |= usage;
            }
            for image in &world.lightmaps { *unique.entry(image._texture.clone()).or_default() |= 8; }
            for image in &world.deluxemaps { *unique.entry(image._texture.clone()).or_default() |= 16; }
            let mut by_format = std::collections::HashMap::<wgpu::TextureFormat, (usize, u64)>::new();
            let mut by_use = std::collections::HashMap::<&str, (usize, u64)>::new();
            let mut by_size = [(0usize, 0u64); 5];
            let mut total = 0u64;
            for (texture, &usage) in &unique {
                let bytes = texture_bytes(texture);
                total += bytes;
                let category = match usage {
                    1 => "PBR companion only", 2 => "color", 3 => "mixed color/companion",
                    8 => "lightmap", 16 => "deluxemap", 0 => "unclassified", _ => "shared across uses",
                };
                for bucket in [by_format.entry(texture.format()).or_default(), by_use.entry(category).or_default()] {
                    bucket.0 += 1; bucket.1 += bytes;
                }
                let slot = match texture.width().max(texture.height()) {
                    0..=512 => 0, 513..=1024 => 1, 1025..=2048 => 2, 2049..=4096 => 3, _ => 4,
                };
                by_size[slot].0 += 1; by_size[slot].1 += bytes;
            }
            let slots = world.textures.len() + world.lightmaps.len() + world.deluxemaps.len();
            println!("MEMORY GPU unique world images: {} handles / {slots} slots; {:.2} MiB unique, {:.2} MiB logical aliases (not extra storage)",
                unique.len(), total as f64 / mib, images.saturating_sub(total) as f64 / mib);
            let mut by_format: Vec<_> = by_format.into_iter().collect();
            by_format.sort_unstable_by_key(|(_, (_, bytes))| std::cmp::Reverse(*bytes));
            for (format, (count, bytes)) in by_format {
                println!("MEMORY GPU image format: {format:?}: {count} unique, {:.2} MiB", bytes as f64 / mib);
            }
            let mut by_use: Vec<_> = by_use.into_iter().collect();
            by_use.sort_unstable_by_key(|(_, (_, bytes))| std::cmp::Reverse(*bytes));
            for (usage, (count, bytes)) in by_use {
                println!("MEMORY GPU image use: {usage}: {count} unique, {:.2} MiB", bytes as f64 / mib);
            }
            for (label, (count, bytes)) in ["<=512", "513..1024", "1025..2048", "2049..4096", ">4096"].into_iter().zip(by_size) {
                println!("MEMORY GPU image max dimension: {label}: {count} unique, {:.2} MiB", bytes as f64 / mib);
            }

        }
        println!("MEMORY GPU allocator figures include backend-managed heaps, not total process/VRAM usage. Logical payload estimates exclude padding and may include aliases; do not add them to allocator totals.");
    }
}
