import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../../services/scoreboardApi", () => ({
  scoreboardApi: {
    stats: vi.fn(),
    batches: vi.fn(),
    preview: vi.fn(),
    match: vi.fn(),
    template: vi.fn(async () => ""),
    aliasAdd: vi.fn(async () => undefined),
    commit: vi.fn(),
    undo: vi.fn(),
    totalsCheck: vi.fn(async () => null),
    setCompleted: vi.fn(async () => undefined),
    saveManual: vi.fn(async () => undefined),
  },
}));
vi.mock("../../services/rosterApi", () => ({
  rosterApi: { listPlayers: vi.fn(async () => [{ id: "ply_a", displayName: "Alpha" }]) },
}));

import { scoreboardApi } from "../../services/scoreboardApi";
import { ScoreboardPanel } from "./ScoreboardPanel";

// eslint-disable-next-line @typescript-eslint/no-explicit-any
const api = scoreboardApi as unknown as Record<string, any>;

const line = (player: string, kills: number | null) => ({
  line: 2, player, kills, deaths: null, assists: null, roundsPlayed: null, damage: null,
  combatScore: null, kastRounds: null, firstKills: null, firstDeaths: null, kastFraction: null,
});

beforeEach(() => {
  vi.clearAllMocks();
  api.stats.mockResolvedValue([]);
  api.batches.mockResolvedValue([]);
});
afterEach(() => cleanup());

async function pasteAndPreview(text: string) {
  render(<ScoreboardPanel mapId="map_1" recorded={[1, 0]} completed={false} onChanged={() => {}} />);
  await waitFor(() => expect(api.stats).toHaveBeenCalled());
  fireEvent.change(screen.getByLabelText("Scoreboard text"), { target: { value: text } });
  fireEvent.click(screen.getByRole("button", { name: "Preview" }));
}

describe("ScoreboardPanel", () => {
  it("shows problems with their line numbers and commits nothing on preview", async () => {
    api.preview.mockResolvedValue({
      delimiter: "comma", headers: ["Player", "K"], unmappedHeaders: [], mappedFields: ["Kills"],
      lines: [line("Alpha", 4)],
      problems: [{ line: 3, column: "K", message: "'x' is not a whole number of zero or more" }],
    });
    api.match.mockResolvedValue([{ status: "matched", playerId: "ply_a", via: "name" }]);
    await pasteAndPreview("Player,K\nAlpha,4\nBravo,x\n");
    expect(await screen.findByText(/Line 3 \(K\)/)).toBeTruthy();
    expect(api.commit).not.toHaveBeenCalled();
  });

  it("asks before replacing a hand-corrected value and writes only after the coach accepts", async () => {
    api.preview.mockResolvedValue({
      delimiter: "comma", headers: ["Player", "K"], unmappedHeaders: [], mappedFields: ["Kills"],
      lines: [line("Alpha", 14)], problems: [],
    });
    api.match.mockResolvedValue([{ status: "matched", playerId: "ply_a", via: "name" }]);
    api.commit.mockResolvedValueOnce({
      batchId: null, alreadyImported: false, added: 0, updated: 0, unchanged: 0,
      conflicts: [{ playerId: "ply_a", field: "kills", current: "12", incoming: "14" }],
    });
    await pasteAndPreview("Player,K\nAlpha,14\n");
    fireEvent.click(await screen.findByRole("button", { name: "Commit scoreboard" }));
    expect(await screen.findByText(/Hand corrections would be replaced/)).toBeTruthy();
    expect(screen.getByText(/kills: stored 12, paste says 14/)).toBeTruthy();
    expect(api.commit).toHaveBeenLastCalledWith("map_1", expect.any(Array), false);

    api.commit.mockResolvedValueOnce({
      batchId: "sbb_1", alreadyImported: false, added: 0, updated: 1, unchanged: 0, conflicts: [],
    });
    fireEvent.click(screen.getByRole("button", { name: "Replace these with the pasted values" }));
    await waitFor(() => expect(api.commit).toHaveBeenLastCalledWith("map_1", expect.any(Array), true));
  });

  it("says an identical paste is already imported and adds nothing", async () => {
    api.preview.mockResolvedValue({
      delimiter: "comma", headers: ["Player", "K"], unmappedHeaders: [], mappedFields: ["Kills"],
      lines: [line("Alpha", 14)], problems: [],
    });
    api.match.mockResolvedValue([{ status: "matched", playerId: "ply_a", via: "name" }]);
    api.commit.mockResolvedValue({
      batchId: null, alreadyImported: true, added: 0, updated: 0, unchanged: 1, conflicts: [],
    });
    await pasteAndPreview("Player,K\nAlpha,14\n");
    fireEvent.click(await screen.findByRole("button", { name: "Commit scoreboard" }));
    expect(await screen.findByText(/already imported. Nothing was added/)).toBeTruthy();
  });
});

describe("ScoreboardPanel keyboard grid", () => {
  it("builds the same tab-separated text as the paste box and previews it", async () => {
    api.preview.mockResolvedValue({
      delimiter: "tab", headers: [], unmappedHeaders: [], mappedFields: [], lines: [], problems: [],
    });
    api.match.mockResolvedValue([]);
    render(<ScoreboardPanel mapId="map_1" recorded={[1, 0]} completed={false} onChanged={() => {}} />);
    await waitFor(() => expect(api.stats).toHaveBeenCalled());
    fireEvent.click(screen.getByRole("button", { name: "Enter with the keyboard grid" }));
    fireEvent.change(screen.getByLabelText("Player row 1"), { target: { value: "Alpha" } });
    fireEvent.change(screen.getByLabelText("Kills row 1"), { target: { value: "14" } });
    fireEvent.change(screen.getByLabelText("Deaths row 1"), { target: { value: "0" } });
    fireEvent.click(screen.getByRole("button", { name: "Preview grid" }));
    await waitFor(() => expect(api.preview).toHaveBeenCalled());
    const sent = api.preview.mock.calls[0][0] as string;
    const [header = "", row = ""] = sent.split("\n");
    expect(header.startsWith("Player\tKills\tDeaths")).toBe(true);
    expect(row.startsWith("Alpha\t14\t0\t")).toBe(true);
  });
});
