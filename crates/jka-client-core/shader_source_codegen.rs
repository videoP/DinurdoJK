//! Expand shared WGSL source sections at build time, retaining their original
//! declaration positions. No runtime file access, parsing or composition cost.
#[path = "bsp_surface_codegen.rs"]
mod bsp_surface_codegen;

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{self, ErrorKind},
    path::{Component, Path},
};

const INCLUDE: &str = "// @djk-include ";
const SECTION: &str = "// @djk-section ";
const END_SECTION: &str = "// @djk-endsection";

fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(ErrorKind::InvalidData, message.into())
}

fn relative_wgsl(name: &str) -> io::Result<&Path> {
    // The manifest and directives use portable slash-separated relative paths.
    let path = Path::new(name);
    if name.contains(['\\', ':'])
        || name.split('/').any(|part| part.is_empty() || part == "." || part == "..")
        || path.components().any(|part| !matches!(part, Component::Normal(_)))
        || path.extension().and_then(|ext| ext.to_str()) != Some("wgsl")
    {
        return Err(invalid(format!("invalid shader path: {name:?}")));
    }
    Ok(path)
}

fn section_name(name: &str) -> bool {
    !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

fn read_sections(path: &Path) -> io::Result<BTreeMap<String, String>> {
    let text = fs::read_to_string(path)?.replace("\r\n", "\n");
    let mut sections = BTreeMap::new();
    let mut current: Option<(String, String)> = None;
    for (index, line) in text.split_inclusive('\n').enumerate() {
        let directive = line.trim_end_matches('\n');
        let bad = |message: &str| invalid(format!("{}:{}: {message}", path.display(), index + 1));
        if let Some(name) = directive.strip_prefix(SECTION) {
            if current.is_some() || !section_name(name) || sections.contains_key(name) {
                return Err(bad("nested, invalid or duplicate section"));
            }
            current = Some((name.to_owned(), String::new()));
        } else if directive == END_SECTION {
            let (name, body) = current.take().ok_or_else(|| bad("unmatched endsection"))?;
            if body.is_empty() || !body.ends_with('\n') {
                return Err(bad("section must contain at least one complete line"));
            }
            sections.insert(name, body);
        } else if directive.trim_start().starts_with("// @djk-") {
            return Err(bad("unexpected directive; sections cannot contain nested includes"));
        } else if let Some((_, body)) = current.as_mut() {
            body.push_str(line);
        } else if !directive.trim().is_empty() && !directive.trim_start().starts_with("//") {
            return Err(bad("WGSL outside a named section"));
        }
    }
    if current.is_some() {
        return Err(invalid(format!("{}: unterminated section", path.display())));
    }
    Ok(sections)
}

fn expand(
    source: &str,
    template: &Path,
    library: &Path,
    modules: &mut BTreeMap<String, BTreeMap<String, String>>,
) -> io::Result<String> {
    let mut result = String::with_capacity(source.len());
    let mut included = BTreeSet::new();
    for (index, line) in source.split_inclusive('\n').enumerate() {
        let directive = line.trim_end_matches(['\r', '\n']);
        let bad = |message: &str| invalid(format!("{}:{}: {message}", template.display(), index + 1));
        if let Some(reference) = directive.strip_prefix(INCLUDE) {
            let (module, name) = reference.split_once('#').ok_or_else(|| bad("expected module.wgsl#section"))?;
            if !section_name(name) || !included.insert(reference) {
                return Err(bad("invalid or repeated section reference"));
            }
            if !modules.contains_key(module) {
                let path = library.join(relative_wgsl(module)?);
                modules.insert(module.to_owned(), read_sections(&path).map_err(|err| {
                    bad(&format!("could not load {}: {err}", path.display()))
                })?);
            }
            let body = modules.get(module).and_then(|m| m.get(name))
                .ok_or_else(|| bad(&format!("unknown section {reference}")))?;
            // Preserve the include line's newline convention, including in mixed-
            // newline templates. All sections contain complete LF-normalized lines.
            if line.ends_with("\r\n") {
                result.push_str(&body.replace('\n', "\r\n"));
            } else if line.ends_with('\n') {
                result.push_str(body);
            } else {
                return Err(bad("include must end with a newline"));
            }
        } else if directive.trim_start().starts_with("// @djk-") {
            return Err(bad("unexpected shader directive"));
        } else {
            result.push_str(line);
        }
    }
    if included.is_empty() {
        return Err(invalid(format!("{}: listed template has no includes", template.display())));
    }
    Ok(result)
}

pub fn generate(crate_root: &Path, output: &Path) -> io::Result<()> {
    let src = crate_root.join("src");
    let library = src.join("shader_modules");
    let manifest = fs::read_to_string(library.join("manifest.txt"))?;
    let mut modules = BTreeMap::new();
    let mut templates = BTreeSet::new();
    for line in manifest.lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let relative = relative_wgsl(line)?;
        if line.starts_with("shader_modules/") || !templates.insert(line) {
            return Err(invalid(format!("invalid or duplicate template: {line}")));
        }
        // Templates live beside the module that uses them, in any layer crate.
        let template = [src.clone(), crate_root.join("../jka-client-game/src")]
            .iter().map(|root| root.join(relative)).find(|path| path.is_file()).unwrap_or_else(|| src.join(relative));
        let original = fs::read_to_string(&template)?;
        let expanded = expand(&original, &template, &library, &mut modules)?;
        let destination = output.join(relative);
        fs::create_dir_all(destination.parent().expect("generated shader parent"))?;
        // Avoid unnecessary output timestamp changes on unrelated Rust edits.
        if fs::read(&destination).ok().as_deref() != Some(expanded.as_bytes()) {
            fs::write(destination, expanded.as_bytes())?;
        }
    }
    if templates.is_empty() {
        return Err(invalid("empty shader source manifest"));
    }
    Ok(())
}


