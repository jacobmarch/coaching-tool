// Versioned tactical board document with bounded undo. Pure: rendering and pointer handling live
// in BoardView.tsx. One drag or one command is one undo step; a cancelled drag leaves no history.

import { clamp01, roundPoint, type Point } from "./geometry";
import type { AbilityInfo } from "./abilities";
import { checkAbilityInfo } from "./abilities";
import { moveKeyTime, positionAt as positionAtSafe, resolveOffsets, setKey, validateStages, type Stage, type SyncedTrack, type Timeline, type Track } from "./timeline";

export const BOARD_SCHEMA_VERSION = 1;
export const HISTORY_LIMIT = 100;

export interface Marker {
  id: string;
  label: string;
  color: string;
  layer: number;
  position: Point;
}

export interface Line {
  id: string;
  color: string;
  layer: number;
  from: Point;
  to: Point;
  arrow: boolean;
}

export interface Area {
  id: string;
  label: string;
  color: string;
  layer: number;
  center: Point;
  /** Radius as a fraction of the map width. */
  radius: number;
  /** Set when the area is an agent ability. Plain areas leave this out. */
  ability?: AbilityInfo;
}

/** The map picture behind the board. The picture is attached to the strategy; only its hash is here. */
export interface BoardBackground {
  assetSha256: string;
  widthPx: number;
  heightPx: number;
}

/** A lineup picture placed on the board. Position is its top-left corner, a fraction of the map. */
export interface BoardPicture {
  id: string;
  assetSha256: string;
  widthPx: number;
  heightPx: number;
  position: { x: number; y: number };
  /** Width as a fraction of the map. Height follows the picture's own shape. */
  width: number;
}

export type ScaleConfidence = "high" | "medium" | "low" | "unknown";

/** Map calibration (D006). A null scale means the map shows no world distances. */
export interface BoardCalibration {
  mapId: string;
  mapRevision: number;
  floor: number;
  imageWidthPx: number;
  imageHeightPx: number;
  scaleMetresPerPixel: number | null;
  scaleSource: string;
  scaleConfidence: ScaleConfidence;
  /** Degrees from 0 (up the image), clockwise. The two-point scale does not measure it, so it is 0. */
  facingDegrees: number;
}

export interface BoardDoc {
  schemaVersion: number;
  calibration: BoardCalibration | null;
  markers: Marker[];
  lines: Line[];
  areas: Area[];
  /** The map picture, or null for the plain placeholder map. Its aspect ratio sets the board's shape. */
  background: BoardBackground | null;
  pictures: BoardPicture[];
  /** Layers the coach has hidden. Hidden entities are kept, just not drawn or selectable. */
  hiddenLayers: number[];
  timeline: Timeline;
}

export const DEFAULT_DURATION_MS = 10_000;

export type Entity = { kind: "marker"; item: Marker } | { kind: "line"; item: Line } | { kind: "area"; item: Area };

export const emptyBoard = (): BoardDoc => ({
  schemaVersion: BOARD_SCHEMA_VERSION,
  calibration: null,
  markers: [],
  lines: [],
  areas: [],
  background: null,
  pictures: [],
  hiddenLayers: [],
  timeline: { durationMs: DEFAULT_DURATION_MS, tracks: [] },
});

/** Width over height of the map area: the picture's own shape, or the placeholder's 16:9. */
export function mapAspect(doc: BoardDoc, placeholder = 16 / 9): number {
  const bg = doc.background;
  return bg && bg.widthPx > 0 && bg.heightPx > 0 ? bg.widthPx / bg.heightPx : placeholder;
}

/**
 * Metres per pixel from two picked points and the distance between them in metres. Points are
 * fractions of the picture, so the pixel distance uses the picture's size.
 */
export function calibrationFromTwoPoints(
  p1: { x: number; y: number },
  p2: { x: number; y: number },
  metres: number,
  bg: BoardBackground,
): { ok: true; calibration: BoardCalibration } | { ok: false; reason: string } {
  if (!Number.isFinite(metres) || metres <= 0) return { ok: false, reason: "enter a distance above zero" };
  const px = Math.hypot((p2.x - p1.x) * bg.widthPx, (p2.y - p1.y) * bg.heightPx);
  if (px < 2) return { ok: false, reason: "the two points are too close together" };
  const scale = metres / px;
  if (scale > 100) return { ok: false, reason: "that distance is too large for these two points" };
  return {
    ok: true,
    calibration: {
      mapId: `picture-${bg.assetSha256.slice(0, 12)}`,
      mapRevision: 1,
      floor: 0,
      imageWidthPx: bg.widthPx,
      imageHeightPx: bg.heightPx,
      scaleMetresPerPixel: Math.round(scale * 1e6) / 1e6,
      scaleSource: "two points picked on the map",
      scaleConfidence: "medium",
      facingDegrees: 0,
    },
  };
}

