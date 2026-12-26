//! Native Slang stages for the Blue Water sky and clouds.
//!
//! The sources are generated from the current vendor WGSL by
//! `shader_modules/slang/sky_weather/generate_blue_water.py` (bw_*.slang). The vendor crates create their pipelines
//! through `blue_water_render::native`, which records each module's file and defines and each layout's sorted
//! bindings, and asks this hook for stages. `models::native` keeps the WGSL descriptor as the fallback: when the
//! Slang backend is unavailable, or a compile or pipeline is rejected. Weather (rain, splashes, bolt) is not mapped
//! here, so it stays WGSL.
use ::blue_water_render::native::{NativeHook, ShaderIdentity};
use crate::renderer::models::native;

macro_rules! bw {
    ($name:literal) => {
        include_str!(concat!(env!("DJK_SHADER_DIR"), "/djk_slang/sky_weather/", $name, ".slang"))
    };
}

/// The generated source for a vendor module, by its naga_oil file path and true defines.
fn source(shader: &ShaderIdentity) -> Option<&'static str> {
    let defs: Vec<&str> = shader.defs.iter().map(String::as_str).collect();
    Some(match (shader.path.as_str(), defs.as_slice()) {
        ("naval-sky/shaders/precompute.wgsl", []) => bw!("bw_sky_precompute"),
        ("naval-sky/shaders/milky_way.wgsl", []) => bw!("bw_sky_milky_way"),
        ("naval-sky/shaders/environment_bake.wgsl", []) => bw!("bw_sky_environment_bake"),
        ("naval-sky/shaders/environment_bake.wgsl", ["CLOUDS"]) => bw!("bw_sky_environment_bake_clouds"),
        ("naval-sky/shaders/prefilter.wgsl", []) => bw!("bw_sky_prefilter"),
        ("naval-sky/shaders/sky_mean.wgsl", []) => bw!("bw_sky_sky_mean"),
        ("naval-sky/shaders/dome.wgsl", []) => bw!("bw_sky_dome"),
        ("naval-sky/shaders/dome.wgsl", ["CLOUDS"]) => bw!("bw_sky_dome_clouds"),
        ("naval-clouds/shaders/noise.wgsl", []) => bw!("bw_clouds_noise"),
        ("naval-clouds/shaders/detail_noise.wgsl", []) => bw!("bw_clouds_detail_noise"),
        ("naval-clouds/shaders/shadow_pass.wgsl", []) => bw!("bw_clouds_shadow_pass"),
        ("naval-clouds/shaders/shadow_resolve.wgsl", []) => bw!("bw_clouds_shadow_resolve"),
        ("naval-clouds/shaders/ground.wgsl", []) => bw!("bw_clouds_ground"),
        ("naval-clouds/shaders/ground_blend.wgsl", []) => bw!("bw_clouds_ground_blend"),
        ("naval-clouds/shaders/march_pass.wgsl", []) => bw!("bw_clouds_march_pass"),
        ("naval-clouds/shaders/panorama_capture.wgsl", ["PANORAMA_CAPTURE"]) => bw!("bw_clouds_panorama_capture"),
        ("naval-clouds/shaders/resolve.wgsl", []) => bw!("bw_clouds_resolve"),
        ("naval-clouds/shaders/composite.wgsl", []) => bw!("bw_clouds_composite"),
        ("naval-clouds/shaders/haze.wgsl", []) => bw!("bw_clouds_haze"),
        ("naval-clouds/shaders/aerial.wgsl", []) => bw!("bw_clouds_aerial"),
        _ => return None,
    })
}

/// `[numthreads(x, y, z)]` of a compute entry in a generated source.
fn workgroup(source: &str, entry: &str) -> Option<(u32, u32, u32)> {
    let at = source.find(&format!("void {entry}("))?;
    let attribute = source[..at].rfind("[numthreads(")?;
    let inner = &source[attribute + "[numthreads(".len()..at];
    let mut sizes = inner[..inner.find(')')?].split(',').map(|v| v.trim().parse::<u32>().ok());
    Some((sizes.next()??, sizes.next()??, sizes.next()??))
}

struct BlueWaterSlang;

impl NativeHook for BlueWaterSlang {
    fn render(&self, device: &wgpu::Device, shader: &ShaderIdentity, groups: &[Vec<u32>],
              desc: &wgpu::RenderPipelineDescriptor<'_>) -> Option<wgpu::RenderPipeline> {
        let slang = crate::renderer::screen_slang::compose(source(shader)?);
        let groups: Vec<&[u32]> = groups.iter().map(Vec::as_slice).collect();
        Some(native::render(device, native::Recipe { tidewater: false, vertex: &slang, fragment: &slang, groups: &groups }, desc))
    }
    fn compute(&self, device: &wgpu::Device, shader: &ShaderIdentity, groups: &[Vec<u32>],
               desc: &wgpu::ComputePipelineDescriptor<'_>) -> Option<wgpu::ComputePipeline> {
        let slang = crate::renderer::screen_slang::compose(source(shader)?);
        let size = workgroup(&slang, desc.entry_point?)?;
        let groups: Vec<&[u32]> = groups.iter().map(Vec::as_slice).collect();
        Some(native::compute(device, &slang, &groups, size, desc))
    }
}

/// Before the first Blue Water sky or cloud object is created.
pub(in crate::renderer) fn install() {
    ::blue_water_render::native::install(Box::new(BlueWaterSlang));
}

/// The JKA host's own BSP sky stages (renderer/environment/blue_water_sky.rs), composed.
pub(in crate::renderer) fn host_sky(live: bool, sdr: bool) -> String {
    crate::renderer::screen_slang::compose(match (live, sdr) {
        (false, false) => bw!("bw_jka_blue_water_sky_cached"),
        (false, true) => bw!("bw_jka_blue_water_sky_cached_sky_sdr"),
        (true, false) => bw!("bw_jka_blue_water_sky_cached_sky_live"),
        (true, true) => bw!("bw_jka_blue_water_sky_cached_sky_live_sky_sdr"),
    })
}

/// The JKA host's cube bake stages (blue_water_sky_cube.wgsl), composed.
pub(in crate::renderer) fn host_cube() -> String {
    crate::renderer::screen_slang::compose(bw!("bw_jka_blue_water_sky_cube"))
}

#[cfg(test)]
mod tests {
    #[test]
    fn workgroup_reads_the_entry_attribute() {
        let source = "[shader(\"compute\")]\n[numthreads(8, 4, 1)]\nvoid march_main(uint3 id : SV_DispatchThreadID) {}";
        assert_eq!(super::workgroup(source, "march_main"), Some((8, 4, 1)));
        assert_eq!(super::workgroup(source, "other"), None);
    }
}
