import { useEffect, useRef, useState, type FormEvent } from "react";
import { isWireError } from "../../services/strategyApi";
import { matchApi, MISTAKE_TAGS, newOpId, type MapReply, type Outcome, type RoundDetail, type RoundDetailInput, type SessionKind, type SessionRow } from "../../services/matchApi";
import { Button } from "../../ui/Button";
import { ScoreboardPanel } from "./ScoreboardPanel";
import { BacklinksPanel } from "../notes/BacklinksPanel";
import { Field, PageHeader } from "../../ui/blocks";
import { MapAttempts } from "./MapAttempts";
import type { ClipTarget } from "../../shell/clipJump";
import { Dialog } from "../../ui/dialog";
import { ConfirmDelete, type PendingDelete } from "../../ui/ConfirmDelete";
import { Select, DateField } from "../../ui/controls";
import { formatDate } from "../../ui/format";

/** A second record press within this window is ignored. Rounds never end this close together. */
export const RECORD_GUARD_MS = 400;

const msg = (e: unknown, fallback: string) => (isWireError(e) ? e.message : fallback);
const today = () => new Date().toISOString().slice(0, 10);

/**
 * Quick round entry. One click or key press records a round and advances the next round once.
 * Double presses are guarded by a pending flag and by a per-click submission ID.
 */
