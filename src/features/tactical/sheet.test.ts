import { describe, expect, it } from "vitest";
import { boardRect, boardSvg, xmlEscape, type SheetOptions } from "./sheet";
import { emptyBoard, type BoardDoc } from "./board";

const opts = (over: Partial<SheetOptions> = {}): SheetOptions => ({
  title: "Alpha site push",
  instructions: "",
  showTitle: true,
  showInstructions: false,
  playheadMs: null,
  hiddenLayers: [],
  width: 1920,
  height: 1080,
  ...over,
});

const board = (over: Partial<BoardDoc> = {}): BoardDoc => ({
  ...emptyBoard(),
  markers: [{ id: "m1", label: "P1", color: "#67a8ff", layer: 0, position: { x: 0.3, y: 0.4 } }],
  areas: [
    {
      id: "a1",
      label: "Smoke",
      color: "#7cd992",
      layer: 1,
      center: { x: 0.5, y: 0.5 },
      radius: 0.06,
      ability: {
        agentName: "Synthetic Alpha", patchLabel: "Synthetic 1.0", slot: "C", abilityName: "Smoke",
        delayMs: 1000, durationMs: 4000, estimate: true, verified: false, note: "Private-looking note text",
      },
    },
  ],
  ...over,
});

describe("board sheet", () => {
  it("keeps a 16:9 board inside the frame and below the title", () => {
    const r = boardRect(opts());
    expect(r.w / r.h).toBeCloseTo(16 / 9, 5);
    expect(r.x).toBeGreaterThanOrEqual(0);
    expect(r.x + r.w).toBeLessThanOrEqual(1920);
    expect(r.y).toBeGreaterThan(1080 * 0.1);
  });

  it("draws the title, markers, dashed estimated abilities and escapes text", () => {
    const svg = boardSvg(board(), opts({ title: "<b>Bad & title</b>" }));
    expect(svg.startsWith("<svg")).toBe(true);
    expect(svg).toContain("&lt;b&gt;Bad &amp; title&lt;/b&gt;");
    expect(svg).toContain("Smoke (est.)");
    expect(svg).toContain('stroke-dasharray="8 6"');
    expect(svg).toContain(">P1<");
  });

  it("leaves out hidden layers on this sheet only", () => {
    const svg = boardSvg(board(), opts({ hiddenLayers: [1] }));
    expect(svg).not.toContain("Smoke");
    expect(svg).toContain(">P1<");
  });

  it("omits an ability that is not active at the playhead, and keeps it while editing", () => {
    expect(boardSvg(board(), opts({ playheadMs: 0 }))).toContain("Smoke");
    expect(boardSvg(board(), opts({ playheadMs: 500 }))).not.toContain("Smoke");
    expect(boardSvg(board(), opts({ playheadMs: 4999 }))).toContain("Smoke");
    expect(boardSvg(board(), opts({ playheadMs: 5000 }))).not.toContain("Smoke");
  });

  it("never shows ability notes or private text, and falls back on an unsafe colour", () => {
    const b = board();
    const first = b.markers[0];
    if (first) first.color = "red; onload=alert(1)";
    const svg = boardSvg(b, opts());
    expect(svg).not.toContain("Private-looking note text");
    expect(svg).not.toContain("onload");
    expect(svg).toContain('fill="#67a8ff"');
  });

  it("numbers the instruction lines and caps them at six", () => {
    const svg = boardSvg(board(), opts({ showInstructions: true, instructions: "one\ntwo\n\nthree\nfour\nfive\nsix\nseven" }));
    expect(svg).toContain("1. one");
    expect(svg).toContain("6. six");
    expect(svg).not.toContain("7. seven");
  });

  it("escapes attribute-breaking characters", () => {
    expect(xmlEscape(`a"b'c<d>&`)).toBe("a&quot;b&apos;c&lt;d&gt;&amp;");
  });
});

describe("board sheet pictures", () => {
  const bg = { assetSha256: "a".repeat(64), widthPx: 200, heightPx: 100 };
  const lineup = { id: "p1", assetSha256: "b".repeat(64), widthPx: 80, heightPx: 40, position: { x: 0.1, y: 0.2 }, width: 0.25 };
  const images = { background: "data:image/png;base64,BG", pictures: { [lineup.assetSha256]: "data:image/png;base64,LU" } };

  it("uses the map's own aspect ratio so a picture is never stretched", () => {
    const doc = board({ background: bg });
    const r = boardRect(opts(), 2);
    expect(r.w / r.h).toBeCloseTo(2, 5);
    expect(boardSvg(doc, opts())).not.toContain('data-name="map-picture"');
  });

  it("draws the map picture over the board and lineup pictures above it", () => {
    const svg = boardSvg(board({ background: bg, pictures: [lineup] }), opts({ images }));
    const map = svg.indexOf('data-name="map-picture"');
    const lineupAt = svg.indexOf('data-name="lineup-picture"');
    const grid = svg.indexOf('stroke-dasharray="4 6"');
    expect(map).toBeGreaterThan(-1);
    expect(lineupAt).toBeGreaterThan(map);
    expect(grid).toBeGreaterThan(lineupAt);
    expect(svg).toContain('href="data:image/png;base64,LU"');
  });

  it("places a lineup picture by its top-left fraction and width fraction of the board", () => {
    const doc = board({ background: bg, pictures: [lineup] });
    const r = boardRect(opts(), 2);
    const svg = boardSvg(doc, opts({ images }));
    expect(svg).toContain(`x="${(r.x + 0.1 * r.w).toFixed(1)}" y="${(r.y + 0.2 * r.h).toFixed(1)}" width="${(0.25 * r.w).toFixed(1)}" height="${(0.25 * r.w * 0.5).toFixed(1)}"`);
  });

  it("leaves out a picture whose bytes were not supplied, without failing the sheet", () => {
    const svg = boardSvg(board({ background: bg, pictures: [lineup] }), opts());
    expect(svg).not.toContain("lineup-picture");
    expect(svg).toContain("</svg>");
  });
});
