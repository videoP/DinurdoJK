//! Slang's typed storage buffers as the byte-addressed views wgpu binds.
//!
//! wgpu creates raw descriptors for storage buffers, which a `StructuredBuffer`
//! cannot read. `lower` turns the declarations into `(RW)ByteAddressBuffer` and
//! every access into a typed `Load`, `Store` or `Interlocked*` at the byte offset
//! std430 gives the member, which is how the client lays the data out.
//!
//! It reads the regular HLSL Slang prints, not HLSL in general. An access it does
//! not recognise is an error, and the stage then uses the Naga bridge.
use super::{find_word, ident, numeric, struct_members};
use std::fmt::Write as _;
use std::ops::Range;

struct Buffer<'a> { name: &'a str, element: &'a str, writable: bool, scope: Range<usize> }

/// `None` when the shader has no typed storage buffer.
pub fn lower(hlsl: &str) -> Result<Option<String>, String> {
    if ["AppendStructuredBuffer", "ConsumeStructuredBuffer"].iter().any(|word| find_word(hlsl, word, 0).is_some()) {
        return Err("append or consume buffer".into());
    }
    let mut buffers = Vec::new();
    for (word, writable) in [("StructuredBuffer", false), ("RWStructuredBuffer", true)] {
        let mut from = 0;
        while let Some(at) = find_word(hlsl, word, from) {
            from = at + word.len();
            let (element, after) = angle(hlsl, from).ok_or("storage buffer without an element type")?;
            let name_at = skip_space(hlsl, after);
            let name = word_at(hlsl, name_at);
            let rest = hlsl[name_at + name.len()..].trim_start();
            if name.is_empty() || rest.starts_with('[') { return Err(format!("storage buffer declaration {word}<{element}>")); }
            // A resource is global; a parameter lives as long as its function.
            let scope = if rest.starts_with(": register(") {
                0..hlsl.len()
            } else {
                let end = hlsl[name_at..].find(['{', ';']).map(|n| n + name_at).ok_or("buffer parameter without a function")?;
                let end = if hlsl[end..].starts_with(';') { end } else { closing(hlsl, end)? };
                at..end
            };
            buffers.push(Buffer { name, element, writable, scope });
        }
    }
    if buffers.is_empty() { return Ok(None); }
    let lowering = Lowering { hlsl, row_major: hlsl.contains("#pragma pack_matrix(row_major)"), buffers };
    let text = lowering.text(0..hlsl.len())?;
    lowering.with_loaders(text).map(Some)
}

fn skip_space(text: &str, at: usize) -> usize { text.len() - text[at..].trim_start().len() }

fn word_at(text: &str, at: usize) -> &str {
    let rest = &text[at..];
    &rest[..rest.find(|c| !ident(c)).unwrap_or(rest.len())]
}

/// `<T >` at `at`: the type and the position after it.
fn angle(text: &str, at: usize) -> Option<(&str, usize)> {
    let at = skip_space(text, at);
    let inner = text[at..].strip_prefix('<')?;
    let close = inner.find('>')?;
    let ty = inner[..close].trim();
    (!ty.contains('<')).then_some((ty, at + close + 2))
}

/// Position of the bracket that closes the one at `open`.
fn closing(text: &str, open: usize) -> Result<usize, String> {
    let mut depth = 0;
    for (at, c) in text[open..].char_indices() {
        match c {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => {
                depth -= 1;
                if depth == 0 { return Ok(open + at); }
            }
            _ => {}
        }
    }
    Err("unclosed bracket".into())
}

/// First `stop` outside brackets in `range`.
fn top_level(text: &str, range: Range<usize>, stop: char) -> Option<usize> {
    let mut depth = 0;
    for (at, c) in text[range.clone()].char_indices() {
        if depth == 0 && c == stop { return Some(range.start + at); }
        match c {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            _ => {}
        }
        if depth < 0 { return None; }
    }
    None
}

/// Size and alignment under std430, and whether D3D packs the type the same way.
struct Layout { size: u32, align: u32, packed: bool }

/// A place in a buffer: the bytes, what is there, and where its text ends.
struct Place<'a> { offset: String, ty: &'a str, array: Vec<u32>, end: usize }

/// Loaders set one member at a time; a struct with more is not read whole.
const LOADER_MEMBERS: usize = 64;

struct Lowering<'a> { hlsl: &'a str, row_major: bool, buffers: Vec<Buffer<'a>> }

/// Name prefix of the function that reads a struct from a buffer of this kind.
fn loader(writable: bool) -> &'static str { if writable { "djk_loadrw_" } else { "djk_load_" } }

