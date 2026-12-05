//! DinurdoJK experimental native linker: emit resource-independent Naga function
//! groups as SPIR-V libraries, emit the consumer with stubs, and link before Vulkan.
//! Developer opt-in only. Preparation/link/validation failures return to the
//! untouched original IR. Vulkan errors retain the existing HAL error policy.
use alloc::{format, string::String, sync::Arc, vec, vec::Vec};
use core::{ffi::c_int, fmt::Write as _};
use naga::{back::spv, Expression as E, Statement as S};
use std::{path::PathBuf, sync::{Mutex, OnceLock}, time::Instant};

mod words;
use super::spirv_link_cache as cache;

// Groups deliberately contain only resource-free math candidates.
// Group membership is policy, not proof of eligibility: all IR is checked.
struct Group { name: &'static str, members: &'static [&'static str] }
const GROUPS: &[Group] = &[
    Group { name: "brdf", members: &["distribution_ggx", "geometry_schlick_ggx", "geometry_smith", "fresnel_schlick", "smith_ggx_visibility"] },
    Group { name: "baked_brdf", members: &["rend2_baked_light_factors", "rend2_baked_specular_lobe"] },
    Group { name: "ocean_brdf", members: &["ocean_smith_masking_shadowing", "ocean_ggx_distribution"] },
];
const SINGLE: &[Group] = &[
    Group { name: "fresnel_schlick", members: &["fresnel_schlick"] },
    Group { name: "distribution_ggx", members: &["distribution_ggx"] },
    Group { name: "geometry_schlick_ggx", members: &["geometry_schlick_ggx"] },
    Group { name: "smith_ggx_visibility", members: &["smith_ggx_visibility"] },
];
// Value-only feature boundaries: the consumer loads GPU resources, then passes
// the ordinary data (e.g. PointLight) to a closed library. The library does not
// own any descriptors. Opt in separately until the struct ABI is GPU-tested.
const VALUE_GROUPS: &[Group] = &[
    Group { name: "q3map_light", members: &["q3map_effective_distance", "q3map_surface_angle", "q3map_light_scalar"] },
    Group { name: "emitter", members: &["emitter_visibility"] },
    Group { name: "lightgrid", members: &["pbr_lightgrid_uvw", "pbr_lightgrid_direction"] },
    Group { name: "legacy_color", members: &["legacy_rgb_encode", "legacy_rgb_decode", "jk2_fast_encode", "jk2_fast_decode"] },
    Group { name: "legacy_fog_math", members: &["legacy_srgb_channel_to_linear", "legacy_authored_fog_color", "openjk_fog_texel_alpha", "openjk_global_fog_alpha"] },
    Group { name: "baked_transfer", members: &["baked_luminance", "baked_file_to_linear", "baked_linear_to_file"] },
];
// A closed feature group owns the BRDF and transfer helpers it calls. Do not
// also export those symbols from the smaller groups when this policy is used.
const PBR_FEATURE: Group = Group { name: "pbr_feature", members: &[
    "distribution_ggx", "geometry_schlick_ggx", "geometry_smith", "fresnel_schlick", "smith_ggx_visibility",
    "rend2_baked_light_factors", "rend2_baked_specular_lobe", "legacy_rgb_encode", "legacy_rgb_decode",
    "jk2_fast_encode", "jk2_fast_decode", "evaluate_baked_pbr_value", "evaluate_clustered_pbr_value",
] };
fn groups() -> impl Iterator<Item = &'static Group> {
    static POLICY: OnceLock<(bool, bool, bool, Option<String>)> = OnceLock::new();
    let (grouped, values, features, filter) = POLICY.get_or_init(|| (
        std::env::var("DINURDOJK_SPIRV_LINK_GROUPS").as_deref() != Ok("0"),
        std::env::var("DINURDOJK_SPIRV_LINK_VALUE_GROUPS").as_deref() == Ok("1"),
        std::env::var("DINURDOJK_SPIRV_LINK_FEATURE_GROUPS").as_deref() == Ok("1"),
        std::env::var("DINURDOJK_SPIRV_LINK_GROUP_FILTER").ok(),
    ));
    let base = if *grouped { GROUPS } else { SINGLE };
    base.iter().chain(VALUE_GROUPS.iter().filter(move |_| *grouped && *values))
        .filter(move |g| !(*grouped && *features && matches!(g.name, "brdf" | "baked_brdf" | "legacy_color")))
        .chain(core::iter::once(&PBR_FEATURE).filter(move |_| *grouped && *features))
        .filter(move |g| filter.as_ref().is_none_or(|list| list.split(',').any(|name| name.trim() == g.name)))
}
fn is_candidate(name: &str) -> bool { groups().any(|g| g.members.contains(&name)) }
type FunctionHandle = naga::Handle<naga::Function>;
type Selected<'a> = Vec<(FunctionHandle, &'a str)>;
const MAX_LIBRARY_ENTRIES: usize = 64;
const MAX_LIBRARY_WORDS: usize = 16 * 1024;
const MAX_LINKED_WORDS: usize = 16 * 1024 * 1024;

