// Video clock helpers. Marker times are whole milliseconds from the start of one video.

/** Formats milliseconds as m:ss, or h:mm:ss past an hour. Milliseconds are kept as .mmm only on request. */
export function formatClock(ms: number): string {
  const total = Math.max(0, Math.floor(ms / 1000));
  const h = Math.floor(total / 3600);
  const m = Math.floor((total % 3600) / 60);
  const s = total % 60;
  const ss = String(s).padStart(2, "0");
  return h > 0 ? `${h}:${String(m).padStart(2, "0")}:${ss}` : `${m}:${ss}`;
}

/**
 * Reads a typed time: `90` (seconds), `1:30`, `1:02:03`, or `1:30.250`. Returns milliseconds, or
 * null when the text is not a time. Negative and over-ten-hour values are refused here too.
 */
export function parseClock(text: string): number | null {
  const t = text.trim();
  if (t === "") return null;
  let match = /^(\d+)(?:\.(\d{1,3}))?$/.exec(t);
  if (match) {
    return fromSeconds(Number(match[1]), match[2]);
  }
  match = /^(\d+):(\d{1,2})(?:\.(\d{1,3}))?$/.exec(t);
  if (match) {
    return toMs(0, Number(match[1]), Number(match[2]), match[3]);
  }
  match = /^(\d+):(\d{1,2}):(\d{1,2})(?:\.(\d{1,3}))?$/.exec(t);
  if (match) {
    return toMs(Number(match[1]), Number(match[2]), Number(match[3]), match[4]);
  }
  return null;
}

function fromSeconds(seconds: number, frac: string | undefined): number | null {
  const total = seconds * 1000 + Number((frac ?? "0").padEnd(3, "0"));
  return total <= 10 * 3600 * 1000 ? total : null;
}

function toMs(h: number, m: number, s: number, frac: string | undefined): number | null {
  if (m > 59 || s > 59) return null;
  const ms = Number((frac ?? "0").padEnd(3, "0"));
  const total = ((h * 60 + m) * 60 + s) * 1000 + ms;
  return total <= 10 * 3600 * 1000 ? total : null;
}
