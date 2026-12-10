//! Native Slang DXIL. The HAL supplies the real PSO layout; explicitly authored
//! shared shader declarations consume register macros. Never tokenize or rewrite
//! shader code, never reinterpret a raw wgpu buffer as a structured descriptor.
use super::{cache_write_lock, hex_id, persist_cache, read_cache, CACHE_ROOT};
use crate::slang_runtime::{self, Stage};
use naga::back::hlsl::{Options, SamplerIndexBufferKey};
use sha2::{Digest, Sha256};
use std::{borrow::Cow, collections::BTreeMap, fmt::Write as _, sync::OnceLock};
use wgpu::{BindingType, BufferBindingType, SamplerBindingType, TextureViewDimension};
use wgpu::hal::dx12;

const VERSION: &str = "2026.8";
const PROFILE: &str = "sm_6_0";
const RECIPES: &[&str] = &["hiz_build", "hiz_reduce", "dlss_copy", "bloom", "cull_debug"];
fn recipe(source: &str) -> Option<&str> {
    let mut names = source.lines().filter_map(|line| line.strip_prefix("// DJK_NATIVE_DXIL_RECIPE "));
    let name = names.next()?;
    (names.next().is_none() && RECIPES.contains(&name)).then_some(name)
}

pub(super) fn enabled(device: &wgpu::Device) -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    if device.adapter_info().backend != wgpu::Backend::Dx12
        || !device.features().contains(wgpu::Features::PASSTHROUGH_SHADERS)
        || !*ENABLED.get_or_init(|| std::env::var("DJK_SLANG_DX12").as_deref() == Ok("1")) {
        return false;
    }
    let hal = unsafe { device.as_hal::<wgpu::hal::api::Dx12>() };
    hal.as_ref().is_some_and(|hal| hal.djk_supports_dxil_sm60())
}

pub(super) fn source_enabled(device: &wgpu::Device, source: &str) -> bool {
    enabled(device) && recipe(source).is_some()
}

pub(super) fn prepare(device: &wgpu::Device, source: &str, entry: &str, stage: Stage,
    defines: &BTreeMap<String, String>, groups: Option<&[&[u32]]>, workgroup: (u32, u32, u32))
    -> Result<wgpu::ShaderModule, String> {
    if !enabled(device) { return Err("native DXIL disabled".into()); }
    let name = recipe(source).ok_or("DXIL recipe has no explicit native ABI; retain WGSL")?;
    validate_entry(name, entry, stage, workgroup)?;
    let groups = groups.ok_or("native DXIL requires explicit binding contract")?;
    dx12::set_djk_slang_dxil_compiler(compile);
    let mut transport = String::from(dx12::DJK_SLANG_DXIL_PREFIX);
    for (group, bindings) in groups.iter().enumerate() {
        if bindings.windows(2).any(|p| p[0] >= p[1]) { return Err("unsorted or duplicate DXIL binding".into()); }
        for binding in *bindings { write!(transport, "{group}:{binding},").unwrap(); }
    }
    writeln!(transport, "|{},{},{}", workgroup.0, workgroup.1, workgroup.2).unwrap();
    for (name, value) in defines { writeln!(transport, "#define {name} {value}").unwrap(); }
    transport.push_str(source);
    let internal = device.push_error_scope(wgpu::ErrorFilter::Internal);
    let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
    // Opaque first-party source envelope. HAL intercepts this prefix before
    // HLSL compilation and invokes the DXIL callback with the actual layout.
    let module = unsafe { device.create_shader_module_passthrough(wgpu::ShaderModuleDescriptorPassthrough {
        label: Some("DinurdoJK native Slang DXIL source transport"),
        entry_points: Cow::Owned(vec![wgpu::PassthroughShaderEntryPoint {
            name: Cow::Borrowed(entry), workgroup_size: workgroup,
        }]), hlsl: Some(Cow::Owned(transport)), ..Default::default()
    }) };
    let validation_error = futures_lite::future::block_on(validation.pop());
    let internal_error = futures_lite::future::block_on(internal.pop());
    if let Some(error) = validation_error.or(internal_error) { return Err(format!("DXIL module {entry}: {error}")); }
    Ok(module)
}

