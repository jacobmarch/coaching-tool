import { describe, expect, it } from "vitest";
import {
  activityProblem,
  attendanceRows,
  formatMinutes,
  moveItem,
  toActivityInputs,
  totalMinutes,
} from "./practice";
import type { ActivityRow } from "../../services/practiceApi";

function row(overrides: Partial<ActivityRow> = {}): ActivityRow {
  return {
    id: "pac-1",
    position: 1,
    title: "Aim",
    durationMin: 20,
    kind: "drill",
    strategyId: null,
    markerId: null,
    note: "",
    done: false,
    playerIds: [],
    ...overrides,
  };
}

describe("moveItem", () => {
  it("moves an item up and down", () => {
    expect(moveItem(["a", "b", "c"], 1, -1)).toEqual(["b", "a", "c"]);
    expect(moveItem(["a", "b", "c"], 1, 1)).toEqual(["a", "c", "b"]);
  });

  it("leaves the list alone at either end or for a bad index", () => {
    expect(moveItem(["a", "b"], 0, -1)).toEqual(["a", "b"]);
    expect(moveItem(["a", "b"], 1, 1)).toEqual(["a", "b"]);
    expect(moveItem(["a", "b"], 5, 1)).toEqual(["a", "b"]);
  });

  it("does not change the original array", () => {
    const original = ["a", "b"];
    moveItem(original, 0, 1);
    expect(original).toEqual(["a", "b"]);
  });
});

describe("minutes", () => {
  it("sums durations and formats hours", () => {
    expect(totalMinutes([{ durationMin: 20 }, { durationMin: 45 }])).toBe(65);
    expect(formatMinutes(65)).toBe("1 h 05 min");
    expect(formatMinutes(20)).toBe("20 min");
    expect(formatMinutes(0)).toBe("0 min");
  });
});

describe("activity input", () => {
  it("trims titles and removes duplicate players", () => {
    const [input] = toActivityInputs([row({ title: "  Aim  ", playerIds: ["p1", "p1", "p2"] })]);
    expect(input?.title).toBe("Aim");
    expect(input?.playerIds).toEqual(["p1", "p2"]);
  });

  it("explains why an activity cannot be saved", () => {
    expect(activityProblem(row({ title: "   " }))).toMatch(/title/);
    expect(activityProblem(row({ durationMin: 2000 }))).toMatch(/0 to 1440/);
    expect(activityProblem(row({ durationMin: 1.5 }))).toMatch(/whole number/);
    expect(activityProblem(row())).toBeNull();
  });
});

describe("attendance", () => {
  it("keeps only players with a status", () => {
    expect(attendanceRows({ p1: "present", p2: "", p3: "late" })).toEqual([
      { playerId: "p1", status: "present" },
      { playerId: "p3", status: "late" },
    ]);
  });
});
