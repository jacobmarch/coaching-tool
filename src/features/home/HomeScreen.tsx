import { useEffect, useState } from "react";
import { isWireError, strategyApi } from "../../services/strategyApi";
import type { StrategySummary } from "../../contracts/types";
import { practiceApi, type PlanSummary, type DueGoal } from "../../services/practiceApi";
import { Button } from "../../ui/Button";
import { formatDate } from "../../ui/format";

export type HomeTarget =
  | { kind: "strategy"; id: string }
  | { kind: "practice" }
  | { kind: "profiles" };

export function HomeScreen({
  onOpen,
  onCreateStrategy,
}: {
  onOpen: (target: HomeTarget) => void;
  onCreateStrategy: () => void;
}) {
  const [strategies, setStrategies] = useState<StrategySummary[] | null>(null);
  const [practices, setPractices] = useState<PlanSummary[] | null>(null);
  const [dueGoals, setDueGoals] = useState<DueGoal[] | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    const today = new Date().toISOString().slice(0, 10);
    const fail = (e: unknown) => setError(isWireError(e) ? e.message : "Some home information could not load.");
    strategyApi.list(8).then(setStrategies).catch(fail);
    practiceApi
      .list()
      .then((all) => setPractices(all.filter((p) => !p.isTemplate).slice(0, 5)))
      .catch(fail);
    practiceApi
      .suggestions(today)
      .then((s) => setDueGoals(s.dueGoals))
      .catch(fail);
  }, []);

  return (
    <div style={{ padding: 16, display: "grid", gap: 18, maxWidth: 960 }}>
      <div style={{ display: "flex", gap: 8, alignItems: "center" }}>
        <h2 style={{ margin: 0, marginRight: "auto" }}>Home</h2>
        <Button variant="primary" onClick={onCreateStrategy}>New strategy</Button>
      </div>
      {error && <p role="alert" style={{ color: "#ff8a80", margin: 0 }}>{error}</p>}

      <section style={{ display: "grid", gap: 6 }}>
        <h3 style={{ margin: 0, fontSize: 15 }}>Recent strategies</h3>
        {strategies === null && <p style={{ color: "#a0a7b4", margin: 0 }}>Loading…</p>}
        {strategies?.length === 0 && <p style={{ color: "#a0a7b4", margin: 0 }}>No strategies yet.</p>}
        <ul style={{ listStyle: "none", padding: 0, margin: 0, display: "grid", gap: 4 }}>
          {strategies?.map((s) => (
            <li key={s.id}>
              <button type="button" onClick={() => onOpen({ kind: "strategy", id: s.id })} style={{ background: "none", border: 0, color: "inherit", cursor: "pointer", padding: "4px 0", textAlign: "left" }}>
                {s.name} <span style={{ color: "#a0a7b4" }}>· {s.map || "No map"} · {s.side}</span>
              </button>
            </li>
          ))}
        </ul>
      </section>

      <section style={{ display: "grid", gap: 6 }}>
        <h3 style={{ margin: 0, fontSize: 15 }}>Recent practices</h3>
        {practices?.length === 0 && <p style={{ color: "#a0a7b4", margin: 0 }}>No practices yet.</p>}
        <ul style={{ listStyle: "none", padding: 0, margin: 0, display: "grid", gap: 4 }}>
          {practices?.map((p) => (
            <li key={p.id}>
              <button type="button" onClick={() => onOpen({ kind: "practice" })} style={{ background: "none", border: 0, color: "inherit", cursor: "pointer", padding: "4px 0", textAlign: "left" }}>
                {p.title} <span style={{ color: "#a0a7b4" }}>· {p.playedOn ? formatDate(p.playedOn) : "No date"} · {p.status === "completed" ? "Completed" : "Planned"}</span>
              </button>
            </li>
          ))}
        </ul>
      </section>

      <section style={{ display: "grid", gap: 6 }}>
        <h3 style={{ margin: 0, fontSize: 15 }}>Goals due today or earlier</h3>
        {dueGoals?.length === 0 && <p style={{ color: "#a0a7b4", margin: 0 }}>Nothing is due.</p>}
        <ul style={{ listStyle: "none", padding: 0, margin: 0, display: "grid", gap: 4 }}>
          {dueGoals?.map((g) => (
            <li key={g.objectiveId}>
              <button type="button" onClick={() => onOpen({ kind: "profiles" })} style={{ background: "none", border: 0, color: "inherit", cursor: "pointer", padding: "4px 0", textAlign: "left" }}>
                {g.playerName}: {g.title} <span style={{ color: "#a0a7b4" }}>· due {g.dueOn}</span>
              </button>
            </li>
          ))}
        </ul>
      </section>
    </div>
  );
}
