//! Small binary editor, not a second linker. Operates only on Naga's known
//! scalar/vector stubs; Khronos resolves all types, IDs, and imports.
use alloc::{format, string::String, vec::Vec};

const MAGIC: u32 = 0x0723_0203;
const NAME: u16 = 5;
const LINE: u16 = 8;
const MEMORY_MODEL: u16 = 14;
const ENTRY_POINT: u16 = 15;
const CAPABILITY: u16 = 17;
const FUNCTION: u16 = 54;
const PARAMETER: u16 = 55;
const FUNCTION_END: u16 = 56;
const FUNCTION_CALL: u16 = 57;
const DECORATE: u16 = 71;
const COMPOSITE_CONSTRUCT: u16 = 80;
const COMPOSITE_EXTRACT: u16 = 81;
const LABEL: u16 = 248;
const BRANCH: u16 = 249;
const RETURN_VALUE: u16 = 254;
const NO_LINE: u16 = 317;
const LINKAGE: u32 = 5;
const LINKAGE_ATTRIBUTES: u32 = 41;

fn opcode(inst: &[u32]) -> u16 { inst[0] as u16 }
fn instructions(words: &[u32]) -> Result<Vec<&[u32]>, String> {
    if words.len() < 5 || words[0] != MAGIC { return Err("invalid SPIR-V header".into()); }
    let mut rest = &words[5..];
    let mut out = Vec::new();
    while !rest.is_empty() {
        let len = (rest[0] >> 16) as usize;
        if len == 0 || len > rest.len() { return Err("invalid instruction length".into()); }
        let (inst, tail) = rest.split_at(len);
        out.push(inst);
        rest = tail;
    }
    Ok(out)
}
fn append(out: &mut Vec<u32>, op: u16, operands: &[u32]) {
    out.push((((operands.len() + 1) as u32) << 16) | u32::from(op));
    out.extend_from_slice(operands);
}
fn encode_string(s: &str) -> Vec<u32> {
    let mut bytes = s.as_bytes().to_vec();
    bytes.push(0);
    while bytes.len() % 4 != 0 { bytes.push(0); }
    bytes.chunks_exact(4).map(|b| u32::from_le_bytes(b.try_into().unwrap())).collect()
}
fn annotation(out: &mut Vec<u32>, id: u32, name: &str, import: bool) {
    let mut operands = Vec::from([id, LINKAGE_ATTRIBUTES]);
    operands.extend(encode_string(&format!("djk_library_v4_{name}")));
    operands.push(import as u32); // Export=0, Import=1
    append(out, DECORATE, &operands);
}

