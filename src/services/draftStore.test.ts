import { beforeEach, describe, expect, it } from "vitest";
import { classifyDraft, clearDraft, parseStoredDraft, readDraft, strategyDraftKey, writeDraft } from "./draftStore";
import type { StrategyDraft } from "../contracts/types";

const draft: StrategyDraft = { name: "Synthetic", map: "Ascent", side: "attack", objective: "Obj", noteMarkdown: "Unsaved text" };

describe("draft classification", () => {
  it("offers recovery only for a draft from the current revision", () => {
    const stored = { baseRevision: 4, savedAtMs: 1, draft };
    expect(classifyDraft(stored, 4).kind).toBe("recoverable");
  });

  it("never applies a draft over a newer saved revision", () => {
    const stored = { baseRevision: 3, savedAtMs: 1, draft };
    const result = classifyDraft(stored, 5);
    expect(result.kind).toBe("newerRevisionExists");
  });

  it("refuses a draft from a revision the database does not have", () => {
    expect(classifyDraft({ baseRevision: 9, savedAtMs: 1, draft }, 4).kind).toBe("none");
    expect(classifyDraft(null, 4).kind).toBe("none");
  });
});

describe("stored draft parsing", () => {
  it("rejects malformed records instead of trusting them", () => {
    expect(parseStoredDraft("not json")).toBeNull();
    expect(parseStoredDraft(JSON.stringify({ baseRevision: 1.5, savedAtMs: 1, draft }))).toBeNull();
    expect(parseStoredDraft(JSON.stringify({ baseRevision: 1, savedAtMs: 1, draft: { ...draft, side: "left" } }))).toBeNull();
    expect(parseStoredDraft(null)).toBeNull();
  });

  it("round-trips a valid draft through local storage", () => {
    window.localStorage.clear();
    expect(writeDraft("str-1", { baseRevision: 2, savedAtMs: 5, draft })).toBe(true);
    expect(readDraft("str-1")?.draft.noteMarkdown).toBe("Unsaved text");
    clearDraft("str-1");
    expect(window.localStorage.getItem(strategyDraftKey("str-1"))).toBeNull();
  });
});

beforeEach(() => window.localStorage.clear());
