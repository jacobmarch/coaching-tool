import { describe, expect, it } from "vitest";
import { formatClock, parseClock } from "./clock";

describe("formatClock", () => {
  it("shows m:ss and h:mm:ss", () => {
    expect(formatClock(0)).toBe("0:00");
    expect(formatClock(90_500)).toBe("1:30");
    expect(formatClock(3_723_000)).toBe("1:02:03");
  });
  it("never shows a negative time", () => {
    expect(formatClock(-5)).toBe("0:00");
  });
});

describe("parseClock", () => {
  it("reads seconds, m:ss, h:mm:ss and fractions", () => {
    expect(parseClock("90")).toBe(90_000);
    expect(parseClock("1:30")).toBe(90_000);
    expect(parseClock("1:02:03")).toBe(3_723_000);
    expect(parseClock("1:30.25")).toBe(90_250);
  });
  it("refuses text that is not a time", () => {
    expect(parseClock("")).toBeNull();
    expect(parseClock("abc")).toBeNull();
    expect(parseClock("-5")).toBeNull();
    expect(parseClock("1:75")).toBeNull();
    expect(parseClock("11:00:00")).toBeNull();
  });
});
