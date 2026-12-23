//! Static BSP milestone of the Wicked GI port, using existing RT hit/material
//! tables and the main-camera GI receiver. See LIVE_STATUS.md.
use super::{
    CAPACITY, Core, Frame, FrameInput, IDLE_CAPACITY, Moments, RAY_BUDGET, atlas::Atlas, binding,
    pipeline, screen, storage,
};
use crate::renderer::{
    TransientLight,
    screen_slang::SurfelShader,
    lighting::{
        radiance_cascades::{
            live_transport::{LiveTransport, Output, Targets},
            rnm_bake::BakeSource,
            static_scene::StaticScene,
            trace::{self, Sources},
        },
        ray_tracing::RayTracedShadowResources,
    },
};
use bytemuck::{Pod, Zeroable};
use wgpu::util::DeviceExt;

// Unit conversion for light attenuation and the upstream ray epsilon.
// Density is separately configurable and never changes light power.
const MAP_UNITS_PER_METRE: f32 = 100.0 / 2.54;
const MAX_LIGHTS: usize = 1024;
const MAX_DISTANCE: f32 = 131072.0;
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Camera {
    camera_pos_time: [f32; 4],
    settings: [f32; 4],
    counts: [u32; 4],
}
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Light {
    start_radius: [f32; 4],
    end_range: [f32; 4],
    color_kind: [f32; 4],
    direction_inner: [f32; 4],
    outer: [f32; 4],
}
const _: () = {
    assert!(std::mem::size_of::<Light>() == 80);
    assert!(std::mem::size_of::<Camera>() == 48);
};

fn xyz(v: [f32; 3], w: f32) -> [f32; 4] {
    [v[0], v[1], v[2], w]
}

/// A map lamp enabled by the Added map lights source toggles (glow, additive,
/// emissive maps, authored surface lights), in forward+ smooth-falloff terms,
/// so its bounce matches the direct light it puts on screen.
#[derive(Clone, Copy)]
pub(in crate::renderer) struct RcLamp {
    pub position: [f32; 3],
    pub radius: f32,
    /// Emitter normal; w 0 omni, 1 one-sided, 2 two-sided.
    pub emitter: [f32; 4],
    /// Direct-light multiplier before falloff (irradiance / pi), and the disc
    /// spread of an inverse-square lamp (-1 for smooth).
    pub bake_rgb: [f32; 3],
    pub bake_spread: f32,
    pub bake_quad: Option<crate::scene::LampQuad>,
}

