// Moves the coach from an attempt to a clip in the Film Room, and back. The shell listens for the
// event, remembers the tab it came from, and the Film Room seeks once its player responds.

export const OPEN_CLIP_EVENT = "coach:open-clip";

export interface ClipTarget {
  videoId: string;
  atMs: number;
}

export function openClip(target: ClipTarget): void {
  window.dispatchEvent(new CustomEvent<ClipTarget>(OPEN_CLIP_EVENT, { detail: target }));
}

export function isClipTarget(value: unknown): value is ClipTarget {
  if (!value || typeof value !== "object") return false;
  const v = value as Partial<ClipTarget>;
  return typeof v.videoId === "string" && typeof v.atMs === "number" && Number.isFinite(v.atMs);
}
