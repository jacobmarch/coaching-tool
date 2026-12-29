import { useEffect, useState } from "react";
import { attemptApi, type AttemptKind, type AttemptRow, type ExecutionOutcome } from "../../services/attemptApi";
import { isWireError } from "../../services/strategyApi";
import { Button } from "../../ui/Button";
import { AttemptClips } from "./AttemptClips";
import { Select } from "../../ui/controls";
import { Dialog } from "../../ui/dialog";
import { ConfirmDelete, type PendingDelete } from "../../ui/ConfirmDelete";
import { deleteApi } from "../../services/deleteApi";

type Version = { id: string; versionNo: number; label: string };
type Scope = "version" | "unassigned" | "all";

const tri = (v: boolean | null) => (v === null ? "unknown" : v ? "yes" : "no");
const fromTri = (raw: string): boolean | null => (raw === "yes" ? true : raw === "no" ? false : null);

/**
 * Calls made in rounds of this strategy. The default view is the chosen version; "all" combines
 * versions and is an explicit choice. An attempt without a version is kept as unassigned.
 */
const attemptField = { display: "grid", gap: 4 } as const;

export function AttemptsPanel({ strategyId, versions }: { strategyId: string; versions: Version[] }) {
  // With no published version yet, start on unassigned so spontaneous plays can still be logged and seen.
  const [logging, setLogging] = useState(false);
  const [scope, setScope] = useState<Scope>(versions.length === 0 ? "unassigned" : "version");
  const [versionId, setVersionId] = useState<string>(versions[0]?.id ?? "");
  const [rows, setRows] = useState<AttemptRow[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [kind, setKind] = useState<AttemptKind>("primary");
  const [order, setOrder] = useState(1);
  const [stage, setStage] = useState("");
  const [outcome, setOutcome] = useState<ExecutionOutcome | "">("");
  const [objective, setObjective] = useState("unknown");
  const [site, setSite] = useState("unknown");
  const [freeLabel, setFreeLabel] = useState("");
  const [logAs, setLogAs] = useState<"version" | "free" | "unassigned">(versions.length === 0 ? "free" : "version");

  useEffect(() => {
    if (!versionId && versions[0]) setVersionId(versions[0].id);
  }, [versions, versionId]);

  const load = async () => {
    // Nothing to show for one version until a version exists.
    if (scope === "version" && !versionId) {
      setRows([]);
      return;
    }
    try {
      setRows(await attemptApi.list(strategyId, scope, scope === "version" ? versionId || null : null));
    } catch (e: unknown) {
      setError(isWireError(e) ? e.message : "Attempts could not be loaded.");
    }
  };
  useEffect(() => {
    void load();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [strategyId, scope, versionId]);

  const [confirmDelete, setConfirmDelete] = useState<PendingDelete | null>(null);
  const askDelete = (r: AttemptRow) =>
    setConfirmDelete({
      title: "Delete this attempt?",
      lines: ["The attempt and its link to any observation go.", "The observation itself stays. This cannot be undone."],
      blocked: null,
      confirmLabel: "Delete attempt",
      run: async () => {
        await deleteApi.attempt(r.id);
        await load();
      },
    });

  const add = async () => {
    setError(null);
    try {
      await attemptApi.add({
        strategyId,
        versionId: logAs === "version" && versionId ? versionId : null,
        // A free label is optional; an attempt with neither is unassigned and can be linked later.
        freeLabel: logAs === "free" && freeLabel.trim() ? freeLabel.trim() : null,
        mapId: null,
        roundNo: null,
        callOrder: order,
        kind,
        stageReached: stage.trim() || null,
        executionOutcome: outcome || null,
        objectiveAchieved: fromTri(objective),
        siteTaken: fromTri(site),
      });
      setStage("");
      setFreeLabel("");
      setLogging(false);
      await load();
    } catch (e: unknown) {
      setError(isWireError(e) ? e.message : "The attempt could not be saved.");
    }
  };

  return (
    <section aria-label="Attempts" style={{ display: "flex", flexDirection: "column", gap: 8, marginTop: 16 }}>
      <ConfirmDelete pending={confirmDelete} onClose={() => setConfirmDelete(null)} onError={(m) => setError(m)} />
      <h2 style={{ fontSize: 15, margin: 0 }}>Attempts</h2>
      <div style={{ display: "flex", gap: 6, flexWrap: "wrap", alignItems: "center" }}>
        <label style={{ display: "inline-flex", alignItems: "center", gap: 8 }}>Show
          <Select aria-label="Attempt scope" value={scope} onChange={(e) => setScope(e.target.value as Scope)}>
            <option value="version">One version</option>
            <option value="unassigned">Unassigned</option>
            <option value="all">All versions (combined)</option>
          </Select>
        </label>
        {versions.length === 0 && <span style={{ color: "#a0a7b4", fontSize: 12 }}>No version published yet. Log a free-label or unassigned attempt below.</span>}
        {scope === "version" && versions.length > 0 && (
          <Select aria-label="Attempt version" value={versionId} onChange={(e) => setVersionId(e.target.value)}>
            {versions.map((v) => <option key={v.id} value={v.id}>v{v.versionNo}{v.label ? ` · ${v.label}` : ""}</option>)}
          </Select>
        )}
      </div>
      {error && <p role="alert" style={{ color: "#ff8a80", margin: 0 }}>{error}</p>}
      <ul aria-label="Attempt list" style={{ listStyle: "none", padding: 0, margin: 0, display: "flex", flexDirection: "column", gap: 4 }}>
        {rows.length === 0 && <span style={{ color: "#a0a7b4" }}>No attempts in this view.</span>}
        {rows.map((r) => (
          <li key={r.id} style={{ fontSize: 13 }}>
            call {r.callOrder} · {r.kind}{r.stageReached ? ` · stage ${r.stageReached}` : ""} · execution {r.executionOutcome ?? "unknown"} · objective {tri(r.objectiveAchieved)} · site {tri(r.siteTaken)}
            {r.freeLabel ? ` · ${r.freeLabel}` : ""}
            {!r.versionId && <em style={{ color: "#a0a7b4" }}> · unassigned</em>}
            <AttemptClips attemptId={r.id} callOrder={r.callOrder} />
            <Button variant="danger" onClick={() => askDelete(r)}>Delete attempt</Button>
          </li>
        ))}
      </ul>
      <div>
        <Button variant="primary" onClick={() => setLogging(true)}>Log an attempt</Button>
      </div>
      <Dialog open={logging} title="Log an attempt" onClose={() => setLogging(false)}>
        <div style={{ display: "grid", gap: 10 }}>
          <label style={attemptField}>
            <span>Attempt kind</span>
            <Select aria-label="Attempt kind" value={kind} onChange={(e) => setKind(e.target.value as AttemptKind)}>
              <option value="primary">Primary call</option>
              <option value="secondary">Secondary call</option>
              <option value="aborted">Aborted</option>
              <option value="repeat">Repeat</option>
            </Select>
          </label>
          <label style={attemptField}>
            <span>Call order</span>
            <input aria-label="Call order" type="number" min={1} value={order} onChange={(e) => setOrder(Math.max(1, Number(e.target.value) || 1))} style={{ minHeight: 34, width: "100%", boxSizing: "border-box" }} />
          </label>
          <label style={attemptField}>
            <span>Stage reached</span>
            <input aria-label="Stage reached" placeholder="e.g. Mid, A site" value={stage} onChange={(e) => setStage(e.target.value)} />
          </label>
          <label style={attemptField}>
            <span>Execution outcome</span>
            <Select aria-label="Execution outcome" value={outcome} onChange={(e) => setOutcome(e.target.value as ExecutionOutcome | "")}>
              <option value="">Not set</option>
              <option value="executed">Executed</option>
              <option value="partial">Partial</option>
              <option value="failed">Failed</option>
              <option value="unknown">Unknown</option>
            </Select>
          </label>
          <label style={attemptField}>
            <span>Objective achieved</span>
            <Select aria-label="Objective achieved" value={objective} onChange={(e) => setObjective(e.target.value)}>
              <option value="unknown">Unknown</option><option value="yes">Yes</option><option value="no">No</option>
            </Select>
          </label>
          <label style={attemptField}>
            <span>Site taken</span>
            <Select aria-label="Site taken" value={site} onChange={(e) => setSite(e.target.value)}>
              <option value="unknown">Unknown</option><option value="yes">Yes</option><option value="no">No</option>
            </Select>
          </label>
          <label style={attemptField}>
            <span>Logged against</span>
            <Select aria-label="Logged against" value={logAs} onChange={(e) => setLogAs(e.target.value as "version" | "free" | "unassigned")}>
              <option value="version" disabled={versions.length === 0}>The version</option>
              <option value="free">Free label (spontaneous play)</option>
              <option value="unassigned">Unassigned (link to a version later)</option>
            </Select>
          </label>
          {logAs === "free" && (
            <label style={attemptField}>
              <span>What was run</span>
              <input aria-label="Free label" placeholder="e.g. spontaneous rush" value={freeLabel} onChange={(e) => setFreeLabel(e.target.value)} />
            </label>
          )}
          <div>
            <Button variant="primary" onClick={() => void add()} disabled={logAs === "version" && !versionId}>Add attempt</Button>
          </div>
        </div>
      </Dialog>
    </section>
  );
}
