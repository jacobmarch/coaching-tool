import { describe, expect, it } from "vitest";
import { newOpId } from "./matchApi";

describe("newOpId", () => {
  it("gives a distinct prefixed id for each submission", () => {
    const ids = new Set(Array.from({ length: 50 }, () => newOpId()));
    expect(ids.size).toBe(50);
    for (const id of ids) expect(id.startsWith("op-")).toBe(true);
  });
});
