//! Composes the Fluid Ninja ocean shaders: the shared host (`ninja_host.wgsl`), the private Ninja
//! material and its bridge, over the few preserved upstream modules they read.
use naga_oil::compose::{
    ComposableModuleDescriptor, Composer, ComposerError, NagaModuleDescriptor, ShaderDefValue,
    ShaderLanguage, ShaderType,
};

const CAMERA: &str = include_str!("../../../vendor/blue-water-sea-and-sky/shared/render/shaders/camera.wgsl");
const SKY_ENVIRONMENT: &str = include_str!("../../../vendor/blue-water-sea-and-sky/ocean/shaders/sky_environment.wgsl");
const SCREEN_REFLECTION: &str = include_str!("../../../vendor/blue-water-sea-and-sky/ocean/shaders/screen_reflection.wgsl");
const HOST: &str = include_str!("ninja_host.wgsl");
const BOUNDARY: &str = include_str!("surface_boundary.wgsl");

/// The screen-space trace over the water plane: upstream reads its own wave field for the height of
/// the sea where the ray struck.
fn flat_sea_reflection() -> String {
    let mut source = SCREEN_REFLECTION.replace("\r\n", "\n");
    for (from, to) in [
        ("#import naval_ocean::waves::displacement\n", ""),
        ("#import naval_ocean::wake::wake_height\n", ""),
        ("let water = displacement(struck, WATERLINE_SPACING).y + wake_height(struck);", "let water = 0.0;"),
        ("    let struck = (camera.inverse_view * vec4<f32>(wall, 1.0)).xz;\n", ""),
    ] {
        assert_eq!(source.matches(from).count(), 1, "upstream screen reflection anchor changed: {from}");
        source = source.replace(from, to);
    }
    source
}

fn composer() -> Result<Composer, Box<ComposerError>> {
    let reflection = flat_sea_reflection();
    let mut composer = Composer::default();
    for (file_path, source) in [
        ("camera.wgsl", CAMERA),
        ("sky_environment.wgsl", SKY_ENVIRONMENT),
        ("screen_reflection.wgsl", reflection.as_str()),
    ] {
        composer
            .add_composable_module(ComposableModuleDescriptor {
                source,
                file_path,
                language: ShaderLanguage::Wgsl,
                ..Default::default()
            })
            .map_err(Box::new)?;
    }
    Ok(composer)
}

fn compose(source: &str, file_path: &str, defs: &[(&str, u32)]) -> Result<wgpu::naga::Module, String> {
    let mut composer = composer().map_err(|e| format!("Ninja ocean imports: {e:?}"))?;
    composer
        .make_naga_module(NagaModuleDescriptor {
            source,
            file_path,
            shader_type: ShaderType::Wgsl,
            shader_defs: defs.iter().map(|&(name, value)| (name.to_owned(), ShaderDefValue::UInt(value))).collect(),
            ..Default::default()
        })
        .map_err(|e| e.emit_to_string(&composer))
}

/// A Ninja surface: `material` (private) and `slw` (UE's Single Layer Water, from the river port)
/// under the bridge `host`. `steps`/`ssr`: the screen-space trace.
fn surface(material: &str, slw: &str, steps: u32, ssr: bool, host: &str) -> Result<wgpu::naga::Module, String> {
    let source = [HOST, BOUNDARY, include_str!("surface_fog.wgsl"), material, slw, host].join("\n");
    let mut defs = vec![("REFLECTION_STEPS", steps)];
    if ssr { defs.push(("JKA_NINJA_SSR", 1)); }
    compose(&source, "ninja_ocean.wgsl", &defs)
}

/// Ocean2 (`Water_Sparse_Sea_Ship`).
pub fn ninja_ocean_module(material: &str, slw: &str, steps: u32, ssr: bool) -> Result<wgpu::naga::Module, String> {
    surface(material, slw, steps, ssr, include_str!("ninja_ocean_surface.wgsl"))
}

/// Coast (`Water_Dense_Sea`).
pub fn ninja_coast_module(material: &str, slw: &str, steps: u32, ssr: bool) -> Result<wgpu::naga::Module, String> {
    surface(material, slw, steps, ssr, include_str!("ninja_coast_surface.wgsl"))
}

/// Fluid Ninja whirlpool funnel (`ninja_vortex_vertex` / `ninja_vortex_fragment`) over the
/// Ocean2 host: the host material plus the private vortex material, the Ocean2 surface
/// helpers and its Sim1 hooks (`ninja_vortex_ocean2.wgsl`).
pub fn ninja_ocean_vortex_module(material: &str, vortex: &str, slw: &str, steps: u32, ssr: bool) -> Result<wgpu::naga::Module, String> {
    let host = [include_str!("ninja_ocean_surface.wgsl"), include_str!("ninja_vortex_ocean2.wgsl"),
        include_str!("ninja_vortex_surface.wgsl")].join("\n");
    surface(&format!("{material}\n{vortex}"), slw, steps, ssr, &host)
}

/// The whirlpool funnel over the Coast host.
pub fn ninja_coast_vortex_module(material: &str, vortex: &str, slw: &str, steps: u32, ssr: bool) -> Result<wgpu::naga::Module, String> {
    let host = [include_str!("ninja_coast_surface.wgsl"), include_str!("ninja_vortex_coast.wgsl"),
        include_str!("ninja_vortex_surface.wgsl")].join("\n");
    surface(&format!("{material}\n{vortex}"), slw, steps, ssr, &host)
}

/// Contact and eye height passes over the same displacement as the surface.
pub fn ninja_ocean_capture_module(material: &str) -> Result<wgpu::naga::Module, String> {
    capture(material, include_str!("ninja_ocean_capture.wgsl"))
}

pub fn ninja_coast_capture_module(material: &str) -> Result<wgpu::naga::Module, String> {
    capture(material, include_str!("ninja_coast_capture.wgsl"))
}

fn capture(material: &str, host: &str) -> Result<wgpu::naga::Module, String> {
    compose(&[host, material].join("\n"), "ninja_ocean_capture.wgsl", &[])
}