/// Lamps follow FX lights so the saber reservation keeps priority under the
/// shared cap. live.wgsl sampled_light finds the ones in reach with LampTree.
fn append_lamps(out: &mut Vec<Light>, lamps: &[RcLamp]) {
    for lamp in lamps {
        if out.len() >= MAX_LIGHTS {
            break;
        }
        out.push(Light {
            start_radius: xyz(lamp.position, 0.0),
            end_range: [0.0, 0.0, 0.0, lamp.radius],
            // light_radiance() divides by pi, as for the effect lights below.
            color_kind: xyz(lamp.bake_rgb.map(|c| c * std::f32::consts::PI), 3.0),
            direction_inner: lamp.emitter,
            outer: [if lamp.bake_spread >= 0.0 { lamp.bake_spread + 1.0 } else { 0.0 }, 0.0, 0.0, 0.0],
        });
    }
}
/// Bounding tree over the lamps' influence spheres, in the light buffer's own
/// record layout (radiance_cascades/trace.rs map_emitter_buffer builds the
/// same tree for the baked path). Lamp and node numbers are relative to the
/// first lamp and first node, so moving effect lights do not rebuild it.
/// Rebuilt only when the lamp list changes; at most 2 * MAX_LIGHTS nodes.
#[derive(Default)]
struct LampTree {
    lamps: Vec<Light>,
    nodes: Vec<Light>,
}
impl LampTree {
    fn update(&mut self, lamps: &[Light]) -> &[Light] {
        if bytemuck::cast_slice::<Light, u8>(&self.lamps) != bytemuck::cast_slice::<Light, u8>(lamps) {
            self.lamps = lamps.to_vec();
            self.nodes.clear();
            if !lamps.is_empty() {
                let mut ids: Vec<u32> = (0..lamps.len() as u32).collect();
                Self::build(lamps, &mut ids, &mut self.nodes);
            }
        }
        &self.nodes
    }
    fn build(lamps: &[Light], ids: &mut [u32], out: &mut Vec<Light>) {
        use glam::{Vec3, Vec4};
        let (mut lo, mut hi) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
        let (mut centre_lo, mut centre_hi) = (lo, hi);
        for &i in ids.iter() {
            let lamp = &lamps[i as usize];
            let p = Vec4::from_array(lamp.start_radius).truncate();
            // The shader clamps the range to one unit.
            let r = Vec3::splat(lamp.end_range[3].max(1.0));
            (lo, hi) = (lo.min(p - r), hi.max(p + r));
            (centre_lo, centre_hi) = (centre_lo.min(p), centre_hi.max(p));
        }
        let at = out.len();
        out.push(Light::zeroed());
        let leaf = if ids.len() == 1 {
            ids[0]
        } else {
            let axis = (centre_hi - centre_lo).max_position();
            let key = |i: u32| lamps[i as usize].start_radius[axis];
            ids.sort_unstable_by(|&a, &b| key(a).total_cmp(&key(b)).then(a.cmp(&b)));
            let (a, b) = ids.split_at_mut(ids.len() / 2);
            Self::build(lamps, a, out);
            Self::build(lamps, b, out);
            u32::MAX
        };
        let next = out.len() as u32;
        out[at].start_radius = xyz(lo.to_array(), f32::from_bits(leaf));
        out[at].end_range = xyz(hi.to_array(), f32::from_bits(next));
    }
}
fn light_list(s: &Sources, lights: &[TransientLight], brightness: f32) -> Vec<Light> {
    let mut out = Vec::new();
    for (flag, dir, rgb) in [
        (trace::SUN_BOUNCE, s.sun_direction, s.sun_irradiance),
        (trace::MOON_BOUNCE, s.moon_direction, s.moon_irradiance),
    ] {
        if s.flags & flag != 0
            && dir[..3].iter().any(|&x| x != 0.0)
            && rgb[..3].iter().any(|&x| x > 0.0)
        {
            out.push(Light {
                start_radius: [0.0; 4],
                end_range: [0.0; 4],
                color_kind: [rgb[0], rgb[1], rgb[2], 2.0],
                direction_inner: dir,
                outer: [0.0; 4],
            });
        }
    }
    if s.flags & trace::LOCAL_BOUNCE == 0 || !brightness.is_finite() || brightness <= 0.0 {
        return out;
    }
    // Reuse actual FX range, source radius, per-blade colour and spot cone.
    // JKA has no physical lumen value: the conversion to Wicked's point
    // power is an explicit provisional engine-unit calibration (not parity
    // to JKA's radial falloff). The 2.43 scale matches state.rs RT FX gain.
    let mut push =
        |light: &TransientLight, a: [f32; 3], b: [f32; 3], rgb: [f32; 3], weight: f32| {
            if out.len() >= MAX_LIGHTS
                || !light.radius.is_finite()
                || light.radius <= 0.0
                || !light.source_radius.is_finite()
                || !light.intensity.is_finite()
                || light.intensity <= 0.0
                || !weight.is_finite()
                || weight <= 0.0
                || !a
                    .iter()
                    .chain(b.iter())
                    .chain(rgb.iter())
                    .all(|x| x.is_finite())
            {
                return;
            }
            let gain = brightness
                * light.intensity
                * weight
                * std::f32::consts::PI
                * if light.radial_exponent.is_some() {
                    1.0
                } else {
                    2.43
                };
            let rgb = rgb.map(|x| x.max(0.0) * gain);
            if !rgb.iter().all(|x| x.is_finite()) || rgb.iter().all(|&x| x == 0.0) {
                return;
            }
            let (kind, direction, outer) = if let Some(spot) = light.spot {
                let dir = glam::Vec3::from_array(spot.direction).normalize_or_zero();
                if dir.length_squared() < 0.5
                    || !spot.inner_cone_cos.is_finite()
                    || !spot.outer_cone_cos.is_finite()
                {
                    return;
                }
                (
                    1.0,
                    xyz(dir.to_array(), spot.inner_cone_cos),
                    [spot.outer_cone_cos, 0.0, 0.0, 0.0],
                )
            } else {
                (0.0, [0.0; 4], [0.0; 4])
            };
            out.push(Light {
                start_radius: xyz(a, light.source_radius.max(0.0)),
                end_range: xyz(b, light.radius),
                color_kind: xyz(rgb, kind),
                direction_inner: direction,
                outer,
            });
        };
    // Reserve capacity for saber sources, consistent with the existing RC
    // adapter. Multi-blade FX uses the renderer's existing weight metadata.
    for saber in [true, false] {
        for light in lights {
            if (light.kind == crate::fx::system::FxLightKind::Saber) != saber {
                continue;
            }
            if let Some(blades) = light.blade_segments.as_deref().filter(|x| !x.is_empty()) {
                for blade in blades {
                    let [a, b] = blade.endpoints;
                    push(light, a, b, blade.rgb, blade.weight);
                }
            } else if let Some([a, b]) = light.segment {
                push(light, a, b, light.color, 1.0);
            } else {
                push(light, light.position, light.position, light.color, 1.0);
            }
        }
    }
    out
}

