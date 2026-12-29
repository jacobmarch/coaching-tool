import type { StartupFailure } from "../../services/startupApi";
import { BackupPanel } from "./BackupPanel";

/**
 * Shown instead of the workspace when it could not open. The data file was not changed. The
 * user can restore a backup, which takes effect on the next start.
 */
export function RecoveryScreen({ failure }: { failure: StartupFailure }) {
  return (
    <main aria-label="Recovery" style={{ padding: 24, display: "flex", flexDirection: "column", gap: 16, maxWidth: 820 }}>
      <h1 style={{ fontSize: 20, margin: 0 }}>The workspace could not open</h1>
      <p role="alert" style={{ color: "#ff8a80", margin: 0 }}>{failure.message}</p>
      <p style={{ margin: 0 }}>
        Your data was not changed. The file is at <code>{failure.dataPath}</code>.
      </p>
      {failure.snapshotPath && (
        <p style={{ margin: 0 }}>
          A copy taken before the upgrade is at <code>{failure.snapshotPath}</code>.
        </p>
      )}
      <p style={{ margin: 0, color: "#a0a7b4" }}>
        You can restore a backup below. The restore takes effect when you close and reopen the app.
      </p>
      <BackupPanel restoreOnly />
    </main>
  );
}
