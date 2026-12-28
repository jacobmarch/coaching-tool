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
}

export interface Timeline {
  durationMs: number;
  tracks: Track[];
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
