import { useCallback, useEffect, useState } from "react";
import { isWireError, strategyApi } from "../../services/strategyApi";
import { filmApi, type Marker } from "../../services/filmApi";
import { rosterApi, todayIso, type Player, type Team } from "../../services/rosterApi";
import { developmentApi } from "../../services/developmentApi";
import type { ObjectiveRow } from "../../services/developmentApi";
import {
  practiceApi,
  type ActivityRow,
  type PlanDetail,
  type PlanSummary,
  type PracticeSuggestions,
} from "../../services/practiceApi";
import type { StrategySummary } from "../../contracts/types";
import { Button } from "../../ui/Button";
import {
  ACTIVITY_KIND_LABELS,
  ATTENDANCE_LABELS,
  activityProblem,
  attendanceRows,
  formatMinutes,
  moveItem,
  toActivityInputs,
  totalMinutes,
} from "./practice";
import styles from "./PracticeScreen.module.css";
import { RecordLink } from "../../ui/blocks";
import { Dialog } from "../../ui/dialog";
import { ConfirmDelete, type PendingDelete } from "../../ui/ConfirmDelete";
import { deleteApi } from "../../services/deleteApi";
import { Select, DateField } from "../../ui/controls";
import { EmptyState, PageHeader } from "../../ui/blocks";
import { formatDate } from "../../ui/format";

const ATTENDANCE_OPTIONS = ["", "present", "late", "absent", "excused"] as const;

interface GoalChoice {
  id: string;
  title: string;
  playerName: string;
  dueOn: string | null;
}

function errorText(e: unknown, fallback: string): string {
  return isWireError(e) ? e.message : fallback;
}

function blankActivity(seq: number): ActivityRow {
  return {
    id: `new-${seq}`,
    position: 0,
    title: "",
    durationMin: 15,
    kind: "drill",
    strategyId: null,
    markerId: null,
    note: "",
    done: false,
    playerIds: [],
  };
}

