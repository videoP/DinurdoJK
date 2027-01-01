//! Build-time route selection for the shared BSP surface algorithm.
//! No shader preprocessing directives, runtime selectors or private source in
//! the public repository. Both jka-client and jka-ninja use this same emitter.
use std::{collections::BTreeMap, fs, io, path::Path};

const MARKER: &str = "#include \"djk_surface/bsp_surface_family.slang\"";
const HOOK: &str = "// @djk-private-before-sun";
/// Helpers shared with other shader families.
const WEATHER_LIGHT: &str = "#include \"weather_light.slang\"";
const WEATHER_GLASS: &str = "#include \"weather_glass.slang\"";
const SEABED: &str = "#include \"seabed.slang\"";
const DEEP_SNOW: &str = "#include \"deep_snow.slang\"";

fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

struct Route { enhanced: bool, generated: bool, explicit_lightmap: bool, private: bool }
impl Route {
    fn from_path(path: &Path) -> io::Result<Self> {
        let stem = path.file_stem().and_then(|s| s.to_str()).ok_or_else(|| invalid("invalid BSP filename"))?;
        let (name, private) = if let Some(s) = stem.strip_suffix("_private") { (s, true) }
            else if let Some(s) = stem.strip_suffix("_public") { (s, false) }
            else { return Err(invalid(format!("unknown surface template {stem}"))); };
        let (enhanced, generated, explicit_lightmap) = match name {
            "full_encoded" => (true,false,true),
            "full_lean" | "rt_lean_glass" | "rt_lean_scalar" => (false,false,true),
            "full_generated_basic" | "full_generated_enhanced" => (false,true,false),
            _ => return Err(invalid(format!("unknown surface route {name}"))),
        };
        Ok(Self { enhanced, generated, explicit_lightmap, private })
    }
    fn flag(&self, flag: &str) -> io::Result<bool> {
        Ok(match flag {
            "enhanced" => self.enhanced, "lean" => !self.enhanced,
            "generated" => self.generated,
            "explicit_lightmap" => self.explicit_lightmap, "private" => self.private,
            _ => return Err(invalid(format!("unknown BSP surface selector {flag}"))),
        })
    }
}

fn render(module: &str, route: &Route, private_hook: Option<&Path>, path: &Path) -> io::Result<String> {
    let mut result = String::with_capacity(module.len());
    // (parent active, predicate, saw else)
    let mut stack: Vec<(bool, bool, bool)> = Vec::new();
    let mut active = true;
    let mut hooks = 0;
    for line in module.split_inclusive('\n') {
        let directive = line.trim_end_matches(['\r','\n']);
        if let Some(flag) = directive.strip_prefix("// @djk-if ") {
            let selected = route.flag(flag)?;
            stack.push((active, selected, false));
            active = active && selected;
        } else if directive == "// @djk-else" {
            let frame = stack.last_mut().ok_or_else(|| invalid("unmatched BSP surface else"))?;
            if frame.2 { return Err(invalid("duplicate BSP surface else")); }
            frame.2 = true;
            active = frame.0 && !frame.1;
        } else if directive == "// @djk-endif" {
            active = stack.pop().ok_or_else(|| invalid("unmatched BSP surface endif"))?.0;
        } else if directive == HOOK {
            if active {
                if !route.private || !route.enhanced { return Err(invalid("private hook selected by public or lean route")); }
                hooks += 1;
                let path = private_hook.ok_or_else(|| invalid("private BSP GI hook is missing"))?;
                let body = fs::read_to_string(path)?.replace("\r\n", "\n");
                if body.is_empty() || !body.ends_with('\n') || body.contains("@djk-") || body.contains('#') {
                    return Err(invalid("invalid private BSP GI hook"));
                }
                result.push_str(&body);
            }
        } else if directive == WEATHER_LIGHT || directive == WEATHER_GLASS || directive == SEABED || directive == DEEP_SNOW {
            if active {
                let name = match directive {
                    WEATHER_LIGHT => "weather_light.slang",
                    WEATHER_GLASS => "weather_glass.slang",
                    SEABED => "seabed.slang",
                    _ => "deep_snow.slang",
                };
                result.push_str(&fs::read_to_string(path.with_file_name(name))?.replace("\r\n", "\n"));
            }
        } else if directive.trim_start().starts_with("// @djk-") || directive.trim_start().starts_with('#') {
            return Err(invalid(format!("unknown BSP surface directive {directive}")));
        } else if active { result.push_str(line); }
    }
    if !stack.is_empty() || hooks != (if route.private && route.enhanced { 1 } else { 0 }) || !result.ends_with('\n') {
        return Err(invalid("invalid BSP surface module or hook count"));
    }
    Ok(result)
}

const RELIGHT_MARKER: &str = "#include \"djk_relight/bsp_light_surface_family.slang\"";

