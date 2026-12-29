import { useState } from "react";
import { compApi } from "../../services/compApi";
import { isWireError } from "../../services/strategyApi";
import { Button } from "../../ui/Button";
import { Select } from "../../ui/controls";

export const AGENT_IMPORT_EXAMPLE = "Name | role | patch | source | confidence";

/**
 * Enter or paste agents as text. Each line records the patch, where the information came from and
 * how confident the coach is. Nothing is looked up online: the coach supplies the facts.
 */
export function AgentImport({
  agents,
  onImported,
}: {
  agents: [string, string, string][];
  onImported: () => void;
}) {
  const [text, setText] = useState("");
  const [renameId, setRenameId] = useState("");
  const [newName, setNewName] = useState("");
  const [renameMsg, setRenameMsg] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [report, setReport] = useState<{ added: string[]; rejected: { line: number; reason: string }[] } | null>(null);
  const [error, setError] = useState<string | null>(null);

  const submit = async () => {
    setBusy(true);
    setError(null);
    try {
      const r = await compApi.importAgents(text);
      setReport(r);
      if (r.added.length > 0) {
        setText("");
        onImported();
      }
    } catch (e: unknown) {
      setError(isWireError(e) ? e.message : "The agents could not be imported. Nothing was added.");
    } finally {
      setBusy(false);
    }
  };

  const rename = async () => {
    setError(null);
    setRenameMsg(null);
    try {
      await compApi.renameAgent(renameId, newName);
      setRenameMsg("Renamed. Published versions keep their own snapshots.");
      setNewName("");
      onImported();
    } catch (e: unknown) {
      setError(isWireError(e) ? e.message : "The agent could not be renamed.");
    }
  };

  return (
    <details aria-label="Add agents" style={{ border: "1px solid #303641", borderRadius: 8, padding: 10 }}>
      <summary>Add or import agents</summary>
      <div style={{ display: "flex", flexDirection: "column", gap: 8, marginTop: 8 }}>
        <p style={{ margin: 0, color: "#a0a7b4", fontSize: 12 }}>
          One agent per line as <code>{AGENT_IMPORT_EXAMPLE}</code>. Role is duelist, initiator, controller or sentinel.
          Confidence is high, medium, low or unknown. Abilities go on lines starting <code>ability |</code>:
          <code>ability | Agent | patch | C | Name | range | radius | duration</code>. Range, radius and duration
          may be left out and show as unknown. A newer patch is a new line for the same agent.
        </p>
        <textarea
          aria-label="Agent lines"
          rows={6}
          value={text}
          onChange={(e) => setText(e.target.value)}
          placeholder="Synthetic Agent | duelist | 9.10 | entered by coach from patch notes | medium"
        />
        <div>
          <Button variant="primary" disabled={busy || !text.trim()} onClick={() => void submit()}>Import agents</Button>
        </div>
        {error && <p role="alert" style={{ color: "#ff8a80", margin: 0 }}>{error}</p>}
        <div style={{ display: "flex", gap: 6, flexWrap: "wrap", alignItems: "center" }}>
          <label>Fix a name
            <Select aria-label="Agent to rename" value={renameId} onChange={(e) => setRenameId(e.target.value)}>
              <option value="">Choose an agent</option>
              {agents.map(([id, name]) => <option key={id} value={id}>{name}</option>)}
            </Select>
          </label>
          <input aria-label="New name" placeholder="Corrected name" value={newName} onChange={(e) => setNewName(e.target.value)} />
          <Button disabled={!renameId || !newName.trim()} onClick={() => void rename()}>Rename</Button>
          {renameMsg && <span role="status" style={{ color: "#a0a7b4" }}>{renameMsg}</span>}
        </div>
        {report && (
          <div role="status" style={{ fontSize: 13 }}>
            <p style={{ margin: 0 }}>Added {report.added.length}: {report.added.join(", ") || "none"}.</p>
            {report.rejected.length > 0 && (
              <ul style={{ margin: "6px 0 0", paddingLeft: 18 }}>
                {report.rejected.map((r, i) => (
                  <li key={i}>{r.line > 0 ? `Line ${r.line}: ` : ""}{r.reason}</li>
                ))}
              </ul>
            )}
          </div>
        )}
      </div>
    </details>
  );
}
