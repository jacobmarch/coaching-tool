// Saves a confirmed replay draft through the existing match commands, one round at a time, then
// keeps the playback and the picked players with the match.
import { matchApi, newOpId } from "../../services/matchApi";
import { scoreboardApi } from "../../services/scoreboardApi";
import { replayApi, type ReplayPayload, type ReplayTeam } from "../../services/replayApi";
import type { ImportDraft, ReplayPreview } from "./model";

export interface SaveResult {
  sessionId: string;
  mapId: string;
  roundsRecorded: number;
}

export async function saveReplayImport(draft: ImportDraft): Promise<SaveResult> {
  const sessionId = await matchApi.createSession(draft.session);
  const mapId = await matchApi.addMap(sessionId, draft.mapName);
  let roundsRecorded = 0;
  for (const round of draft.rounds) {
    // A retry of this loop reuses nothing: each round gets its own operation ID.
    await matchApi.recordRound(mapId, newOpId(), round.roundNo, round.outcome);
    roundsRecorded += 1;
  }
  window.dispatchEvent(new Event("match-sessions-changed"));
  return { sessionId, mapId, roundsRecorded };
}

/** What the person typed for each replay character. Blank text and "not set" are saved as nothing. */
export interface ReplayPicks {
  names: Record<number, string | undefined>;
  agents: Record<number, string | undefined>;
  teams: Record<number, ReplayTeam | "" | undefined>;
}

function text(value: string | undefined): string | null {
  const trimmed = (value ?? "").trim();
  return trimmed === "" ? null : trimmed;
}

/** The replay data without the player list and map name, which are saved separately. */
export function payloadOf(preview: ReplayPreview): ReplayPayload {
  return {
    sourceName: preview.sourceName,
    replayBuild: preview.replayBuild,
    durationMs: preview.durationMs,
    roundStartsMs: preview.roundStartsMs,
    deaths: preview.deaths,
    plantsMs: preview.plantsMs,
    tracks: preview.tracks,
  };
}

/** Keeps the playback and each picked player's name, agent and team with the match map. */
export async function saveReplayPlayback(mapId: string, preview: ReplayPreview, picks: ReplayPicks) {
  await replayApi.save(mapId, {
    data: payloadOf(preview),
    players: preview.players.map((p) => ({
      characterGuid: p.characterGuid,
      name: text(picks.names[p.characterGuid]),
      agent: text(picks.agents[p.characterGuid]),
      team: picks.teams[p.characterGuid] || null,
    })),
  });
}

export interface ReplayScoreRow {
  line: number;
  player: string;
  kills: number;
  deaths: number;
  guid: number;
}

/** Saves kills and deaths for the matched players. Every row needs a roster player; otherwise nothing
 * is saved. Assists and the other columns are left blank, since the replay does not give them here. */
export async function commitReplayScoreboard(
  mapId: string,
  rows: ReplayScoreRow[],
  playerIdByGuid: Record<number, string | undefined>,
) {
  const resolved = rows.map((row) => {
    const playerId = playerIdByGuid[row.guid];
    if (!playerId) throw new Error(`No roster player chosen for ${row.player}.`);
    return {
      playerId,
      line: {
        line: row.line,
        player: row.player,
        kills: row.kills,
        deaths: row.deaths,
        assists: null,
        roundsPlayed: null,
        damage: null,
        combatScore: null,
        kastRounds: null,
        firstKills: null,
        firstDeaths: null,
        kastFraction: null,
      },
    };
  });
  return scoreboardApi.commit(mapId, resolved, false);
}
