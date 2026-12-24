//! Which stored SPIR-V belongs to which program.
//!
//! A slot is found by its settings and source. This index finds the same code
//! by what it does: the hash of the source [`super::reduce`] leaves. When a
//! slot misses, a program that was ever built, for any slot, is not built again.
//!
//! `programs.log` holds one line per program: its id, the SHA-256 of its
//! unmapped SPIR-V, and a check. It is only appended to, and shortened at
//! startup. A line whose code is gone, or that was cut short, is an ordinary
//! miss.
use super::{hex_id, shared_cache_path, spirv_store};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::io::Write;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, Weak};

const FILE: &str = "programs.log";
/// About 30,000 lines; the newest half is kept.
const MAX_BYTES: usize = 4 << 20;

type Id = [u8; 32];

type Programs = HashMap<Id, Id>;
/// The unmapped SPIR-V of a program, once it is there.
pub(super) type Code = Arc<Mutex<Option<Arc<[u32]>>>>;

fn id(text: &str) -> Option<Id> {
    if text.len() != 64 || !text.is_ascii() { return None; }
    let mut id = [0; 32];
    for (i, byte) in id.iter_mut().enumerate() { *byte = u8::from_str_radix(&text[2 * i..2 * i + 2], 16).ok()?; }
    Some(id)
}

fn check(fields: &str) -> String {
    hex_id(&Sha256::digest(fields).into())[..8].to_owned()
}

fn line(program: &Id, content: &Id) -> String {
    let fields = format!("{} {}", hex_id(program), hex_id(content));
    format!("{fields} {}\n", check(&fields))
}

fn read(programs: &mut Programs, text: &str) {
    for line in text.lines() {
        let Some((fields, sum)) = line.rsplit_once(' ') else { continue };
        if check(fields) != sum { continue; }
        if let Some((Some(program), Some(content))) = fields.split_once(' ').map(|(a, b)| (id(a), id(b))) {
            programs.insert(program, content);
        }
    }
}

fn programs(root: &Path) -> MutexGuard<'static, Programs> {
    static PROGRAMS: OnceLock<Mutex<Programs>> = OnceLock::new();
    PROGRAMS.get_or_init(|| {
        let mut programs = Programs::default();
        // A test build also knows the player's programs, which it only reads.
        if let Some(text) = shared_cache_path(&root.join(FILE)).and_then(|path| std::fs::read_to_string(path).ok()) {
            read(&mut programs, &text);
        }
        let path = root.join(FILE);
        if let Ok(text) = std::fs::read_to_string(&path) {
            if text.len() > MAX_BYTES {
                let half = text.len() - MAX_BYTES / 2;
                let start = text.as_bytes()[half..].iter().position(|&b| b == b'\n').map_or(text.len(), |at| half + at + 1);
                spirv_store::write_atomic(&path, text[start..].as_bytes());
                read(&mut programs, &text[start..]);
            } else {
                read(&mut programs, &text);
            }
        }
        Mutex::new(programs)
    }).lock().unwrap_or_else(|p| p.into_inner())
}

/// The unmapped SPIR-V last stored for `program`.
pub(super) fn find(root: &Path, program: &Id) -> Option<Vec<u32>> {
    let content = *programs(root).get(program)?;
    let code = spirv_store::code(root, &content).or_else(|| spirv_store::code(&shared_cache_path(root)?, &content))?;
    Some(code.chunks_exact(4).map(|word| u32::from_le_bytes(word.try_into().unwrap())).collect())
}

/// Notes that `code`, now stored by some slot, is `program`.
pub(super) fn record(root: &Path, program: &Id, code: &[u8]) {
    let content = Sha256::digest(code).into();
    let mut programs = programs(root);
    if programs.insert(*program, content) == Some(content) { return; }
    // One write per line, so lines of two games do not mix.
    let _ = std::fs::create_dir_all(root);
    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(root.join(FILE)) {
        let _ = file.write_all(line(program, &content).as_bytes());
    }
}

/// Locked while `program` is looked up or built, so that a second stage that
/// turns out to be the same program waits for it instead of building it too.
/// Holds the code for those that waited.
pub(super) fn building(program: &Id) -> Code {
    static BUILDING: Mutex<Option<HashMap<Id, Weak<Mutex<Option<Arc<[u32]>>>>>>> = Mutex::new(None);
    let mut building = BUILDING.lock().unwrap_or_else(|p| p.into_inner());
    let building = building.get_or_insert_default();
    building.retain(|_, code| code.strong_count() != 0);
    if let Some(code) = building.get(program).and_then(Weak::upgrade) { return code; }
    let code = Code::default();
    building.insert(*program, Arc::downgrade(&code));
    code
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn damaged_lines_are_ignored() {
        let good = line(&[2; 32], &[3; 32]);
        let mut programs = Programs::default();
        read(&mut programs, &format!("{good}{}\n{}", &good[..100], good.replace("0303", "0304")));
        assert_eq!(programs, HashMap::from([([2; 32], [3; 32])]));
    }
}
