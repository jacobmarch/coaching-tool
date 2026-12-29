# Decisions

Reversible choices made while building the first slice. Each one names its reason so the coach can overrule it.

## D001: Domain and storage live in `crates/coach-core`, not in `src-tauri`
- Reason: the brief asks for domain types independent of Tauri. A separate crate lets `cargo test` run on machines without WebKit or a window.
- Alternative: put `domain/` and `storage/` under `src-tauri/src`. Rejected for now; `src-tauri` keeps `commands`, `worker` and the window shell.
- Migration: none needed. Move modules later if the crate split stops paying off.

## D002: Frontend tooling pins
- Tauri 2.13.1 (CLI and API 2.13.0), tauri-build 2.8, React 19.3.1, Vite 7.3.8, TypeScript 5.9.3, Vitest 3.2.4, @vitejs/plugin-react 5.1.0, npm with a committed lockfile.
- Vitest 4 with the current plugin-react failed to resolve under npm 10 in this container (`edgesOut` error). Revisit when that is fixed upstream.

## D003: Database worker thread with a bounded queue
- One `std::thread` owns the only `Store`. Requests use a `sync_channel` of depth 32 and run through `spawn_blocking`, so SQLite never blocks the async executor. Matches the brief's "dedicated worker owning its connection".

## D004: Revision check in the UPDATE, not in a prior read
- `save_draft` runs `UPDATE ... WHERE id = ? AND revision = ?` and reports a stale write when zero rows change. This avoids a read-then-write race.

## D005: Times come from the caller
- Storage takes `now_ms` as an argument so tests are deterministic. The Tauri command supplies the wall clock.

## D006: Map calibration lives in the board document

Calibration is stored as the `calibration` object of the board document, so it is saved, backed up and published with the board. Fields: `mapId` (text, up to 64 characters), `mapRevision` (whole number from 1), `floor` (whole number from 0 to 20), `imageWidthPx` and `imageHeightPx` (whole pixels), `scaleMetresPerPixel` (positive number up to 100, or null), `scaleSource` (text) and `scaleConfidence` (high, medium, low or unknown).

Coordinates stay normalized [0,1] with a top-left origin, x right and y down. Facing is in degrees from 0 (up the image) increasing clockwise, in the range [0, 360).

A null scale means the map is uncalibrated: the UI shows no world distances. Published versions copy the calibration at publish time. A version published before calibration existed shows it as not recorded, and is never filled from the current draft.

Reason: the brief requires calibrated distances and a published map calibration, and the board is the document that carries spatial data. A separate table would need its own versioning and would drift from the board.

## D007: A tie is a draw on a finished map

Equal round scores on a map the coach has marked complete are a draw. A draw counts as neither a win nor a loss. Equal scores on an unfinished map mean the map is unfinished and count as neither.

Reason: the coach picked this default so that a finished tie is not miscounted. It is easy to change in `map_result`. Whether a map is complete is stored per map and set by the coach.

## D008: Mismatched totals warn and keep both numbers

An imported map score is compared with the recorded round score only where both are known. A difference shows a warning with both numbers. It never blocks a commit and never changes recorded rounds.

Reason: an import can be wrong, and a coach may have recorded the round correctly. Blocking would hide the import, and overwriting would destroy a correct record.

## D009: Analytics windows, flags and denominators

- A primary attempt counts as completed only when its round has a recorded outcome. Unfinished attempts are counted separately and are in no rate.
- An excluded view removes only records with a hero flag (either side), counting each record once. Execution mistakes and missing tags never exclude a record.
- A `lastMaps` window is the newest N maps that match the map, kind and date filters, ordered by session date, then session id, then map number. Strategy and version filters apply inside that window.
- An unassigned attempt (no map) appears only when no map-level filter applies.
- ADR is total damage over rounds where damage is recorded. A known zero counts in the denominator. A map with no round count sits outside it. The source-reported ADR fallback is deferred because the table stores no reported ADR column.
- Reason: the brief's golden fixtures need exact figures, and every number has to show what it was divided by.

