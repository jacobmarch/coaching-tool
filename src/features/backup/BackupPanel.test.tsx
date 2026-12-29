import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../../services/backupApi", () => ({
  backupApi: { list: vi.fn(), create: vi.fn(), stageRestore: vi.fn() },
}));

import { backupApi } from "../../services/backupApi";
import { BackupPanel } from "./BackupPanel";

// eslint-disable-next-line @typescript-eslint/no-explicit-any
const api = backupApi as unknown as Record<string, any>;

describe("BackupPanel", () => {
  beforeEach(() => {
    api.list.mockResolvedValue([{ name: "coach-1.sqlite3", bytes: 2048, modifiedUnix: 1 }]);
  });
  afterEach(() => {
    cleanup();
    vi.restoreAllMocks();
  });

  it("creates a backup and lists it", async () => {
    api.create.mockResolvedValue({ name: "coach-2.sqlite3", info: { schemaVersion: 5, bytes: 10 } });
    render(<BackupPanel />);
    expect(await screen.findByText("coach-1.sqlite3")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Create backup now" }));
    expect(await screen.findByText(/Backup saved as coach-2.sqlite3/)).toBeTruthy();
    expect(api.create).toHaveBeenCalledTimes(1);
  });

  it("stages a restore only after confirmation and says a restart is needed", async () => {
    vi.spyOn(window, "confirm").mockReturnValue(true);
    api.stageRestore.mockResolvedValue({ info: { schemaVersion: 5, bytes: 10 }, checksumVerified: true });
    render(<BackupPanel />);
    fireEvent.click(await screen.findByRole("button", { name: "Restore" }));
    await waitFor(() => expect(api.stageRestore).toHaveBeenCalledWith("coach-1.sqlite3"));
    expect(await screen.findByText(/staged. Close and reopen/)).toBeTruthy();
  });

  it("does nothing when the restore is cancelled", async () => {
    vi.spyOn(window, "confirm").mockReturnValue(false);
    render(<BackupPanel />);
    fireEvent.click(await screen.findByRole("button", { name: "Restore" }));
    expect(api.stageRestore).not.toHaveBeenCalled();
  });
});