/// Match the actual GI source conversion, including disabled/zero-power lights.
pub(in crate::renderer) fn has_dynamic_sources(lights: &[TransientLight], brightness: f32) -> bool {
    if lights.is_empty() { return false; }
    let sources = Sources { flags: trace::LOCAL_BOUNCE, camera_pos_time: [0.0; 4],
        sun_direction: [0.0; 4], sun_irradiance: [0.0; 4], moon_direction: [0.0; 4], moon_irradiance: [0.0; 4],
        surface_bias: 0.0, sky_gain: 0.0, local_bounce_samples: 0, sky_bounce_samples: 0, sky_trace_distance: 0.0 };
    !light_list(&sources, lights, brightness).is_empty()
}

/// Extract just the shared scene ABI / hit utilities. No RC cache or interval
/// functions are compiled into this entry. Binding groups separate the
/// already-existing scene tables (0) from the Wicked cache (1).
fn shader_source(core_source: &str) -> Result<String, String> {
    use crate::renderer::rt_models::declaration;
    let donor = include_str!("../radiance_cascades/trace.wgsl");
    let mut out = String::from("enable wgpu_ray_query;\n");
    out.push_str(crate::material_flags::shader_constants());
    out.push_str(&core_source.replace("@group(0)", "@group(1)"));
    out.push_str(include_str!("live.wgsl"));
    for name in [
        "RtAlphaVertex",
        "RtAlphaGeometry",
        "RtAlphaMaterial",
        "RtAlphaTexture",
    ] {
        out.push('\n');
        out.push_str(declaration(donor, &format!("struct {name} {{"))?);
        out.push('\n');
    }
    for binding in 3..=12 {
        let prefix = format!("@group(0) @binding({binding}) ");
        let line = donor
            .lines()
            .find(|line| line.starts_with(&prefix))
            .ok_or_else(|| format!("missing shared hit binding {binding}"))?;
        out.push_str(line);
        out.push('\n');
    }
    for name in [
        "closest",
        "v3",
        "v2",
        "texture_pixel",
        "sample_material",
        "sky_radiance",
    ] {
        out.push_str(declaration(donor, &format!("fn {name}("))?);
        out.push('\n');
    }
    let alpha = include_str!("../../../rt_core.wgsl");
    for name in [
        "rt_tc_stretch_wave",
        "rt_alpha_repeat_coord",
        "rt_rgba_texel",
        "rt_sample_rgba",
        "rt_sample_alpha",
        "rt_alpha_generated_uv",
        "rt_alpha_candidate_blocks",
    ] {
        out.push_str(declaration(alpha, &format!("fn {name}("))?);
        out.push('\n');
    }
    Ok(out)
}
/// Elements in one half-resolution placement plane (Wicked's DTid grid).
fn placement_plane(size: [u32; 2]) -> u64 {
    u64::from(size[0].div_ceil(2)) * u64::from(size[1].div_ceil(2))
}
pub(super) fn cache_group(
    device: &wgpu::Device,
    p: &wgpu::ComputePipeline,
    entries: &[wgpu::BindGroupEntry<'_>],
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("Wicked surfel cache bindings"),
        layout: &p.get_bind_group_layout(1),
        entries,
    })
}
pub(super) fn scene_group(
    device: &wgpu::Device,
    p: &wgpu::ComputePipeline,
    uniform: &wgpu::Buffer,
    scene: &StaticScene,
    rt: &RayTracedShadowResources,
    light: Option<(&wgpu::Buffer, &wgpu::TextureView)>,
) -> wgpu::BindGroup {
    let buffers = [
        (0, uniform),
        (4, &scene.vertices),
        (5, &scene.words),
        (6, &rt.alpha_vertex_buffer),
        (7, &rt.alpha_index_buffer),
        (8, &rt.alpha_geometry_buffer),
        (9, &rt.alpha_material_buffer),
        (10, &rt.alpha_texture_buffer),
        (11, &rt.alpha_texel_buffer),
    ];
    let mut entries: Vec<_> = buffers
        .iter()
        .map(|&(binding, b)| wgpu::BindGroupEntry {
            binding,
            resource: b.as_entire_binding(),
        })
        .collect();
    entries.push(wgpu::BindGroupEntry {
        binding: 3,
        resource: rt._tlas.as_binding(),
    });
    if let Some((lights, sky)) = light {
        entries.push(wgpu::BindGroupEntry {
            binding: 12,
            resource: wgpu::BindingResource::TextureView(sky),
        });
        entries.push(wgpu::BindGroupEntry {
            binding: 13,
            resource: lights.as_entire_binding(),
        });
    }
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("Wicked shared RT scene"),
        layout: &p.get_bind_group_layout(0),
        entries: &entries,
    })
}

