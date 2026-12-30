import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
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
    stats: vi.fn(async () => []),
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
  rosterApi: { listPlayers: vi.fn(async () => []) },
}));

import { matchApi } from "../../services/matchApi";
import { QuickEntry, RECORD_GUARD_MS } from "./QuickEntry";
import { pickOption } from "../../testing/pickOption";

// eslint-disable-next-line @typescript-eslint/no-explicit-any
const api = matchApi as unknown as Record<string, any>;

const session: SessionRow = {
  id: "sea_1",
  name: "Scrim",
  opponent: "Opp",
  kind: "scrim",
  playedOn: "2026-12-28",
  maps: [["map_1", 1, "Ascent"]],
  roundsWon: 0,
  roundsLost: 0,
};

function reply(over: Partial<MapReply["state"]> = {}, extra: Partial<MapReply> = {}): MapReply {
  return {
    state: {
      mapId: "map_1",
      mapNo: 1,
      mapName: "Ascent",
      overtime: false,
      overtimeRevision: 1,
      completed: false,
      wins: 0,
      losses: 0,
      nextRound: 1,
      rounds: [],
      canUndo: false,
      ...over,
    },
    newestSeq: null,
    revisions: [],
    details: [],
    ...extra,
  };
}

async function openMap() {
  render(<QuickEntry />);
  await waitFor(() => expect(api.listSessions).toHaveBeenCalled());
  fireEvent.click(await screen.findByRole("button", { name: /Scrim/ }));
  fireEvent.click(await screen.findByRole("button", { name: "Map 1: Ascent" }));
  await screen.findByLabelText("Map");
}