type Link = unsafe extern "C" fn(
    *const *const u32, *const usize, usize, u32, u32, *mut *mut u32, *mut usize,
) -> c_int;
type Free = unsafe extern "C" fn(*mut u32);
struct Native {
    _library: libloading::Library,
    link: Link,
    free: Free,
    inline: bool,
    cache_identity: Option<String>,
    entry: Option<String>,
}

fn native() -> Option<&'static Native> {
    static NATIVE: OnceLock<Option<Native>> = OnceLock::new();
    NATIVE.get_or_init(|| {
        let path = PathBuf::from(std::env::var_os("DINURDOJK_SPIRV_LINK_NATIVE")?);
        // Only load an explicitly supplied, trusted local developer DLL/so.
        if !path.is_absolute() {
            eprintln!("[SPIRV LINK NATIVE] expected absolute DLL/so path");
            return None;
        }
        let cache_identity = if std::env::var_os("DINURDOJK_SPIRV_LINK_CACHE").is_some() {
            cache::fingerprint(&path)
        } else { None };
        let load = || -> Result<Native, libloading::Error> {
            // SAFETY: explicit developer opt-in; this ABI is versioned and the
            // library remains loaded for the lifetime of all function pointers.
            unsafe {
                let library = libloading::Library::new(&path)?;
                let link = *library.get::<Link>(b"djk_spirv_link_v1\0")?;
                let free = *library.get::<Free>(b"djk_spirv_free_v1\0")?;
                Ok(Native {
                    _library: library, link, free, cache_identity,
                    inline: std::env::var("DINURDOJK_SPIRV_LINK_INLINE").as_deref() == Ok("1"),
                    entry: std::env::var("DINURDOJK_SPIRV_LINK_ENTRY").ok(),
                })
            }
        };
        match load() {
            Ok(value) => Some(value),
            Err(e) => { eprintln!("[SPIRV LINK NATIVE] DLL unavailable: {e}"); None }
        }
    }).as_ref()
}

/// Different linker binaries or optimizer policies must never share final
/// bytecode. If fingerprinting failed, only the persistent cache is disabled.
pub(super) fn cache_mode() -> Option<String> {
    let cfg = native()?;
    Some(format!("linked-v6|{}|inline={}|groups={:?}", cfg.cache_identity.as_deref()?, cfg.inline,
        groups().map(|g| g.name).collect::<Vec<_>>()))
}

pub(super) fn enabled(stage: naga::ShaderStage, entry: &str, module: &naga::Module) -> bool {
    stage == naga::ShaderStage::Fragment && native().is_some_and(|cfg| {
        cfg.entry.as_deref().is_none_or(|requested| requested == entry)
            && module.functions.iter().any(|(_, f)| f.name.as_deref().is_some_and(|n| is_candidate(n)))
    })
}

