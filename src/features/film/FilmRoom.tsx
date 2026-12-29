import { useCallback, useEffect, useRef, useState } from "react";
import { canonicalWatchUrl, parseYouTubeAddress } from "./youtubeUrl";
import { formatClock, parseClock } from "./clock";
import { VideoPlayer, type PlayerHandle } from "./VideoPlayer";
import { Button } from "../../ui/Button";
import { filmApi, type Marker, type MapSegment, type VideoRow } from "../../services/filmApi";
import { matchApi, type SessionRow } from "../../services/matchApi";
import { rosterApi, type Player } from "../../services/rosterApi";
import { strategyApi } from "../../services/strategyApi";
import { ObservationForm } from "./ObservationForm";
import type { ClipTarget } from "../../shell/clipJump";
import { PageHeader, EmptyState } from "../../ui/blocks";
import { RecordLink } from "../../ui/blocks";
import { Select } from "../../ui/controls";
import { ConfirmDelete, type PendingDelete } from "../../ui/ConfirmDelete";
import { reconciliationApi } from "../../services/observationApi";

const field = { font: "inherit", padding: 6, background: "#20242c", color: "#e8eaed", border: "1px solid #303641", borderRadius: 6 } as const;
const muted = { color: "#a0a7b4", fontSize: 12 } as const;

function errorText(e: unknown): string {
  if (e && typeof e === "object" && "message" in e) return String((e as { message: unknown }).message);
  return "Something went wrong. Nothing was lost.";
}

/**
 * Film Room. The library works offline: videos, maps and markers are saved locally. The player
 * exists only while a video is open here, so leaving the view releases it. Typed timestamps always
 * work when the player does not.
 */
