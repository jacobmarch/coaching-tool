import { describe, expect, it } from "vitest";
import { canonicalWatchUrl, parseTimeOffset, parseYouTubeAddress } from "./youtubeUrl";

const ID = "dQw4w9WgXcQ";

describe("parseYouTubeAddress", () => {
  it.each([
    `https://www.youtube.com/watch?v=${ID}`,
    `https://youtube.com/watch?v=${ID}&feature=share`,
    `https://m.youtube.com/watch?v=${ID}`,
    `https://youtu.be/${ID}`,
    `https://www.youtube.com/live/${ID}`,
    `https://www.youtube.com/embed/${ID}`,
  ])("accepts %s", (url) => {
    expect(parseYouTubeAddress(url)).toEqual({ videoId: ID, startSeconds: null });
  });

  it("reads start offsets in every supported form", () => {
    expect(parseYouTubeAddress(`https://youtu.be/${ID}?t=90`)?.startSeconds).toBe(90);
    expect(parseYouTubeAddress(`https://youtu.be/${ID}?t=1m30s`)?.startSeconds).toBe(90);
    expect(parseYouTubeAddress(`https://www.youtube.com/watch?v=${ID}&start=1h2m3s`)?.startSeconds).toBe(3723);
  });

  it("rejects spoofed and look-alike hosts", () => {
    expect(parseYouTubeAddress(`https://youtube.com.evil.example/watch?v=${ID}`)).toBeNull();
    expect(parseYouTubeAddress(`https://evilyoutube.com/watch?v=${ID}`)).toBeNull();
    expect(parseYouTubeAddress(`https://youtu.be.evil.example/${ID}`)).toBeNull();
    expect(parseYouTubeAddress(`https://user@youtube.com/watch?v=${ID}`)).toBeNull();
    expect(parseYouTubeAddress(`https://youtube.com:8443/watch?v=${ID}`)).toBeNull();
  });

  it("rejects non-https schemes and unknown paths", () => {
    expect(parseYouTubeAddress(`http://youtu.be/${ID}`)).toBeNull();
    expect(parseYouTubeAddress(`javascript:alert(1)`)).toBeNull();
    expect(parseYouTubeAddress(`https://www.youtube.com/playlist?list=PL123`)).toBeNull();
    expect(parseYouTubeAddress(`https://www.youtube.com/@somechannel`)).toBeNull();
  });

  it("rejects malformed video IDs", () => {
    expect(parseYouTubeAddress("https://youtu.be/short")).toBeNull();
    expect(parseYouTubeAddress("https://youtu.be/has%20space_xx")).toBeNull();
    expect(parseYouTubeAddress("https://youtu.be/way_too_long_for_an_id")).toBeNull();
    expect(parseYouTubeAddress("https://www.youtube.com/watch")).toBeNull();
  });

  it("returns null for text that is not a URL", () => {
    expect(parseYouTubeAddress("not a url")).toBeNull();
    expect(parseYouTubeAddress("")).toBeNull();
  });
});

describe("parseTimeOffset", () => {
  it("returns null for empty or malformed offsets", () => {
    expect(parseTimeOffset(null)).toBeNull();
    expect(parseTimeOffset("")).toBeNull();
    expect(parseTimeOffset("m")).toBeNull();
    expect(parseTimeOffset("1.5s")).toBeNull();
  });
});

describe("canonicalWatchUrl", () => {
  it("rebuilds the address from the ID only", () => {
    expect(canonicalWatchUrl(ID)).toBe(`https://www.youtube.com/watch?v=${ID}`);
    expect(canonicalWatchUrl(ID, 42.9)).toBe(`https://www.youtube.com/watch?v=${ID}&t=42s`);
  });

  it("refuses to build from an invalid ID", () => {
    expect(() => canonicalWatchUrl("../../evil")).toThrow();
  });
});