fn validate_entry(name: &str, entry: &str, stage: Stage, workgroup: (u32,u32,u32)) -> Result<(), String> {
    let valid = match (name, stage, entry) {
        ("hiz_build" | "hiz_reduce", Stage::Compute, "cs_main") => workgroup == (8,8,1),
        ("dlss_copy" | "bloom" | "cull_debug", Stage::Vertex, "vs_main") => workgroup == (1,1,1),
        ("dlss_copy" | "cull_debug", Stage::Fragment, "fs_main") |
        ("cull_debug", Stage::Fragment, "fs_hiz_main") |
        ("bloom", Stage::Fragment, "fs_extract" | "fs_downsample") => workgroup == (1,1,1),
        _ => false,
    };
    valid.then_some(()).ok_or_else(|| format!("unregistered native DXIL entry {name}/{entry}"))
}

#[derive(Clone, Copy)]
enum Kind { Depth, FloatTexture, R32Write, Uniform(u64), RawRead, FilteringSampler }
impl Kind {
    fn matches(self, ty: BindingType) -> bool {
        match (self,ty) {
            (Self::Depth, BindingType::Texture { sample_type: wgpu::TextureSampleType::Depth, view_dimension: TextureViewDimension::D2, multisampled: false }) => true,
            (Self::FloatTexture, BindingType::Texture { sample_type: wgpu::TextureSampleType::Float {..}, view_dimension: TextureViewDimension::D2, multisampled: false }) => true,
            (Self::R32Write, BindingType::StorageTexture { access: wgpu::StorageTextureAccess::WriteOnly, format: wgpu::TextureFormat::R32Float, view_dimension: TextureViewDimension::D2 }) => true,
            (Self::Uniform(size), BindingType::Buffer { ty: BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size }) => min_binding_size.is_none_or(|min| min.get() >= size),
            (Self::RawRead, BindingType::Buffer { ty: BufferBindingType::Storage { read_only: true }, has_dynamic_offset: false, .. }) => true,
            (Self::FilteringSampler, BindingType::Sampler(SamplerBindingType::Filtering)) => true,
            _ => false,
        }
    }
    fn class(self) -> char { match self { Self::R32Write => 'u', Self::Uniform(_) => 'b', Self::FilteringSampler => 's', _ => 't' } }
}

fn register(class: char, reg: u32, space: u8) -> String { format!("register({class}{reg}, space{space})") }

fn native_defines(name: &str, stage: Stage, options: &Options,
    bindings: &[(u32, wgpu::BindGroupLayoutEntry)]) -> Result<BTreeMap<String,String>,String> {
    use Kind::*;
    // The full recipe layout is verified below; only these explicitly authored
    // declarations are permitted to consume its physical bindings. No guesses
    // about arbitrary struct packing, descriptor stride, or shader semantics.
    let resources: &[(u32,u32,Kind)] = match name {
        "hiz_build" => &[(0,0,Depth),(0,1,R32Write)],
        "hiz_reduce" => &[(0,0,FloatTexture),(0,1,R32Write)],
        "dlss_copy" => &[(0,0,FloatTexture)],
        "bloom" => &[(0,0,FloatTexture),(0,1,FloatTexture),(0,2,FilteringSampler),(0,3,Uniform(16))],
        "cull_debug" => &[(0,0,Uniform(80)),(1,0,RawRead)],
        _ => return Err("unregistered native DXIL ABI".into()),
    };
    let mut defs = BTreeMap::from([("DJK_NATIVE_DXIL".to_owned(), "1".to_owned())]);
    for &(group,binding,kind) in resources {
        let b = bindings.iter().find(|(g,b)| *g == group && b.binding == binding).map(|(_,b)| b)
            .ok_or_else(|| format!("native DXIL missing layout binding {group}:{binding}"))?;
        if b.count.is_some() || !kind.matches(b.ty) { return Err(format!("native DXIL binding type mismatch {group}:{binding}")); }
        let expected_visibility = match name {
            "hiz_build" | "hiz_reduce" => wgpu::ShaderStages::COMPUTE,
            "cull_debug" => wgpu::ShaderStages::VERTEX,
            _ => wgpu::ShaderStages::FRAGMENT,
        };
        if !b.visibility.contains(expected_visibility) { return Err(format!("native DXIL visibility mismatch {group}:{binding}")); }
        let t = options.binding_map.get(&naga::ResourceBinding { group,binding }).ok_or("native DXIL binding map missing")?;
        if t.binding_array_size.is_some() || t.dynamic_storage_buffer_offsets_index.is_some() { return Err("native DXIL array/dynamic binding unsupported".into()); }
        if matches!(kind, FilteringSampler) {
            if t.space != 255 { return Err("native DXIL sampler slot ABI mismatch".into()); }
            let indices = options.sampler_buffer_binding_map.get(&SamplerIndexBufferKey { group }).ok_or("native DXIL sampler indices missing")?;
            let heap = &options.sampler_heap_target.standard_samplers;
            defs.insert(format!("DJK_SAMPLER_INDICES_{group}"), register('t', indices.register, indices.space));
            defs.insert("DJK_SAMPLER_HEAP".into(), register('s', heap.register, heap.space));
            defs.insert(format!("DJK_SAMPLER_SLOT_{group}_{binding}"), t.register.to_string());
        } else {
            defs.insert(format!("DJK_REG_{group}_{binding}"), register(kind.class(),t.register,t.space));
        }
    }
    // Definitions are supplied to both stages since shared source contains
    // declarations for both, even when one is dead in the selected entry.
    if matches!(name,"dlss_copy"|"bloom"|"cull_debug") {
        let special = options.special_constants_binding.as_ref().ok_or("native DXIL draw constants missing")?;
        defs.insert("DJK_SPECIAL_REGISTER".into(), register('b',special.register,special.space));
    } else if !matches!(stage, Stage::Compute) { return Err("native DXIL stage/recipe mismatch".into()); }
    Ok(defs)
}