enum Resolve {
    Screen(screen::Screen),
    Atlas(Atlas),
}

/// Screen receivers: method 3 reads the reconstructed full-resolution buffer;
/// atlas placement reconstructs its half-resolution samples from the prepass.
#[derive(Clone, Copy)]
pub(in crate::renderer) enum SurfelReceivers<'a> {
    Buffer(&'a wgpu::Buffer),
    Prepass(&'a wgpu::TextureView, &'a wgpu::TextureView),
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct PlacementParams {
    inverse_vp: [[f32; 4]; 4],
    previous_vp: [[f32; 4]; 4],
    depth_row: [f32; 4],
    controls: [u32; 4],
    scale: [f32; 4],
}
const _: () = assert!(std::mem::size_of::<PlacementParams>() == 176);

/// Atlas placement history: two half-resolution linear-depth planes, the
/// previous view-projection, and which plane the last placement wrote.
struct Placement {
    history: wgpu::Buffer,
    plane: u32,
    previous_vp: Option<glam::Mat4>,
    write_plane: u32,
}

pub(in crate::renderer) enum AtlasSource<'a> {
    Lightmap(BakeSource<'a>, u32),
    Material(&'a crate::renderer::WorldGpu, u32),
}

pub(in crate::renderer) struct Live {
    core: Core,
    resolve: Resolve,
    trace: wgpu::ComputePipeline,
    spawn: wgpu::ComputePipeline,
    output: Option<wgpu::Buffer>,
    placement: Option<Placement>,
    size: [u32; 2],
    map: Option<wgpu::Buffer>,
    frame: u32,
    scale: f32,
    last_mask: u32,
    entity_probes: Option<super::entity_probes::EntityProbes>,
    lamp_tree: LampTree,
    /// Precomputed transport in place of the surfel cache (r_rcTransport).
    transport: Option<LiveTransport>,
}
impl Live {
    pub(in crate::renderer) fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        adapter: &wgpu::Adapter,
        size: [u32; 2],
        shaded: bool,
        atlas_source: Option<AtlasSource<'_>>,
        probe_source: Option<BakeSource<'_>>,
        transport_scene: Option<&StaticScene>,
    ) -> Result<Self, String> {
        if !device
            .features()
            .contains(wgpu::Features::EXPERIMENTAL_RAY_QUERY)
        {
            return Err("surfel GI requires hardware ray queries".into());
        }
        let l = device.limits();
        if l.max_storage_buffers_per_shader_stage < 18
            || l.max_bind_groups < 2
            || l.max_bindings_per_bind_group < 19
            || l.max_compute_workgroup_size_y < 8
        {
            return Err("surfel GI requires 18 storage bindings and 8x8 compute groups".into());
        }
        let count = size[0]
            .checked_mul(size[1])
            .filter(|&n| n > 0)
            .ok_or("invalid surfel screen size")?;
        let output_bytes = if shaded { 0 } else { u64::from(count) * 16 };
        let buffer_limit = l
            .max_buffer_size
            .min(u64::from(l.max_storage_buffer_binding_size));
        if output_bytes > buffer_limit.min(128 * 1024 * 1024)
            || size
                .iter()
                .any(|&n| n.div_ceil(8) > l.max_compute_workgroups_per_dimension)
        {
            return Err("surfel screen gather exceeds buffer/dispatch limit".into());
        }
        let atlas = Moments::supports_atlas(device, adapter);
        let core_source = Moments::shader_source(atlas);
        let mut transport = transport_scene.filter(|_| matches!(atlas_source, Some(AtlasSource::Lightmap(..)))).and_then(|scene| {
            LiveTransport::new(device, scene).map_err(|error| eprintln!("[GI transport] unavailable, using surfels: {error}")).ok()
        });
        // The transport path keeps the receivers but never runs the cache.
        let (capacity, max_rays) = if transport.is_some() { (IDLE_CAPACITY, 64) } else { (CAPACITY, RAY_BUDGET) };
        let core = Core::new(
            device,
            atlas,
            &core_source,
            capacity,
            max_rays,
            256 * 1024 * 1024,
        )
        .map_err(str::to_owned)?;
        let (mut resolve, spawn_entry, screen_bytes) = if let Some(source) = atlas_source {
            if l.max_bindings_per_bind_group < 23 {
                return Err("surfel atlas placement needs 23 bindings per group".into());
            }
            let receiver = match source {
                AtlasSource::Lightmap(source, size) => {
                    Atlas::new(device, &core_source, source, size, transport.is_some())?
                }
                AtlasSource::Material(world, density) => {
                    Atlas::new_material(device, queue, &core_source, world, density)?
                }
            };
            (Resolve::Atlas(receiver), "spawn_atlas_surfels", 2 * placement_plane(size) * 4)
        } else {
            let screen = screen::Screen::new(device, adapter, &core_source, size, shaded)?;
            let bytes = screen.bytes;
            (Resolve::Screen(screen), "spawn_surfels", bytes)
        };
        let source = shader_source(&core_source)?;
        let shader = crate::renderer::screen_slang::surfel_program(device, "Wicked surfel GI ray/placement adapter", SurfelShader::Live, source.clone());
        let trace = pipeline(device, &shader, "trace_surfel_rays");
        let mut entity_probes = probe_source.filter(|_| shaded && l.max_storage_buffers_per_shader_stage >= 18)
            .and_then(|probe_source| {
                // Probe validation must never disable the existing world GI.
                let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
                let entity_shader = crate::renderer::screen_slang::surfel_program(device, "Surfel model probe transport", SurfelShader::Entity,
                    format!("{source}\n{}", include_str!("entity_probes.wgsl")));
                let probes = super::entity_probes::EntityProbes::new(device, &entity_shader, &probe_source, transport.is_some());
                if let Some(error) = crate::renderer::block_on(scope.pop()) {
                    eprintln!("[SurfelGI] model probe setup failed: {error}");
                    None
                } else { probes }
            });
        if shaded && entity_probes.is_none() {
            eprintln!("[SurfelGI] model receiver unavailable: no valid probe lattice or insufficient device limits; authored entity lighting retained");
        }
        if let (Some(transport), Resolve::Atlas(atlas)) = (&mut transport, &mut resolve) {
            let receivers = atlas.take_receivers();
            transport.add_receivers(device, Output::Page, &receivers.page)?;
            transport.add_receivers(device, Output::Grid, &receivers.grid)?;
            if let Some(probes) = &mut entity_probes {
                transport.add_receivers(device, Output::Entity, &probes.take_receivers())?;
            }
            eprintln!("[GI transport] {} luxel receivers, {} probe faces, {:.1} MiB",
                receivers.page.len(), receivers.grid.len(), transport.bytes() as f64 / 1048576.0);
        }
        let spawn = pipeline(device, &shader, spawn_entry);
        eprintln!(
            "[SurfelGI] static BSP experiment: {} slots, {} max rays, {:.1} MiB cache and screen-pass allocations, {} (excludes shared scene, receiver images and surface atlas)",
            capacity,
            max_rays,
            (core.bytes + screen_bytes + output_bytes) as f64 / 1048576.0,
            core.moments.label(),
        );
        let placement = matches!(resolve, Resolve::Atlas(_)).then(|| Placement {
            history: storage(
                device,
                "Surfel atlas placement depth history",
                2 * placement_plane(size) * 4,
            ),
            plane: placement_plane(size) as u32,
            previous_vp: None,
            write_plane: 0,
        });
        Ok(Self {
            core,
            resolve,
            trace,
            spawn,
            output: (!shaded).then(|| storage(device, "Surfel diffuse irradiance", output_bytes)),
            placement,
            size,
            map: None,
            frame: 0,
            scale: 0.0,
            last_mask: 0,
            entity_probes,
            lamp_tree: LampTree::default(),
            transport,
        })
    }
    pub(in crate::renderer) fn entity_probe_volume(&self) -> Option<(&wgpu::TextureView, &wgpu::Buffer)> {
        self.entity_probes.as_ref().map(|p| (&p.view, &p.info))
    }
    /// Retain allocations but discard transport history before the next use.
    pub(in crate::renderer) fn invalidate(&mut self) { self.map = None; }
    pub(in crate::renderer) fn atlas_updates(&self) -> &[(wgpu::Buffer, u32, u32)] {
        match &self.resolve { Resolve::Atlas(atlas) => atlas.updated(), _ => &[] }
    }
    pub(in crate::renderer) fn entity_probe_layout(&self) -> Option<([f32;3],[f32;3],[u32;3])> { self.entity_probes.as_ref().map(|p| p.layout()) }
    pub(in crate::renderer) fn entity_probe_texture(&self) -> Option<&wgpu::Texture> {
        self.entity_probes.as_ref().map(|p| &p.texture)
    }
    pub(in crate::renderer) fn atlas_pages(&self) -> Option<(u64, &[crate::renderer::GpuImage])> {
        match &self.resolve {
            Resolve::Atlas(atlas) => atlas.pages(),
            Resolve::Screen(_) => None,
        }
    }
    pub(in crate::renderer) fn material_images(&self) -> Option<(wgpu::Texture, wgpu::Texture)> {
        match &self.resolve {
            Resolve::Atlas(atlas) => atlas.material_images(),
            Resolve::Screen(_) => None,
        }
    }
    /// Probe grid (origin, spacing) for surfaces without lightmap UVs.
    pub(in crate::renderer) fn probe_volume(&self) -> Option<([f32; 3], f32)> {
        match &self.resolve {
            Resolve::Atlas(atlas) => atlas.probe_volume(),
            Resolve::Screen(_) => None,
        }
    }
    pub(in crate::renderer) fn atlas_layout(&self) -> [u32; 4] {
        match &self.resolve {
            Resolve::Atlas(atlas) => atlas.layout(),
            Resolve::Screen(_) => [0; 4],
        }
    }
    #[allow(clippy::too_many_arguments)]
    pub(in crate::renderer) fn record<'a>(
        &'a mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        receivers: SurfelReceivers<'a>,
        inverse_vp: [[f32; 4]; 4],
        scene: &StaticScene,
        rt: &RayTracedShadowResources,
        sky: &wgpu::TextureView,
        sky_key: u64,
        mode: u8,
        forward: Option<(&wgpu::TextureView, &wgpu::TextureView)>,
        sources: Sources,
        lights: &[TransientLight],
        lamps: &[RcLamp],
        brightness: f32,
        entity_probes_enabled: bool,
        ray_budget: u32,
        timer: &mut dyn FnMut(&mut wgpu::CommandEncoder, u8, bool),
    ) -> Result<&'a wgpu::Buffer, String> {
        let output = match (&self.resolve, forward, self.output.as_ref(), &receivers) {
            (Resolve::Atlas(_), _, None, SurfelReceivers::Prepass(..)) => None,
            (Resolve::Screen(_), Some((light, receiver)), None, SurfelReceivers::Buffer(_)) => {
                Some(screen::Output::Shaded(light, receiver))
            }
            (Resolve::Screen(_), None, Some(buffer), SurfelReceivers::Buffer(_)) => {
                Some(screen::Output::Raw(buffer))
            }
            _ => return Err("surfel screen output does not match its preview mode".into()),
        };
        let limit = u64::from(device.limits().max_storage_buffer_binding_size);
        if [
            &scene.vertices,
            &scene.words,
            &rt.alpha_vertex_buffer,
            &rt.alpha_index_buffer,
            &rt.alpha_geometry_buffer,
            &rt.alpha_material_buffer,
            &rt.alpha_texture_buffer,
            &rt.alpha_texel_buffer,
        ]
        .iter()
        .any(|b| b.size() > limit)
        {
            return Err("surfel shared hit table exceeds binding limit".into());
        }
        if scene.supported_triangles == 0 {
            return Err(
                "surfel GI has no supported opaque diffuse BSP triangles on this map".into(),
            );
        }
        if let (Some(transport), Resolve::Atlas(atlas)) = (&mut self.transport, &mut self.resolve) {
            atlas.clear_updates();
            let (page, grid) = atlas.sparse_targets();
            let (page, grid) = (page.clone(), grid.cloned());
            let targets = Targets { page: &page, grid: grid.as_ref(), entity: self.entity_probes.as_ref().map(|p| &p.view) };
            transport.record(device, encoder, scene, rt, sky, sky_key, sources, lamps, ray_budget, &targets,
                &mut |encoder, chunk| atlas.publish(device, encoder, chunk), timer)?;
            return Ok(&self.core.counters);
        }
        let scale = crate::renderer::surfel_scale();
        // View-projection row Y contains the perspective scale times the
        // orthonormal camera's up vector. Its spatial length is projection.y.
        let vp = glam::Mat4::from_cols_array_2d(&inverse_vp).inverse();
        if !vp.is_finite() {
            return Err("invalid Wicked surfel view projection".into());
        }
        let projection_y = glam::Vec3::new(vp.x_axis.y, vp.y_axis.y, vp.z_axis.y).length();
        let p = sources.camera_pos_time;
        // Never retain a cache across map uploads/material remaps or changes
        // in density/source mask. Moving dynamic lights do not reset it.
        if self.map.as_ref() != Some(&scene.words)
            || self.scale != scale
            || self.last_mask != u32::from(mode)
        {
            self.core.reset(encoder);
            if let Some(probes) = &mut self.entity_probes { probes.invalidate(); }
            match &mut self.resolve {
                Resolve::Atlas(atlas) => atlas.reset(device, encoder),
                Resolve::Screen(screen) => screen.reset(),
            }
            if let Some(placement) = &mut self.placement {
                placement.previous_vp = None;
            }
            self.map = Some(scene.words.clone());
            self.scale = scale;
            self.last_mask = u32::from(mode);
            self.frame = 0;
        }
        let frame = self
            .core
            .frame(
                device,
                FrameInput {
                    camera: [p[0], p[1], p[2]],
                    length_scale: scale,
                    projection_y,
                    screen_size: self.size,
                    alive_count: CAPACITY,
                    frame_index: self.frame,
                    ray_budget,
                },
            )
            .map_err(str::to_owned)?;
        let mut list = light_list(&sources, lights, brightness);
        let globals = list.len();
        append_lamps(&mut list, lamps);
        let light_counts = globals as u32 | ((list.len() - globals) as u32) << 16;
        let mut upload = list.clone();
        upload.extend_from_slice(self.lamp_tree.update(&list[globals..]));
        if upload.is_empty() {
            upload.push(Light::zeroed());
        }
        let light_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Wicked stochastic light list"),
            contents: bytemuck::cast_slice(&upload),
            usage: wgpu::BufferUsages::STORAGE,
        });
        let camera = Camera {
            camera_pos_time: p,
            settings: [MAX_DISTANCE, sources.sky_gain, MAP_UNITS_PER_METRE, 0.0],
            counts: [
                light_counts,
                u32::from(mode),
                self.size[0],
                self.size[1],
            ],
        };
        let uniform = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Wicked surfel camera/lights"),
            contents: bytemuck::bytes_of(&camera),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let c = &self.core;
        timer(encoder, 0, false);
        c.record_pool(device, encoder, &frame);
        c.record_grid(device, encoder, &frame);
        c.record_schedule(device, encoder, &frame);
        timer(encoder, 0, true);
        timer(encoder, 1, false);
        self.record_trace(
            device,
            encoder,
            &frame,
            scene,
            rt,
            &uniform,
            &light_buffer,
            sky,
        );
        timer(encoder, 1, true);
        timer(encoder, 3, false);
        c.record_integrate(device, encoder, &frame);
        if let Some(probes) = &mut self.entity_probes {
            if entity_probes_enabled {
                // The list is the actual GPU light input, including lamps,
                // celestial light and moving effects. Camera/time is not a
                // lighting dependency. Sky/cache changes not represented here
                // are covered by the scheduler's periodic refresh.
                use std::hash::{Hash, Hasher};
                let mut hasher=std::collections::hash_map::DefaultHasher::new();
                bytemuck::cast_slice::<Light,u8>(&list).hash(&mut hasher);
                sources.sky_gain.to_bits().hash(&mut hasher);
                let lighting_key=hasher.finish();
                probes.record(device, encoder, c, &frame, scene, rt, &uniform, &light_buffer, sky, [p[0],p[1],p[2]], lighting_key);
            } else { probes.invalidate(); }
        }
        timer(encoder, 3, true);
        timer(encoder, 2, false);
        let mut entries = Vec::from([
            binding(0, &frame.uniform),
            binding(1, &c.surfels),
            binding(3, &c.grid),
            binding(6, &c.states),
            c.moments.storage(),
            binding(15, &c.dead),
            binding(16, &c.pool),
            binding(17, &c.attachments),
        ]);
        let upstream_units = MAP_UNITS_PER_METRE.recip();
        let mut placement_uniform = None;
        match (&mut self.resolve, &receivers) {
            (Resolve::Atlas(atlas), &SurfelReceivers::Prepass(depth, normals)) => {
                timer(encoder, 4, false);
                // Bit 16 marks the world lane. Its light is static or slow, so
                // texels no surfel covers keep their last value; a moving
                // effect light must not leave its glow behind.
                atlas.record(device, encoder, c, &frame, mode & 16 != 0);
                timer(encoder, 4, true);
                let placement = self
                    .placement
                    .as_ref()
                    .expect("atlas mode owns placement history");
                let read = (1 - placement.write_plane) * placement.plane;
                let params = PlacementParams {
                    inverse_vp,
                    previous_vp: placement.previous_vp.unwrap_or(vp).to_cols_array_2d(),
                    depth_row: (vp.transpose().w_axis * upstream_units).to_array(),
                    controls: [
                        u32::from(placement.previous_vp.is_some()),
                        0,
                        read,
                        placement.write_plane * placement.plane,
                    ],
                    scale: [upstream_units, 0.0, 0.0, 0.0],
                };
                let params = placement_uniform.insert(device.create_buffer_init(
                    &wgpu::util::BufferInitDescriptor {
                        label: Some("Surfel atlas placement params"),
                        contents: bytemuck::bytes_of(&params),
                        usage: wgpu::BufferUsages::UNIFORM,
                    },
                ));
                entries.extend([
                    binding(4, &c.cell_ids),
                    binding(19, params),
                    super::image(20, depth),
                    super::image(21, normals),
                    binding(22, &placement.history),
                ]);
            }
            (Resolve::Screen(screen), &SurfelReceivers::Buffer(receivers)) => {
                entries.push(binding(12, receivers));
                screen.record(
                    device,
                    encoder,
                    &frame,
                    c,
                    receivers,
                    output.expect("validated screen output"),
                    vp,
                    upstream_units,
                    timer,
                );
                entries.push(binding(13, &screen.coverage));
            }
            _ => unreachable!("receiver kind validated against the resolve mode"),
        }
        let scene_bind = scene_group(device, &self.spawn, &uniform, scene, rt, None);
        let spawn_bind = cache_group(device, &self.spawn, &entries);
        timer(encoder, 7, false);
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("Wicked static surfel spawn"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.spawn);
            pass.set_bind_group(0, &scene_bind, &[]);
            pass.set_bind_group(1, &spawn_bind, &[]);
            pass.dispatch_workgroups(self.size[0].div_ceil(16), self.size[1].div_ceil(16), 1);
        }
        timer(encoder, 7, true);
        timer(encoder, 2, true);
        if let Some(placement) = &mut self.placement {
            placement.previous_vp = Some(vp);
            placement.write_plane ^= 1;
        }
        self.frame = self.frame.wrapping_add(1);
        // Shaded mode has already written the receiver images. Its return
        // value signals success, like the lightmap bake's receiver buffer.
        Ok(match (self.output.as_ref(), receivers) {
            (Some(output), _) => output,
            (None, SurfelReceivers::Buffer(receivers)) => receivers,
            (None, SurfelReceivers::Prepass(..)) => &self.core.counters,
        })
    }
    #[allow(clippy::too_many_arguments)]
    fn record_trace(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        frame: &Frame,
        scene: &StaticScene,
        rt: &RayTracedShadowResources,
        uniform: &wgpu::Buffer,
        lights: &wgpu::Buffer,
        sky: &wgpu::TextureView,
    ) {
        let c = &self.core;
        let scene_bind = scene_group(device, &self.trace, uniform, scene, rt, Some((lights, sky)));
        let mut cache_entries = Vec::from([
            binding(0, &frame.uniform),
            binding(1, &c.surfels),
            binding(3, &c.grid),
            binding(4, &c.cell_ids),
            binding(5, &c.counters),
            binding(6, &c.states),
            binding(7, &c.rays),
        ]);
        cache_entries.extend(c.moments.sampled());
        let cache_bind = cache_group(device, &self.trace, &cache_entries);
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("Wicked surfel rays"),
            timestamp_writes: None,
        });
        pass.set_pipeline(&self.trace);
        pass.set_bind_group(0, &scene_bind, &[]);
        pass.set_bind_group(1, &cache_bind, &[]);
        pass.dispatch_workgroups_indirect(&c.trace_args, 0);
    }
}
