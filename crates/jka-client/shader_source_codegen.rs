//! Expand shared WGSL source sections at build time, retaining their original
//! declaration positions. No runtime file access, parsing or composition cost.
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
        let template = src.join(relative);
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
