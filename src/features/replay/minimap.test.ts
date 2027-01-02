import { describe, expect, it } from "vitest";
import { mapArtFor, toImageFraction, type MapArt } from "./minimap";

describe("mapArtFor", () => {
  it("returns null when no art is bundled, so the trail fallback is used", () => {
    expect(mapArtFor("Ascent")).toBeNull();
    expect(mapArtFor(null)).toBeNull();
  });
});

describe("toImageFraction", () => {
  const art: MapArt = { imageUrl: "x", xMultiplier: 0.5, xScalarToAdd: 0.5, yMultiplier: -0.5, yScalarToAdd: 0.5 };

  it("applies the multiplier and offset on each axis", () => {
    expect(toImageFraction(art, 0, 0)).toEqual({ u: 0.5, v: 0.5 });
    expect(toImageFraction(art, 1, 1)).toEqual({ u: 1, v: 0 });
  });
});
