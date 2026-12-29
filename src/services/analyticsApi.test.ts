import { describe, expect, it } from "vitest";
import { formatRate, formatRatio, groupLabel, ratioValue } from "./analyticsApi";

describe("analytics display", () => {
  it("shows a ratio with its denominator", () => {
    expect(formatRatio({ numerator: 5, denominator: 8 })).toBe("62.5% (5 of 8)");
  });
  it("shows an em dash when nothing was eligible", () => {
    expect(ratioValue({ numerator: 0, denominator: 0 })).toBeNull();
    expect(formatRatio({ numerator: 0, denominator: 0 })).toBe("— (0 of 0)");
  });
  it("labels a combined reported rate as estimated", () => {
    const r = {
      roundsInScope: 30, roundsWithValue: 30, total: 4200, value: 140, coverage: { numerator: 30, denominator: 42 },
      estimated: true, reportedMaps: 1, mapsWithoutRounds: 0, mapsInvalid: 0, discrepancyMaps: 0,
    };
    expect(formatRate(r, 0)).toBe("140 (estimated)");
  });
  it("shows coverage when a rate is undefined", () => {
    const r = {
      roundsInScope: 12, roundsWithValue: 0, total: 0, value: null, coverage: { numerator: 0, denominator: 12 },
      estimated: false, reportedMaps: 0, mapsWithoutRounds: 0, mapsInvalid: 0, discrepancyMaps: 0,
    };
    expect(formatRate(r)).toBe("— (coverage 0 of 12 rounds)");
  });
});

describe("dashboard group labels", () => {
  it("shows the recorded name, the ID when no name is known, and the unknown text for an empty key", () => {
    const labels = { t1: "Team One" };
    expect(groupLabel("t1", labels, "Unassigned")).toBe("Team One");
    expect(groupLabel("t9", labels, "Unassigned")).toBe("t9");
    expect(groupLabel("", labels, "Unassigned")).toBe("Unassigned");
  });
});