export function withCalibration(doc: BoardDoc, calibration: BoardCalibration | null): BoardDoc {
  return { ...doc, calibration };
}

export function withBackground(doc: BoardDoc, background: BoardBackground | null): BoardDoc {
  return { ...doc, background };
}

/** Reads a stored document. A newer schema is refused rather than guessed at (read-only in the UI). */
function isPicture(raw: unknown): boolean {
  if (typeof raw !== "object" || raw === null) return false;
  const p = raw as Partial<BoardPicture>;
  return (
    typeof p.id === "string" &&
    typeof p.assetSha256 === "string" &&
    typeof p.widthPx === "number" &&
    typeof p.heightPx === "number" &&
    typeof p.width === "number" &&
    typeof p.position === "object" &&
    p.position !== null &&
    typeof p.position.x === "number" &&
    typeof p.position.y === "number"
  );
}

export function addPicture(doc: BoardDoc, pic: BoardPicture): BoardDoc {
  if (doc.pictures.some((x) => x.id === pic.id)) return doc;
  return { ...doc, pictures: [...doc.pictures, pic] };
}

/** Narrowest a lineup picture may be, as a fraction of the board width. */
export const MIN_PICTURE_WIDTH = 0.02;

/**
 * The widest a picture may be and still fit on the board. Its height follows its own shape and the
 * map's aspect ratio, so a very tall picture cannot be wider than the board allows.
 */
export function maxPictureWidth(doc: BoardDoc, pic: Pick<BoardPicture, "widthPx" | "heightPx">): number {
  const heightPerWidth = mapAspect(doc) * (pic.heightPx / pic.widthPx);
  return Math.max(MIN_PICTURE_WIDTH, Math.min(1, 1 / heightPerWidth));
}

/**
 * Moves and resizes a picture. Width is clamped to the board, and the picture is kept fully on the
 * board: its right and bottom edges may not pass the board's edges. Unknown IDs and non-finite
 * values leave the picture as it was. Returns the same document when nothing changes.
 */
export function setPicture(doc: BoardDoc, id: string, patch: { position?: { x: number; y: number }; width?: number }): BoardDoc {
  const pic = doc.pictures.find((x) => x.id === id);
  if (!pic) return doc;
  // A value that is not finite keeps the current one.
  const requestedWidth = Number.isFinite(patch.width) ? (patch.width as number) : pic.width;
  const width = clampRange(requestedWidth, MIN_PICTURE_WIDTH, maxPictureWidth(doc, pic));
  const height = width * mapAspect(doc) * (pic.heightPx / pic.widthPx);
  const from = {
    x: Number.isFinite(patch.position?.x) ? (patch.position?.x as number) : pic.position.x,
    y: Number.isFinite(patch.position?.y) ? (patch.position?.y as number) : pic.position.y,
  };
  const position = {
    x: clampRange(from.x, 0, Math.max(0, 1 - width)),
    y: clampRange(from.y, 0, Math.max(0, 1 - height)),
  };
  // Rounded to a millionth so repeated nudges do not leave float noise in the saved document.
  const round = (v: number) => Math.round(v * 1e6) / 1e6;
  const next: BoardPicture = { ...pic, width: round(width), position: { x: round(position.x), y: round(position.y) } };
  if (next.width === pic.width && next.position.x === pic.position.x && next.position.y === pic.position.y) return doc;
  return { ...doc, pictures: doc.pictures.map((x) => (x.id === id ? next : x)) };
}

/** Clamps a finite value into [lo, hi]. Callers pass only finite values. */
function clampRange(value: number, lo: number, hi: number): number {
  return Math.min(Math.max(value, lo), hi);
}

export function removePicture(doc: BoardDoc, id: string): BoardDoc {
  return { ...doc, pictures: doc.pictures.filter((x) => x.id !== id) };
}

