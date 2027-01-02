import { describe, expect, it } from "vitest";
import {
  buildImportDraft,
  defaultPlayedOn,
  positionAt,
  scoreLinesFromReplay,
  deathMarkersAt,
  plantsInOrder,
  positionsAt,
  roundWindows,
  deathsInRound,
  type ReplayPreview,
} from "./model";

const preview: ReplayPreview = {
  sourceName: "sample.vrf",
  replayBuild: "++Ares-Core+release-11.11",
  mapName: "Ascent",
  durationMs: 10_000,
  players: [{ subject: null, characterGuid: 7, name: null }],
  roundStartsMs: [0, 4_000],
  deaths: [
    { timeMs: 1_000, killerGuid: 7, victimGuid: 8 },
    { timeMs: 5_000, killerGuid: 8, victimGuid: 7 },
  ],
  plantsMs: [],
  tracks: {
    "7": [
      { timeMs: 0, x: 0.1, y: 0.1, yaw: 0 },
      { timeMs: 2_000, x: 0.5, y: 0.5, yaw: 90 },
    ],
  },
};

const track7 = preview.tracks["7"] ?? [];

const allWon = { 1: "win", 2: "loss" } as const;

describe("round windows and deaths", () => {
  it("splits rounds at starts and ends the last at the replay end", () => {
    expect(roundWindows(preview)).toEqual([
      { roundNo: 1, startMs: 0, endMs: 4_000 },
      { roundNo: 2, startMs: 4_000, endMs: 10_000 },
    ]);
  });

  it("assigns deaths to the round that contains them", () => {
    const windows = roundWindows(preview);
    expect(windows.map((w) => deathsInRound(preview, w).length)).toEqual([1, 1]);
  });
});

describe("positions", () => {
  it("returns the last sample at or before the time", () => {
    expect(positionAt(track7, 1_000)?.x).toBe(0.1);
    expect(positionAt(track7, 2_000)?.x).toBe(0.5);
  });

  it("returns null before the first sample or across a long gap", () => {
    expect(positionAt(track7, -1)).toBeNull();
    expect(positionAt(track7, 9_000)).toBeNull();
  });

  it("maps each character with a sample at the time", () => {
    expect(Object.keys(positionsAt(preview, 500))).toEqual(["7"]);
  });
});

describe("import draft", () => {
  const input = {
    sessionName: "Scrim night",
    opponent: "Team B",
    kind: "scrim" as const,
    playedOn: "2027-01-02",
    mapName: "Ascent",
    outcomes: allWon,
  };

  it("builds a draft when every round has an outcome", () => {
    const result = buildImportDraft(preview, input);
    expect("draft" in result && result.draft.rounds).toEqual([
      { roundNo: 1, outcome: "win" },
      { roundNo: 2, outcome: "loss" },
    ]);
  });

  it("blocks save while a round is unresolved, and never guesses a winner", () => {
    const result = buildImportDraft(preview, { ...input, outcomes: { 1: "win" } });
    expect(result).toEqual({ problems: ["rounds_unresolved"] });
  });

  it("requires a name, an opponent, a map and a valid date", () => {
    const result = buildImportDraft(preview, {
      ...input,
      sessionName: " ",
      opponent: "",
      mapName: "",
      playedOn: "02/01/2027",
    });
    expect(result).toEqual({ problems: ["name_required", "opponent_required", "bad_date", "map_required"] });
  });

  it("defaults the date to today in local time", () => {
    expect(defaultPlayedOn(new Date(2027, 0, 2, 23, 30))).toBe("2027-01-02");
  });
});

describe("scoreboard rows from replay deaths", () => {
  it("counts kills and deaths for named players only", () => {
    const withTwo: ReplayPreview = {
      ...preview,
      players: [
        { subject: null, characterGuid: 7, name: null },
        { subject: null, characterGuid: 8, name: null },
      ],
    };
    const rows = scoreLinesFromReplay(withTwo, { 7: "Alpha" });
    expect(rows).toEqual([{ line: 1, player: "Alpha", kills: 1, deaths: 1, guid: 7 }]);
  });
});

describe("death markers and plants", () => {
  it("places a death at the victim's last position before it, and hides it until it happens", () => {
    // Guid 8 has no track, so its death has no marker. Guid 7's death at 5000 ms uses its last sample.
    const markers = deathMarkersAt(preview, 4_999);
    expect(markers).toEqual([]);
    const later = deathMarkersAt({ ...preview, deaths: [{ timeMs: 1_000, killerGuid: 8, victimGuid: 7 }] }, 1_000);
    expect(later).toEqual([{ guid: 7, x: 0.1, y: 0.1, timeMs: 1_000 }]);
  });

  it("orders plants by time", () => {
    expect(plantsInOrder({ ...preview, plantsMs: [9, 2, 5] })).toEqual([2, 5, 9]);
  });
});