fn compiler_identity() -> Result<&'static [u8;32], String> {
    static ID: OnceLock<Result<[u8;32], String>> = OnceLock::new();
    ID.get_or_init(|| {
        let mut hash = Sha256::new();
        for name in ["slang-compiler.dll", "dxcompiler.dll", "dxil.dll"] {
            let path = crate::dependency_dll::path(name)?;
            let bytes = std::fs::read(&path).map_err(|e| format!("read {}: {e}",path.display()))?;
            hash.update(name.as_bytes()); hash.update(Sha256::digest(bytes));
        }
        Ok(hash.finalize().into())
    }).as_ref().map_err(Clone::clone)
}

// Check DXBC container envelope (DXIL is carried in a DXBC container) before
// trusting a cache record. This is not a substitute for DXIL/driver validation.
fn valid_container(bytes: &[u8]) -> bool {
    let u32_at = |i:usize| bytes.get(i..i.checked_add(4)?).map(|v|u32::from_le_bytes(v.try_into().unwrap()) as usize);
    if bytes.get(..4) != Some(b"DXBC".as_slice()) || u32_at(24) != Some(bytes.len()) { return false; }
    let Some(count) = u32_at(28) else { return false; };
    let Some(table_end) = count.checked_mul(4).and_then(|n|n.checked_add(32)) else { return false; };
    if table_end > bytes.len() { return false; }
    let mut dxil = false;
    for i in 0..count {
        let Some(offset) = u32_at(32+i*4) else { return false; };
        if offset < table_end || offset > bytes.len().saturating_sub(8) { return false; }
        let Some(size) = u32_at(offset+4) else { return false; };
        if size > bytes.len()-offset-8 { return false; }
        dxil |= &bytes[offset..offset+4] == b"DXIL" && size >= 24;
    }
    dxil
}

