# End-to-end journeys (brief section 9)

Run on 2026-12-29 from this container, with the native app under Xvfb and synthetic data only. Each step is marked pass, fail, or unverified. Unverified means the step was not run natively; where a core test covers it, that is named.

## Journey 1: fresh profile to v2

| Step | Result | Evidence |
|---|---|---|
| Fresh offline profile | unverified | Not run from an empty profile; the scratch profile was reused. |
| Create season and lineup | unverified natively | Core tests in `tests/composition.rs`, `tests/roster.rs`. |
| Duplicate personal strategy | pass (native, 2026-12-29) | Duplicate button made "Alpha A site push (copy)" at revision 1, with the source revision 4 recorded and the board copied. Core tests in `tests/duplicate.rs`. |
| Draw calibrated execution on the board | unverified natively | Board checks from earlier sessions (`docs/evidence/`). |
| Publish v1 | pass | Versions panel in the editor; immutable versions covered by `tests/versions.rs`. |
| Quit and reopen | pass | Restart checks in this session (draft recovery, restore). |
| Attach a map or lineup picture | pass (native) | PNG attached through the native dialog; stored by SHA-256; listed with size. **Placing it on the board is not built.** |
| Play and export | partial | Presentation and PNG/PDF/JSON exports checked; playback unverified (YouTube not reachable). |
| Create v2; v1 unchanged | unverified natively | Covered by `tests/ability_versions.rs` and `tests/versions.rs`. |
| Exports omit private references | pass | `tests/export.rs` (6 tests); JSON omitted list checked natively. |

## Journey 2: scrim, quick outcomes, scoreboard, reconciliation

| Step | Result | Evidence |
|---|---|---|
| Start a scrim | unverified natively | `tests/matches.rs` (11 tests). |
| Record eight quick outcomes, correct one | unverified natively | Core tests in `tests/matches.rs` and `tests/round_detail.rs`. |
| Restart | pass | Restart checks in this session. |
| Paste a scoreboard twice; no duplicates | unverified natively | `tests/scoreboard_commit.rs`, `tests/scoreboard_undo.rs`. |
| Reconcile player aliases | unverified natively | `tests/scoreboard_match.rs`. |
| Add attempt evidence | unverified natively | `tests/attempts.rs`. |
| Golden rates for fixture A | pass (core) | `tests/analytics.rs` (21 tests, both golden fixtures). |

## Journey 3: unlisted link, capture, tag, seek, reconnect

| Step | Result | Evidence |
|---|---|---|
| Import an authorized unlisted link | **unverified: blocked** | youtube.com is refused by the proxy in this container. |
| Capture a timestamp while playing | **unverified: blocked** | Same blocker. |
| Tag player and strategy | unverified natively | `tests/film.rs`. |
| Seek from player profile | **unverified: blocked** | Same blocker. |
| Leave Film Room, disconnect, edit note, reconnect | **unverified: blocked** | Same blocker. The failure message path is in the Film Room code. |

Playback is never claimed as verified. Repeat this journey on a machine that can reach YouTube.

## Journey 4: repeated mistakes to goal, clips, practice, reassessment

| Step | Result | Evidence |
|---|---|---|
| Find repeated entry mistakes | pass (core) | `tests/practice.rs` suggestion test; `tests/analytics.rs` mistake tags. |
| Create objective | unverified natively | `tests/development.rs`. |
| Link two clips and an execution | unverified natively | `tests/development.rs` (clip link). |
| Schedule a timed practice | pass | Native: template to practice. |
| Record attendance | pass | Native: Ana present, Bo late, saved to the database. |
| Record debrief | pass | Native: debrief saved, completed, reopened with debrief kept. |
| Reassess next season | unverified natively | `tests/development.rs` (assessment history). |
| Original lineup, goal history, archived revisions accessible | unverified natively | `tests/development.rs`, `tests/versions.rs`. |

## Journey 5: upgrade, interrupted save, recovery, backup, restore

| Step | Result | Evidence |
|---|---|---|
| Upgrade an older database | pass | Schema 24 copy opened; migrated to 25; strategy kept. |
| Upgrade the tactical document | unverified natively | The board is stored in the same database; no separate migration of documents was needed. |
| Interrupted save, then recover | pass | Killed with SIGKILL mid-edit; recovered and saved (`docs/evidence/draft-recovered-saved.png`). |
| Newer saved revision is never overwritten | pass | Draft kept, not applied (`docs/evidence/draft-newer-revision-kept.png`). |
| Back up | pass | Manifest written with SHA-256, schema 25, row counts. |
| Corrupted backup refused, live data unchanged | pass | Refused with "altered after it was made", no pending file (`docs/evidence/backup-altered-refused.png`). |
| Restore a backup made before manifests | pass (native) | Warning shown that checksums could not be checked; integrity and schema checks passed; migrated to schema 27 on restart; rollback copy kept. |
| Restore a valid backup | pass | Staged, applied on restart; live row counts match the manifest exactly (`docs/evidence/restore-after-restart.png`). |
| Restore to a fresh profile | unverified | Restored into the same profile, not a fresh one. |
| Compare relationships and asset hashes | partial | Row counts compared. Pictures are now copied into backups and listed in the manifest; a staged restore moves them back, tested in `tests/assets.rs`. Native check with a picture not yet run. |

Backups from before the manifest change restore with a warning (see above). Backups older than this change (`coach-auto-1798509754`, `coach-1798509782`) have no manifest, and restore refuses them by design. Make a new backup after upgrading.

## Summary

- Pass in the native app: restart, upgrade from schema 24, draft recovery (kill mid-edit, newer revision), attendance, debrief, reopen, JSON export, backup refusal, and restore with count comparison.
- Fail: duplicate personal strategy (not built).
- Blocked: every playback step (YouTube unreachable from this container).
- Unverified natively but covered by core tests: most of journeys 2 and 4.