export function QuickEntry({
  onOpenStrategy,
  onOpenClip,
  initialMapId,
  onSelectMap,
}: {
  onOpenStrategy?: ((strategyId: string) => void) | undefined;
  onOpenClip?: ((target: ClipTarget) => void) | undefined;
  /** The map open when the coach last left this screen, so Back restores it. */
  initialMapId?: string | null;
  /** Tells the shell which map is open. Null when the coach closes it or switches session. */
  onSelectMap?: ((mapId: string | null) => void) | undefined;
} = {}) {
  const [sessions, setSessions] = useState<SessionRow[]>([]);
  const [mapId, setMapId] = useState<string | null>(null);
  /** The round whose notes are open. Null means the latest round. */
  const [noteRound, setNoteRound] = useState<number | null>(null);
  const [reply, setReply] = useState<MapReply | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [pending, setPending] = useState(false);
  const pendingRef = useRef(false);
  const [newSession, setNewSession] = useState({ name: "", opponent: "", kind: "scrim" as SessionKind, playedOn: today() });
  const [newMap, setNewMap] = useState("");
  const [sessionId, setSessionId] = useState<string | null>(null);
  const [creatingSession, setCreatingSession] = useState(false);
  const [editingSession, setEditingSession] = useState(false);
  const [sessionDraft, setSessionDraft] = useState({ name: "", opponent: "", kind: "scrim" as SessionKind, playedOn: today() });
  const [renamingMap, setRenamingMap] = useState(false);
  const [mapDraft, setMapDraft] = useState("");
  const [confirmDelete, setConfirmDelete] = useState<PendingDelete | null>(null);

  const loadSessions = async () => {
    try {
      const list = await matchApi.listSessions();
      setSessions(list);
    } catch (e: unknown) {
      setError(msg(e, "Could not load sessions."));
    }
  };
  useEffect(() => {
    void loadSessions();
    // A replay import saves a session outside this screen, so it asks for a reload.
    const onChanged = () => void loadSessions();
    window.addEventListener("match-sessions-changed", onChanged);
    return () => window.removeEventListener("match-sessions-changed", onChanged);
  }, []);

  // The map id the screen is showing right now. Replies for any other map are dropped,
  // so a save that finishes after the coach switched maps cannot overwrite the new map's score.
  const mapIdRef = useRef<string | null>(null);

  // Resume: opening a map reads its stored state, so a restart shows the same score.
  const loadMap = async (id: string) => {
    try {
      const next = await matchApi.mapState(id);
      if (mapIdRef.current === id) setReply(next);
    } catch (e: unknown) {
      if (mapIdRef.current === id) setError(msg(e, "Could not open the map."));
    }
  };
  const openMap = async (id: string) => {
    mapIdRef.current = id;
    setMapId(id);
    setNoteRound(null);
    setReply((r) => (r && r.state.mapId === id ? r : null));
    setError(null);
    onSelectMap?.(id);
    await loadMap(id);
  };
  const closeMap = () => {
    mapIdRef.current = null;
    setNoteRound(null);
    setMapId(null);
    setReply(null);
    setError(null);
    onSelectMap?.(null);
  };
  // Picking a session shows its maps. If the open map belongs to another session, close it,
  // so the highlighted map always matches the session the coach is looking at.
  const chooseSession = (id: string) => {
    setSessionId(id);
    const ownsOpenMap = mapId !== null && (sessions.find((s) => s.id === id)?.maps.some(([m]) => m === mapId) ?? false);
    if (mapId && !ownsOpenMap) closeMap();
  };
  // On first load (or after a restart) show the session that owns the open map.
  useEffect(() => {
    if (!mapId || sessionId) return;
    const owner = sessions.find((s) => s.maps.some(([m]) => m === mapId));
    if (owner) setSessionId(owner.id);
  }, [sessions, mapId, sessionId]);
  // Restore the map the coach had open before following a link away and back.
  useEffect(() => {
    if (initialMapId) void openMap(initialMapId);
    // openMap reads only stable setters and props, so it is safe to leave out of the dependencies.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [initialMapId]);

  const run = async (forMap: string, fn: () => Promise<MapReply>) => {
    if (pendingRef.current) return; // double press while a submission is in flight
    pendingRef.current = true;
    setPending(true);
    setError(null);
    try {
      const next = await fn();
      if (mapIdRef.current === forMap) setReply(next);
    } catch (e: unknown) {
      setError(msg(e, "That did not save. Nothing changed."));
      if (mapIdRef.current === forMap) void loadMap(forMap); // reload so the screen shows what is stored; keeps the error
    } finally {
      pendingRef.current = false;
      setPending(false);
    }
  };

  const lastRecordAt = useRef<number>(-Infinity);
  const [ignoredCue, setIgnoredCue] = useState(false);
  const cueTimer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  useEffect(() => () => clearTimeout(cueTimer.current), []);

  const record = (outcome: Outcome) => {
    if (!mapId || !reply) return;
    if (Date.now() - lastRecordAt.current < RECORD_GUARD_MS) {
      setIgnoredCue(true);
      clearTimeout(cueTimer.current);
      cueTimer.current = setTimeout(() => setIgnoredCue(false), 700);
      return;
    }
    lastRecordAt.current = Date.now();
    const round = reply.state.nextRound;
    const opId = newOpId();
    void run(mapId, () => matchApi.recordRound(mapId, opId, round, outcome));
  };

  const correct = (roundNo: number, outcome: Outcome) => {
    if (!mapId || !reply) return;
    const rev = reply.revisions.find(([r]) => r === roundNo)?.[1];
    if (rev === undefined) return;
    const opId = newOpId();
    void run(mapId, () => matchApi.correctRound(mapId, opId, roundNo, outcome, rev));
  };

  const undo = () => {
    if (!mapId || !reply || reply.newestSeq === null) return;
    const seq = reply.newestSeq;
    void run(mapId, () => matchApi.undo(mapId, seq));
  };

  // Keyboard: W win, L loss, Ctrl+Z undo. Ignored while typing in a field.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const t = e.target as HTMLElement | null;
      if (t && ["INPUT", "SELECT", "TEXTAREA"].includes(t.tagName)) return;
      if (!mapId) return;
      if (e.key.toLowerCase() === "w" && !e.ctrlKey && !e.metaKey) record("win");
      else if (e.key.toLowerCase() === "l" && !e.ctrlKey && !e.metaKey) record("loss");
      else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "z") {
        e.preventDefault();
        undo();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
    // Reads the latest reply through the closure; re-bound whenever it changes.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [mapId, reply]);

  const createSession = async (e: FormEvent) => {
    e.preventDefault();
    try {
      const id = await matchApi.createSession(newSession);
      setNewSession({ name: "", opponent: "", kind: "scrim", playedOn: today() });
      await loadSessions();
      setSessionId(id);
    } catch (err: unknown) {
      setError(msg(err, "Could not create the session."));
    }
  };

  const addMap = async (e: FormEvent) => {
    e.preventDefault();
    if (!sessionId) return;
    try {
      const id = await matchApi.addMap(sessionId, newMap);
      setNewMap("");
      await loadSessions();
      await openMap(id);
    } catch (err: unknown) {
      setError(msg(err, "Could not add the map."));
    }
  };

  const st = reply?.state;
  const latestRound = st && st.rounds.length ? st.rounds[st.rounds.length - 1] : null;
  const activeEntry = st && noteRound !== null ? st.rounds.find(([n]) => n === noteRound) ?? null : latestRound;
  const activeRound = activeEntry ? activeEntry[0] : null;
  const activeOutcome = activeEntry ? activeEntry[1] : null;
  const noted = new Set((reply?.details ?? []).filter((d) => d.note && d.note.trim() !== "").map((d) => d.roundNo));
  const bigRoundButton = { minHeight: 56, minWidth: 180, fontSize: 18, fontWeight: 600 } as const;
  const session = sessions.find((s) => s.maps.some(([id]) => id === mapId));
  const selectedSession = sessions.find((s) => s.id === sessionId) ?? null;

  const openEditSession = () => {
    if (!selectedSession) return;
    setSessionDraft({ name: selectedSession.name, opponent: selectedSession.opponent, kind: selectedSession.kind, playedOn: selectedSession.playedOn });
    setEditingSession(true);
  };

  const saveSession = async (e: FormEvent) => {
    e.preventDefault();
    if (!selectedSession) return;
    setEditingSession(false);
    try {
      await matchApi.updateSession({ sessionId: selectedSession.id, ...sessionDraft });
      await loadSessions();
    } catch (err: unknown) {
      setError(msg(err, "Could not save the session."));
    }
  };

  const askDeleteSession = async () => {
    if (!selectedSession) return;
    const s = selectedSession;
    try {
      const impact = await matchApi.sessionImpact(s.id);
      setConfirmDelete({
        title: `Delete ${s.name}?`,
        lines: [
          `${impact.maps} ${impact.maps === 1 ? "map" : "maps"}, ${impact.rounds} recorded ${impact.rounds === 1 ? "round" : "rounds"} and their detail will be removed.`,
          `${impact.scoreboardRows} scoreboard ${impact.scoreboardRows === 1 ? "row" : "rows"} will be removed.`,
          `${impact.attempts} strategy ${impact.attempts === 1 ? "attempt" : "attempts"} logged in those rounds will be removed.`,
          `${impact.filmLinks} Film Room ${impact.filmLinks === 1 ? "clip keeps its video but loses" : "clips keep their videos but lose"} the link to these maps.`,
          "This cannot be undone.",
        ],
        blocked: null,
        confirmLabel: "Delete session",
        run: async () => {
          await matchApi.deleteSession(s.id);
          if (mapId && s.maps.some(([m]) => m === mapId)) closeMap();
          setSessionId(null);
          await loadSessions();
        },
      });
    } catch (err: unknown) {
      setError(msg(err, "Could not check this session."));
    }
  };

  const openRenameMap = () => {
    if (!reply) return;
    setMapDraft(reply.state.mapName);
    setRenamingMap(true);
  };

  const saveMapName = async (e: FormEvent) => {
    e.preventDefault();
    if (!mapId) return;
    setRenamingMap(false);
    try {
      await matchApi.updateMap(mapId, mapDraft);
      await loadSessions();
      await loadMap(mapId);
    } catch (err: unknown) {
      setError(msg(err, "Could not rename the map."));
    }
  };

  const askDeleteMap = async () => {
    if (!mapId || !reply) return;
    const id = mapId;
    const label = reply.state.mapName;
    try {
      const impact = await matchApi.mapImpact(id);
      setConfirmDelete({
        title: `Delete map ${label}?`,
        lines: [
          `${impact.rounds} recorded ${impact.rounds === 1 ? "round" : "rounds"} and their detail will be removed.`,
          `${impact.scoreboardRows} scoreboard ${impact.scoreboardRows === 1 ? "row" : "rows"} will be removed.`,
          `${impact.attempts} strategy ${impact.attempts === 1 ? "attempt" : "attempts"} logged in those rounds will be removed.`,
          "Later maps in this session are renumbered. The session stays.",
          "This cannot be undone.",
        ],
        blocked: null,
        confirmLabel: "Delete map",
        run: async () => {
          await matchApi.deleteMap(id);
          closeMap();
          await loadSessions();
        },
      });
    } catch (err: unknown) {
      setError(msg(err, "Could not check this map."));
    }
  };

  return (
    <section aria-label="Quick round entry" style={{ display: "flex", flexDirection: "column", gap: 12, maxWidth: 1400 }}>
      <PageHeader
        title="Matches"
        subtitle="Record each round as it happens. Each map keeps its own score."
        action={<Button variant="primary" onClick={() => setCreatingSession(true)}>New session</Button>}
      />
      {error && <p role="alert" style={{ color: "#ff8a80" }}>{error}</p>}

      <Dialog open={editingSession} title="Edit session" onClose={() => setEditingSession(false)}>
        <form onSubmit={(e) => void saveSession(e)} aria-label="Edit session" style={{ display: "flex", flexDirection: "column", gap: 6 }}>
          <input aria-label="Session name" placeholder="Name" value={sessionDraft.name} onChange={(e) => setSessionDraft({ ...sessionDraft, name: e.target.value })} />
          <input aria-label="Opponent" placeholder="Opponent" value={sessionDraft.opponent} onChange={(e) => setSessionDraft({ ...sessionDraft, opponent: e.target.value })} />
          <Select aria-label="Kind" value={sessionDraft.kind} onChange={(e) => setSessionDraft({ ...sessionDraft, kind: e.target.value as SessionKind })}>
            <option value="scrim">Scrim</option>
            <option value="official">Official</option>
            <option value="ranked">Ranked</option>
            <option value="other">Other</option>
          </Select>
          <DateField aria-label="Date played" value={sessionDraft.playedOn} onChange={(e) => setSessionDraft({ ...sessionDraft, playedOn: e.target.value })} />
          <Button type="submit" variant="primary" disabled={!sessionDraft.name.trim() || !sessionDraft.playedOn}>Save session</Button>
        </form>
      </Dialog>

      <Dialog open={renamingMap} title="Rename map" onClose={() => setRenamingMap(false)}>
        <form onSubmit={(e) => void saveMapName(e)} aria-label="Rename map" style={{ display: "flex", flexDirection: "column", gap: 6 }}>
          <input aria-label="Map name" placeholder="Map name" value={mapDraft} onChange={(e) => setMapDraft(e.target.value)} />
          <Button type="submit" variant="primary" disabled={!mapDraft.trim()}>Save map name</Button>
        </form>
      </Dialog>

      <ConfirmDelete pending={confirmDelete} onClose={() => setConfirmDelete(null)} onError={setError} />

      <Dialog open={creatingSession} title="New session" onClose={() => setCreatingSession(false)}>
        <form onSubmit={(e) => { void createSession(e).then(() => setCreatingSession(false)); }} aria-label="New session" style={{ display: "flex", flexDirection: "column", gap: 6 }}>
          <Field label="Session name">
            <input aria-label="Session name" placeholder="Name" value={newSession.name} onChange={(e) => setNewSession({ ...newSession, name: e.target.value })} />
          </Field>
          <Field label="Opponent">
            <input aria-label="Opponent" placeholder="Opponent" value={newSession.opponent} onChange={(e) => setNewSession({ ...newSession, opponent: e.target.value })} />
          </Field>
          <Field label="Kind">
            <Select aria-label="Kind" value={newSession.kind} onChange={(e) => setNewSession({ ...newSession, kind: e.target.value as SessionKind })}>
              <option value="scrim">Scrim</option>
              <option value="official">Official</option>
              <option value="ranked">Ranked</option>
              <option value="other">Other</option>
            </Select>
          </Field>
          <Field label="Date played">
            <DateField aria-label="Date played" value={newSession.playedOn} onChange={(e) => setNewSession({ ...newSession, playedOn: e.target.value })} />
          </Field>
          <Button type="submit" disabled={!newSession.name.trim()}>Create session</Button>
        </form>
      </Dialog>

      <div style={{ display: "flex", gap: 16, flexWrap: "wrap", alignItems: "flex-start" }}>
        <div style={{ display: "flex", flexDirection: "column", gap: 6, flex: "0 0 300px", maxWidth: "100%" }}>
          <strong>Sessions</strong>
          {sessions.length === 0 && <p style={{ color: "#a0a7b4", margin: 0 }}>No sessions yet. Use New session to add one.</p>}
          <ul aria-label="Sessions" style={{ listStyle: "none", padding: 0, margin: 0, display: "flex", flexDirection: "column", gap: 4 }}>
            {sessions.map((s) => {
              const on = sessionId === s.id;
              return (
                <li key={s.id}>
                  <button
                    type="button"
                    aria-pressed={on}
                    onClick={() => chooseSession(s.id)}
                    style={{
                      width: "100%",
                      textAlign: "left",
                      display: "flex",
                      flexDirection: "column",
                      gap: 2,
                      padding: "8px 10px",
                      borderRadius: 6,
                      border: `1px solid ${on ? "#67a8ff" : "#303641"}`,
                      background: on ? "#20242c" : "transparent",
                      color: "#e8eaed",
                      font: "inherit",
                      cursor: "pointer",
                    }}
                  >
                    <span style={{ fontWeight: 600 }}>{s.name} <span style={{ fontWeight: 400, color: "#a0a7b4" }}>vs {s.opponent || "unknown"}</span></span>
                    <span style={{ fontSize: 12, color: "#a0a7b4" }}>
                      {formatDate(s.playedOn)} · {s.kind} · {s.maps.length} {s.maps.length === 1 ? "map" : "maps"}
                      {s.roundsWon + s.roundsLost > 0 && ` · rounds ${s.roundsWon}–${s.roundsLost}`}
                    </span>
                  </button>
                </li>
              );
            })}
          </ul>
          {selectedSession && (
            <div style={{ display: "flex", gap: 6, flexWrap: "wrap" }}>
              <Button onClick={openEditSession}>Edit session</Button>
              <Button variant="danger" onClick={() => void askDeleteSession()}>Delete session</Button>
            </div>
          )}
          {sessionId && (
            <form onSubmit={addMap} style={{ display: "flex", gap: 6 }}>
              <input aria-label="Map name" placeholder="Map name" value={newMap} onChange={(e) => setNewMap(e.target.value)} />
              <Button type="submit" disabled={!newMap.trim()}>Add map</Button>
            </form>
          )}
          <div aria-label="Maps in this session" style={{ display: "flex", flexDirection: "column", gap: 6 }}>
            {sessionId && sessions.find((s) => s.id === sessionId)?.maps.length === 0 && (
              <span style={{ color: "#a0a7b4" }}>No maps yet. Add one above.</span>
            )}
            {sessions.find((s) => s.id === sessionId)?.maps.map(([id, no, name]) => {
              const open = mapId === id;
              return (
                <Button
                  key={id}
                  aria-pressed={open}
                  onClick={() => void openMap(id)}
                  variant={open ? "primary" : "secondary"}
                  style={{ justifyContent: "flex-start", textAlign: "left" }}
                >
                  {open ? "Open · " : ""}Map {no}: {name}
                </Button>
              );
            })}
          </div>
        </div>

        <div style={{ flex: "1 1 520px", minWidth: 0 }}>
          {!st && <p style={{ color: "#a0a7b4", margin: 0 }}>Pick a map on the left to start tracking. Only one map is open at a time.</p>}
      {st && (
        <div aria-label="Map" style={{ border: "1px solid #303641", borderRadius: 8, padding: 12, display: "flex", flexDirection: "column", gap: 10 }}>
          <div style={{ display: "flex", gap: 12, alignItems: "baseline", flexWrap: "wrap" }}>
            <h2 style={{ fontSize: 16, margin: 0 }}>{session?.name ?? "Session"} · {st.mapName}</h2>
            <Button onClick={closeMap}>Close map</Button>
            <Button onClick={openRenameMap}>Rename map</Button>
            <Button variant="danger" onClick={() => void askDeleteMap()}>Delete map</Button>
            <span aria-live="polite" style={{ fontSize: 28, fontWeight: 600 }}>{st.wins} – {st.losses}</span>
            <span style={{ color: "#a0a7b4" }}>Next round {st.nextRound}</span>
            {st.completed && st.wins === st.losses && st.wins + st.losses > 0 && (
              <span aria-label="Map result" style={{ color: "#f0c674" }}>Draw: counts as neither a win nor a loss</span>
            )}
            {ignoredCue && <span role="status" style={{ color: "#f0c674" }}>Repeat press ignored</span>}
            <label style={{ display: "flex", gap: 4, alignItems: "center" }}>
              <input type="checkbox" checked={st.overtime} onChange={(e) => void matchApi.setOvertime(st.mapId, e.target.checked, st.overtimeRevision).then(() => openMap(st.mapId))} />
              Overtime
            </label>
          </div>
          <div style={{ display: "flex", gap: 10 }}>
            <Button variant="primary" disabled={pending} onClick={() => record("win")} aria-keyshortcuts="W" style={bigRoundButton}>Win round (W)</Button>
            <Button disabled={pending} onClick={() => record("loss")} aria-keyshortcuts="L" style={bigRoundButton}>Lose round (L)</Button>
            <Button disabled={pending || !st.canUndo} onClick={undo} aria-keyshortcuts="Control+Z">Undo last (Ctrl+Z)</Button>
          </div>
          <div aria-label="Rounds" style={{ display: "flex", gap: 4, flexWrap: "wrap" }}>
            {st.rounds.map(([no, outcome]) => {
              const selected = no === activeRound;
              const hasNote = noted.has(no);
              return (
                <button
                  key={no}
                  type="button"
                  aria-pressed={selected}
                  aria-label={`Round ${no}: ${outcome === "win" ? "won" : "lost"}${hasNote ? ", has notes" : ""}`}
                  onClick={() => setNoteRound(no)}
                  title="Click to open this round's notes"
                  style={{
                    minWidth: 56,
                    padding: "6px 8px",
                    borderRadius: 6,
                    border: selected ? "2px solid #67a8ff" : hasNote ? "2px solid #f0c674" : "1px solid #303641",
                    background: outcome === "win" ? "#20324a" : "#3a2326",
                    color: "#e8eaed",
                    cursor: "pointer",
                    fontWeight: selected ? 700 : 400,
                  }}
                >
                  {no}: {outcome === "win" ? "W" : "L"}
                  {hasNote && <span aria-hidden="true" style={{ marginLeft: 4, color: "#f0c674" }}>●</span>}
                </button>
              );
            })}
            {st.rounds.length === 0 && <span style={{ color: "#a0a7b4" }}>No rounds yet. Press W or L after each round.</span>}
          </div>
          {activeRound !== null && activeOutcome !== null && (
            <RoundNotePanel
              key={`note-${st.mapId}`}
              mapId={st.mapId}
              roundNo={activeRound}
              outcome={activeOutcome}
              details={reply.details}
              disabled={pending}
              onFlip={() => correct(activeRound, activeOutcome === "win" ? "loss" : "win")}
              onSaved={() => mapId && void loadMap(mapId)}
            />
          )}
          <BacklinksPanel kind="match_map" id={st.mapId} />
          {st.rounds.length > 0 && <RoundDetailPanel key={`detail-${st.mapId}`} mapId={mapId} details={reply.details} rounds={st.rounds.map(([n]) => n)} onSaved={() => mapId && void loadMap(mapId)} />}
          <MapAttempts mapId={st.mapId} onOpenStrategy={onOpenStrategy} onOpenClip={onOpenClip} />
          {/* Keyed by map so a paste, preview or grid from one map never carries over to the next. */}
          <ScoreboardPanel key={st.mapId} mapId={st.mapId} recorded={[st.wins, st.losses]} completed={st.completed} onChanged={() => void openMap(st.mapId)} />
          <p style={{ margin: 0, fontSize: 12, color: "#a0a7b4" }}>Only the win or loss from our side is needed. Rounds you skip stay unknown and are not counted.</p>
        </div>
      )}
        </div>
      </div>
    </section>
  );
}

/**
 * Notes for the selected round, shown under the round strip. The round is chosen by clicking it in the strip,
 * so there is no dropdown. The result button flips W and L for this round.
 * Saves on blur or Ctrl+Enter, using the round's revision, so a stale note is refused.
 */
function RoundNotePanel({
  mapId,
  roundNo,
  outcome,
  details,
  disabled,
  onFlip,
  onSaved,
}: {
  mapId: string;
  roundNo: number;
  outcome: Outcome;
  details: RoundDetail[];
  disabled: boolean;
  onFlip: () => void;
  onSaved: () => void;
}) {
  const stored = details.find((d) => d.roundNo === roundNo);
  const [text, setText] = useState(stored?.note ?? "");
  const [status, setStatus] = useState<"" | "saving" | "saved" | "error">("");
  const [error, setError] = useState<string | null>(null);

  // Opening another round shows its note. Saves do not reset the box, so typing is never lost.
  useEffect(() => {
    setText(stored?.note ?? "");
    setStatus("");
    setError(null);
    // Keyed on the round and map only; the stored note changes after each save and must not overwrite typing.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [roundNo, mapId]);

  const save = async () => {
    if (!stored) return;
    const next = text.trim() === "" ? null : text;
    if ((stored.note ?? null) === next) return;
    setStatus("saving");
    setError(null);
    try {
      await matchApi.setRoundDetail(mapId, roundNo, stored.revision, { ...toInput(stored), note: next });
      setStatus("saved");
      onSaved();
    } catch (e: unknown) {
      setStatus("error");
      setError(msg(e, "The note did not save. Your text is still here."));
    }
  };

  const flipLabel = outcome === "win" ? "Change to loss" : "Change to win";

  return (
    <div aria-label="Round notes" style={{ display: "flex", flexDirection: "column", gap: 6 }}>
      <div style={{ display: "flex", gap: 10, alignItems: "center", flexWrap: "wrap" }}>
        <strong>Round {roundNo}: {outcome === "win" ? "won" : "lost"}</strong>
        <Button disabled={disabled} onClick={onFlip} aria-label={`${flipLabel} for round ${roundNo}`}>{flipLabel}</Button>
        <span aria-live="polite" style={{ fontSize: 12, color: "#a0a7b4" }}>
          {status === "saving" ? "Saving…" : status === "saved" ? "Saved" : status === "error" ? "Not saved" : ""}
        </span>
      </div>
      <textarea
        aria-label="Note for round"
        rows={2}
        maxLength={2000}
        disabled={!stored}
        placeholder="What happened in this round? Ctrl+Enter or click away to save."
        value={text}
        onChange={(e) => {
          setText(e.target.value);
          setStatus("");
        }}
        onBlur={() => void save()}
        onKeyDown={(e) => {
          if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) e.currentTarget.blur();
        }}
      />
      {error && <p role="alert" style={{ color: "#f0a5a5", margin: 0 }}>{error}</p>}
    </div>
  );
}

/** Optional detail for one round. Collapsed by default so quick entry stays win or loss only.
 * An unrecorded value stays empty. Saving sends the round's revision, so a stale edit is refused. */
function RoundDetailPanel({
  mapId,
  details,
  rounds,
  onSaved,
}: {
  mapId: string | null;
  details: RoundDetail[];
  rounds: number[];
  onSaved: () => void;
}) {
  const [roundNo, setRoundNo] = useState<number | null>(null);
  const current = roundNo ?? rounds[rounds.length - 1] ?? null;
  const stored = details.find((d) => d.roundNo === current);
  const [draft, setDraft] = useState<RoundDetailInput>(toInput(stored));
  const [error, setError] = useState<string | null>(null);

  const select = (n: number) => {
    setRoundNo(n);
    setDraft(toInput(details.find((d) => d.roundNo === n)));
    setError(null);
  };

  const save = async () => {
    if (!mapId || current === null || !stored) return;
    setError(null);
    try {
      await matchApi.setRoundDetail(mapId, current, stored.revision, draft);
      onSaved();
    } catch (e: unknown) {
      setError(msg(e, "That did not save. Nothing changed."));
    }
  };

  const pick = (key: keyof RoundDetailInput, value: string) =>
    setDraft({ ...draft, [key]: value === "" ? null : value });

  const toggleTag = (tag: string) =>
    setDraft({
      ...draft,
      mistakeTags: draft.mistakeTags.includes(tag) ? draft.mistakeTags.filter((t) => t !== tag) : [...draft.mistakeTags, tag],
    });

  const economy = ["eco", "semi_eco", "semi_buy", "full_buy", "unknown"];
  const reasons = ["elimination", "spike_detonated", "spike_defused", "time", "other", "unknown"];

  return (
    <details style={{ fontSize: 13 }}>
      <summary style={{ cursor: "pointer", color: "#a0a7b4" }}>Round detail (optional)</summary>
      <div style={{ display: "flex", flexDirection: "column", gap: 8, marginTop: 8 }}>
        <div style={{ display: "flex", gap: 8, flexWrap: "wrap", alignItems: "center" }}>
          <label>
            Round{" "}
            <Select aria-label="Round for detail" value={current ?? ""} onChange={(e) => select(Number(e.target.value))}>
              {rounds.map((n) => (
                <option key={n} value={n}>{n}</option>
              ))}
            </Select>
          </label>
          <label>
            Side{" "}
            <Select aria-label="Side" value={draft.side ?? ""} onChange={(e) => pick("side", e.target.value)}>
              <option value="">not recorded</option>
              <option value="attack">Attack</option>
              <option value="defense">Defense</option>
            </Select>
          </label>
          <label>
            Reason{" "}
            <Select aria-label="Outcome reason" value={draft.reason ?? ""} onChange={(e) => pick("reason", e.target.value)}>
              <option value="">not recorded</option>
              {reasons.map((r) => (
                <option key={r} value={r}>{r.replace(/_/g, " ")}</option>
              ))}
            </Select>
          </label>
          <label>
            Our economy{" "}
            <Select aria-label="Our economy" value={draft.economyOurs ?? ""} onChange={(e) => pick("economyOurs", e.target.value)}>
              <option value="">not recorded</option>
              {economy.map((r) => (
                <option key={r} value={r}>{r.replace(/_/g, " ")}</option>
              ))}
            </Select>
          </label>
          <label>
            Their economy{" "}
            <Select aria-label="Their economy" value={draft.economyTheirs ?? ""} onChange={(e) => pick("economyTheirs", e.target.value)}>
              <option value="">not recorded</option>
              {economy.map((r) => (
                <option key={r} value={r}>{r.replace(/_/g, " ")}</option>
              ))}
            </Select>
          </label>
          <label>
            Plant{" "}
            <Select aria-label="Plant" value={draft.plant ?? ""} onChange={(e) => pick("plant", e.target.value)}>
              <option value="">not recorded</option>
              <option value="planted">planted</option>
              <option value="not_planted">not planted</option>
              <option value="unknown">unknown</option>
            </Select>
          </label>
          <label>
            Defuse{" "}
            <Select aria-label="Defuse" value={draft.defuse ?? ""} onChange={(e) => pick("defuse", e.target.value)}>
              <option value="">not recorded</option>
              <option value="defused">defused</option>
              <option value="not_defused">not defused</option>
              <option value="unknown">unknown</option>
            </Select>
          </label>
          <label>
            Opening duel{" "}
            <Select aria-label="Opening duel" value={draft.openingDuel ?? ""} onChange={(e) => pick("openingDuel", e.target.value)}>
              <option value="">not recorded</option>
              <option value="ours">ours</option>
              <option value="theirs">theirs</option>
              <option value="none">none</option>
              <option value="unknown">unknown</option>
            </Select>
          </label>
          <label>
            Communication{" "}
            <Select aria-label="Communication" value={draft.communication ?? ""} onChange={(e) => pick("communication", e.target.value)}>
              <option value="">not recorded</option>
              <option value="good">good</option>
              <option value="mixed">mixed</option>
              <option value="poor">poor</option>
              <option value="unknown">unknown</option>
            </Select>
          </label>
          <label>
            Execution{" "}
            <Select aria-label="Execution" value={draft.execution ?? ""} onChange={(e) => pick("execution", e.target.value)}>
              <option value="">not recorded</option>
              <option value="clean">clean</option>
              <option value="mistake">mistake</option>
              <option value="unknown">unknown</option>
            </Select>
          </label>
          <label>
            Our hero{" "}
            <Select aria-label="Our hero" value={draft.heroOurs ?? ""} onChange={(e) => pick("heroOurs", e.target.value)}>
              <option value="">not recorded</option>
              <option value="yes">yes</option>
              <option value="no">no</option>
              <option value="unknown">unknown</option>
            </Select>
          </label>
          <label>
            Their hero{" "}
            <Select aria-label="Their hero" value={draft.heroTheirs ?? ""} onChange={(e) => pick("heroTheirs", e.target.value)}>
              <option value="">not recorded</option>
              <option value="yes">yes</option>
              <option value="no">no</option>
              <option value="unknown">unknown</option>
            </Select>
          </label>
        </div>
        <fieldset style={{ border: "1px solid #303641", borderRadius: 6, padding: 8 }}>
          <legend style={{ color: "#a0a7b4" }}>Mistake tags</legend>
          <div style={{ display: "flex", gap: 10, flexWrap: "wrap" }}>
            {MISTAKE_TAGS.map((t) => (
              <label key={t}>
                <input type="checkbox" checked={draft.mistakeTags.includes(t)} onChange={() => toggleTag(t)} /> {t.replace(/_/g, " ")}
              </label>
            ))}
          </div>
        </fieldset>
        <div>
          <button type="button" onClick={() => void save()} disabled={current === null}>Save detail</button>
        </div>
      </div>
      {error && <p role="alert" style={{ color: "#f0a5a5", margin: "6px 0 0" }}>{error}</p>}
    </details>
  );
}

function toInput(d: RoundDetail | undefined): RoundDetailInput {
  return {
    side: d?.side ?? null,
    reason: d?.reason ?? null,
    economyOurs: d?.economyOurs ?? null,
    economyTheirs: d?.economyTheirs ?? null,
    plant: d?.plant ?? null,
    defuse: d?.defuse ?? null,
    mistakeTags: d?.mistakeTags ?? [],
    note: d?.note ?? null,
    openingDuel: d?.openingDuel ?? null,
    communication: d?.communication ?? null,
    execution: d?.execution ?? null,
    heroOurs: d?.heroOurs ?? null,
    heroTheirs: d?.heroTheirs ?? null,
  };
}
