import { useEffect, useState } from "react";

type Parts = { compositionName: string | null; compositionRecorded: boolean; calibrationRecorded: boolean; abilityCount: number | null; boardRecorded: boolean };

/** One line per part. A part that was not recorded says so; it is never filled from the draft. */
export function describeParts(p: Parts): string[] {
  return [
    p.compositionRecorded ? `Composition: ${p.compositionName ?? "unnamed"}` : "Composition: not recorded",
    p.calibrationRecorded ? "Map calibration: recorded" : "Map calibration: not recorded",
    p.abilityCount === null ? "Ability definitions: not recorded" : `Ability definitions: ${p.abilityCount}`,
    p.boardRecorded ? "Board: recorded" : "Board: none in this version",
  ];
}
import { isWireError, strategyApi } from "../../services/strategyApi";
import { Button } from "../../ui/Button";
import { formatMs } from "../../ui/format";

type Version = { id: string; versionNo: number; label: string; publishedAtMs: number };

/**
 * Published versions of a strategy. Publishing freezes the saved draft and its board. Restoring a
 * version copies it back into the draft as a new edit; no published version changes.
 */
export function VersionsPanel({
  strategyId,
  revision,
  canPublish,
  onRestored,
}: {
  strategyId: string;
  revision: number;
  canPublish: boolean;
  onRestored: (revision: number) => void;
}) {
  const [versions, setVersions] = useState<Version[]>([]);
  const [label, setLabel] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const load = async () => {
    try {
      setVersions(await strategyApi.versions(strategyId));
    } catch (e: unknown) {
      setError(isWireError(e) ? e.message : "Versions could not be loaded.");
    }
  };
  useEffect(() => {
    void load();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [strategyId]);

  const run = async (fn: () => Promise<void>, fallback: string) => {
    setBusy(true);
    setError(null);
    try {
      await fn();
    } catch (e: unknown) {
      setError(isWireError(e) ? e.message : fallback);
    } finally {
      setBusy(false);
    }
  };

  const [openParts, setOpenParts] = useState<Record<string, Parts | undefined>>({});
  const toggleParts = (v: Version) =>
    run(async () => {
      if (openParts[v.id]) {
        setOpenParts((o) => ({ ...o, [v.id]: undefined }));
        return;
      }
      const parts = await strategyApi.versionParts(v.id);
      setOpenParts((o) => ({ ...o, [v.id]: parts }));
    }, "The version's parts could not be read.");

  const publish = () =>
    run(async () => {
      await strategyApi.publish(strategyId, revision, label);
      setLabel("");
      await load();
    }, "The version could not be published. Nothing changed.");

  const restore = (v: Version) =>
    run(async () => {
      if (!window.confirm(`Restore version ${v.versionNo} into the draft? The draft's current text is replaced. Published versions are kept.`)) return;
      const restored = await strategyApi.restoreVersion(strategyId, v.id, revision);
      onRestored(restored.revision);
      await load();
    }, "The version could not be restored. Nothing changed.");

  return (
    <section aria-label="Versions" style={{ display: "flex", flexDirection: "column", gap: 8, marginTop: 16 }}>
      <h2 style={{ fontSize: 15, margin: 0 }}>Published versions</h2>
      <p style={{ margin: 0, color: "#a0a7b4", fontSize: 12 }}>
        Publishing freezes the saved draft and its board. Editing the draft never changes a published version.
      </p>
      <div style={{ display: "flex", gap: 6 }}>
        <input aria-label="Version label" placeholder="Label, e.g. after the scrim" value={label} onChange={(e) => setLabel(e.target.value)} />
        <Button variant="primary" disabled={busy || !canPublish} onClick={() => void publish()}>Publish version</Button>
      </div>
      {!canPublish && <span style={{ color: "#a0a7b4", fontSize: 12 }}>Wait for the draft to save before publishing.</span>}
      {error && <p role="alert" style={{ color: "#ff8a80", margin: 0 }}>{error}</p>}
      {versions.length === 0 && <span style={{ color: "#a0a7b4" }}>No published versions yet.</span>}
      <ul aria-label="Version list" style={{ listStyle: "none", padding: 0, margin: 0, display: "flex", flexDirection: "column", gap: 4 }}>
        {versions.map((v) => (
          <li key={v.id} style={{ display: "flex", gap: 8, alignItems: "center" }}>
            <span style={{ flex: 1 }}>v{v.versionNo}{v.label ? ` · ${v.label}` : ""}</span>
            <span style={{ color: "#a0a7b4", fontSize: 12 }}>{formatMs(v.publishedAtMs)}</span>
            <Button disabled={busy} onClick={() => void restore(v)}>Restore as draft</Button>
            <Button disabled={busy} onClick={() => void toggleParts(v)} aria-expanded={!!openParts[v.id]}>What it holds</Button>
            {openParts[v.id] && (
              <ul aria-label={`Parts of version ${v.versionNo}`} style={{ listStyle: "none", padding: 0, margin: 0, fontSize: 12, color: "#a0a7b4" }}>
                {describeParts(openParts[v.id]!).map((line) => <li key={line}>{line}</li>)}
              </ul>
            )}
          </li>
        ))}
      </ul>
    </section>
  );
}
