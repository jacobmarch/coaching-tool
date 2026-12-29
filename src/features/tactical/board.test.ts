import { describe, expect, it } from "vitest";
import {
  HISTORY_LIMIT,
  MIN_PICTURE_WIDTH,
  maxPictureWidth,
  setPicture,
  type BoardDoc,
  addArea,
  addLine,
  addMarker,
  beginDrag,
  bringToFront,
  cancelDrag,
  commit,
  deleteEntities,
  duplicateEntities,
  emptyBoard,
  endDrag,
  idsInRect,
  layersOf,
  moveEntities,
  parseBoard,
  redo,
  setPosition,
  snapPoint,
  startHistory,
  toggleLayer,
  undo,
  updateDrag,
  visibleEntities,
  type Marker,
} from "./board";

const m = (id: string, x: number, y: number, layer = 0): Marker => ({ id, label: id, color: "#67a8ff", layer, position: { x, y } });
const ids = (...xs: string[]) => new Set(xs);

describe("board edits", () => {
  it("clamps placement and movement to the map", () => {
    const doc = addMarker(emptyBoard(), m("a", 1.4, -0.2));
    expect(doc.markers[0]?.position).toEqual({ x: 1, y: 0 });
    expect(moveEntities(doc, ids("a"), { x: -5, y: 5 }).markers[0]?.position).toEqual({ x: 0, y: 1 });
  });

  it("ignores a duplicate ID across kinds", () => {
    const doc = addMarker(emptyBoard(), m("a", 0.1, 0.1));
    expect(addLine(doc, { id: "a", color: "#fff", layer: 0, from: { x: 0, y: 0 }, to: { x: 1, y: 1 }, arrow: false })).toBe(doc);
  });

  it("moves lines and areas together with markers", () => {
    let doc = addLine(emptyBoard(), { id: "l", color: "#fff", layer: 0, from: { x: 0.1, y: 0.1 }, to: { x: 0.2, y: 0.2 }, arrow: true });
    doc = addArea(doc, { id: "ar", label: "smoke", color: "#fff", layer: 0, center: { x: 0.5, y: 0.5 }, radius: 0.1 });
    const moved = moveEntities(doc, ids("l", "ar"), { x: 0.1, y: 0 });
    expect(moved.lines[0]?.from.x).toBeCloseTo(0.2);
    expect(moved.areas[0]?.center.x).toBeCloseTo(0.6);
  });

  it("deletes a mixed selection", () => {
    let doc = addMarker(emptyBoard(), m("a", 0.1, 0.1));
    doc = addMarker(doc, m("b", 0.2, 0.2));
    expect(deleteEntities(doc, ids("a")).markers.map((x) => x.id)).toEqual(["b"]);
  });

  it("duplicates a selection with fresh IDs and an offset, leaving the originals", () => {
    let doc = addMarker(emptyBoard(), m("a", 0.5, 0.5));
    let n = 0;
    const { doc: out, selection } = duplicateEntities(doc, ids("a"), () => `copy${++n}`);
    expect(out.markers).toHaveLength(2);
    expect([...selection]).toEqual(["copy1"]);
    expect(out.markers[1]?.position.x).toBeCloseTo(0.53);
  });

  it("brings a selection to the front across kinds", () => {
    let doc = addMarker(emptyBoard(), m("a", 0.1, 0.1, 0));
    doc = addArea(doc, { id: "ar", label: "x", color: "#fff", layer: 3, center: { x: 0.5, y: 0.5 }, radius: 0.1 });
    const out = bringToFront(doc, ids("a"));
    expect(out.markers[0]?.layer).toBeGreaterThan(3);
  });
});

describe("layers and selection", () => {
  it("hides a layer without deleting its entities", () => {
    let doc = addMarker(emptyBoard(), m("a", 0.1, 0.1, 1));
    doc = addMarker(doc, m("b", 0.2, 0.2, 2));
    doc = toggleLayer(doc, 1);
    expect(visibleEntities(doc).map((e) => e.item.id)).toEqual(["b"]);
    expect(doc.markers).toHaveLength(2);
    expect(layersOf(doc)).toEqual([1, 2]);
    expect(toggleLayer(doc, 1).hiddenLayers).toEqual([]);
  });

  it("does not select hidden entities with a marquee", () => {
    let doc = addMarker(emptyBoard(), m("a", 0.1, 0.1, 1));
    doc = addMarker(doc, m("b", 0.15, 0.15, 0));
    doc = toggleLayer(doc, 1);
    expect([...idsInRect(doc, { x: 0, y: 0 }, { x: 0.2, y: 0.2 })]).toEqual(["b"]);
  });

  it("selects by marquee from either corner", () => {
    let doc = addMarker(emptyBoard(), m("a", 0.3, 0.3));
    doc = addMarker(doc, m("b", 0.9, 0.9));
    expect([...idsInRect(doc, { x: 0.5, y: 0.5 }, { x: 0.1, y: 0.1 })]).toEqual(["a"]);
  });
});

