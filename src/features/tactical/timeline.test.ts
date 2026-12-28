import { describe, expect, it } from "vitest";
import { positionAt, sceneAt, setKey, validateTrack, clampTime, type Track } from "./timeline";

const track: Track = {
  entityId: "p1",
  keys: [
    { atMs: 0, position: { x: 0, y: 0 } },
    { atMs: 1000, position: { x: 1, y: 0 } },
    { atMs: 3000, position: { x: 1, y: 1 } },
  ],
};

describe("positionAt", () => {
  it("is exact at the first key, the midpoint and the last key", () => {
    expect(positionAt(track, 0)).toEqual({ x: 0, y: 0 });
    expect(positionAt(track, 500)?.x).toBeCloseTo(0.5);
    expect(positionAt(track, 3000)).toEqual({ x: 1, y: 1 });
  });

  it("uses the half-open interval: the exact boundary belongs to the later key", () => {
    expect(positionAt(track, 1000)).toEqual({ x: 1, y: 0 });
    expect(positionAt(track, 999)?.x).toBeLessThan(1);
  });

  it("holds the pose before the first key and after the last key", () => {
    const late: Track = { entityId: "p", keys: [{ atMs: 500, position: { x: 0.2, y: 0.2 } }] };
    expect(positionAt(late, 0)).toEqual({ x: 0.2, y: 0.2 });
    expect(positionAt(late, 99999)).toEqual({ x: 0.2, y: 0.2 });
  });

  it("returns null for an empty track", () => {
    expect(positionAt({ entityId: "p", keys: [] }, 10)).toBeNull();
  });

  it("gives the same result whether reached by seeking forwards or backwards", () => {
    const times = [0, 200, 900, 1000, 2500, 3000, 4000];
    const forward = times.map((t) => positionAt(track, t));
    const backward = [...times].reverse().map((t) => positionAt(track, t)).reverse();
    expect(backward).toEqual(forward);
  });
});

describe("sceneAt and editing", () => {
  it("evaluates every track at one time, with no shared state", () => {
    const scene = sceneAt({ durationMs: 3000, tracks: [track, { entityId: "p2", keys: [{ atMs: 0, position: { x: 0.9, y: 0.9 } }] }] }, 1000);
    expect(scene.get("p1")).toEqual({ x: 1, y: 0 });
    expect(scene.get("p2")).toEqual({ x: 0.9, y: 0.9 });
  });

  it("setKey replaces a key at the same time and keeps order", () => {
    const t2 = setKey(track, 1000, { x: 0.5, y: 0.5 });
    expect(t2.keys.map((k) => k.atMs)).toEqual([0, 1000, 3000]);
    expect(t2.keys[1]?.position).toEqual({ x: 0.5, y: 0.5 });
    expect(setKey(track, 2000, { x: 0, y: 0 }).keys.map((k) => k.atMs)).toEqual([0, 1000, 2000, 3000]);
  });

  it("rejects duplicate, unsorted or fractional key times", () => {
    expect(validateTrack(track)).toBeNull();
    expect(validateTrack({ entityId: "p", keys: [{ atMs: 5, position: { x: 0, y: 0 } }, { atMs: 5, position: { x: 0, y: 0 } }] })).not.toBeNull();
    expect(validateTrack({ entityId: "p", keys: [{ atMs: 9, position: { x: 0, y: 0 } }, { atMs: 4, position: { x: 0, y: 0 } }] })).not.toBeNull();
    expect(validateTrack({ entityId: "p", keys: [{ atMs: 1.5, position: { x: 0, y: 0 } }] })).not.toBeNull();
  });

  it("clamps the playhead to the timeline", () => {
    expect(clampTime(-5, 3000)).toBe(0);
    expect(clampTime(9999, 3000)).toBe(3000);
    expect(clampTime(1234.6, 3000)).toBe(1235);
  });
});