/// Matched DEBUG/timing baseline, without capture disk I/O or any linker.
pub(super) fn baseline_enabled(stage: naga::ShaderStage, entry: &str, module: &naga::Module) -> bool {
    static BASELINE: OnceLock<(bool, Option<String>)> = OnceLock::new();
    if stage != naga::ShaderStage::Fragment { return false; }
    let (on, filter) = BASELINE.get_or_init(|| (
        std::env::var("DINURDOJK_SPIRV_LINK_BASELINE").as_deref() == Ok("1"),
        std::env::var("DINURDOJK_SPIRV_LINK_ENTRY").ok(),
    ));
    *on && filter.as_deref().is_none_or(|requested| requested == entry)
        && module.functions.iter().any(|(_, f)| f.name.as_deref().is_some_and(|n| is_candidate(n)))
}

fn copy_type(src: &naga::Module, dst: &mut naga::Module, ty: naga::Handle<naga::Type>)
    -> Result<naga::Handle<naga::Type>, &'static str>
{
    let source = &src.types[ty];
    let mut inner = source.inner.clone();
    match &mut inner {
        naga::TypeInner::Scalar(s) | naga::TypeInner::Vector { scalar: s, .. }
            if (s.kind == naga::ScalarKind::Float && s.width == 4) || s.kind == naga::ScalarKind::Bool => {},
        // PointLight/PbrSurface/StaticPbrLighting are passed by value, not as buffer pointers. Retain the
        // original member order, offsets, names and span. Never copy resource
        // handles, pointer types, arrays, I/O bindings, or nested structs.
        naga::TypeInner::Struct { members, .. } if !members.is_empty() && members.len() <= 16 => {
            for member in members {
                if member.binding.is_some() || !matches!(&src.types[member.ty].inner,
                    naga::TypeInner::Scalar(s) | naga::TypeInner::Vector { scalar: s, .. }
                    if s.kind == naga::ScalarKind::Float && s.width == 4) {
                    return Err("unsupported value struct member");
                }
                member.ty = copy_type(src, dst, member.ty)?;
            }
        }
        _ => return Err("unsupported value ABI"),
    }
    let name = if matches!(&inner, naga::TypeInner::Struct { .. }) { source.name.clone() } else { None };
    Ok(dst.types.insert(naga::Type { name, inner }, naga::Span::UNDEFINED))
}

// Only statically indexed paths rooted in function-local storage. No globals,
// resource pointers, pointer arguments, or dynamically computed access paths.
fn local_pointer(expressions: &naga::Arena<naga::Expression>, mut handle: naga::Handle<naga::Expression>) -> bool {
    for _ in 0..16 {
        match expressions[handle] {
            E::LocalVariable(_) => return true,
            E::AccessIndex { base, .. } => handle = base,
            _ => return false,
        }
    }
    false
}

// Remap only calls in a closed group. No loops, pointer args, global memory,
// texture access, derivatives, barriers, atomics or discard.
fn copy_block(block: &mut naga::Block, expressions: &naga::Arena<naga::Expression>,
    map: &[(FunctionHandle, FunctionHandle)], budget: &mut usize, depth: usize) -> Result<(), &'static str> {
    if depth > 16 || block.len() > *budget { return Err("library control-flow limit"); }
    *budget -= block.len();
    for stmt in block.iter_mut() {
        match stmt {
            S::Emit(_) | S::Return { value: Some(_) } => {},
            S::Block(body) => copy_block(body, expressions, map, budget, depth + 1)?,
            S::If { accept, reject, .. } => {
                copy_block(accept, expressions, map, budget, depth + 1)?;
                copy_block(reject, expressions, map, budget, depth + 1)?;
            }
            S::Call { function, result: Some(_), .. } => {
                *function = map.iter().find(|(old,_)| *old == *function).map(|(_,new)| *new)
                    .ok_or("call outside selected pure group")?;
            }
            S::Store { pointer, .. } if local_pointer(expressions, *pointer) => {},
            _ => return Err("unsupported or side-effecting statement"),
        }
    }
    // Nested Block debug formatting includes span_info. Strip source positions
    // so identical shared algorithms can reuse a binary across shader files.
    // Do not use span_into_iter: Block permits missing span metadata.
    *block = naga::Block::from_vec(block.iter().cloned().collect());
    Ok(())
}

