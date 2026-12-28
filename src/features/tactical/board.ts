// Versioned tactical board document with bounded undo. Pure: rendering and pointer handling live
// in BoardView.tsx. One drag is one undo step; a cancelled drag leaves no history entry.

import { clamp01, roundPoint, type Point } from "./geometry";

export const BOARD_SCHEMA_VERSION = 1;
export const HISTORY_LIMIT = 100;

export interface Marker {
  id: string;
  label: string;
  color: string;
  layer: number;
  position: Point;
}

export interface BoardDoc {
  schemaVersion: number;
  markers: Marker[];
}

export const emptyBoard = (): BoardDoc => ({ schemaVersion: BOARD_SCHEMA_VERSION, markers: [] });

/** Reads a stored document. A newer schema is refused rather than guessed at (read-only in the UI). */
export function parseBoard(raw: unknown): { ok: true; doc: BoardDoc } | { ok: false; reason: string } {
  if (typeof raw !== "object" || raw === null) return { ok: false, reason: "not a board document" };
  const v = (raw as { schemaVersion?: unknown }).schemaVersion;
  if (typeof v !== "number" || !Number.isInteger(v) || v < 1) return { ok: false, reason: "missing schema version" };
  if (v > BOARD_SCHEMA_VERSION) return { ok: false, reason: `made by a newer version (schema ${v})` };
  const markers = (raw as { markers?: unknown }).markers;
  if (!Array.isArray(markers)) return { ok: false, reason: "markers are missing" };
  return { ok: true, doc: raw as BoardDoc };
}

export function addMarker(doc: BoardDoc, marker: Marker): BoardDoc {
  if (doc.markers.some((m) => m.id === marker.id)) return doc;
  return { ...doc, markers: [...doc.markers, { ...marker, position: roundPoint(clamp01(marker.position)) }] };
}

/** Moves a set of markers by a delta in normalized units, keeping them on the map. */
export function moveMarkers(doc: BoardDoc, ids: ReadonlySet<string>, delta: Point): BoardDoc {
  return {
    ...doc,
    markers: doc.markers.map((m) =>
      ids.has(m.id)
        ? { ...m, position: roundPoint(clamp01({ x: m.position.x + delta.x, y: m.position.y + delta.y })) }
        : m,
    ),
  };
}

export function deleteMarkers(doc: BoardDoc, ids: ReadonlySet<string>): BoardDoc {
  return { ...doc, markers: doc.markers.filter((m) => !ids.has(m.id)) };
}

export function relabel(doc: BoardDoc, id: string, label: string): BoardDoc {
  return { ...doc, markers: doc.markers.map((m) => (m.id === id ? { ...m, label } : m)) };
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

/** Starts a drag. The snapshot is kept so cancel can restore it without touching history. */
export function beginDrag(h: History): History {
  return h.dragStart ? h : { ...h, dragStart: h.present };
}

/** Updates the live document during a drag without adding history entries. */
export function updateDrag(h: History, next: BoardDoc): History {
  return h.dragStart ? { ...h, present: next } : h;
}

/** Ends a drag. One entry for the whole drag, or none if nothing changed. */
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

/* ---------- ordering and precision ---------- */

/** Rounds a point to a grid of `step` (fraction of the map). `step` of 0 means no snapping. */
export function snapPoint(p: Point, step: number): Point {
  if (step <= 0) return p;
  return { x: Math.round(p.x / step) * step, y: Math.round(p.y / step) * step };
}

/** Sets the layer of selected markers to one above the current maximum. Keeps relative order. */
export function bringToFront(doc: BoardDoc, ids: ReadonlySet<string>): BoardDoc {
  const top = doc.markers.reduce((max, m) => Math.max(max, m.layer), 0);
  let next = top;
  return {
    ...doc,
    markers: doc.markers.map((m) => (ids.has(m.id) ? { ...m, layer: ++next } : m)),
  };
}

/** Sets an exact position from the inspector. Values are clamped to the map. */
export function setPosition(doc: BoardDoc, id: string, position: Point): BoardDoc {
  return {
    ...doc,
    markers: doc.markers.map((m) => (m.id === id ? { ...m, position: roundPoint(clamp01(position)) } : m)),
  };
}
