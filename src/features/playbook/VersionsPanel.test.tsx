import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

vi.mock("../../services/strategyApi", () => ({
  isWireError: () => false,
  strategyApi: {
    versions: vi.fn().mockResolvedValue([{ id: "ver_1", versionNo: 1, label: "after scrim", publishedAtMs: 0 }]),
    publish: vi.fn().mockResolvedValue({ id: "ver_2", versionNo: 2, label: "", publishedAtMs: 0 }),
    restoreVersion: vi.fn(),
  },
}));

import { strategyApi } from "../../services/strategyApi";
import { VersionsPanel } from "./VersionsPanel";

// eslint-disable-next-line @typescript-eslint/no-explicit-any
const api = strategyApi as unknown as Record<string, any>;

describe("VersionsPanel", () => {
  afterEach(() => {
    cleanup();
    vi.clearAllMocks();
  });

  it("lists published versions and publishes with the saved revision", async () => {
    render(<VersionsPanel strategyId="str_x" revision={4} canPublish onRestored={() => {}} />);
    expect(await screen.findByText(/v1 · after scrim/)).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Publish version" }));
    await waitFor(() => expect(api.publish).toHaveBeenCalledWith("str_x", 4, ""));
  });

  it("does not publish while the draft is unsaved", async () => {
    render(<VersionsPanel strategyId="str_x" revision={4} canPublish={false} onRestored={() => {}} />);
    await screen.findByText(/v1 · after scrim/);
    expect((screen.getByRole("button", { name: "Publish version" }) as HTMLButtonElement).disabled).toBe(true);
  });

  it("restores as a new draft and tells the editor the new revision", async () => {
    vi.spyOn(window, "confirm").mockReturnValue(true);
    api.restoreVersion.mockResolvedValue({ revision: 5 });
    const onRestored = vi.fn();
    render(<VersionsPanel strategyId="str_x" revision={4} canPublish onRestored={onRestored} />);
    fireEvent.click(await screen.findByRole("button", { name: "Restore as draft" }));
    await waitFor(() => expect(onRestored).toHaveBeenCalledWith(5));
    expect(api.restoreVersion).toHaveBeenCalledWith("str_x", "ver_1", 4);
  });
});
