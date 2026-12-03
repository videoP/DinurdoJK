//! Tooling that builds a whole emote library from a Fortnite-style source
//! export (one folder per item with `Item.json`, `PlaybackMetadata.json`, PSA
//! clips and decoded audio next to it).
//!
//! * `batch` converts every item to a bundle (montages grouped into variants,
//!   sound graphs mixed, retargeted to the chosen model);
//! * `discovery` reads the montage structure for `batch`;
//! * `catalog` derives which items are variations of one another from item
//!   links and asset paths, never from names or ID prefixes;
//! * `presentation_import` bakes props and effects into existing bundles;
//! * `shipping`, `reground` and `reconcile` re-pack, recalibrate and repair an
//!   existing library without touching what did not change;
//! * `loop_audit` measures loop seams.
//!
//! The source export itself is produced by an external exporter that is not part
//! of this repository (see EXPORT-AUDIT.md for the layout the tooling expects).
//! Nothing here is needed to *play* emotes.
#![allow(clippy::too_many_arguments)]

pub mod batch;
pub mod catalog;
pub mod discovery;
pub mod loop_audit;
pub mod pose_pool;
pub mod presentation_import;
pub mod reconcile;
pub mod reground;
pub mod shipping;

// What the tool modules share (they glob-import this module as `super::*`).
pub(crate) use crate::compiler::{
    compile_recipe, ground_mesh, read, relative, target_from_model, text, DEFAULT_TARGET_MODEL,
};
pub(crate) use crate::{audio_mix, montage, Bundle, MAX_MEMBER_BYTES};
pub(crate) use serde_json::{json, Value};
pub(crate) use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

// Library repair and shipping commands share bounded worker fan-out and report
// collection. The caller retains its own per-bundle work and publication rules.
fn run_bundle_jobs(
    files: &[PathBuf],
    jobs: usize,
    progress_label: &str,
    work: impl Fn(&Path) -> Result<Value, String> + Sync,
    finish: impl FnOnce(Vec<Value>, Vec<String>) -> Result<(), String>,
) -> Result<(), String> {
    use std::sync::atomic::{AtomicUsize, Ordering};

    let next = AtomicUsize::new(0);
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::scope(|scope| {
        for _ in 0..jobs.clamp(1, 8) {
            let tx = tx.clone();
            let next = &next;
            let work = &work;
            scope.spawn(move || loop {
                let n = next.fetch_add(1, Ordering::Relaxed);
                let Some(path) = files.get(n) else { break };
                let result = work(path);
                if tx.send((path.clone(), result)).is_err() {
                    break;
                }
            });
        }
        drop(tx);
        let mut records = Vec::new();
        let mut errors = Vec::new();
        for (path, result) in rx {
            match result {
                Ok(v) => records.push(v),
                Err(e) => errors.push(format!("{}: {e}", path.display())),
            }
            let done = records.len() + errors.len();
            if done % 25 == 0 || done == files.len() {
                println!("{progress_label} {done}/{} ({} errors)", files.len(), errors.len());
            }
        }
        records.sort_by_key(|r| r["id"].as_str().unwrap_or("").to_owned());
        finish(records, errors)
    })
}
