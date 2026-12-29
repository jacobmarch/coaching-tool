import { useEffect, useState, type ReactNode } from "react";
import { Button } from "../../ui/Button";
import { rosterApi, type Player } from "../../services/rosterApi";
import { formatRate } from "../../services/analyticsApi";
import {
  developmentApi,
  type AssessmentRow,
  type ObjectiveInput,
  type ObjectiveRow,
  type PlayerProfile,
  type RubricInfo,
} from "../../services/developmentApi";
import { CATEGORY_LABELS } from "../../services/observationApi";
import { RecordLink } from "../../ui/blocks";
import { ConfirmDelete, type PendingDelete } from "../../ui/ConfirmDelete";
import { deleteApi } from "../../services/deleteApi";
import { filmApi } from "../../services/filmApi";
import { DateField, Select } from "../../ui/controls";
import { EmptyState } from "../../ui/blocks";

const fieldStyle = {
  font: "inherit",
  padding: 6,
  background: "#20242c",
  color: "#e8eaed",
  border: "1px solid #303641",
  borderRadius: 6,
} as const;
const muted = { color: "#a0a7b4", fontSize: 12 } as const;
const splitCell = { padding: "4px 8px", borderBottom: "1px solid #303641", textAlign: "left" as const };
const section = { display: "flex", flexDirection: "column", gap: 8, border: "1px solid #303641", borderRadius: 8, padding: 12 } as const;

function errorText(e: unknown): string {
  if (e && typeof e === "object" && "message" in e) return String((e as { message: unknown }).message);
  return String(e);
}

function Field({ label, children }: { label: string; children: ReactNode }) {
  return (
    <label style={{ display: "flex", flexDirection: "column", gap: 4 }}>
      <span>{label}</span>
      {children}
    </label>
  );
}

/**
 * Player profile. Measured rates come from the analytics and sit apart from the coach's assessments,
 * so a rating never reads as a statistic. Objectives keep their history when their status changes.
 */
