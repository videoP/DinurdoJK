//! Writes the settings a shared program leaves open into its SPIR-V.
//!
//! [`super::reduce`] keeps a few per-material settings as specialization
//! constants, so one Slang compile serves every material that shares the rest.
//! Here they become ordinary constants and the code they switch off is removed,
//! which leaves what a compile with those settings would have produced, in a
//! fraction of the time. The driver never sees a specialization constant.
use spirv_tools::opt::{Optimizer, Passes};

const OP_DECORATE: u32 = 71;
const DECORATION_SPEC_ID: u32 = 1;
const OP_CONSTANT_TRUE: u32 = 41;
const OP_CONSTANT_FALSE: u32 = 42;
const OP_CONSTANT: u32 = 43;
const OP_SPEC_CONSTANT_TRUE: u32 = 48;
const OP_SPEC_CONSTANT_FALSE: u32 = 49;
const OP_SPEC_CONSTANT: u32 = 50;
const HEADER: usize = 5;

/// The passes up to `ConditionalConstantPropagation` settle every test of a
/// setting; what follows only removes code. Folding makes a constant of its own
/// for each expression, and until `UnifyConstant` merges the equal ones,
/// `Simplification` cannot see that both sides of a select are the same.
/// `VectorDCE` drops a feature that ends up in an unread vector component.
const PASSES: [Passes; 12] = [
    Passes::StripDebugInfo, Passes::FreezeSpecConstantValue, Passes::FoldSpecConstantOpAndComposite,
    Passes::UnifyConstant, Passes::Simplification, Passes::ConditionalConstantPropagation, Passes::DeadBranchElim,
    Passes::VectorDCE, Passes::AggressiveDCE, Passes::BlockMerge, Passes::RemoveUnusedInterfaceVariables,
    Passes::EliminateDeadConstant,
];

/// Each instruction as its opcode and words.
fn instructions(words: &[u32]) -> impl Iterator<Item = Result<(u32, &[u32]), String>> {
    let mut rest = words.get(HEADER..).unwrap_or_default();
    std::iter::from_fn(move || {
        let count = (rest.first()? >> 16) as usize;
        if count == 0 || count > rest.len() {
            rest = &[];
            return Some(Err("malformed SPIR-V instruction".into()));
        }
        let (instruction, next) = rest.split_at(count);
        rest = next;
        Some(Ok((instruction[0] & 0xffff, instruction)))
    })
}

/// `code` with each open setting (`SpecId`, value) an ordinary constant.
fn close(code: &[u32], late: &[(u32, u32)]) -> Result<Vec<u32>, String> {
    let mut values = std::collections::HashMap::new();
    for instruction in instructions(code) {
        if let (OP_DECORATE, &[_, target, DECORATION_SPEC_ID, id]) = instruction? {
            let value = late.iter().find(|&&(open, _)| open == id).ok_or_else(|| format!("no value for setting {id}"))?.1;
            values.insert(target, value);
        }
    }
    let mut out = code.get(..HEADER).ok_or("truncated SPIR-V")?.to_vec();
    for instruction in instructions(code) {
        let (op, words) = instruction?;
        let value = || values.get(&words[2]).copied().ok_or("a specialization constant without an id");
        match (op, words) {
            (OP_DECORATE, &[_, _, DECORATION_SPEC_ID, _]) => {}
            (OP_SPEC_CONSTANT_TRUE | OP_SPEC_CONSTANT_FALSE, &[_, ty, id]) => {
                let op = if value()? != 0 { OP_CONSTANT_TRUE } else { OP_CONSTANT_FALSE };
                out.extend([3 << 16 | op, ty, id]);
            }
            (OP_SPEC_CONSTANT, &[_, ty, id, _]) => out.extend([4 << 16 | OP_CONSTANT, ty, id, value()?]),
            _ => out.extend_from_slice(words),
        }
    }
    Ok(out)
}

/// The program `code` is with its open settings at these values.
pub(super) fn fill(code: &[u32], late: &[(u32, u32)], vertex: bool, target: spirv_tools::TargetEnv) -> Result<Vec<u32>, String> {
    let _profile = crate::slang_runtime::ShaderProfile::new("slang.fill");
    let closed = close(code, late)?;
    let mut optimizer = spirv_tools::opt::create(Some(target));
    for pass in PASSES {
        // It may also merge float constants. Passes drawn with an equal depth
        // test need positions that match to the last bit, so not here.
        if vertex && matches!(pass, Passes::Simplification) { continue; }
        optimizer.register_pass(pass);
    }
    let mut message = String::new();
    let filled = optimizer.optimize(&closed, &mut |text: spirv_tools::error::Message| { message = text.message; }, None)
        .map_err(|error| format!("filling in the settings: {error} {message}"))?;
    Ok(filled.as_words().to_vec())
}
