// Parses pasted YouTube addresses into a validated video ID and optional start offset.
// Only exact trusted hosts and paths are accepted. The canonical address is rebuilt from the ID,
// so nothing from the pasted text is passed through.

export interface ParsedVideo {
  videoId: string;
  /** Start offset in whole seconds, if the address carried one. */
  startSeconds: number | null;
}

const ID_PATTERN = /^[A-Za-z0-9_-]{11}$/;
const TRUSTED_WATCH_HOSTS = new Set(["youtube.com", "www.youtube.com", "m.youtube.com"]);
const TRUSTED_SHORT_HOST = "youtu.be";

/** Parses `90`, `90s`, `1m30s`, `1h2m3s`. Returns null for anything else. */
export function parseTimeOffset(raw: string | null): number | null {
  if (raw === null || raw === "") return null;
  if (/^\d+$/.test(raw)) return Number(raw);
  const m = /^(?:(\d+)h)?(?:(\d+)m)?(?:(\d+)s)?$/.exec(raw);
  if (!m || (m[1] === undefined && m[2] === undefined && m[3] === undefined)) return null;
  return Number(m[1] ?? 0) * 3600 + Number(m[2] ?? 0) * 60 + Number(m[3] ?? 0);
}

export function parseYouTubeAddress(input: string): ParsedVideo | null {
  let url: URL;
  try {
    url = new URL(input.trim());
  } catch {
    return null;
  }
  if (url.protocol !== "https:") return null;
  if (url.username || url.password || url.port) return null;

  const host = url.hostname.toLowerCase();
  const segments = url.pathname.split("/").filter(Boolean);
  let videoId: string | null = null;

  if (host === TRUSTED_SHORT_HOST) {
    videoId = segments.length === 1 ? (segments[0] ?? null) : null;
  } else if (TRUSTED_WATCH_HOSTS.has(host)) {
    if (segments.length === 1 && segments[0] === "watch") {
      videoId = url.searchParams.get("v");
    } else if (segments.length === 2 && ["live", "embed"].includes(segments[0] ?? "")) {
      videoId = segments[1] ?? null;
    }
  }

  if (videoId === null || !ID_PATTERN.test(videoId)) return null;

  const start = parseTimeOffset(url.searchParams.get("t") ?? url.searchParams.get("start"));
  return { videoId, startSeconds: start };
}

/** Canonical, parameter-free watch address rebuilt from a validated ID. */
export function canonicalWatchUrl(videoId: string, startSeconds?: number | null): string {
  if (!ID_PATTERN.test(videoId)) throw new Error("invalid YouTube video id");
  const base = `https://www.youtube.com/watch?v=${videoId}`;
  return startSeconds && startSeconds > 0 ? `${base}&t=${Math.floor(startSeconds)}s` : base;
}