fn compile(transport: &str, entry: &str, stage: naga::ShaderStage, options: &Options,
    bindings: &[(u32, wgpu::BindGroupLayoutEntry)]) -> Result<Vec<u8>,String> {
    let (contract, source) = transport.split_once('\n').ok_or("missing DXIL layout contract")?;
    let (expected,size) = contract.split_once('|').ok_or("missing DXIL workgroup contract")?;
    let expected = expected.split_terminator(',').filter(|v|!v.is_empty()).map(|v| {
        let (g,b)=v.split_once(':').ok_or("invalid DXIL binding contract")?;
        Ok((g.parse::<u32>().map_err(|_|"invalid group")?, b.parse::<u32>().map_err(|_|"invalid binding")?))
    }).collect::<Result<Vec<_>,&str>>()?;
    let mut actual = bindings.iter().map(|(g,b)|(*g,b.binding)).collect::<Vec<_>>(); actual.sort_unstable();
    if actual != expected { return Err("native DXIL pipeline layout differs from recipe".into()); }
    let size = match size { "8,8,1" => (8,8,1), "1,1,1" => (1,1,1), _ => return Err("invalid DXIL workgroup contract".into()) };
    let stage = match stage { naga::ShaderStage::Vertex=>Stage::Vertex, naga::ShaderStage::Fragment=>Stage::Fragment,
        naga::ShaderStage::Compute=>Stage::Compute, _=>return Err("unsupported DXIL stage".into()) };
    if options.shader_model < naga::back::hlsl::ShaderModel::V6_0 { return Err("DXIL requires SM6".into()); }
    let name = recipe(source).ok_or("unregistered native DXIL source")?;
    validate_entry(name,entry,stage,size)?;
    let defs = native_defines(name,stage,options,bindings)?;
    let layout = if source.contains("// DJK_ROW_MAJOR") { "-matrix-layout-row-major" } else { "-matrix-layout-column-major" };
    let flags = [layout,"-O2"];
    let mut key=Sha256::new(); key.update(b"dinurdojk/native-dxil-v1\0");
    key.update(compiler_identity()?); key.update(VERSION.as_bytes()); key.update(PROFILE.as_bytes()); key.update([stage as u8]);
    key.update(entry.as_bytes()); key.update([0]);
    for flag in flags { key.update(flag.as_bytes()); key.update([0]); }
    for (name,value) in &defs { key.update(name.as_bytes()); key.update([0]); key.update(value.as_bytes()); key.update([0]); }
    key.update(transport.as_bytes());
    let digest:[u8;32]=key.finalize().into();
    let path=CACHE_ROOT.get().and_then(|root|root.parent()).map(|root|root.join("world_dx12_native").join(format!("{}.dxil",hex_id(&digest))));
    let _lock=cache_write_lock(&digest);
    if let Some(bytes)=path.as_ref().and_then(|p|read_cache(p,&digest)).filter(|b|valid_container(b)) {
        if crate::pipeline_jobs::pipeline_trace_enabled() { eprintln!("[DX12 SLANG NATIVE] {name}/{entry} dxil_cache_hit=true"); }
        return Ok(bytes);
    }
    let bytes=slang_runtime::compile_dxil(source,entry,stage,&defs,&flags,PROFILE,VERSION)?;
    if !valid_container(&bytes) { return Err("Slang returned invalid DXIL container".into()); }
    if let Some(path)=path.as_ref() { persist_cache(path,&digest,bytes.clone()); }
    eprintln!("[DX12 SLANG NATIVE] {name}/{entry} dxil_cache_hit=false bytes={}",bytes.len());
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn gate_only_explicit_recipe() {
        assert_eq!(recipe("// DJK_NATIVE_DXIL_RECIPE bloom\n"),Some("bloom"));
        assert_eq!(recipe("// DJK_NATIVE_DXIL_RECIPE grass\n"),None);
        assert_eq!(recipe("// DJK_NATIVE_DXIL_RECIPE bloom\n// DJK_NATIVE_DXIL_RECIPE bloom\n"),None);
        assert!(validate_entry("hiz_build","cs_main",Stage::Compute,(8,8,1)).is_ok());
        assert!(validate_entry("hiz_build","cs_main",Stage::Compute,(1,1,1)).is_err());
    }
    #[test] fn dxil_container_bounds() {
        let mut bytes=vec![0u8;68]; bytes[..4].copy_from_slice(b"DXBC");
        bytes[24..28].copy_from_slice(&68u32.to_le_bytes()); bytes[28..32].copy_from_slice(&1u32.to_le_bytes());
        bytes[32..36].copy_from_slice(&36u32.to_le_bytes()); bytes[36..40].copy_from_slice(b"DXIL");
        bytes[40..44].copy_from_slice(&24u32.to_le_bytes()); assert!(valid_container(&bytes));
        bytes[40..44].copy_from_slice(&25u32.to_le_bytes()); assert!(!valid_container(&bytes));
        assert!(!valid_container(b"DXBC"));
    }
}
