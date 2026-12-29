// Filtering for the Ctrl+K palette. Pure so the matching rules are tested without rendering.

export interface PaletteItem {
  id: string;
  title: string;
  detail: string;
}

/** Case-insensitive, whitespace-separated terms. Every term must appear in title or detail. */
export function filterPalette(items: PaletteItem[], query: string, limit = 50): PaletteItem[] {
  const terms = query.trim().toLowerCase().split(/\s+/).filter(Boolean);
  if (terms.length === 0) return items.slice(0, limit);
  return items
    .filter((item) => {
      const hay = `${item.title} ${item.detail}`.toLowerCase();
      return terms.every((t) => hay.includes(t));
    })
    .slice(0, limit);
}

/** Moves the highlighted index with wrap-around, for arrow-key handling. */
export function moveHighlight(current: number, delta: number, count: number): number {
  if (count <= 0) return 0;
  return (((current + delta) % count) + count) % count;
}
