import { useEffect, useState } from "react";
import { AgentImport } from "./AgentImport";
import { isWireError } from "../../services/strategyApi";
import { compApi, describeWarning, type AbilityChange, type CompKind, type Composition, type Warning } from "../../services/compApi";
import { rosterApi, type Player } from "../../services/rosterApi";
import { Button } from "../../ui/Button";
import { Dialog } from "../../ui/dialog";
import { ConfirmDelete, type PendingDelete } from "../../ui/ConfirmDelete";
import { deleteApi } from "../../services/deleteApi";
import { Select } from "../../ui/controls";

const msg = (e: unknown, fallback: string) => (isWireError(e) ? e.message : fallback);

export function CompositionsScreen() {
  const [map, setMap] = useState("Synthetic map");
  const [list, setList] = useState<[string, string, CompKind][]>([]);
  const [patches, setPatches] = useState<[string, string][]>([]);
  const [agents, setAgents] = useState<[string, string, string][]>([]);
  const [players, setPlayers] = useState<Player[]>([]);
  const [openId, setOpenId] = useState<string | null>(null);
  const [comp, setComp] = useState<Composition | null>(null);
  const [warnings, setWarnings] = useState<Warning[]>([]);
  const [change, setChange] = useState<AbilityChange | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [draft, setDraft] = useState({ name: "", kind: "primary" as CompKind, patchId: "" });
  const [creating, setCreating] = useState(false);

  const names = new Map<string, string>([
    ...agents.map(([id, name]) => [id, name] as [string, string]),
    ...players.map((p) => [p.id, p.displayName] as [string, string]),
  ]);

  const run = async (fn: () => Promise<void>, fallback: string) => {
    setError(null);
    try {
      await fn();
    } catch (e: unknown) {
      setError(msg(e, fallback));
    }
  };

  const loadCatalog = () =>
    run(async () => {
      const c = await compApi.catalog();
      setPatches(c.patches);
      setAgents(c.agents);
      setDraft((d) => ({ ...d, patchId: d.patchId || c.patches[0]?.[0] || "" }));
      setPlayers(await rosterApi.listPlayers());
    }, "Could not load the catalog.");

  useEffect(() => {
    void loadCatalog();
  }, []);

  const [confirmDelete, setConfirmDelete] = useState<PendingDelete | null>(null);
  const askDeleteComp = () => {
    if (!comp) return;
    const c = comp;
    setConfirmDelete({
      title: `Delete ${c.name}?`,
      lines: ["Its slots and published versions go with it.", "Not allowed while a strategy is built on it or a copy was made from it."],
      blocked: null,
      confirmLabel: "Delete composition",
      run: async () => {
        await deleteApi.composition(c.id);
        setOpenId(null);
        setComp(null);
        await refreshList();
      },
    });
  };

  const refreshList = () => run(async () => setList(await compApi.list(map)), "Could not list compositions.");
  useEffect(() => {
    void refreshList();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [map]);

  const open = (id: string) => {
    setOpenId(id);
    setChange(null);
    void run(async () => {
      const r = await compApi.get(id);
      setComp(r.composition);
      setWarnings(r.warnings);
    }, "Could not open the composition.");
  };

  const setSlot = (slotNo: number, playerId: string | null, agentId: string | null) => {
    if (!comp) return;
    void run(async () => {
      const r = await compApi.setSlot(comp.id, comp.revision, slotNo, playerId, agentId);
      setComp(r.composition);
      setWarnings(r.warnings);
      setNotice("Draft saved.");
    }, "The composition changed elsewhere. Reopen it to see the newer version.");
  };

  const publish = () => {
    if (!comp) return;
    void run(async () => {
      const v = await compApi.publish(comp.id, comp.revision);
      setNotice(`Published version ${v}. The draft stays editable.`);
    }, "Publishing failed.");
  };

  const copy = () => {
    if (!comp) return;
    void run(async () => {
      const id = await compApi.copy(comp.id, `${comp.name} (copy)`);
      setNotice("Copied. The copy records this composition as its source.");
      await refreshList();
      open(id);
    }, "Copying failed.");
  };

  const swap = (slotNo: number, agentId: string) => {
    if (!comp) return;
    void run(async () => {
      const r = await compApi.swapAgent(comp.id, comp.revision, slotNo, agentId);
      setComp(r.composition);
      setChange(r.change);
      setWarnings((await compApi.get(comp.id)).warnings);
    }, "The swap failed.");
  };

  const create = () =>
    run(async () => {
      const id = await compApi.create({ name: draft.name, map, kind: draft.kind, patchId: draft.patchId });
      setDraft((d) => ({ ...d, name: "" }));
      setCreating(false);
      await refreshList();
      open(id);
    }, "Could not create the composition.");

  const seed = () =>
    run(async () => {
      const added = await compApi.seedSynthetic();
      setNotice(added ? "Loaded a synthetic test catalog (placeholder names)." : "The catalog already has data.");
      await loadCatalog();
    }, "Could not load the test catalog.");

  const agentName = (id: string | null) => (id ? names.get(id) ?? "Unknown agent" : "Empty");

  return (
    <section aria-label="Compositions" style={{ display: "flex", flexDirection: "column", gap: 12, maxWidth: 1040 }}>
      <ConfirmDelete pending={confirmDelete} onClose={() => setConfirmDelete(null)} onError={(m) => setError(m)} />
      <h1 style={{ fontSize: 18, margin: 0 }}>Compositions</h1>
      {error && <p role="alert" style={{ color: "#ff8a80" }}>{error}</p>}
      {notice && <p role="status" style={{ color: "#a0a7b4" }}>{notice}</p>}
      {agents.length === 0 && (
        <div>
          <p style={{ color: "#a0a7b4" }}>The agent catalog is empty. Load the synthetic test catalog to try this screen. Its names are placeholders, not game data.</p>
          <Button onClick={() => void seed()}>Load test catalog</Button>
        </div>
      )}
      <AgentImport agents={agents} onImported={() => void loadCatalog()} />
      <div style={{ display: "flex", gap: 12, alignItems: "flex-start", flexWrap: "wrap" }}>
        <aside style={{ width: 300, display: "flex", flexDirection: "column", gap: 8 }}>
          <label style={{ display: "flex", flexDirection: "column", gap: 4 }}>Map
            <input value={map} onChange={(e) => setMap(e.target.value)} />
          </label>
          <Button variant="primary" onClick={() => setCreating(true)}>New composition</Button>
          <Dialog open={creating} title="New composition" onClose={() => setCreating(false)}>
          <fieldset style={{ border: "none", padding: 0, display: "flex", flexDirection: "column", gap: 6 }}>
            <label style={{ display: "grid", gap: 4, fontSize: 13 }}>
              <span>Name</span>
              <input aria-label="Composition name" value={draft.name} onChange={(e) => setDraft({ ...draft, name: e.target.value })} />
            </label>
            <label style={{ display: "grid", gap: 4, fontSize: 13 }}>
              <span>Kind: primary is your main setup, alternate is a backup</span>
              <Select aria-label="Kind" value={draft.kind} onChange={(e) => setDraft({ ...draft, kind: e.target.value as CompKind })}>
                <option value="primary">Primary</option>
                <option value="alternate">Alternate</option>
              </Select>
            </label>
            <label style={{ display: "grid", gap: 4, fontSize: 13 }}>
              <span>Game patch</span>
              <Select aria-label="Patch" value={draft.patchId} onChange={(e) => setDraft({ ...draft, patchId: e.target.value })}>
                {patches.map(([id, label]) => <option key={id} value={id}>{label}</option>)}
              </Select>
            </label>
            <Button variant="primary" onClick={() => void create()} disabled={!draft.name.trim() || !draft.patchId}>Create</Button>
          </fieldset>
          </Dialog>
          <ul style={{ listStyle: "none", padding: 0, margin: 0 }}>
            {list.map(([id, name, kind]) => (
              <li key={id}>
                <button type="button" onClick={() => open(id)} aria-current={openId === id} style={{ width: "100%", textAlign: "left", background: openId === id ? "#20242c" : "transparent", color: "#e8eaed", border: 0, padding: 6, borderRadius: 6, cursor: "pointer" }}>
                  {name} <span style={{ color: "#a0a7b4", fontSize: 12 }}>({kind})</span>
                </button>
              </li>
            ))}
            {list.length === 0 && <li style={{ color: "#a0a7b4" }}>No compositions for this map yet.</li>}
          </ul>
        </aside>

        {comp && (
          <div style={{ flex: "1 1 560px", display: "flex", flexDirection: "column", gap: 10 }}>
            <header style={{ display: "flex", gap: 8, alignItems: "center", flexWrap: "wrap" }}>
              <h2 style={{ fontSize: 16, margin: 0, flex: 1 }}>{comp.name} <span style={{ color: "#a0a7b4", fontSize: 12 }}>rev {comp.revision}{comp.sourceId ? ", copy" : ""}</span></h2>
              <Button onClick={() => void publish()}>Publish version</Button>
              <Button onClick={() => void copy()}>Copy as source copy</Button>
              <Button variant="danger" onClick={askDeleteComp}>Delete composition</Button>
            </header>
            <table style={{ width: "100%", borderCollapse: "collapse", fontSize: 14 }}>
              <thead><tr><th align="left">Slot</th><th align="left">Player</th><th align="left">Agent</th></tr></thead>
              <tbody>
                {comp.slots.map((s) => (
                  <tr key={s.slotNo} style={{ borderTop: "1px solid #303641" }}>
                    <td>{s.slotNo}</td>
                    <td>
                      <Select aria-label={`Player for slot ${s.slotNo}`} value={s.playerId ?? ""} onChange={(e) => setSlot(s.slotNo, e.target.value || null, s.agentId)}>
                        <option value="">Unassigned</option>
                        {players.map((p) => <option key={p.id} value={p.id}>{p.displayName}</option>)}
                      </Select>
                    </td>
                    <td>
                      <Select aria-label={`Agent for slot ${s.slotNo}`} value={s.agentId ?? ""} onChange={(e) => {
                        const next = e.target.value;
                        if (!next) setSlot(s.slotNo, s.playerId, null);
                        else if (s.agentId) swap(s.slotNo, next);
                        else setSlot(s.slotNo, s.playerId, next);
                      }}>
                        <option value="">Unassigned</option>
                        {agents.map(([id, name, role]) => <option key={id} value={id}>{name} ({role})</option>)}
                      </Select>
                      <span style={{ color: "#a0a7b4", marginLeft: 6 }}>{agentName(s.agentId)}</span>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
            {change && (
              <div role="status" style={{ border: "1px solid #303641", borderRadius: 8, padding: 8 }}>
                Swapped agent. Abilities removed: {change.removed.join(", ") || "none"}. Abilities added: {change.added.join(", ") || "none"}. A published version keeps the agent it was published with.
              </div>
            )}
            {warnings.length > 0 && (
              <ul aria-label="Warnings" style={{ color: "#ffd180", fontSize: 13 }}>
                {warnings.map((w, i) => <li key={i}>{describeWarning(w, names)}</li>)}
              </ul>
            )}
          </div>
        )}
      </div>
    </section>
  );
}
