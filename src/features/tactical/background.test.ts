import { describe, expect, it } from "vitest";
import { emptyBoard, mapAspect, parseBoard, withBackground } from "./board";

const sha = "a".repeat(64);

describe("map picture background", () => {
  it("keeps the placeholder 16:9 when there is no picture", () => {
    expect(mapAspect(emptyBoard())).toBeCloseTo(16 / 9);
  });

  it("takes the picture's own aspect ratio", () => {
    const doc = withBackground(emptyBoard(), { assetSha256: sha, widthPx: 800, heightPx: 600 });
    expect(mapAspect(doc)).toBeCloseTo(4 / 3);
  });

  it("reads a saved background and leaves an old board without one", () => {
    const saved = parseBoard({ schemaVersion: 1, markers: [], background: { assetSha256: sha, widthPx: 80, heightPx: 40 } });
    expect(saved.ok && saved.doc.background).toEqual({ assetSha256: sha, widthPx: 80, heightPx: 40 });
    const old = parseBoard({ schemaVersion: 1, markers: [] });
    expect(old.ok && old.doc.background).toBeNull();
  });

  it("ignores a malformed background instead of drawing it", () => {
    const bad = parseBoard({ schemaVersion: 1, markers: [], background: { assetSha256: 7 } });
    expect(bad.ok && bad.doc.background).toBeNull();
  });
});
