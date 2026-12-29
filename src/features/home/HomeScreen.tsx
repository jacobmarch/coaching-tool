import { useEffect, useState, type CSSProperties } from "react";
import { isWireError, strategyApi } from "../../services/strategyApi";
import type { StrategySummary } from "../../contracts/types";
import { practiceApi, type PlanSummary } from "../../services/practiceApi";
import { matchApi, type SessionRow } from "../../services/matchApi";
import { filmApi, type VideoRow } from "../../services/filmApi";
import { Button } from "../../ui/Button";
import { formatDate } from "../../ui/format";

/** Where a Home step or link goes: a strategy record, or one of the sidebar screens. */
export type HomeTarget = { kind: "strategy"; id: string } | { kind: "screen"; id: string };

/**
 * The coach's workflow in four steps: Plan, Play, Review, Practice. Each step shows its purpose,
 * the most recent item, one next action, and an empty-state guide when nothing exists yet.
 */
export function HomeScreen({
  onOpen,
  onCreateStrategy,
}: {
  onOpen: (target: HomeTarget) => void;
  onCreateStrategy: () => void;
}) {
  const [strategies, setStrategies] = useState<StrategySummary[] | null>(null);
  const [sessions, setSessions] = useState<SessionRow[] | null>(null);
  const [videos, setVideos] = useState<VideoRow[] | null>(null);
  const [plans, setPlans] = useState<PlanSummary[] | null>(null);
  const [dueCount, setDueCount] = useState<number | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    const today = new Date().toISOString().slice(0, 10);
    const fail = (e: unknown) => setError(isWireError(e) ? e.message : "Some home information could not load.");
    strategyApi.list(8).then(setStrategies).catch(fail);
    matchApi
      .listSessions()
      .then((all) => setSessions([...all].sort((a, b) => b.playedOn.localeCompare(a.playedOn))))
      .catch(fail);
    filmApi
      .videos(null)
      .then((all) => setVideos([...all].sort((a, b) => b.updatedAtMs - a.updatedAtMs)))
      .catch(fail);
    practiceApi
      .list()
      .then((all) => setPlans(all.filter((p) => !p.isTemplate)))
      .catch(fail);
    practiceApi
      .suggestions(today)
      .then((s) => setDueCount(s.dueGoals.length))
      .catch(fail);
  }, []);

  const latestStrategy = strategies?.[0];
  const latestSession = sessions?.[0];
  const latestVideo = videos?.[0];
  const latestPlan = plans?.[0];

  const link: CSSProperties = { background: "none", border: 0, color: "#67a8ff", cursor: "pointer", padding: 0, font: "inherit", textAlign: "left" };
  const muted: CSSProperties = { color: "#a0a7b4", fontSize: 13, margin: 0 };

  return (
    <div style={{ padding: 16, display: "grid", gap: 14, maxWidth: 960 }}>
      <div style={{ display: "flex", gap: 8, alignItems: "center" }}>
        <h2 style={{ margin: 0, marginRight: "auto" }}>Home</h2>
        <Button variant="primary" onClick={onCreateStrategy}>New strategy</Button>
      </div>
      <p style={muted}>Each step feeds the next: plan a strategy, play it in a match, review the film, then practise what the review found.</p>
      {error && <p role="alert" style={{ color: "#ff8a80", margin: 0 }}>{error}</p>}

      <Step number={1} title="Plan" purpose="Write the strategies you will run on each map.">
        {strategies === null ? <p style={muted}>Loading…</p> : latestStrategy ? (
          <Latest
            label={`${latestStrategy.name} · ${latestStrategy.map || "No map"} · ${latestStrategy.side}`}
            onOpen={() => onOpen({ kind: "strategy", id: latestStrategy.id })}
            action="Open strategy"
          />
        ) : (
          <Guide text="Start with one strategy for one map." action="New strategy" onAction={onCreateStrategy} />
        )}
        <p style={muted}>
          <button type="button" style={link} onClick={() => onOpen({ kind: "screen", id: "compositions" })}>Compositions</button>
          {" and "}
          <button type="button" style={link} onClick={() => onOpen({ kind: "screen", id: "notes" })}>notes</button>
          {" support the plan."}
        </p>
      </Step>

      <Step number={2} title="Play" purpose="Record each round of a scrim or match as it happens.">
        {sessions === null ? <p style={muted}>Loading…</p> : latestSession ? (
          <Latest
            label={`${latestSession.name} vs ${latestSession.opponent || "unknown"} · ${formatDate(latestSession.playedOn)} · ${latestSession.maps.length} ${latestSession.maps.length === 1 ? "map" : "maps"}`}
            onOpen={() => onOpen({ kind: "screen", id: "matches" })}
            action="Record a round"
          />
        ) : (
          <Guide text="Record your first scrim session, then add its maps." action="Open Matches" onAction={() => onOpen({ kind: "screen", id: "matches" })} />
        )}
      </Step>

      <Step number={3} title="Review" purpose="Watch the film against your notes and mark what to fix.">
        {videos === null ? <p style={muted}>Loading…</p> : latestVideo ? (
          <Latest
            label={`${latestVideo.title} · ${latestVideo.markerCount} ${latestVideo.markerCount === 1 ? "marker" : "markers"}`}
            onOpen={() => onOpen({ kind: "screen", id: "film_room" })}
            action="Review film"
          />
        ) : (
          <Guide text="Add a VOD in the Film Room and mark the moments that matter." action="Open Film Room" onAction={() => onOpen({ kind: "screen", id: "film_room" })} />
        )}
        <p style={muted}>
          <button type="button" style={link} onClick={() => onOpen({ kind: "screen", id: "reconcile" })}>Needs review</button>
          {" lists items to check before they count."}
          {" "}
          <button type="button" style={link} onClick={() => onOpen({ kind: "screen", id: "analytics" })}>Analytics</button>
          {" shows the trends."}
        </p>
      </Step>

      <Step number={4} title="Practice" purpose="Turn what the review found into a plan for the next session.">
        {plans === null || dueCount === null ? <p style={muted}>Loading…</p> : latestPlan ? (
          <Latest
            label={`${latestPlan.title} · ${latestPlan.playedOn ? formatDate(latestPlan.playedOn) : "No date"} · ${latestPlan.status === "completed" ? "Completed" : "Planned"}`}
            onOpen={() => onOpen({ kind: "screen", id: "practice" })}
            action="Plan the next practice"
            note={dueCount > 0 ? `${dueCount} goal${dueCount === 1 ? " is" : "s are"} due.` : undefined}
          />
        ) : (
          <Guide text={dueCount ? `${dueCount} goal${dueCount === 1 ? " is" : "s are"} due. Plan a practice for them.` : "Plan your first practice."} action="Open Practice" onAction={() => onOpen({ kind: "screen", id: "practice" })} />
        )}
      </Step>
    </div>
  );
}