describe("history", () => {
  it("undoes and redoes a discrete edit", () => {
    let h = startHistory(emptyBoard());
    h = commit(h, addMarker(h.present, m("a", 0.1, 0.1)));
    h = undo(h);
    expect(h.present.markers).toHaveLength(0);
    h = redo(h);
    expect(h.present.markers).toHaveLength(1);
  });

  it("makes one undo step per drag, however many moves it had", () => {
    let h = commit(startHistory(emptyBoard()), addMarker(emptyBoard(), m("a", 0.1, 0.1)));
    h = beginDrag(h);
    for (let i = 0; i < 20; i += 1) h = updateDrag(h, moveEntities(h.present, ids("a"), { x: 0.01, y: 0 }));
    h = endDrag(h);
    expect(h.past).toHaveLength(2);
    h = undo(h);
    expect(h.present.markers[0]?.position.x).toBeCloseTo(0.1);
  });

  it("cancelling a drag restores the start position and adds no history", () => {
    let h = commit(startHistory(emptyBoard()), addMarker(emptyBoard(), m("a", 0.5, 0.5)));
    const before = h.past.length;
    h = beginDrag(h);
    h = updateDrag(h, moveEntities(h.present, ids("a"), { x: 0.3, y: 0.3 }));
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
    for (let i = 0; i < HISTORY_LIMIT + 30; i += 1) h = commit(h, addMarker(h.present, m(`m${i}`, 0.5, 0.5)));
    expect(h.past.length).toBe(HISTORY_LIMIT);
  });

  it("refuses undo while a drag is open", () => {
    let h = commit(startHistory(emptyBoard()), addMarker(emptyBoard(), m("a", 0.1, 0.1)));
    h = beginDrag(h);
    expect(undo(h)).toBe(h);
  });
});

describe("stored documents and precision", () => {
  it("accepts the current schema, fills in newer optional lists, and refuses a newer schema", () => {
    const old = parseBoard({ schemaVersion: 1, markers: [] });
    expect(old.ok && old.doc.lines).toEqual([]);
    expect(parseBoard({ schemaVersion: 2, markers: [] })).toEqual({ ok: false, reason: "made by a newer version (schema 2)" });
  });

  it("rejects documents without a version or markers", () => {
    expect(parseBoard(null).ok).toBe(false);
    expect(parseBoard({ markers: [] }).ok).toBe(false);
    expect(parseBoard({ schemaVersion: 1 }).ok).toBe(false);
  });

  it("snaps to a grid and leaves values alone when snapping is off", () => {
    expect(snapPoint({ x: 0.26, y: 0.49 }, 0.25)).toEqual({ x: 0.25, y: 0.5 });
    expect(snapPoint({ x: 0.26, y: 0.49 }, 0)).toEqual({ x: 0.26, y: 0.49 });
  });

  it("sets an exact position, clamped to the map", () => {
    const doc = setPosition(addMarker(emptyBoard(), m("a", 0.1, 0.1)), "a", { x: 2, y: 0.333333333 });
    expect(doc.markers[0]?.position).toEqual({ x: 1, y: 0.333333 });
  });
});

import { keyAtTime, moveAtTime, ensureTrack } from "./board";
import { sceneAt } from "./timeline";

