import { describe, expect, it } from "vitest";
import { isClipTarget } from "./clipJump";

describe("clip target", () => {
  it("accepts a video and a finite time", () => {
    expect(isClipTarget({ videoId: "vid_1", atMs: 90_000 })).toBe(true);
  });
  it("refuses a missing video, a text time or a non-finite time", () => {
    expect(isClipTarget({ atMs: 1 })).toBe(false);
    expect(isClipTarget({ videoId: "vid_1", atMs: "90" })).toBe(false);
    expect(isClipTarget({ videoId: "vid_1", atMs: Number.NaN })).toBe(false);
    expect(isClipTarget(null)).toBe(false);
  });
});
