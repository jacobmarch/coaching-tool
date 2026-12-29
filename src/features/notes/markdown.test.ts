import { describe, expect, it } from "vitest";
import { inlines, parseMarkdown } from "./markdown";

describe("safe markdown subset", () => {
  it("never produces HTML: markup in a note stays as text", () => {
    const blocks = parseMarkdown("<script>alert(1)</script> and <img src=x onerror=y>");
    expect(blocks).toEqual([{ kind: "paragraph", inlines: [{ kind: "text", text: "<script>alert(1)</script> and <img src=x onerror=y>" }] }]);
  });

  it("recognizes headings, bold, italics, code and bullet lists", () => {
    const blocks = parseMarkdown("# Plan\n\nHold **B** and *fake* with `jett`.\n\n- first\n- second");
    expect(blocks[0]).toEqual({ kind: "heading", level: 1, inlines: [{ kind: "text", text: "Plan" }] });
    expect(blocks[1]!.kind).toBe("paragraph");
    expect(inlines("a **b** *c* `d`").map((i) => i.kind)).toEqual(["text", "bold", "text", "italic", "text", "code"]);
    expect(blocks[2]).toEqual({ kind: "list", items: [[{ kind: "text", text: "first" }], [{ kind: "text", text: "second" }]] });
  });

  it("does not treat a link-looking string as a link", () => {
    const blocks = parseMarkdown("[click](https://example.test)");
    expect(blocks).toEqual([{ kind: "paragraph", inlines: [{ kind: "text", text: "[click](https://example.test)" }] }]);
  });
});