export function FilmRoom({
  target,
  onReturn,
  onOpenStrategy,
  onOpenProfile,
  initialVideoId,
  onSelectVideo,
  onOpenReview,
}: {
  /** A clip the coach opened from an attempt. The matching video is selected and sought to. */
  target?: ClipTarget | null;
  /** Opens the Needs review list. */
  onOpenReview?: () => void;
  /** Returns to the tab the coach came from. */
  onReturn?: (() => void) | undefined;
  /** Opens a strategy from a marker. */
  onOpenStrategy?: ((strategyId: string) => void) | undefined;
  /** Opens a player's profile from a marker. */
  onOpenProfile?: ((playerId: string) => void) | undefined;
  /** The video that was selected when the coach last left, so Back can restore it. */
  initialVideoId?: string | null;
  /** Tells the shell which video is selected, so it survives leaving this screen. */
  onSelectVideo?: ((videoId: string | null) => void) | undefined;
} = {}) {
  const [reviewCount, setReviewCount] = useState<number | null>(null);
  useEffect(() => {
    reconciliationApi.needingReview().then((rows) => setReviewCount(rows.length)).catch(() => setReviewCount(null));
  }, []);
  const [strategyNames, setStrategyNames] = useState<Record<string, string>>({});
  const [playerNames, setPlayerNames] = useState<Record<string, string>>({});
  useEffect(() => {
    void strategyApi.list().then((list) => setStrategyNames(Object.fromEntries(list.map((s) => [s.id, s.name])))).catch(() => undefined);
    void rosterApi.listPlayers().then((list) => setPlayerNames(Object.fromEntries(list.map((p) => [p.id, p.displayName])))).catch(() => undefined);
  }, []);
  const [videos, setVideos] = useState<VideoRow[]>([]);
  const [query, setQuery] = useState("");
  const [selected, setSelected] = useState<VideoRow | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [address, setAddress] = useState("");
  const [newTitle, setNewTitle] = useState("");
  const [addError, setAddError] = useState<string | null>(null);
  const [playerStatus, setPlayerStatus] = useState<"loading" | "responding" | "silent">("loading");

  const loadVideos = useCallback(async () => {
    try {
      setVideos(await filmApi.videos(query || null));
    } catch (e) {
      setError(errorText(e));
    }
  }, [query]);

  useEffect(() => {
    void loadVideos();
  }, [loadVideos]);

  // Restore the video the coach had open before following a link away and back.
  useEffect(() => {
    if (initialVideoId && !selected) {
      const match = videos.find((v) => v.id === initialVideoId);
      if (match) setSelected(match);
    }
    // Only when the library loads; a later change of selection is the coach's own.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [videos]);

  // Report the selection to the shell whenever the coach changes it.
  const reportSelection = useCallback((v: VideoRow | null) => {
    setSelected(v);
    onSelectVideo?.(v ? v.id : null);
  }, [onSelectVideo]);

  // Opening a clip selects its video. The detail view seeks once its player is ready.
  const [seekTo, setSeekTo] = useState<{ videoId: string; atMs: number } | null>(null);
  useEffect(() => {
    if (!target) return;
    setSeekTo({ videoId: target.videoId, atMs: target.atMs });
    filmApi
      .videos(null)
      .then((all) => {
        const v = all.find((row) => row.id === target.videoId);
        if (v) {
          reportSelection(v);
          setPlayerStatus("loading");
        } else {
          setError("That video is no longer in the library.");
        }
        setVideos(all);
      })
      .catch((e) => setError(errorText(e)));
  }, [target]);

  const addVideo = async () => {
    const parsed = parseYouTubeAddress(address);
    if (!parsed) {
      setAddError("That is not a supported YouTube address. Use a youtube.com or youtu.be link.");
      return;
    }
    try {
      const row = await filmApi.addVideo(parsed.videoId, newTitle.trim() || parsed.videoId);
      setAddress("");
      setNewTitle("");
      setAddError(null);
      reportSelection(row);
      setPlayerStatus("loading");
      await loadVideos();
    } catch (e) {
      setAddError(errorText(e));
    }
  };

  return (
    <section aria-label="Film Room" style={{ display: "flex", gap: 16, alignItems: "flex-start", flexWrap: "wrap" }}>
      <div style={{ display: "flex", flexDirection: "column", gap: 8, width: 300 }}>
        <PageHeader
          title="Film Room"
          subtitle="Watch a video, mark moments and link them to players and strategies."
          action={onOpenReview ? <Button onClick={onOpenReview}>{reviewCount === null ? "Needs review" : `Needs review (${reviewCount})`}</Button> : undefined}
        />
        <label style={{ display: "flex", flexDirection: "column", gap: 4 }}>
          <span>Video address</span>
          <input value={address} onChange={(e) => setAddress(e.target.value)} style={field} />
        </label>
        <label style={{ display: "flex", flexDirection: "column", gap: 4 }}>
          <span>Title</span>
          <input value={newTitle} onChange={(e) => setNewTitle(e.target.value)} style={field} />
        </label>
        <Button variant="primary" onClick={addVideo}>Add to library</Button>
        {addError && <p role="alert" style={{ color: "#ff8a80", margin: 0 }}>{addError}</p>}
        <label style={{ display: "flex", flexDirection: "column", gap: 4 }}>
          <span>Search library</span>
          <input value={query} onChange={(e) => setQuery(e.target.value)} style={field} />
        </label>
        {error && <p role="alert" style={{ color: "#ff8a80", margin: 0 }}>{error}</p>}
        {videos.length === 0 && <p style={muted}>No videos yet. Add a link above. Titles and markers work without the network.</p>}
        <ul aria-label="Videos" style={{ listStyle: "none", padding: 0, margin: 0, display: "flex", flexDirection: "column", gap: 4 }}>
          {videos.map((v) => (
            <li key={v.id}>
              <button
                type="button"
                aria-current={selected?.id === v.id ? "true" : undefined}
                onClick={() => {
                  reportSelection(v);
                  setPlayerStatus("loading");
                }}
                style={{ ...field, width: "100%", textAlign: "left", cursor: "pointer", background: selected?.id === v.id ? "#303641" : "#20242c" }}
              >
                {v.title} <span style={muted}>· {v.mapCount} {v.mapCount === 1 ? "map" : "maps"} · {v.markerCount} {v.markerCount === 1 ? "marker" : "markers"}</span>
              </button>
            </li>
          ))}
        </ul>
      </div>
      <div style={{ flex: 1, minWidth: 360, maxWidth: 880 }}>
        {selected ? (
          <VideoDetail
            key={selected.id}
            video={selected}
            initialSeekMs={seekTo && seekTo.videoId === selected.id ? seekTo.atMs : null}
            onReturn={onReturn}
            strategyNames={strategyNames}
            playerNames={playerNames}
            onOpenStrategy={onOpenStrategy}
            onOpenProfile={onOpenProfile}
            onChanged={loadVideos}
            onRemoved={() => {
              reportSelection(null);
              void loadVideos();
            }}
            playerStatus={playerStatus}
            onPlayerStatus={setPlayerStatus}
          />
        ) : (
          <EmptyState title="No video selected" text="Add a video with its link on the left, or pick one from the library. Its maps and markers appear here." />
        )}
      </div>
    </section>
  );
}

function VideoDetail({
  video,
  initialSeekMs,
  onReturn,
  strategyNames,
  playerNames,
  onOpenStrategy,
  onOpenProfile,
  onChanged,
  onRemoved,
  playerStatus,
  onPlayerStatus,
}: {
  video: VideoRow;
  strategyNames: Record<string, string>;
  playerNames: Record<string, string>;
  onOpenStrategy?: ((strategyId: string) => void) | undefined;
  onOpenProfile?: ((playerId: string) => void) | undefined;
  onChanged: () => void;
  onRemoved: () => void;
  playerStatus: "loading" | "responding" | "silent";
  onPlayerStatus: (s: "loading" | "responding" | "silent") => void;
  initialSeekMs: number | null;
  onReturn?: (() => void) | undefined;
}) {
  const player = useRef<PlayerHandle>(null);
  useEffect(() => {
    if (initialSeekMs !== null) player.current?.seek(initialSeekMs);
  }, [initialSeekMs]);
  const [title, setTitle] = useState(video.title);
  const [revision, setRevision] = useState(video.revision);
  const [segments, setSegments] = useState<MapSegment[]>([]);
  const [markers, setMarkers] = useState<Marker[]>([]);
  const [sessions, setSessions] = useState<SessionRow[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [confirmRemove, setConfirmRemove] = useState(false);
  const [players, setPlayers] = useState<Player[]>([]);
  const [observingClip, setObservingClip] = useState<Marker | null>(null);

  useEffect(() => {
    rosterApi.listPlayers().then(setPlayers).catch(() => setPlayers([]));
  }, []);

  // Marker form. `editing` holds the id of a marker being changed; its revision guards the save.
  const [atText, setAtText] = useState("0:00");
  const [note, setNote] = useState("");
  const [tagsText, setTagsText] = useState("");
  const [editing, setEditing] = useState<Marker | null>(null);
  const noteInput = useRef<HTMLInputElement>(null);

  const [mapName, setMapName] = useState("");
  const [mapStart, setMapStart] = useState("0:00");
  const [matchMapId, setMatchMapId] = useState("");

  const refresh = useCallback(async () => {
    try {
      const [s, m, sess] = await Promise.all([filmApi.segments(video.id), filmApi.markers(video.id), matchApi.listSessions()]);
      setSegments(s);
      setMarkers(m);
      setSessions(sess);
    } catch (e) {
      setError(errorText(e));
    }
  }, [video.id]);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  const saveTitle = async () => {
    try {
      const row = await filmApi.renameVideo(video.id, revision, title);
      setRevision(row.revision);
      setNotice("Title saved.");
      onChanged();
    } catch (e) {
      setError(errorText(e));
    }
  };

  const captureTime = () => {
    const now = player.current?.currentMs() ?? null;
    if (now === null) {
      setNotice("The player has not reported a time. Type the time by hand, then save.");
      return;
    }
    player.current?.pause();
    setAtText(formatClock(now));
    setNotice(null);
    noteInput.current?.focus();
  };

  // M captures the time unless the coach is typing in a field.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const tag = (e.target as HTMLElement | null)?.tagName;
      if (e.key.toLowerCase() === "m" && !e.ctrlKey && !e.metaKey && tag !== "INPUT" && tag !== "TEXTAREA") {
        captureTime();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
    // captureTime reads refs only; the listener is registered once per mount.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const saveMarker = async () => {
    const atMs = parseClock(atText);
    if (atMs === null) {
      setError("Type the time as 1:30, 1:02:03 or seconds.");
      return;
    }
    try {
      const tags = tagsText.split(",").map((t) => t.trim()).filter(Boolean);
      const saved = await filmApi.saveMarker({
        id: editing?.id ?? null,
        expectedRevision: editing?.revision ?? null,
        videoId: video.id,
        atMs,
        note,
        tags,
      });
      setEditing(null);
      setNote("");
      setTagsText("");
      setError(null);
      setNotice(`Marker saved at ${formatClock(saved.atMs)}.`);
      await refresh();
      onChanged();
    } catch (e) {
      setError(errorText(e));
    }
  };

  const addSegment = async () => {
    const startMs = parseClock(mapStart);
    if (startMs === null || !mapName.trim()) {
      setError("A map needs a name and a start time.");
      return;
    }
    try {
      await filmApi.addSegment(video.id, mapName.trim(), startMs, matchMapId || null);
      setMapName("");
      setMatchMapId("");
      setError(null);
      await refresh();
      onChanged();
    } catch (e) {
      setError(errorText(e));
    }
  };

  const mapOptions = sessions.flatMap((s) => s.maps.map(([id, no, name]) => ({ id, label: `${s.name}, map ${no}: ${name}` })));
  const canonical = canonicalWatchUrl(video.youtubeId);

  const [confirmDelete, setConfirmDelete] = useState<PendingDelete | null>(null);
  const askDeleteMarker = async (m: Marker) => {
    let linked = 0;
    try {
      linked = await filmApi.markerObservationCount(m.id);
    } catch (e) {
      setError(errorText(e));
      return;
    }
    setConfirmDelete({
      title: "Delete this marker?",
      lines: [
        "The marker and its note and tags go.",
        linked > 0
          ? `${linked} ${linked === 1 ? "observation was" : "observations were"} made from this marker. ${linked === 1 ? "It stays" : "They stay"} on the player, flagged for review, but ${linked === 1 ? "loses" : "lose"} the clip link.`
          : "No observation uses this marker.",
        "This cannot be undone.",
      ],
      blocked: null,
      confirmLabel: "Delete marker",
      run: async () => {
        await filmApi.deleteMarker(m.id);
        await refresh();
      },
    });
  };
  return (
    <div style={{ display: "flex", flexDirection: "column", gap: 12 }}>
      <ConfirmDelete pending={confirmDelete} onClose={() => setConfirmDelete(null)} onError={(m) => setError(m)} />
      {onReturn && (
        <div>
          <Button onClick={onReturn}>Back to the attempt</Button>
        </div>
      )}
      <div style={{ display: "flex", gap: 8, alignItems: "flex-end", flexWrap: "wrap" }}>
        <label style={{ display: "flex", flexDirection: "column", gap: 4, flex: 1 }}>
          <span>Title</span>
          <input value={title} onChange={(e) => setTitle(e.target.value)} style={field} />
        </label>
        <Button onClick={saveTitle}>Save title</Button>
        {!confirmRemove ? (
          <Button onClick={() => setConfirmRemove(true)}>Remove from library</Button>
        ) : (
          <Button
            onClick={async () => {
              try {
                await filmApi.removeVideo(video.id);
                onRemoved();
              } catch (e) {
                setError(errorText(e));
              }
            }}
          >
            Confirm remove (deletes its maps and markers)
          </Button>
        )}
      </div>

      <VideoPlayer ref={player} youtubeId={video.youtubeId} startMs={0} onStatus={onPlayerStatus} />
      <p style={muted}>
        Player: {playerStatus === "responding" ? "ready" : playerStatus === "silent" ? "not responding" : "loading"}. If the
        video does not play, open <code>{canonical}</code> in your browser and use the typed timestamps below.
      </p>

      {error && <p role="alert" style={{ color: "#ff8a80", margin: 0 }}>{error}</p>}
      {notice && <p role="status" style={{ color: "#a0a7b4", margin: 0 }}>{notice}</p>}

      <h2 style={{ fontSize: 14, margin: "8px 0 0" }}>Maps in this video</h2>
      <ul aria-label="Maps" style={{ margin: 0, paddingLeft: 18 }}>
        {segments.map((s) => (
          <li key={s.id}>
            {formatClock(s.startMs)} {s.mapName}
            {s.matchMapId ? <span style={muted}> · linked to a recorded map</span> : null}
          </li>
        ))}
        {segments.length === 0 && <li style={muted}>No maps yet. Add where each map starts.</li>}
      </ul>
      <div style={{ display: "flex", gap: 8, flexWrap: "wrap", alignItems: "flex-end" }}>
        <label style={{ display: "flex", flexDirection: "column", gap: 4 }}>
          <span>Map name</span>
          <input value={mapName} onChange={(e) => setMapName(e.target.value)} style={field} />
        </label>
        <label style={{ display: "flex", flexDirection: "column", gap: 4 }}>
          <span>Starts at</span>
          <input value={mapStart} onChange={(e) => setMapStart(e.target.value)} style={{ ...field, width: 90 }} />
        </label>
        <label style={{ display: "flex", flexDirection: "column", gap: 4 }}>
          <span>Recorded map (optional)</span>
          <Select value={matchMapId} onChange={(e) => setMatchMapId(e.target.value)} style={field}>
            <option value="">Not linked</option>
            {mapOptions.map((o) => (
              <option key={o.id} value={o.id}>{o.label}</option>
            ))}
          </Select>
        </label>
        <Button onClick={addSegment}>Add map</Button>
      </div>

      <h2 style={{ fontSize: 14, margin: "8px 0 0" }}>Markers</h2>
      <p style={muted}>Press M to take the player's time, or type it. Click a time to jump there.</p>
      <ul aria-label="Markers" style={{ listStyle: "none", padding: 0, margin: 0, display: "flex", flexDirection: "column", gap: 4 }}>
        {markers.map((m) => (
          <li key={m.id} style={{ display: "flex", gap: 8, alignItems: "baseline", flexWrap: "wrap" }}>
            <button type="button" onClick={() => player.current?.seek(m.atMs)} style={{ ...field, cursor: "pointer" }}>
              {formatClock(m.atMs)}
            </button>
            <span>{m.note || <span style={muted}>(no note)</span>}</span>
            {m.tags.map((t) => (
              <span key={t} style={{ ...muted, border: "1px solid #303641", borderRadius: 6, padding: "0 6px" }}>{t}</span>
            ))}
            {m.strategyId && (
              <RecordLink
                label={`Strategy: ${strategyNames[m.strategyId] ?? "open"}`}
                onOpen={onOpenStrategy ? () => onOpenStrategy(m.strategyId as string) : undefined}
              />
            )}
            {m.playerId && (
              <RecordLink
                label={`Player: ${playerNames[m.playerId] ?? "open"}`}
                onOpen={onOpenProfile ? () => onOpenProfile(m.playerId as string) : undefined}
              />
            )}
            <button type="button" onClick={() => {
              setEditing(m);
              setAtText(formatClock(m.atMs));
              setNote(m.note);
              setTagsText(m.tags.join(", "));
            }} style={{ ...field, cursor: "pointer" }}>
              Edit
            </button>
            <button type="button" onClick={() => setObservingClip(m)} style={{ ...field, cursor: "pointer" }}>
              Observe
            </button>
            <button type="button" onClick={() => void askDeleteMarker(m)} style={{ ...field, cursor: "pointer" }}>
              Delete
            </button>
          </li>
        ))}
        {markers.length === 0 && <li style={muted}>No markers yet.</li>}
      </ul>
      {observingClip && (
        <ObservationForm
          key={observingClip.id}
          marker={observingClip}
          players={players}
          onSaved={() => setObservingClip(null)}
        />
      )}
      <div style={{ display: "flex", gap: 8, flexWrap: "wrap", alignItems: "flex-end" }}>
        <label style={{ display: "flex", flexDirection: "column", gap: 4 }}>
          <span>Time</span>
          <input value={atText} onChange={(e) => setAtText(e.target.value)} style={{ ...field, width: 100 }} />
        </label>
        <Button onClick={captureTime}>Take time (M)</Button>
        <label style={{ display: "flex", flexDirection: "column", gap: 4, flex: 1, minWidth: 200 }}>
          <span>Note</span>
          <input ref={noteInput} value={note} onChange={(e) => setNote(e.target.value)} style={field} />
        </label>
        <label style={{ display: "flex", flexDirection: "column", gap: 4 }}>
          <span>Tags (comma separated)</span>
          <input value={tagsText} onChange={(e) => setTagsText(e.target.value)} style={field} />
        </label>
        <Button variant="primary" onClick={saveMarker}>{editing ? "Save marker" : "Add marker"}</Button>
        {editing && <Button onClick={() => { setEditing(null); setNote(""); setTagsText(""); }}>Cancel edit</Button>}
      </div>
    </div>
  );
}
