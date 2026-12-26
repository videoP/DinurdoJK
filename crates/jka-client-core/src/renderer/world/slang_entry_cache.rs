//! Conservative dependency fingerprints for the generated BSP Slang dialect.
//!
//! This is NOT a general Slang parser. Keep every global/ABI declaration in
//! the fingerprint; only omit ordinary, unreferenced free functions (including
//! their prototypes) and known unused DJK numeric specialization inputs.
//! Unsupported preprocessing or declaration shapes fall back to the original
//! full-source key. Actual compilation always receives the original source.
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy)]
pub(super) struct Token<'a> {
    pub text: &'a str,
    pub start: usize,
    pub end: usize,
}

pub(super) fn ident(s: &str) -> bool {
    let mut b = s.bytes();
    b.next().is_some_and(|c| c.is_ascii_alphabetic() || c == b'_')
        && b.all(|c| c.is_ascii_alphanumeric() || c == b'_')
}

fn tokens(source: &str) -> Option<Vec<Token<'_>>> {
    // Line splicing runs before preprocessing/comment handling. Do not
    // approximate it in this deliberately restricted scanner.
    if source.contains("\\\n") || source.contains("\\\r\n") { return None; }
    let b = source.as_bytes();
    let mut i = 0;
    let mut out = Vec::new();
    while i < b.len() {
        let start = i;
        match b[i] {
            c if c.is_ascii_whitespace() => { i += 1; continue; }
            b'/' if b.get(i + 1) == Some(&b'/') => {
                i += 2;
                while i < b.len() && b[i] != b'\n' { i += 1; }
                continue;
            }
            b'/' if b.get(i + 1) == Some(&b'*') => {
                i += 2;
                while i + 1 < b.len() && &b[i..i+2] != b"*/" { i += 1; }
                if i + 1 >= b.len() { return None; }
                i += 2;
                continue;
            }
            b'#' => {
                while i < b.len() && b[i] != b'\n' { i += 1; }
            }
            b'"' => {
                i += 1;
                loop {
                    match *b.get(i)? {
                        b'"' => { i += 1; break; }
                        b'\\' => { i += 2; }
                        b'\n' => return None,
                        _ => i += 1,
                    }
                }
            }
            c if c.is_ascii_alphabetic() || c == b'_' => {
                i += 1;
                while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') { i += 1; }
            }
            c if c.is_ascii() && c != b'\\' && c != b'\'' => { i += 1; }
            _ => return None,
        }
        let text = source.get(start..i)?;
        // These constructs can introduce implicit calls or nonlocal semantics.
        if matches!(text, "interface" | "extension" | "operator" | "generic" |
            "import" | "module" | "using" | "typedef" | "typealias" |
            "extern" | "export" | "implementing" | "associatedtype" | "__LINE__" |
            "__FILE__" | "__COUNTER__" | "__DATE__" | "__TIME__") { return None; }
        if text.starts_with("__") { return None; }
        out.push(Token { text, start, end: i });
    }
    Some(out)
}

pub(super) fn matching(t: &[Token<'_>], start: usize, open: &str, close: &str) -> Option<usize> {
    let mut depth = 0usize;
    for (i, token) in t.iter().enumerate().skip(start) {
        if token.text.starts_with('#') { return None; }
        if token.text == open { depth += 1; }
        if token.text == close {
            depth = depth.checked_sub(1)?;
            if depth == 0 { return Some(i); }
        }
    }
    None
}

// Only the normal generated free-function form, with an optional shader
// stage attribute and return semantic. Unknown signatures are not guessed.
fn function_name<'a>(t: &[Token<'a>]) -> Option<&'a str> {
    let t = if t.first()?.text == "[" {
        if t.len() < 6 || t[1].text != "shader" || t[2].text != "(" ||
            !matches!(t[3].text, "\"vertex\"" | "\"fragment\"" | "\"compute\"") ||
            t[4].text != ")" || t[5].text != "]" { return None; }
        &t[6..]
    } else { t };
    if t.len() < 4 || !ident(t[0].text) || !ident(t[1].text) { return None; }
    // `name<T : Interface>(`: overloads share the name, as without parameters.
    let open = if t[2].text == "<" {
        let end = t.iter().position(|x| x.text == ">")?;
        if !t[3..end].iter().all(|x| ident(x.text) || matches!(x.text, ":" | ",")) { return None; }
        end + 1
    } else { 2 };
    if t.get(open)?.text != "(" { return None; }
    let close = matching(t, open, "(", ")")?;
    if t[open + 1..close].iter().any(|x| matches!(x.text, "=" | "{" | "}")) { return None; }
    let tail = &t[close+1..];
    if !tail.is_empty() && !(tail.len() == 2 && tail[0].text == ":" && ident(tail[1].text)) {
        return None;
    }
    Some(t[1].text)
}

