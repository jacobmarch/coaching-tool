import { useEffect, useState } from "react";
import { isWireError } from "../../services/strategyApi";
import { backupApi, type BackupEntry } from "../../services/backupApi";
import { Button } from "../../ui/Button";

const msg = (e: unknown, fallback: string) => (isWireError(e) ? e.message : fallback);

/** Backups are whole-database copies. A restore takes effect the next time the app starts. */
export function BackupPanel({ restoreOnly = false }: { restoreOnly?: boolean } = {}) {
  const [backups, setBackups] = useState<BackupEntry[]>([]);
  const [status, setStatus] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const load = async () => {
    try {
      setBackups(await backupApi.list());
    } catch (e: unknown) {
      setError(msg(e, "Could not list backups."));
    }
  };
  useEffect(() => {
    void load();
  }, []);

  const run = async (fn: () => Promise<void>) => {
    setBusy(true);
    setError(null);
    try {
      await fn();
    } catch (e: unknown) {
      setError(msg(e, "The backup step failed. Nothing was changed."));
    } finally {
      setBusy(false);
    }
  };

  const create = () =>
    run(async () => {
      const made = await backupApi.create();
      setStatus(`Backup saved as ${made.name} (schema ${made.info.schemaVersion}).`);
      await load();
    });

  const restore = (name: string) =>
    run(async () => {
      if (!window.confirm(`Restore ${name}? Changes made after this backup are lost when you restart.`)) return;
      const staged = await backupApi.stageRestore(name);
      const warning = staged.checksumVerified
        ? ""
        : " This backup was made before checksums were recorded, so its contents could not be checked against them. It passed the integrity and schema checks.";
      setStatus(`Restore of ${name} is staged.${warning} Close and reopen the app to apply it. Your current data is kept as a .before-restore copy.`);
    });

  return (
    <section aria-label="Backup and restore" style={{ display: "flex", flexDirection: "column", gap: 12, maxWidth: 760 }}>
      <h1 style={{ fontSize: 18, margin: 0 }}>Backup and restore</h1>
      {!restoreOnly && (
        <>
          <p style={{ margin: 0, color: "#a0a7b4" }}>Backups are stored on this computer only. Nothing is uploaded.</p>
          <div>
            <Button variant="primary" disabled={busy} onClick={() => void create()}>Create backup now</Button>
          </div>
        </>
      )}
      {status && <p role="status">{status}</p>}
      {error && <p role="alert" style={{ color: "#ff8a80" }}>{error}</p>}
      <div aria-label="Backups" style={{ display: "flex", flexDirection: "column", gap: 6 }}>
        {backups.length === 0 && <span style={{ color: "#a0a7b4" }}>No backups yet.</span>}
        {backups.map((b) => (
          <div key={b.name} style={{ display: "flex", gap: 12, alignItems: "center" }}>
            <span style={{ flex: 1 }}>{b.name}</span>
            <span style={{ color: "#a0a7b4" }}>{Math.round(b.bytes / 1024)} KB</span>
            <Button disabled={busy} onClick={() => void restore(b.name)}>Restore</Button>
          </div>
        ))}
      </div>
    </section>
  );
}
