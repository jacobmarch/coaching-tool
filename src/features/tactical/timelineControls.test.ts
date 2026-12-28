import { describe, expect, it } from "vitest";
import { emptyBoard, moveKey, setStages, setSync, type BoardDoc } from "./board";

function withTracks(): BoardDoc {
  const base = emptyBoard();
  return {
    ...base,
    markers: [
      { id: "a", label: "Alpha", position: { x: 0.1, y: 0.1 }, layer: 0, color: "#4a9eff" },
      { id: "b", label: "Bravo", position: { x: 0.2, y: 0.2 }, layer: 0, color: "#4a9eff" },
    ],
    timeline: {
      durationMs: 10_000,
      tracks: [
        { entityId: "a", keys: [{ atMs: 0, position: { x: 0.1, y: 0.1 } }, { atMs: 3000, position: { x: 0.5, y: 0.5 } }] },
        { entityId: "b", keys: [{ atMs: 0, position: { x: 0.2, y: 0.2 } }] },
      ],
    },
  };
}

describe("stages", () => {
  it("accepts ordered stages and refuses overlap or overrun", () => {
    const doc = withTracks();
    expect(typeof setStages(doc, [{ name: "Setup", startMs: 0, endMs: 4000 }, { name: "Go", startMs: 4000, endMs: 10_000 }])).toBe("object");
    expect(setStages(doc, [{ name: "A", startMs: 0, endMs: 5000 }, { name: "B", startMs: 4000, endMs: 9000 }])).toMatch(/overlap/);
    expect(setStages(doc, [{ name: "A", startMs: 0, endMs: 11_000 }])).toMatch(/after the timeline/);
  });
});

describe("sync points", () => {
  it("sets a sync point to a keyed item and clears it", () => {
    const doc = withTracks();
    const synced = setSync(doc, "b", { entityId: "a", atMs: 1000 });
    expect(typeof synced).toBe("object");
    const back = setSync(synced as BoardDoc, "b", null);
    expect(typeof back).toBe("object");
    expect((back as BoardDoc).timeline.tracks[1]).not.toHaveProperty("sync");
  });

  it("refuses a loop and a target with no keys", () => {
    const doc = withTracks();
    const once = setSync(doc, "b", { entityId: "a", atMs: 0 }) as BoardDoc;
    expect(setSync(once, "a", { entityId: "b", atMs: 0 })).toMatch(/cycle/);
    expect(setSync(doc, "b", { entityId: "zz", atMs: 0 })).toMatch(/no keys/);
  });
});

describe("trim handles", () => {
  it("moves a key within its neighbours and refuses an out-of-order move", () => {
    const doc = withTracks();
    const moved = moveKey(doc, "a", 1, 4500);
    expect(typeof moved).toBe("object");
    expect((moved as BoardDoc).timeline.tracks[0]!.keys[1]!.atMs).toBe(4500);
    expect(moveKey(doc, "a", 1, 0)).toMatch(/in order/);
    expect(moveKey(doc, "a", 1, 20_000)).toMatch(/in order/);
  });
});
