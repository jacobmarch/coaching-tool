# Task ledger

Base revision for this slice: `cffcdc0` (initial commit). States: queued, ready, active, review, blocked, integrated. Only the lead marks `integrated`, after checking the combined tree.

| ID | Status | Owner / path | Evidence and notes |
|---|---|---|---|
| T00 | review | Lead / root | Workspace, npm lockfile, Cargo.lock, `npm run build` and `cargo build -p coaching-tool` pass. Native window ran under Xvfb for 25 s without crashing and created the workspace database. Clippy `-D warnings` and fmt pass. Windows build not run (Linux container). |
| T01 | review | Lead / contracts | Typed `StrategyId`, `CoreError` with stable codes, `WireError` (camelCase), `Side`, draft and summary types. Shared-fixture parity test between Rust and TypeScript is **not yet written**; types are mirrored by hand. |
| T02 | review | Data / storage | `Store`, migration 1, revisions, stale-write rejection, failed-migration rollback, restart on disk. 15 Rust tests in `crates/coach-core`. Draft recovery after an interrupted session is **not yet built**. |
| T03 | queued | Design / ui and shell | Only a minimal sidebar and primitives exist. No tabs, inspector, palette, or shortcut registry. |
| T04 | queued | Media / probes/youtube | Not started. Needs packaged Windows playback check. |
| T05 | queued | Editor / tactical/geometry | Not started. |
| T06 | review | Playbook / strategies | Create, list, open, edit, autosave at 750 ms, Ctrl+S, save status, stale-write message. Frontend tests cover the save state machine and validation. A real end-to-end journey (quit, reopen, Retry) has not been driven in the native window. |
| T07 | queued | Roster / teams | Not started. |
| T08 to T27 | queued | see brief section 8 | Not started. |

## Commands that were run

- `cargo test -p coach-core`: 15 passed.
- `cargo fmt --all -- --check`: clean.
- `cargo clippy --all-targets -- -D warnings`: clean.
- `npm run build` (tsc strict + vite build): passes.
- `npx vitest run`: 9 passed.
- `cargo build -p coaching-tool` then `xvfb-run -a ./target/debug/coaching-tool`: ran until the 25 s timeout, no crash.

## Unverified

- Windows packaging, installer, and upgrade (T27).
- YouTube playback in the packaged app (T04, T17). Blocked on an authorized embeddable sample.
- Performance budgets and synthetic 5,000-strategy / 20,000-round datasets (section 9).
- Keyboard and screenshot review at 1280×720, 1920×1080 and 125/150% scaling.