fn directive(s: &str) -> Option<Vec<&str>> {
    if s.contains('\\') || s.contains("//") || s.contains("/*") { return None; }
    let parts: Vec<_> = s.strip_prefix('#')?.split_whitespace().collect();
    Some(parts)
}

// `namespace name { ... }`, indexed as one item. Its text may hold preprocessor
// lines, but every conditional branch has to balance its own braces: then the
// closing brace does not depend on which branches are active. Returns the end
// and the macros that can still be defined after it.
fn namespace_block<'a>(t: &[Token<'a>], start: usize) -> Option<(usize, BTreeSet<&'a str>)> {
    if !ident(t.get(start + 1)?.text) || t.get(start + 2)?.text != "{" { return None; }
    let mut depth = 0usize;
    let mut branches = Vec::new();
    let mut macros = BTreeSet::new();
    for (i, token) in t.iter().enumerate().skip(start + 2) {
        match token.text {
            "{" => depth += 1,
            "}" => {
                depth -= 1;
                if depth == 0 { return branches.is_empty().then_some((i + 1, macros)); }
            }
            "namespace" => return None,
            text if text.starts_with('#') => {
                if text.contains("/*") { return None; }
                let mut words = words(text);
                match words.next()? {
                    "if" | "ifdef" | "ifndef" => branches.push(depth),
                    "else" | "elif" => if branches.last() != Some(&depth) { return None; },
                    "endif" => if branches.pop() != Some(depth) { return None; },
                    "define" => { macros.insert(words.next()?); }
                    "undef" if branches.is_empty() => { macros.remove(words.next()?); }
                    "undef" | "error" => {}
                    _ => return None,
                }
            }
            _ => {}
        }
    }
    None
}

fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !c.is_ascii_alphanumeric() && c != '_').filter(|word| ident(word))
}

pub(super) struct Item {
    digest: [u8; 32],
    refs: BTreeSet<String>,
    pub name: Option<String>,
    pub body: bool,
    /// Range in the source's tokens.
    pub span: (usize, usize),
}

pub(super) struct Index {
    pub items: Vec<Item>,
    pub by_name: BTreeMap<String, Vec<usize>>,
    defaults: BTreeSet<String>,
    pub override_names: BTreeMap<String, String>,
    /// `#ifndef` regions indexed as active because the source never defines
    /// these. A compile that does define one has no fingerprint.
    pub guards: BTreeSet<String>,
}

pub(super) struct Fingerprint {
    pub digest: [u8; 32],
    pub defines: BTreeMap<String, String>,
}

impl Index {
    pub fn new(source: &str) -> Option<Self> {
        Self::parse(source).map(|(index, _)| index)
    }