describe("keyframes on the board", () => {
  it("keys a marker at the playhead and moves it at that time only", () => {
    let doc = addMarker(emptyBoard(), m("a", 0.1, 0.1));
    doc = keyAtTime(doc, ids("a"), 0, new Map([["a", { x: 0.1, y: 0.1 }]]));
    doc = keyAtTime(doc, ids("a"), 2000, new Map([["a", { x: 0.1, y: 0.1 }]]));
    const moved = moveAtTime(doc, ids("a"), { x: 0.5, y: 0 }, 2000);
    expect(sceneAt(moved.timeline, 2000).get("a")?.x).toBeCloseTo(0.6);
    expect(sceneAt(moved.timeline, 0).get("a")?.x).toBeCloseTo(0.1);
  });

  it("removes a marker's track when the marker is deleted", () => {
    let doc = ensureTrack(addMarker(emptyBoard(), m("a", 0.1, 0.1)), "a");
    expect(doc.timeline.tracks).toHaveLength(1);
    doc = deleteEntities(doc, ids("a"));
    expect(doc.timeline.tracks).toHaveLength(0);
  });
});

import { pasteEntities, pickEntities } from "./board";

describe("copy and paste", () => {
  it("pastes copies with fresh IDs, leaving the originals untouched", () => {
    const doc = addMarker(emptyBoard(), m("a", 0.5, 0.5));
    const clip = pickEntities(doc, ids("a"));
    let n = 0;
    const out = pasteEntities(doc, clip, () => `p${++n}`);
    expect(out.doc.markers.map((x) => x.id)).toEqual(["a", "p1"]);
    expect([...out.selection]).toEqual(["p1"]);
    expect(out.doc.markers[1]?.position.x).toBeCloseTo(0.53);
  });
});

describe("lineup picture moves and resizes", () => {
  const picture = {
    id: "p1",
    assetSha256: "c".repeat(64),
    widthPx: 80,
    heightPx: 40,
    position: { x: 0.2, y: 0.2 },
    width: 0.25,
  };
  const withPicture = (): BoardDoc => ({ ...emptyBoard(), pictures: [picture] });
  const aspect16x9 = 16 / 9;

  it("moves a picture and keeps it on the board", () => {
    const moved = setPicture(withPicture(), "p1", { position: { x: 0.5, y: 0.4 } });
    expect(moved.pictures[0]?.position).toEqual({ x: 0.5, y: 0.4 });
    const pushedOff = setPicture(withPicture(), "p1", { position: { x: 0.95, y: 1.4 } });
    const p = pushedOff.pictures[0];
    expect(p?.position.x).toBeCloseTo(1 - 0.25, 5);
    expect(p?.position.y).toBeCloseTo(1 - 0.25 * aspect16x9 * 0.5, 5);
  });

  it("resizes a picture and keeps its shape", () => {
    const resized = setPicture(withPicture(), "p1", { width: 0.5 });
    const p = resized.pictures[0];
    expect(p?.width).toBe(0.5);
    // Its top-left corner stays put; only the size changes.
    expect(p?.position).toEqual({ x: 0.2, y: 0.2 });
  });

  it("will not shrink below the minimum or grow past the board", () => {
    expect(setPicture(withPicture(), "p1", { width: 0 }).pictures[0]?.width).toBe(MIN_PICTURE_WIDTH);
    expect(setPicture(withPicture(), "p1", { width: 3 }).pictures[0]?.width).toBeLessThanOrEqual(1);
  });

  it("stops a tall picture from running off the bottom of the board", () => {
    const tall = { ...picture, widthPx: 40, heightPx: 80 };
    const doc = { ...emptyBoard(), pictures: [tall] };
    const width = maxPictureWidth(doc, tall);
    expect(width * aspect16x9 * 2).toBeLessThanOrEqual(1 + 1e-9);
    expect(setPicture(doc, "p1", { width: 1 }).pictures[0]?.width).toBeCloseTo(width, 9);
  });

  it("rounds positions so repeated nudges leave no float noise", () => {
    let doc = withPicture();
    for (let i = 0; i < 10; i++) doc = setPicture(doc, "p1", { position: { x: (doc.pictures[0]?.position.x ?? 0) + 0.025, y: 0.2 } });
    expect(doc.pictures[0]?.position.x).toBe(0.45);
  });

  it("ignores unknown IDs, non-finite values and no-op changes", () => {
    const doc = withPicture();
    expect(setPicture(doc, "missing", { width: 0.5 })).toBe(doc);
    expect(setPicture(doc, "p1", { width: Number.NaN }).pictures[0]?.width).toBe(0.25);
    expect(setPicture(doc, "p1", { position: { x: Number.NaN, y: 0.2 } }).pictures[0]?.position.x).toBe(0.2);
    expect(setPicture(doc, "p1", { width: 0.25, position: { x: 0.2, y: 0.2 } })).toBe(doc);
  });
});
