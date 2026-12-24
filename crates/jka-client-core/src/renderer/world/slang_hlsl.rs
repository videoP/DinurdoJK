//! Slang source to HLSL that wgpu's DX12 layouts accept, without Naga.
//!
//! `number_resources` prepares the Slang source: every `vk::binding(b, g)`
//! also gets `register(xb, spaceg)` and every `vk::location(n)` the semantic
//! `LOCn` that wgpu uses for vertex attributes. `adapt` then takes the HLSL
//! Slang prints for one entry and
//! - refuses what this route cannot carry, and uniforms that DX12 would lay out
//!   differently from the std140 data the client uploads;
//! - turns typed storage buffers into byte-addressed ones (`slang_hlsl_storage.rs`);
//! - wraps a vertex or fragment entry in one whose interface is flat, ordered
//!   and named as the Naga backend does it, so either kind of stage can be
//!   paired with the other.
//!
//! The registers stay source numbers. The vendored wgpu-hal maps them to the
//! pipeline's layout (`dx12/logical_hlsl.rs`). An `Err` is a reason to use the
//! Naga bridge for the stage; nothing here guesses.
//!
//! Only std, so the file also compiles alone for the offline shader sweep.
use std::fmt::Write as _;

#[path = "slang_hlsl_storage.rs"]
mod storage;

/// Changes with the output of this file; part of the HLSL cache key.
pub const VERSION: u32 = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Io { Vertex, Fragment, Compute }

fn ident(c: char) -> bool { c.is_ascii_alphanumeric() || c == '_' }

/// Byte offset of the first standalone `word` at or after `from`.
fn find_word(text: &str, word: &str, mut from: usize) -> Option<usize> {
    while let Some(at) = text.get(from..)?.find(word).map(|at| at + from) {
        let end = at + word.len();
        if !text[..at].chars().next_back().is_some_and(ident) && !text[end..].chars().next().is_some_and(ident) {
            return Some(at);
        }
        from = end;
    }
    None
}

fn in_line_comment(text: &str, at: usize) -> bool {
    let line = text[..at].rfind('\n').map_or(0, |n| n + 1);
    text[line..at].contains("//")
}

fn register_class(declaration: &str) -> Option<char> {
    declaration.split(|c| !ident(c)).find_map(|word| Some(match word {
        "cbuffer" | "ConstantBuffer" => 'b',
        "SamplerState" | "SamplerComparisonState" => 's',
        "StructuredBuffer" | "ByteAddressBuffer" | "Buffer" | "tbuffer" | "RaytracingAccelerationStructure"
        | "Texture1D" | "Texture1DArray" | "Texture2D" | "Texture2DArray" | "Texture2DMS" | "Texture2DMSArray"
        | "Texture3D" | "TextureCube" | "TextureCubeArray" | "DepthTexture2D" | "DepthTexture2DArray"
        | "DepthTexture2DMS" | "DepthTextureCube" => 't',
        "RWStructuredBuffer" | "RWByteAddressBuffer" | "RWBuffer"
        | "RWTexture1D" | "RWTexture1DArray" | "RWTexture2D" | "RWTexture2DArray" | "RWTexture3D"
        | "WTexture1D" | "WTexture2D" | "WTexture2DArray" | "WTexture3D" => 'u',
        _ => return None,
    }))
}

/// The class of a declaration whose type is a macro, if every definition agrees.
fn macro_class(source: &str, declaration: &str) -> Option<char> {
    let name = declaration.split(|c| !ident(c)).find(|word| !word.is_empty())?;
    let mut class = None;
    for line in source.lines() {
        let Some(rest) = line.trim_start().strip_prefix("#define ").map(str::trim_start) else { continue };
        let Some(value) = rest.strip_prefix(name).filter(|value| value.starts_with([' ', '\t'])) else { continue };
        let found = register_class(value)?;
        if class.replace(found).is_some_and(|previous| previous != found) { return None; }
    }
    class
}

