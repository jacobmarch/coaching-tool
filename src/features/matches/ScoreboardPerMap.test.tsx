import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { MapReply, SessionRow } from "../../services/matchApi";

vi.mock("../../services/matchApi", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../../services/matchApi")>();
  return {
    ...actual,
    matchApi: {
      listSessions: vi.fn(),
      createSession: vi.fn(),
      addMap: vi.fn(),
      setOvertime: vi.fn(),
      mapState: vi.fn(),
      recordRound: vi.fn(),
      correctRound: vi.fn(),
      undo: vi.fn(),
      setRoundDetail: vi.fn(),
    },
  };
});

vi.mock("../../services/scoreboardApi", () => ({
  scoreboardApi: {
    stats: vi.fn(),
    batches: vi.fn(async () => []),
    preview: vi.fn(),
    match: vi.fn(),
    template: vi.fn(async () => ""),
    aliasAdd: vi.fn(),
    commit: vi.fn(),
    undo: vi.fn(),
    totalsCheck: vi.fn(async () => null),
    setCompleted: vi.fn(),
    saveManual: vi.fn(),
  },
}));

vi.mock("../../services/notesApi", () => ({
  notesApi: { backlinks: vi.fn(async () => []) },
}));

vi.mock("../../services/rosterApi", () => ({
  rosterApi: { listPlayers: vi.fn(async () => [{ id: "ply_a", displayName: "Alpha" }]) },
}));

import { matchApi } from "../../services/matchApi";
import { scoreboardApi } from "../../services/scoreboardApi";
import { QuickEntry } from "./QuickEntry";

// eslint-disable-next-line @typescript-eslint/no-explicit-any
const api = matchApi as unknown as Record<string, any>;
// eslint-disable-next-line @typescript-eslint/no-explicit-any
const sb = scoreboardApi as unknown as Record<string, any>;

const session: SessionRow = {
  id: "sea_1",
  name: "Scrim",
  opponent: "Opp",
  kind: "scrim",
  playedOn: "2026-12-28",
  maps: [
    ["map_1", 1, "Ascent"],
    ["map_2", 2, "Bind"],
  ],
  roundsWon: 0,
  roundsLost: 0,
};

function reply(id: string, name: string): MapReply {
  return {
    state: {
      mapId: id,
      mapNo: id === "map_1" ? 1 : 2,
      mapName: name,
      overtime: false,
      overtimeRevision: 1,
      completed: false,
      wins: 0,
      losses: 0,
      nextRound: 1,
      rounds: [],
      canUndo: false,
    },
    newestSeq: null,
    revisions: [],
    details: [],
  };
}

const statsFor: Record<string, unknown[]> = {
  map_1: [{ playerId: "ply_a", player: "Alpha", kills: 10, deaths: 4, assists: 1, roundsPlayed: 13, damage: 2000, combatScore: 250, kastFraction: 0.7, source: "paste", manual: false }],
  map_2: [{ playerId: "ply_a", player: "Alpha", kills: 3, deaths: 9, assists: 0, roundsPlayed: 8, damage: 900, combatScore: 150, kastFraction: 0.5, source: "paste", manual: false }],
};

beforeEach(() => {
  vi.clearAllMocks();
  api.listSessions.mockResolvedValue([session]);
  api.mapState.mockImplementation(async (id: string) => reply(id, id === "map_1" ? "Ascent" : "Bind"));
  sb.stats.mockImplementation(async (id: string) => statsFor[id] ?? []);
  sb.batches.mockResolvedValue([]);
});
afterEach(() => cleanup());

describe("scoreboard per map", () => {
  it("shows each map's own scoreboard and forgets the paste from the other map", async () => {
    sb.preview.mockResolvedValue({
      delimiter: "comma", headers: ["Player", "K"], unmappedHeaders: [], mappedFields: ["Kills"],
      lines: [{ line: 2, player: "Alpha", kills: 99, deaths: null, assists: null, roundsPlayed: null, damage: null, combatScore: null, kastRounds: null, firstKills: null, firstDeaths: null, kastFraction: null }],
      problems: [],
    });
    sb.match.mockResolvedValue([{ status: "matched", playerId: "ply_a", via: "name" }]);

    render(<QuickEntry />);
    fireEvent.click(await screen.findByRole("button", { name: /Scrim/ }));
    fireEvent.click(await screen.findByRole("button", { name: "Map 1: Ascent" }));
    await screen.findByLabelText("Map");
    // Map 1 shows its own totals.
    expect(await screen.findByText("10")).toBeTruthy();

    // Type a paste on map 1 but do not commit it.
    fireEvent.change(screen.getByLabelText("Scoreboard text"), { target: { value: "Player,K\nAlpha,99" } });
    fireEvent.click(screen.getByRole("button", { name: "Preview" }));
    await screen.findByText("Alpha");

    fireEvent.click(screen.getByRole("button", { name: "Map 2: Bind" }));
    await waitFor(() => expect(sb.stats).toHaveBeenCalledWith("map_2"));
    // Map 2 shows only its own numbers, not map 1's.
    expect(await screen.findByText("9")).toBeTruthy();
    expect(screen.queryByText("10")).toBeNull();
    // The paste box and preview belong to map 1 and must not carry over.
    expect((screen.getByLabelText("Scoreboard text") as HTMLTextAreaElement).value).toBe("");
    expect(screen.queryByText(/Imported:/)).toBeNull();
  });
});