export function PracticeScreen({
  onOpenStrategy,
  initialPlanId,
}: {
  onOpenStrategy?: ((strategyId: string) => void) | undefined;
  /** A plan a link asked for, opened when the screen mounts. */
  initialPlanId?: string | null;
} = {}) {
  const [plans, setPlans] = useState<PlanSummary[] | null>(null);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [detail, setDetail] = useState<PlanDetail | null>(null);
  const [players, setPlayers] = useState<Player[]>([]);
  const [teams, setTeams] = useState<Team[]>([]);
  const [strategies, setStrategies] = useState<StrategySummary[]>([]);
  const [markers, setMarkers] = useState<Marker[]>([]);
  const [goals, setGoals] = useState<GoalChoice[]>([]);
  const [suggestions, setSuggestions] = useState<PracticeSuggestions | null>(null);
  const [suggestionDate, setSuggestionDate] = useState(todayIso());
  const [templateDate, setTemplateDate] = useState(todayIso());
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  // Editor drafts. They reset whenever the saved plan changes.
  const [title, setTitle] = useState("");
  const [playedOn, setPlayedOn] = useState("");
  const [teamId, setTeamId] = useState("");
  const [rows, setRows] = useState<ActivityRow[]>([]);
  const [attendance, setAttendance] = useState<Record<string, string>>({});
  const [goalIds, setGoalIds] = useState<string[]>([]);
  const [debrief, setDebrief] = useState("");
  const [followText, setFollowText] = useState("");
  const [newTitle, setNewTitle] = useState("");
  const [newDate, setNewDate] = useState(todayIso());
  const [newIsTemplate, setNewIsTemplate] = useState(false);
  const [creating, setCreating] = useState(false);
  const [seq, setSeq] = useState(0);

  const [confirmDelete, setConfirmDelete] = useState<PendingDelete | null>(null);
  const askDeletePlan = () => {
    if (!detail) return;
    const id = detail.id;
    setConfirmDelete({
      title: `Delete ${detail.title}?`,
      lines: ["Its activities, attendance, goals and follow-ups go with it.", "This cannot be undone."],
      blocked: null,
      confirmLabel: "Delete plan",
      run: async () => {
        await deleteApi.practicePlan(id);
        setSelectedId(null);
        setDetail(null);
        await loadPlans();
      },
    });
  };

  const loadPlans = useCallback(async () => {
    try {
      setPlans(await practiceApi.list());
    } catch (e: unknown) {
      setError(errorText(e, "Could not load practice plans."));
    }
  }, []);

  const loadReference = useCallback(async () => {
    try {
      const [p, t, s, m] = await Promise.all([
        rosterApi.listPlayers(),
        rosterApi.listTeams(),
        strategyApi.list(),
        filmApi.allMarkers(),
      ]);
      setPlayers(p);
      setTeams(t);
      setStrategies(s);
      setMarkers(m);
      const profiles = await Promise.all(p.map((pl) => developmentApi.profile(pl.id)));
      const list: GoalChoice[] = [];
      profiles.forEach((prof, i) => {
        const name = p[i]?.displayName ?? "";
        prof.objectives
          .filter((o: ObjectiveRow) => o.status !== "completed")
          .forEach((o) => list.push({ id: o.id, title: o.title, playerName: name, dueOn: o.dueOn }));
      });
      setGoals(list);
    } catch (e: unknown) {
      setError(errorText(e, "Could not load the roster, strategies or goals."));
    }
  }, []);

  useEffect(() => {
    void loadPlans();
    void loadReference();
    void practiceApi.suggestions(todayIso()).then(setSuggestions).catch(() => setSuggestions(null));
  }, [loadPlans, loadReference]);

  const applyDetail = (d: PlanDetail) => {
    setDetail(d);
    setSelectedId(d.id);
    setTitle(d.title);
    setPlayedOn(d.playedOn ?? "");
    setTeamId(d.teamId ?? "");
    setRows(d.activities);
    setAttendance(Object.fromEntries(d.attendance.map((a) => [a.playerId, a.status])));
    setGoalIds(d.objectiveIds);
    setDebrief(d.debrief);
    setError(null);
  };

  // Opens the plan a link asked for. Runs once per requested plan.
  useEffect(() => {
    if (initialPlanId) void open(initialPlanId);
    // open reads only stable state setters, so it is safe to leave out of the dependencies.
  }, [initialPlanId]);

  const open = async (id: string) => {
    try {
      applyDetail(await practiceApi.get(id));
      setNotice(null);
    } catch (e: unknown) {
      setError(errorText(e, "Could not open that plan."));
    }
  };

  const createPlan = async () => {
    const isTemplate = newIsTemplate;
    try {
      const d = await practiceApi.create({
        title: newTitle.trim() || "Untitled practice",
        playedOn: isTemplate ? null : newDate,
        teamId: null,
        isTemplate,
      });
      setNewTitle("");
      setCreating(false);
      applyDetail(d);
      await loadPlans();
    } catch (e: unknown) {
      setError(errorText(e, "Could not create the plan."));
    }
  };

  const fromTemplate = async (templateId: string) => {
    try {
      applyDetail(await practiceApi.fromTemplate(templateId, templateDate));
      await loadPlans();
      setNotice("Created from the template. Attendance, goals and debrief start empty.");
    } catch (e: unknown) {
      setError(errorText(e, "Could not create the plan from that template."));
    }
  };

  // Each save sends the revision the screen last saw. A stale save is refused and the plan is reloaded.
  const run = async (action: () => Promise<PlanDetail>, failure: string) => {
    if (!detail) return;
    try {
      applyDetail(await action());
      setNotice(null);
      await loadPlans();
    } catch (e: unknown) {
      if (isWireError(e) && e.code === "stale_revision") {
        setError("This plan changed somewhere else. It has been reloaded.");
        await open(detail.id);
      } else {
        setError(errorText(e, failure));
      }
    }
  };

  const savePlanFields = () => {
    if (!detail) return;
    const id = detail.id;
    void run(
      () =>
        practiceApi.save(id, detail.revision, {
          title: title.trim(),
          playedOn: detail.isTemplate ? null : playedOn,
          teamId: teamId === "" ? null : teamId,
          isTemplate: detail.isTemplate,
        }),
      "Could not save the plan.",
    );
  };

  const saveActivities = () => {
    if (!detail) return;
    const bad = rows.map(activityProblem).find((p) => p !== null);
    if (bad) {
      setError(bad);
      return;
    }
    const id = detail.id;
    void run(() => practiceApi.saveActivities(id, detail.revision, toActivityInputs(rows)), "Could not save the activities.");
  };

  const updateRow = (index: number, patch: Partial<ActivityRow>) =>
    setRows((list) => list.map((r, i) => (i === index ? { ...r, ...patch } : r)));

  const togglePlayer = (index: number, playerId: string) =>
    setRows((list) =>
      list.map((r, i) => {
        if (i !== index) return r;
        const has = r.playerIds.includes(playerId);
        return { ...r, playerIds: has ? r.playerIds.filter((p) => p !== playerId) : [...r.playerIds, playerId] };
      }),
    );

  const addRow = () => {
    setRows((list) => [...list, blankActivity(seq)]);
    setSeq((n) => n + 1);
  };

  const saveAttendance = () => {
    if (!detail) return;
    const id = detail.id;
    void run(() => practiceApi.setAttendance(id, detail.revision, attendanceRows(attendance)), "Could not save attendance.");
  };

  const saveGoals = () => {
    if (!detail) return;
    const id = detail.id;
    void run(() => practiceApi.setObjectives(id, detail.revision, goalIds), "Could not save the goals.");
  };

  const setStatus = (status: "planned" | "completed") => {
    if (!detail) return;
    const id = detail.id;
    void run(() => practiceApi.setStatus(id, detail.revision, status, debrief), "Could not change the status.");
  };

  const addFollowup = async () => {
    if (!detail || followText.trim() === "") return;
    try {
      await practiceApi.addFollowup(detail.id, followText.trim());
      setFollowText("");
      await open(detail.id);
    } catch (e: unknown) {
      setError(errorText(e, "Could not add the follow-up."));
    }
  };

  const toggleFollowup = async (id: string, done: boolean) => {
    try {
      await practiceApi.setFollowupDone(id, done);
      if (detail) await open(detail.id);
    } catch (e: unknown) {
      setError(errorText(e, "Could not update the follow-up."));
    }
  };

  const addSuggestedGoal = (goalId: string) => {
    if (!goalIds.includes(goalId)) setGoalIds([...goalIds, goalId]);
  };

  const refreshSuggestions = async () => {
    try {
      setSuggestions(await practiceApi.suggestions(suggestionDate));
    } catch (e: unknown) {
      setError(errorText(e, "Could not load suggestions."));
    }
  };

  // Suggestions follow the date: changing it updates the list, so there is no Check button.
  useEffect(() => {
    void refreshSuggestions();
  }, [suggestionDate]);

  const templates = plans?.filter((p) => p.isTemplate) ?? [];
  const practices = plans?.filter((p) => !p.isTemplate) ?? [];
  const goalTitle = (id: string) => goals.find((g) => g.id === id)?.title ?? "Goal";
  const completed = detail?.status === "completed";

  return (
    <div className={styles.screen}>
      <ConfirmDelete pending={confirmDelete} onClose={() => setConfirmDelete(null)} onError={(m) => setError(m)} />
      <aside className={styles.side} aria-label="Practice plans">
        <PageHeader title="Practice" subtitle="Plans, templates and what is due." />
        <Button variant="primary" onClick={() => setCreating(true)}>New practice or template</Button>
        <Dialog open={creating} title="New practice or template" onClose={() => setCreating(false)}>
          <div className={styles.newBox}>
            <input
              aria-label="New plan title"
              placeholder="Title"
              value={newTitle}
              onChange={(e) => setNewTitle(e.target.value)}
            />
            <label className={styles.inline}>
              <input type="checkbox" checked={newIsTemplate} onChange={(e) => setNewIsTemplate(e.target.checked)} />
              Template (no date)
            </label>
            {!newIsTemplate && (
              <DateField aria-label="Practice date" value={newDate} onChange={(e) => setNewDate(e.target.value)} />
            )}
            <Button variant="primary" onClick={() => void createPlan()}>
              {newIsTemplate ? "New template" : "New practice"}
            </Button>
          </div>
        </Dialog>

        {plans === null && <p className={styles.muted}>Loading…</p>}
        {plans?.length === 0 && (
          <EmptyState
            title="No practice plans yet"
            text="A practice is a plan for the next session, with goals and drills. Create one, or a template you can reuse."
            action={<Button variant="primary" onClick={() => setCreating(true)}>New practice or template</Button>}
          />
        )}

        <h3 className={styles.subheading}>Templates</h3>
        <ul className={styles.list}>
          {templates.map((t) => (
            <li key={t.id}>
              <button
                type="button"
                className={styles.item}
                aria-current={selectedId === t.id ? "true" : undefined}
                onClick={() => void open(t.id)}
              >
                <span>{t.title}</span>
                <span className={styles.meta}>{formatMinutes(t.totalMinutes)} · {t.activityCount} activities</span>
              </button>
              <div className={styles.row}>
                <DateField
                  aria-label={`Date for a practice from ${t.title}`}
                  value={templateDate}
                  onChange={(e) => setTemplateDate(e.target.value)}
                />
                <Button onClick={() => void fromTemplate(t.id)}>Start practice</Button>
              </div>
            </li>
          ))}
        </ul>

        <h3 className={styles.subheading}>Practices</h3>
        <ul className={styles.list}>
          {practices.map((p) => (
            <li key={p.id}>
              <button
                type="button"
                className={styles.item}
                aria-current={selectedId === p.id ? "true" : undefined}
                onClick={() => void open(p.id)}
              >
                <span>{p.title}</span>
                <span className={styles.meta}>
                  {p.playedOn ? formatDate(p.playedOn) : "No date"} · {p.status === "completed" ? "Completed" : "Planned"}
                </span>
              </button>
            </li>
          ))}
        </ul>
      </aside>

      <section className={styles.main} aria-label="Plan editor">
        {error && <p role="alert" className={styles.error}>{error}</p>}
        {notice && <p role="status" className={styles.notice}>{notice}</p>}

        {!detail && (
          <div className={styles.panel}>
            <h2 className={styles.heading}>Due goals and repeated mistakes</h2>
            <p className={styles.muted}>
              These are suggestions. Nothing is added to a plan until you choose it.
            </p>
            <label className={styles.inline}>
              Goals due on or before
              <DateField value={suggestionDate} onChange={(e) => setSuggestionDate(e.target.value)} />
            </label>
            <SuggestionList suggestions={suggestions} onAdd={(id) => addSuggestedGoal(id)} />
          </div>
        )}

        {detail && (
          <>
            <div className={styles.panel}>
              <h2 className={styles.heading}>{detail.isTemplate ? "Template" : "Practice"}</h2>
              <label className={styles.field}>
                Title
                <input value={title} onChange={(e) => setTitle(e.target.value)} />
              </label>
              {!detail.isTemplate && (
                <label className={styles.field}>
                  Date
                  <DateField value={playedOn} onChange={(e) => setPlayedOn(e.target.value)} />
                </label>
              )}
              <label className={styles.field}>
                Team
                <Select value={teamId} onChange={(e) => setTeamId(e.target.value)}>
                  <option value="">No team</option>
                  {teams.map((t) => (
                    <option key={t.id} value={t.id}>{t.name}</option>
                  ))}
                </Select>
              </label>
              <Button onClick={savePlanFields}>Save details</Button>
              <Button variant="danger" onClick={askDeletePlan}>Delete plan</Button>
              <p className={styles.muted}>
                Total {formatMinutes(totalMinutes(rows))} · {rows.length} activities · revision {detail.revision}
              </p>
            </div>

            <div className={styles.panel}>
              <h3 className={styles.subheading}>Activities</h3>
              <ol className={styles.activities}>
                {rows.map((r, i) => (
                  <li key={r.id} className={styles.activity}>
                    <div className={styles.row}>
                      <input
                        aria-label={`Activity ${i + 1} title`}
                        placeholder="Title"
                        value={r.title}
                        onChange={(e) => updateRow(i, { title: e.target.value })}
                      />
                      <input
                        aria-label={`Activity ${i + 1} minutes`}
                        type="number"
                        min={0}
                        max={1440}
                        value={r.durationMin}
                        onChange={(e) => updateRow(i, { durationMin: Number(e.target.value) })}
                      />
                      <Select
                        aria-label={`Activity ${i + 1} kind`}
                        value={r.kind}
                        onChange={(e) => updateRow(i, { kind: e.target.value })}
                      >
                        {Object.entries(ACTIVITY_KIND_LABELS).map(([k, label]) => (
                          <option key={k} value={k}>{label}</option>
                        ))}
                      </Select>
                      <Button onClick={() => setRows((l) => moveItem(l, i, -1))} aria-label={`Move activity ${i + 1} up`}>Up</Button>
                      <Button onClick={() => setRows((l) => moveItem(l, i, 1))} aria-label={`Move activity ${i + 1} down`}>Down</Button>
                      <Button onClick={() => setRows((l) => l.filter((_, j) => j !== i))} aria-label={`Remove activity ${i + 1}`}>Remove</Button>
                    </div>
                    <div className={styles.row}>
                      <Select
                        aria-label={`Activity ${i + 1} strategy`}
                        value={r.strategyId ?? ""}
                        onChange={(e) => updateRow(i, { strategyId: e.target.value === "" ? null : e.target.value })}
                      >
                        <option value="">No strategy</option>
                        {strategies.map((s) => (
                          <option key={s.id} value={s.id}>{s.name}</option>
                        ))}
                      </Select>
                      {r.strategyId && (
                        <RecordLink label="Open strategy" onOpen={onOpenStrategy ? () => onOpenStrategy(r.strategyId as string) : undefined} />
                      )}
                      <Select
                        aria-label={`Activity ${i + 1} clip`}
                        value={r.markerId ?? ""}
                        onChange={(e) => updateRow(i, { markerId: e.target.value === "" ? null : e.target.value })}
                      >
                        <option value="">No clip</option>
                        {markers.map((m) => (
                          <option key={m.id} value={m.id}>{m.note || `Marker at ${Math.round(m.atMs / 1000)} s`}</option>
                        ))}
                      </Select>
                      <label className={styles.inline}>
                        <input
                          type="checkbox"
                          checked={r.done}
                          onChange={(e) => updateRow(i, { done: e.target.checked })}
                        />
                        Done
                      </label>
                    </div>
                    <fieldset className={styles.players}>
                      <legend>Players</legend>
                      {players.map((p) => (
                        <label key={p.id} className={styles.inline}>
                          <input
                            type="checkbox"
                            checked={r.playerIds.includes(p.id)}
                            onChange={() => togglePlayer(i, p.id)}
                          />
                          {p.displayName}
                        </label>
                      ))}
                    </fieldset>
                    <textarea
                      aria-label={`Activity ${i + 1} note`}
                      placeholder="Note"
                      value={r.note}
                      onChange={(e) => updateRow(i, { note: e.target.value })}
                    />
                  </li>
                ))}
              </ol>
              <div className={styles.row}>
                <Button onClick={addRow}>Add activity</Button>
                <Button variant="primary" onClick={saveActivities}>Save activities</Button>
              </div>
            </div>

            {!detail.isTemplate && (
              <>
                <div className={styles.panel}>
                  <h3 className={styles.subheading}>Attendance</h3>
                  {players.length === 0 && <p className={styles.muted}>Add players in the roster first.</p>}
                  <table className={styles.table}>
                    <tbody>
                      {players.map((p) => (
                        <tr key={p.id}>
                          <td>{p.displayName}</td>
                          <td>
                            <Select
                              aria-label={`Attendance for ${p.displayName}`}
                              value={attendance[p.id] ?? ""}
                              onChange={(e) => setAttendance({ ...attendance, [p.id]: e.target.value })}
                            >
                              {ATTENDANCE_OPTIONS.map((o) => (
                                <option key={o} value={o}>{o === "" ? "Not recorded" : ATTENDANCE_LABELS[o]}</option>
                              ))}
                            </Select>
                          </td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                  <Button onClick={saveAttendance}>Save attendance</Button>
                </div>

                <div className={styles.panel}>
                  <h3 className={styles.subheading}>Goals this practice works on</h3>
                  <ul className={styles.plainList}>
                    {goalIds.map((id) => (
                      <li key={id} className={styles.inline}>
                        {goalTitle(id)}
                        <Button onClick={() => setGoalIds(goalIds.filter((g) => g !== id))}>Remove</Button>
                      </li>
                    ))}
                  </ul>
                  <Select
                    aria-label="Add a goal"
                    value=""
                    onChange={(e) => e.target.value && addSuggestedGoal(e.target.value)}
                  >
                    <option value="">Choose a goal</option>
                    {goals
                      .filter((g) => !goalIds.includes(g.id))
                      .map((g) => (
                        <option key={g.id} value={g.id}>{g.playerName}: {g.title}</option>
                      ))}
                  </Select>
                  <Button onClick={saveGoals}>Save goals</Button>
                </div>

                <div className={styles.panel}>
                  <h3 className={styles.subheading}>Debrief</h3>
                  <textarea
                    aria-label="Debrief"
                    value={debrief}
                    onChange={(e) => setDebrief(e.target.value)}
                  />
                  <div className={styles.row}>
                    {completed ? (
                      <>
                        <Button onClick={() => setStatus("planned")}>Reopen</Button>
                        <Button variant="primary" onClick={() => setStatus("completed")}>Save debrief</Button>
                      </>
                    ) : (
                      <Button variant="primary" onClick={() => setStatus("completed")}>Mark completed</Button>
                    )}
                  </div>
                  <ul className={styles.plainList}>
                    {detail.events.map((e, i) => (
                      <li key={`${e.atMs}-${i}`} className={styles.muted}>
                        {e.status === "completed" ? "Completed" : "Reopened"} · {new Date(e.atMs).toLocaleString()}
                      </li>
                    ))}
                  </ul>
                </div>

                <div className={styles.panel}>
                  <h3 className={styles.subheading}>Follow-ups</h3>
                  <ul className={styles.plainList}>
                    {detail.followups.map((f) => (
                      <li key={f.id} className={styles.inline}>
                        <label className={styles.inline}>
                          <input
                            type="checkbox"
                            checked={f.done}
                            onChange={(e) => void toggleFollowup(f.id, e.target.checked)}
                          />
                          {f.text}
                        </label>
                      </li>
                    ))}
                  </ul>
                  <div className={styles.row}>
                    <input
                      aria-label="New follow-up"
                      placeholder="What to check next time"
                      value={followText}
                      onChange={(e) => setFollowText(e.target.value)}
                    />
                    <Button onClick={() => void addFollowup()}>Add follow-up</Button>
                  </div>
                </div>
              </>
            )}
          </>
        )}
      </section>
    </div>
  );
}

function SuggestionList({
  suggestions,
  onAdd,
}: {
  suggestions: PracticeSuggestions | null;
  onAdd: (goalId: string) => void;
}) {
  if (!suggestions) return null;
  return (
    <div>
      <h3 className={styles.subheading}>Goals due</h3>
      {suggestions.dueGoals.length === 0 && <p className={styles.muted}>No open goals are due by that date.</p>}
      <ul className={styles.plainList}>
        {suggestions.dueGoals.map((g) => (
          <li key={g.objectiveId} className={styles.inline}>
            {g.playerName}: {g.title} (due {g.dueOn})
            <Button onClick={() => onAdd(g.objectiveId)}>Add to plan</Button>
          </li>
        ))}
      </ul>
      <h3 className={styles.subheading}>Mistakes repeated on two or more primary attempts</h3>
      {suggestions.repeatedTags.length === 0 && <p className={styles.muted}>None yet.</p>}
      <ul className={styles.plainList}>
        {suggestions.repeatedTags.map((t) => (
          <li key={t.tag}>
            {t.tag.replace(/_/g, " ")} · {t.attemptIds.length} attempts
          </li>
        ))}
      </ul>
    </div>
  );
}