/// HLSL has no dispatch size; wgpu passes it in the draw constants, as for Naga.
const WORKGROUP_COUNT: &str = "WorkgroupCount()";
const WORKGROUP_COUNT_FUNCTION: &str = "uint3 djk_workgroup_count() { __intrinsic_asm \"uint3(_NagaConstants.first_vertex, _NagaConstants.first_instance, _NagaConstants.other)\"; }\n";

/// Text after any further `[[attributes]]` that follow an attribute's closing `]]`.
fn after_attributes(text: &str, at: usize) -> Option<usize> {
    let mut at = at + text[at..].find("]]")? + 2;
    loop {
        let rest = text[at..].trim_start();
        let start = text.len() - rest.len();
        if !rest.starts_with("[[") { return Some(start); }
        at = start + rest.find("]]")? + 2;
    }
}

pub fn number_resources(source: &str) -> Result<String, String> {
    // Byte ranges to replace, in order.
    let mut edits: Vec<(usize, usize, String)> = Vec::new();
    let mut from = 0;
    let mut macros = false;
    while let Some(at) = source[from..].find("vk::binding(").map(|at| at + from) {
        from = at + 12;
        if in_line_comment(source, at) { continue; }
        let close = from + source[from..].find(')').ok_or("unclosed vk::binding")?;
        let mut numbers = source[from..close].split(',').map(str::trim);
        let (binding, group) = (numbers.next().unwrap_or(""), numbers.next().unwrap_or("0"));
        let start = after_attributes(source, close).ok_or("unclosed attribute")?;
        let end = start + source[start..].find([';', '{']).ok_or("resource without an end")?;
        let declaration = &source[start..end];
        if declaration.contains("register(") { continue; }
        if ![binding, group].iter().all(|n| !n.is_empty() && n.chars().all(ident)) {
            return Err(format!("binding numbers are expressions: {}", source[at..close].trim()));
        }
        let class = register_class(declaration).or_else(|| macro_class(source, declaration))
            .ok_or_else(|| format!("unknown resource type: {}", declaration.trim()))?;
        let end = start + declaration.trim_end().len();
        // The preprocessor pastes the names of macros that hold the numbers.
        edits.push((end, end, if binding.parse::<u32>().is_ok() && group.parse::<u32>().is_ok() {
            format!(" : register({class}{binding}, space{group})")
        } else {
            macros = true;
            format!(" : register(DJK_PASTE({class}, {binding}), DJK_PASTE(space, {group}))")
        }));
    }
    from = 0;
    while let Some(at) = source[from..].find("vk::location(").map(|at| at + from) {
        from = at + 13;
        if in_line_comment(source, at) { continue; }
        let close = from + source[from..].find(')').ok_or("unclosed vk::location")?;
        let location: u32 = source[from..close].trim().parse()
            .map_err(|_| format!("location is not a literal: {}", &source[at..close]))?;
        let start = after_attributes(source, close).ok_or("unclosed attribute")?;
        let end = start + source[start..].find([';', ',', ')', '{', '=']).ok_or("varying without an end")?;
        let declaration = &source[start..end];
        match declaration.rfind(':') {
            Some(colon) => {
                let semantic = declaration[colon + 1..].trim();
                if semantic.starts_with("SV_") { continue; }
                let begin = start + colon + 1;
                edits.push((begin, start + declaration.trim_end().len(), format!(" LOC{location}")));
            }
            // The attribute of an entry whose return semantic follows its parameters.
            None if declaration.contains('(') => {}
            None => {
                let end = start + declaration.trim_end().len();
                edits.push((end, end, format!(" : LOC{location}")));
            }
        }
    }
    edits.sort_by_key(|edit| edit.0);
    let mut out = String::with_capacity(source.len() + edits.len() * 24);
    if macros { out.push_str("#define DJK_PASTE_(a, b) a##b\n#define DJK_PASTE(a, b) DJK_PASTE_(a, b)\n"); }
    let mut done = 0;
    for (start, end, text) in edits {
        if start < done { return Err("overlapping resource declarations".into()); }
        out.push_str(&source[done..start]);
        out.push_str(&text);
        done = end;
    }
    out.push_str(&source[done..]);
    if let Some(at) = find_word(&out, "WorkgroupCount", 0).filter(|&at| out[at..].starts_with(WORKGROUP_COUNT)) {
        // Before the line that uses it first, which is global or the start of an entry.
        let mut line = out[..at].rfind("[shader(").map_or(0, |entry| out[..entry].rfind('\n').map_or(0, |n| n + 1));
        if line == 0 { line = out[..at].rfind('\n').map_or(0, |n| n + 1); }
        out = out.replace(WORKGROUP_COUNT, "djk_workgroup_count()");
        out.insert_str(line, WORKGROUP_COUNT_FUNCTION);
    }
    Ok(out)
}