fn copy_function(src: &naga::Module, dst: &mut naga::Module, function: &naga::Function,
    map: &[(FunctionHandle, FunctionHandle)]) -> Result<FunctionHandle, &'static str> {
    if function.local_variables.len() > 16 || function.diagnostic_filter_leaf.is_some()
        || function.expressions.len() > 512 {
        return Err("library function size or diagnostics");
    }
    if function.arguments.iter().any(|a| a.binding.is_some()) ||
        function.result.as_ref().is_none_or(|r| r.binding.is_some()) {
        return Err("non-library interface");
    }
    let remap = |old: FunctionHandle| map.iter().find(|(h,_)| *h == old).map(|(_,h)| *h).ok_or("call outside selected pure group");
    let mut f = function.clone();
    f.named_expressions.clear();
    for arg in &mut f.arguments {
        arg.ty = copy_type(src, dst, arg.ty)?;
        arg.name = None;
    }
    let result = f.result.as_mut().ok_or("missing result")?;
    result.ty = copy_type(src, dst, result.ty)?;
    for (_, local) in f.local_variables.iter_mut() {
        local.ty = copy_type(src, dst, local.ty)?;
        local.name = None;
    }
    // Validate pointer loads against the original arena (same expression IDs).
    for (_, expr) in f.expressions.iter_mut() {
        match expr {
            E::Literal(naga::Literal::F32(x)) if x.is_finite() => {},
            E::Literal(naga::Literal::Bool(_)) => {},
            E::FunctionArgument(_) | E::LocalVariable(_) | E::AccessIndex { .. } |
            E::Splat { .. } | E::Swizzle { .. } | E::Select { .. } => {},
            E::Load { pointer } if local_pointer(&function.expressions, *pointer) => {},
            E::CallResult(handle) => *handle = remap(*handle)?,
            E::Compose { ty, .. } | E::ZeroValue(ty) => *ty = copy_type(src, dst, *ty)?,
            E::Unary { op: naga::UnaryOperator::Negate | naga::UnaryOperator::LogicalNot, .. } => {},
            E::Binary { op: naga::BinaryOperator::Add | naga::BinaryOperator::Subtract |
                naga::BinaryOperator::Multiply | naga::BinaryOperator::Divide | naga::BinaryOperator::Less |
                naga::BinaryOperator::LessEqual | naga::BinaryOperator::Greater | naga::BinaryOperator::GreaterEqual |
                naga::BinaryOperator::Equal | naga::BinaryOperator::NotEqual | naga::BinaryOperator::LogicalAnd |
                naga::BinaryOperator::LogicalOr, .. } => {},
            E::Math { fun: naga::MathFunction::Abs | naga::MathFunction::Min |
                naga::MathFunction::Max | naga::MathFunction::Clamp | naga::MathFunction::Dot | naga::MathFunction::Sqrt |
                naga::MathFunction::Normalize | naga::MathFunction::SmoothStep | naga::MathFunction::Pow |
                naga::MathFunction::Floor | naga::MathFunction::Fract | naga::MathFunction::Mix, .. } => {},
            _ => return Err("unsupported expression or external dependency"),
        }
    }
    let mut budget = 512;
    copy_block(&mut f.body, &f.expressions, map, &mut budget, 0)?;
    Ok(dst.functions.append(f, naga::Span::UNDEFINED))
}