function Step({ number, title, purpose, children }: { number: number; title: string; purpose: string; children: React.ReactNode }) {
  return (
    <section aria-label={title} style={{ border: "1px solid #303641", borderRadius: 8, padding: 14, display: "grid", gap: 8 }}>
      <div style={{ display: "flex", gap: 10, alignItems: "baseline" }}>
        <span style={{ color: "#67a8ff", fontWeight: 600 }}>{number}</span>
        <h3 style={{ margin: 0, fontSize: 16 }}>{title}</h3>
      </div>
      <p style={{ margin: 0, color: "#a0a7b4", fontSize: 13 }}>{purpose}</p>
      {children}
    </section>
  );
}

function Latest({ label, onOpen, action, note }: { label: string; onOpen: () => void; action: string; note?: string | undefined }) {
  return (
    <div style={{ display: "flex", gap: 10, alignItems: "center", flexWrap: "wrap" }}>
      <span style={{ color: "#a0a7b4", fontSize: 12 }}>Latest</span>
      <span style={{ flex: 1, minWidth: 200 }}>{label}</span>
      <Button onClick={onOpen}>{action}</Button>
      {note && <span style={{ color: "#ffd180", fontSize: 13, width: "100%" }}>{note}</span>}
    </div>
  );
}

function Guide({ text, action, onAction }: { text: string; action: string; onAction: () => void }) {
  return (
    <div style={{ display: "flex", gap: 10, alignItems: "center", flexWrap: "wrap" }}>
      <span style={{ flex: 1, minWidth: 200, color: "#a0a7b4" }}>{text}</span>
      <Button onClick={onAction}>{action}</Button>
    </div>
  );
}
