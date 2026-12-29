import { describe, expect, it } from "vitest";
import { reduceSave, saveLabel, type SaveStatus } from "./saveState";

const start: SaveStatus = { kind: "saved", revision: 3 };

describe("reduceSave", () => {
  it("marks an edit as unsaved without changing the revision", () => {
    expect(reduceSave(start, { type: "edited" })).toEqual({ kind: "unsaved", revision: 3 });
  });

  it("moves through saving to saved with the committed revision", () => {
    const edited = reduceSave(start, { type: "edited" });
    const saving = reduceSave(edited, { type: "saveStarted" });
    expect(saving.kind).toBe("saving");
    expect(reduceSave(saving, { type: "saveSucceeded", revision: 4 })).toEqual({ kind: "saved", revision: 4 });
  });

  it("never reports saved after a failure", () => {
    const failed = reduceSave(start, { type: "saveFailed", message: "busy", retryable: true });
    expect(failed.kind).toBe("failed");
    expect(saveLabel(failed)).toBe("Not saved");
  });

  it("keeps the last good revision on failure so retry targets the right base", () => {
    const failed = reduceSave(start, { type: "saveFailed", message: "x", retryable: false });
    expect(failed).toMatchObject({ revision: 3 });
  });

  it("treats a load as a clean saved state", () => {
    expect(reduceSave({ kind: "failed", revision: 1, message: "", retryable: false }, { type: "loaded", revision: 7 }))
      .toEqual({ kind: "saved", revision: 7 });
  });
});