#[derive(Clone, Debug)]
struct Member<'a> { modifiers: &'a str, ty: &'a str, name: &'a str, array: Vec<u32>, semantic: Option<&'a str> }

/// `nointerpolation float2 uv_0[int(3)] : LOC1`, as Slang prints members and parameters.
fn member(text: &str) -> Result<Member<'_>, String> {
    let bad = || format!("unexpected declaration: {}", text.trim());
    let (declaration, semantic) = match text.split_once(':') {
        Some((declaration, semantic)) => (declaration.trim(), Some(semantic.trim())),
        None => (text.trim(), None),
    };
    let (declaration, suffix) = match declaration.find('[') {
        Some(at) => (declaration[..at].trim_end(), &declaration[at..]),
        None => (declaration, ""),
    };
    let array = suffix.split('[').skip(1)
        .map(|size| size.trim().trim_end_matches(']').trim_start_matches("int(").trim_end_matches(')').parse().map_err(|_| bad()))
        .collect::<Result<Vec<u32>, String>>()?;
    let name_at = declaration.rfind(|c| !ident(c)).ok_or_else(bad)? + 1;
    let head = declaration[..name_at].trim_end();
    let ty_at = head.rfind(char::is_whitespace).map_or(0, |at| at + 1);
    let modifiers = head[..ty_at].trim_end();
    if name_at == declaration.len() || head.is_empty() || head[ty_at..].contains(['<', '>']) { return Err(bad()); }
    if modifiers.split_whitespace().any(|word| !matches!(word,
        "nointerpolation" | "noperspective" | "linear" | "centroid" | "sample" | "precise" | "in" | "row_major" | "column_major")) {
        return Err(bad());
    }
    Ok(Member { modifiers, ty: &head[ty_at..], name: &declaration[name_at..], array, semantic })
}

fn struct_members<'a>(hlsl: &'a str, name: &str) -> Result<Option<Vec<Member<'a>>>, String> {
    let header = format!("struct {name}\n{{\n");
    let Some(start) = hlsl.find(&header).map(|at| at + header.len()) else { return Ok(None) };
    let end = start + hlsl[start..].find("\n}").ok_or("unclosed struct")?;
    hlsl[start..end].split(';').map(str::trim).filter(|text| !text.is_empty()).map(member).collect::<Result<_, _>>().map(Some)
}

/// Columns and rows of a 32-bit numeric type: `float3` is (1, 3), `float3x4` (3 rows, 4 columns).
fn numeric(ty: &str) -> Option<(u32, u32, bool)> {
    let shape = ["float", "uint", "int", "bool"].iter().find_map(|scalar| ty.strip_prefix(scalar))?;
    let digit = |text: &str| text.parse::<u32>().ok().filter(|n| (1..=4).contains(n));
    match shape.split_once('x') {
        Some((rows, columns)) => Some((digit(rows)?, digit(columns)?, true)),
        None if shape.is_empty() => Some((1, 1, false)),
        None => Some((1, digit(shape)?, false)),
    }
}