fn relight_sections(path: &Path) -> io::Result<BTreeMap<String, String>> {
    let mut sections = BTreeMap::new();
    let mut current: Option<(String, String)> = None;
    let text = fs::read_to_string(path)?.replace("\r\n", "\n");
    for line in text.split_inclusive('\n') {
        let directive = line.trim_end_matches('\n');
        if let Some(name) = directive.strip_prefix("// @djk-section ") {
            if current.is_some() || name.is_empty() || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') || sections.contains_key(name) {
                return Err(invalid("invalid private relight section"));
            }
            current = Some((name.to_owned(), String::new()));
        } else if directive == "// @djk-endsection" {
            let (name, body) = current.take().ok_or_else(|| invalid("unmatched private relight section end"))?;
            sections.insert(name, body);
        } else if directive.trim_start().starts_with("// @djk-") || directive.trim_start().starts_with('#') {
            return Err(invalid("unexpected private relight directive"));
        } else if let Some((_, body)) = current.as_mut() {
            body.push_str(line);
        } else if !directive.trim().is_empty() && !directive.trim_start().starts_with("//") {
            return Err(invalid("private relight source outside section"));
        }
    }
    if current.is_some() { return Err(invalid("unterminated private relight section")); }
    Ok(sections)
}

fn render_relight(module: &str, private: bool, policy: Option<&Path>) -> io::Result<String> {
    let mut sections = if private { relight_sections(policy.ok_or_else(|| invalid("missing private relight policy"))?)? } else { BTreeMap::new() };
    let mut result = String::new();
    let mut state = 0; // common, expecting public marker, public alternative
    for line in module.split_inclusive('\n') {
        let directive = line.trim_end_matches('\n');
        if let Some(name) = directive.strip_prefix("// @djk-relight-private ") {
            if state != 0 { return Err(invalid("nested relight policy")); }
            if private { result.push_str(&sections.remove(name).ok_or_else(|| invalid(format!("missing private relight section {name}")))?); }
            state = 1;
        } else if directive == "// @djk-relight-public" {
            if state != 1 { return Err(invalid("unexpected public relight alternative")); }
            state = 2;
        } else if directive == "// @djk-relight-end" {
            if state != 2 { return Err(invalid("unexpected relight end")); }
            state = 0;
        } else if state == 1 || directive.trim_start().starts_with("// @djk-") || directive.trim_start().starts_with('#') {
            return Err(invalid("unexpected relight directive or source"));
        } else if state == 0 || !private { result.push_str(line); }
    }
    if state != 0 || !sections.is_empty() || !result.ends_with('\n') { return Err(invalid("invalid or unused relight policy")); }
    Ok(result)
}

/// Expand the surface and relight slots before existing host source composition.
/// Untouched/older templates are returned unchanged for mixed-checkout safety.
pub fn expand(source: &str, template: &Path, module: &Path, private_hook: Option<&Path>) -> io::Result<String> {
    if !source.contains("djk_surface/") && !source.contains("djk_relight/") { return Ok(source.to_owned()); }
    let route = Route::from_path(template)?;
    let rendered = if source.contains("djk_surface/") {
        let body = fs::read_to_string(module)?.replace("\r\n", "\n");
        render(&body, &route, private_hook, module)?
    } else { String::new() };
    let relight = if source.contains("djk_relight/") {
        let body = fs::read_to_string(module.with_file_name("bsp_light_surface_family.slang"))?.replace("\r\n", "\n");
        let policy = private_hook.map(|p| p.with_file_name("ninja_relight_policy.slang"));
        render_relight(&body, route.private, policy.as_deref())?
    } else { String::new() };
    let mut result = String::with_capacity(source.len()+rendered.len());
    let mut slots = 0;
    let mut relight_slots = 0;
    for line in source.split_inclusive('\n') {
        if line.trim_end_matches(['\r','\n']) == MARKER && line.ends_with('\n') {
            slots += 1;
            if line.ends_with("\r\n") { result.push_str(&rendered.replace('\n', "\r\n")); }
            else { result.push_str(&rendered); }
        } else if line.trim_end_matches(['\r','\n']) == RELIGHT_MARKER && line.ends_with('\n') {
            relight_slots += 1;
            if line.ends_with("\r\n") { result.push_str(&relight.replace('\n', "\r\n")); }
            else { result.push_str(&relight); }
        } else if line.contains("djk_surface/") || line.contains("djk_relight/") { return Err(invalid("malformed BSP family include")); }
        else { result.push_str(line); }
    }
    if slots != (if source.contains("djk_surface/") { 1 } else { 0 }) || relight_slots != (if source.contains("djk_relight/") { 1 } else { 0 }) { return Err(invalid("expected exactly one slot per BSP family")); }
    Ok(result)
}
