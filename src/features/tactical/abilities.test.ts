import { describe, expect, it } from "vitest";
import { ABILITY_DEFAULT_RADIUS, abilityActiveAt, checkAbilityInfo, expiresAtMs, parseAbilityInfo, type AbilityInfo } from "./abilities";
import { emptyBoard, setAbilityInfo, type Area } from "./board";

const base = (over: Partial<AbilityInfo> = {}): AbilityInfo => ({
  agentName: "Synthetic Alpha",
  patchLabel: "Synthetic 1.0",
  slot: "C",
  abilityName: "Smoke",
  delayMs: 1000,
  durationMs: 4000,
  estimate: true,
  verified: false,
  note: "",
  ...over,
});

describe("ability timing", () => {
  it("is active from its delay and stops exactly at the expiry (half-open)", () => {
    const a = base({ delayMs: 1000, durationMs: 4000 });
    expect(abilityActiveAt(a, 999)).toBe(false);
    expect(abilityActiveAt(a, 1000)).toBe(true);
    expect(abilityActiveAt(a, 4999)).toBe(true);
    expect(abilityActiveAt(a, 5000)).toBe(false);
    expect(expiresAtMs(a)).toBe(5000);
  });

  it("stays active from the delay onward when the duration is unknown", () => {
    const a = base({ delayMs: 250, durationMs: null });
    expect(abilityActiveAt(a, 249)).toBe(false);
    expect(abilityActiveAt(a, 10 ** 9)).toBe(true);
    expect(expiresAtMs(a)).toBeNull();
  });

  it("a zero duration is never active", () => {
    const a = base({ delayMs: 500, durationMs: 0 });
    expect(abilityActiveAt(a, 500)).toBe(false);
  });
});

describe("ability validation", () => {
  it("accepts a complete entry and rejects each bad field with a message", () => {
    expect(checkAbilityInfo(base())).toBeNull();
    expect(checkAbilityInfo(base({ agentName: "  " }))).toMatch(/agent/i);
    expect(checkAbilityInfo(base({ abilityName: "" }))).toMatch(/Name the ability/);
    expect(checkAbilityInfo(base({ slot: "Z" as AbilityInfo["slot"] }))).toMatch(/C, Q, E or X/);
    expect(checkAbilityInfo(base({ delayMs: -1 }))).toMatch(/delay/);
    expect(checkAbilityInfo(base({ delayMs: 600_001 }))).toMatch(/delay/);
    expect(checkAbilityInfo(base({ delayMs: 1.5 }))).toMatch(/whole number/);
    expect(checkAbilityInfo(base({ durationMs: -2 }))).toMatch(/duration/);
    expect(checkAbilityInfo(base({ note: "x".repeat(501) }))).toMatch(/500/);
  });

  it("reads a stored ability and refuses a malformed one", () => {
    expect(parseAbilityInfo(base())).toEqual(base());
    expect(parseAbilityInfo({ agentName: "A" })).toBeNull();
    expect(parseAbilityInfo("nope")).toBeNull();
  });

  it("uses an estimate radius that is inside the board's allowed range", () => {
    expect(ABILITY_DEFAULT_RADIUS).toBeGreaterThan(0);
    expect(ABILITY_DEFAULT_RADIUS).toBeLessThanOrEqual(0.5);
  });
});

describe("ability on the board", () => {
  const area: Area = { id: "a1", label: "Smoke (C)", color: "#7cd992", layer: 0, center: { x: 0.5, y: 0.5 }, radius: 0.06, ability: base() };

  it("saves edited values as one replacement and keeps the placement", () => {
    const doc = { ...emptyBoard(), areas: [area] };
    const next = setAbilityInfo(doc, "a1", base({ durationMs: 7000, estimate: false }));
    if (typeof next === "string") throw new Error(next);
    expect(next.areas[0]?.ability?.durationMs).toBe(7000);
    expect(next.areas[0]?.ability?.estimate).toBe(false);
    expect(next.areas[0]?.center).toEqual({ x: 0.5, y: 0.5 });
  });

  it("refuses invalid values and refuses a plain area", () => {
    const { ability: _ability, ...plainArea } = area;
    const doc = { ...emptyBoard(), areas: [area, { ...plainArea, id: "plain" }] };
    expect(typeof setAbilityInfo(doc, "a1", base({ delayMs: -5 }))).toBe("string");
    expect(typeof setAbilityInfo(doc, "plain", base())).toBe("string");
  });
});