/// Expand only the shared Slang storage includes before runtime source splices,
/// fingerprints and compilation. Real compiler includes stay at template level.
fn expand_slang(
    source: &str,
    template: &Path,
    directory: &Path,
    nested: bool,
    fragments: &mut BTreeMap<String, String>,
    active: &mut BTreeSet<String>,
) -> io::Result<String> {
    let mut result = String::with_capacity(source.len());
    for (index, line) in source.split_inclusive('\n').enumerate() {
        let directive = line.trim_end_matches(['\r', '\n']);
        let bad = |message: &str| invalid(format!("{}:{}: {message}", template.display(), index + 1));
        // Allow the BSP/model host adapter to reuse the live Tidewater hook library,
        // not a fork. Public and private expansion both use the public host directory.
        if nested && directive == "#include \"tidewater_shared/tw_receiver_host.slang\"" {
            let root = directory.parent().and_then(Path::parent)
                .ok_or_else(|| bad("missing Slang family root"))?;
            let shared = root.join("tidewater/djk_shared");
            let include = "#include \"tw_receiver_host.slang\"\n";
            let body = expand_slang(include, template, &shared, true,
                &mut BTreeMap::new(), &mut BTreeSet::new())?;
            if line.ends_with("\r\n") { result.push_str(&body.replace('\n', "\r\n")); }
            else { result.push_str(&body); }
            continue;
        }
        let prefix = if nested { "#include \"" } else { "#include \"djk_shared/" };
        if let Some(reference) = directive.strip_prefix(prefix) {
            let name = reference.strip_suffix('"').ok_or_else(|| bad("invalid shared Slang include"))?;
            let stem = name.strip_suffix(".slang").ok_or_else(|| bad("expected .slang fragment"))?;
            if !section_name(stem) || !line.ends_with('\n') {
                return Err(bad("invalid shared Slang fragment name or newline"));
            }
            if !fragments.contains_key(name) {
                if !active.insert(name.to_owned()) {
                    return Err(bad("cyclic shared Slang include"));
                }
                // Post/SSR and the BSP material must decode the same height pages; bakes,
                // models and the BSP material must apply the same weather light and microshadows.
                let path = if matches!(name, "weather_cover.slang" | "weather_column.slang" | "weather_light.slang" | "weather_glass.slang" | "micro_shadow.slang") {
                    directory.parent().and_then(Path::parent)
                        .ok_or_else(|| bad("missing Slang family root"))?
                        .join("bsp/djk_shared").join(name)
                } else if matches!(name, "tw_water_grade.slang" | "map_grade.slang" | "water_caustic_light.slang") {
                    // The water, the map's light and the models take the same Ponlai grade; the map and
                    // the models the same caustics.
                    directory.parent().and_then(Path::parent)
                        .ok_or_else(|| bad("missing Slang family root"))?
                        .join("tidewater/djk_shared").join(name)
                } else if name == "interface__vanilla_sky_gain_b67afca62c8f.slang" {
                    // The models take the lightmaps' sky gain.
                    directory.parent().and_then(Path::parent)
                        .ok_or_else(|| bad("missing Slang family root"))?
                        .join("passes/djk_shared").join(name)
                } else {
                    directory.join(name)
                };
                let body = fs::read_to_string(&path)?.replace("\r\n", "\n");
                if body.contains('\r') || !body.ends_with('\n') {
                    return Err(bad(&format!("invalid shared Slang fragment: {}", path.display())));
                }
                let expanded = expand_slang(&body, &path, directory, true, fragments, active)?;
                active.remove(name);
                fragments.insert(name.to_owned(), expanded);
            }
            let body = &fragments[name];
            if line.ends_with("\r\n") {
                result.push_str(&body.replace('\n', "\r\n"));
            } else {
                result.push_str(body);
            }
        } else if line.contains("#include \"djk_shared/") || (nested && line.contains("#include")) {
            return Err(bad("malformed shared Slang include"));
        } else {
            result.push_str(line);
        }
    }
    Ok(result)
}

