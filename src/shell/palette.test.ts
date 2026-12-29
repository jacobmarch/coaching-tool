import { describe, expect, it } from "vitest";
import { filterPalette, moveHighlight, type PaletteItem } from "./palette";

const items: PaletteItem[] = [
  { id: "1", title: "B split", detail: "Ascent · attack" },
  { id: "2", title: "A short", detail: "Bind · defense" },
  { id: "3", title: "Mid control", detail: "Ascent · defense" },
];

describe("filterPalette", () => {
  it("returns everything for an empty query", () => {
    expect(filterPalette(items, "   ")).toHaveLength(3);
  });

  it("requires every term, in any field, case-insensitively", () => {
    expect(filterPalette(items, "ASCENT defense").map((i) => i.id)).toEqual(["3"]);
  });

  it("matches on detail text too", () => {
    expect(filterPalette(items, "bind").map((i) => i.id)).toEqual(["2"]);
  });

  it("returns nothing when a term matches no item", () => {
    expect(filterPalette(items, "haven")).toEqual([]);
  });

  it("caps the number of results", () => {
    expect(filterPalette(items, "", 2)).toHaveLength(2);
  });
});

describe("moveHighlight", () => {
  it("wraps in both directions", () => {
    expect(moveHighlight(0, -1, 3)).toBe(2);
    expect(moveHighlight(2, 1, 3)).toBe(0);
  });

  it("stays at zero for an empty list", () => {
    expect(moveHighlight(0, 1, 0)).toBe(0);
  });
});
