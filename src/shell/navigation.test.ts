import { describe, expect, it } from "vitest";
import { popBack, pushBack } from "./navigation";

describe("back navigation", () => {
  it("records the tab a link was followed from", () => {
    expect(pushBack([], "matches")).toEqual(["matches"]);
    expect(pushBack(["matches"], "film_room")).toEqual(["matches", "film_room"]);
  });

  it("ignores a missing origin and does not stack the same tab twice", () => {
    expect(pushBack(["matches"], null)).toEqual(["matches"]);
    expect(pushBack(["matches"], "matches")).toEqual(["matches"]);
  });

  it("returns to the most recent tab and removes it", () => {
    expect(popBack(["matches", "film_room"])).toEqual({ stack: ["matches"], target: "film_room" });
    expect(popBack(["matches"])).toEqual({ stack: [], target: "matches" });
  });

  it("reports nothing to go back to when the stack is empty", () => {
    expect(popBack([])).toEqual({ stack: [], target: null });
  });

  it("keeps only the most recent 20 entries", () => {
    let stack: string[] = [];
    for (let i = 0; i < 25; i++) stack = pushBack(stack, `tab_${i}`);
    expect(stack).toHaveLength(20);
    expect(stack[19]).toBe("tab_24");
  });
});
