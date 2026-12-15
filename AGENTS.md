# DinurdoJK agent instructions

## Project and scope

- DinurdoJK is a Rust/WGPU Jedi Academy / JK2 client. Preserve protocol, gameplay, rendering, and mod compatibility unless the task explicitly changes them.
- Read the affected types, callers, neighboring modules, and existing caches before changing an implementation. Inspect the working tree first and preserve unrelated work.
- For parity work, identify the applicable game/mod behavior and reference implementation. Use OpenJK, TaystJK, and applicable JK2MV/MVSDK sources; if they disagree, state which behavior this path must preserve instead of mixing them silently.
- Keep durable repository rules here. Add a nested `AGENTS.md` only for rules specific to that subtree, and read applicable nested files before editing there. A file under `Development Docs/Patch20` does not govern sibling source trees under `crates/`.
- Keep task findings, measurements, and investigation order in audit documents, not in permanent instructions. See [RUST_AUDIT.md](<Development Docs/RUST_AUDIT.md>) for the November 11, 2026 handoff review; recheck findings against current code before acting on them.

## Standing preference: minimal verification and concise work

- Default to source inspection, reasoning, and direct edits. The user has explicitly rejected excessive testing, repeated compilation, and token-heavy verification loops (2026-11-16).
- Do not routinely run tests, GPU checks, capture matrices, benchmarks, or builds.
- When a brief compile-error check is useful, use `.\build.ps1 -Faster -Output C:\Games\JK` with the existing `target/faster` cache. Batch edits first; repeat only to resolve a compile error or after a material correction.
- Run `-Fast`, release builds, tests, Clippy, or runtime capture/benchmark sessions only when the user explicitly requests them. Do not ask for these routinely; finish the authorized edits and state briefly what was not run.
- Keep investigation, progress updates, and delivery concise. Prefer a direct logical fix over expanding the verification scope.

## Build and cache rules

Disk space is a hard user constraint.

- Include `-Output C:\Games\JK` on game builds unless the user names another destination. Use `-Fast` only when explicitly requested.
- Never create extra target directories (no `CARGO_TARGET_DIR`, `CARGO_BUILD_TARGET_DIR`, or `--target-dir` overrides), debug or custom profiles, or copies of build trees or binaries. Reuse `target/fast`, `target/faster`, and `target/release`; worktrees share the main checkout's target.
- Build and test only `-p DinurdoJK` with default features. Do not use `--workspace`, `--all-targets`, or `--all-features`. Do not run `cargo check` or `cargo clippy` in place of a build. Do not casually change Cargo features, profiles, or dependency versions.
- Keep compiler flags identical to the selected `build.ps1` mode. Check disk space before substantial compilation and stop if headroom is short.
- `build.ps1` prunes superseded caches after each successful build; do not bypass it. Never delete any other cache or target content without an explicit user instruction.
- Full wording and rationale: [Build and cache policy](<Development Docs/Agent Rules/Build and cache policy.md>).

## Code rules

- Before cloning to resolve a borrow conflict, try a narrower borrow. Add a cache only with a defined key, invalidation, lifetime, and memory bound. Do not add `unsafe`, synchronization, or interior mutability to bypass an ownership problem.
- Separate structural refactors from behavior fixes and performance changes.
- Distinguish source-confirmed, suspected, and measured performance claims; do not claim FPS gains without measurements. Preserve multiplayer frame time, lazy pipeline specialization, and authored material, PVS, and lighting behavior.
- Full guidance: [Rust ownership and architecture](<Development Docs/Agent Rules/Rust ownership and architecture.md>) and [Performance and compatibility review](<Development Docs/Agent Rules/Performance and compatibility review.md>).

## Verification and delivery

- Docs-only and read-only tasks need no compilation; source edits do not automatically need a build or tests.
- Update all callers and test fixtures, including ignored tests, when changing signatures or fields.
- Report the problem, changed files, preserved behavior, verification actually performed, and unresolved risks.
- Full wording: [Performance and compatibility review](<Development Docs/Agent Rules/Performance and compatibility review.md>).
