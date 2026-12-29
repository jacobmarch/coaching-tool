import { useState } from "react";
import { Button } from "../../ui/Button";
import { formatClock } from "../film/clock";
import type { Marker } from "../../services/filmApi";
import { observationApi } from "../../services/observationApi";
import { openClip } from "../../shell/clipJump";

/** Clips that observations link to this attempt. Opening one moves to the Film Room at that time. */
export function AttemptClips({ attemptId }: { attemptId: string }) {
  const [clips, setClips] = useState<Marker[] | null>(null);
  const [error, setError] = useState<string | null>(null);

  const load = async () => {
    try {
      setClips(await observationApi.clipsForAttempt(attemptId));
      setError(null);
    } catch (e) {
      setError(e && typeof e === "object" && "message" in e ? String((e as { message: unknown }).message) : "Could not load clips.");
    }
  };

  return (
    <span style={{ display: "inline-flex", gap: 6, flexWrap: "wrap", alignItems: "center", marginLeft: 6 }}>
      <Button onClick={load}>Clips</Button>
      {error && <span role="alert" style={{ color: "#ff8a80" }}>{error}</span>}
      {clips && clips.length === 0 && <span style={{ color: "#a0a7b4" }}>No clips linked yet.</span>}
      {clips?.map((c) => (
        <Button key={c.id} onClick={() => openClip({ videoId: c.videoId, atMs: c.atMs })}>
          Open clip at {formatClock(c.atMs)}{c.note ? `, ${c.note}` : ""}
        </Button>
      ))}
    </span>
  );
}
