//! Bind group layouts of the GI compute programs.
//!
//! These passes ask a pipeline for its layout and bind exactly what the entry names in its source, so a row
//! lists all of that, including resources the compiler drops as unused. Edit the row when an entry gains or
//! loses a resource; a mistake is a validation error when the pipeline or its bind group is created.
use blue_water_gpu::shader_host::entry;
use wgpu::{BindGroupLayoutEntry, BindingType, TextureFormat, TextureViewDimension};

pub(super) struct Layout {
    pub groups: Vec<Vec<BindGroupLayoutEntry>>,
    pub workgroup: (u32, u32, u32),
}

/// `gi_format` is the storage format of the rows' `GI` images.
pub(super) fn find(program: &str, name: &str, gi_format: TextureFormat) -> Option<Layout> {
    let &(.., workgroup, resources) = TABLE.iter().find(|row| row.0 == program && row.1 == name)?;
    let mut groups: Vec<Vec<BindGroupLayoutEntry>> = Vec::new();
    for resource in resources.split("; ") {
        let (slot, kind) = resource.split_once(' ')?;
        let (group, binding) = slot.split_once('.')?;
        let group: usize = group.parse().ok()?;
        if groups.len() <= group {
            groups.resize_with(group + 1, Vec::new);
        }
        groups[group].push(parse(binding.parse().ok()?, kind, gi_format)?);
    }
    Some(Layout { groups, workgroup })
}

fn parse(binding: u32, kind: &str, gi_format: TextureFormat) -> Option<BindGroupLayoutEntry> {
    let mut words = kind.split(' ');
    let resource = words.next()?;
    Some(match resource {
        "uniform" => entry::uniform(binding),
        "read" => entry::read(binding),
        "write" => entry::write(binding),
        "accel" => entry::acceleration_structure(binding),
        "sampler" => entry::sampler(binding),
        "sampled" => entry::sampled(binding, view(words.next()?)?),
        "loaded" => entry::loaded(binding, view(words.next()?)?),
        "uint" => {
            let mut item = entry::loaded(binding, view(words.next()?)?);
            if let BindingType::Texture { sample_type, .. } = &mut item.ty {
                *sample_type = wgpu::TextureSampleType::Uint;
            }
            item
        }
        // `modify` is a storage image the entry also reads.
        "output" | "modify" => {
            let format = match words.next()? {
                "GI" => gi_format,
                "Rg16Float" => TextureFormat::Rg16Float,
                "Rgba16Float" => TextureFormat::Rgba16Float,
                "Rgba32Float" => TextureFormat::Rgba32Float,
                _ => return None,
            };
            let mut item = entry::output(binding, format, view(words.next()?)?);
            if let (BindingType::StorageTexture { access, .. }, "modify") = (&mut item.ty, resource) {
                *access = wgpu::StorageTextureAccess::ReadWrite;
            }
            item
        }
        _ => return None,
    })
}

fn view(name: &str) -> Option<TextureViewDimension> {
    Some(match name {
        "D2" => TextureViewDimension::D2,
        "D2Array" => TextureViewDimension::D2Array,
        "D3" => TextureViewDimension::D3,
        _ => return None,
    })
}