export function ProfileScreen({
  initialPlayerId,
  onOpenClip,
  onOpenRoster,
}: {
  /** A player to show when the screen opens, for example from a link on a marker or roster row. */
  initialPlayerId?: string | null;
  /** Opens Roster, where players are added. */
  onOpenRoster?: (() => void) | undefined;
  onOpenStrategy?: ((strategyId: string) => void) | undefined;
  /** Opens a clip in Film Room from an objective. */
  onOpenClip?: ((target: { videoId: string; atMs: number }) => void) | undefined;
} = {}) {
  const [players, setPlayers] = useState<Player[]>([]);
  const [playerId, setPlayerId] = useState("");
  const [profile, setProfile] = useState<PlayerProfile | null>(null);
  const [rubric, setRubric] = useState<RubricInfo | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [confirmDelete, setConfirmDelete] = useState<PendingDelete | null>(null);
  const askDeleteObservation = (id: string, title: string) =>
    setConfirmDelete({
      title: `Delete “${title}”?`,
      lines: ["The observation, its tags, and its links to attempts and clips go.", "Its clips and attempts stay. This cannot be undone."],
      blocked: null,
      confirmLabel: "Delete observation",
      run: async () => {
        await deleteApi.observation(id);
        if (playerId) await load(playerId);
      },
    });

  useEffect(() => {
    rosterApi.listPlayers().then(setPlayers).catch((e) => setError(errorText(e)));
    developmentApi.rubric().then(setRubric).catch((e) => setError(errorText(e)));
  }, []);

  const load = async (id: string) => {
    try {
      setProfile(await developmentApi.profile(id));
      setError(null);
    } catch (e) {
      setError(errorText(e));
    }
  };

  const choose = (id: string) => {
    setPlayerId(id);
    setProfile(null);
    setNotice(null);
    setError(null);
    if (id) void load(id);
  };

  // A link can ask for a specific player. Show that player once the list is available.
  useEffect(() => {
    if (initialPlayerId) choose(initialPlayerId);
    // choose only reads stable setters and load, so it is safe to leave out of the dependencies.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [initialPlayerId]);

  const fail = (e: unknown) => {
    setNotice(null);
    setError(errorText(e));
  };

  return (
    <section aria-label="Player profiles" style={{ display: "flex", flexDirection: "column", gap: 12, maxWidth: 1000 }}>
      <ConfirmDelete pending={confirmDelete} onClose={() => setConfirmDelete(null)} onError={(m) => setError(m)} />
      <h1 style={{ fontSize: 18, margin: 0 }}>Profiles</h1>
      <div style={{ maxWidth: 280 }}>
        <Field label="Player">
          <Select value={playerId} onChange={(e) => choose(e.target.value)}>
            <option value="">Choose a player</option>
            {players.map((p) => (
              <option key={p.id} value={p.id}>{p.displayName}</option>
            ))}
          </Select>
        </Field>
      </div>
      {players.length === 0 && (
        <EmptyState
          title="No players yet"
          text="A profile belongs to a player on a roster. Add players in Roster first, then come back here to rate them."
          action={onOpenRoster ? <Button variant="primary" onClick={onOpenRoster}>Open Roster</Button> : undefined}
        />
      )}
      {error && <p role="alert" style={{ color: "#ff8a80", margin: 0 }}>{error}</p>}
      {notice && <p role="status" style={{ color: "#a0a7b4", margin: 0 }}>{notice}</p>}

      {profile && playerId && (
        <>
          <section style={section} aria-label="Measured rates">
            <h2 style={{ fontSize: 14, margin: 0 }}>Measured rates</h2>
            <div style={muted}>From scoreboard and map stats. Source-reported values are marked estimated when raw inputs are missing.</div>
            <ul style={{ margin: 0, paddingLeft: 18, fontSize: 13 }}>
              <li>ADR: {formatRate(profile.adr)}</li>
              <li>ACS: {formatRate(profile.acs)}</li>
              <li>KAST: {formatRate(profile.kast, 2)}</li>
            </ul>
            <h3 style={{ fontSize: 13, margin: "8px 0 0" }}>Map splits</h3>
            {profile.mapSplits.length === 0 ? (
              <p style={muted}>No map stats for this player yet.</p>
            ) : (
              <table style={{ borderCollapse: "collapse", fontSize: 13 }} aria-label="Map splits">
                <thead>
                  <tr style={muted}>
                    <th style={splitCell}>Map</th>
                    <th style={splitCell}>ADR</th>
                    <th style={splitCell}>ACS</th>
                    <th style={splitCell}>KAST</th>
                  </tr>
                </thead>
                <tbody>
                  {profile.mapSplits.map((m) => (
                    <tr key={m.mapName}>
                      <td style={splitCell}>{m.mapName}</td>
                      <td style={splitCell}>{formatRate(m.adr)}</td>
                      <td style={splitCell}>{formatRate(m.acs)}</td>
                      <td style={splitCell}>{formatRate(m.kast, 2)}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            )}
          </section>

          <section style={section} aria-label="Observations">
            <h2 style={{ fontSize: 14, margin: 0 }}>Observations</h2>
            {profile.observations.length === 0 ? (
              <p style={muted}>No observations name this player yet.</p>
            ) : (
              <ul style={{ margin: 0, paddingLeft: 18, fontSize: 13 }}>
                {profile.observations.map((o) => (
                  <li key={o.id}>
                    {o.title} <span style={muted}>· {CATEGORY_LABELS[o.category]}{o.needsReview ? " · needs review" : ""}</span>{" "}
                    <Button variant="danger" onClick={() => askDeleteObservation(o.id, o.title)}>Delete</Button>
                  </li>
                ))}
              </ul>
            )}
          </section>

          <section style={section} aria-label="Assessments">
            <h2 style={{ fontSize: 14, margin: 0 }}>Coach assessments</h2>
            <AssessmentList assessments={profile.assessments} />
            {rubric && (
              <AssessmentForm
                playerId={playerId}
                rubric={rubric}
                onSaved={() => {
                  setNotice("Assessment saved.");
                  void load(playerId);
                }}
                onError={fail}
              />
            )}
          </section>

          <section style={section} aria-label="Objectives">
            <h2 style={{ fontSize: 14, margin: 0 }}>Objectives</h2>
            <ObjectiveList
              objectives={profile.objectives}
              onOpenClip={onOpenClip}
              onChanged={() => {
                setNotice("Objective updated.");
                void load(playerId);
              }}
              onError={fail}
            />
            <ObjectiveForm
              playerId={playerId}
              onSaved={() => {
                setNotice("Objective opened.");
                void load(playerId);
              }}
              onError={fail}
            />
          </section>
        </>
      )}
    </section>
  );
}

function AssessmentList({ assessments }: { assessments: AssessmentRow[] }) {
  if (assessments.length === 0) return <p style={muted}>No assessments yet.</p>;
  return (
    <ul style={{ margin: 0, paddingLeft: 18, fontSize: 13, display: "flex", flexDirection: "column", gap: 6 }}>
      {assessments.map((a) => (
        <li key={a.id}>
          {new Date(a.createdAtMs).toLocaleDateString()} · {a.role} · rubric {a.rubricVersion} · reassess on {a.reviewOn}
          <div style={muted}>{a.ratings.map((r) => `${r.criterion}: ${r.score}`).join(" · ")}</div>
          {a.rationale && <div style={muted}>{a.rationale}</div>}
        </li>
      ))}
    </ul>
  );
}

function AssessmentForm({
  playerId,
  rubric,
  onSaved,
  onError,
}: {
  playerId: string;
  rubric: RubricInfo;
  onSaved: () => void;
  onError: (e: unknown) => void;
}) {
  const [role, setRole] = useState(rubric.roles[0]?.role ?? "");
  const criteria = rubric.roles.find((r) => r.role === role)?.criteria ?? [];
  const [scores, setScores] = useState<Record<string, number>>({});
  const [rationale, setRationale] = useState("");
  // Required: when to look at this assessment again. It starts 30 days out and can be changed.
  const [reviewOn, setReviewOn] = useState(() => {
    const d = new Date();
    d.setDate(d.getDate() + 30);
    return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
  });

  const save = async () => {
    const unrated = criteria.filter((c) => !scores[c]);
    if (unrated.length > 0) {
      onError(new Error(`Rate every criterion before saving. Not rated yet: ${unrated.join(", ")}.`));
      return;
    }
    if (!/^\d{4}-\d{2}-\d{2}$/.test(reviewOn)) {
      onError(new Error("Pick the reassess date."));
      return;
    }
    try {
      await developmentApi.createAssessment(playerId, {
        role,
        ratings: criteria.map((c) => ({ criterion: c, score: scores[c] ?? 0 })),
        rationale,
        reviewOn,
        observationIds: [],
      });
      setScores({});
      setRationale("");
      setReviewOn("");
      onSaved();
    } catch (e) {
      onError(e);
    }
  };

  return (
    <fieldset style={{ border: "1px solid #303641", borderRadius: 8, padding: 12, display: "flex", flexDirection: "column", gap: 8 }}>
      <legend style={{ fontSize: 13, padding: "0 4px" }}>New assessment (rubric {rubric.version})</legend>
      <div style={{ maxWidth: 220 }}>
        <Field label="Role">
          <Select value={role} onChange={(e) => { setRole(e.target.value); setScores({}); }}>
            {rubric.roles.map((r) => <option key={r.role} value={r.role}>{r.role}</option>)}
          </Select>
        </Field>
      </div>
      {criteria.map((c) => (
        <label key={c} style={{ display: "flex", gap: 8, alignItems: "center" }}>
          <span style={{ minWidth: 220 }}>{c}</span>
          <Select
            value={scores[c] ?? ""}
            onChange={(e) => setScores({ ...scores, [c]: Number(e.target.value) })}
            aria-label={c}
          >
            <option value="">Not rated</option>
            {rubric.anchors.map((a, i) => <option key={a} value={i + 1}>{i + 1}: {a}</option>)}
          </Select>
        </label>
      ))}
      <Field label="Rationale">
        <input value={rationale} onChange={(e) => setRationale(e.target.value)} style={fieldStyle} />
      </Field>
      <div style={{ maxWidth: 220 }}>
        <Field label="Reassess on">
          <DateField value={reviewOn} onChange={(e) => setReviewOn(e.target.value)} />
        </Field>
        <span style={muted}>Required: when to look at this assessment again.</span>
      </div>
      <div><Button variant="primary" onClick={save}>Save assessment</Button></div>
    </fieldset>
  );
}

/** Opens the first clip an objective points at, in Film Room at its time. */
async function openFirstClip(markerIds: string[], onOpenClip: (t: { videoId: string; atMs: number }) => void) {
  const all = await filmApi.allMarkers();
  const first = all.find((m) => markerIds.includes(m.id));
  if (first) onOpenClip({ videoId: first.videoId, atMs: first.atMs });
}

function ObjectiveList({
  objectives,
  onOpenClip,
  onChanged,
  onError,
}: {
  onOpenClip?: ((target: { videoId: string; atMs: number }) => void) | undefined;
  objectives: ObjectiveRow[];
  onChanged: () => void;
  onError: (e: unknown) => void;
}) {
  const [notes, setNotes] = useState<Record<string, string>>({});
  const [confirmDelete, setConfirmDelete] = useState<PendingDelete | null>(null);
  const askDeleteObjective = (o: ObjectiveRow) =>
    setConfirmDelete({
      title: `Delete “${o.title}”?`,
      lines: ["The objective, its status history and its markers go.", "Not allowed while a practice plan uses it. This cannot be undone."],
      blocked: null,
      confirmLabel: "Delete objective",
      run: async () => {
        await deleteApi.objective(o.id);
        onChanged();
      },
    });
  if (objectives.length === 0) return <p style={muted}>No objectives yet.</p>;

  const change = async (o: ObjectiveRow, status: "completed" | "reopened") => {
    try {
      await developmentApi.setObjectiveStatus(o.id, o.revision, status, notes[o.id] ?? "");
      setNotes({ ...notes, [o.id]: "" });
      onChanged();
    } catch (e) {
      onError(e);
    }
  };

  return (
    <ul style={{ margin: 0, paddingLeft: 18, fontSize: 13, display: "flex", flexDirection: "column", gap: 10 }}>
      <ConfirmDelete pending={confirmDelete} onClose={() => setConfirmDelete(null)} onError={(m) => onError(m)} />
      {objectives.map((o) => (
        <li key={o.id}>
          <strong>{o.title}</strong> <span style={muted}>· {o.status}{o.dueOn ? ` · review by ${o.dueOn}` : ""}</span>
          {o.markerIds.length > 0 && (
            <RecordLink
              label={`Clips (${o.markerIds.length})`}
              onOpen={onOpenClip ? () => void openFirstClip(o.markerIds, onOpenClip) : undefined}
            />
          )}
          <div style={muted}>
            Baseline: {o.baseline || "not recorded"} · Target: {o.target} · Measure: {o.measure}
            {o.drill ? ` · Drill: ${o.drill}` : ""}
          </div>
          <div style={muted}>
            History: {o.history.map((e) => `${e.status}${e.note ? ` (${e.note})` : ""}`).join(" → ")}
          </div>
          <div style={{ display: "flex", gap: 6, flexWrap: "wrap", marginTop: 4, alignItems: "center" }}>
            <input
              aria-label={`Note for ${o.title}`}
              value={notes[o.id] ?? ""}
              onChange={(e) => setNotes({ ...notes, [o.id]: e.target.value })}
              placeholder="Note for this change"
              style={{ ...fieldStyle, width: 240 }}
            />
            {o.status === "completed" ? (
              <Button onClick={() => change(o, "reopened")}>Reopen</Button>
            ) : (
              <Button onClick={() => change(o, "completed")}>Mark complete</Button>
            )}
            <Button variant="danger" onClick={() => askDeleteObjective(o)}>Delete objective</Button>
          </div>
        </li>
      ))}
    </ul>
  );
}

function ObjectiveForm({
  playerId,
  onSaved,
  onError,
}: {
  playerId: string;
  onSaved: () => void;
  onError: (e: unknown) => void;
}) {
  const empty: ObjectiveInput = { title: "", baseline: "", target: "", measure: "", dueOn: null, drill: "" };
  const [input, setInput] = useState<ObjectiveInput>(empty);
  const set = (key: keyof ObjectiveInput) => (e: { target: { value: string } }) =>
    setInput({ ...input, [key]: key === "dueOn" ? (e.target.value || null) : e.target.value });

  const save = async () => {
    try {
      await developmentApi.createObjective(playerId, input);
      setInput(empty);
      onSaved();
    } catch (e) {
      onError(e);
    }
  };

  return (
    <fieldset style={{ border: "1px solid #303641", borderRadius: 8, padding: 12, display: "flex", flexDirection: "column", gap: 8 }}>
      <legend style={{ fontSize: 13, padding: "0 4px" }}>New objective</legend>
      <Field label="Title"><input value={input.title} onChange={set("title")} style={fieldStyle} /></Field>
      <Field label="Baseline"><input value={input.baseline} onChange={set("baseline")} style={fieldStyle} /></Field>
      <Field label="Target"><input value={input.target} onChange={set("target")} style={fieldStyle} /></Field>
      <Field label="How it is measured"><input value={input.measure} onChange={set("measure")} style={fieldStyle} /></Field>
      <Field label="Drill"><input value={input.drill} onChange={set("drill")} style={fieldStyle} /></Field>
      <div style={{ maxWidth: 220 }}>
        <Field label="Review by (YYYY-MM-DD)">
          <input value={input.dueOn ?? ""} onChange={set("dueOn")} style={fieldStyle} />
        </Field>
      </div>
      <div><Button variant="primary" onClick={save}>Open objective</Button></div>
    </fieldset>
  );
}
