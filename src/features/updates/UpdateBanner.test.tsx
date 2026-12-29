import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../../services/updateApi", () => ({
  updateApi: { check: vi.fn(), installAndRestart: vi.fn() },
}));

import { updateApi } from "../../services/updateApi";
import { STARTUP_UPDATE_CHECK_DELAY_MS, UpdateBanner } from "./UpdateBanner";

// eslint-disable-next-line @typescript-eslint/no-explicit-any
const api = updateApi as unknown as Record<string, any>;

async function runStartupCheck() {
  await act(async () => {
    vi.advanceTimersByTime(STARTUP_UPDATE_CHECK_DELAY_MS);
  });
}

describe("UpdateBanner", () => {
  beforeEach(() => {
    vi.useFakeTimers();
  });
  afterEach(() => {
    cleanup();
    vi.useRealTimers();
    vi.clearAllMocks();
  });

  it("stays silent when the startup check fails", async () => {
    api.check.mockRejectedValue(new Error("offline"));
    render(<UpdateBanner />);
    await runStartupCheck();
    expect(screen.queryByRole("complementary", { name: "Update available" })).toBeNull();
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("shows a notice and installs only when pressed", async () => {
    api.check.mockResolvedValue({ version: "0.1.42", notes: null });
    api.installAndRestart.mockResolvedValue(undefined);
    render(<UpdateBanner />);
    expect(api.installAndRestart).not.toHaveBeenCalled();
    await runStartupCheck();
    expect(screen.getByText("Version 0.1.42 is ready")).toBeTruthy();
    expect(api.installAndRestart).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: "Install and restart" }));
    await act(async () => {});
    expect(api.installAndRestart).toHaveBeenCalledTimes(1);
  });

  it("can be put away for the session", async () => {
    api.check.mockResolvedValue({ version: "0.1.42", notes: null });
    render(<UpdateBanner />);
    await runStartupCheck();
    fireEvent.click(screen.getByRole("button", { name: "Later" }));
    expect(screen.queryByText("Version 0.1.42 is ready")).toBeNull();
  });
});
