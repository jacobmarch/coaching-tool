import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

vi.mock("../../services/backupApi", () => ({
  backupApi: { list: vi.fn().mockResolvedValue([]), create: vi.fn(), stageRestore: vi.fn() },
}));

import { RecoveryScreen } from "./RecoveryScreen";

describe("RecoveryScreen", () => {
  afterEach(() => cleanup());

  it("says what happened, that data is intact, and where the snapshot is", async () => {
    render(
      <RecoveryScreen
        failure={{
          message: "migration to schema version 5 failed and was rolled back",
          dataPath: "/data/workspace.sqlite3",
          snapshotPath: "/data/workspace.before-migration-v4.sqlite3",
        }}
      />,
    );
    expect(screen.getByText(/rolled back/)).toBeTruthy();
    expect(screen.getByText(/Your data was not changed/)).toBeTruthy();
    expect(screen.getByText("/data/workspace.before-migration-v4.sqlite3")).toBeTruthy();
    // Restore is offered; creating a backup is not, because no database is open.
    expect(screen.queryByRole("button", { name: "Create backup now" })).toBeNull();
    expect(await screen.findByText("No backups yet.")).toBeTruthy();
  });
});