    /// The index and the tokens its item spans refer to.
    pub fn parse(source: &str) -> Option<(Self, Vec<Token<'_>>)> {
        let t = tokens(source)?;
        let mut result = Self { items: Vec::new(), by_name: BTreeMap::new(),
            defaults: BTreeSet::new(), override_names: BTreeMap::new(), guards: BTreeSet::new() };
        let defined: BTreeSet<&str> = t.iter().filter(|token| token.text.starts_with('#'))
            .filter_map(|token| {
                let mut words = words(token.text);
                (words.next() == Some("define")).then(|| words.next()).flatten()
            }).collect();
        let mut namespace_macros = BTreeSet::new();
        let mut open_guards = 0usize;
        let mut i = 0;
        while i < t.len() {
            let start = i;
            let mut name = None;
            let mut body = false;
            let mut refs = BTreeSet::new();
            if t[i].text == "namespace" {
                let (end, macros) = namespace_block(&t, i)?;
                refs.extend(t[start..end].iter().flat_map(|token| words(token.text)).map(str::to_owned));
                // Later code can reach the block by its name or through a macro it leaves behind.
                name = Some(t[i + 1].text.to_owned());
                for text in macros {
                    result.by_name.entry(text.to_owned()).or_default().push(result.items.len());
                    namespace_macros.insert(text);
                }
                i = end;
            } else if t[i].text.starts_with('#') {
                let d = directive(t[i].text)?;
                match d.as_slice() {
                    ["ifndef", guard] if guard.starts_with("DJK_") && ident(guard) && !defined.contains(guard) => {
                        result.guards.insert((*guard).to_owned());
                        open_guards += 1;
                        i += 1;
                    }
                    ["endif"] if open_guards > 0 => {
                        open_guards -= 1;
                        i += 1;
                    }
                    ["ifndef", macro_name] if macro_name.starts_with("DJK_") && ident(macro_name) => {
                        let def = directive(t.get(i+1)?.text)?;
                        let end = directive(t.get(i+2)?.text)?;
                        if def.len() != 3 || def[0] != "define" || def[1] != *macro_name ||
                            end.as_slice() != ["endif"] ||
                            !(def[2] == "true" || def[2] == "false" ||
                              (def[2].as_bytes().first()?.is_ascii_digit() &&
                               def[2].bytes().all(|c| c.is_ascii_alphanumeric() || c == b'.'))) ||
                            !result.defaults.insert((*macro_name).to_owned()) { return None; }
                        i += 3;
                    }
                    ["define", alias, target] if ident(alias) && ident(target) && !alias.starts_with("DJK_") => {
                        // Alias could expand to a function or specialization name.
                        refs.insert((*alias).to_owned());
                        refs.insert((*target).to_owned());
                        i += 1;
                    }
                    _ => return None,
                }
            } else {
                // Find the top-level terminator, skipping nested attributes,
                // parameter lists, and array declarators.
                loop {
                    match t.get(i)?.text {
                        "(" => i = matching(&t, i, "(", ")")? + 1,
                        "[" => i = matching(&t, i, "[", "]")? + 1,
                        "{" => {
                            if let Some(n) = function_name(&t[start..i]) {
                                name = Some(n.to_owned());
                                body = true;
                                i = matching(&t, i, "{", "}")? + 1;
                                break;
                            }
                            // Only plain struct declarations and explicit global
                            // initializers may contain a non-function brace.
                            if t[start].text != "struct" && !t[start..i].iter().any(|x| x.text == "=") { return None; }
                            i = matching(&t, i, "{", "}")? + 1;
                            if t.get(i)?.text != ";" { return None; }
                            i += 1;
                            break;
                        }
                        ";" => {
                            name = function_name(&t[start..i]).map(str::to_owned);
                            i += 1;
                            break;
                        }
                        "}" | ")" | "]" | "namespace" => return None,
                        s if s.starts_with('#') => return None,
                        _ => i += 1,
                    }
                }
                let item = &t[start..i];
                // Keep the declaration in the shared source hash, but its own
                // names are not USES of the numeric specialization input.
                let override_decl = if item.len() == 7 && item[0].text == "static" &&
                    item[1].text == "const" && matches!(item[2].text, "bool" | "uint" | "int" | "float") &&
                    ident(item[3].text) && item[4].text == "=" && item[6].text == ";" &&
                    item[5].text.strip_prefix("DJK_") == Some(item[3].text) &&
                    result.defaults.contains(item[5].text) {
                    Some((item[5].text, item[3].text))
                } else { None };
                if let Some((mac, value)) = override_decl {
                    if result.override_names.insert(mac.to_owned(), value.to_owned()).is_some() { return None; }
                }
                for token in item {
                    if ident(token.text) && !override_decl.is_some_and(|(mac, value)| token.text == mac || token.text == value) {
                        refs.insert(token.text.to_owned());
                    }
                }
                // A function's own name in its signature does not matter;
                // retaining it is harmless and ensures all overloads are kept.
            }
            let digest = Sha256::digest(source.get(t[start].start..t[i-1].end)?.as_bytes()).into();
            if let Some(n) = &name { result.by_name.entry(n.clone()).or_default().push(result.items.len()); }
            result.items.push(Item { digest, refs, name, body, span: (start, i) });
        }
        // A default the block already set would ignore the compile's own value.
        if open_guards != 0 || result.defaults.iter().any(|name| namespace_macros.contains(name.as_str())) {
            return None;
        }
        Some((result, t))
    }

