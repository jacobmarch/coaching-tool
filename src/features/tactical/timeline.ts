// Timeline evaluation (T11). Pure functions: the scene at any time is computed directly from the
// keyframes, so seeking backwards gives the same result as seeking forwards. Times are integer ms.
// Intervals are half-open: a keyframe at t applies from t up to, but not including, the next one.

import type { Point } from "./geometry";

export interface Keyframe {
  /** Time in integer milliseconds from the start of the timeline. */
  atMs: number;
  position: Point;
}

/** Keyframes per entity, sorted by time. Two keys at the same time are rejected by `validateTrack`. */
export interface Track {
  entityId: string;
  keys: Keyframe[];
  /** Optional: this track's clock starts when another keyed track reaches `atMs` on its clock. */
  sync?: { entityId: string; atMs: number };
}

export interface Timeline {
  durationMs: number;
  tracks: Track[];
  /** Named stretches of the timeline, ordered and non-overlapping. */
  stages?: Stage[];
}

export function validateTrack(track: Track): string | null {
  for (let i = 0; i < track.keys.length; i += 1) {
    const k = track.keys[i];
    if (!k || !Number.isInteger(k.atMs) || k.atMs < 0) return "keyframe times must be whole milliseconds from 0";
    if (i > 0 && track.keys[i - 1] && (track.keys[i - 1] as Keyframe).atMs >= k.atMs) {
      return "keyframes must be in increasing time order without duplicates";
    }
  }
  return null;
}

/** Inserts or replaces the key at `atMs`, keeping the track sorted. Returns a new track. */
export function setKey(track: Track, atMs: number, position: Point): Track {
  const keys = track.keys.filter((k) => k.atMs !== atMs);
  keys.push({ atMs, position });
  keys.sort((a, b) => a.atMs - b.atMs);
  return { ...track, keys };
}

/**
 * Position of one entity at time `t`.
 * - Before the first key: the entity is at the first key's position (it has not moved yet).
 * - Between keys: linear interpolation.
 * - At or after the last key: holds the last position (the pose is kept across gaps).
 */
export function positionAt(track: Track, t: number): Point | null {
  const keys = track.keys;
  const first = keys[0];
  if (!first) return null;
  if (t <= first.atMs) return first.position;
  for (let i = 0; i < keys.length - 1; i += 1) {
    const a = keys[i];
    const b = keys[i + 1];
    if (!a || !b) break;
    if (t >= a.atMs && t < b.atMs) {
      const f = (t - a.atMs) / (b.atMs - a.atMs);
      return { x: a.position.x + (b.position.x - a.position.x) * f, y: a.position.y + (b.position.y - a.position.y) * f };
    }
  }
  return (keys[keys.length - 1] as Keyframe).position;
}

/** Map of entity ID to position at time `t`. Entities without a track are not in the result. */
export function sceneAt(timeline: Timeline, t: number): Map<string, Point> {
  const out = new Map<string, Point>();
  for (const track of timeline.tracks) {
    const p = positionAt(track, t);
    if (p) out.set(track.entityId, p);
  }
  return out;
}

export function clampTime(t: number, durationMs: number): number {
  return Math.min(durationMs, Math.max(0, Math.round(t)));
}

/* ---------- T11 rest: stages, speed, sync points, trim ---------- */

export interface Stage {
  name: string;
  startMs: number;
  endMs: number;
}

/** Stages must be named, ordered, non-overlapping and inside the timeline. */
export function validateStages(stages: Stage[], durationMs: number): string | null {
  let previousEnd = 0;
  for (const s of stages) {
    if (!s.name.trim()) return "every stage needs a name";
    if (!Number.isInteger(s.startMs) || !Number.isInteger(s.endMs)) return "stage times must be whole milliseconds";
    if (s.startMs < previousEnd) return "stages must not overlap";
    if (s.endMs <= s.startMs) return "a stage must end after it starts";
    if (s.endMs > durationMs) return "a stage ends after the timeline";
    previousEnd = s.endMs;
  }
  return null;
}

/** Half-open: a stage covers [startMs, endMs). The exact end belongs to the next stage. */
export function stageAt(stages: Stage[], t: number): Stage | null {
  return stages.find((s) => t >= s.startMs && t < s.endMs) ?? null;
}

/** Time in ms to walk a straight path at `unitsPerSecond` (map fractions per second). */
export function travelMs(from: Point, to: Point, unitsPerSecond: number): number {
  if (!(unitsPerSecond > 0)) throw new Error("speed must be positive");
  const d = Math.hypot(to.x - from.x, to.y - from.y);
  return Math.round((d / unitsPerSecond) * 1000);
}

/** Moves one keyframe's time, staying strictly between its neighbours. Returns null if impossible. */
export function moveKeyTime(track: Track, index: number, newMs: number): Track | null {
  const keys = track.keys;
  const k = keys[index];
  if (!k || !Number.isInteger(newMs) || newMs < 0) return null;
  const prev = index > 0 ? keys[index - 1] : undefined;
  const next = index < keys.length - 1 ? keys[index + 1] : undefined;
  if (prev && newMs <= prev.atMs) return null;
  if (next && newMs >= next.atMs) return null;
  const out = keys.map((key, i) => (i === index ? { ...key, atMs: newMs } : key));
  return { ...track, keys: out };
}

/**
 * Sync point: this track's clock starts when another track reaches `atMs` on its own clock.
 * Offsets are resolved through the chain. A cycle, or a missing target, is an error.
 */
export interface SyncedTrack extends Track {
  sync?: { entityId: string; atMs: number };
}

export function resolveOffsets(tracks: SyncedTrack[]): Map<string, number> | string {
  const byId = new Map(tracks.map((t) => [t.entityId, t] as const));
  const offsets = new Map<string, number>();
  const visiting = new Set<string>();
  const resolve = (id: string): number | string => {
    const cached = offsets.get(id);
    if (cached !== undefined) return cached;
    if (visiting.has(id)) return `sync cycle through ${id}`;
    const track = byId.get(id);
    if (!track) return `unknown item ${id}`;
    if (!track.sync) {
      offsets.set(id, 0);
      return 0;
    }
    visiting.add(id);
    const base = resolve(track.sync.entityId);
    visiting.delete(id);
    if (typeof base === "string") return base;
    const value = base + track.sync.atMs;
    offsets.set(id, value);
    return value;
  };
  for (const t of tracks) {
    const r = resolve(t.entityId);
    if (typeof r === "string") return r;
  }
  return offsets;
}

/** Scene at time t with sync offsets applied: each track sees its own local clock. */
export function sceneWithSync(tracks: SyncedTrack[], t: number): Map<string, Point> | string {
  const offsets = resolveOffsets(tracks);
  if (typeof offsets === "string") return offsets;
  const out = new Map<string, Point>();
  for (const track of tracks) {
    const local = t - (offsets.get(track.entityId) ?? 0);
    const p = positionAt(track, local);
    if (p) out.set(track.entityId, p);
  }
  return out;
}
