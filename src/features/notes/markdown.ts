/**
 * A small Markdown subset rendered as React-safe data, never as HTML. Headings, bold, italics,
 * inline code, bullet lists and paragraphs. Every piece of text stays text, so a note that contains
 * markup shows the markup, and no link, image or raw HTML is ever produced.
 */
export type Inline = { kind: "text"; text: string } | { kind: "bold" | "italic" | "code"; text: string };
export type Block =
  | { kind: "heading"; level: 1 | 2 | 3; inlines: Inline[] }
  | { kind: "paragraph"; inlines: Inline[] }
  | { kind: "list"; items: Inline[][] };

/** Splits one line into inline pieces. Only `code`, **bold** and *italic* are recognized. */
export function inlines(line: string): Inline[] {
  const out: Inline[] = [];
  const pattern = /`([^`]+)`|\*\*([^*]+)\*\*|\*([^*]+)\*/g;
  let last = 0;
  let m: RegExpExecArray | null;
  while ((m = pattern.exec(line)) !== null) {
    if (m.index > last) out.push({ kind: "text", text: line.slice(last, m.index) });
    if (m[1] !== undefined) out.push({ kind: "code", text: m[1] });
    else if (m[2] !== undefined) out.push({ kind: "bold", text: m[2] });
    else if (m[3] !== undefined) out.push({ kind: "italic", text: m[3] });
    last = m.index + m[0].length;
  }
  if (last < line.length) out.push({ kind: "text", text: line.slice(last) });
  return out;
}

export function parseMarkdown(source: string): Block[] {
  const blocks: Block[] = [];
  let paragraph: string[] = [];
  let list: Inline[][] | null = null;
  const flush = () => {
    if (paragraph.length) blocks.push({ kind: "paragraph", inlines: inlines(paragraph.join(" ")) });
    paragraph = [];
  };
  const endList = () => {
    if (list) blocks.push({ kind: "list", items: list });
    list = null;
  };
  for (const raw of source.replace(/\r/g, "").split("\n")) {
    const line = raw.trimEnd();
    const heading = /^(#{1,3})\s+(.*)$/.exec(line);
    const bullet = /^\s*[-*]\s+(.*)$/.exec(line);
    if (line.trim() === "") {
      flush();
      endList();
    } else if (heading) {
      flush();
      endList();
      blocks.push({ kind: "heading", level: heading[1]!.length as 1 | 2 | 3, inlines: inlines(heading[2]!) });
    } else if (bullet) {
      flush();
      list = list ?? [];
      list.push(inlines(bullet[1]!));
    } else {
      endList();
      paragraph.push(line.trim());
    }
  }
  flush();
  endList();
  return blocks;
}