## D010: Film Room stores IDs, not links, and drives the widget API

- A video is saved by its validated 11-character YouTube ID. The address is rebuilt from it, so nothing else from the pasted text is kept.
- Several maps per video and several recordings per map: a map segment has a start offset and may link to a recorded match map. Several segments may share one map.
- Marker times are whole milliseconds from the start of the video, never round or tactical clocks. The player's time is read from its widget messages. If it reports none, the coach types the time.
- The player posts commands only after it has answered. A seek requested before then waits. A player that never answers after eight seconds is reported, and typed timestamps are the fallback.
- Reason: the brief rules out downloads and the official IFrame API needs no keys. The widget messages work without loading any YouTube script into the app's CSP.
- Basis: the message format (`enablejsapi=1`, a `listening` message, then `command` messages such as `seekTo` and `pauseVideo`, sent as JSON to the player's window) is documented in YouTube's Player API reference for iframe embeds. It is an official interface, not a private endpoint.
- Not used: the JS API script (`iframe_api`). Loading it would run YouTube's JavaScript inside the app's privileged webview, which the brief's trust section rules out (no remote code with native access). It would also need `script-src` widened in the CSP. The widget messages need neither.

## D011: Observations keep quality axes apart

- Design and execution each have one rating, set by the coach. Neither is filled from the round result, and the result never implies fault.
- Hero flags are per team and may stay unknown. Tags are normalized like note tags. The brief's defaults are listed in code and the coach may add more.
- Reason: section 6 asks for independent assessments. Storing the two axes apart avoids a single overall rating.
- Deferred: reconciliation of an observation after later edits and attempt-side navigation.

## D012: Reported rates stand in only for missing raw totals

- ADR, ACS and KAST each keep a raw total (damage, combat score, KAST rounds) and an optional source-reported rate per round. A raw total is always used when present. A reported rate is used only for maps with no raw total, and the aggregate is then marked estimated.
- A map with both is never counted twice. If the two disagree by more than 1%, the map is counted in a discrepancy warning.
- Reason: section 7 asks that reported rates survive when raw inputs are missing, and that a combined rounded rate is marked estimated.

## D013: Reconciliation after evidence changes

- Moving a clip's time or removing it flags every observation linked to it (`needs_review`). A change to the note or tags does not flag. Reconciling confirms the links and ratings against the current evidence, clears the flag, and moves the revision so an older open screen is refused.
- Reason: section 6 asks for later reconciliation without rewriting the coach's earlier judgement.

## D014: Analytics screen and drill-down

- The Analytics tab shows win and loss figures with their denominators, grouped by version and by map, the rates with coverage and estimate labels, and mistake tag totals. Each figure has a Records button that lists the attempt IDs behind it.
- Every chart's data is a table, so no separate chart is needed for accessibility. Composition and team breakdowns are not built yet.

## D015: Attempt to clip and back

- An attempt lists its linked clips. Opening one moves to the Film Room, selects the video, and seeks once the player responds. "Back to the attempt" returns to the previous tab.

## D016: Development records are versioned and kept apart from measured rates

- Assessments store the rubric version they were scored against (2026.1). A later rubric does not change old assessments.
- An assessment is a coach's judgement on a 1–4 anchor scale per criterion. It sits beside the measured ADR, ACS and KAST on the profile and never feeds them.
- Objectives keep an append-only history: every status change records its status, note and time. Reopening adds an event; it does not erase the earlier completion.
- Linking a clip to an objective stores the marker ID only, the same way observations do.
- The player-API choice for T17 is explained in D010 (Basis and Not used), as the coordinator asked.

## D017: Dashboard groups use stored IDs and drill into the same records

- Team and composition breakdowns group attempts by the team ID of the match and by the composition frozen in the attempt's published version. Names are looked up when the summary is built, so a rename changes the label only.
- Version, map, team and composition rows each have Wins and Losses drill buttons. A group's drill is the whole-scope drill restricted to that group, so the group rows add up to the scope figure (tested).
- An attempt with no team, or no composition in its version, sits under the empty key and is labelled "Unassigned" or "No composition". It is never dropped.
- There is no composition filter. Player rates are scoped to maps, and a version already fixes its composition, so a composition filter would give attempt figures and rates different scopes.
- Reason: section 7 asks that every figure name its scope and that nothing is dropped. Grouping by stored IDs keeps renames from splitting history.

## D018: Player rates are per player and split by map name

- The dashboard lists each player's ADR, ACS and KAST with their own coverage. A "Stat rows" button lists the `mapId:playerId` stat rows behind each rate.
- Profile map splits group a player's stat rows by map name. Several recorded maps with the same name are combined, and a map with no damage recorded stays an em dash, not a zero.
- Reason: the brief asks that every displayed rate trace to eligible records. Map names are the only map key the coach types, so they are the split key.

## D019: Exports write to the app data folder, with private notes off by default

- Exports (PNG, PDF, JSON) are written to `<app data>/exports/` with a slug and a timestamp, and the path is shown in the panel. There is no native save dialog yet, because it needs a new Tauri plugin and a capability review. The dialog is a follow-up.
- PDF is vector, so it stays sharp at any zoom. PNG is rendered in the webview canvas at 2560×1440.
- Private notes are left out unless the coach ticks the box for that export. Players, observations, film links and round results are never exported. The JSON file names what it left out.
- Imports validate format, version, side and board before anything is created, so a bad file leaves no stray strategy.

## D020: Practice suggestions are only suggestions

- Goals due and repeated mistakes are shown as suggestions with their supporting records (goal IDs, attempt IDs). Nothing is added to a plan until the coach chooses it.
- A repeated mistake needs the same tag on at least two completed primary attempts. Templates copy activities and player assignments only. Attendance, goals, debrief, completed flags and follow-ups belong to one session and are not copied.
- Completing and reopening keep the debrief and add to the status history, so nothing already recorded is lost.
- Plan edits use the same revision check as the rest of the app. A stale save is refused and the screen reloads.

## D021: Search scope

- Search has three scopes: everything, personal library, and one team. Every hit shows where it lives (Personal library, Roster or the team name).
- Strategies have no team, so they appear in everything and personal library, and never in a team scope.
- Players appear in everything and personal library. A team scope shows only players with a membership in one of that team's seasons.
- Sessions and practice plans follow their own team. Records with no team count as personal.
- Alternative considered: filter strategies by the team of their composition. Rejected for now, because a strategy can serve several teams and the link would be guessed.


## Board autosave window (2026-12-29)

The tactical board saves 750 ms after the last edit and has no separate draft. A crash can lose only the edits made in the last 750 ms. Strategy text has a local draft, so it survives a force-kill. Chosen because the coordinator accepted losing at most 750 ms; a board draft would duplicate the board document in local storage for little gain.

## Cached statements in note reads (2026-12-29)

Note reads use `prepare_cached` for the per-note queries. Matching all 10,000 notes dropped from 135 ms to 51 ms. Results are unchanged. Chosen as the smallest safe fix; batching the reads into one query is the next option if search grows.

## Synthetic scale seed refuses non-empty databases (2026-12-29)

`examples/synthetic_scale.rs seed` refuses to write when the database already has strategies, so synthetic rows never mix into a real workspace. It writes synthetic names only.

## Screenshot reading uses Windows text recognition, not Tesseract (2026-12-29)

The first Windows run on the synthetic scoreboard (`src-tauri/tests/fixtures/scoreboard_synthetic.png`) read every data cell exactly (18 of 18). It dropped two short header words ("A" and "ACS"), so the header had four cells instead of six. The import parser rejects a row whose cell count differs from the header, so the preview shows the rows as problems and nothing is committed silently. Tesseract is not needed for this case: it would add a native library and a traineddata file to the installer, and Windows text recognition is already on the PC with no network use. Revisit Tesseract if header words keep dropping on real screenshots. Results go only into the paste preview; nothing is saved automatically.