function parseCalibration(raw: unknown): BoardCalibration | null {
  if (typeof raw !== "object" || raw === null) return null;
  const c = raw as Partial<BoardCalibration>;
  if (typeof c.mapId !== "string" || typeof c.imageWidthPx !== "number" || typeof c.imageHeightPx !== "number") return null;
  return {
    mapId: c.mapId,
    mapRevision: typeof c.mapRevision === "number" ? c.mapRevision : 1,
    floor: typeof c.floor === "number" ? c.floor : 0,
    imageWidthPx: c.imageWidthPx,
    imageHeightPx: c.imageHeightPx,
    scaleMetresPerPixel: typeof c.scaleMetresPerPixel === "number" ? c.scaleMetresPerPixel : null,
    scaleSource: typeof c.scaleSource === "string" ? c.scaleSource : "",
    scaleConfidence: (["high", "medium", "low", "unknown"] as const).includes(c.scaleConfidence as ScaleConfidence)
      ? (c.scaleConfidence as ScaleConfidence)
      : "unknown",
    facingDegrees: typeof c.facingDegrees === "number" ? c.facingDegrees : 0,
  };
}

function parseBackground(raw: unknown): BoardBackground | null {
  if (typeof raw !== "object" || raw === null) return null;
  const b = raw as Partial<BoardBackground>;
  if (typeof b.assetSha256 !== "string" || typeof b.widthPx !== "number" || typeof b.heightPx !== "number") return null;
  return { assetSha256: b.assetSha256, widthPx: b.widthPx, heightPx: b.heightPx };
}

export function parseBoard(raw: unknown): { ok: true; doc: BoardDoc } | { ok: false; reason: string } {
  if (typeof raw !== "object" || raw === null) return { ok: false, reason: "not a board document" };
  const r = raw as Partial<BoardDoc>;
  if (typeof r.schemaVersion !== "number" || !Number.isInteger(r.schemaVersion) || r.schemaVersion < 1) {
    return { ok: false, reason: "missing schema version" };
  }
  if (r.schemaVersion > BOARD_SCHEMA_VERSION) return { ok: false, reason: `made by a newer version (schema ${r.schemaVersion})` };
  if (!Array.isArray(r.markers)) return { ok: false, reason: "markers are missing" };
  return {
    ok: true,
    doc: {
      schemaVersion: r.schemaVersion,
      markers: r.markers,
      lines: Array.isArray(r.lines) ? r.lines : [],
      areas: Array.isArray(r.areas) ? r.areas : [],
      background: parseBackground((r as { background?: unknown }).background),
      pictures: Array.isArray((r as { pictures?: unknown }).pictures)
        ? ((r as { pictures: unknown[] }).pictures.filter(isPicture) as BoardPicture[])
        : [],
      calibration: parseCalibration((r as { calibration?: unknown }).calibration),
      hiddenLayers: Array.isArray(r.hiddenLayers) ? r.hiddenLayers : [],
      timeline: r.timeline && Array.isArray(r.timeline.tracks)
        ? r.timeline
        : { durationMs: DEFAULT_DURATION_MS, tracks: [] },
    },
  };
}

const ids = (doc: BoardDoc) => new Set([...doc.markers, ...doc.lines, ...doc.areas].map((e) => e.id));

export function addMarker(doc: BoardDoc, marker: Marker): BoardDoc {
  if (ids(doc).has(marker.id)) return doc;
  return { ...doc, markers: [...doc.markers, { ...marker, position: roundPoint(clamp01(marker.position)) }] };
}

export function addLine(doc: BoardDoc, line: Line): BoardDoc {
  if (ids(doc).has(line.id)) return doc;
  return { ...doc, lines: [...doc.lines, { ...line, from: roundPoint(clamp01(line.from)), to: roundPoint(clamp01(line.to)) }] };
}

/** Replaces an ability's recorded values. Returns a message instead when the values are invalid. */
export function setAbilityInfo(doc: BoardDoc, id: string, info: AbilityInfo): BoardDoc | string {
  const problem = checkAbilityInfo(info);
  if (problem) return problem;
  const target = doc.areas.find((a) => a.id === id);
  if (!target?.ability) return "That area is not an ability.";
  return { ...doc, areas: doc.areas.map((a) => (a.id === id ? { ...a, ability: { ...info } } : a)) };
}

export function addArea(doc: BoardDoc, area: Area): BoardDoc {
  if (ids(doc).has(area.id)) return doc;
  const radius = Math.min(0.5, Math.max(0.005, area.radius));
  return { ...doc, areas: [...doc.areas, { ...area, center: roundPoint(clamp01(area.center)), radius }] };
}