pub(super) fn make_linkable(words: &[u32], names: &[&str], import: bool) -> Result<Vec<u32>, String> {
    let insts = instructions(words)?;
    if !insts.iter().any(|i| opcode(i) == MEMORY_MODEL && i.get(1..) == Some(&[0, 1][..])) {
        return Err("only Logical GLSL450 memory model supported".into());
    }
    if insts.iter().any(|i| opcode(i) == DECORATE && i.get(2) == Some(&LINKAGE_ATTRIBUTES)) {
        return Err("unexpected existing import/export".into());
    }
    let first_fn = insts.iter().position(|i| opcode(i) == FUNCTION).ok_or("no functions")?;
    let globals = &insts[..first_fn];
    let functions = &insts[first_fn..];
    let mut symbols = Vec::new();
    for &name in names {
        let encoded = encode_string(name);
        let mut ids = globals.iter().filter_map(|i| {
            (opcode(i) == NAME && i.get(2..) == Some(encoded.as_slice())).then(|| i[1])
        });
        let id = ids.next().ok_or_else(|| format!("missing OpName for {name}"))?;
        if ids.next().is_some() { return Err(format!("ambiguous OpName for {name}")); }
        if globals.iter().any(|i| opcode(i) == ENTRY_POINT && i.get(2) == Some(&id)) {
            return Err("entry point is not a library function".into());
        }
        symbols.push((id, name));
    }
    if !import && globals.iter().any(|i| opcode(i) == ENTRY_POINT) { return Err("library has an entry point".into()); }
    let mut declarations = Vec::new();
    let mut definitions = Vec::new();
    let mut removed_ids = Vec::new();
    let mut found = 0;
    let mut rest = functions;
    while !rest.is_empty() {
        let head = rest[0];
        if opcode(head) != FUNCTION || head.len() != 5 { return Err("unexpected function start".into()); }
        let end = rest.iter().position(|i| opcode(i) == FUNCTION_END).ok_or("unterminated function")?;
        let function = &rest[..=end];
        rest = &rest[end + 1..];
        let id = head[2];
        if symbols.iter().any(|(symbol, _)| *symbol == id) {
            found += 1;
            if import {
                // Naga emits a prelude block followed by the return block.
                // Accept only that simple stub shape, optionally with an
                // argument splat (and debug lines).
                let body_at = function.iter().position(|i| opcode(i) == LABEL).ok_or("stub has no label")?;
                if !function[1..body_at].iter().all(|i| opcode(i) == PARAMETER) { return Err("unexpected stub parameters".into()); }
                let params: Vec<_> = function[1..body_at].iter().filter_map(|i| i.get(2).copied()).collect();
                let mut returns = 0;
                let mut constructed = None;
                for inst in &function[body_at..end] {
                    match opcode(inst) {
                        LABEL if inst.len() == 2 => removed_ids.push(inst[1]),
                        BRANCH | LINE | NO_LINE => {},
                        // Phase 4 supports a vector stub created by splatting
                        // one scalar argument. Only allow that exact shape.
                        COMPOSITE_CONSTRUCT if (5..=7).contains(&inst.len()) && constructed.is_none()
                            && params.contains(&inst[3]) && inst[3..].iter().all(|v| *v == inst[3]) => {
                            constructed = Some(inst[2]); removed_ids.push(inst[2]);
                        },
                        // A scalar stub may read component zero of a vector argument.
                        COMPOSITE_EXTRACT if inst.len() == 5 && constructed.is_none()
                            && params.contains(&inst[3]) && inst[4] == 0 => {
                            constructed = Some(inst[2]); removed_ids.push(inst[2]);
                        },
                        RETURN_VALUE if inst.len() == 2 && (params.contains(&inst[1]) || constructed == Some(inst[1])) => returns += 1,
                        _ => return Err("unexpected instruction in stub".into()),
                    }
                }
                if returns != 1 { return Err("stub return mismatch".into()); }
                for inst in &function[..body_at] { declarations.extend_from_slice(inst); }
                declarations.extend_from_slice(function[end]);
                continue;
            }
        } else if !import {
            // Isolated library must not bring along an unknown helper body.
            return Err("unexpected function in isolated library".into());
        }
        for inst in function { definitions.extend_from_slice(inst); }
    }
    if found != symbols.len() { return Err("missing selected function definition".into()); }
    if import && !functions.iter().any(|i| opcode(i) == FUNCTION_CALL && i.get(3).is_some_and(|id| symbols.iter().any(|(s, _)| s == id))) {
        return Err("no selected function calls in consumer".into());
    }
    // Insert annotations immediately before the first type declaration. Naga
    // always emits OpTypeVoid (or another core type) before constants/globals.
    let types_at = globals.iter().position(|i| (19..=39).contains(&opcode(i))).ok_or("no types")?;
    let mut result = words[..5].to_vec();
    if !globals.iter().any(|i| opcode(i) == CAPABILITY && i.get(1) == Some(&LINKAGE)) {
        append(&mut result, CAPABILITY, &[LINKAGE]);
    }
    for (idx, inst) in globals.iter().enumerate() {
        if idx == types_at {
            for &(id, name) in &symbols { annotation(&mut result, id, name, import); }
        }
        if matches!(opcode(inst), NAME | DECORATE) && inst.get(1).is_some_and(|id| removed_ids.contains(id)) { continue; }
        result.extend_from_slice(inst);
    }
    result.extend(declarations);
    result.extend(definitions);
    Ok(result)
}

pub(super) fn is_executable(words: &[u32]) -> bool {
    instructions(words).is_ok_and(|insts| {
        insts.iter().any(|i| opcode(i) == ENTRY_POINT) && !insts.iter().any(|i|
            (opcode(i) == CAPABILITY && i.get(1) == Some(&LINKAGE)) ||
            (opcode(i) == DECORATE && i.get(2) == Some(&LINKAGE_ATTRIBUTES)))
    })
}

/// Local cached library still has explicit exports and no entry point. The
/// native link step subsequently validates its full contents with Khronos.
pub(super) fn is_library(words: &[u32]) -> bool {
    instructions(words).is_ok_and(|insts| {
        !insts.iter().any(|i| opcode(i) == ENTRY_POINT)
            && insts.iter().any(|i| opcode(i) == CAPABILITY && i.get(1) == Some(&LINKAGE))
            && insts.iter().any(|i| opcode(i) == DECORATE && i.get(2) == Some(&LINKAGE_ATTRIBUTES))
    })
}
