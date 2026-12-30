import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { MapReply, SessionRow } from "../../services/matchApi";

vi.mock("../../services/matchApi", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../../services/matchApi")>();
  return {
    ...actual,
    matchApi: { listSessions: vi.fn(), mapState: vi.fn(), createSession: vi.fn(), addMap: vi.fn(), setOvertime: vi.fn(), recordRound: vi.fn(), correctRound: vi.fn(), undo: vi.fn(), setRoundDetail: vi.fn() },
  };
});
vi.mock("../../services/scoreboardApi", () => ({
  scoreboardApi: { stats: vi.fn(async () => []), batches: vi.fn(async () => []), preview: vi.fn(), match: vi.fn(), template: vi.fn(async () => ""), aliasAdd: vi.fn(), commit: vi.fn(), undo: vi.fn(), totalsCheck: vi.fn(async () => null), setCompleted: vi.fn(), saveManual: vi.fn() },
}));
vi.mock("../../services/notesApi", () => ({ notesApi: { backlinks: vi.fn(async () => []) } }));
vi.mock("../../services/rosterApi", () => ({ rosterApi: { listPlayers: vi.fn(async () => []) } }));

import { matchApi } from "../../services/matchApi";
import { QuickEntry } from "./QuickEntry";
// eslint-disable-next-line @typescript-eslint/no-explicit-any
const api = matchApi as unknown as Record<string, any>;

const sessionOne: SessionRow = { id: "sea_A", name: "Alpha", opponent: "X", kind: "scrim", playedOn: "2026-12-28", maps: [["map_1", 1, "Ascent"]], roundsWon: 0, roundsLost: 0 };

function detail(roundNo: number, revision: number, note: string | null = null) {
  return { roundNo, side: null, reason: null, economyOurs: null, economyTheirs: null, plant: null, defuse: null, mistakeTags: [], note, revision, openingDuel: null, communication: null, execution: null, heroOurs: null, heroTheirs: null };
}

describe("QuickEntry round notes", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    api.listSessions.mockResolvedValue([sessionOne]);
    api.mapState.mockResolvedValue({
      state: { mapId: "map_1", mapNo: 1, mapName: "Ascent", overtime: false, overtimeRevision: 1, completed: false, wins: 1, losses: 0, nextRound: 2, rounds: [[1, "win"]], canUndo: true },
      newestSeq: 1, revisions: [[1, 1]], details: [detail(1, 4)],
    } satisfies MapReply);
    api.setRoundDetail.mockResolvedValue(detail(1, 5, "Pushed A"));
  });
  afterEach(() => cleanup());

  it("saves the note for the latest round with its revision when the box loses focus", async () => {
    render(<QuickEntry />);
    fireEvent.click(await screen.findByRole("button", { name: /Alpha/ }));
    fireEvent.click(await screen.findByRole("button", { name: /Map 1: Ascent/ }));
    const box = await screen.findByLabelText("Note for round");
    fireEvent.change(box, { target: { value: "Pushed A" } });
    fireEvent.blur(box);
    await waitFor(() => expect(api.setRoundDetail).toHaveBeenCalledTimes(1));
    const [mapId, roundNo, rev, input] = api.setRoundDetail.mock.calls[0];
    expect([mapId, roundNo, rev]).toEqual(["map_1", 1, 4]);
    expect(input).toMatchObject({ note: "Pushed A", side: null, mistakeTags: [] });
    expect(await screen.findByText("Saved")).toBeTruthy();
  });

  it("does not save when the note is unchanged", async () => {
    render(<QuickEntry />);
    fireEvent.click(await screen.findByRole("button", { name: /Alpha/ }));
    fireEvent.click(await screen.findByRole("button", { name: /Map 1: Ascent/ }));
    fireEvent.blur(await screen.findByLabelText("Note for round"));
    expect(api.setRoundDetail).not.toHaveBeenCalled();
  });
});