/** Moves any mix of markers, line ends and areas by a delta. Each point stays on the map. */
export function moveEntities(doc: BoardDoc, selected: ReadonlySet<string>, delta: Point): BoardDoc {
  const shift = (p: Point) => roundPoint(clamp01({ x: p.x + delta.x, y: p.y + delta.y }));
  return {
    ...doc,
    markers: doc.markers.map((m) => (selected.has(m.id) ? { ...m, position: shift(m.position) } : m)),
    lines: doc.lines.map((l) => (selected.has(l.id) ? { ...l, from: shift(l.from), to: shift(l.to) } : l)),
    areas: doc.areas.map((a) => (selected.has(a.id) ? { ...a, center: shift(a.center) } : a)),
  };
}

/**
 * Moves markers. A marker with a track gets a keyframe at the playhead instead of a new base
 * position, so editing while the timeline plays changes the motion, not just one frame.
 */
export function moveAtTime(doc: BoardDoc, selected: ReadonlySet<string>, delta: Point, timeMs: number): BoardDoc {
  const keyed = new Set(doc.timeline.tracks.map((t) => t.entityId));
  const base = moveEntities(doc, new Set([...selected].filter((id) => !keyed.has(id))), delta);
  const tracks = doc.timeline.tracks.map((track) => {
    if (!selected.has(track.entityId)) return track;
    const first = track.keys[0];
    const at = positionAtSafe(track, timeMs) ?? first?.position ?? { x: 0, y: 0 };
    return setKey(track, timeMs, roundPoint(clamp01({ x: at.x + delta.x, y: at.y + delta.y })));
  });
  return { ...base, timeline: { ...doc.timeline, tracks } };
}

/** Adds an empty track for a marker so it can be keyed. Returns the document unchanged if one exists. */
export function ensureTrack(doc: BoardDoc, markerId: string): BoardDoc {
  if (doc.timeline.tracks.some((t) => t.entityId === markerId)) return doc;
  const marker = doc.markers.find((m) => m.id === markerId);
  if (!marker) return doc;
  return { ...doc, timeline: { ...doc.timeline, tracks: [...doc.timeline.tracks, { entityId: markerId, keys: [{ atMs: 0, position: marker.position }] }] } };
}

/** Writes a keyframe at `timeMs` for each selected marker, from its current displayed position. */
export function keyAtTime(doc: BoardDoc, selected: ReadonlySet<string>, timeMs: number, scene: Map<string, Point>): BoardDoc {
  let out = doc;
  for (const id of selected) out = ensureTrack(out, id);
  const tracks = out.timeline.tracks.map((track) => {
    if (!selected.has(track.entityId)) return track;
    const p = scene.get(track.entityId);
    return p ? setKey(track, timeMs, roundPoint(p)) : track;
  });
  return { ...out, timeline: { ...out.timeline, tracks } };
}

export function deleteEntities(doc: BoardDoc, selected: ReadonlySet<string>): BoardDoc {
  return {
    ...doc,
    timeline: { ...doc.timeline, tracks: doc.timeline.tracks.filter((t) => !selected.has(t.entityId)) },
    markers: doc.markers.filter((m) => !selected.has(m.id)),
    lines: doc.lines.filter((l) => !selected.has(l.id)),
    areas: doc.areas.filter((a) => !selected.has(a.id)),
  };
}

/** Copies the selection with fresh IDs, offset a little so the copy is visible. Returns the new selection. */
export function duplicateEntities(
  doc: BoardDoc,
  selected: ReadonlySet<string>,
  newId: () => string,
  offset: Point = { x: 0.03, y: 0.03 },
): { doc: BoardDoc; selection: Set<string> } {
  const selection = new Set<string>();
  const fresh = () => {
    const id = newId();
    selection.add(id);
    return id;
  };
  const shift = (p: Point) => roundPoint(clamp01({ x: p.x + offset.x, y: p.y + offset.y }));
  const markers = doc.markers
    .filter((m) => selected.has(m.id))
    .map((m) => ({ ...m, id: fresh(), position: shift(m.position) }));
  const lines = doc.lines
    .filter((l) => selected.has(l.id))
    .map((l) => ({ ...l, id: fresh(), from: shift(l.from), to: shift(l.to) }));
  const areas = doc.areas
    .filter((a) => selected.has(a.id))
    .map((a) => ({ ...a, id: fresh(), center: shift(a.center) }));
  return { doc: { ...doc, markers: [...doc.markers, ...markers], lines: [...doc.lines, ...lines], areas: [...doc.areas, ...areas] }, selection };
}