    pub fn fingerprint(&self, entry: &str, defines: &BTreeMap<String, String>) -> Option<Fingerprint> {
        let entries = self.by_name.get(entry)?;
        if defines.keys().any(|name| self.guards.contains(name)) { return None; }
        if !entries.iter().any(|&i| self.items[i].body) { return None; }
        let mut reachable = vec![false; self.items.len()];
        let mut todo: Vec<_> = self.items.iter().enumerate().filter_map(|(i, item)| item.name.is_none().then_some(i)).collect();
        todo.extend(entries.iter().copied());
        let mut refs = BTreeSet::new();
        while let Some(i) = todo.pop() {
            if std::mem::replace(&mut reachable[i], true) { continue; }
            for name in &self.items[i].refs {
                if refs.insert(name.as_str()) {
                    if let Some(overloads) = self.by_name.get(name) { todo.extend(overloads.iter().copied()); }
                }
            }
        }
        let mut hash = Sha256::new();
        hash.update(b"dinurdojk/slang-entry-dependencies-v1\0");
        // Preserve declaration order; no dependence on offsets in the original
        // file. Every retained declaration/body is hashed byte-for-byte.
        for (i, item) in self.items.iter().enumerate() {
            if reachable[i] { hash.update(item.digest); }
        }
        let defines = defines.iter().filter(|(name, _)| {
            self.override_names.get(*name).is_none_or(|value| refs.contains(name.as_str()) || refs.contains(value.as_str()))
        }).map(|(name, value)| (name.clone(), value.clone())).collect();
        Some(Fingerprint { digest: hash.finalize().into(), defines })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fp(s: &str, entry: &str, value: &str) -> Fingerprint {
        Index::new(s).unwrap().fingerprint(entry, &BTreeMap::from([("DJK_LIT".into(), value.into())])).unwrap()
    }
    const S: &str = "#ifndef DJK_LIT\n#define DJK_LIT false\n#endif\nstatic const bool LIT = DJK_LIT;\nstruct ABI { float x; };\nfloat helper(float x);\nfloat helper(float x) { return x + 1.0; }\nfloat helper(int x) { return float(x); }\nfloat sunlight(float x) { return LIT ? helper(x) : x; }\n[shader(\"fragment\")] float fs_main(float x) : SV_Target0 { return sunlight(x); }\n[shader(\"vertex\")] float vs_main(float x) : SV_Position { return x; }";
    #[test]
    fn isolated_body_and_define() {
        let edited = S.replace("x + 1.0", "x + 2.0");
        assert_eq!(fp(S, "vs_main", "true").digest, fp(&edited, "vs_main", "false").digest);
        assert_ne!(fp(S, "fs_main", "true").digest, fp(&edited, "fs_main", "true").digest);
        assert!(fp(S, "vs_main", "true").defines.is_empty());
        assert_eq!(fp(S, "fs_main", "true").defines.len(), 1);
        let overload = S.replace("return float(x)", "return float(x) + 1.0");
        assert_ne!(fp(S, "fs_main", "true").digest, fp(&overload, "fs_main", "true").digest);
        let abi = S.replace("float x; };", "float2 x; };");
        assert_ne!(fp(S, "vs_main", "true").digest, fp(&abi, "vs_main", "true").digest);
    }
    #[test]
    fn ordinary_world_template_is_indexable() {
        let compat = include_str!(concat!(env!("DJK_SHADER_DIR"), "/djk_slang/bsp/full_compat.slang"));
        let template = include_str!(concat!(env!("DJK_SHADER_DIR"), "/djk_slang/bsp/full_lean_public.slang"));
        assert!(Index::new(&template.replace("#include \"full_compat.slang\"", compat)).is_some());
    }
    #[test]
    fn bsp_sunlight_edit_does_not_invalidate_unrelated_stages() {
        let template = include_str!(concat!(env!("DJK_SHADER_DIR"), "/djk_slang/bsp/full_lean_public.slang"));
        let source = template.replace("#include \"full_compat.slang\"",
            include_str!(concat!(env!("DJK_SHADER_DIR"), "/djk_slang/bsp/full_compat.slang")));
        // Edit inside a real sunlight helper, not its signature or shared ABI.
        let anchor = "float3 shade_composed_sun(float3 lightmap, float flux, VertexOut input) {";
        assert!(source.contains(anchor));
        let edited = source.replacen(anchor, &format!("{anchor}\n/* fingerprint regression fixture */"), 1);
        let before = Index::new(&source).unwrap();
        let after = Index::new(&edited).unwrap();
        let defines = BTreeMap::new();
        for entry in ["vs_main_legacy", "fs_legacy_fog_pass", "fs_legacy_dlight_pass"] {
            assert_eq!(before.fingerprint(entry, &defines).unwrap().digest,
                after.fingerprint(entry, &defines).unwrap().digest, "{entry}");
        }
        assert_ne!(before.fingerprint("fs_main", &defines).unwrap().digest,
            after.fingerprint("fs_main", &defines).unwrap().digest);
    }
    #[test]
    fn namespace_counts_only_for_entries_that_reach_it() {
        let source = S.replace("struct ABI", "namespace host {\n#define SCALE 2.0\n#ifndef HOOK\nfloat pick(float x) { return x; }\n#else\nfloat pick(float x) { return 0.0; }\n#endif\n#undef SCALE\n#define KEPT 3.0\n}\nstruct ABI")
            .replace("return sunlight(x); }", "return host::pick(sunlight(x)); }");
        let edited = source.replace("return 0.0;", "return 1.0;");
        assert_ne!(source, edited);
        assert_eq!(fp(&source, "vs_main", "true").digest, fp(&edited, "vs_main", "true").digest);
        assert_ne!(fp(&source, "fs_main", "true").digest, fp(&edited, "fs_main", "true").digest);
        // A macro the block leaves defined is a use of the block; an undefined one is not.
        let kept = |s: &str| s.replace("SV_Position { return x; }", "SV_Position { return x * KEPT; }");
        assert_ne!(fp(&kept(&source), "vs_main", "true").digest, fp(&kept(&edited), "vs_main", "true").digest);
        assert!(Index::new("namespace n {\n#if A\nfloat f() {\n#else\nfloat g() {\n#endif\nreturn 1.0; }\n}").is_none());
    }
    #[test]
    fn undefined_guard_region_is_active_until_a_compile_defines_it() {
        let source = S.replace("struct ABI", "#ifndef DJK_NO_MELT\nfloat melt(float x) { return x; }\n#endif\nstruct ABI");
        let edited = source.replace("melt(float x) { return x; }", "melt(float x) { return x + 1.0; }");
        assert_eq!(fp(&source, "vs_main", "true").digest, fp(&edited, "vs_main", "true").digest);
        let index = Index::new(&source).unwrap();
        assert!(index.fingerprint("vs_main", &BTreeMap::from([("DJK_NO_MELT".into(), "true".into())])).is_none());
        assert!(Index::new("#ifndef DJK_NO_MELT\nfloat f(float x) { return x; }").is_none());
    }
    #[test]
    fn unsupported_source_falls_back() {
        assert!(Index::new("#define F(x) x\nfloat f() { return F(1); }").is_none());
        assert!(Index::new("float f() {\n#if FOO\nreturn 1;\n#endif\n}").is_none());
        assert!(Index::new("extension X { float f() { return 1; } }").is_none());
    }
}
