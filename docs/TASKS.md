# Task ledger

Base revision for this slice: `cffcdc0` (initial commit). States: queued, ready, active, review, blocked, integrated. Only the lead marks `integrated`, after checking the combined tree.

| ID | Status | Owner / path | Evidence and notes |
|---|---|---|---|
| T00 | review | Lead / root | Workspace, npm lockfile, Cargo.lock, `npm run build` and `cargo build -p coaching-tool` pass. Native window ran under Xvfb for 25 s without crashing and created the workspace database. Clippy `-D warnings` and fmt pass. Windows build not run (Linux container). |
| T01 | review | Lead / contracts | Typed `StrategyId`, `CoreError` with stable codes, `WireError` (camelCase), `Side`, draft and summary types. Shared-fixture parity test between Rust and TypeScript is **not yet written**; types are mirrored by hand. |
| T02 | review | Data / storage | `Store`, migration 1, revisions, stale-write rejection, failed-migration rollback, restart on disk. 15 Rust tests in `crates/coach-core`. Draft recovery after an interrupted session is **not yet built**. |
| T03 | review (palette and tabs added) | Design / ui and shell | Document tabs with close and neighbour selection, sidebar toggle (Ctrl+B), Ctrl+W, persisted session (open tabs, active tab, sidebar). Inactive documents unmount and flush pending edits. Tab reducer tested (5 tests). Not yet built: inspector, Ctrl+K palette, Ctrl+P, shortcut reference, panel resizing, screenshots at 1920×1080 and 125/150% scaling. Evidence: `docs/evidence/tabs-two-open.png`. |
| T04 | partial | Media / probes/youtube | URL parser and host allowlist (28 tests). Film Room iframe player and CSP `frame-src` added. Playback unverified: this container cannot reach youtube.com. Sample ID from Google's docs. See `docs/research/youtube-spike.md`. |
| T05 | partial | Editor / tactical/geometry | `src/features/tactical/geometry.ts`: letterboxing, inverse transforms, zoom at cursor, calibrated distance, round-trip tests at three aspects and four zooms. Board prototype uses it for placement. No zoom or pan in the UI yet. |
| T06 | review | Playbook / strategies | Create, list, open, edit, autosave at 750 ms, Ctrl+S, save status, stale-write message. Quit-and-reopen journey run in the native window under Xvfb: title, notes and revision 3 survived a quit and relaunch. Evidence: `docs/evidence/quit-reopen-edited.png`, `quit-reopen-reopened.png`. Retry-after-failure path not driven. |
| T07 | review | Roster / teams | Migration 2 (player, team, season, membership; one open place per player per season). Renames keep history by ID. Roster screen (tab "Roster"): create team and season, add players, end a place, player history. Checked in the native window: roster survived a restart. 6 Rust tests. Not yet: substitution workflow, bulk roster edits, rename test in the UI. Historical lineup snapshots belong to T14. |
| T08 to T27 | queued | see brief section 8 | Not started. |

## Commands that were run

- `cargo test -p coach-core`: 38 passed (after compositions).
- `npx vitest run`: 98 passed.
- `cargo fmt --all -- --check`: clean.
- `cargo clippy --all-targets -- -D warnings`: clean.
- `npm run build` (tsc strict + vite build): passes.
- `cargo build -p coaching-tool` then `xvfb-run -a ./target/debug/coaching-tool`: ran until the 25 s timeout, no crash.
- Native journey under Xvfb with xdotool: created a strategy, typed notes, renamed, Ctrl+S, quit (SIGTERM), relaunch, data present, verified in SQLite.
- `npx vitest run`: 28 passed (after tabs and parser were added).
- GitHub Actions run 52377455270 (commit with the .ico fix): Ubuntu checks passed (typecheck, Vitest, build, fmt, clippy, coach-core tests, release build). Windows job passed: coach-core tests, `npm run tauri build` produced MSI and NSIS, uploaded as artifact `windows-installers` (about 7 MB). The first run failed on a missing .ico in bundle.icon; fixed in the next commit.
- The installers were built by CI and have not been installed or run on a Windows machine.

## Unverified

- Windows packaging, installer, and upgrade (T27).
- YouTube playback in the packaged app (T04, T17). Blocked on an authorized embeddable sample.
- Performance budgets and synthetic 5,000-strategy / 20,000-round datasets (section 9).
- Keyboard and screenshot review at 1280×720, 1920×1080 and 125/150% scaling.

## Tactical board prototype (T10, partial)
- `src/features/tactical/board.ts`: versioned document (schema 1, refuses newer schemas as read-only), marker commands, bounded history (100 steps), one undo step per drag, cancelled drags leave no history, redo cleared on divergent edits. 12 tests.
- `src/features/tactical/BoardView.tsx`: SVG board on a generic placeholder grid (no licensed map art). Click to place, drag to move, Delete, Ctrl+Z / Ctrl+Shift+Z, Escape cancels a drag. Verified in the native window (placement and drag).
- Board persistence: migration 3 (`tactical_document`, one board per strategy, revisioned, stale writes rejected). Validation refuses newer schemas, bad coordinates and more than 500 markers. `src/features/tactical/BoardView.tsx` opens per strategy from the editor's "Open board" button. Saves 750 ms after the last edit and on leaving the tab. Verified in the native window: markers survived a restart (DB row, revision 1). A board from a newer app opens read-only.
- Inspector for the selected marker (label, exact X and Y), Bring to front, snapping to 2.5% grid (Shift disables it). 
- Lines, arrows and circular areas with a radius inspector. Layers panel that hides and shows layers. Marquee and Shift multi-select. Ctrl+C, Ctrl+V and Ctrl+D. Tool keys V, M, L, A, Q. Validation covers every new part.
- Still not built: a full pass on keyboard and screenshots at 1920×1080 and 125/150%, and polygon areas. Undo history is in memory and is not saved to disk.
- Tests: 28 Rust tests cover the board store (create, revision, stale write, restart, unknown strategy, the FK delete guard, validation) and the upgrade from schema 2. 73 frontend tests cover board edits, history and inspector ordering.

| T11 | partial | Editor / tactical/timeline | `timeline.ts`: scene-at-time (half-open, holds across gaps, backward seek equals direct evaluation), stages with overlap and range validation, speed-based travel time, trim by moving a key between its neighbours, sync points with offset resolution and cycle and missing-item rejection. 98 frontend tests including the section 5 boundary cases. Board keyframes are saved and validated. Not yet: stage and sync and trim UI, path-length playback at a fixed speed, and the Rust side for stages and sync. |

| T09 | partial | Playbook / compositions | Core and screen for compositions, versions, copies and swaps. Synthetic catalog only. |
