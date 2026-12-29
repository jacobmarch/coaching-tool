import { useEffect, useState } from "react";
import { Button } from "../../ui/Button";
import { reconciliationApi, CATEGORY_LABELS, type ObservationRow } from "../../services/observationApi";

function errorText(e: unknown): string {
  if (e && typeof e === "object" && "message" in e) return String((e as { message: unknown }).message);
  return String(e);
}

/**
 * Observations whose evidence changed (a marker moved or was removed) wait here until the coach
 * checks them. Reconciling clears the flag and keeps the observation as it was.
 */
export function ReconciliationScreen() {
  const [rows, setRows] = useState<ObservationRow[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  const load = () =>
    reconciliationApi
      .needingReview()
      .then((r) => {
        setRows(r);
        setError(null);
      })
      .catch((e) => setError(errorText(e)));

  useEffect(() => {
    void load();
  }, []);

  const reconcile = async (row: ObservationRow) => {
    try {
      await reconciliationApi.reconcile(row.id, row.revision);
      setNotice(`Reconciled: ${row.title}`);
      await load();
    } catch (e) {
      setError(errorText(e));
    }
  };

  return (
    <section aria-label="Reconciliation" style={{ display: "flex", flexDirection: "column", gap: 12, maxWidth: 900 }}>
      <h1 style={{ fontSize: 18, margin: 0 }}>Needs review</h1>
      <div style={{ color: "#a0a7b4", fontSize: 12 }}>
        Observations are flagged here when a clip they point to moves or is deleted. Check the clip, then mark it reconciled.
      </div>
      {error && <p role="alert" style={{ color: "#ff8a80", margin: 0 }}>{error}</p>}
      {notice && <p role="status" style={{ color: "#a0a7b4", margin: 0 }}>{notice}</p>}
      {rows === null ? null : rows.length === 0 ? (
        <p style={{ color: "#a0a7b4", margin: 0 }}>Nothing needs review.</p>
      ) : (
        <ul style={{ margin: 0, paddingLeft: 0, listStyle: "none", display: "flex", flexDirection: "column", gap: 10 }}>
          {rows.map((r) => (
            <li key={r.id} style={{ border: "1px solid #303641", borderRadius: 8, padding: 12 }}>
              <strong>{r.title}</strong>
              <div style={{ color: "#a0a7b4", fontSize: 12 }}>
                {CATEGORY_LABELS[r.category]} · {r.markerIds.length} clip{r.markerIds.length === 1 ? "" : "s"} linked
              </div>
              <div style={{ marginTop: 6 }}>
                <Button variant="primary" onClick={() => reconcile(r)}>Mark reconciled</Button>
              </div>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}
