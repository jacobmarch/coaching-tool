import { useState } from "react";
import { Button } from "../../ui/Button";
import { formatClock } from "../film/clock";
import { filmApi, type Marker } from "../../services/filmApi";
import { observationApi } from "../../services/observationApi";
import { openClip } from "../../shell/clipJump";
import { Select } from "../../ui/controls";

function messageOf(e: unknown, fallback: string): string {
  return e && typeof e === "object" && "message" in e ? String((e as { message: unknown }).message) : fallback;
}

/**
 * Clips linked to this attempt, and a way to link one. Linking records an observation that points at
 * both, so the coach can edit the evidence later. Opening a clip moves to the Film Room at that time,
 * and "Back to the attempt" returns here.
 */
export function AttemptClips({ attemptId, callOrder }: { attemptId: string; callOrder: number }) {
  const [clips, setClips] = useState<Marker[] | null>(null);
  const [all, setAll] = useState<Marker[] | null>(null);
  const [pick, setPick] = useState("");
  const [error, setError] = useState<string | null>(null);

  const load = async () => {
    try {
      setClips(await observationApi.clipsForAttempt(attemptId));
      setError(null);
    } catch (e) {
      setError(messageOf(e, "Could not load clips."));
    }
  };

  const openPicker = async () => {
    try {
      setAll(await filmApi.allMarkers());
      setError(null);
    } catch (e) {
      setError(messageOf(e, "Could not list clips."));
    }
  };

  const link = async () => {
    if (!pick) return;
    try {
      await observationApi.create({
        title: `Evidence for call ${callOrder}`,
        category: "execution",
        detail: "",
        executionStage: null,
        followUp: "",
        playerIds: [],
        tags: [],
        heroOurs: null,
        heroTheirs: null,
        attemptIds: [attemptId],
        markerIds: [pick],
        quality: [],
      });
      setPick("");
      setAll(null);
      await load();
    } catch (e) {
      setError(messageOf(e, "Could not link the clip."));
    }
  };

  return (
    <span style={{ display: "inline-flex", gap: 6, flexWrap: "wrap", alignItems: "center", marginLeft: 6 }}>
      <Button onClick={load}>Clips</Button>
      <Button onClick={openPicker}>Link a clip</Button>
      {all && (
        <>
          <Select aria-label="Clip to link" value={pick} onChange={(e) => setPick(e.target.value)}
            style={{ font: "inherit", padding: 4, background: "#20242c", color: "#e8eaed", border: "1px solid #303641", borderRadius: 6 }}>
            <option value="">Choose a clip</option>
            {all.map((m) => (
              <option key={m.id} value={m.id}>{m.youtubeId} {formatClock(m.atMs)} {m.note}</option>
            ))}
          </Select>
          <Button onClick={link}>Link</Button>
        </>
      )}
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
