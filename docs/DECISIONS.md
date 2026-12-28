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