/// Private templates may reuse named public helpers, or their own local
/// helpers. Both use the same validated recursive expansion as public shaders.
pub fn expand_ninja_helpers(source: &str, template: &Path, public: &Path, private: &Path) -> io::Result<String> {
    let mut out = String::with_capacity(source.len());
    let mut public_cache = BTreeMap::new();
    let mut private_cache = BTreeMap::new();
    for line in source.split_inclusive('\n') {
        if let Some(rest) = line.strip_prefix("#include \"djk_public/") {
            let include = format!("#include \"djk_shared/{rest}");
            out.push_str(&expand_slang(&include, template, public, false, &mut public_cache, &mut BTreeSet::new())?);
        } else if line.contains("djk_public/") {
            return Err(invalid("malformed public BSP helper reference"));
        } else {
            out.push_str(&expand_slang(line, template, private, false, &mut private_cache, &mut BTreeSet::new())?);
        }
    }
    // Older private BSP templates inline the whole rain-shadow sampler.
    // Replace that definition at the same boundary as the public include.
    let start = "float4 weather_shelter_load(Texture2D<float4> field, int2 texel) {";
    if let Some(begin) = out.find(start) {
        let block = &out[begin..];
        let sampler = block.find("WeatherField weather_sample_field(")
            .ok_or_else(|| invalid("missing Ninja weather sampler"))?;
        let end = block[sampler..].find("\n}")
            .ok_or_else(|| invalid("unterminated Ninja weather sampler"))?;
        let shared = expand_slang("#include \"weather_cover.slang\"\n", template, public,
            true, &mut public_cache, &mut BTreeSet::new())?;
        out.replace_range(begin..begin + sampler + end + 2, &shared);
    }
    Ok(out)
}

