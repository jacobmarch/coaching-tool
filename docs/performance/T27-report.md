# Performance report (T27, non-layout parts)

Revision: the commit that adds this file. Measured in the development container on the date below.
Layout checks at 1280×720 and 1920×1080 are not in this report; they wait for the redesign.

## Hardware and software

- CPU: Intel Xeon Processor @ 2.10 GHz, 4 vCPUs (container)
- Memory: 16 GB total (container)
- OS: Linux 6.18 (container, Xvfb display 1280×800 for native checks)
- Rust: 1.100.1; Node: 22.24.0
- Build: the core timings use `--release`. The app memory timings use the **debug** binary
  (`target/debug/coaching-tool`) and the Vite dev server in the same container, so they overstate
  the release build. A release build with a Windows installer has not been measured yet.

## Fixture

Created with `crates/coach-core/examples/synthetic_scale.rs seed`. Synthetic names only.

| Item | Count |
| --- | --- |
| Strategies | 5,000 |
| Notes | 10,000 |
| Maps (match_map) | 1,000 |
| Rounds (match_round) | 20,000 |
| Attempts (strategy_attempt) | 0 (not seeded, see limits) |

## Core reads (release build, 7 runs each, `synthetic_scale bench`)

| Operation | Median | Max | Target (brief 9) | Result |
| --- | --- | --- | --- | --- |
| List 200 strategy summaries | 0.13 ms | 1.49 ms | p95 strategy open < 150 ms | Within target |
| Read one strategy | 0.01 ms | 0.58 ms | p95 strategy open < 150 ms | Within target (core only) |
| Search notes, term matches all 10,000 notes | 51 ms (was 135 ms before the fix below) | 54 ms | p95 local search < 100 ms | Within target |
| Analytics attempt facts | 0.09 ms | 0.48 ms | none | Not meaningful: no attempts were seeded |
| Analytics map rates | 0.04 ms | 0.24 ms | none | Not meaningful: no attempts were seeded |

### Fix made from this run

Note search loaded each matching note with a fresh `prepare` for its three queries. Switching those to
`prepare_cached` cut the all-match search from 135 ms to 51 ms with no change to results. Covered by
the existing notes tests (`tests/notes.rs`), which pass.

## App memory and start (debug build, 5,000-strategy profile)

- Process tree RSS after 15 s idle, excluding the Vite dev server: about 554 MB
  (app 175 MB, WebKit web process 323 MB, WebKit network process 56 MB).
- Brief target: idle memory below 150 MB, typical non-video work below 250 MB.
- **Not met in this build.** The debug build and dev-server webview are expected to add memory; the
  release figure is the one to compare, and it has not been measured.
- Launch to usable workspace: not measured precisely. A first window check was not reliable, so no
  launch number is recorded here.
- Idle CPU and frame time at 60 Hz: not measured.

## Upgrade test

`crates/coach-core/tests/upgrade.rs`: a file made at schema 1 with one strategy opens with every
migration applied, keeps the row and revision, passes `integrity_check` and `foreign_key_check`, and
then accepts a save while still refusing a stale one. Passing.

Not covered: an older tactical document (board schema) upgraded in place. The board schema tests
in `tests/tactical.rs` cover validation, not an on-disk upgrade.

## Limits and follow-up

- Analytics were not measured over attempts. Seeding `strategy_attempt` rows is the next step.
- Interaction with 10 tracks, 200 actions and 100 annotations, and repeated open/close of the
  editor and Film Room (20 cycles, listener and memory trend), need the native window on the
  release build. Not done.
- Film Room playback is not measured (youtube.com is unreachable from the container).

## Release build measurements (2026-12-29, supersede the debug figures above)

Binary: `target/release/coaching-tool` built with `cargo build --release -p coaching-tool` and the
frontend from `npm run build`, so the webview serves the embedded production bundle. No Vite dev
server is running. Fixture: the 5,000-strategy profile from `synthetic_scale.rs seed`, plus the
redesigned navigation.

| Measure | Result | Target (brief 9) | Notes |
| --- | --- | --- | --- |
| First rendered panel after launch | 0.98 to 1.07 s (three runs) | median under 2 s | Polled with `import`, so includes some polling overhead |
| Idle CPU | 0 to 0.2% of one core over 10 s (4 vCPUs) | under 1% | Sampled 20 s after the panel appeared |
| Memory, whole process tree, idle | 552 MB | app-only target 150 MB idle | Webkit web process 344 MB, network 57 MB, app 164 MB |
| Memory, app process only | 164 MB | under 150 MB | **Not met, close.** The Rust process holds the bundled binary (26 MB) and the SQLite cache; the UI state for 5,000 sidebar items lives in the webview |
| 20 navigation cycles, first set (old coordinates) | 569 MB start, 655 MB after 20 cycles and settled | no growth | Clicks landed on Compositions, Notes and strategy screens before the redesign moved the sidebar |
| 20 navigation cycles, second set (Home, Notes, Compositions, strategy) | 645 MB start, 916 to 954 MB during, 916 MB settled | no sustained growth | The peak came on the first visits to Notes and an open strategy; later cycles held flat. Not a conclusive leak test |

### Core reads with 10,000 attempts

`synthetic_scale bench` with seeded attempts (`attempt facts returned: 10000`), median of 7 runs:

| Operation | Median | Max |
| --- | --- | --- |
| List 200 strategy summaries | 0.19 ms | 0.28 ms |
| Search notes, matches all 10,000 | 51 ms | 75 ms |
| Read one strategy | 0.01 ms | 0.10 ms |
| Analytics attempt facts (10,000) | 19 ms | 20 ms |
| Analytics map rates | 0.05 ms | 0.16 ms (returns little: rate facts need scoreboard stats, which are not seeded) |
| Analytics mistake tag counts | 2.8 ms | 2.9 ms |

### Findings not fixed here

- The Notes screen with all 10,000 notes is the largest single memory step. The list is not paginated
  or virtualised, and `list_notes` returns every row. Fixing this needs a UI list change, which
  belongs to the redesign thread, or a core page size, which changes behaviour.
- The app process is about 14 MB over the 150 MB target at idle. A profile of the Rust side is the
  next step if the release app is to meet the target.
- The 20-cycle test has not been repeated on a clean release profile with the same navigation, so
  the leak result is not conclusive.
