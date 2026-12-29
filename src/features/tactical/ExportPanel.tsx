// Export and import for a strategy (T13). Files go to the app's exports folder and the path is shown.
// Private notes are left out unless the coach ticks the box, and that box applies to the PDF and JSON.
// The PNG is drawn from the board as it is on screen and never contains notes.

import { useMemo, useState } from "react";
import { Button } from "../../ui/Button";
import { exportApi, type ExportedFile } from "../../services/exportApi";
import type { BoardDoc } from "./board";
import { svgToPngBytes } from "./png";
import { notifyStrategiesChanged } from "../../shell/strategyEvents";
import { boardSvg, svgDataUrl } from "./sheet";
import { useSheetImages } from "./boardImages";

function messageOf(e: unknown): string {
  return e && typeof e === "object" && "message" in e ? String((e as { message: unknown }).message) : "The export failed. Nothing was changed.";
}

export function ExportPanel({
  strategyId,
  strategyName,
  doc,
  saved,
}: {
  strategyId: string;
  strategyName: string;
  doc: BoardDoc;
  /** False while the board has unsaved edits. Exports read the saved draft, so they wait. */
  saved: boolean;
}) {
  const [includeNotes, setIncludeNotes] = useState(false);
  const [showTitle, setShowTitle] = useState(true);
  const [showInstructions, setShowInstructions] = useState(false);
  const [instructions, setInstructions] = useState("");
  const [busy, setBusy] = useState<string | null>(null);
  const [result, setResult] = useState<ExportedFile | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [importText, setImportText] = useState("");
  const [importNote, setImportNote] = useState<string | null>(null);
  const [copyNote, setCopyNote] = useState<string | null>(null);

  const { images, ready: imagesReady, error: imageError } = useSheetImages(strategyId, doc);
  const preview = useMemo(
    () => svgDataUrl(boardSvg(doc, { title: strategyName, instructions, showTitle, showInstructions, playheadMs: null, hiddenLayers: [], width: 1920, height: 1080, images })),
    [doc, strategyName, instructions, showTitle, showInstructions, images],
  );

  const run = async (kind: string, task: () => Promise<ExportedFile>) => {
    setBusy(kind);
    setError(null);
    try {
      setResult(await task());
    } catch (e) {
      setError(messageOf(e));
    } finally {
      setBusy(null);
    }
  };

  const sheetSvg = () => boardSvg(doc, { title: strategyName, instructions, showTitle, showInstructions, playheadMs: null, hiddenLayers: [], width: 1920, height: 1080, images });

  const stem = strategyName.trim() || "strategy";
  // Exports wait until every picture is loaded, so a sheet never leaves one out by accident.
  const disabled = !saved || busy !== null || !imagesReady;

  const saveCopy = async (path: string) => {
    setCopyNote(null);
    try {
      const copied = await exportApi.saveCopy(path);
      setCopyNote(copied ? `Copied to ${copied.path}` : "Save cancelled.");
    } catch (e) {
      setCopyNote(messageOf(e));
    }
  };

  const importFile = async () => {
    setImportNote(null);
    try {
      const s = await exportApi.importJson(importText);
      setImportNote(`Imported as "${s.name}"${s.boardImported ? ` with its board (${s.abilities} abilities)` : ""}. Open it from the Playbook list.`);
      setImportText("");
      notifyStrategiesChanged();
    } catch (e) {
      setImportNote(messageOf(e));
    }
  };

  return (
    <section aria-label="Export and import" style={{ display: "flex", flexDirection: "column", gap: 10, border: "1px solid #303641", borderRadius: 8, padding: 12, fontSize: 13 }}>
      <h2 style={{ fontSize: 14, margin: 0 }}>Export</h2>
      <div style={{ display: "flex", gap: 14, flexWrap: "wrap", alignItems: "center" }}>
        <label><input type="checkbox" checked={showTitle} onChange={(e) => setShowTitle(e.target.checked)} /> Title</label>
        <label><input type="checkbox" checked={showInstructions} onChange={(e) => setShowInstructions(e.target.checked)} /> Instructions</label>
        <label><input type="checkbox" checked={includeNotes} onChange={(e) => setIncludeNotes(e.target.checked)} /> Include private notes in PDF and JSON (off by default)</label>
      </div>
      {showInstructions && (
        <label style={{ display: "flex", flexDirection: "column", gap: 4 }}>
          Instructions, one per line (up to six shown)
          <textarea rows={3} value={instructions} onChange={(e) => setInstructions(e.target.value)} style={{ font: "inherit", background: "#20242c", color: "#e8eaed", border: "1px solid #303641", borderRadius: 6, padding: 6 }} />
        </label>
      )}
      <img alt="Sheet preview" src={preview} style={{ width: "100%", maxWidth: 640, aspectRatio: "16 / 9", border: "1px solid #303641", borderRadius: 6 }} />
      {!saved && <p role="status" style={{ margin: 0, color: "#ffb74d" }}>Wait for Saved. Exports read the saved board.</p>}
      <div style={{ display: "flex", gap: 8, flexWrap: "wrap" }}>
        <Button disabled={disabled} onClick={() => run("png", async () => {
          const bytes = await svgToPngBytes(sheetSvg());
          return exportApi.png(stem, Array.from(bytes));
        })}>{busy === "png" ? "Saving PNG…" : "Save PNG (2560×1440)"}</Button>
        <Button disabled={disabled} onClick={() => run("pdf", () => exportApi.pdf(strategyId, includeNotes))}>{busy === "pdf" ? "Saving PDF…" : "Save PDF sheet"}</Button>
        <Button disabled={disabled} onClick={() => run("json", () => exportApi.json(strategyId, includeNotes))}>{busy === "json" ? "Saving JSON…" : "Save JSON"}</Button>
      </div>
      {result && (
        <p role="status" style={{ margin: 0, color: "#a0a7b4", overflowWrap: "anywhere" }}>
          Saved {result.bytes.toLocaleString()} bytes to <code>{result.path}</code>
        </p>
      )}
      {result && (
        <div style={{ display: "flex", gap: 8, alignItems: "center" }}>
          <Button disabled={busy !== null} onClick={() => void saveCopy(result.path)}>Save a copy as…</Button>
          {copyNote && <span role="status" style={{ color: "#a0a7b4", overflowWrap: "anywhere" }}>{copyNote}</span>}
        </div>
      )}
      {error && <p role="alert" style={{ margin: 0, color: "#ff8a80" }}>{error}</p>}
      {imageError && <p role="alert" style={{ margin: 0, color: "#ff8a80" }}>{imageError}</p>}

      <details>
        <summary>Import a strategy file</summary>
        <p style={{ color: "#a0a7b4", margin: "6px 0" }}>Paste the text of a saved JSON export. It becomes a new strategy, and the original is not changed.</p>
        <textarea aria-label="Strategy file text" rows={4} value={importText} onChange={(e) => setImportText(e.target.value)} style={{ width: "100%", font: "inherit", background: "#20242c", color: "#e8eaed", border: "1px solid #303641", borderRadius: 6, padding: 6 }} />
        <div style={{ display: "flex", gap: 8, alignItems: "center", marginTop: 6 }}>
          <Button disabled={importText.trim() === ""} onClick={importFile}>Import as new strategy</Button>
          {importNote && <span role="status" style={{ color: "#a0a7b4" }}>{importNote}</span>}
        </div>
      </details>
    </section>
  );
}
