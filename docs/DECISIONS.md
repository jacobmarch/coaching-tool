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

## D011: Observations keep quality axes apart

- Design and execution each have one rating, set by the coach. Neither is filled from the round result, and the result never implies fault.
- Hero flags are per team and may stay unknown. Tags are normalized like note tags. The brief's defaults are listed in code and the coach may add more.
- Reason: section 6 asks for independent assessments. Storing the two axes apart avoids a single overall rating.
- Deferred: reconciliation of an observation after later edits and attempt-side navigation.
