# Task ledger

Base revision for this slice: `cffcdc0` (initial commit). States: queued, ready, active, review, blocked, integrated. Only the lead marks `integrated`, after checking the combined tree.

| ID | Status | Owner / path | Evidence and notes |
|---|---|---|---|
| T00 | review | Lead / root | Workspace, npm lockfile, Cargo.lock, `npm run build` and `cargo build -p coaching-tool` pass. Native window ran under Xvfb for 25 s without crashing and created the workspace database. Clippy `-D warnings` and fmt pass. Windows build not run (Linux container). |
| T01 | review | Lead / contracts | Typed `StrategyId`, `CoreError` with stable codes, `WireError` (camelCase), `Side`, draft and summary types. Shared-fixture parity test between Rust and TypeScript is **not yet written**; types are mirrored by hand. |
| T02 | review | Data / storage | `Store`, migration 1, revisions, stale-write rejection, failed-migration rollback, restart on disk. 15 Rust tests in `crates/coach-core`. Strategy draft recovery (`src/services/draftStore.ts`, banner in the editor) is built and was checked natively: typed an edit, force-killed the app, relaunched, recovered, and the text saved at revision 2. |
| T03 | review (palette and tabs added) | Design / ui and shell | Document tabs with close and neighbour selection, sidebar toggle (Ctrl+B), Ctrl+W, persisted session (open tabs, active tab, sidebar). Inactive documents unmount and flush pending edits. Tab reducer tested (5 tests). Not yet built: inspector, Ctrl+K palette, Ctrl+P, shortcut reference, panel resizing, screenshots at 1920×1080 and 125/150% scaling. Evidence: `docs/evidence/tabs-two-open.png`. |
| T04 | partial | Media / probes/youtube | URL parser and host allowlist (28 tests). Film Room iframe player and CSP `frame-src` added. Playback unverified: this container cannot reach youtube.com. Sample ID from Google's docs. See `docs/research/youtube-spike.md`. |
| T05 | partial | Editor / tactical/geometry | `src/features/tactical/geometry.ts`: letterboxing, inverse transforms, zoom at cursor, calibrated distance, round-trip tests at three aspects and four zooms. Board prototype uses it for placement. No zoom or pan in the UI yet. |
| T06 | review | Playbook / strategies | Create, list, open, edit, autosave at 750 ms, Ctrl+S, save status, stale-write message. Quit-and-reopen journey run in the native window under Xvfb: title, notes and revision 3 survived a quit and relaunch. Evidence: `docs/evidence/quit-reopen-edited.png`, `quit-reopen-reopened.png`. Retry-after-failure path not driven. |
| T07 | review | Roster / teams | Migration 2 (player, team, season, membership; one open place per player per season). Renames keep history by ID. Roster screen (tab "Roster"): create team and season, add players, end a place, player history. Checked in the native window: roster survived a restart. 6 Rust tests. Not yet: substitution workflow, bulk roster edits, rename test in the UI. Historical lineup snapshots belong to T14. |
| T08 | queued | Notes | Not started. Brief section 4 (Notes): title, Markdown, tags, dates, search, cross-links. |
| T09 | partial | Playbook / versions | Publish freezes the draft, board, calibration (inside the board), composition and referenced ability definitions. Restore as a new draft. Versions are immutable (database triggers). Older versions read as not recorded. Version history panel in the editor. Not done: revision notes, compare, duplicate, archive, search. |
| T10 | partial | Editor / board | Board with markers, lines, areas, layers, multi-select, copy/paste, undo. Not checked against all section 5 items (snapping options, group, lock, precise inspector, waypoints). |
| T11 | partial | Editor / timeline | Stages, sync points (cycle refused), key time trim inputs in the board document and UI. Speed and per-player tracks not built. |
| T12 | review | Tactical / abilities | Abilities on the board: a placed area can carry an ability (slot C/Q/E/X, agent, delay, duration, radius). Values are copied into the area, so catalog edits never rewrite published versions. Unverified by default, shown dashed as an estimate. Native check: placed, inspected and persisted after relaunch (`docs/evidence/ability-placed-on-board.png`). Migration: none; validated in `tactical.rs` (`MAX_ABILITY_MS` 600000). Tests: `tests/tactical.rs`, `tests/ability_versions.rs`, `abilities.test.ts`. |
| T13 | review | Tactical / presentation and exports | Presentation mode (full screen, Space and arrows, layer toggles, title and instructions). Exports: PNG (2560×1440, rendered in the webview), vector one-page A4 landscape PDF, and JSON (`coaching-strategy` v1). Private notes are left out by default; players, observations, film links and round results are never exported. JSON import validates before creating anything. Files go to `<app data>/exports/`. Native checks: presentation playing, export panel saved all three files, PDF rendered with pdftoppm. Not checked natively: JSON import through the UI, and the save dialog (deferred, see D019). Evidence: `docs/evidence/presentation-playing.png`, `export-panel-saved.png`, `strategy-sheet-sample.pdf`. |
| T09 agent catalog | partial | Catalog / agents | Agents with per-patch source and confidence, ability lines with range, radius and duration (unknown by default, unverified), renames without touching published versions. No live source lookup: proxy refuses the Riot and fandom hosts. |
| T14 | partial | Matches / attempts | Matches and sessions (migration 5), quick W/L entry with undo, correction, resume (native checked). Attempts store kind, stage, outcome and round link, one primary per round, version link, unassigned and free labels. Not done: attempts UI, detailed rounds, side and overtime correction beyond the existing overtime toggle. |
| T15 | partial | Matches / quick entry | Quick entry with a 400 ms repeat guard and visible cue, native check (eight rounds, double press, undo, correction, restart). Not done: side correction, detailed rounds, scoreboard totals. |
| T25 | partial | Backup | Backup folder (VACUUM INTO), verified copies, restore staged and applied at startup with a `.before-restore` copy, snapshot before each migration, daily automatic backups keeping seven, recovery screen when the workspace cannot open. Native checks done: backup, change, restore, relaunch; clean profile restore; corrupted backup refused. Not done: restore to a fresh profile through the installer, and a Windows run. |
| T16 | partial | Import / imports | Keyboard grid and tab-separated paste into the preview (see handoff). CSV pipeline not yet reviewed against section 4. |
| T17 | partial | Media / film | Film Room library in migration 21: videos by validated 11-character ID, several maps per video, several recordings per map (segments may share a recorded map), timestamped markers in ms, marker links to strategies and players, stale-edit checks, offline. Player uses the YouTube widget API with a readiness wait and a silent-failure message. Not verified: real playback in the packaged app (this container cannot reach youtube.com). |
| T18 | partial | Coaching / observations | Migration 22. Observations with players, normalized tags (the brief's defaults plus custom), hero flags per team (unknown allowed), separate design and execution ratings, and evidence links to attempts and Film Room markers in both directions. Film Room has an "Observe" form per clip. Not built: reconciliation after later edits, and an attempt-side jump to its clip in the playbook. |
| T19 | review (reported rates added) | Analytics / metrics | `analytics.rs`: win/loss with raw, excluded and friendly-hero views, ADR with coverage, K/D, KDA, opening success, sample standard deviation, filters with rolling last-N maps, mistake tag counts. Both golden fixtures pass with exact figures (21 tests in `tests/analytics.rs`). Tauri command `analytics_summary`. Charts and dashboards are T20. |
| T20 | review | Analytics / reports | Analytics tab with filters; win and loss by version, map, team and composition; per-player rates with coverage; each group row drills into the same records (`analytics_drill` with `group`, `analytics_rate_records`). Composition and team IDs come from stored data, not names (D017). Tests: `tests/dashboards.rs` (4), `analyticsApi.test.ts`. Not checked: performance on the 5,000-strategy synthetic dataset. |
| T21 | review | Coaching / development | Player profile screen (Profiles tab): measured ADR, ACS and KAST with coverage, map splits by map name (D018), observations, coach assessments against rubric 2026.1, objectives with status history and clip linking. Core in `development.rs` (5 tests) and `dashboards.rs`; migration 24. Composition breakdowns are on the Analytics tab (T20). |
| T22 | review | Coaching / practice | Practice plans (Practice tab, migration 25): dated plans and templates, ordered activities with minutes, kind, players, strategy and clip links, attendance, goals, debrief with status history (kept on reopen), follow-ups. Templates copy activities and assignments only. Suggestions show goals due and mistakes repeated on two or more primary attempts; nothing is added without the coach choosing it (D020). Tests: `tests/practice.rs` (10), `practice.test.ts` (7). Native checks: template to practice, activity save, complete, follow-up, reopen with debrief kept (`docs/evidence/practice-*.png`). Not checked natively: attendance and goal linking (test data had no roster players or open goals; core-tested). |
| T23, T24, T26, T27 | queued | see brief section 8 | Not started. |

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

## Latest checks (21:59 to 22:20 UTC, commit 303f7a6)

- `cargo test -p coach-core`: all suites passing (backup 6, startup 2, versions 4 plus publish parts 3, attempts 4, agent import 3, tactical 9, matches 11, others).
- `cargo clippy --all-targets -- -D warnings`: clean. `cargo fmt --all`: applied.
- `npx vitest run`: 120 passing. `npx tsc --noEmit`: clean.
- Windows CI on 303f7a6: run 52397076877 passed.
- Native checks this session: backup/restore (same and clean profile), corrupted backup refusal, recovery screen after a failed migration, double-press guard, import panel, timeline stages and sync loop refusal.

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

## Handoff: round detail (T15 detail, commit after 29f93af)

- Integrated: optional round economy (ours and theirs: eco, semi eco, semi buy, full buy, unknown), plant (planted, not planted, unknown), defuse (defused, not defused, unknown), mistake tags (the brief's 14 defaults, stored sorted), and a note of up to 2,000 characters. Side and reason from before are unchanged. Migration 17. Corrections are checked against the round revision.
- Unverified: the new round panel is checked by tests only, not in the native window. Custom mistake tags and the economy-by-team on the opening duel are not built.
- Commands: `cargo test -p coach-core --test round_detail`; `npx vitest run`.
- Next: T08 notes.

## Handoff: T08 notes (commit after dc686e5)

- Integrated: notes and ideas with title, plain-text body (not rendered as HTML, so no Markdown sanitizing is needed yet), tags (lowercased, sorted), revision-checked edits, search over title and body (case-insensitive, wildcards literal), tag filter, cross-links to a strategy, player or match map (target must exist), and promotion of an idea to a strategy that keeps the note as its source (once). Migration 18. Notes tab in the header.
- Unverified: notes screen is checked by types and build only, not yet in the native window. Markdown rendering is not built. Links are typed by record id, with no picker.
- Commands: `cargo test -p coach-core --test notes`; `npx vitest run`.
- Next: keyboard-first grid entry for scoreboards (item 3).

## Handoff: scoreboard keyboard grid (T16, item 3)

- Integrated: a grid of players by the 10 stat columns. Enter moves to the next player's name, Shift+Enter to the previous row, arrows move one cell, and tab-separated multi-cell paste fills from the focused cell. "Preview grid" builds the same tab-separated text as the paste box and uses the same preview, so both validate the same way.
- Native check: typed two rows with the keyboard, then previewed. The text box filled as expected.
- Unverified: the preview list below the grid was not screenshotted, and multi-cell paste from a spreadsheet was not tested in the native window.
- Commands: `npx vitest run`; `npm run tauri dev` for the native check.
- Next: T17 Film Room (against the mocked player) after a native check of notes (create, edit, promote).

## Newcomer handoff (round detail fields, notes archive, Markdown, opponent template)

**Start here.** Branch `claude/project-thread-mhrzqr`. Commit: the one titled "Round fields, note archive, safe Markdown and opponent template" (see `git log -1`). Last CI-verified commit before this work is 470e701 (run 52410458872).

**Setup.** `npm ci` at the repo root. Rust needs stable toolchain with `clippy` and `rustfmt`.

**Checks, in order.**
1. `cargo fmt --all -- --check`
2. `cargo clippy --workspace --all-targets -- -D warnings`
3. `cargo test -p coach-core`
4. `npx tsc --noEmit`
5. `npx vitest run; echo exit=$?` (check the exit code, not just the pass count)
6. `npm run build`

**Native window (Linux, virtual display).** Start `Xvfb :99 -screen 0 1280x800x24`. Start Vite with `npx vite --port 1420 --strictPort`. Build with `cargo build -p coaching-tool`, then run `DISPLAY=:99 XDG_DATA_HOME=/tmp/scratch ./target/debug/coaching-tool`. Find the window with `xdotool search --onlyvisible --name "Coaching Workspace"`. Click with `xdotool mousemove --window $WID x y click 1`. Type with `xdotool type --delay 15`. Send Return with `xdotool key Return` (xdotool `\n` does not make a newline in a textarea). Screenshot with `import -window root`. Re-screenshot before each click, because a select change shifts layout. Quit the app and Vite only if you started them. The data file is `<XDG_DATA_HOME>/dev.coaching-tool.workspace/workspace.sqlite3`. Use synthetic players only (Alpha, Bravo, Charlie). Never point at real coaching data.

**Next free migration number: 21.** Migrations 19 (round opening duel, communication, execution, heroes) and 20 (`note.archived_at_ms`) are in `storage.rs`.

**Wired in this pass.**
- Round detail: opening duel, communication, execution, and hero for each team, all optional and checked against the round revision.
- Notes: archive and restore (a linked note stays linked and its links return on restore), a "Show archived" toggle, a "Notes linked here" panel on a match map, a Markdown preview (`src/features/notes/markdown.ts`, no HTML, no link execution, unit tests), and an "Use opponent template" button (headings: Team alias, Map tendencies, Compositions, Counterplay, Past meetings, Evidence; tag `opponent`).
- Promote: fixed a native error where the UI read `summary` from a flat response.

**Known gaps.**
- The Markdown subset is headings (three levels), bold, italic, inline code and bullet lists. Numbered lists, links and tables are shown as plain text.
- The "Notes linked here" panel is only on the match map. It is not yet on strategies or players.
- Notes links are typed by record id, with no picker.
- Ties show only on the match. No mismatch-total UI beyond the warning text.
- The keyboard grid does not paste from spreadsheets in the native window.
- Opponent templates are not wired to a single-click "new opponent" flow; the button fills the new-note form.

**Unverified (must stay listed).**
- This pass: the native check of round opening duel, communication, execution and heroes is not run. The notes archive, restore, backlinks panel, Markdown preview and opponent template are covered by core tests and unit tests, and by the type check, but not yet in the native window.
- Tab-separated clipboard paste (no clipboard tool in the container).
- YouTube playback in the packaged app (the container cannot reach youtube.com).
- Windows installed-app behaviour and installer.
- Performance budgets and the synthetic 5,000-strategy and 20,000-round datasets.
- Layout at 1920×1080 and at 125/150% scaling.


## Handoff: Film Room, observations and analytics (T17, T18, T19)

- Base: `e43a5ee`, which passed CI on Ubuntu and Windows. Next free migration number: **23**.
- Migration 21 (`film_video`, `film_map`, `film_marker`), migration 22 (`observation` and its link tables). Migration files are never edited after release.
- Core modules: `film.rs`, `observations.rs`, `analytics.rs`. Tauri commands: `commands_film.rs`, `commands_observations.rs`, `commands_analytics.rs`. TS clients: `src/services/filmApi.ts`, `observationApi.ts`, `analyticsApi.ts`.
- Film Room screen: `src/features/film/FilmRoom.tsx`, `VideoPlayer.tsx`, `ObservationForm.tsx`, `clock.ts`.
- Commands: `cargo test -p coach-core` (152 passing, including `analytics`, `film`, `observations`); `npx vitest run` (136 passing); `npx tsc --noEmit`; `npm run build`; `cargo clippy --workspace --all-targets -- -D warnings`.
- Unverified: real YouTube playback in the packaged app and seeking through the widget API (no network to youtube.com here); Windows installed-app behaviour.
- Deferred: observation reconciliation; reported ADR and KAST columns (the table stores raw damage only, so the source-reported ADR fallback in section 7 is not used yet); attempt-side jump to its clip in the playbook UI; analytics screens (T20).

## Checks on the final commit (T17 to T19)

- CI run 52414968401 on the lint-fix commit: Ubuntu checks passed, and the Windows package job passed (MSI and NSIS built; not installed on a Windows machine).
- Native window under Xvfb: Film Room added a synthetic video, a map segment and a typed-time marker (90000 ms); the player showed the silent-failure message; data survived a quit and relaunch. Notes: create with Markdown preview, archive and restore checked.
- Not checked in the native window in this pass: round detail fields, note promotion, playback and seeking (youtube.com is refused by this session's network), observation form submission.


## Handoff: T17 to T20 gaps (reported rates, reconciliation, analytics screen, clip jump)

- Migration 23: reported ACS and ADR per map, observation review flag and reconciliation time. Next free migration: **24**.
- Core: `analytics::rate` with raw-first, estimated aggregates; `drill`, `win_loss_by`; `observations_needing_review`, `reconcile_observation`; `set_reported_rates`.
- Tests: `analytics` 23 (both fixtures exact), `rates_and_reconcile` 9, `film` 11, `observations` 7. Frontend: 140 Vitest tests.
- Screens: Analytics tab (`src/features/analytics/AnalyticsScreen.tsx`); clip jump (`src/shell/clipJump.ts`, `src/features/playbook/AttemptClips.tsx`).
- Unverified: playback and seeking in the packaged app (youtube.com refused here); the clip jump and the analytics screen in the native window until checked below.

## Handoff: T20 and T21 (analytics screens, development)

- Migration 24: assessments (with ratings and linked observations), objectives with history and linked clips. Next free migration: **25**.
- Core: `development.rs` with `RUBRIC_VERSION` 2026.1, `create_assessment` (every criterion once, score 1–4, review date), `create_objective`, `set_objective_status` (each change appends to history), `link_objective_clip`, `list_objectives`. Profile composed in `src-tauri/src/commands_development.rs` from `rate_facts` (player filter), observations, assessments and objectives.
- Screens: Analytics tab (T20, drill-down and table equivalents) and Profiles tab (`src/features/development/ProfileScreen.tsx`, T21).
- Checks run locally: `cargo fmt`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test -p coach-core`, `cargo build -p coaching-tool`, `npx tsc --noEmit`, `npx vitest run` (142), `npm run build`.
- Unverified natively: the Profiles screen and the attempt-to-clip jump (not yet run in the window); playback in the packaged app (youtube.com refused here); reconciliation UI (core done, no screen yet).
- Deferred: map splits in the profile (the rate facts do not carry map names), composition and team breakdowns, dashboards beyond version and map.

### Native checks, Profiles (run on Xvfb 1280x800)

- Profiles tab opens with the empty state; after adding a player in Roster it appears in the picker and the profile shows measured rates as "— (coverage 0 of 0 rounds)", the empty observation and assessment states, and the rubric 2026.1 form with roles and criteria.
- Saving an assessment with no criteria rated shows the core message "invalid score: must be from 1 to 4" in red. The wording is raw and should be made friendlier.
- Not yet checked: a valid assessment saved end to end, objective create and status change, the attempt-to-clip jump, the reconciliation screen.

### Native checks, second pass

- Valid assessment saved: duelist, four criteria rated 3, 3, 4 and 2, rationale, reassess date 2027-01-31. The profile lists it with its rubric version and scores.
- Objective opened with baseline, target, measure and drill, then marked complete with a note. History reads "active (Opened) → completed (note)".
- Assessment validation now names the unrated criteria and checks the date format before saving.
- Needs review screen (`src/features/observations/ReconciliationScreen.tsx`, commands `observation_needing_review` and `observation_reconcile`): empty state checked. The mark-reconciled action is not yet exercised, because it needs a flagged observation.
- Not yet checked: attempt to clip and back in the window; reconciliation of a flagged observation.

## Handoff: T12, T13 exports, T20, T21, T22 (dashboards, abilities, exports, practice)

- Base: `9a6e8a6`. Branch `claude/project-thread-6q2wiu`. Last pushed commit before this handoff: `d793fe9`.
- **Next free migration number: 26.** Migration 25 creates `practice_plan`, `practice_activity`, `practice_activity_player`, `practice_attendance`, `practice_plan_objective`, `practice_followup` and `practice_event`. Templates cannot have a date and new plans start as `planned` (CHECK constraints).
- Ticket ids follow the brief: T13 is presentation and exports. The agent catalog row now sits under T09 (agent catalog).
- Core: `analytics.rs` (`player_rates`, `player_map_splits`, `drill_group`), `tactical.rs` (ability check), `export.rs` and `export_pdf.rs` (JSON and PDF), `practice.rs` (plans, activities, attendance, goals, status, follow-ups, suggestions, template copy).
- Commands: `commands_analytics.rs`, `commands_export.rs`, `commands_practice.rs`, all registered in `lib.rs`.
- Frontend: `features/analytics`, `features/development/ProfileScreen.tsx`, `features/tactical` (abilities, `sheet.ts`, `png.ts`, `PresentView.tsx`, `ExportPanel.tsx`), `features/practice/` (screen, helpers and tests), `shell/App.tsx` (Practice tab).
- Checks run: `cargo test --workspace` passes; `cargo clippy --workspace --all-targets -D warnings` clean; `cargo fmt` clean; `npx tsc --noEmit` clean; Vitest 165 passing; `npm run build` passes.
- Native checks (Xvfb, the app as built here): attempt to clip and back, Needs review reconciliation, ability placement, export panel (PNG, PDF, JSON), presentation mode, practice template to practice, activity save, complete, follow-up, reopen with debrief kept.
- Not verified: YouTube playback (youtube.com is unreachable from this container); a real Windows install; the Windows CI package job (see the final report); performance budgets and 5,000-strategy synthetic datasets; layout at 1920×1080 and at 125% and 150% scaling; JSON import through the UI; attendance and goal linking through the UI.
- Known gaps: the save-file dialog for exports is deferred (D019), so files are written to the app data `exports/` folder.

## Handoff: continuation (native checks, save dialog, T24)

- Commit after `a9e5809`. Seeded synthetic data for the checks: two players and one open goal in `workspace.sqlite3` (scratch profile only).
- Native checks done: practice attendance saved (2 rows in the DB), goal linked and saved (1 row), reopen keeps debrief, JSON import through the export panel (creates "… (imported)" and leaves the original alone), save-copy dialog writes a byte-identical copy.
- Save dialog: `tauri-plugin-dialog` 2.9 (Rust side only, no new webview permissions; capability remains `core:default`). `export_save_copy` accepts only files inside the exports folder with png, pdf or json extensions. Cancel is handled in code and not yet tested natively.
- Known gap: the Playbook list does not refresh after an import until the app restarts.
- T24 is blocked: Riot and video hosts are refused by the proxy here. See `docs/research/replay-feasibility.md`.
- Not started: T23 (local OCR), T26 (search, home, settings, journeys), T27 (dataset, performance, layouts, upgrade test, guide). T26 is not in a Windows build yet.

## Handoff: T26 slices (search, Home, Settings, scope, import refresh)

- Done: global search over strategies, players, practice plans and match sessions (`crates/coach-core/src/search.rs`, tests in `tests/search.rs`, palette in `App.tsx`); scope filter per D021; Home (recent strategies and practices, goals due); Settings (version, data and exports folders, and what backups do not yet contain); the Playbook list refreshes after an import; "Save a copy as…" for exports (Rust dialog, `tauri-plugin-dialog`).
- Not built: draft recovery after an interrupted save (brief section 2 and journey 5; T02 already notes it is missing), backup assets and manifest with checksums (backups copy the database only; Settings says so), recovery of newer local drafts, and the five journeys in section 9.
- Native checks: palette search and scope label, Home and Settings with seeded data, save-copy dialog byte-identical.
- Still unverified here: team scope in the native palette (no teams in the scratch profile), Windows packaging and CI for these changes.

## Handoff: T26 finished in code, journeys run (see docs/research/journeys.md)

- Added: draft recovery in the strategy editor (`src/services/draftStore.ts`, banner in `StrategyEditor.tsx`); backup manifest with SHA-256, row counts and asset checks (`backup.rs`, `Manifest`); note, tag and observation search (`search.rs`).
- Journey 1 fails on duplicate personal strategy: not built. Journey 3 is blocked: YouTube is unreachable. Journeys 2 and 4 are mostly covered by core tests, not run natively. Full results in `docs/research/journeys.md`.
- Restore to a fresh profile and asset hashes are not verified; the build has no asset files.
- Backups from before the manifest change cannot be restored and must be remade.

## Handoff: duplicate, images, older-backup restore (2026-12-29)

- Duplicate personal strategy: migration 26, `duplicate_strategy` in `storage.rs`, editor button. Copies text, objective and board; records source id and revision. Native pass.
- Attached PNG images: migration 27, `assets.rs` (hash-named files, `strategy_asset` rows), backups copy and list them, staged restore moves them back. Native attach and backup pass.
- Older backups without a manifest restore after integrity and schema checks, with a warning and a rollback copy. Native pass.
- Not built: placing images on the board, map file import, fresh-profile restore run, journeys 2 and 4 run through the screens.
- Windows CI on the latest commit is still to check.

## Handoff: map background and two-point scale (2026-12-29)

- Board document: optional `background` (attached picture's SHA-256 and pixel size). Save refuses a picture that is not attached to the strategy, so backups carry its bytes. Board shape follows the picture's aspect ratio. Native check: 160x80 picture drew at 2:1.
- Two-point scale: two clicks on the picture, then a distance in metres, stored in `calibration` (D006 fields; `facingDegrees` is 0 because the scale tool does not measure facing). Native check: 10 m over 148 px saved as 0.067568 m per pixel.
- Not done: lineup images placed on the board; picture bytes in the JSON export and import into another profile; publish check of the background; journeys 1, 2, 4; fresh-profile restore for journey 5; T23; T27.

## Handoff: lineup pictures, picture export and import, publish (2026-12-29)

Commits: `a98e0c7` (map background), `2b6e75a` (two-point scale), `de4a3d3` (lineup pictures), and `ed72a1c` (picture export and import, CI green on Ubuntu and the Windows package job).
Next migration number: 28. Migration 27 added `strategy_asset`; migration 26 added the source columns for duplicates.

Native checks, passed:
- Map background (160x80 picture drew at 2:1).
- Two-point scale (10 m over 148 px saved as 0.067568 m per pixel, and it survived a restart).
- Lineup pictures placed by click, saved, and drawn above the map after a restart.
- JSON export carries the pictures, background and calibration.
- Import into a fresh profile: the strategy, both pictures and the board, with scale, drew correctly.
- Publish: version 1 holds the background, pictures and calibration in its snapshot.

Unverified or not built:
- PNG and PDF exports do not draw the map picture or lineup pictures. The export preview shows the placeholder map only.
- Pictures cannot be moved or resized after placing; they can only be removed and placed again.
- The scale tool does not measure facing (stored as 0).
- A picture on a published version is read from the strategy's attachments, not from the version; restore of a version that uses a picture removed later is untested.
- Windows: the package job builds the app; nothing has been installed or run on Windows.
- Journeys 1, 2 and 4, the fresh-profile restore for journey 5, T23 and T27 are not done.


## Gap review (2026-12-29, commit after 519dca8)

Compared each ticket and brief section against the code and the native checks. "Met" means a working path plus tests, with the native check named where one was run. Data-loss risks come first.

| Item | Status | What is missing or at risk |
| --- | --- | --- |
| Brief 9, journey 1 | Met natively | Playback unverified (youtube.com unreachable). |
| Brief 9, journey 2 | Met natively | Golden rates covered by core tests, not run natively. Attempt evidence not added in the native run. |
| Brief 9, journey 3 | Not verified | Needs playback. Offline import and failure fallback not run natively this session. |
| Brief 9, journey 4 | Partly met natively | Practice saved, attendance saved (present, late, excused), goal linked, debrief saved and completed, follow-up saved. Reassessment in Profiles not rerun natively. Original lineup and archived revisions checked in core only. |
| Brief 9, journey 5 | Met natively | Interrupted save and recovery not run (see section 2 row). |
| Brief 2, resilience (draft recovery) | Met for strategy text | Checked natively after a force-kill. Board edits: 750 ms autosave window, no separate draft. |
| Brief 4, Matches tab state | Closed in 99916ea (redesign thread) | Switching tabs used to forget the selected session and unsaved scoreboard paste text. |
| Brief 4, attach picture errors | Fixed in 519dca8 | An unreadable picture file no longer reads as "database not available". |
| T01 contracts | Partly met | Shared Rust/TypeScript fixture parity test not written. |
| T02 storage | Met for strategies | Strategy draft recovery checked natively (kill mid-edit, recover, saved). Board edits still rely on the 750 ms autosave; the loss window is that delay. |
| T03 tabs | Partly met | Inspector, Ctrl+K palette, Ctrl+P, shortcut reference, panel resizing not built. |
| T04 Film Room player | Partly met | Playback unverified in the packaged app. |
| T05 geometry | Partly met | No zoom or pan in the UI. |
| T06 strategies | Met | Retry-after-failure path not driven. |
| T07 roster | Met | Substitution workflow, bulk roster edits, rename in the UI not done. |
| T08 notes | Not started | Queued. Brief section 4 (notes) not built. |
| T09 versions and catalog | Partly met | Revision notes, compare, duplicate, archive and search not done. Live catalog source lookup blocked by network. |
| T10 board | Partly met | Snapping options, group, lock, precise inspector and waypoints not checked against section 5. |
| T11 timeline | Partly met | Speed and per-player tracks not built. Stage and sync UI pending. |
| T12 abilities | Met | Native check recorded. |
| T13 presentation and exports | Partly met | JSON import through the UI and the save dialog not checked natively. Map and lineup pictures now drawn in PNG, PDF and presentation. |
| T14 attempts | Partly met | Attempts UI, detailed rounds, side and overtime correction not done. |
| T15 quick entry | Partly met | Side correction, detailed rounds, scoreboard totals not done. |
| T16 import | Partly met | CSV pipeline not reviewed against section 4. |
| T17 Film Room | Partly met | Real playback in the packaged app unverified. |
| T18 observations | Partly met | Reconciliation after later edits and attempt-side clip jump not built. |
| T19 analytics metrics | Met | Golden fixtures pass in core tests. |
| T20 analytics reports | Met | Performance on the 5,000-strategy dataset not checked. |
| T21 development | Met | Core and screen tested. |
| T22 practice | Met | Attendance and goals now checked natively in journey 4. |
| T23 screenshot OCR | Partly met | Windows text recognition behind the OCR trait, a button in the scoreboard import panel, and the text goes only into the preview. Header words that are dropped are filled from the standard order when exactly one standard header fits; otherwise the coach names the columns. The synthetic fixtures (standard and reordered) pass the whole path on the Windows CI runner. Open: real screenshots, accuracy beyond the fixtures. |
| T24 | Queued | Not started. |
| T25 backup | Partly met | Restore to a fresh profile through the installer and a Windows run not done. |
| T26 | Partly met | Finished in code; see journeys in `docs/research/journeys.md`. Full checks pending CI. |
| T27 | Partly met | Non-layout parts done: synthetic seed and bench (`examples/synthetic_scale.rs`), performance report (`docs/performance/T27-report.md`), schema-1 upgrade test (`tests/upgrade.rs`), Rust guide (`docs/rust-learning-guide.md`). Open: attempts not seeded, app memory above target in the debug build, release and idle CPU not measured, layouts at 1280×720 and 1920×1080 wait for the redesign. |
| Brief 5, tactical editor | Partly met | Board, timeline and abilities met; snapping, group, lock, waypoints open. |
| Brief 6, Film Room and development | Partly met | Playback unverified; development met. |
| Brief 7, analytics | Met | Golden fixtures pass. Dataset performance open. |
| Brief 8, delegation and integration | Not applicable | Ledger and worker rules used; no separate integration gap. |
| Brief 9, release contract | Not met | Windows installer run on real hardware, performance report and full CI gates still pending. |

### Final state after the screenshot and release work (2026-12-29)

What only a real Windows PC or real screenshots can confirm:

- The installer on a clean Windows PC: install, first launch, and the first panel time (measured here only on Linux with the release binary).
- Memory on Windows: the app's own share was 164 MB here, against a 150 MB target, and WebKit's share is different on WebView2.
- Screenshot reading on real scoreboards: the reader was checked only on two synthetic images, where data cells were exact and dropped header words were filled from the standard order. Real screenshots may need different font sizes, crops or column names.
- Film Room playback on the packaged app: youtube.com is unreachable from the container.
- Release-build leak check: the 20-cycle runs were not a clean test (first set on the wrong screens, second set peaked on first visits).
- Layouts at 1280×720 and 1920×1080 and the 125/150% scaling checks: wait for the redesign.
