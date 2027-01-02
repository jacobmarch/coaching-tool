import { describe, expect, it } from "vitest";
import { mapArtFor, toImageFraction } from "./minimap";

describe("mapArtFor", () => {
  it("returns the bundled picture and conversion for a known map", () => {
    const art = mapArtFor("Ascent");
    expect(art?.imageUrl).toBe("/maps/ascent.png");
    expect(art?.xMultiplier).toBe(7e-5);
  });

  it("returns null for an unknown or missing map, so the trail fallback is used", () => {
    expect(mapArtFor("The Range")).toBeNull();
    expect(mapArtFor(null)).toBeNull();
  });
});

describe("toImageFraction", () => {
  it("drives the image U axis from game Y and the V axis from game X", () => {
    const art = mapArtFor("Ascent");
    if (!art) throw new Error("Ascent art missing");
    // Ascent's A site callout (game x 6153.6, y -6626.2) lands inside the upper olive area of the picture (u about 0.27 to 0.36, v about 0.08 to 0.22).
    const { u, v } = toImageFraction(art, 6153.6, -6626.2);
    expect(u).toBeCloseTo(0.350, 3);
    expect(v).toBeCloseTo(0.142, 3);
  });
});
