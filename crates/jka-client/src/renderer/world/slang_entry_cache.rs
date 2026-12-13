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
struct Token<'a> {
    text: &'a str,
    start: usize,
    end: usize,
}

fn ident(s: &str) -> bool {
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
            "namespace" | "import" | "module" | "using" | "typedef" | "typealias" |
            "extern" | "export" | "implementing" | "associatedtype" | "__LINE__" |
            "__FILE__" | "__COUNTER__" | "__DATE__" | "__TIME__") { return None; }
        if text.starts_with("__") { return None; }
        out.push(Token { text, start, end: i });
    }
    Some(out)
}

fn matching(t: &[Token<'_>], start: usize, open: &str, close: &str) -> Option<usize> {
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
    if t.len() < 4 || !ident(t[0].text) || !ident(t[1].text) || t[2].text != "(" { return None; }
    let close = matching(t, 2, "(", ")")?;
    if t[3..close].iter().any(|x| matches!(x.text, "=" | "{" | "}")) { return None; }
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

struct Item {
    digest: [u8; 32],
    refs: BTreeSet<String>,
    name: Option<String>,
    body: bool,
}

pub(super) struct Index {
    items: Vec<Item>,
    by_name: BTreeMap<String, Vec<usize>>,
    defaults: BTreeSet<String>,
    override_names: BTreeMap<String, String>,
}

pub(super) struct Fingerprint {
    pub digest: [u8; 32],
    pub defines: BTreeMap<String, String>,
}

impl Index {
    pub fn new(source: &str) -> Option<Self> {
        let t = tokens(source)?;
        let mut result = Self { items: Vec::new(), by_name: BTreeMap::new(),
            defaults: BTreeSet::new(), override_names: BTreeMap::new() };
        let mut i = 0;
        while i < t.len() {
            let start = i;
            let mut name = None;
            let mut body = false;
            let mut refs = BTreeSet::new();
            if t[i].text.starts_with('#') {
                let d = directive(t[i].text)?;
                match d.as_slice() {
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
                        "}" | ")" | "]" => return None,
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
            result.items.push(Item { digest, refs, name, body });
        }
        Some(result)
    }

    pub fn fingerprint(&self, entry: &str, defines: &BTreeMap<String, String>) -> Option<Fingerprint> {
        let entries = self.by_name.get(entry)?;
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
    fn enhanced_bsp_sunlight_edit_does_not_invalidate_unrelated_stages() {
        let template = include_str!(concat!(env!("OUT_DIR"), "/djk_slang/bsp/full_enhanced_public.slang"));
        let source = template.replace("#include \"full_compat.slang\"",
            include_str!(concat!(env!("OUT_DIR"), "/djk_slang/bsp/full_compat.slang")));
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
    fn unsupported_source_falls_back() {
        assert!(Index::new("#define F(x) x\nfloat f() { return F(1); }").is_none());
        assert!(Index::new("float f() {\n#if FOO\nreturn 1;\n#endif\n}").is_none());
        assert!(Index::new("extension X { float f() { return 1; } }").is_none());
    }
}
