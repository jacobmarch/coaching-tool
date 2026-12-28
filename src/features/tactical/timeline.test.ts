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

import {
  moveKeyTime,
  resolveOffsets,
  sceneWithSync,
  stageAt,
  travelMs,
  validateStages,
  type SyncedTrack,
  type Stage,
} from "./timeline";

const P = (x: number, y = 0) => ({ x, y });

describe("section 5 boundary tests", () => {
  it("exact ability expiry: the end instant belongs to the next stage", () => {
    const stages: Stage[] = [
      { name: "setup", startMs: 0, endMs: 2000 },
      { name: "execute", startMs: 2000, endMs: 5000 },
    ];
    expect(stageAt(stages, 1999)?.name).toBe("setup");
    expect(stageAt(stages, 2000)?.name).toBe("execute");
    expect(stageAt(stages, 5000)).toBeNull();
  });

  it("simultaneous actions evaluate independently and deterministically", () => {
    const a: Track = { entityId: "a", keys: [{ atMs: 0, position: P(0) }, { atMs: 1000, position: P(1) }] };
    const b: Track = { entityId: "b", keys: [{ atMs: 0, position: P(0, 1) }, { atMs: 1000, position: P(1, 1) }] };
    const s1 = sceneAt({ durationMs: 1000, tracks: [a, b] }, 500);
    const s2 = sceneAt({ durationMs: 1000, tracks: [b, a] }, 500);
    expect(new Map(s1)).toEqual(new Map(s2));
    expect(s1.get("a")?.x).toBeCloseTo(0.5);
    expect(s1.get("b")?.x).toBeCloseTo(0.5);
  });

  it("speed changes: walking at a rate takes path length divided by speed", () => {
    expect(travelMs(P(0), P(0.5), 0.5)).toBe(1000);
    expect(travelMs(P(0, 0), P(0.3, 0.4), 0.5)).toBe(1000);
    expect(() => travelMs(P(0), P(1), 0)).toThrow();
  });
});

describe("stages", () => {
  it("rejects overlaps, unnamed stages and stages outside the timeline", () => {
    expect(validateStages([{ name: "a", startMs: 0, endMs: 1000 }, { name: "b", startMs: 900, endMs: 2000 }], 3000)).not.toBeNull();
    expect(validateStages([{ name: " ", startMs: 0, endMs: 1000 }], 3000)).not.toBeNull();
    expect(validateStages([{ name: "a", startMs: 0, endMs: 4000 }], 3000)).not.toBeNull();
    expect(validateStages([{ name: "a", startMs: 0, endMs: 1000 }, { name: "b", startMs: 1000, endMs: 2000 }], 3000)).toBeNull();
  });
});

describe("trim handles", () => {
  it("moves a key time only between its neighbours", () => {
    const t: Track = { entityId: "a", keys: [{ atMs: 0, position: P(0) }, { atMs: 1000, position: P(1) }, { atMs: 3000, position: P(1) }] };
    expect(moveKeyTime(t, 1, 2500)?.keys[1]?.atMs).toBe(2500);
    expect(moveKeyTime(t, 1, 0)).toBeNull();
    expect(moveKeyTime(t, 1, 3000)).toBeNull();
    expect(moveKeyTime(t, 1, 1.5)).toBeNull();
  });
});

describe("sync points", () => {
  const base: SyncedTrack = { entityId: "a", keys: [{ atMs: 0, position: P(0) }, { atMs: 1000, position: P(1) }] };
  const follower: SyncedTrack = {
    entityId: "b",
    keys: [{ atMs: 0, position: P(0, 1) }, { atMs: 1000, position: P(1, 1) }],
    sync: { entityId: "a", atMs: 500 },
  };

  it("runs a follower on its own clock offset by the sync point", () => {
    const scene = sceneWithSync([base, follower], 1000);
    expect(typeof scene).not.toBe("string");
    if (typeof scene === "string") return;
    expect(scene.get("a")?.x).toBeCloseTo(1);
    // The follower has been running for 500 ms, so it is halfway along.
    expect(scene.get("b")?.x).toBeCloseTo(0.5);
  });

  it("rejects a sync cycle", () => {
    const x: SyncedTrack = { entityId: "x", keys: [{ atMs: 0, position: P(0) }], sync: { entityId: "y", atMs: 0 } };
    const y: SyncedTrack = { entityId: "y", keys: [{ atMs: 0, position: P(0) }], sync: { entityId: "x", atMs: 0 } };
    expect(resolveOffsets([x, y])).toMatch(/cycle/);
    expect(resolveOffsets([x, base])).toMatch(/unknown item y/);
  });

  it("chains offsets through several tracks", () => {
    const c: SyncedTrack = { entityId: "c", keys: [{ atMs: 0, position: P(0) }], sync: { entityId: "b", atMs: 250 } };
    const offsets = resolveOffsets([base, follower, c]);
    expect(typeof offsets).not.toBe("string");
    if (typeof offsets === "string") return;
    expect(offsets.get("c")).toBe(750);
  });
});