impl<'a> Lowering<'a> {
    fn layout(&self, ty: &str, array: &[u32]) -> Result<Layout, String> {
        if let Some((&count, rest)) = array.split_first() {
            let element = self.layout(ty, rest)?;
            let stride = element.size.next_multiple_of(element.align);
            return Ok(Layout { size: stride * count, align: element.align, packed: element.packed && stride == element.size });
        }
        if ty.starts_with("bool") { return Err("bool in a storage buffer".into()); }
        if let Some((rows, columns, matrix)) = numeric(ty) {
            if matrix {
                let (vectors, length) = if self.row_major { (rows, columns) } else { (columns, rows) };
                let stride = if length == 2 { 8 } else { 16 };
                // Never loaded as part of a struct: DXC's order there is not relied on.
                return Ok(Layout { size: vectors * stride, align: stride, packed: false });
            }
            return Ok(Layout { size: columns * 4, align: [4, 8, 16, 16][columns as usize - 1], packed: true });
        }
        let members = struct_members(self.hlsl, ty)?.ok_or_else(|| format!("storage buffer of unknown type {ty}"))?;
        let (mut size, mut align, mut packed, mut dense) = (0u32, 4, true, 0);
        for m in &members {
            if !m.modifiers.is_empty() { return Err(format!("storage member `{} {}`", m.modifiers, m.name)); }
            let layout = self.layout(m.ty, &m.array)?;
            let at = size.next_multiple_of(layout.align);
            packed &= layout.packed && at == dense;
            size = at + layout.size;
            dense += layout.size;
            align = align.max(layout.align);
        }
        size = size.next_multiple_of(align);
        Ok(Layout { size, align, packed: packed && size == dense })
    }

    fn stride(&self, ty: &str, array: &[u32]) -> Result<u32, String> {
        let layout = self.layout(ty, array)?;
        Ok(layout.size.next_multiple_of(layout.align))
    }

