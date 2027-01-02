// Saves a confirmed replay draft through the existing match commands, one round at a time.
import { matchApi, newOpId } from "../../services/matchApi";
import { scoreboardApi } from "../../services/scoreboardApi";
import type { ImportDraft } from "./model";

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