/// Offsets of one type under DX12 constant buffer packing and under std140,
/// which must agree at every leaf. Both return the end of the value.
struct Uniforms<'a> { hlsl: &'a str, row_major: bool }
impl Uniforms<'_> {
    /// Where a member that follows bytes `dx` and `gl` begins under each rule.
    fn start(&self, m: &Member<'_>, dx: u32, gl: u32) -> (u32, u32) {
        match numeric(m.ty) {
            Some((_, columns, false)) if m.array.is_empty() => {
                let size = columns * 4;
                let start = if dx / 16 != (dx + size - 1) / 16 { dx.next_multiple_of(16) } else { dx };
                (start, gl.next_multiple_of([4, 8, 16, 16][columns as usize - 1]))
            }
            _ => (dx.next_multiple_of(16), gl.next_multiple_of(16)),
        }
    }

    fn place(&self, ty: &str, array: &[u32], dx: u32, gl: u32, path: &str) -> Result<(u32, u32), String> {
        let up = |n: u32| n.next_multiple_of(16);
        let differs = |dx, gl| format!("uniform {path} is at byte {dx} on DX12 but {gl} in the client's data");
        if let Some((&count, rest)) = array.split_first() {
            let (start, gl) = (up(dx), up(gl));
            if start != gl { return Err(differs(start, gl)); }
            let mut end = (start, gl);
            // Two elements show the stride; the rest repeat it.
            for index in 0..count.min(2) {
                end = self.place(ty, rest, up(end.0), up(end.1), &format!("{path}[{index}]"))?;
            }
            let stride = if count > 1 { up(end.0) - start } else { 0 } / 2;
            let last = end.0 + stride * count.saturating_sub(2);
            return Ok((last, up(last)));
        }
        // Added by `pad_uniforms`, so it is not in the client's data.
        if path.rsplit('.').next().is_some_and(|name| name.starts_with(PADDING)) { return Ok((dx + 4, gl)); }
        if let Some((rows, columns, matrix)) = numeric(ty) {
            let (vectors, length) = match (matrix, self.row_major) {
                (false, _) => (1, columns),
                (true, true) => (rows, columns),
                (true, false) => (columns, rows),
            };
            let size = length * 4;
            let dx = if matrix || dx / 16 != (dx + size - 1) / 16 { up(dx) } else { dx };
            let align = if matrix { 16 } else { [4, 8, 16, 16][length as usize - 1] };
            let gl = gl.next_multiple_of(align);
            // Nothing reads padding; whatever follows it is checked in its own right.
            let padding = path.rsplit('.').next().is_some_and(|name| name.trim_start_matches('_').starts_with("pad"));
            if dx != gl && !padding { return Err(differs(dx, gl)); }
            let size = (vectors - 1) * 16 + size;
            return Ok((dx + size, if matrix { up(gl + size) } else { gl + size }));
        }
        let members = struct_members(self.hlsl, ty)?.ok_or_else(|| format!("uniform {path} has unknown type {ty}"))?;
        let mut end = (up(dx), up(gl));
        if end.0 != end.1 { return Err(differs(end.0, end.1)); }
        for m in &members {
            end = self.place(m.ty, &m.array, end.0, end.1, &format!("{path}.{}", m.name))?;
        }
        Ok((end.0, up(end.1)))
    }
}

const PADDING: &str = "djk_pad_";

/// Fill the gaps that std140 leaves in a uniform struct and DX12 does not, such as
/// after a `float3x3`. `check_uniforms` still decides whether the result fits.
fn pad_uniforms(hlsl: &str) -> Result<String, String> {
    let uniforms = Uniforms { hlsl, row_major: hlsl.contains("#pragma pack_matrix(row_major)") };
    let mut edits: Vec<(usize, String)> = Vec::new();
    for (at, _) in hlsl.match_indices("\ncbuffer ") {
        let Some(body) = hlsl[at..].find('{').zip(hlsl[at..].find('}')).map(|(open, close)| &hlsl[at + open + 1..at + close]) else { continue };
        let Ok(block) = member(body.trim().trim_end_matches(';')) else { continue };
        let Some(members) = struct_members(hlsl, block.ty)? else { continue };
        // Only the block may use the type: a copy or an initializer would not expect the padding.
        let header = format!("struct {}\n{{\n", block.ty);
        let uses = hlsl.match_indices(block.ty).filter(|(at, name)| !hlsl[..*at].ends_with(ident) && !hlsl[at + name.len()..].starts_with(ident)).count();
        let Some(mut text_at) = hlsl.find(&header).map(|at| at + header.len()).filter(|_| uses == 2) else { continue };
        let (mut dx, mut gl) = (0, 0);
        for m in &members {
            let (start, wanted) = uniforms.start(m, dx, gl);
            if wanted > start {
                let gap: String = (dx..wanted).step_by(4).map(|byte| format!("    float {PADDING}{byte};\n")).collect();
                edits.push((text_at, gap));
                dx = wanted;
            }
            let Ok(end) = uniforms.place(m.ty, &m.array, dx, gl, m.name) else { break };
            (dx, gl) = end;
            text_at += hlsl[text_at..].find('\n').map_or(0, |n| n + 1);
        }
    }
    edits.sort();
    edits.dedup();
    let mut out = String::with_capacity(hlsl.len() + edits.len() * 32);
    let mut done = 0;
    for (at, text) in edits {
        out.push_str(&hlsl[done..at]);
        out.push_str(&text);
        done = at;
    }
    out.push_str(&hlsl[done..]);
    Ok(out)
}

