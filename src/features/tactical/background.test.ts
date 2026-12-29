import { describe, expect, it } from "vitest";
import { addPicture, calibrationFromTwoPoints, emptyBoard, mapAspect, parseBoard, removePicture, withBackground } from "./board";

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

  it("sets metres per pixel from two points and a known distance", () => {
    const bg = { assetSha256: sha, widthPx: 800, heightPx: 400 };
    // Across the full width: 800 px. 40 m over 800 px is 0.05 m per pixel.
    const r = calibrationFromTwoPoints({ x: 0, y: 0.5 }, { x: 1, y: 0.5 }, 40, bg);
    expect(r.ok && r.calibration.scaleMetresPerPixel).toBeCloseTo(0.05);
    expect(r.ok && r.calibration.scaleConfidence).toBe("medium");
  });

  it("refuses points that are too close, or a distance that is not positive", () => {
    const bg = { assetSha256: sha, widthPx: 800, heightPx: 400 };
    expect(calibrationFromTwoPoints({ x: 0.5, y: 0.5 }, { x: 0.5001, y: 0.5 }, 10, bg).ok).toBe(false);
    expect(calibrationFromTwoPoints({ x: 0, y: 0 }, { x: 1, y: 0 }, 0, bg).ok).toBe(false);
    expect(calibrationFromTwoPoints({ x: 0, y: 0 }, { x: 1, y: 0 }, Number.NaN, bg).ok).toBe(false);
  });
});

describe("lineup pictures on the board", () => {
  const pic = { id: "p1", assetSha256: "b".repeat(64), widthPx: 80, heightPx: 40, position: { x: 0.2, y: 0.3 }, width: 0.2 };

  it("adds and removes pictures by id, and ignores a duplicate id", () => {
    const with1 = addPicture(emptyBoard(), pic);
    expect(with1.pictures).toHaveLength(1);
    expect(addPicture(with1, pic).pictures).toHaveLength(1);
    expect(removePicture(with1, "p1").pictures).toHaveLength(0);
  });

  it("reads saved pictures and drops malformed ones", () => {
    const parsed = parseBoard({ schemaVersion: 1, markers: [], pictures: [pic, { id: 3 }] });
    expect(parsed.ok && parsed.doc.pictures).toEqual([pic]);
  });
});