fn isolate_group<'a>(src: &'a naga::Module, group: &Group) -> Result<(naga::Module, Selected<'a>), &'static str> {
    let mut dst = naga::Module::default();
    let mut selected = Vec::new();
    let mut map = Vec::new();
    for (handle, function) in src.functions.iter() {
        let Some(name) = function.name.as_deref().filter(|n| group.members.contains(n)) else { continue };
        if selected.iter().any(|(_, n)| *n == name) { return Err("ambiguous symbol"); }
        let copied = copy_function(src, &mut dst, function, &map)?;
        selected.push((handle, name));
        map.push((handle, copied));
    }
    if selected.is_empty() { return Err("no reachable member"); }
    Ok((dst, selected))
}

fn validator() -> naga::valid::Validator {
    // Same validation policy as Naga's process_overrides revalidation. The
    // original module was already validated against the actual device by core.
    naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all())
}

struct LibraryEntry { key: String, words: Arc<[u32]> }
static LIBRARIES: Mutex<Vec<LibraryEntry>> = Mutex::new(Vec::new());

fn library(module: &naga::Module, group: &str, names: &[&str], options: &spv::Options<'_>)
    -> Result<(Arc<[u32]>, bool), String>
{
    let mut options = options.clone();
    options.binding_map = Default::default(); // no resources in this IR
    options.debug_info = None;
    // Exact key over the restricted normalized IR and compiler policy. Disk
    // entries additionally include the executable fingerprint; this encoding
    // is never assumed to be a stable cross-compiler representation.
    if module.functions.is_empty() { return Err("empty library".into()); }
    let mut key = format!("v6|{group:?}|{}|{:?}", cache::options_key(&options), module.types);
    // Body iteration excludes source spans. Include every exported/dependency
    // function in arena order, not just the first function in the group.
    for (_, function) in module.functions.iter() {
        write!(&mut key, "|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}", function.name, function.arguments,
            function.result, function.local_variables, function.expressions, function.body.iter().collect::<Vec<_>>()).unwrap();
    }
    if key.len() > 64 * 1024 { return Err("library key too large".into()); }
    // Tiny library compile under lock: prevent duplicate cold work. Never hold
    // this lock during consumer emission, linking, or driver compilation.
    let mut cache = LIBRARIES.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(i) = cache.iter().position(|x| x.key == key) {
        let entry = cache.remove(i);
        let result = entry.words.clone();
        cache.push(entry);
        return Ok((result, true));
    }
    let disk_key = cache::library_key(&key);
    if let Some((words, _)) = disk_key.as_deref().and_then(cache::get).filter(|(w, _)| w.len() <= MAX_LIBRARY_WORDS && words::is_library(w)) {
        let words: Arc<[u32]> = words.into();
        if cache.len() == MAX_LIBRARY_ENTRIES { cache.remove(0); }
        cache.push(LibraryEntry { key, words: words.clone() });
        return Ok((words, true));
    }
    let info = validator().validate_resolved_overrides(module).map_err(|e| format!("library validate: {e}"))?;
    // No entry points: Naga emits a standalone module (with Linkage capability).
    let spv = spv::write_vec(module, &info, &options, None).map_err(|e| format!("library emit: {e}"))?;
    let words: Arc<[u32]> = words::make_linkable(&spv, names, false)?.into();
    if words.len() > MAX_LIBRARY_WORDS { return Err("library exceeds lab size limit".into()); }
    if cache.len() == MAX_LIBRARY_ENTRIES { cache.remove(0); }
    cache.push(LibraryEntry { key, words: words.clone() });
    if let Some(key) = disk_key.as_deref() { cache::put(key, &words); }
    Ok((words, false))
}

fn same_summary(a: &naga::valid::FunctionInfo, b: &naga::valid::FunctionInfo) -> bool {
    a.uniformity.non_uniform_result.is_some() == b.uniformity.non_uniform_result.is_some()
        && a.uniformity.requirements == b.uniformity.requirements
        && a.available_stages == b.available_stages && a.may_kill == b.may_kill
        && a.global_uses == b.global_uses && a.sampling_set == b.sampling_set
        && a.dual_source_blending == b.dual_source_blending
}
fn same_expression_uniformity(function: &naga::Function, a: &naga::valid::FunctionInfo, b: &naga::valid::FunctionInfo) -> bool {
    function.expressions.iter().all(|(h, _)| {
        a[h].uniformity.non_uniform_result.is_some() == b[h].uniformity.non_uniform_result.is_some()
            && a[h].uniformity.requirements == b[h].uniformity.requirements
    })
}

/// Never submit a consumer containing a stub. Only a successfully linked and
/// validated result is returned. Caller retains the original Naga module.
pub(super) fn try_compile(
    original: &naga::Module, original_info: &naga::valid::ModuleInfo, options: &spv::Options<'_>, pipeline: &spv::PipelineOptions,
) -> Option<Vec<u32>> {
    let cfg = native()?;
    let started = Instant::now();
    let attempt = || -> Result<Vec<u32>, String> {
        // Full source-debug modules may have nonsemantic debug references to
        // removed bodies. Keep them on the ordinary compiler path for now.
        if options.debug_info.is_some() { return Err("source debug info unsupported".into()); }
        let target = match options.lang_version {
            (1, 0) => 10, (1, 3) => 11, (1, 5) => 12, (1, 6) => 13,
            _ => return Err("unsupported HAL SPIR-V target".into()),
        };
        let mut selected = Vec::new();
        let mut libraries = Vec::new();
        let mut hits = 0;
        let library_start = Instant::now();
        for group in groups() {
            if !original.functions.iter().any(|(_, f)| f.name.as_deref().is_some_and(|n| group.members.contains(&n))) { continue; }
            let (isolated, members) = match isolate_group(original, group) {
                Ok(value) => value,
                Err(reason) => { eprintln!("[SPIRV LINK NATIVE] skip group={}: {reason}", group.name); continue }
            };
            let names: Vec<_> = members.iter().map(|(_, n)| *n).collect();
            let (code, hit) = library(&isolated, group.name, &names, options)?;
            if hit { hits += 1; }
            eprintln!("[SPIRV LINK NATIVE] group={} symbols={:?} reused={} words={}", group.name, names, hit, code.len());
            selected.extend(members);
            libraries.push(code);
        }
        if selected.is_empty() { return Err("no eligible library functions".into()); }
        let library_ms = library_start.elapsed().as_secs_f64() * 1000.0;
        let consumer_start = Instant::now();
        let mut consumer = original.clone();
        for &(handle, _) in &selected {
            let function = consumer.functions.get_mut(handle);
            let ty = function.result.as_ref().ok_or("missing result")?.ty;
            // A pure f32 -> vecN helper can use an argument splat. In either
            // case the temporary result is nonuniform if its argument is.
            enum Stub { Identity, Splat(naga::VectorSize), Extract }
            let (argument, stub) = if let Some(i) = function.arguments.iter().position(|a| a.ty == ty) {
                (i, Stub::Identity)
            } else if let naga::TypeInner::Vector { size, scalar } = &consumer.types[ty].inner {
                let i = function.arguments.iter().position(|a| matches!(&consumer.types[a.ty].inner,
                    naga::TypeInner::Scalar(s) if s == scalar)).ok_or("no scalar for vector stub")?;
                (i, Stub::Splat(*size))
            } else if let naga::TypeInner::Scalar(scalar) = &consumer.types[ty].inner {
                let i = function.arguments.iter().position(|a| matches!(&consumer.types[a.ty].inner,
                    naga::TypeInner::Vector { scalar: s, .. } if s == scalar)).ok_or("no vector for scalar stub")?;
                (i, Stub::Extract)
            } else { return Err("no matching argument for uniformity-preserving stub".into()); };
            function.expressions.clear();
            function.local_variables.clear();
            function.named_expressions.clear();
            let arg = function.expressions.append(E::FunctionArgument(argument as u32), naga::Span::UNDEFINED);
            let value_expr = match stub {
                Stub::Identity => None,
                Stub::Splat(size) => Some(E::Splat { size, value: arg }),
                Stub::Extract => Some(E::AccessIndex { base: arg, index: 0 }),
            };
            function.body = if let Some(expr) = value_expr {
                let old_len = function.expressions.len();
                let value = function.expressions.append(expr, naga::Span::UNDEFINED);
                naga::Block::from_vec(vec![S::Emit(function.expressions.range_from(old_len)), S::Return { value: Some(value) }])
            } else { naga::Block::from_vec(vec![S::Return { value: Some(arg) }]) };
        }
        let info = validator().validate_resolved_overrides(&consumer).map_err(|e| format!("consumer validate: {e}"))?;
        // Compare validation summaries and per-expression uniformity for
        // untouched functions/entry points. No changed access decoration is
        // acceptable as a side effect of replacing a pure helper with a stub.
        for (handle, function) in original.functions.iter() {
            let old = &original_info[handle]; let new = &info[handle];
            let stubbed = selected.iter().any(|(h, _)| *h == handle);
            if !same_summary(old, new) || (!stubbed && !same_expression_uniformity(function, old, new)) {
                return Err(format!("stub changed analysis of {:?}", function.name));
            }
        }
        for (index, entry) in original.entry_points.iter().enumerate() {
            let old = original_info.get_entry_point(index); let new = info.get_entry_point(index);
            if !same_summary(old, new) || !same_expression_uniformity(&entry.function, old, new) {
                return Err(format!("stub changed entry analysis of {}", entry.name));
            }
        }
        let validate_ms = consumer_start.elapsed().as_secs_f64() * 1000.0;
        let emit_start = Instant::now();
        let spv = spv::write_vec(&consumer, &info, options, Some(pipeline)).map_err(|e| format!("consumer emit: {e}"))?;
        let emit_ms = emit_start.elapsed().as_secs_f64() * 1000.0;
        let names: Vec<_> = selected.iter().map(|(_, n)| *n).collect();
        let imports = words::make_linkable(&spv, &names, true)?;
        let link_start = Instant::now();
        let mut ptrs = vec![imports.as_ptr()];
        let mut sizes = vec![imports.len()];
        for lib in &libraries { ptrs.push(lib.as_ptr()); sizes.push(lib.len()); }
        let mut out = core::ptr::null_mut();
        let mut len = 0;
        // SAFETY: input slices remain alive; the versioned native helper owns
        // returned allocation and validates the final module before success.
        let status = unsafe { (cfg.link)(ptrs.as_ptr(), sizes.as_ptr(), ptrs.len(), target,
            cfg.inline as u32, &mut out, &mut len) };
        let valid = status == 0 && !out.is_null() && (5..=MAX_LINKED_WORDS).contains(&len);
        let result = if valid {
            // SAFETY: successful ABI result promises len initialized words.
            Some(unsafe { core::slice::from_raw_parts(out, len) }.to_vec())
        } else { None };
        if !out.is_null() { unsafe { (cfg.free)(out) }; }
        let result = result.ok_or_else(|| format!("native linker status={status} words={len}"))?;
        if !words::is_executable(&result) { return Err("linked output retains Linkage or has no entry point".into()); }
        eprintln!("[SPIRV LINK NATIVE] success entry={} libraries={} symbols={} library_hits={} library_ms={library_ms:.3} consumer_clone_validate_ms={validate_ms:.3} consumer_emit_ms={emit_ms:.3} link_opt_validate_ms={:.3} total_ms={:.3} consumer_words={} final_words={} inline={}",
            pipeline.entry_point, libraries.len(), selected.len(), hits, link_start.elapsed().as_secs_f64()*1000.0,
            started.elapsed().as_secs_f64()*1000.0, imports.len(), result.len(), cfg.inline);
        Ok(result)
    };
    match attempt() {
        Ok(result) => Some(result),
        Err(reason) => { eprintln!("[SPIRV LINK NATIVE] fallback entry={} total_ms={:.3}: {reason}", pipeline.entry_point, started.elapsed().as_secs_f64()*1000.0); None }
    }
}
