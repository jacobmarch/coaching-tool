import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

vi.mock("../../services/compApi", () => ({
  compApi: { importAgents: vi.fn(), renameAgent: vi.fn() },
}));

import { compApi } from "../../services/compApi";
import { AgentImport } from "./AgentImport";

// eslint-disable-next-line @typescript-eslint/no-explicit-any
const api = compApi as unknown as Record<string, any>;

describe("AgentImport", () => {
  afterEach(() => {
    cleanup();
    vi.clearAllMocks();
  });

  it("shows what was added and why lines were rejected, and refreshes the catalog", async () => {
    api.importAgents.mockResolvedValue({
      added: ["Synthetic Zed"],
      rejected: [{ line: 2, reason: "role must be duelist, initiator, controller or sentinel" }],
    });
    const onImported = vi.fn();
    render(<AgentImport agents={[]} onImported={onImported} />);
    fireEvent.change(screen.getByLabelText("Agent lines"), {
      target: { value: "Synthetic Zed | duelist | 9.10 | coach | low\nBad | flyer | 9.10 | x | low" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Import agents" }));
    expect(await screen.findByText(/Added 1: Synthetic Zed/)).toBeTruthy();
    expect(screen.getByText(/Line 2: role must be/)).toBeTruthy();
    await waitFor(() => expect(onImported).toHaveBeenCalledTimes(1));
  });

  it("keeps the text and does not refresh when nothing was added", async () => {
    api.importAgents.mockResolvedValue({ added: [], rejected: [{ line: 1, reason: "expected five fields" }] });
    const onImported = vi.fn();
    render(<AgentImport agents={[]} onImported={onImported} />);
    fireEvent.change(screen.getByLabelText("Agent lines"), { target: { value: "oops" } });
    fireEvent.click(screen.getByRole("button", { name: "Import agents" }));
    expect(await screen.findByText(/Added 0/)).toBeTruthy();
    expect((screen.getByLabelText("Agent lines") as HTMLTextAreaElement).value).toBe("oops");
    expect(onImported).not.toHaveBeenCalled();
  });
});
