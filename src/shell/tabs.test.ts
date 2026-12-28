import { describe, expect, it } from "vitest";
import { initialTabs, reduceTabs } from "./tabs";

describe("reduceTabs", () => {
  it("opens a tab once and makes it active", () => {
    let s = reduceTabs(initialTabs, { type: "open", id: "a" });
    s = reduceTabs(s, { type: "open", id: "b" });
    s = reduceTabs(s, { type: "open", id: "a" });
    expect(s).toEqual({ openIds: ["a", "b"], activeId: "a" });
  });

  it("closing the active tab moves to the tab on its right, else its left", () => {
    const s = { openIds: ["a", "b", "c"], activeId: "b" };
    expect(reduceTabs(s, { type: "close", id: "b" })).toEqual({ openIds: ["a", "c"], activeId: "c" });
    const last = { openIds: ["a", "b"], activeId: "b" };
    expect(reduceTabs(last, { type: "closeActive" })).toEqual({ openIds: ["a"], activeId: "a" });
  });

  it("closing an inactive tab keeps the active one", () => {
    const s = { openIds: ["a", "b"], activeId: "b" };
    expect(reduceTabs(s, { type: "close", id: "a" })).toEqual({ openIds: ["b"], activeId: "b" });
  });

  it("ignores activating a tab that is not open", () => {
    const s = { openIds: ["a"], activeId: "a" };
    expect(reduceTabs(s, { type: "activate", id: "zz" })).toBe(s);
  });

  it("restores a saved session and falls back when the saved active tab is gone", () => {
    expect(reduceTabs(initialTabs, { type: "restore", openIds: ["a", "a", "b"], activeId: "b" }))
      .toEqual({ openIds: ["a", "b"], activeId: "b" });
    expect(reduceTabs(initialTabs, { type: "restore", openIds: ["a"], activeId: "gone" }))
      .toEqual({ openIds: ["a"], activeId: "a" });
  });
});
