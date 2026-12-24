//! Slang stages on DX12 without Naga: Slang prints HLSL, `slang_hlsl` fits it to
//! wgpu's interface, and the vendored HAL maps the registers to the pipeline's
//! layout and compiles it with DXC (`dx12/logical_hlsl.rs`).
//!
//! Stages this route cannot carry return `None` and take the Naga bridge.
use super::{cache_write_lock, hex_id, persist_cache, read_cache, slang_hlsl, CACHE_ROOT};
use crate::slang_runtime::{self, Stage};
use sha2::{Digest, Sha256};
use std::{borrow::Cow, collections::BTreeMap, sync::OnceLock};
use wgpu::hal::dx12;

const VERSION: &str = "2026.8";
const PROFILE: &str = "sm_6_0";
/// Inline ray queries, which wgpu only offers on DX12 devices with this shader model.
const RAY_QUERY_PROFILE: &str = "sm_6_5";
/// First byte of an old cache record that held the reason a stage was refused.
/// Refusals are no longer stored: they would hide a later fix to the converter.
const REFUSED: u8 = b'!';

/// `DJK_SLANG_DX12=naga` sends every stage over the bridge, for comparisons.
fn enabled(device: &wgpu::Device) -> bool {
    static ALLOWED: OnceLock<bool> = OnceLock::new();
    if !*ALLOWED.get_or_init(|| std::env::var("DJK_SLANG_DX12").as_deref() != Ok("naga"))
        || device.adapter_info().backend != wgpu::Backend::Dx12
        || !device.features().contains(wgpu::Features::PASSTHROUGH_SHADERS) {
        return false;
    }
    let hal = unsafe { device.as_hal::<wgpu::hal::api::Dx12>() };
    hal.as_ref().is_some_and(|hal| hal.djk_supports_dxil_sm60())
}

/// `identity` names the compile request (source, entry, stage, defines, flags).
/// `slots` renumbers source bindings for layouts that number them by position.
pub(super) fn module(
    device: &wgpu::Device, source: &str, entry: &str, stage: Stage,
    defines: &BTreeMap<String, String>, flags: &[&str], identity: &[u8; 32],
    slots: Option<&naga::back::spv::BindingMap>, workgroup: (u32, u32, u32),
) -> Option<wgpu::ShaderModule> {
    dump(source, entry, stage, defines, flags, identity);
    if !enabled(device) { return None; }
    let ray_query = source.contains("RayQuery<");
    if ray_query && !device.features().contains(wgpu::Features::EXPERIMENTAL_RAY_QUERY) { return None; }
    let profile = if ray_query { RAY_QUERY_PROFILE } else { PROFILE };
    let result = hlsl(source, entry, stage, defines, flags, profile, identity)
        .and_then(|hlsl| match slots {
            Some(slots) => slang_hlsl::renumber(&hlsl, |group, binding| {
                slots.get(&naga::ResourceBinding { group, binding }).map(|slot| slot.binding)
            }),
            None => Ok(hlsl),
        })
        .and_then(|hlsl| create(device, &hlsl, entry, workgroup));
    match result {
        Ok(module) => Some(module),
        Err(reason) => {
            eprintln!("[DX12 SLANG] {entry} uses the Naga bridge: {reason}");
            None
        }
    }
}

fn hlsl(source: &str, entry: &str, stage: Stage, defines: &BTreeMap<String, String>,
    flags: &[&str], profile: &str, identity: &[u8; 32]) -> Result<String, String> {
    let mut key = Sha256::new();
    key.update(b"dinurdojk/slang-hlsl\0");
    key.update(slang_hlsl::VERSION.to_le_bytes());
    key.update(VERSION.as_bytes()); key.update([0]);
    key.update(profile.as_bytes()); key.update([0]);
    key.update(identity);
    if profile == RAY_QUERY_PROFILE { key.update(b"\0entry-attributes-v2"); }
    let digest: [u8; 32] = key.finalize().into();
    let path = CACHE_ROOT.get().and_then(|root| root.parent())
        .map(|root| root.join("world_dx12_hlsl").join(format!("{}.hlsl", hex_id(&digest))));
    let _lock = cache_write_lock(&digest);
    if let Some(text) = path.as_ref().and_then(|path| read_cache(path, &digest))
        .filter(|bytes| bytes.first() != Some(&REFUSED))
        .and_then(|bytes| String::from_utf8(bytes).ok()) {
        return Ok(text);
    }
    let compile = || -> Result<String, String> {
        let source = slang_hlsl::number_resources(source)?;
        // The layout flag gives raw buffer loads the offsets they have on Vulkan.
        let mut hlsl_flags = vec!["-line-directive-mode", "none", "-fvk-use-gl-layout"];
        hlsl_flags.extend(flags.iter().filter(|flag| flag.starts_with("-matrix-layout-")));
        let bytes = slang_runtime::compile_hlsl(&source, entry, stage, defines, &hlsl_flags, profile, VERSION)?;
        let text = String::from_utf8(bytes).map_err(|_| "Slang HLSL is not UTF-8")?;
        slang_hlsl::adapt(text.trim_end_matches('\0'), entry, match stage {
            Stage::Vertex => slang_hlsl::Io::Vertex,
            Stage::Fragment => slang_hlsl::Io::Fragment,
            Stage::Compute => slang_hlsl::Io::Compute,
        })
    };
    let result = compile();
    if let (Some(path), Ok(text)) = (path.as_ref(), &result) {
        persist_cache(path, &digest, text.clone().into_bytes());
    }
    result
}

fn create(device: &wgpu::Device, hlsl: &str, entry: &str, workgroup: (u32, u32, u32))
    -> Result<wgpu::ShaderModule, String> {
    let internal = device.push_error_scope(wgpu::ErrorFilter::Internal);
    let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
    // Compiled when a pipeline uses it: only then are the registers known.
    let module = unsafe { device.create_shader_module_passthrough(wgpu::ShaderModuleDescriptorPassthrough {
        label: Some("Slang HLSL with source binding numbers"),
        entry_points: Cow::Owned(vec![wgpu::PassthroughShaderEntryPoint {
            name: Cow::Borrowed(entry), workgroup_size: workgroup,
        }]),
        hlsl: Some(Cow::Owned([dx12::DJK_LOGICAL_HLSL_PREFIX, hlsl].concat())), ..Default::default()
    }) };
    let validation = futures_lite::future::block_on(validation.pop());
    let internal = futures_lite::future::block_on(internal.pop());
    match validation.or(internal) {
        Some(error) => Err(format!("module: {error}")),
        None => Ok(module),
    }
}

/// `DINURDOJK_DX12_DUMP=<folder>` saves each request for the offline sweep.
fn dump(source: &str, entry: &str, stage: Stage, defines: &BTreeMap<String, String>, flags: &[&str], identity: &[u8; 32]) {
    static FOLDER: OnceLock<Option<std::path::PathBuf>> = OnceLock::new();
    let Some(folder) = FOLDER.get_or_init(|| std::env::var_os("DINURDOJK_DX12_DUMP").map(Into::into)) else { return };
    let stage = match stage { Stage::Vertex => "vertex", Stage::Fragment => "fragment", Stage::Compute => "compute" };
    let mut text = format!("//@ {entry} {stage} {}\n", flags.join(" "));
    for (name, value) in defines { text.push_str(&format!("//@D {name}={value}\n")); }
    text.push_str(source);
    let _ = std::fs::create_dir_all(folder);
    let _ = std::fs::write(folder.join(format!("{entry}.{}.slang", &hex_id(identity)[..12])), text);
}