/// A preprocessor line inside a function of a world template. The runtime then cannot index the
/// template (slang_entry_cache.rs, slang_reduce.rs): every setting and every material flag gets
/// a compile of its own, with nothing but slow loads to show for it.
fn directive_in_function(source: &str) -> Option<&str> {
    let (mut depth, mut namespace) = (0i32, false);
    for line in source.lines().map(str::trim_start) {
        if line.starts_with('#') {
            // `without_conditionals` (slang_world.rs) resolves the DJK_WP03 ones first.
            let closes = line.starts_with("#else") || line.starts_with("#endif");
            if depth > 0 && !namespace && !closes && !line.contains("DJK_WP03_") { return Some(line); }
            continue;
        }
        let code = line.split("//").next().unwrap_or_default();
        if depth == 0 { namespace = code.starts_with("namespace "); }
        depth += code.matches('{').count() as i32 - code.matches('}').count() as i32;
    }
    None
}

/// Emit only runtime-facing families; composed offline water/sky candidates
/// do not enter the game binary or normal build. No compiler is invoked here.
pub fn generate_slang(crate_root: &Path, output: &Path) -> io::Result<()> {
    const FAMILIES: &[&str] = &["bsp", "models", "effects", "lighting", "passes", "post_ui", "sky_weather", "tidewater"];
    for family in FAMILIES {
        let library = crate_root.join("src/shader_modules/slang").join(family);
        let directory = library.join("djk_shared");
        let destination = output.join(family);
        fs::create_dir_all(&destination)?;
        let mut fragments = BTreeMap::new();
        for entry in fs::read_dir(&library)? {
            let template = entry?.path();
            if template.extension().and_then(|ext| ext.to_str()) != Some("slang") || !template.is_file() {
                continue;
            }
            let source = fs::read_to_string(&template)?;
            let source = bsp_surface_codegen::expand(&source, &template, &directory.join("bsp_surface_family.slang"), None)?;
            let expanded = expand_slang(&source, &template, &directory, false, &mut fragments, &mut BTreeSet::new())?;
            if *family == "bsp" {
                if let Some(line) = directive_in_function(&expanded) {
                    return Err(invalid(&format!("{}: `{line}` is inside a function; put it around the whole \
                        function, or no world shader can be shared between settings", template.display())));
                }
            }
            let path = destination.join(template.file_name().expect("shader filename"));
            if fs::read(&path).ok().as_deref() != Some(expanded.as_bytes()) {
                fs::write(path, expanded.as_bytes())?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod slang_tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn nested_storage_expansion_preserves_external_include_and_crlf() -> io::Result<()> {
        let dir = std::env::temp_dir().join(format!("djk-slang-test-{}-{}", std::process::id(), SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));
        fs::create_dir_all(&dir)?;
        let result = (|| -> io::Result<()> {
            fs::write(dir.join("leaf.slang"), "float leaf;\n")?;
            fs::write(dir.join("module.slang"), "float head;\n#include \"leaf.slang\"\n")?;
            let source = "#include \"real_compat.slang\"\r\n#include \"djk_shared/module.slang\"\r\nfloat tail;\r\n";
            let mut cache = BTreeMap::new();
            let actual = expand_slang(source, Path::new("shader.slang"), &dir, false, &mut cache, &mut BTreeSet::new())?;
            assert_eq!(actual, "#include \"real_compat.slang\"\r\nfloat head;\r\nfloat leaf;\r\nfloat tail;\r\n");
            fs::write(dir.join("a.slang"), "#include \"b.slang\"\n")?;
            fs::write(dir.join("b.slang"), "#include \"a.slang\"\n")?;
            assert!(expand_slang("#include \"djk_shared/a.slang\"\n", Path::new("shader.slang"), &dir, false, &mut cache, &mut BTreeSet::new()).is_err());
            assert!(expand_slang("#include \"djk_shared/../outside.slang\"\n", Path::new("shader.slang"), &dir, false, &mut cache, &mut BTreeSet::new()).is_err());
            Ok(())
        })();
        let cleanup = fs::remove_dir_all(dir);
        result.and(cleanup)
    }
}
