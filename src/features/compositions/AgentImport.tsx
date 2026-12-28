import { useState } from "react";
import { compApi } from "../../services/compApi";
import { isWireError } from "../../services/strategyApi";
import { Button } from "../../ui/Button";

export const AGENT_IMPORT_EXAMPLE = "Name | role | patch | source | confidence";

/**
 * Enter or paste agents as text. Each line records the patch, where the information came from and
 * how confident the coach is. Nothing is looked up online: the coach supplies the facts.
 */
export function AgentImport({ onImported }: { onImported: () => void }) {
  const [text, setText] = useState("");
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

  return (
    <details aria-label="Add agents" style={{ border: "1px solid #303641", borderRadius: 8, padding: 10 }}>
      <summary>Add or import agents</summary>
      <div style={{ display: "flex", flexDirection: "column", gap: 8, marginTop: 8 }}>
        <p style={{ margin: 0, color: "#a0a7b4", fontSize: 12 }}>
          One agent per line as <code>{AGENT_IMPORT_EXAMPLE}</code>. Role is duelist, initiator, controller or sentinel.
          Confidence is high, medium, low or unknown. Ability ranges are not entered here.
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