fn check_uniforms(hlsl: &str) -> Result<(), String> {
    let uniforms = Uniforms { hlsl, row_major: hlsl.contains("#pragma pack_matrix(row_major)") };
    for (at, _) in hlsl.match_indices("\ncbuffer ") {
        let block = &hlsl[at..];
        let body = block.find('{').zip(block.find('}')).map(|(open, close)| &block[open + 1..close]).ok_or("unclosed cbuffer")?;
        let mut end = (0, 0);
        for text in body.split(';').map(str::trim).filter(|text| !text.is_empty()) {
            let m = member(text)?;
            end = uniforms.place(m.ty, &m.array, end.0, end.1, m.name)?;
        }
    }
    if hlsl.contains("ConstantBuffer<") { return Err("ConstantBuffer<T> in Slang output".into()); }
    Ok(())
}

/// Replace each resource's source binding by the slot its layout uses.
pub fn renumber(hlsl: &str, slot: impl Fn(u32, u32) -> Option<u32>) -> Result<String, String> {
    let mut out = String::with_capacity(hlsl.len());
    for line in hlsl.split_inclusive('\n') {
        let Some((head, (register, tail))) = line.split_once(": register(")
            .and_then(|(head, rest)| Some((head, rest.split_once(')')?))) else {
            out.push_str(line);
            continue;
        };
        let (register, space) = register.split_once(", space").unwrap_or((register, "0"));
        let (binding, group) = register.get(1..).and_then(|n| n.parse().ok()).zip(space.trim().parse().ok())
            .ok_or_else(|| format!("register {register}"))?;
        let slot = slot(group, binding).ok_or_else(|| format!("@group({group}) @binding({binding}) has no slot"))?;
        write!(out, "{head}: register({}{slot}, space{group}){tail}", &register[..1]).unwrap();
    }
    Ok(out)
}

struct Varying { modifiers: String, ty: String, path: String, semantic: String }
impl Varying {
    fn location(&self) -> Option<u32> { self.semantic.strip_prefix("LOC")?.parse().ok() }
    /// Locations in ascending order, then the position, then other system
    /// values, as Naga orders them.
    fn key(&self) -> (u32, &str) {
        (self.location().unwrap_or(if self.semantic == "SV_Position" { u32::MAX - 1 } else { u32::MAX }), &self.semantic)
    }
}

fn flatten(hlsl: &str, m: &Member<'_>, path: String, out: &mut Vec<Varying>) -> Result<(), String> {
    if !m.array.is_empty() { return Err(format!("array varying {path}")); }
    if let Some(semantic) = m.semantic {
        let semantic = if semantic.eq_ignore_ascii_case("SV_POSITION") { "SV_Position" } else { semantic };
        out.push(Varying { modifiers: m.modifiers.replace("precise", "").trim().to_owned(), ty: m.ty.to_owned(), path, semantic: semantic.to_owned() });
        return Ok(());
    }
    for inner in struct_members(hlsl, m.ty)?.ok_or_else(|| format!("varying {path} has no semantic"))? {
        flatten(hlsl, &inner, format!("{path}.{}", inner.name), out)?;
    }
    Ok(())
}

