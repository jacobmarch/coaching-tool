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
