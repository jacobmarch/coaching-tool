import { describe, expect, it } from "vitest";
import { validateDraft, type StrategyDraft } from "./types";

const base: StrategyDraft = { name: "B split", map: "Ascent", side: "attack", objective: "", noteMarkdown: "" };

describe("validateDraft", () => {
  it("accepts a normal draft", () => {
    expect(validateDraft(base)).toEqual({});
  });

  it("requires a non-blank name", () => {
    expect(validateDraft({ ...base, name: "   " })).toHaveProperty("name");
  });

  it("counts characters, not UTF-16 units, for the name limit", () => {
    expect(validateDraft({ ...base, name: "😀".repeat(120) })).toEqual({});
    expect(validateDraft({ ...base, name: "😀".repeat(121) })).toHaveProperty("name");
  });

  it("counts note size in bytes", () => {
    expect(validateDraft({ ...base, noteMarkdown: "é".repeat(100_000) })).toEqual({});
    expect(validateDraft({ ...base, noteMarkdown: "é".repeat(100_001) })).toHaveProperty("noteMarkdown");
  });
});