export function relabel(doc: BoardDoc, id: string, label: string): BoardDoc {
  return {
    ...doc,
    markers: doc.markers.map((m) => (m.id === id ? { ...m, label } : m)),
    areas: doc.areas.map((a) => (a.id === id ? { ...a, label } : a)),
  };
}

export function setPosition(doc: BoardDoc, id: string, position: Point): BoardDoc {
  return { ...doc, markers: doc.markers.map((m) => (m.id === id ? { ...m, position: roundPoint(clamp01(position)) } : m)) };
}

export function bringToFront(doc: BoardDoc, selected: ReadonlySet<string>): BoardDoc {
  const all = [...doc.markers, ...doc.lines, ...doc.areas];
  let next = all.reduce((max, e) => Math.max(max, e.layer), 0);
  const raise = <T extends { id: string; layer: number }>(xs: T[]) => xs.map((e) => (selected.has(e.id) ? { ...e, layer: ++next } : e));
  return { ...doc, markers: raise(doc.markers), lines: raise(doc.lines), areas: raise(doc.areas) };
}

/** Toggles visibility of a whole layer. */
export function toggleLayer(doc: BoardDoc, layer: number): BoardDoc {
  const hidden = doc.hiddenLayers.includes(layer)
    ? doc.hiddenLayers.filter((l) => l !== layer)
    : [...doc.hiddenLayers, layer];
  return { ...doc, hiddenLayers: hidden };
}

export function layersOf(doc: BoardDoc): number[] {
  return [...new Set([...doc.markers, ...doc.lines, ...doc.areas].map((e) => e.layer))].sort((a, b) => a - b);
}

/** Entities on visible layers. Hidden layers are not drawn, hit-tested or selected. */
export function visibleEntities(doc: BoardDoc): Entity[] {
  const hidden = new Set(doc.hiddenLayers);
  const out: Entity[] = [];
  for (const item of doc.markers) if (!hidden.has(item.layer)) out.push({ kind: "marker", item });
  for (const item of doc.lines) if (!hidden.has(item.layer)) out.push({ kind: "line", item });
  for (const item of doc.areas) if (!hidden.has(item.layer)) out.push({ kind: "area", item });
  return out.sort((a, b) => a.item.layer - b.item.layer);
}

/** IDs whose anchor point lies inside a normalized rectangle (marquee selection). */
export function idsInRect(doc: BoardDoc, a: Point, b: Point): Set<string> {
  const x0 = Math.min(a.x, b.x), x1 = Math.max(a.x, b.x), y0 = Math.min(a.y, b.y), y1 = Math.max(a.y, b.y);
  const inside = (p: Point) => p.x >= x0 && p.x <= x1 && p.y >= y0 && p.y <= y1;
  const out = new Set<string>();
  const hidden = new Set(doc.hiddenLayers);
  for (const m of doc.markers) if (!hidden.has(m.layer) && inside(m.position)) out.add(m.id);
  for (const l of doc.lines) if (!hidden.has(l.layer) && (inside(l.from) || inside(l.to))) out.add(l.id);
  for (const ar of doc.areas) if (!hidden.has(ar.layer) && inside(ar.center)) out.add(ar.id);
  return out;
}

/** Rounds a point to a grid of `step` (fraction of the map). `step` of 0 means no snapping. */
export function snapPoint(p: Point, step: number): Point {
  if (step <= 0) return p;
  return { x: Math.round(p.x / step) * step, y: Math.round(p.y / step) * step };
}

/* ---------- history ---------- */

export interface History {
  present: BoardDoc;
  past: BoardDoc[];
  future: BoardDoc[];
  /** Snapshot taken when a drag began. Null when no drag is in progress. */
  dragStart: BoardDoc | null;
}

export const startHistory = (doc: BoardDoc): History => ({ present: doc, past: [], future: [], dragStart: null });

/** Records a discrete edit. Clears redo, because the edit diverges from the redo branch. */
export function commit(h: History, next: BoardDoc): History {
  if (next === h.present) return h;
  const past = [...h.past, h.present].slice(-HISTORY_LIMIT);
  return { present: next, past, future: [], dragStart: null };
}

export function undo(h: History): History {
  const prev = h.past[h.past.length - 1];
  if (!prev || h.dragStart) return h;
  return { present: prev, past: h.past.slice(0, -1), future: [h.present, ...h.future].slice(0, HISTORY_LIMIT), dragStart: null };
}

