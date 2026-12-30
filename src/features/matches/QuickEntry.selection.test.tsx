import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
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

const alpha: SessionRow = { id: "sea_A", name: "Alpha", opponent: "X", kind: "scrim", playedOn: "2026-12-28", maps: [["map_1", 1, "Ascent"]], roundsWon: 0, roundsLost: 0 };
const bravo: SessionRow = { id: "sea_B", name: "Bravo", opponent: "Y", kind: "scrim", playedOn: "2026-12-29", maps: [["map_2", 1, "Bind"]], roundsWon: 0, roundsLost: 0 };

function reply(mapId: string, mapName: string, over: Partial<MapReply["state"]> = {}, extra: Partial<MapReply> = {}): MapReply {
  return {
    state: { mapId, mapNo: 1, mapName, overtime: false, overtimeRevision: 1, completed: false, wins: 0, losses: 0, nextRound: 1, rounds: [], canUndo: false, ...over },
    newestSeq: null,
    revisions: [],
    details: [],
    ...extra,
  };
}

const mapHeader = () => screen.queryByLabelText("Map")?.querySelector("h2")?.textContent ?? null;

describe("QuickEntry map and session selection", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    api.listSessions.mockResolvedValue([alpha, bravo]);
    api.mapState.mockImplementation(async (id: string) => (id === "map_2" ? reply("map_2", "Bind") : reply("map_1", "Ascent")));
  });
  afterEach(() => cleanup());

  it("moves the highlighted map when another session is picked", async () => {
    render(<QuickEntry />);
    fireEvent.click(await screen.findByRole("button", { name: /Alpha/ }));
    fireEvent.click(await screen.findByRole("button", { name: /Map 1: Ascent/ }));
    await waitFor(() => expect(mapHeader()).toBe("Alpha · Ascent"));

    fireEvent.click(screen.getByRole("button", { name: /Bravo/ }));
    // The open map belongs to Alpha, so it closes and nothing stays highlighted.
    await waitFor(() => expect(mapHeader()).toBeNull());
    expect(screen.getByRole("button", { name: /Bravo/ }).getAttribute("aria-pressed")).toBe("true");
    expect(screen.getByRole("button", { name: /Map 1: Bind/ }).getAttribute("aria-pressed")).toBe("false");

    fireEvent.click(screen.getByRole("button", { name: /Map 1: Bind/ }));
    await waitFor(() => expect(mapHeader()).toBe("Bravo · Bind"));
    expect(screen.getByRole("button", { name: /Map 1: Bind/ }).getAttribute("aria-pressed")).toBe("true");
  });

  it("switches between maps in the same session and lets the coach close the open map", async () => {
    const second: SessionRow = { ...alpha, maps: [["map_1", 1, "Ascent"], ["map_2", 2, "Bind"]] };
    api.listSessions.mockResolvedValue([second]);
    render(<QuickEntry />);
    fireEvent.click(await screen.findByRole("button", { name: /Alpha/ }));
    fireEvent.click(await screen.findByRole("button", { name: /Map 1: Ascent/ }));
    await waitFor(() => expect(mapHeader()).toBe("Alpha · Ascent"));
    fireEvent.click(screen.getByRole("button", { name: /Map 2: Bind/ }));
    await waitFor(() => expect(mapHeader()).toBe("Alpha · Bind"));
    expect(screen.getByRole("button", { name: /Map 1: Ascent/ }).getAttribute("aria-pressed")).toBe("false");

    fireEvent.click(screen.getByRole("button", { name: "Close map" }));
    expect(mapHeader()).toBeNull();
    expect(screen.getByRole("button", { name: /Map 2: Bind/ }).getAttribute("aria-pressed")).toBe("false");
  });

  it("does not let a save that finishes after a map switch overwrite the new map", async () => {
    let finish!: (r: MapReply) => void;
    api.recordRound.mockReturnValue(new Promise<MapReply>((res) => (finish = res)));
    const second: SessionRow = { ...alpha, maps: [["map_1", 1, "Ascent"], ["map_2", 2, "Bind"]] };
    api.listSessions.mockResolvedValue([second]);
    render(<QuickEntry />);
    fireEvent.click(await screen.findByRole("button", { name: /Alpha/ }));
    fireEvent.click(await screen.findByRole("button", { name: /Map 1: Ascent/ }));
    await waitFor(() => expect(mapHeader()).toBe("Alpha · Ascent"));
    fireEvent.click(screen.getByRole("button", { name: /Win round/ }));
    fireEvent.click(screen.getByRole("button", { name: /Map 2: Bind/ }));
    await waitFor(() => expect(mapHeader()).toBe("Alpha · Bind"));

    await act(async () => finish(reply("map_1", "Ascent", { wins: 1, nextRound: 2 })));
    expect(screen.getByLabelText("Map").textContent).not.toContain("1 – 0");
    expect(screen.getByLabelText("Map").textContent).toContain("0 – 0");
  });
});