pub fn adapt(hlsl: &str, entry: &str, stage: Io) -> Result<String, String> {
    // Shader model 6.5 output names the stage in front of the entry, on its line.
    let hlsl = hlsl.replace("\r\n", "\n").replace("[shader(\"vertex\")]", "").replace("[shader(\"pixel\")]", "");
    let hlsl = pad_uniforms(&hlsl)?;
    check_uniforms(&hlsl)?;
    let hlsl = storage::lower(&hlsl)?.unwrap_or(hlsl);
    let mut out = String::with_capacity(hlsl.len() + 1024);
    if stage == Io::Compute {
        out.push_str("// inputs\n");
        out.push_str(&hlsl);
        return Ok(out);
    }

    // `Out_0 entry(In_0 i_0, uint id_0 : SV_VertexID) : SV_TARGET`, on one line.
    let call = format!(" {entry}(");
    let mut start = None;
    let mut line_at = 0;
    for line in hlsl.split_inclusive('\n') {
        if line.contains(&call) && !line.starts_with([' ', '\t', '#', '/']) && !line.trim_end().ends_with(';') {
            if start.replace(line_at).is_some() { return Err("entry is printed twice".into()); }
        }
        line_at += line.len();
    }
    let start = start.ok_or("entry not found in Slang output")?;
    let signature = hlsl[start..].lines().next().unwrap_or("").trim_end();
    let open = signature.find(&call).ok_or("entry signature")? + call.len();
    let close = signature.rfind(')').ok_or("entry signature spans lines")?;
    let result = signature[..open - call.len()].trim();
    let result_semantic = signature[close + 1..].trim().strip_prefix(':').map(str::trim);

    // Attributes such as [earlydepthstencil] belong to the wrapper.
    let mut attributes_at = start;
    while let Some(previous) = hlsl[..attributes_at.saturating_sub(1)].rfind('\n').map(|n| n + 1) {
        if !hlsl[previous..attributes_at].starts_with('[') { break; }
        attributes_at = previous;
    }

    let mut parameters = Vec::new();
    let mut inputs = Vec::new();
    for text in signature[open..close].split(',').map(str::trim).filter(|text| !text.is_empty()) {
        let m = member(text)?;
        flatten(&hlsl, &m, format!("djk_{}", m.name), &mut inputs)?;
        parameters.push(m);
    }
    let mut body = String::new();
    for m in &parameters { writeln!(body, "    {} djk_{} = ({})0;", m.ty, m.name, m.ty).unwrap(); }
    let mut fields = Vec::new();
    for (index, input) in inputs.iter().enumerate() {
        let field = format!("djk_in.v{index}");
        let (semantic, value) = match (stage, input.semantic.as_str()) {
            // wgpu supplies the draw's first vertex and instance; DX12's ids start at zero.
            (Io::Vertex, "SV_VulkanVertexID") => ("SV_VertexID", format!("uint({field}) + uint(_NagaConstants.first_vertex)")),
            (Io::Vertex, "SV_VulkanInstanceID") => ("SV_InstanceID", format!("uint({field}) + uint(_NagaConstants.first_instance)")),
            (Io::Vertex, semantic @ ("SV_VertexID" | "SV_InstanceID")) => (semantic, field.clone()),
            // Vulkan and the ported shaders have 1/w here, DX12 has w.
            (Io::Fragment, "SV_Position") => ("SV_Position", format!("float4({field}.xyz, 1.0f / {field}.w)")),
            (Io::Fragment, semantic @ ("SV_IsFrontFace" | "SV_SampleIndex" | "SV_PrimitiveID" | "SV_Coverage")) => (semantic, field.clone()),
            (_, semantic) if input.location().is_some() => {
                // Slang declares the whole struct. An input nothing reads must not be
                // demanded from a vertex stage that does not write it.
                let leaf = input.path.rsplit('.').next().unwrap_or("");
                let member = input.path.contains('.');
                if stage == Io::Fragment && member && !hlsl.match_indices(&format!(".{leaf}"))
                    .any(|(at, text)| !hlsl[at + text.len()..].chars().next().is_some_and(ident)) {
                    continue;
                }
                (semantic, field.clone())
            }
            (_, semantic) => return Err(format!("{stage:?} input semantic {semantic}")),
        };
        writeln!(body, "    {} = {value};", input.path).unwrap();
        fields.push((input.key().0, semantic.to_owned(), format!("    {} {} v{index} : {semantic};", input.modifiers, input.ty)));
    }
    fields.sort();
    let locations: Vec<_> = inputs.iter().enumerate()
        .filter(|(index, _)| fields.iter().any(|(_, _, text)| text.contains(&format!(" v{index} :"))))
        .filter_map(|(_, input)| input.location().map(|location| match input.modifiers.as_str() {
            "" => location.to_string(),
            modifiers => format!("{location}:{modifiers}"),
        })).collect();
    writeln!(out, "// inputs {}", locations.join(",")).unwrap();
    // The original stays as an ordinary function; its semantics are ignored there.
    out.push_str(&hlsl[..attributes_at]);
    out.push_str(&hlsl[start..start + open - call.len()]);
    write!(out, " djk_inner_{entry}(").unwrap();
    out.push_str(&signature[open..=close]);
    out.push_str(&hlsl[start + signature.len()..]);
    out.push('\n');
    if !fields.is_empty() {
        out.push_str("struct DjkStageInput\n{\n");
        for (_, _, text) in &fields { out.push_str(text); out.push('\n'); }
        out.push_str("};\n");
    }
    let arguments = parameters.iter().map(|m| format!("djk_{}", m.name)).collect::<Vec<_>>().join(", ");
    let input = if fields.is_empty() { "" } else { "DjkStageInput djk_in" };
    let attributes = &hlsl[attributes_at..start];
    if result == "void" {
        write!(out, "{attributes}void {entry}({input})\n{{\n{body}    djk_inner_{entry}({arguments});\n}}\n").unwrap();
        return Ok(out);
    }
    let mut outputs = Vec::new();
    let whole = Member { modifiers: "", ty: result, name: "djk_result", array: Vec::new(), semantic: result_semantic };
    flatten(&hlsl, &whole, "djk_result".into(), &mut outputs)?;
    outputs.sort_by(|a, b| a.key().cmp(&b.key()));
    let mut copies = String::new();
    out.push_str("struct DjkStageOutput\n{\n");
    for (index, output) in outputs.iter().enumerate() {
        // The HAL drops the lines of locations the fragment stage does not read.
        let upper = output.semantic.to_ascii_uppercase();
        let (precise, semantic, tag) = match (stage, output.location()) {
            (Io::Fragment, Some(location)) => ("", format!("SV_Target{location}"), String::new()),
            (Io::Fragment, None) if ["SV_TARGET", "SV_DEPTH", "SV_COVERAGE"].iter().any(|name| upper.starts_with(name)) =>
                ("", output.semantic.clone(), String::new()),
            (Io::Vertex, Some(location)) => ("", output.semantic.clone(), format!(" //@out {location}")),
            // Depth passes and EQUAL colour passes must agree on every bit.
            (Io::Vertex, None) if upper == "SV_POSITION" => ("precise ", output.semantic.clone(), String::new()),
            (Io::Vertex, None) if upper.starts_with("SV_CLIPDISTANCE") => ("", output.semantic.clone(), String::new()),
            _ => return Err(format!("{stage:?} output semantic {}", output.semantic)),
        };
        writeln!(out, "    {precise}{} {} v{index} : {semantic};{tag}", output.modifiers, output.ty).unwrap();
        writeln!(copies, "    djk_out.v{index} = {};{tag}", output.path).unwrap();
    }
    write!(out, "}};\n{attributes}DjkStageOutput {entry}({input})\n{{\n{body}    {result} djk_result = djk_inner_{entry}({arguments});\n    DjkStageOutput djk_out;\n{copies}    return djk_out;\n}}\n").unwrap();
    Ok(out)
}
