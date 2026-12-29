// The board as a standalone SVG sheet, for presentation, the PNG export and the export preview.
// Pure: it builds a string from the document, so the same markup can be tested without a browser.
// Private notes are never an input here, so they cannot appear on a sheet.

import { abilityActiveAt } from "./abilities";
import { mapAspect, type BoardDoc } from "./board";

export interface SheetOptions {
  title: string;
  /** Shown under the title when `showInstructions` is set. Plain text, one step per line. */
  instructions: string;
  showTitle: boolean;
  showInstructions: boolean;
  /** Milliseconds on the timeline. Null or 0 shows the board as it is being edited. */
  playheadMs: number | null;
  /** Layers to leave out of this sheet only. The board itself is not changed. */
  hiddenLayers: number[];
  width: number;
  height: number;
  /** Picture bytes as data URLs, keyed by SHA-256. Missing entries are left out of the sheet. */
  images?: SheetImages;
}

/** Map and lineup pictures for a sheet, as `data:image/png;base64,...` URLs. */
export interface SheetImages {
  background?: string;
  pictures: Record<string, string>;
}

const SAFE_COLOR = /^#[0-9a-fA-F]{6}$/;

/** Escapes text for element content and attribute values. */
export function xmlEscape(raw: string): string {
  return raw
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;")
    .replace(/'/g, "&apos;");
}

function color(raw: string, fallback: string): string {
  return SAFE_COLOR.test(raw) ? raw : fallback;
}

/**
 * The board rectangle inside the sheet, below the title band and above the instructions. It keeps the
 * map's aspect ratio (16:9 when there is no map picture), so a picture is never stretched.
 */
export function boardRect(opts: Pick<SheetOptions, "width" | "height" | "showTitle" | "showInstructions">, aspect = 16 / 9) {
  const top = opts.showTitle ? opts.height * 0.12 : opts.height * 0.04;
  const bottom = opts.showInstructions ? opts.height * 0.16 : opts.height * 0.04;
  const availH = opts.height - top - bottom;
  const availW = opts.width * 0.96;
  let w = availW;
  let h = w / aspect;
  if (h > availH) {
    h = availH;
    w = h * aspect;
  }
  return { x: (opts.width - w) / 2, y: top + (availH - h) / 2, w, h };
}

/** A complete SVG document string for the board. */
export function boardSvg(doc: BoardDoc, opts: SheetOptions): string {
  const hidden = new Set([...doc.hiddenLayers, ...opts.hiddenLayers]);
  const r = boardRect(opts, mapAspect(doc));
  const out: string[] = [];
  const at = (p: { x: number; y: number }) => ({ x: r.x + p.x * r.w, y: r.y + p.y * r.h });
  const playhead = opts.playheadMs ?? 0;
  const label = (x: number, y: number, size: number, text: string, anchor = "middle", weight = "normal") =>
    `<text x="${x.toFixed(1)}" y="${y.toFixed(1)}" font-family="Segoe UI, Arial, sans-serif" font-size="${size}" font-weight="${weight}" fill="#e8eaed" text-anchor="${anchor}">${xmlEscape(text)}</text>`;

  out.push(`<svg xmlns="http://www.w3.org/2000/svg" width="${opts.width}" height="${opts.height}" viewBox="0 0 ${opts.width} ${opts.height}">`);
  out.push('<defs><marker id="arrowhead" markerWidth="8" markerHeight="8" refX="7" refY="4" orient="auto"><path d="M0,0 L8,4 L0,8 z" fill="#e8eaed"/></marker></defs>');
  out.push(`<rect x="0" y="0" width="${opts.width}" height="${opts.height}" fill="#101216"/>`);
  if (opts.showTitle && opts.title.trim()) {
    out.push(label(opts.width * 0.04, opts.height * 0.07, Math.round(opts.height * 0.045), opts.title.trim(), "start", "600"));
  }
  out.push(`<rect x="${r.x.toFixed(1)}" y="${r.y.toFixed(1)}" width="${r.w.toFixed(1)}" height="${r.h.toFixed(1)}" fill="#20242c" stroke="#303641" stroke-width="2"/>`);
  // Map picture, then lineup pictures, then the grid and entities on top, as on the board.
  if (opts.images?.background && doc.background) {
    out.push(sheetImage(opts.images.background, r.x, r.y, r.w, r.h, "map-picture"));
  }
  for (const pic of doc.pictures) {
    const href = opts.images?.pictures[pic.assetSha256];
    if (!href) continue;
    const w = pic.width * r.w;
    out.push(sheetImage(href, r.x + pic.position.x * r.w, r.y + pic.position.y * r.h, w, w * (pic.heightPx / pic.widthPx), "lineup-picture"));
  }
  for (let i = 1; i < 4; i++) {
    const t = i / 4;
    out.push(`<line x1="${(r.x + t * r.w).toFixed(1)}" y1="${r.y.toFixed(1)}" x2="${(r.x + t * r.w).toFixed(1)}" y2="${(r.y + r.h).toFixed(1)}" stroke="#303641" stroke-dasharray="4 6"/>`);
    out.push(`<line x1="${r.x.toFixed(1)}" y1="${(r.y + t * r.h).toFixed(1)}" x2="${(r.x + r.w).toFixed(1)}" y2="${(r.y + t * r.h).toFixed(1)}" stroke="#303641" stroke-dasharray="4 6"/>`);
  }

  const entities: { layer: number; svg: string }[] = [];
  for (const l of doc.lines) {
    if (hidden.has(l.layer)) continue;
    const a = at(l.from);
    const b = at(l.to);
    const marker = l.arrow ? ' marker-end="url(#arrowhead)"' : "";
    entities.push({
      layer: l.layer,
      svg: `<line x1="${a.x.toFixed(1)}" y1="${a.y.toFixed(1)}" x2="${b.x.toFixed(1)}" y2="${b.y.toFixed(1)}" stroke="${color(l.color, "#e8eaed")}" stroke-width="${Math.max(2, r.w / 480).toFixed(1)}"${marker}/>`,
    });
  }
  for (const a of doc.areas) {
    if (hidden.has(a.layer)) continue;
    if (a.ability && playhead > 0 && !abilityActiveAt(a.ability, playhead)) continue;
    const c = at(a.center);
    const estimated = a.ability?.estimate === true;
    const fill = color(a.color, "#ffb74d");
    const text = estimated ? `${a.label} (est.)` : a.label;
    entities.push({
      layer: a.layer,
      svg:
        `<circle cx="${c.x.toFixed(1)}" cy="${c.y.toFixed(1)}" r="${(a.radius * r.w).toFixed(1)}" fill="${fill}" fill-opacity="0.22" stroke="${fill}" stroke-width="2"${estimated ? ' stroke-dasharray="8 6"' : ""}/>` +
        label(c.x, c.y + 4, Math.round(r.h * 0.035), text),
    });
  }
  for (const m of doc.markers) {
    if (hidden.has(m.layer)) continue;
    const p = at(m.position);
    const rad = Math.max(6, r.w * 0.012);
    entities.push({
      layer: m.layer,
      svg:
        `<circle cx="${p.x.toFixed(1)}" cy="${p.y.toFixed(1)}" r="${rad.toFixed(1)}" fill="${color(m.color, "#67a8ff")}" stroke="#0b0d10" stroke-width="2"/>` +
        label(p.x + rad + 4, p.y + 4, Math.round(r.h * 0.04), m.label, "start", "600"),
    });
  }
  entities.sort((x, y) => x.layer - y.layer);
  out.push(...entities.map((e) => e.svg));

  if (opts.showInstructions && opts.instructions.trim()) {
    const lines = opts.instructions.split("\n").map((s) => s.trim()).filter(Boolean).slice(0, 6);
    const size = Math.round(opts.height * 0.028);
    lines.forEach((line, i) => {
      out.push(label(opts.width * 0.04, r.y + r.h + opts.height * 0.05 + i * size * 1.35, size, `${i + 1}. ${line}`, "start"));
    });
  }
  out.push("</svg>");
  return out.join("\n");
}

function sheetImage(href: string, x: number, y: number, w: number, h: number, name: string): string {
  return `<image data-name="${name}" href="${xmlEscape(href)}" x="${x.toFixed(1)}" y="${y.toFixed(1)}" width="${w.toFixed(1)}" height="${h.toFixed(1)}" preserveAspectRatio="none"/>`;
}

/** A data URL for showing the sheet in an image element. It runs no script. */
export function svgDataUrl(svg: string): string {
  return `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`;
}
