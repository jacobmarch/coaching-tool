import { forwardRef, useCallback, useEffect, useImperativeHandle, useRef, useState } from "react";

/**
 * The official YouTube embed, driven by its postMessage widget API. Only this component owns the
 * iframe, so unmounting it (leaving the Film Room) releases the player. Commands wait until the
 * player has answered, and a player that never answers is reported so the coach can fall back to
 * typed timestamps.
 *
 * Not verified in the packaged Windows app: this container cannot reach youtube.com.
 */
const YOUTUBE_ORIGIN = "https://www.youtube.com";
const SILENT_AFTER_MS = 8_000;

export interface PlayerHandle {
  seek(ms: number): void;
  pause(): void;
  /** Last time the player reported, in ms, or null when it has reported none. */
  currentMs(): number | null;
}

interface Props {
  youtubeId: string;
  startMs: number;
  onStatus: (status: "loading" | "responding" | "silent") => void;
}

export const VideoPlayer = forwardRef<PlayerHandle, Props>(function VideoPlayer(
  { youtubeId, startMs, onStatus },
  ref,
) {
  const frame = useRef<HTMLIFrameElement>(null);
  const ready = useRef(false);
  const pendingSeek = useRef<number | null>(null);
  const lastTime = useRef<number | null>(null);
  const [status, setStatus] = useState<"loading" | "responding" | "silent">("loading");

  const post = useCallback((payload: Record<string, unknown>) => {
    frame.current?.contentWindow?.postMessage(JSON.stringify(payload), YOUTUBE_ORIGIN);
  }, []);

  const seekNow = useCallback(
    (ms: number) => post({ event: "command", func: "seekTo", args: [ms / 1000, true] }),
    [post],
  );

  useImperativeHandle(
    ref,
    () => ({
      seek(ms: number) {
        if (ready.current) seekNow(ms);
        else pendingSeek.current = ms;
      },
      pause() {
        post({ event: "command", func: "pauseVideo", args: [] });
      },
      currentMs: () => lastTime.current,
    }),
    [post, seekNow],
  );

  useEffect(() => {
    const onMessage = (e: MessageEvent) => {
      if (e.origin !== YOUTUBE_ORIGIN || e.source !== frame.current?.contentWindow) return;
      let data: unknown = e.data;
      if (typeof data === "string") {
        try {
          data = JSON.parse(data);
        } catch {
          return;
        }
      }
      if (!data || typeof data !== "object") return;
      const info = (data as { info?: { currentTime?: unknown } }).info;
      if (typeof info?.currentTime === "number" && Number.isFinite(info.currentTime)) {
        lastTime.current = info.currentTime * 1000;
      }
      if (!ready.current) {
        ready.current = true;
        setStatus("responding");
        onStatus("responding");
        if (pendingSeek.current !== null) {
          seekNow(pendingSeek.current);
          pendingSeek.current = null;
        }
      }
    };
    window.addEventListener("message", onMessage);
    const timer = window.setTimeout(() => {
      if (!ready.current) {
        setStatus("silent");
        onStatus("silent");
      }
    }, SILENT_AFTER_MS);
    return () => {
      window.removeEventListener("message", onMessage);
      window.clearTimeout(timer);
    };
  }, [onStatus, seekNow]);

  const src =
    `https://www.youtube.com/embed/${youtubeId}?enablejsapi=1&playsinline=1&start=${Math.floor(startMs / 1000)}`;

  return (
    <div>
      <iframe
        ref={frame}
        title="Film Room video"
        src={src}
        onLoad={() => post({ event: "listening", id: "film-room", channel: "widget" })}
        referrerPolicy="strict-origin-when-cross-origin"
        allow="accelerometer; clipboard-write; encrypted-media; gyroscope; picture-in-picture"
        style={{ border: 0, display: "block", width: "100%", maxWidth: 560, aspectRatio: "16 / 9", height: "auto" }}
      />
      {status === "loading" && <p style={{ color: "#a0a7b4", fontSize: 12 }}>Loading player…</p>}
      {status === "silent" && (
        <p role="alert" style={{ color: "#ffb74d", fontSize: 12 }}>
          The player has not responded. It may be offline, or the owner may have blocked embedding. Your
          notes are kept. Open the video in your browser and type timestamps by hand.
        </p>
      )}
    </div>
  );
});
