//! Replay only the approved local-layout repair for the two measured GPL stages.
use super::{slang_fragment_probe::load_replacement, word_digest};
use std::{path::PathBuf, sync::OnceLock};

struct Fixture {
    target: String,
    directory: PathBuf,
    words: OnceLock<Result<Vec<u32>, String>>,
}

fn fixtures() -> Option<&'static [Fixture]> {
    static FIXTURES: OnceLock<Option<Vec<Fixture>>> = OnceLock::new();
    FIXTURES
        .get_or_init(|| {
            let root = PathBuf::from(std::env::var_os("DINURDOJK_VK_LOCAL_LAYOUT_DIR")?);
            let targets = std::env::var("DINURDOJK_VK_LOCAL_LAYOUT_TARGETS").ok()?;
            let mut fixtures = Vec::with_capacity(2);
            for target in targets.split(',') {
                if fixtures.len() == 2
                    || !root.is_absolute()
                    || target.len() != 64
                    || !target.bytes().all(|byte| byte.is_ascii_hexdigit())
                {
                    eprintln!("[VK LOCAL LAYOUT] expected an absolute directory and up to two SHA-256 targets");
                    return None;
                }
                let target = target.to_ascii_lowercase();
                fixtures.push(Fixture {
                    directory: root.join(&target),
                    target,
                    words: OnceLock::new(),
                });
            }
            Some(fixtures)
        })
        .as_deref()
}

pub(super) fn enabled() -> bool {
    fixtures().is_some()
}

pub(super) fn candidate(original: &[u32], entry: &str) -> Option<Vec<u32>> {
    if entry != "fs_main" {
        return None;
    }
    let digest = word_digest(original);
    let fixture = fixtures()?
        .iter()
        .find(|fixture| fixture.target == digest)?;
    match fixture.words.get_or_init(|| {
        load_replacement(
            &fixture.directory,
            "DJK_LOCAL_LAYOUT_V1",
            &digest,
            original,
            entry,
        )
    }) {
        Ok(words) => Some(words.clone()),
        Err(error) => {
            eprintln!("[VK LOCAL LAYOUT] rejected {digest}: {error}");
            None
        }
    }
}