export function redo(h: History): History {
  const next = h.future[0];
  if (!next || h.dragStart) return h;
  return { present: next, past: [...h.past, h.present].slice(-HISTORY_LIMIT), future: h.future.slice(1), dragStart: null };
}

export function beginDrag(h: History): History {
  return h.dragStart ? h : { ...h, dragStart: h.present };
}

export function updateDrag(h: History, next: BoardDoc): History {
  return h.dragStart ? { ...h, present: next } : h;
}

export function endDrag(h: History): History {
  if (!h.dragStart) return h;
  if (h.dragStart === h.present) return { ...h, dragStart: null };
  const past = [...h.past, h.dragStart].slice(-HISTORY_LIMIT);
  return { present: h.present, past, future: [], dragStart: null };
}

export function cancelDrag(h: History): History {
  if (!h.dragStart) return h;
  return { ...h, present: h.dragStart, dragStart: null };
}

/** Adds copies of the entities in `clip` with fresh IDs, offset on the map. Returns the copies' IDs. */
export function pasteEntities(
  doc: BoardDoc,
  clip: BoardDoc,
  newId: () => string,
  offset: Point = { x: 0.03, y: 0.03 },
): { doc: BoardDoc; selection: Set<string> } {
  const selection = new Set<string>();
  const fresh = () => {
    const id = newId();
    selection.add(id);
    return id;
  };
  const shift = (p: Point) => roundPoint(clamp01({ x: p.x + offset.x, y: p.y + offset.y }));
  return {
    doc: {
      ...doc,
      markers: [...doc.markers, ...clip.markers.map((m) => ({ ...m, id: fresh(), position: shift(m.position) }))],
      lines: [...doc.lines, ...clip.lines.map((l) => ({ ...l, id: fresh(), from: shift(l.from), to: shift(l.to) }))],
      areas: [...doc.areas, ...clip.areas.map((a) => ({ ...a, id: fresh(), center: shift(a.center) }))],
    },
    selection,
  };
}

/** Copies the selected entities (without their tracks) into a clipboard document. */
export function pickEntities(doc: BoardDoc, selected: ReadonlySet<string>): BoardDoc {
  return {
    ...emptyBoard(),
    markers: doc.markers.filter((m) => selected.has(m.id)),
    lines: doc.lines.filter((l) => selected.has(l.id)),
    areas: doc.areas.filter((a) => selected.has(a.id)),
  };
}

/** Replaces the stages after checking them. Returns the error text instead when they do not fit. */
export function setStages(doc: BoardDoc, stages: Stage[]): BoardDoc | string {
  const problem = validateStages(stages, doc.timeline.durationMs);
  if (problem) return problem;
  return { ...doc, timeline: { ...doc.timeline, stages } };
}

/**
 * Sets or clears a sync point. The target must be a keyed item, and the result must not loop:
 * a loop would leave start times undefined.
 */
export function setSync(
  doc: BoardDoc,
  entityId: string,
  sync: { entityId: string; atMs: number } | null,
): BoardDoc | string {
  if (!doc.timeline.tracks.some((t) => t.entityId === entityId)) return "that item has no keys yet";
  if (sync && !doc.timeline.tracks.some((t) => t.entityId === sync.entityId)) return "the item to sync with has no keys";
  const tracks: Track[] = doc.timeline.tracks.map((t) => {
    if (t.entityId !== entityId) return t;
    const { sync: _previous, ...rest } = t;
    return sync ? { ...rest, sync } : rest;
  });
  const offsets = resolveOffsets(tracks as SyncedTrack[]);
  if (typeof offsets === "string") return offsets;
  return { ...doc, timeline: { ...doc.timeline, tracks } };
}

/** Moves one key to a new time (trim handle). Returns the error text when the move is not allowed. */
export function moveKey(doc: BoardDoc, entityId: string, index: number, newMs: number): BoardDoc | string {
  const track = doc.timeline.tracks.find((t) => t.entityId === entityId);
  if (!track) return "that item has no keys";
  if (newMs > doc.timeline.durationMs) return "keys must stay in order inside the timeline";
  const moved = moveKeyTime(track, index, newMs);
  if (!moved) return "keys must stay in order inside the timeline";
  return {
    ...doc,
    timeline: { ...doc.timeline, tracks: doc.timeline.tracks.map((t) => (t.entityId === entityId ? moved : t)) },
  };
}
