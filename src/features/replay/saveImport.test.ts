import { beforeEach, describe, expect, it, vi } from "vitest";
import type { ReplayPreview } from "./model";

const save = vi.fn<(mapId: string, input: { players: unknown[] }) => Promise<void>>(async () => undefined);
vi.mock("../../services/replayApi", () => ({
  replayApi: { save: (mapId: string, input: { players: unknown[] }) => save(mapId, input) },
}));

import { payloadOf, saveReplayPlayback } from "./saveImport";

const preview: ReplayPreview = {
  sourceName: "match.vrf",
  replayBuild: "11.11",
  mapName: "Ascent",
  durationMs: 8_000,
  players: [
    { subject: null, characterGuid: 7, name: null },
    { subject: null, characterGuid: 8, name: null },
  ],
  roundStartsMs: [0],
  deaths: [{ timeMs: 1_000, killerGuid: 7, victimGuid: 8 }],
  plantsMs: [],
  tracks: { "7": [{ timeMs: 0, x: 1, y: 2, yaw: 3 }] },
};

describe("replay playback save", () => {
  beforeEach(() => save.mockClear());

  it("sends the replay data without the player list or map name", () => {
    const data = payloadOf(preview);
    expect(Object.keys(data).sort()).toEqual(
      ["deaths", "durationMs", "plantsMs", "replayBuild", "roundStartsMs", "sourceName", "tracks"],
    );
  });

  it("keeps each picked name, agent and team, and saves blanks as nothing", async () => {
    await saveReplayPlayback("mmp_1", preview, {
      names: { 7: "  Alpha ", 8: "  " },
      agents: { 7: "Jett" },
      teams: { 7: "A", 8: "" },
    });
    expect(save).toHaveBeenCalledTimes(1);
    const [mapId, input] = save.mock.calls[0] ?? [];
    expect(mapId).toBe("mmp_1");
    expect(input?.players).toEqual([
      { characterGuid: 7, name: "Alpha", agent: "Jett", team: "A" },
      { characterGuid: 8, name: null, agent: null, team: null },
    ]);
  });
});
