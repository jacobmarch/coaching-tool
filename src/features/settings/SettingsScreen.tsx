import { useEffect, useState } from "react";
import { isWireError } from "../../services/strategyApi";
import { settingsApi, type AppInfo } from "../../services/settingsApi";
import { Button } from "../../ui/Button";
import { UpdatePanel } from "../updates/UpdatePanel";
import { deleteApi } from "../../services/deleteApi";

export function SettingsScreen({ onOpenBackup }: { onOpenBackup?: () => void }) {
  const [info, setInfo] = useState<AppInfo | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [archived, setArchived] = useState<[string, string][]>([]);

  const loadArchived = () =>
    deleteApi
      .archivedStrategies()
      .then(setArchived)
      .catch((e: unknown) => setError(isWireError(e) ? e.message : "Could not load archived strategies."));
  useEffect(() => {
    void loadArchived();
  }, []);

  useEffect(() => {
    settingsApi
      .info()
      .then(setInfo)
      .catch((e: unknown) => setError(isWireError(e) ? e.message : "Could not read the app information."));
  }, []);

  return (
    <div style={{ padding: 16, display: "grid", gap: 14, maxWidth: 820 }}>
      <h2 style={{ margin: 0 }}>Settings</h2>
      {onOpenBackup && (
        <p style={{ margin: 0 }}>
          <Button onClick={onOpenBackup}>Open backups and restore</Button>
        </p>
      )}
      <UpdatePanel />
      {error && <p role="alert" style={{ color: "#ff8a80" }}>{error}</p>}
      {!info && !error && <p style={{ color: "#a0a7b4" }}>Loading…</p>}
      {info && (
        <dl style={{ display: "grid", gridTemplateColumns: "max-content 1fr", gap: "6px 16px", margin: 0 }}>
          <dt>Version</dt>
          <dd style={{ margin: 0 }}>{info.version}</dd>
          <dt>Workspace folder</dt>
          <dd style={{ margin: 0, overflowWrap: "anywhere" }}><code>{info.dataDir}</code></dd>
          <dt>Database file</dt>
          <dd style={{ margin: 0, overflowWrap: "anywhere" }}><code>{info.databaseFile}</code></dd>
          <dt>Exports folder</dt>
          <dd style={{ margin: 0, overflowWrap: "anywhere" }}><code>{info.exportsDir}</code></dd>
        </dl>
      )}
      <section aria-label="Archived strategies" style={{ display: "grid", gap: 6 }}>
        <h3 style={{ margin: 0, color: "#e8eaed", fontSize: 15 }}>Archived strategies</h3>
        {archived.length === 0 && <p style={{ color: "#a0a7b4", margin: 0 }}>None. Archived strategies are hidden from the playbook but kept.</p>}
        {archived.map(([id, name]) => (
          <div key={id} style={{ display: "flex", gap: 8, alignItems: "center" }}>
            <span>{name}</span>
            <Button onClick={() => void deleteApi.restoreStrategy(id).then(loadArchived).catch((e: unknown) => setError(isWireError(e) ? e.message : "Could not restore the strategy."))}>Restore</Button>
          </div>
        ))}
      </section>
      <section style={{ color: "#a0a7b4", lineHeight: 1.5 }}>
        <h3 style={{ margin: "0 0 4px", color: "#e8eaed", fontSize: 15 }}>What is stored locally</h3>
        <p style={{ margin: 0 }}>
          The database, backups and exports are plain files on this computer, and none of them is encrypted by the app.
          A backup is a copy of the database and the pictures attached to strategies. Map files are not imported yet, and
          video is not stored; only video IDs and timestamps are. Exports leave out private notes unless you tick the box, and never include
          players or observations.
        </p>
      </section>
      <section style={{ color: "#a0a7b4" }}>
        <h3 style={{ margin: "0 0 4px", color: "#e8eaed", fontSize: 15 }}>Backups</h3>
        <p style={{ margin: 0 }}>Use "Open backups and restore" above to make a backup or restore one. Restores are checked before they replace the active workspace.</p>
      </section>
    </div>
  );
}
