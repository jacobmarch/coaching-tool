import { describe, expect, it } from "vitest";
import { isValidCalibration, roundPoint } from "./geometry";

describe("calibration checks", () => {
  it("rejects zero, negative and non-finite sizes", () => {
    expect(isValidCalibration({ widthMetres: 0, heightMetres: 10 })).toBe(false);
    expect(isValidCalibration({ widthMetres: -1, heightMetres: 10 })).toBe(false);
    expect(isValidCalibration({ widthMetres: Number.NaN, heightMetres: 10 })).toBe(false);
    expect(isValidCalibration({ widthMetres: 10, heightMetres: Number.POSITIVE_INFINITY })).toBe(false);
    expect(isValidCalibration({ widthMetres: 10, heightMetres: 10 })).toBe(true);
  });
});

describe("roundPoint", () => {
  it("rounds to a fixed precision so saved coordinates are stable", () => {
    expect(roundPoint({ x: 0.1234567891, y: 1 / 3 })).toEqual({ x: 0.123457, y: 0.333333 });
  });
});