describe("QuickEntry", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    api.listSessions.mockResolvedValue([session]);
    api.mapState.mockResolvedValue(reply());
  });
  afterEach(() => {
    cleanup();
    vi.restoreAllMocks();
  });

  it("records a win as round 1 with a fresh opId", async () => {
    api.recordRound.mockResolvedValue(reply({ wins: 1, nextRound: 2 }));
    await openMap();
    fireEvent.click(screen.getByRole("button", { name: /Win round/ }));
    await waitFor(() => expect(api.recordRound).toHaveBeenCalledTimes(1));
    const [mapId, opId, roundNo, outcome] = api.recordRound.mock.calls[0];
    expect(mapId).toBe("map_1");
    expect(opId).toMatch(/^op-/);
    expect(roundNo).toBe(1);
    expect(outcome).toBe("win");
    expect(await screen.findByText("1 – 0")).toBeTruthy();
  });

  it("ignores a second press while the first is still saving", async () => {
    let finish!: (r: MapReply) => void;
    api.recordRound.mockReturnValue(new Promise<MapReply>((res) => (finish = res)));
    await openMap();
    const win = screen.getByRole("button", { name: /Win round/ });
    fireEvent.click(win);
    fireEvent.click(win);
    expect(api.recordRound).toHaveBeenCalledTimes(1);
    await act(async () => finish(reply({ wins: 1, nextRound: 2 })));
  });

  it("counts a rapid double press once, then accepts a press after the guard window", async () => {
    const now = vi.spyOn(Date, "now");
    now.mockReturnValue(10_000);
    api.recordRound.mockResolvedValue(reply({ wins: 1, nextRound: 2 }));
    await openMap();
    const win = screen.getByRole("button", { name: /Win round/ });
    fireEvent.click(win);
    await waitFor(() => expect(api.recordRound).toHaveBeenCalledTimes(1));
    now.mockReturnValue(10_000 + RECORD_GUARD_MS - 1);
    fireEvent.click(win);
    expect(api.recordRound).toHaveBeenCalledTimes(1);
    expect(await screen.findByRole("status")).toBeTruthy();
    now.mockReturnValue(10_000 + RECORD_GUARD_MS + 1);
    api.recordRound.mockResolvedValue(reply({ wins: 2, nextRound: 3 }));
    fireEvent.click(win);
    await waitFor(() => expect(api.recordRound).toHaveBeenCalledTimes(2));
    now.mockRestore();
  });

  it("uses W and L keys and ignores them while typing in a field", async () => {
    api.recordRound.mockResolvedValue(reply({ losses: 1, nextRound: 2 }));
    await openMap();
    // The key listener is bound in an effect; flush it before the key is pressed.
    await act(async () => {});
    fireEvent.keyDown(window, { key: "l" });
    await waitFor(() => expect(api.recordRound).toHaveBeenCalledTimes(1));
    expect(api.recordRound.mock.calls[0][3]).toBe("loss");

    const field = document.createElement("input");
    document.body.appendChild(field);
    fireEvent.keyDown(field, { key: "w" });
    expect(api.recordRound).toHaveBeenCalledTimes(1);
    field.remove();
  });

  it("undoes using newestSeq from the last reply", async () => {
    api.mapState.mockResolvedValue(reply({ wins: 1, nextRound: 2, rounds: [[1, "win"]], canUndo: true }, { newestSeq: 7, revisions: [[1, 3]] }));
    api.undo.mockResolvedValue(reply());
    await openMap();
    fireEvent.click(await screen.findByRole("button", { name: /Undo last/ }));
    await waitFor(() => expect(api.undo).toHaveBeenCalledWith("map_1", 7));
  });

  it("corrects a clicked round with its stored revision", async () => {
    api.mapState.mockResolvedValue(reply({ wins: 1, nextRound: 2, rounds: [[1, "win"]] }, { newestSeq: 7, revisions: [[1, 3]] }));
    api.correctRound.mockResolvedValue(reply({ losses: 1, nextRound: 2, rounds: [[1, "loss"]] }));
    await openMap();
    fireEvent.click(await screen.findByRole("button", { name: /Round 1: won/ }));
    expect(api.correctRound).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: "Change to loss for round 1" }));
    await waitFor(() => expect(api.correctRound).toHaveBeenCalledTimes(1));
    const [mapId, , roundNo, outcome, rev] = api.correctRound.mock.calls[0];
    expect([mapId, roundNo, outcome, rev]).toEqual(["map_1", 1, "loss", 3]);
  });

  it("resumes the stored score when a map is opened", async () => {
    api.mapState.mockResolvedValue(reply({ wins: 7, losses: 2, nextRound: 10 }));
    await openMap();
    expect(await screen.findByText("7 – 2")).toBeTruthy();
    expect(screen.getByText("Next round 10")).toBeTruthy();
  });

  it("shows an error and reloads when a save fails", async () => {
    api.recordRound.mockRejectedValue(new Error("boom"));
    await openMap();
    fireEvent.click(screen.getByRole("button", { name: /Win round/ }));
    expect(await screen.findByRole("alert")).toBeTruthy();
    await waitFor(() => expect(api.mapState).toHaveBeenCalledTimes(2));
  });

  it("saves optional side and reason for a round with its revision, leaving quick entry as W or L", async () => {
    api.mapState.mockResolvedValue(reply({ wins: 1, nextRound: 2, rounds: [[1, "win"]] }, { newestSeq: 7, revisions: [[1, 3]], details: [{ roundNo: 1, side: null, reason: null, economyOurs: null, economyTheirs: null, plant: null, defuse: null, mistakeTags: [], note: null, revision: 3, openingDuel: null, communication: null, execution: null, heroOurs: null, heroTheirs: null }] }));
    api.setRoundDetail.mockResolvedValue({ roundNo: 1, side: "attack", reason: "spike_defused", revision: 4 });
    await openMap();
    fireEvent.click(await screen.findByText(/Round detail \(optional\)/));
    await pickOption("Side", "attack");
    await pickOption("Outcome reason", "spike_defused");
    fireEvent.click(screen.getByRole("button", { name: "Save detail" }));
    await waitFor(() => expect(api.setRoundDetail).toHaveBeenCalledTimes(1));
    const [mapId, roundNo, rev, input] = api.setRoundDetail.mock.calls[0];
    expect([mapId, roundNo, rev]).toEqual(["map_1", 1, 3]);
    expect(input).toMatchObject({ side: "attack", reason: "spike_defused", mistakeTags: [], openingDuel: null });
    expect(api.recordRound).not.toHaveBeenCalled();
  });
});
