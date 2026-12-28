import { describe, expect, it } from "vitest";
import {
  HISTORY_LIMIT,
  addMarker,
  beginDrag,
  cancelDrag,
  commit,
  deleteMarkers,
  emptyBoard,
  endDrag,
  moveMarkers,
  parseBoard,
  redo,
  startHistory,
  undo,
  updateDrag,
  type Marker,
} from "./board";

const m = (id: string, x: number, y: number): Marker => ({ id, label: id, color: "#67a8ff", layer: 0, position: { x, y } });
const ids = (...xs: string[]) => new Set(xs);

describe("board edits", () => {
  it("clamps placement and movement to the map", () => {
    const doc = addMarker(emptyBoard(), m("a", 1.4, -0.2));
    expect(doc.markers[0]?.position).toEqual({ x: 1, y: 0 });
    const moved = moveMarkers(doc, ids("a"), { x: -5, y: 5 });
    expect(moved.markers[0]?.position).toEqual({ x: 0, y: 1 });
  });

  it("ignores a duplicate ID rather than creating two markers", () => {
    const doc = addMarker(emptyBoard(), m("a", 0.1, 0.1));
    expect(addMarker(doc, m("a", 0.9, 0.9))).toBe(doc);
  });

  it("deletes only the selected markers", () => {
    let doc = addMarker(emptyBoard(), m("a", 0.1, 0.1));
    doc = addMarker(doc, m("b", 0.2, 0.2));
    expect(deleteMarkers(doc, ids("a")).markers.map((x) => x.id)).toEqual(["b"]);
  });
});

describe("history", () => {
  it("undoes and redoes a discrete edit", () => {
    let h = startHistory(emptyBoard());
    h = commit(h, addMarker(h.present, m("a", 0.1, 0.1)));
    expect(h.present.markers).toHaveLength(1);
    h = undo(h);
    expect(h.present.markers).toHaveLength(0);
    h = redo(h);
    expect(h.present.markers).toHaveLength(1);
  });

  it("makes one undo step per drag, however many moves it had", () => {
    let h = commit(startHistory(emptyBoard()), addMarker(emptyBoard(), m("a", 0.1, 0.1)));
    h = beginDrag(h);
    for (let i = 0; i < 20; i += 1) {
      h = updateDrag(h, moveMarkers(h.present, ids("a"), { x: 0.01, y: 0 }));
    }
    h = endDrag(h);
    expect(h.past).toHaveLength(2);
    h = undo(h);
    expect(h.present.markers[0]?.position.x).toBeCloseTo(0.1);
  });

  it("cancelling a drag restores the start position and adds no history", () => {
    let h = commit(startHistory(emptyBoard()), addMarker(emptyBoard(), m("a", 0.5, 0.5)));
    const before = h.past.length;
    h = beginDrag(h);
    h = updateDrag(h, moveMarkers(h.present, ids("a"), { x: 0.3, y: 0.3 }));
    h = cancelDrag(h);
    expect(h.present.markers[0]?.position).toEqual({ x: 0.5, y: 0.5 });
    expect(h.past).toHaveLength(before);
  });

  it("a drag that changed nothing leaves no history entry", () => {
    let h = commit(startHistory(emptyBoard()), addMarker(emptyBoard(), m("a", 0.5, 0.5)));
    const before = h.past.length;
    h = endDrag(beginDrag(h));
    expect(h.past).toHaveLength(before);
  });

  it("clears redo after a divergent edit", () => {
    let h = commit(startHistory(emptyBoard()), addMarker(emptyBoard(), m("a", 0.1, 0.1)));
    h = undo(h);
    h = commit(h, addMarker(h.present, m("b", 0.2, 0.2)));
    expect(h.future).toHaveLength(0);
  });

  it("bounds the undo history", () => {
    let h = startHistory(emptyBoard());
    for (let i = 0; i < HISTORY_LIMIT + 30; i += 1) {
      h = commit(h, addMarker(h.present, m(`m${i}`, 0.5, 0.5)));
    }
    expect(h.past.length).toBe(HISTORY_LIMIT);
  });

  it("refuses undo while a drag is open", () => {
    let h = commit(startHistory(emptyBoard()), addMarker(emptyBoard(), m("a", 0.1, 0.1)));
    h = beginDrag(h);
    expect(undo(h)).toBe(h);
  });
});

describe("stored documents", () => {
  it("accepts the current schema and refuses a newer one as read-only", () => {
    expect(parseBoard({ schemaVersion: 1, markers: [] }).ok).toBe(true);
    const newer = parseBoard({ schemaVersion: 2, markers: [] });
    expect(newer).toEqual({ ok: false, reason: "made by a newer version (schema 2)" });
  });

  it("rejects documents without a version or markers", () => {
    expect(parseBoard(null).ok).toBe(false);
    expect(parseBoard({ markers: [] }).ok).toBe(false);
    expect(parseBoard({ schemaVersion: 1 }).ok).toBe(false);
  });
});

import { bringToFront, setPosition, snapPoint } from "./board";

describe("ordering and precision", () => {
  it("snaps to a grid and leaves values alone when snapping is off", () => {
    expect(snapPoint({ x: 0.26, y: 0.49 }, 0.25)).toEqual({ x: 0.25, y: 0.5 });
    expect(snapPoint({ x: 0.26, y: 0.49 }, 0)).toEqual({ x: 0.26, y: 0.49 });
  });

  it("brings selected markers above all others, keeping their order", () => {
    let doc = addMarker(emptyBoard(), m("a", 0.1, 0.1));
    doc = addMarker(doc, m("b", 0.2, 0.2));
    doc = addMarker(doc, m("c", 0.3, 0.3));
    const out = bringToFront(doc, ids("a"));
    const layer = (id: string) => out.markers.find((x) => x.id === id)?.layer ?? -1;
    expect(layer("a")).toBeGreaterThan(layer("b"));
    expect(layer("a")).toBeGreaterThan(layer("c"));
  });

  it("sets an exact position from the inspector, clamped to the map", () => {
    const doc = setPosition(addMarker(emptyBoard(), m("a", 0.1, 0.1)), "a", { x: 2, y: 0.333333333 });
    expect(doc.markers[0]?.position).toEqual({ x: 1, y: 0.333333 });
  });
});