    fn buffer(&self, name: &str, at: usize) -> Option<&Buffer<'a>> {
        // An inner declaration hides a global of the same name.
        self.buffers.iter().filter(|b| b.name == name && b.scope.contains(&at)).min_by_key(|b| b.scope.len())
    }

    /// Rewrite the accesses in `range`, which holds whole expressions or statements.
    fn text(&self, range: Range<usize>) -> Result<String, String> {
        let mut out = String::with_capacity(range.len() + range.len() / 4);
        let mut at = range.start;
        let mut done = at;
        while at < range.end {
            let c = self.hlsl[at..].chars().next().unwrap_or(' ');
            if !ident(c) { at += c.len_utf8(); continue; }
            let word = word_at(self.hlsl, at);
            let after = at + word.len();
            let member = self.hlsl[..at].ends_with('.');
            let replaced = match word {
                "StructuredBuffer" | "RWStructuredBuffer" => {
                    let (_, end) = angle(self.hlsl, after).ok_or("storage buffer without an element type")?;
                    Some((if word.starts_with("RW") { "RWByteAddressBuffer" } else { "ByteAddressBuffer" }.to_owned(), end))
                }
                _ if member => None,
                _ if word.starts_with("Interlocked") => self.atomic(word, after)?,
                _ => match self.buffer(word, at) {
                    Some(buffer) => self.access(buffer, at, after)?,
                    None => None,
                },
            };
            if let Some((text, end)) = replaced {
                out.push_str(&self.hlsl[done..at]);
                out.push_str(&text);
                (at, done) = (end, end);
            } else {
                at = after;
            }
        }
        out.push_str(&self.hlsl[done..range.end]);
        Ok(out)
    }

    /// Follow `[index]` or `.Load(index)`, then members and array elements.
    fn place(&self, buffer: &Buffer<'a>, after: usize) -> Result<Place<'a>, String> {
        let hlsl = self.hlsl;
        let open = if hlsl[after..].starts_with(".Load(") { after + 5 } else { after };
        let mut end = closing(hlsl, open)?;
        if top_level(hlsl, open + 1..end, ',').is_some() { return Err(format!("{}.Load with a status", buffer.name)); }
        let mut offset = String::new();
        let mut constant = 0;
        let mut index = |stride: u32, range: Range<usize>| -> Result<(), String> {
            write!(offset, "uint({}) * {stride}u + ", self.text(range)?).unwrap();
            Ok(())
        };
        index(self.stride(buffer.element, &[])?, open + 1..end)?;
        end += 1;
        let (mut ty, mut array) = (buffer.element, Vec::new());
        loop {
            if !array.is_empty() {
                if !hlsl[end..].starts_with('[') { break; }
                let close = closing(hlsl, end)?;
                array.remove(0);
                index(self.stride(ty, &array)?, end + 1..close)?;
                end = close + 1;
                continue;
            }
            if numeric(ty).is_some() || !hlsl[end..].starts_with('.') { break; }
            let name = word_at(hlsl, end + 1);
            let members = struct_members(hlsl, ty)?.ok_or_else(|| format!("storage buffer of unknown type {ty}"))?;
            let mut at = 0u32;
            let mut found = None;
            for m in members {
                let layout = self.layout(m.ty, &m.array)?;
                at = at.next_multiple_of(layout.align);
                if m.name == name { found = Some(m); break; }
                at += layout.size;
            }
            let m = found.ok_or_else(|| format!("{ty} has no member {name}"))?;
            constant += at;
            (ty, array) = (m.ty, m.array);
            end += 1 + name.len();
        }
        write!(offset, "{constant}u").unwrap();
        Ok(Place { offset, ty, array, end })
    }

    fn load(&self, buffer: &Buffer<'a>, place: &Place<'a>) -> Result<String, String> {
        let Place { offset, ty, array, .. } = place;
        let layout = self.layout(ty, array)?;
        if !array.is_empty() { return Err(format!("whole array read from {}", buffer.name)); }
        if let Some((rows, columns, true)) = numeric(ty) {
            let (vectors, length) = if self.row_major { (rows, columns) } else { (columns, rows) };
            let scalar = ty.trim_end_matches(|c: char| c.is_ascii_digit() || c == 'x');
            let stride = layout.size / vectors;
            let vectors_text = (0..vectors).map(|n| format!("{}.Load<{scalar}{length} >({offset} + {}u)", buffer.name, n * stride))
                .collect::<Vec<_>>().join(", ");
            return Ok(if self.row_major { format!("{ty}({vectors_text})") }
                else { format!("transpose({scalar}{columns}x{rows}({vectors_text}))") });
        }
        // `with_loaders` writes the function.
        if !layout.packed { return Ok(format!("{}{ty}({}, {offset})", loader(buffer.writable), buffer.name)); }
        Ok(format!("{}.Load<{ty} >({offset})", buffer.name))
    }

    /// Add a function after each struct that is read whole but that DXC would lay
    /// out differently: with a matrix, or with gaps between members.
    fn with_loaders(&self, mut text: String) -> Result<String, String> {
        for writable in [false, true] {
            let prefix = loader(writable);
            let mut types: Vec<_> = text.match_indices(prefix).map(|(at, _)| word_at(&text, at + prefix.len()).to_owned()).collect();
            types.sort();
            types.dedup();
            for ty in types {
                let class = if writable { "RWByteAddressBuffer" } else { "ByteAddressBuffer" };
                let source = Buffer { name: "djk_buffer", element: "", writable, scope: 0..0 };
                let mut members = Vec::new();
                self.members(&source, &ty, &[], "djk_value", 0, &mut members)?;
                let header = format!("struct {ty}\n{{\n");
                let end = text.find(&header).and_then(|at| Some(at + text[at..].find("\n};")? + 3))
                    .ok_or_else(|| format!("no declaration of {ty}"))?;
                text.insert_str(end, &format!("\n\n{ty} {prefix}{ty}({class} djk_buffer, uint djk_at)\n{{\n    {ty} djk_value;\n{}    return djk_value;\n}}",
                    members.concat()));
            }
        }
        Ok(text)
    }

    /// `path = load;` for every member of a value `at` bytes into it.
    fn members(&self, source: &Buffer<'a>, ty: &str, array: &[u32], path: &str, at: u32, out: &mut Vec<String>) -> Result<(), String> {
        if let Some((&count, rest)) = array.split_first() {
            let stride = self.stride(ty, rest)?;
            for index in 0..count {
                self.members(source, ty, rest, &format!("{path}[{index}]"), at + index * stride, out)?;
            }
            return Ok(());
        }
        if numeric(ty).is_none() {
            let mut offset = 0u32;
            for m in struct_members(self.hlsl, ty)?.ok_or_else(|| format!("storage buffer of unknown type {ty}"))? {
                let layout = self.layout(m.ty, &m.array)?;
                offset = offset.next_multiple_of(layout.align);
                self.members(source, m.ty, &m.array, &format!("{path}.{}", m.name), at + offset, out)?;
                offset += layout.size;
            }
            return Ok(());
        }
        if out.len() == LOADER_MEMBERS { return Err(format!("{path} is in a struct too large to read whole")); }
        let place = Place { offset: format!("djk_at + {at}u"), ty, array: Vec::new(), end: 0 };
        out.push(format!("    {path} = {};\n", self.load(source, &place)?));
        Ok(())
    }

    fn access(&self, buffer: &Buffer<'a>, at: usize, after: usize) -> Result<Option<(String, usize)>, String> {
        let hlsl = self.hlsl;
        let rest = &hlsl[after..];
        let unknown = || format!("storage access `{}`", hlsl[at..].lines().next().unwrap_or(""));
        if rest.starts_with(".GetDimensions(") {
            let open = after + 14;
            let close = closing(hlsl, open)?;
            let comma = top_level(hlsl, open + 1..close, ',').ok_or_else(unknown)?;
            let (count, stride) = (hlsl[open + 1..comma].trim(), hlsl[comma + 1..close].trim());
            if !self.statement(at) || !hlsl[close + 1..].starts_with(';') { return Err(unknown()); }
            let bytes = self.stride(buffer.element, &[])?;
            return Ok(Some((format!("{{ {}.GetDimensions({count}); {count} = {count} / {bytes}u; {stride} = {bytes}u; }}", buffer.name), close + 2)));
        }
        if !rest.starts_with('[') && !rest.starts_with(".Load(") {
            // Its declaration, or an argument for a function that takes the buffer.
            let next = rest.trim_start();
            return if next.starts_with([')', ',']) || next.starts_with(": register(") { Ok(None) } else { Err(unknown()) };
        }
        let mut place = self.place(buffer, after)?;

        // Is it assigned to, possibly through one component or a run of
        // neighbouring ones (`.xyz`)?
        let mut component = None;
        let mut width = 1;
        let mut end = place.end;
        if let (true, Some((_, _, false))) = (place.array.is_empty(), numeric(place.ty)) {
            if let Some(swizzle) = hlsl[end..].strip_prefix('.').map(|_| word_at(hlsl, end + 1)) {
                component = Some("xyzw".find(swizzle).map_or(String::new(), |first| format!("{}u", first * 4)));
                width = swizzle.len();
                end += 1 + swizzle.len();
            } else if hlsl[end..].starts_with('[') {
                let close = closing(hlsl, end)?;
                component = Some(format!("uint({}) * 4u", self.text(end + 1..close)?));
                end = close + 1;
            }
        }
        let next = hlsl[end..].trim_start();
        if ["+=", "-=", "*=", "/=", "%=", "|=", "&=", "^=", "<<=", ">>=", "++", "--"].iter().any(|op| next.starts_with(op))
            || ["++", "--"].iter().any(|op| hlsl[..at].ends_with(op)) {
            return Err(unknown());
        }
        if !next.starts_with('=') || next.starts_with("==") {
            return Ok(Some((self.load(buffer, &place)?, place.end)));
        }
        if !buffer.writable || !self.statement(at) || !place.array.is_empty() { return Err(unknown()); }
        let mut ty = place.ty.to_owned();
        if let Some(component) = component {
            if component.is_empty() { return Err(unknown()); }
            write!(place.offset, " + {component}").unwrap();
            ty.truncate(ty.trim_end_matches(|c: char| c.is_ascii_digit()).len());
            if width > 1 { write!(ty, "{width}").unwrap(); }
        }
        if !self.layout(&ty, &[])?.packed { return Err(format!("{ty} is packed differently on DX12")); }
        let value = skip_space(hlsl, end) + 1;
        let stop = top_level(hlsl, value..hlsl.len(), ';').ok_or_else(unknown)?;
        let value = self.text(value..stop)?;
        if value.trim_start().starts_with('{') { return Err(unknown()); }
        Ok(Some((format!("{}.Store<{ty} >({}, {})", buffer.name, place.offset, value.trim()), stop)))
    }

    /// `InterlockedAdd(buffer[i], ...)`; `None` when the target is not a storage buffer.
    fn atomic(&self, word: &str, after: usize) -> Result<Option<(String, usize)>, String> {
        let hlsl = self.hlsl;
        if !hlsl[after..].starts_with('(') { return Ok(None); }
        let target = skip_space(hlsl, after + 1);
        let name = word_at(hlsl, target);
        let Some(buffer) = self.buffer(name, target) else { return Ok(None) };
        let close = closing(hlsl, after)?;
        let place = self.place(buffer, target + name.len())?;
        let comma = skip_space(hlsl, place.end);
        // The byte-addressed atomics are unsigned; only a signed Min or Max would differ.
        let signed = place.ty == "int" && !matches!(word, "InterlockedMin" | "InterlockedMax");
        if (place.ty != "uint" && !signed) || !place.array.is_empty() || !buffer.writable || !hlsl[comma..].starts_with(',') {
            return Err(format!("atomic `{}`", &hlsl[after - word.len()..=close]));
        }
        Ok(Some((format!("{name}.{word}({}, {})", place.offset, self.text(comma + 1..close)?.trim()), close + 1)))
    }

    /// Whether a statement starts at `at`.
    fn statement(&self, at: usize) -> bool {
        self.hlsl[..at].trim_end().ends_with([';', '{', '}'])
    }
}