/// (program, entry, workgroup size, "group.binding kind"...).
const TABLE: &[(&str, &str, (u32, u32, u32), &str)] = &[
    ("surfel_atlas_buffer", "atlas_reconstruct", (64, 1, 1), "0.0 uniform; 0.1 write; 0.3 write; 0.4 write; 0.6 write; 0.9 write; 0.19 read; 0.20 uniform; 0.21 output Rgba16Float D2Array"),
    ("surfel_atlas_buffer", "atlas_clear", (8, 8, 1), "0.21 output Rgba16Float D2Array"),
    ("surfel_atlas_texture", "atlas_reconstruct", (64, 1, 1), "0.0 uniform; 0.1 write; 0.3 write; 0.4 write; 0.6 write; 0.9 sampled D2; 0.11 sampler; 0.19 read; 0.20 uniform; 0.21 output Rgba16Float D2Array"),
    ("surfel_atlas_texture", "atlas_clear", (8, 8, 1), "0.21 output Rgba16Float D2Array"),
    ("surfel_core_buffer", "count_grid", (32, 1, 1), "0.0 uniform; 0.1 write; 0.2 write; 0.3 write; 0.5 write"),
    ("surfel_core_buffer", "grid_offsets", (256, 1, 1), "0.3 write; 0.5 write"),
    ("surfel_core_buffer", "bin_grid", (32, 1, 1), "0.0 uniform; 0.1 write; 0.2 write; 0.3 write; 0.4 write; 0.5 write"),
    ("surfel_core_buffer", "schedule_rays", (32, 1, 1), "0.0 uniform; 0.1 write; 0.2 write; 0.5 write; 0.6 write; 0.7 write"),
    ("surfel_core_buffer", "prepare_trace_args", (1, 1, 1), "0.0 uniform; 0.5 write; 0.14 write"),
    ("surfel_core_buffer", "snapshot_radiance", (64, 1, 1), "0.0 uniform; 0.1 write; 0.2 write; 0.5 write; 0.10 write"),
    ("surfel_core_buffer", "integrate", (4, 4, 1), "0.0 uniform; 0.1 write; 0.2 write; 0.3 write; 0.4 write; 0.5 write; 0.6 write; 0.7 write; 0.8 write; 0.9 write; 0.10 write"),
    ("surfel_core_buffer", "prepare_pool", (1, 1, 1), "0.5 write; 0.16 write"),
    ("surfel_core_buffer", "update_pool", (64, 1, 1), "0.0 uniform; 0.1 write; 0.2 write; 0.5 write; 0.6 write; 0.15 write; 0.16 write"),
    ("surfel_core_texture", "count_grid", (32, 1, 1), "0.0 uniform; 0.1 write; 0.2 write; 0.3 write; 0.5 write"),
    ("surfel_core_texture", "grid_offsets", (256, 1, 1), "0.3 write; 0.5 write"),
    ("surfel_core_texture", "bin_grid", (32, 1, 1), "0.0 uniform; 0.1 write; 0.2 write; 0.3 write; 0.4 write; 0.5 write"),
    ("surfel_core_texture", "schedule_rays", (32, 1, 1), "0.0 uniform; 0.1 write; 0.2 write; 0.5 write; 0.6 write; 0.7 write"),
    ("surfel_core_texture", "prepare_trace_args", (1, 1, 1), "0.0 uniform; 0.5 write; 0.14 write"),
    ("surfel_core_texture", "snapshot_radiance", (64, 1, 1), "0.0 uniform; 0.1 write; 0.2 write; 0.5 write; 0.10 write"),
    ("surfel_core_texture", "integrate", (4, 4, 1), "0.0 uniform; 0.1 write; 0.2 write; 0.3 write; 0.4 write; 0.5 write; 0.6 write; 0.7 write; 0.8 write; 0.10 write; 0.31 modify Rg16Float D2"),
    ("surfel_core_texture", "prepare_pool", (1, 1, 1), "0.5 write; 0.16 write"),
    ("surfel_core_texture", "update_pool", (64, 1, 1), "0.0 uniform; 0.1 write; 0.2 write; 0.5 write; 0.6 write; 0.15 write; 0.16 write"),
    ("surfel_entity_buffer", "entity_probe_trace", (32, 1, 1), "0.0 uniform; 0.3 accel; 0.4 read; 0.5 read; 0.6 read; 0.7 read; 0.8 read; 0.9 read; 0.10 read; 0.11 read; 0.12 loaded D2; 0.13 read; 1.0 uniform; 1.1 write; 1.3 write; 1.4 write; 1.6 write; 1.9 write; 1.23 read; 1.24 read; 1.25 uniform; 1.26 write; 1.27 output Rgba16Float D3"),
    ("surfel_entity_buffer", "entity_probe_clear", (4, 4, 4), "1.27 output Rgba16Float D3"),
    ("surfel_entity_texture", "entity_probe_trace", (32, 1, 1), "0.0 uniform; 0.3 accel; 0.4 read; 0.5 read; 0.6 read; 0.7 read; 0.8 read; 0.9 read; 0.10 read; 0.11 read; 0.12 loaded D2; 0.13 read; 1.0 uniform; 1.1 write; 1.3 write; 1.4 write; 1.6 write; 1.9 sampled D2; 1.11 sampler; 1.23 read; 1.24 read; 1.25 uniform; 1.26 write; 1.27 output Rgba16Float D3"),
    ("surfel_entity_texture", "entity_probe_clear", (4, 4, 4), "1.27 output Rgba16Float D3"),
    ("surfel_live_buffer", "trace_surfel_rays", (32, 1, 1), "0.0 uniform; 0.3 accel; 0.4 read; 0.5 read; 0.6 read; 0.7 read; 0.8 read; 0.9 read; 0.10 read; 0.11 read; 0.12 loaded D2; 0.13 read; 1.0 uniform; 1.1 write; 1.3 write; 1.4 write; 1.5 write; 1.6 write; 1.7 write; 1.9 write"),
    ("surfel_live_buffer", "spawn_surfels", (8, 8, 1), "0.0 uniform; 0.3 accel; 0.4 read; 0.5 read; 0.6 read; 0.7 read; 0.8 read; 0.9 read; 0.10 read; 0.11 read; 1.0 uniform; 1.1 write; 1.3 write; 1.6 write; 1.9 write; 1.12 read; 1.13 write; 1.15 write; 1.16 write; 1.17 write"),
    ("surfel_live_buffer", "spawn_atlas_surfels", (8, 8, 1), "0.0 uniform; 0.3 accel; 0.4 read; 0.5 read; 0.6 read; 0.7 read; 0.8 read; 0.9 read; 0.10 read; 0.11 read; 1.0 uniform; 1.1 write; 1.3 write; 1.4 write; 1.6 write; 1.9 write; 1.15 write; 1.16 write; 1.17 write; 1.19 uniform; 1.20 loaded D2; 1.21 loaded D2; 1.22 write"),
    ("surfel_live_texture", "trace_surfel_rays", (32, 1, 1), "0.0 uniform; 0.3 accel; 0.4 read; 0.5 read; 0.6 read; 0.7 read; 0.8 read; 0.9 read; 0.10 read; 0.11 read; 0.12 loaded D2; 0.13 read; 1.0 uniform; 1.1 write; 1.3 write; 1.4 write; 1.5 write; 1.6 write; 1.7 write; 1.9 sampled D2; 1.11 sampler"),
    ("surfel_live_texture", "spawn_surfels", (8, 8, 1), "0.0 uniform; 0.3 accel; 0.4 read; 0.5 read; 0.6 read; 0.7 read; 0.8 read; 0.9 read; 0.10 read; 0.11 read; 1.0 uniform; 1.1 write; 1.3 write; 1.6 write; 1.12 read; 1.13 write; 1.15 write; 1.16 write; 1.17 write; 1.31 modify Rg16Float D2"),
    ("surfel_live_texture", "spawn_atlas_surfels", (8, 8, 1), "0.0 uniform; 0.3 accel; 0.4 read; 0.5 read; 0.6 read; 0.7 read; 0.8 read; 0.9 read; 0.10 read; 0.11 read; 1.0 uniform; 1.1 write; 1.3 write; 1.4 write; 1.6 write; 1.15 write; 1.16 write; 1.17 write; 1.19 uniform; 1.20 loaded D2; 1.21 loaded D2; 1.22 write; 1.31 modify Rg16Float D2"),
    ("surfel_material_buffer", "atlas_reconstruct", (64, 1, 1), "0.0 uniform; 0.1 write; 0.3 write; 0.4 write; 0.6 write; 0.9 write; 0.19 read; 0.20 uniform; 0.21 output Rgba16Float D3"),
    ("surfel_material_buffer", "atlas_clear", (8, 8, 1), "0.21 output Rgba16Float D3"),
    ("surfel_material_texture", "atlas_reconstruct", (64, 1, 1), "0.0 uniform; 0.1 write; 0.3 write; 0.4 write; 0.6 write; 0.9 sampled D2; 0.11 sampler; 0.19 read; 0.20 uniform; 0.21 output Rgba16Float D3"),
    ("surfel_material_texture", "atlas_clear", (8, 8, 1), "0.21 output Rgba16Float D3"),
    ("surfel_probes_buffer", "probe_gather", (64, 1, 1), "0.0 uniform; 0.1 write; 0.3 write; 0.4 write; 0.6 write; 0.9 write; 0.22 read; 0.23 uniform; 0.24 output Rgba16Float D3"),
    ("surfel_probes_texture", "probe_gather", (64, 1, 1), "0.0 uniform; 0.1 write; 0.3 write; 0.4 write; 0.6 write; 0.9 sampled D2; 0.11 sampler; 0.22 read; 0.23 uniform; 0.24 output Rgba16Float D3"),
    ("surfel_screen_buffer", "gather_receivers", (16, 16, 1), "0.0 uniform; 0.1 write; 0.3 write; 0.4 write; 0.6 write; 0.9 write; 0.12 read; 0.13 write; 0.19 sampled D2; 0.20 output GI D2; 0.21 write; 0.22 uniform; 0.26 write; 0.27 sampler"),
    ("surfel_screen_buffer", "inspect_coverage", (16, 16, 1), "0.0 uniform; 0.1 write; 0.3 write; 0.4 write; 0.6 write; 0.9 write; 0.12 read; 0.13 write; 0.19 sampled D2; 0.20 output GI D2; 0.21 write; 0.22 uniform; 0.26 write; 0.27 sampler; 0.30 write"),
    ("surfel_screen_buffer", "denoise", (8, 8, 1), "0.0 uniform; 0.23 loaded D2; 0.24 output GI D2; 0.25 uniform; 0.26 write"),
    ("surfel_screen_buffer", "resolve_irradiance", (8, 8, 1), "0.0 uniform; 0.1 write; 0.3 write; 0.4 write; 0.6 write; 0.9 write; 0.12 read; 0.18 write; 0.21 write; 0.22 uniform; 0.23 loaded D2"),
    ("surfel_screen_buffer", "resolve_forward", (8, 8, 1), "0.0 uniform; 0.1 write; 0.3 write; 0.4 write; 0.6 write; 0.9 write; 0.12 read; 0.21 write; 0.22 uniform; 0.23 loaded D2; 0.28 output Rgba16Float D3; 0.29 output Rgba16Float D3"),
    ("surfel_screen_texture", "gather_receivers", (16, 16, 1), "0.0 uniform; 0.1 write; 0.3 write; 0.4 write; 0.6 write; 0.9 sampled D2; 0.11 sampler; 0.12 read; 0.13 write; 0.19 sampled D2; 0.20 output GI D2; 0.21 write; 0.22 uniform; 0.26 write; 0.27 sampler"),
    ("surfel_screen_texture", "inspect_coverage", (16, 16, 1), "0.0 uniform; 0.1 write; 0.3 write; 0.4 write; 0.6 write; 0.9 sampled D2; 0.11 sampler; 0.12 read; 0.13 write; 0.19 sampled D2; 0.20 output GI D2; 0.21 write; 0.22 uniform; 0.26 write; 0.27 sampler; 0.30 write"),
    ("surfel_screen_texture", "denoise", (8, 8, 1), "0.0 uniform; 0.23 loaded D2; 0.24 output GI D2; 0.25 uniform; 0.26 write"),
    ("surfel_screen_texture", "resolve_irradiance", (8, 8, 1), "0.0 uniform; 0.1 write; 0.3 write; 0.4 write; 0.6 write; 0.9 sampled D2; 0.11 sampler; 0.12 read; 0.18 write; 0.21 write; 0.22 uniform; 0.23 loaded D2"),
    ("surfel_screen_texture", "resolve_forward", (8, 8, 1), "0.0 uniform; 0.1 write; 0.3 write; 0.4 write; 0.6 write; 0.9 sampled D2; 0.11 sampler; 0.12 read; 0.21 write; 0.22 uniform; 0.23 loaded D2; 0.28 output Rgba16Float D3; 0.29 output Rgba16Float D3"),
    ("rc_trace", "bake_trace_packed", (64, 1, 1), "0.0 uniform; 0.3 accel; 0.4 read; 0.5 read; 0.6 read; 0.7 read; 0.8 read; 0.9 read; 0.10 read; 0.11 read; 0.12 loaded D2; 0.13 read; 0.14 read; 0.15 loaded D3; 0.16 loaded D3; 1.0 uniform; 1.1 read; 1.2 write; 1.5 read; 1.11 read; 1.12 read; 1.16 loaded D2Array; 1.18 uniform"),
    ("rc_trace", "bake_resolve", (64, 1, 1), "1.0 uniform; 1.1 read; 1.2 write; 1.4 read; 1.6 output Rgba16Float D2Array"),
    ("rc_trace", "bake_resolve_packed", (64, 1, 1), "1.0 uniform; 1.1 read; 1.2 write; 1.4 read; 1.6 output Rgba16Float D2Array; 1.18 uniform"),
    ("rc_trace", "bake_fill_borders", (64, 1, 1), "1.0 uniform; 1.1 read; 1.2 write; 1.4 read; 1.6 output Rgba16Float D2Array; 1.7 read"),
    ("rc_trace", "bake_fill_borders_packed", (64, 1, 1), "1.0 uniform; 1.1 read; 1.2 write; 1.4 read; 1.6 output Rgba16Float D2Array; 1.7 read; 1.18 uniform"),
    ("rc_trace", "probe_trace", (64, 1, 1), "0.0 uniform; 0.3 accel; 0.4 read; 0.5 read; 0.6 read; 0.7 read; 0.8 read; 0.9 read; 0.10 read; 0.11 read; 0.12 loaded D2; 0.13 read; 0.14 read; 0.15 loaded D3; 0.16 loaded D3; 1.0 uniform; 1.5 read; 1.8 read; 1.9 write; 1.10 output Rgba16Float D3; 1.11 read; 1.12 read; 1.16 loaded D2Array"),
    ("rc_trace", "bake_stats", (64, 1, 1), "1.0 uniform; 1.2 write; 1.15 write"),
    ("rc_trace", "transport_build", (64, 1, 1), "0.0 uniform; 0.3 accel; 0.4 read; 0.5 read; 0.6 read; 0.7 read; 0.8 read; 0.9 read; 0.10 read; 0.11 read; 1.0 uniform; 1.11 read; 1.13 write"),
    ("rc_trace", "transport_propagate", (64, 1, 1), "1.0 uniform; 1.11 read; 1.13 write; 1.14 write"),
    ("rc_trace", "transport_inject", (64, 1, 1), "0.0 uniform; 0.3 accel; 0.4 read; 0.5 read; 0.6 read; 0.7 read; 0.8 read; 0.9 read; 0.10 read; 0.11 read; 0.12 loaded D2; 0.13 read; 1.0 uniform; 1.5 read; 1.11 read; 1.13 write; 1.14 write; 1.16 loaded D2Array"),
    ("rc_forward", "pack", (8, 8, 1), "0.0 uniform; 0.1 read; 0.2 read; 0.3 output Rgba16Float D3; 0.4 output Rgba16Float D3"),
    ("rc_receivers", "reconstruct", (64, 1, 1), "0.0 uniform; 0.1 loaded D2; 0.2 loaded D2; 0.3 write"),
    ("gi_direct_page", "pack_direct", (8, 8, 1), "0.0 uniform; 0.1 loaded D2Array; 0.2 loaded D2; 0.3 uint D2; 0.4 output Rgba32Float D2; 0.5 read"),
    ("rnm_shared_fill", "bake_fill_shared", (64, 1, 1), "1.0 uniform; 1.1 read; 1.2 write; 1.4 read; 1.6 output Rgba16Float D2Array; 1.7 read; 1.17 read"),
    ("rnm_shared_fill", "bake_fill_shared_packed", (64, 1, 1), "1.0 uniform; 1.1 read; 1.2 write; 1.4 read; 1.6 output Rgba16Float D2Array; 1.7 read; 1.17 read; 1.18 uniform"),
    ("gi_hybrid", "full", (8, 8, 1), "0.0 loaded D2Array; 0.1 loaded D2Array; 0.2 output Rgba16Float D2Array"),
    ("gi_hybrid", "incremental", (64, 1, 1), "0.0 loaded D2Array; 0.1 loaded D2Array; 0.2 output Rgba16Float D2Array; 0.3 read; 0.4 uniform"),
    ("gi_hybrid", "pack_volume", (4, 4, 4), "0.5 loaded D3; 0.6 loaded D3; 0.7 output Rgba16Float D3"),
    ("gi_hybrid", "clear_volume", (4, 4, 4), "0.8 output Rgba16Float D3"),
];

#[cfg(test)]
#[test]
fn every_row_parses() {
    for row in TABLE {
        assert!(find(row.0, row.1, TextureFormat::Rgba16Float).is_some(), "{} {}", row.0, row.1);
    }
}
