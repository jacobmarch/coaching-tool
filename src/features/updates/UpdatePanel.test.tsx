import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

vi.mock("../../services/updateApi", () => ({
  updateApi: { check: vi.fn(), installAndRestart: vi.fn() },
}));

import { updateApi } from "../../services/updateApi";
import { UpdatePanel } from "./UpdatePanel";

// eslint-disable-next-line @typescript-eslint/no-explicit-any
const api = updateApi as unknown as Record<string, any>;

describe("UpdatePanel", () => {
  afterEach(() => {
    cleanup();
    vi.clearAllMocks();
  });

  it("reports when this build is current", async () => {
    api.check.mockResolvedValue(null);
    render(<UpdatePanel />);
    fireEvent.click(screen.getByRole("button", { name: "Check for updates" }));
    expect(await screen.findByText("This version is up to date.")).toBeTruthy();
  });

  it("offers a newer version and installs it on request", async () => {
    api.check.mockResolvedValue({ version: "0.2.0", notes: "Strategy fixes" });
    api.installAndRestart.mockResolvedValue(undefined);
    render(<UpdatePanel />);
    fireEvent.click(screen.getByRole("button", { name: "Check for updates" }));
    expect(await screen.findByText("Version 0.2.0 is available.")).toBeTruthy();
    expect(screen.getByText("Strategy fixes")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Install and restart" }));
    expect(await screen.findByText("Installing…")).toBeTruthy();
    expect(api.installAndRestart).toHaveBeenCalledTimes(1);
  });

  it("shows a plain error when the check fails", async () => {
    api.check.mockRejectedValue(new Error("network unreachable"));
    render(<UpdatePanel />);
    fireEvent.click(screen.getByRole("button", { name: "Check for updates" }));
    expect(await screen.findByRole("alert")).toBeTruthy();
    expect(screen.getByRole("alert").textContent).toContain("network unreachable");
  });
});
